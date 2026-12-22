//! Consulta a gravação do OBS pela API WebSocket local, somente com autorização explícita.
use std::cell::RefCell;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket, protocol::WebSocketConfig};
use windows::Win32::Security::Cryptography::{
    BCRYPT_SHA256_ALG_HANDLE, BCryptHash, CRYPT_STRING, CRYPT_STRING_BASE64, CRYPT_STRING_NOCRLF,
    CryptBinaryToStringW,
};
use windows::core::PWSTR;

#[derive(Clone, Copy)]
struct Recording {
    elapsed_ms: u64,
    paused: bool,
    measured: Instant,
}

#[derive(Clone, Copy, Debug)]
enum Failure { Offline, Authentication, Protocol }

struct Session {
    port: u16,
    password: String,
    task: Option<Receiver<Result<Option<Recording>, Failure>>>,
    next: Option<Instant>,
    recording: Option<Recording>,
    label: &'static str,
}

thread_local! { static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) }; }

pub(crate) fn connect(port: u16, password: String) {
    SESSION.with_borrow_mut(|session| *session = Some(Session {
        port, password, task: None, next: None, recording: None, label: "Conectando ao OBS…",
    }));
    crate::topbar::island_changed();
}

pub(crate) fn disconnect() {
    SESSION.with_borrow_mut(|session| *session = None);
    crate::topbar::island_changed();
}

pub(crate) fn connected() -> bool {
    SESSION.with_borrow(|session| session.is_some())
}

pub(crate) fn label() -> &'static str {
    SESSION.with_borrow(|session| session.as_ref().map_or("Desconectado", |s| s.label))
}

pub(crate) fn badge() -> Option<(String, String)> {
    let state = SESSION.with_borrow(|session| session.as_ref()?.recording)?;
    let extra = if state.paused { 0 } else { state.measured.elapsed().as_millis() as u64 };
    let seconds = state.elapsed_ms.saturating_add(extra) / 1000;
    let time = if seconds < 3600 { format!("{:02}:{:02}", seconds / 60, seconds % 60) }
        else { format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60) };
    Some((crate::i18n::tr(if state.paused { "OBS pausado" } else { "Gravando no OBS" }), time))
}

pub(crate) fn tick() {
    let (changed, active) = SESSION.with_borrow_mut(|session| {
        let Some(s) = session.as_mut() else { return (false, false) };
        let now = Instant::now();
        let mut changed = false;
        if let Some(task) = &s.task {
            let result = match task.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Disconnected) => Some(Err(Failure::Offline)),
                Err(TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                s.task = None;
                changed = true;
                let (recording, label, retry) = match result {
                    Ok(value) => (value, "OBS conectado", 2),
                    Err(Failure::Offline) => (None, "Aguardando servidor do OBS", 8),
                    Err(Failure::Authentication) => (None, "Senha do OBS incorreta ou ausente. Conecte novamente.", 0),
                    Err(Failure::Protocol) => (None, "O servidor não respondeu com o protocolo do OBS 5.", 8),
                };
                s.recording = recording;
                s.label = label;
                s.next = Some(now + Duration::from_secs(retry));
                if retry == 0 {
                    // Uma senha rejeitada só deve ser tentada novamente por ação do usuário.
                    s.next = None;
                    s.password.clear();
                }
            }
        }
        if !crate::game::active() && s.task.is_none()
            && (s.next.is_some_and(|next| now >= next) || s.label == "Conectando ao OBS…")
        {
            let (port, password) = (s.port, s.password.clone());
            let (tx, rx) = std::sync::mpsc::channel();
            if std::thread::Builder::new().name("obs-recording".into()).spawn(move || {
                let _ = tx.send(read_status(port, &password));
            }).is_ok() {
                s.task = Some(rx);
            }
        }
        (changed, s.recording.is_some())
    });
    if changed || active {
        crate::topbar::island_changed();
        crate::panel::notify(crate::island_alerts::WM_NOTICE, 0);
    }
}

fn digest_base64(value: &[u8]) -> Result<String, Failure> {
    let mut hash = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, value, &mut hash).ok() }
        .map_err(|_| Failure::Protocol)?;
    let mut output = [0u16; 48];
    let mut length = output.len() as u32;
    let flags = CRYPT_STRING(CRYPT_STRING_BASE64.0 | CRYPT_STRING_NOCRLF);
    let ok = unsafe { CryptBinaryToStringW(&hash, flags, Some(PWSTR(output.as_mut_ptr())), &mut length) };
    if !ok.as_bool() { return Err(Failure::Protocol); }
    let end = output.iter().position(|&c| c == 0).unwrap_or(output.len());
    Ok(String::from_utf16_lossy(&output[..end]))
}

fn send(socket: &mut WebSocket<TcpStream>, value: Value) -> Result<(), Failure> {
    socket.send(Message::Text(value.to_string().into())).map_err(|_| Failure::Offline)
}

