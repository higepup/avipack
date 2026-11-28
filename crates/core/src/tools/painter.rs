//! Running the app's scripts in Substance 3D Painter through its remote-scripting server.
//!
//! Painter started with `--enable-remote-scripting` accepts `POST http://localhost:60041/run.json` with
//! `{"python": "<base64 source>"}` and answers when the code has run. It listens on IPv6 `[::1]` only, so the
//! host is `localhost`, never `127.0.0.1`. `print` output is not returned and Painter keeps variables between
//! requests: the wrapper (`scripts/painter/avipack_bootstrap.py`) gives each run fresh globals and arguments
//! and writes the result to a file in the work folder.
//!
//! Launching Painter and making sure the instance is the app's own is [`super::painter_session`]; it uses
//! [`PainterRemote::expect_pid`] on every request.

use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

use base64::Engine as _;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{ResultEnvelope, Script, ScriptOutput, ToolError, remove_stale};

/// Painter's fixed remote-scripting port.
pub const REMOTE_PORT: u16 = 60041;

/// The wrapper that runs a script's `main(args)` and writes the result file.
pub const BOOTSTRAP: Script<'static> = Script {
    name: "avipack_bootstrap.py",
    code: include_str!("../../../../scripts/painter/avipack_bootstrap.py"),
};

/// File name of the result inside the work folder.
pub const RESULT_FILE: &str = "result.json";

/// A Painter remote-scripting server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PainterRemote {
    host: String,
    port: u16,
    expected_pid: Option<u32>,
}

impl Default for PainterRemote {
    fn default() -> Self {
        Self::new()
    }
}

impl PainterRemote {
    /// `localhost:60041`.
    pub fn new() -> Self {
        Self::with_address("localhost", REMOTE_PORT)
    }

    pub fn with_address(host: impl Into<String>, port: u16) -> Self {
        Self {
            host: host.into(),
            port,
            expected_pid: None,
        }
    }

    /// Every run fails with [`ToolError::WrongInstance`] unless the script ran in process `pid`.
    pub fn expect_pid(mut self, pid: u32) -> Self {
        self.expected_pid = Some(pid);
        self
    }

    /// The port the server listens on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Whether anything accepts connections on the port (before launching: the user's own Painter with
    /// remote scripting on would take the port).
    pub fn is_listening(&self, timeout: Duration) -> bool {
        let Ok(addrs) = (self.host.as_str(), self.port).to_socket_addrs() else {
            return false;
        };
        addrs
            .into_iter()
            .any(|addr| TcpStream::connect_timeout(&addr, timeout).is_ok())
    }

    /// Runs `script` in Painter and returns what its `main(args)` returned.
    ///
    /// `work_dir` must exist and belong to this run; Painter writes `result.json` there. The request waits up
    /// to `timeout` for Painter to finish the script.
    pub fn run<A: Serialize + ?Sized, R: DeserializeOwned>(
        &self,
        script: &Script<'_>,
        args: &A,
        work_dir: &Path,
        timeout: Duration,
    ) -> Result<ScriptOutput<R>, ToolError> {
        let args_json = serde_json::to_string(args).map_err(|e| ToolError::BadResult {
            message: format!("arguments can't be written as JSON: {e}"),
            log: String::new(),
        })?;
        let result_path = work_dir.join(RESULT_FILE);
        remove_stale(&result_path)?;
        let code = remote_code(script, &args_json, &result_path);
        let reply = self.post(&code, timeout)?;

        let output = match ResultEnvelope::read(&result_path, &reply)? {
            Some(envelope) => envelope.into_output::<R>(reply)?,
            None => {
                return Err(if reply.contains("\"error\"") {
                    ToolError::Remote {
                        message: format!("Painter reported an error: {reply}"),
                    }
                } else {
                    ToolError::NoResult {
                        exit_code: None,
                        log: reply,
                    }
                });
            }
        };
        match self.expected_pid {
            Some(expected) if expected != output.pid => Err(ToolError::WrongInstance {
                expected,
                actual: output.pid,
            }),
            _ => Ok(output),
        }
    }

