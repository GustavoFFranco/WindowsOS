//! Shared host for the WindowsOS library, drafts, focus sessions and desktop widgets.
//! stdin and stdout belong to this child only. Remote sites have no IPC bridge.
use super::*;
#[path = "gallery.rs"]
mod gallery;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
};
use windows::{
    Win32::System::Threading::GetCurrentThreadId,
    Win32::UI::WindowsAndMessaging::{MB_OK, MessageBoxW, PostThreadMessageW},
    core::{HSTRING, w},
};

pub(crate) const WM_STUDIO: u32 = WM_APP + 200;

struct Host {
    child: Child,
    send: Sender<Value>,
    events: Receiver<Value>,
    last: Value,
}
struct Context {
    id: String,
    profile: String,
    task: String,
    level: u8,
    focus: u64,
    rest: u64,
}
impl Context {
    fn parse(data: &Value) -> Self {
        Self {
            id: data["id"].as_str().unwrap_or("default").chars().take(64).collect(),
            profile: data["name"].as_str().unwrap_or_default().chars().take(55).collect(),
            task: data["task"].as_str().unwrap_or_default().chars().take(200).collect(),
            level: data["level"].as_u64().filter(|v| *v <= 2).unwrap_or(1) as u8,
            focus: data["focus"].as_u64().unwrap_or(25).clamp(1, 180),
            rest: data["rest"].as_u64().unwrap_or(5).clamp(1, 60),
        }
    }

    // Users can start from the native widget without ever opening the companion.
    fn load() -> Self {
        let path = crate::apps::config_path().with_file_name("studio").join("studio.json");
        let data = std::fs::File::open(path)
            .ok()
            .filter(|f| f.metadata().is_ok_and(|m| m.len() <= 1_500_000))
            .and_then(|f| serde_json::from_reader::<_, Value>(std::io::BufReader::new(f)).ok())
            .unwrap_or_default();
        let index = data["active"].as_u64().unwrap_or_default() as usize;
        Self::parse(&data["profiles"][index])
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Day {
    date: String,
    sessions: std::collections::BTreeMap<String, (u32, u64)>,
}

impl Day {
    fn today(&mut self) {
        let date = chrono::Local::now().date_naive().to_string();
        if self.date != date {
            self.date = date;
            self.sessions.clear();
        }
    }
}

thread_local! {
    static HOST:RefCell<Option<Host>>=const { RefCell::new(None) };
    static CONTEXT: RefCell<Context> = RefCell::new(Context::load());
    static DAY: RefCell<Day> = RefCell::new(read_data("focus-day.json"));
    static SYSTEM_FOCUS: Cell<Option<(Instant, Option<bool>)>> = const { Cell::new(None) };
    static BOOT:Cell<bool>=const{Cell::new(false)};
}
fn start(page: &str) -> std::io::Result<Host> {
    let root = crate::apps::config_path().with_file_name(if cfg!(test) && page == "test" {
        "studio-test"
    } else {
        "studio"
    });
    std::fs::create_dir_all(&root)?;
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.clone())
        .join("WindowsOS")
        .join(concat!("Studio-", env!("CARGO_PKG_VERSION")));
    std::fs::create_dir_all(&dir)?;
    macro_rules! install {
        ($($name:literal),+) => {$({
            let path=dir.join($name);
            let bytes=include_bytes!(concat!("../../target/studio/",$name));
            if std::fs::read(&path).ok().as_deref()!=Some(bytes.as_slice()){
                std::fs::write(&path,bytes)?;
            }
        })+}
    }
    install!(
        "Studio.exe",
        "Microsoft.Web.WebView2.Core.dll",
        "Microsoft.Web.WebView2.WinForms.dll",
        "WebView2Loader.dll",
        "LICENSE.txt",
        "NOTICE.txt"
    );
    let mut child = Command::new(dir.join("Studio.exe"))
        .current_dir(&dir)
        .arg(root)
        .arg(page)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (send, rx) = mpsc::channel::<Value>();
    let (tx, events) = mpsc::channel();
    std::thread::Builder::new().name("studio-out".into()).spawn(move || {
        for v in rx {
            if writeln!(input, "{v}").is_err() {
                break;
            }
        }
    })?;
    let reply = send.clone();
    let ui = unsafe { GetCurrentThreadId() };
    std::thread::Builder::new().name("studio-in".into()).spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                #[cfg(test)]
                if line.starts_with("FAIL ") {
                    eprintln!("Studio: {line}");
                }
                continue;
            };
            if v["op"] == "study" {
                let _ = reply.send(crate::notecraft::study(&v));
            } else if tx.send(v).is_err() {
                break;
            } else {
                // Wake the UI immediately. Its regular tick also drains the queue after modal menus.
                unsafe { let _ = PostThreadMessageW(ui, WM_STUDIO, Default::default(), Default::default()); }
            }
        }
    })?;
    Ok(Host {
        child,
        send,
        events,
        last: Value::Null,
    })
}

