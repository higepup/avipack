//! Running a child process with a timeout, cancellation and a captured tail of its output.

use std::io::Read;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::{RunOptions, ToolError};

/// How much of the combined stdout/stderr is kept.
const LOG_LIMIT: usize = 64 * 1024;

pub(crate) struct Finished {
    pub status: ExitStatus,
    /// The end of stdout and stderr, interleaved as they arrived.
    pub log: String,
}

/// Runs `command` to completion, or kills it on timeout / cancellation.
pub(crate) fn run(mut command: Command, options: &RunOptions) -> Result<Finished, ToolError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_console(&mut command);
    let exe = command.get_program().into();
    let mut child = command
        .spawn()
        .map_err(|source| ToolError::Spawn { exe, source })?;

    let log = Arc::new(Mutex::new(Vec::new()));
    let readers = [
        child.stdout.take().map(|s| collect(s, &log)),
        child.stderr.take().map(|s| collect(s, &log)),
    ];
    let outcome = wait(&mut child, options);
    for reader in readers.into_iter().flatten() {
        let _ = reader.join();
    }
    let log = {
        let bytes = log.lock().unwrap_or_else(|e| e.into_inner());
        String::from_utf8_lossy(&bytes).into_owned()
    };
    match outcome {
        Ok(status) => Ok(Finished { status, log }),
        Err(Stop::Timeout) => Err(ToolError::Timeout {
            after: options.timeout,
            log,
        }),
        Err(Stop::Cancelled) => Err(ToolError::Cancelled { log }),
        Err(Stop::Io(e)) => Err(ToolError::io("waiting for the process", e)),
    }
}

enum Stop {
    Timeout,
    Cancelled,
    Io(std::io::Error),
}

fn wait(child: &mut Child, options: &RunOptions) -> Result<ExitStatus, Stop> {
    let deadline = Instant::now() + options.timeout;
    loop {
        if let Some(status) = child.try_wait().map_err(Stop::Io)? {
            return Ok(status);
        }
        let stop = if options
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed))
        {
            Some(Stop::Cancelled)
        } else if Instant::now() >= deadline {
            Some(Stop::Timeout)
        } else {
            None
        };
        if let Some(stop) = stop {
            let _ = child.kill();
            let _ = child.wait();
            return Err(stop);
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Reads a pipe on its own thread into the shared log, keeping only the last [`LOG_LIMIT`] bytes.
fn collect(
    mut pipe: impl Read + Send + 'static,
    log: &Arc<Mutex<Vec<u8>>>,
) -> thread::JoinHandle<()> {
    let log = Arc::clone(log);
    thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            let mut log = log.lock().unwrap_or_else(|e| e.into_inner());
            log.extend_from_slice(&buf[..n]);
            if log.len() > LOG_LIMIT {
                let cut = log.len() - LOG_LIMIT;
                log.drain(..cut);
            }
        }
    })
}

/// No console window pops up for the child when the app is a GUI process on Windows.
#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}