    fn post(&self, code: &str, timeout: Duration) -> Result<String, ToolError> {
        let body = serde_json::json!({
            "python": base64::engine::general_purpose::STANDARD.encode(code)
        })
        .to_string();
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(5))
            .timeout(timeout)
            .build();
        let url = format!("http://{}:{}/run.json", self.host, self.port);
        match agent
            .post(&url)
            .set("Content-Type", "application/json")
            .send_string(&body)
        {
            Ok(response) => response.into_string().map_err(|e| ToolError::Remote {
                message: format!("reading the reply: {e}"),
            }),
            Err(ureq::Error::Status(code, response)) => Err(ToolError::Remote {
                message: format!(
                    "HTTP {code}: {}",
                    response.into_string().unwrap_or_default()
                ),
            }),
            Err(e) => Err(ToolError::Remote {
                message: e.to_string(),
            }),
        }
    }
}

/// The code sent to Painter: the bootstrap plus one call with everything as fresh literals.
fn remote_code(script: &Script<'_>, args_json: &str, result_path: &Path) -> String {
    format!(
        "{}\n_avipack_run({}, {}, {}, {})\ndel _avipack_run\n",
        BOOTSTRAP.code,
        py_str(script.name),
        py_str(script.code),
        py_str(args_json),
        py_str(&result_path.to_string_lossy()),
    )
}