pub(crate) fn open(page: &str) {
    HOST.with_borrow_mut(|h| {
        if let Some(host) = h
            && matches!(host.child.try_wait(), Ok(None))
        {
            let _ = host.send.send(json!({"op":"open","page":page}));
            return;
        }
        gallery::reset();
        desktop::set_custom_focus(false);
        match start(page) {
            Ok(host) => *h = Some(host),
            Err(e) if page != "background" => unsafe {
                MessageBoxW(
                    None,
                    &HSTRING::from(format!("Não foi possível abrir o painel do WindowsOS. {e}")),
                    w!("WindowsOS"),
                    MB_OK,
                );
            },
            _ => {}
        }
    });
}
pub(super) fn duration(rest: bool) -> u64 {
    CONTEXT.with_borrow(|c| if rest { c.rest } else { c.focus })
}
pub(super) fn profile() -> String {
    CONTEXT.with_borrow(|c| c.profile.clone())
}
pub(super) fn level() -> u8 {
    CONTEXT.with_borrow(|c| c.level)
}

pub(super) fn complete(total: Duration) {
    DAY.with_borrow_mut(|day| {
        day.today();
        let key = CONTEXT.with_borrow(|c| c.id.clone());
        let (sessions, minutes) = day.sessions.entry(key).or_default();
        *sessions = sessions.saturating_add(1);
        *minutes = minutes.saturating_add(total.as_secs() / 60);
        if write_data("focus-day.json", day).is_err() {
            HOST.with_borrow(|host| {
                if let Some(host) = host {
                    let _ = host
                        .send
                        .send(json!({"op":"error","text":"Não foi possível salvar o resumo de hoje."}));
                }
            });
        }
    });
}

// Windows focus sessions and Do Not Disturb are independent. Only read the former.
fn system_focus() -> Option<bool> {
    use windows::UI::Shell::FocusSessionManager;
    if let Some((at, active)) = SYSTEM_FOCUS.get()
        && at.elapsed() < Duration::from_secs(15)
    {
        return active;
    }
    let active = FocusSessionManager::IsSupported()
        .ok()
        .filter(|v| *v)
        .and_then(|_| FocusSessionManager::GetDefault().ok()?.IsFocusActive().ok());
    SYSTEM_FOCUS.set(Some((Instant::now(), active)));
    active
}

fn apply_context(event: &Value) {
    let mut next = Context::parse(event);
    // The legacy IPC keys are kept for existing clients and test tools.
    next.profile = event["profile"].as_str().unwrap_or_default().chars().take(55).collect();
    next.focus = event["minutes"].as_u64().unwrap_or(25).clamp(1, 180);
    let changed = CONTEXT.with_borrow(|c| c.id != next.id);
    if changed && POMODORO.get().is_some() && CONTEXT.with_borrow(|c| !c.id.is_empty()) {
        return;
    }
    if changed {
        DONE.set(false);
        ALERT.set(None);
    }
    CONTEXT.replace(next);
    timer_changed();
}