fn receive(socket: &mut WebSocket<TcpStream>) -> Result<Value, Failure> {
    for _ in 0..8 {
        match socket.read().map_err(|_| Failure::Offline)? {
            Message::Text(text) => return serde_json::from_str(&text).map_err(|_| Failure::Protocol),
            Message::Close(frame) => {
                return Err(if frame.is_some_and(|frame| u16::from(frame.code) == 4009) {
                    Failure::Authentication
                } else {
                    Failure::Protocol
                });
            }
            Message::Ping(_) | Message::Pong(_) => { socket.flush().map_err(|_| Failure::Offline)?; }
            _ => return Err(Failure::Protocol),
        }
    }
    Err(Failure::Protocol)
}

fn read_status(port: u16, password: &str) -> Result<Option<Recording>, Failure> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let timeout = Duration::from_millis(1500);
    let stream = TcpStream::connect_timeout(&address, timeout).map_err(|_| Failure::Offline)?;
    stream.set_read_timeout(Some(timeout)).and_then(|_| stream.set_write_timeout(Some(timeout)))
        .map_err(|_| Failure::Offline)?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(64 * 1024))
        .max_frame_size(Some(64 * 1024));
    let (mut socket, _) = tungstenite::client::client_with_config(format!("ws://{address}/"), stream, Some(config))
        .map_err(|_| Failure::Protocol)?;
    let hello = receive(&mut socket)?;
    if hello["op"] != 0 { return Err(Failure::Protocol); }
    let mut identify = json!({ "op": 1, "d": { "rpcVersion": 1, "eventSubscriptions": 0 } });
    if let Some(authentication) = hello["d"]["authentication"].as_object() {
        if password.is_empty() { return Err(Failure::Authentication); }
        let salt = authentication.get("salt").and_then(Value::as_str).ok_or(Failure::Protocol)?;
        let challenge = authentication.get("challenge").and_then(Value::as_str).ok_or(Failure::Protocol)?;
        let secret = digest_base64(format!("{password}{salt}").as_bytes())?;
        identify["d"]["authentication"] = digest_base64(format!("{secret}{challenge}").as_bytes())?.into();
    }
    send(&mut socket, identify)?;
    if receive(&mut socket)?["op"] != 2 { return Err(Failure::Protocol); }
    send(&mut socket, json!({ "op": 6, "d": { "requestType": "GetRecordStatus", "requestId": "record-status" } }))?;
    let response = receive(&mut socket)?;
    let data = &response["d"];
    if response["op"] != 7 || data["requestId"] != "record-status" || data["requestStatus"]["result"] != true {
        return Err(Failure::Protocol);
    }
    let status = &data["responseData"];
    let active = status["outputActive"].as_bool().ok_or(Failure::Protocol)?;
    if !active { return Ok(None); }
    Ok(Some(Recording {
        elapsed_ms: status["outputDuration"].as_u64().ok_or(Failure::Protocol)?,
        paused: status["outputPaused"].as_bool().ok_or(Failure::Protocol)?,
        measured: Instant::now(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn transitions_play_pause_and_end() {
        use super::*;
        let socket = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        let server=std::thread::spawn(move||{
            for (active,paused,duration) in [(true,false,4000),(true,true,5000),(true,false,6000),(false,false,0)] {
                let (stream,_) = socket.accept().unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut ws=tungstenite::accept(stream).unwrap();
                send(&mut ws,json!({"op":0,"d":{}})).unwrap();
                assert_eq!(receive(&mut ws).unwrap()["op"],1);
                send(&mut ws,json!({"op":2,"d":{"negotiatedRpcVersion":1}})).unwrap();
                let request=receive(&mut ws).unwrap();
                send(&mut ws,json!({"op":7,"d":{"requestId":request["d"]["requestId"],"requestStatus":{"result":true},
                    "responseData":{"outputActive":active,"outputPaused":paused,"outputDuration":duration}}})).unwrap();
            }
        });
        for (expected,seconds) in [(false,4),(true,5),(false,6)]{
            let current=read_status(port,"").unwrap().unwrap();
            assert_eq!((current.paused,current.elapsed_ms),(expected,seconds*1000));
        }
        assert!(read_status(port,"").unwrap().is_none());
        server.join().unwrap();
    }
    #[test]
    fn queries_recording_status_from_server() {
        use super::*;
        let socket = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (stream, _) = socket.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            send(&mut ws, json!({"op": 0, "d": {"authentication": {
                "salt": "salt", "challenge": "challenge"
            }}})).unwrap();
            let id = receive(&mut ws).unwrap();
            assert_eq!(id["op"], 1);
            let secret = digest_base64(b"test-onlysalt").unwrap();
            assert_eq!(id["d"]["authentication"], digest_base64(format!("{secret}challenge").as_bytes()).unwrap());
            send(&mut ws, json!({"op": 2, "d": {"negotiatedRpcVersion": 1}})).unwrap();
            let request = receive(&mut ws).unwrap();
            assert_eq!(request["d"]["requestType"], "GetRecordStatus");
            send(&mut ws, json!({"op": 7, "d": {
                "requestId": request["d"]["requestId"], "requestStatus": {"result": true},
                "responseData": {"outputActive": true, "outputPaused": true, "outputDuration": 67000}
            }})).unwrap();
        });
        let recording = super::read_status(port, "test-only").expect("OBS request succeeds").expect("active OBS recording");
        assert_eq!(recording.elapsed_ms, 67_000);
        assert!(recording.paused);
        server.join().unwrap();
    }
}
