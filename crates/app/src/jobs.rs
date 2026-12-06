//! Progress and cancel for long-running steps (derive now; export and generation later).
//!
//! A step runs on its own thread with a [`JobContext`]: it reports progress with [`JobContext::progress`]
//! and checks [`JobContext::check_cancel`] between pieces of work. The UI keeps the [`Job`], polls it once per
//! frame ([`Job::poll`]) and shows its [`Progress`]; the Cancel button calls [`Job::cancel`]. Cancelling is
//! cooperative: the step stops at its next check and returns [`JobError::Cancelled`].
//!
//! A step can also ask the user a yes/no question ([`Asker::ask`], e.g. before Painter opens): the question shows
//! in the UI ([`Job::question`]) until [`Job::answer`]; the step waits for it, and a cancel ends the wait.
//!
//! Text is never built here: progress steps, questions and errors carry a Fluent key and its arguments.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

/// A message for the UI: a Fluent key and its variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub key: &'static str,
    pub args: Vec<(&'static str, String)>,
}

impl Message {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.args.push((name, value.into()));
        self
    }
}

/// How far a job is.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    /// 0-1, `None` while the length is unknown.
    pub fraction: Option<f32>,
    /// What it is doing right now.
    pub step: Message,
    /// Which file of how many it is at (from 1), when the step goes through files.
    pub count: Option<(usize, usize)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum JobError {
    /// The user cancelled; nothing was saved.
    Cancelled,
    /// The step failed; shown to the user.
    Failed(Message),
}

/// A yes/no question from a running step. `text` is the question, `yes` / `no` the button labels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub title: Message,
    pub text: Message,
    pub yes: Message,
    pub no: Message,
}

/// What the running step uses to report progress and notice a cancel.
pub struct JobContext {
    tx: Sender<Event<()>>,
    cancel: Arc<AtomicBool>,
    repaint: Option<egui::Context>,
    answers: Arc<Mutex<Receiver<bool>>>,
}

/// Asks the user from inside a running step; owned, so it can be handed to code that needs a `'static`
/// callback.
#[derive(Clone)]
pub struct Asker {
    tx: Sender<Event<()>>,
    cancel: Arc<AtomicBool>,
    repaint: Option<egui::Context>,
    answers: Arc<Mutex<Receiver<bool>>>,
}

impl Asker {
    /// Shows `question` and waits for the answer; `None` when the job is cancelled meanwhile (or the UI is gone).
    pub fn ask(&self, question: Question) -> Option<bool> {
        let answers = self.answers.lock().ok()?;
        // An answer left over from an earlier question is not this one's.
        while answers.try_recv().is_ok() {}
        self.tx.send(Event::Ask(question)).ok()?;
        if let Some(ctx) = &self.repaint {
            ctx.request_repaint();
        }
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                return None;
            }
            match answers.recv_timeout(Duration::from_millis(50)) {
                Ok(a) => return Some(a),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
            }
        }
    }
}

impl JobContext {
    pub fn asker(&self) -> Asker {
        Asker {
            tx: self.tx.clone(),
            cancel: self.cancel.clone(),
            repaint: self.repaint.clone(),
            answers: self.answers.clone(),
        }
    }

    pub fn progress(&self, fraction: Option<f32>, step: Message) {
        self.progress_counted(fraction, step, None);
    }

    /// [`JobContext::progress`] with which file of how many (from 1) the step is at.
    pub fn progress_counted(
        &self,
        fraction: Option<f32>,
        step: Message,
        count: Option<(usize, usize)>,
    ) {
        // The UI may already be gone; nothing to report to then.
        let _ = self.tx.send(Event::Progress(Progress {
            fraction,
            step,
            count,
        }));
        if let Some(ctx) = &self.repaint {
            ctx.request_repaint();
        }
    }

    /// The cancel flag itself, for work that checks it on its own (a Blender run is killed when it is set).
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// `Err(Cancelled)` once the user cancelled; use with `?` between pieces of work.
    pub fn check_cancel(&self) -> Result<(), JobError> {
        if self.is_cancelled() {
            Err(JobError::Cancelled)
        } else {
            Ok(())
        }
    }
}

enum Event<T> {
    Progress(Progress),
    Ask(Question),
    Done(Result<T, JobError>),
}

/// A running step, owned by the UI.
pub struct Job<T> {
    /// What the job is, e.g. `job-derive`.
    pub title: Message,
    pub progress: Progress,
    /// A question the step waits on; answer it with [`Job::answer`].
    pub question: Option<Question>,
    progress_rx: Receiver<Event<()>>,
    done_rx: Receiver<Event<T>>,
    cancel: Arc<AtomicBool>,
    answer_tx: Sender<bool>,
}