#[cfg(test)]
#[test]
fn focus_phases_and_profile_settings() {
    let start = Instant::now();
    let legacy = Context::parse(&json!({"focus":999,"rest":0}));
    assert_eq!((legacy.focus, legacy.rest, legacy.level), (180, 1, 1));
    CONTEXT.replace(Context::parse(&json!({"id":"test","focus":50,"rest":10,"level":2})));
    assert!(change_timer("start", start));
    assert_eq!(quiet_level(), 2);
    assert!(!change_timer("rest", start));
    let paused_at = start + Duration::from_secs(30);
    assert!(change_timer("hold", paused_at));
    assert_eq!(quiet_level(), 0);
    assert!(!change_timer("hold", paused_at));
    assert!(change_timer("add", paused_at));
    let resume_at = paused_at + Duration::from_secs(1200);
    let timer = POMODORO.get().unwrap();
    assert_eq!(timer.left(resume_at).as_secs(), 3270);
    assert_eq!(timer.total.as_secs(), 3300);
    assert!(change_timer("resume", resume_at));
    assert_eq!(quiet_level(), 2);
    assert!(change_timer("add", resume_at));
    assert_eq!(POMODORO.get().unwrap().left(resume_at).as_secs(), 3570);
    assert!(change_timer("stop", resume_at));
    assert_eq!(quiet_level(), 0);
    assert!(change_timer("rest", resume_at));
    assert_eq!(quiet_level(), 0);
    assert_eq!(POMODORO.get().unwrap().left(resume_at).as_secs(), 600);
    assert!(change_timer("stop", resume_at));
}

