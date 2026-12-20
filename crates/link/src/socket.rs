//! The WebSocket to ResoniteLink, the only part of the link with I/O. Each connection runs on its own thread
//! (`tungstenite`, blocking, with a short read timeout so queued messages go out between reads) and reports
//! through a channel; a wake callback (the UI's repaint) runs after every event.
//!
//! The message and frame limit is 1 GiB: tungstenite's default of 64 MiB is too small for a full read of a large
//! avatar or world part. Only `ws://localhost:<port>`: ResoniteLink refuses its announced LAN address.

use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};

/// Largest message and frame the socket takes.
pub const MAX_MESSAGE_BYTES: usize = 1 << 30;

/// How long opening the TCP connection may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// How long the WebSocket handshake may take.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
/// How long one read waits before the thread looks for messages to send.
const READ_TIMEOUT: Duration = Duration::from_millis(10);
/// How long a close waits for Resonite's reply.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Called after every socket event, from the socket's thread (e.g. to repaint the UI).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What a socket reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SocketEvent {
    /// The WebSocket is open.
    Opened,
    /// A text message.
    Text(String),
    /// The socket is closed (or never opened); the reason when it was an error.
    Closed(Option<String>),
}

/// One connection. Dropping it closes the connection.
pub trait Socket: Send {
    /// Queues a text message; it goes out once the socket is open.
    fn send(&mut self, text: String);
    /// The next event, without waiting.
    fn poll(&mut self) -> Option<SocketEvent>;
}

/// Opens connections: the real WebSocket, or the fake Resonite in tests.
pub trait Connector: Send {
    fn open(&mut self, port: u16, wake: Wake) -> Box<dyn Socket>;
}

/// The address ResoniteLink listens on.
pub fn url(port: u16) -> String {
    format!("ws://localhost:{port}")
}

/// The real WebSocket.
#[derive(Clone, Copy, Debug, Default)]
pub struct WsConnector;

impl Connector for WsConnector {
    fn open(&mut self, port: u16, wake: Wake) -> Box<dyn Socket> {
        let (out_tx, out_rx) = mpsc::channel::<String>();
        let (event_tx, event_rx) = mpsc::channel();
        let emit = move |e: SocketEvent| {
            event_tx.send(e).ok();
            wake();
        };
        let spawned = std::thread::Builder::new()
            .name("resonite-link".into())
            .spawn({
                let emit = emit.clone();
                move || {
                    let reason = run(port, &out_rx, &emit).err();
                    emit(SocketEvent::Closed(reason));
                }
            });
        if let Err(e) = spawned {
            emit(SocketEvent::Closed(Some(e.to_string())));
        }
        Box::new(WsSocket {
            out: out_tx,
            events: event_rx,
        })
    }
}

struct WsSocket {
    /// Dropping it tells the thread to close.
    out: Sender<String>,
    events: Receiver<SocketEvent>,
}

impl Socket for WsSocket {
    fn send(&mut self, text: String) {
        self.out.send(text).ok();
    }

    fn poll(&mut self) -> Option<SocketEvent> {
        self.events.try_recv().ok()
    }
}

fn config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES))
}

/// Opens the TCP connection to the first local address that answers (`localhost` may be IPv6 or IPv4).
fn open_tcp(port: u16) -> Result<TcpStream, String> {
    let mut last = String::from("localhost has no address");
    for addr in ("localhost", port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
    {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(s) => return Ok(s),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

fn is_timeout(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

/// The thread: connect, then send what is queued and read, until either side closes. `Ok` when the app closed
/// it or Resonite closed it cleanly.
fn run(port: u16, out: &Receiver<String>, emit: &impl Fn(SocketEvent)) -> Result<(), String> {
    let stream = open_tcp(port)?;
    stream.set_nodelay(true).ok();
    stream
        .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
        .map_err(|e| e.to_string())?;
    let (mut ws, _) = tungstenite::client::client_with_config(url(port), stream, Some(config()))
        .map_err(|e| e.to_string())?;
    ws.get_mut()
        .set_read_timeout(Some(READ_TIMEOUT))
        .map_err(|e| e.to_string())?;
    emit(SocketEvent::Opened);
    loop {
        loop {
            match out.try_recv() {
                Ok(text) => ws.send(Message::text(text)).map_err(|e| e.to_string())?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    close(&mut ws);
                    return Ok(());
                }
            }
        }
        match ws.read() {
            Ok(Message::Text(t)) => emit(SocketEvent::Text(t.as_str().to_owned())),
            Ok(Message::Binary(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_)) => {
                // Pings are answered on the next flush.
                ws.flush().ok();
            }
            Ok(Message::Close(_)) => {
                // Resonite closes: reply and read until the connection ends.
                ws.flush().ok();
            }
            Err(tungstenite::Error::Io(e)) if is_timeout(&e) => {
                ws.flush().ok();
            }
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                return Ok(());
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Closes in order: sends Close and reads until Resonite's reply or the end of the connection, at most
/// [`CLOSE_WAIT`].
fn close(ws: &mut WebSocket<TcpStream>) {
    if ws.close(None).is_err() {
        return;
    }
    let until = Instant::now() + CLOSE_WAIT;
    while Instant::now() < until {
        match ws.read() {
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if is_timeout(&e) => {
                ws.flush().ok();
            }
            Err(_) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn wait_for(socket: &mut dyn Socket, what: impl Fn(&SocketEvent) -> bool) -> SocketEvent {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(e) = socket.poll()
                && what(&e)
            {
                return e;
            }
            assert!(Instant::now() < until, "no matching event");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A one-connection echo server on a local port; answers each text with "echo:" + the text, then sends one
    /// message larger than tungstenite's default limit of 64 MiB when asked for "big".
    fn echo_server() -> (u16, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut ws = tungstenite::accept_with_config(stream, Some(config())).unwrap();
            loop {
                match ws.read() {
                    Ok(Message::Text(t)) if t.as_str() == "big" => {
                        let big = "x".repeat(65 << 20);
                        ws.send(Message::text(big)).unwrap();
                    }
                    Ok(Message::Text(t)) => {
                        ws.send(Message::text(format!("echo:{}", t.as_str())))
                            .unwrap();
                    }
                    Ok(_) => {}
                    Err(_) => return,
                }
            }
        });
        (port, handle)
    }

    #[test]
    fn talks_to_a_websocket_server_and_takes_large_messages() {
        let (port, server) = echo_server();
        let mut socket = WsConnector.open(port, Arc::new(|| {}));
        socket.send("hi".into());
        assert_eq!(
            wait_for(&mut *socket, |e| *e != SocketEvent::Opened),
            SocketEvent::Text("echo:hi".into())
        );
        socket.send("big".into());
        let SocketEvent::Text(t) = wait_for(&mut *socket, |_| true) else {
            panic!("expected the large message");
        };
        assert_eq!(t.len(), 65 << 20);
        drop(socket);
        server.join().unwrap();
    }

    #[test]
    fn a_port_nobody_listens_on_closes_with_a_reason() {
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let mut socket = WsConnector.open(port, Arc::new(|| {}));
        assert!(matches!(
            wait_for(&mut *socket, |_| true),
            SocketEvent::Closed(Some(_))
        ));
    }
}