impl<T: Send + 'static> Job<T> {
    /// Starts `work` on its own thread. `repaint` (the egui context) is woken on every progress report and at
    /// the end, so the UI updates without user input.
    pub fn spawn(
        title: Message,
        repaint: Option<egui::Context>,
        work: impl FnOnce(&JobContext) -> Result<T, JobError> + Send + 'static,
    ) -> Self {
        let (progress_tx, progress_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let (answer_tx, answer_rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let ctx = JobContext {
            tx: progress_tx,
            cancel: cancel.clone(),
            repaint: repaint.clone(),
            answers: Arc::new(Mutex::new(answer_rx)),
        };
        std::thread::spawn(move || {
            let result = work(&ctx);
            let _ = done_tx.send(Event::Done(result));
            if let Some(r) = repaint {
                r.request_repaint();
            }
        });
        Self {
            title,
            progress: Progress {
                fraction: None,
                step: Message::new("job-starting"),
                count: None,
            },
            question: None,
            progress_rx,
            done_rx,
            cancel,
            answer_tx,
        }
    }
}

impl<T> Job<T> {
    /// Asks the step to stop at its next check (a question it waits on is dropped).
    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.question = None;
    }

    /// Answers the open question.
    pub fn answer(&mut self, yes: bool) {
        if self.question.take().is_some() {
            let _ = self.answer_tx.send(yes);
        }
    }

    pub fn is_cancelling(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Takes the latest progress; returns the result once the step has finished.
    pub fn poll(&mut self) -> Option<Result<T, JobError>> {
        while let Ok(e) = self.progress_rx.try_recv() {
            match e {
                Event::Progress(p) => self.progress = p,
                Event::Ask(q) if !self.is_cancelling() => self.question = Some(q),
                Event::Ask(_) | Event::Done(_) => {}
            }
        }
        match self.done_rx.try_recv() {
            Ok(Event::Done(r)) => Some(r),
            Ok(Event::Progress(_) | Event::Ask(_)) => None,
            // A panicking step drops its sender without a result.
            Err(TryRecvError::Disconnected) => {
                Some(Err(JobError::Failed(Message::new("job-crashed"))))
            }
            Err(TryRecvError::Empty) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Test messages are not real keys, so they are not written with `Message::new` (the key test scans that).
    fn m(key: &'static str) -> Message {
        Message {
            key,
            args: Vec::new(),
        }
    }

    fn wait<T>(job: &mut Job<T>) -> Result<T, JobError> {
        let start = Instant::now();
        loop {
            if let Some(r) = job.poll() {
                return r;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "job hangs");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Keys given to `Message::new` are not seen by the i18n key test (it only finds `tr` calls), so they are
    /// checked here.
    #[test]
    fn message_keys_are_translated() {
        fn scan(dir: &std::path::Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    scan(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let src = std::fs::read_to_string(&p).unwrap();
                    let mut rest = src.as_str();
                    while let Some(i) = rest.find("Message::new(\"") {
                        rest = &rest[i + "Message::new(\"".len()..];
                        out.push(rest[..rest.find('"').unwrap()].to_owned());
                    }
                }
            }
        }
        let mut keys = Vec::new();
        scan(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut keys,
        );
        assert!(keys.len() > 5);
        let i18n = avipack_i18n::Localizer::new("en");
        for k in keys {
            assert!(i18n.has(&k), "{k} missing from locales/en");
        }
    }

    #[test]
    fn reports_progress_and_result() {
        let (go_tx, go_rx) = mpsc::channel::<()>();
        let mut job = Job::spawn(m("t"), None, move |ctx| {
            ctx.progress(Some(0.5), m("half"));
            go_rx.recv().unwrap();
            Ok(42)
        });
        let start = Instant::now();
        while job.progress.step.key != "half" {
            assert!(job.poll().is_none());
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(job.progress.fraction, Some(0.5));
        go_tx.send(()).unwrap();
        assert_eq!(wait(&mut job), Ok(42));
    }

    #[test]
    fn cancel_stops_the_step() {
        let mut job: Job<()> = Job::spawn(m("t"), None, |ctx| {
            loop {
                ctx.check_cancel()?;
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        assert!(!job.is_cancelling());
        job.cancel();
        assert!(job.is_cancelling());
        assert_eq!(wait(&mut job), Err(JobError::Cancelled));
    }

    fn question() -> Question {
        Question {
            title: m("q"),
            text: m("q"),
            yes: m("y"),
            no: m("n"),
        }
    }

    fn wait_question<T>(job: &mut Job<T>) {
        let start = Instant::now();
        while job.question.is_none() {
            assert!(job.poll().is_none());
            assert!(start.elapsed() < Duration::from_secs(10), "never asked");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_step_waits_for_the_answer() {
        let mut job = Job::spawn(m("t"), None, |ctx| {
            let asker = ctx.asker();
            Ok((asker.ask(question()), asker.ask(question())))
        });
        wait_question(&mut job);
        job.answer(true);
        assert!(job.question.is_none());
        wait_question(&mut job);
        job.answer(false);
        assert_eq!(wait(&mut job), Ok((Some(true), Some(false))));
    }

    #[test]
    fn cancel_ends_a_question() {
        let mut job = Job::spawn(m("t"), None, |ctx| Ok(ctx.asker().ask(question())));
        wait_question(&mut job);
        job.cancel();
        assert!(job.question.is_none());
        assert_eq!(wait(&mut job), Ok(None));
    }

    #[test]
    fn a_panic_is_a_failure() {
        let mut job: Job<()> = Job::spawn(m("t"), None, |_| panic!("boom"));
        assert_eq!(
            wait(&mut job),
            Err(JobError::Failed(Message::new("job-crashed")))
        );
    }
}