/// A Python string literal of pure ASCII (non-ASCII as `\u` / `\U` escapes).
fn py_str(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            c if u32::from(c) <= 0xFFFF => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push_str(&format!("\\U{:08x}", u32::from(c))),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::thread;

    /// What the mock does with the decoded code.
    #[derive(Clone, Copy)]
    enum Mock {
        /// Runs it with a local Python like Painter does (separate globals and locals).
        Execute,
        /// Writes a canned result file into the given work folder.
        Canned,
        /// Answers HTTP 500.
        Fail,
    }

    /// A one-request stand-in for Painter's server. Binds `[::1]` like Painter (falls back to IPv4 when the
    /// machine has no IPv6 loopback) and sends back the decoded code.
    fn mock_painter(mode: Mock, work_dir: &Path) -> (PainterRemote, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("[::1]:0")
            .or_else(|_| TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let work_dir = work_dir.to_owned();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            // Connections that send nothing are `is_listening` probes.
            let mut reader = loop {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                if !first.is_empty() {
                    assert!(first.starts_with("POST /run.json "), "{first}");
                    break reader;
                }
            };
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body).unwrap();
            let request: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let code = base64::engine::general_purpose::STANDARD
                .decode(request["python"].as_str().unwrap())
                .unwrap();
            let code = String::from_utf8(code).unwrap();
            assert!(code.is_ascii(), "code sent to Painter is ASCII only");

            let (status, reply) = match mode {
                Mock::Execute => {
                    run_like_painter(&code);
                    ("200 OK", "{}".to_owned())
                }
                Mock::Canned => {
                    std::fs::write(
                        work_dir.join(RESULT_FILE),
                        r#"{"ok": true, "pid": 4242, "app": "11.0.2", "result": {"sets": 3}}"#,
                    )
                    .unwrap();
                    ("200 OK", "{}".to_owned())
                }
                Mock::Fail => (
                    "500 Internal Server Error",
                    r#"{"error": "boom"}"#.to_owned(),
                ),
            };
            let mut stream = reader.into_inner();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            )
            .unwrap();
            tx.send(code).unwrap();
        });
        (PainterRemote::with_address("localhost", port), rx)
    }

    fn python() -> Option<&'static str> {
        ["python3", "python"].into_iter().find(|exe| {
            Command::new(exe)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        })
    }

    fn run_like_painter(code: &str) {
        let exe = python().expect("checked by the test");
        let mut child = Command::new(exe)
            .args([
                "-I",
                "-c",
                "import sys; exec(sys.stdin.read(), {'__builtins__': __builtins__}, {})",
            ])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(code.as_bytes())
            .unwrap();
        assert!(child.wait().unwrap().success());
    }

    const SCRIPT: Script<'static> = Script {
        name: "echo.py",
        code: "import os\n\ndef main(args):\n    return {\"echo\": args, \"pid\": os.getpid()}\n",
    };

    #[test]
    fn python_literals_are_ascii_and_escaped() {
        assert_eq!(py_str("a\"b\\c\n"), r#""a\"b\\c\n""#);
        assert_eq!(py_str("é😀"), r#""\u00e9\U0001f600""#);
        assert_eq!(py_str("C:\\tmp\\r.json"), r#""C:\\tmp\\r.json""#);
    }

    #[test]
    fn canned_reply_is_read_from_the_result_file() {
        let dir = tempfile::tempdir().unwrap();
        let (remote, sent) = mock_painter(Mock::Canned, dir.path());
        let out: ScriptOutput<serde_json::Value> = remote
            .clone()
            .expect_pid(4242)
            .run(
                &SCRIPT,
                &serde_json::json!({"x": 1}),
                dir.path(),
                Duration::from_secs(10),
            )
            .unwrap();
        assert_eq!(out.result["sets"], 3);
        assert_eq!(out.app_version.as_deref(), Some("11.0.2"));
        let code = sent.recv().unwrap();
        assert!(code.contains("def _avipack_run("));
        assert!(code.contains("_avipack_run(\"echo.py\""));
    }

    #[test]
    fn wrong_instance_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let (remote, _sent) = mock_painter(Mock::Canned, dir.path());
        let err = remote
            .expect_pid(1)
            .run::<_, serde_json::Value>(&SCRIPT, &(), dir.path(), Duration::from_secs(10))
            .unwrap_err();
        assert!(matches!(
            err,
            ToolError::WrongInstance {
                expected: 1,
                actual: 4242
            }
        ));
    }

    #[test]
    fn http_errors_surface() {
        let dir = tempfile::tempdir().unwrap();
        let (remote, _sent) = mock_painter(Mock::Fail, dir.path());
        let err = remote
            .run::<_, serde_json::Value>(&SCRIPT, &(), dir.path(), Duration::from_secs(10))
            .unwrap_err();
        assert!(
            matches!(&err, ToolError::Remote { message } if message.contains("500")),
            "{err}"
        );
    }

    #[test]
    fn nothing_listening_is_detected() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let remote = PainterRemote::with_address("localhost", port);
        assert!(!remote.is_listening(Duration::from_millis(500)));
        let dir = tempfile::tempdir().unwrap();
        let err = remote
            .run::<_, serde_json::Value>(&SCRIPT, &(), dir.path(), Duration::from_secs(5))
            .unwrap_err();
        assert!(matches!(err, ToolError::Remote { .. }), "{err}");
    }

    #[test]
    fn wrapper_runs_with_fresh_arguments_and_returns_tracebacks() {
        if python().is_none() {
            eprintln!("skipped: no python on PATH to stand in for Painter");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let args = serde_json::json!({"name": "Hüte \"quoted\"", "path": "C:\\a\\b", "n": [1, 2]});
        let (remote, _sent) = mock_painter(Mock::Execute, dir.path());
        assert!(remote.is_listening(Duration::from_secs(1)));
        let out: ScriptOutput<serde_json::Value> = remote
            .run(&SCRIPT, &args, dir.path(), Duration::from_secs(30))
            .unwrap();
        assert_eq!(out.result["echo"], args);
        assert_eq!(out.result["pid"], out.pid);

        let failing = Script {
            name: "fail.py",
            code: "def main(args):\n    raise ValueError('no texture set ' + args['set'])\n",
        };
        let (remote, _sent) = mock_painter(Mock::Execute, dir.path());
        let err = remote
            .run::<_, serde_json::Value>(
                &failing,
                &serde_json::json!({"set": "Body"}),
                dir.path(),
                Duration::from_secs(30),
            )
            .unwrap_err();
        match err {
            ToolError::ScriptFailed {
                error, traceback, ..
            } => {
                assert_eq!(error, "ValueError: no texture set Body");
                assert!(traceback.contains("fail.py"), "{traceback}");
            }
            other => panic!("expected a script failure, got {other}"),
        }
    }
}