#[cfg(test)]
#[test]
#[ignore = "isolated profile and local Windows focus API"]
fn focus_daily_summary() {
    assert!(crate::apps::config_path().ends_with("focus-test-profile/ArcDockWin/pinned.txt"));
    unsafe {
        let _ =
            windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    DAY.replace(Day::default());
    apply_context(&json!({"id":"one","minutes":15,"rest":7,"level":1}));
    timer_action("start");
    let end = POMODORO.get().unwrap().ends;
    apply_context(&json!({"id":"one","minutes":15,"rest":7,"level":2}));
    assert_eq!(quiet_level(), 2);
    assert_eq!(POMODORO.get().unwrap().ends, end);
    timer_action("add");
    POMODORO.set(Some(Timer {
        ends: Instant::now(),
        ..POMODORO.get().unwrap()
    }));
    super::tick();
    super::tick();
    let msg = clock();
    println!("Foco do Windows (consulta) = {}", msg["systemFocus"]);
    assert_eq!(msg["suggestRest"], true);
    assert_eq!(msg["minutes"], 20);
    assert_eq!(msg["sessions"], 1);
    assert_eq!(quiet_level(), 0);
    timer_action("rest");
    POMODORO.set(Some(Timer {
        ends: Instant::now(),
        ..POMODORO.get().unwrap()
    }));
    super::tick();
    assert_eq!(clock()["suggestRest"], false);
    assert_eq!(clock()["minutes"], 20);
    apply_context(&json!({"id":"two"}));
    assert_eq!(clock()["sessions"], 0);
    let mut saved: Day = read_data("focus-day.json");
    assert_eq!(saved.sessions["one"], (1, 20));
    saved.date.clear();
    saved.today();
    assert!(saved.sessions.is_empty());
}

fn clock() -> Value {
    let time = remaining();
    let timer = POMODORO.get();
    let status = if time.is_some() {
        timer_title()
    } else if !DONE.get() {
        "Pronto para começar"
    } else if LAST_REST.get() {
        "Intervalo concluído"
    } else {
        "Foco concluído"
    };
    let (sessions, minutes) = DAY.with_borrow_mut(|day| {
        day.today();
        CONTEXT.with_borrow(|c| day.sessions.get(&c.id).copied().unwrap_or_default())
    });
    let task = CONTEXT.with_borrow(|c| c.task.clone());
    json!({"op":"clock", "time":time, "status":status, "profile":profile(), "focus":duration(false),
        "rest":duration(true), "game":crate::game::active(), "gameScreen":crate::game::suspended_display(),
        "level":level(), "task":task,
        "paused":timer_paused(), "onBreak":timer.is_some_and(|t|t.rest),
        "total":timer.map(|t| t.total.as_secs()), "sessions":sessions, "minutes":minutes,
        "systemFocus":system_focus(), "suggestRest":DONE.get() && !LAST_REST.get()})
}
#[cfg(test)]
#[test]
#[ignore = "Windows desktop, local WebView2, disposable profile"]
fn companion_smoke() {
    assert!(crate::apps::config_path().ends_with("studio-profile/ArcDockWin/pinned.txt"));
    let mut h = start("test").unwrap();
    let mut commands = vec![];
    let start = Instant::now();
    loop {
        commands.extend(h.events.try_iter());
        if let Some(status) = h.child.try_wait().unwrap() {
            assert!(status.success(), "Studio returned {status}");
            break;
        }
        if start.elapsed() > Duration::from_secs(35) {
            let _ = h.child.kill();
            panic!("No response from Studio")
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    commands.extend(h.events.try_iter());
    assert!(
        commands
            .iter()
            .any(|v| v["op"] == "timer" && v["profile"] == "Inglês" && v["action"] == "context")
    );
    assert!(commands.iter().any(|v| v["action"] == "start"));
    assert!(commands.iter().any(|v| v["action"] == "hold"));
    assert!(commands.iter().any(|v| v["action"] == "add"));
    assert!(commands.iter().any(|v| v["action"] == "resume"));
    assert!(
        commands
            .iter()
            .any(|v| v["action"] == "context" && v["level"] == 2 && v["minutes"] == 50)
    );
    assert!(commands.iter().any(|v| v["action"] == "stop"));
    let visibility: Vec<_> = commands.iter().filter(|v| v["op"] == "focus-widget")
        .map(|v| v["on"].as_bool().unwrap()).collect();
    assert_eq!(visibility, [true, false]);
}

pub(crate) fn tick() {
    if !BOOT.replace(true)
        && HOST.with_borrow(Option::is_none)
        && crate::apps::config_path()
            .with_file_name("studio")
            .join("studio-pinned")
            .exists()
    {
        open("background")
    }
    let events = HOST.with_borrow_mut(|h| {
        if let Some(host) = h {
            if matches!(host.child.try_wait(), Ok(None)) {
                return host.events.try_iter().take(32).collect::<Vec<_>>();
            }
            *h = None;
            gallery::reset();
            desktop::set_custom_focus(false);
        }
        vec![]
    });
    for event in events {
        let action = event["action"].as_str().unwrap_or_default();
        match event["op"].as_str() {
            Some("timer") if action == "context" => {
                apply_context(&event);
            }
            Some("timer") => timer_action(action),
            Some("focus-widget") => desktop::set_custom_focus(event["on"].as_bool().unwrap_or(false)),
            Some("native") => open_page(match action {
                "photos"=>PHOTO, "tasks"=>TASKS, "note"=>NOTES, "calendar"=>AGENDA,
                "weather"=>WEATHER, "battery"=>BATTERY, "sidebar"=>BACK, _=>DESKTOP,
            }),
            Some("gallery") => gallery::event(&event),
            _ => {}
        }
    }
    gallery::tick();
    publish_clock();
}

pub(super) fn publish_clock() {
    HOST.with_borrow_mut(|h| {
        if let Some(host) = h {
            let msg = clock();
            if msg != host.last {
                let _ = host.send.send(msg.clone());
                host.last = msg
            }
        }
    });
}
