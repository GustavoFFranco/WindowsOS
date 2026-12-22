//! Activity detection is opt-in. The worker returns only a state and a known app label.
use std::{
    cell::RefCell,
    collections::HashSet,
    path::Path,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM},
        Media::Audio::*,
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance},
            Variant::VARIANT,
        },
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::{BOOL, Interface},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Mic(&'static str),
    Chat,
    Voice(&'static str),
    Recording,
    Call(&'static str),
    Approval,
}
impl State {
    fn describe(self) -> (u16, String) {
        match self {
            Self::Mic(name) => (0xE720, format!("Mic · {name}")),
            Self::Voice(name) => (0xE720, format!("Voz · {name}")),
            Self::Chat => (0xE8BD, "ChatGPT".into()),
            Self::Approval => (0xE7BA, "ChatGPT · Atenção".into()),
            Self::Recording => (0xE7C8, "Gravando".into()),
            Self::Call(name) => (0xE717, format!("Ligação · {name}")),
        }
    }
}
type Options = (bool, bool);

// Track only the numeric identity of a browser with a confirmed activity. If
// UI Automation misses a sample we may retry the same HWND/PID, never another tab
// or process chosen using page contents.
#[derive(Clone, Copy)]
struct WebSession {
    hwnd: isize,
    pid: u32,
    last_seen: Instant,
}
impl WebSession {
    fn valid(self, now: Instant) -> bool {
        now.saturating_duration_since(self.last_seen) < Duration::from_secs(5)
    }
}
#[derive(Default)]
struct Reading {
    calls: Vec<CallWindow>,
    state: Option<State>,
    web: Option<WebSession>,
}
#[derive(Default)]
struct Monitor {
    calls: CallScan,
    options: Options,
    current: Option<(State, Instant)>,
    pending: Option<Receiver<Reading>>,
    web: Option<WebSession>,
    last: Option<Instant>,
    missed: u8,
}
thread_local! { static WATCH: RefCell<Monitor> = RefCell::default(); }
pub fn badge() -> Option<(u16, String, String)> {
    let (state, began) = WATCH.with_borrow(|s| s.current)?;
    let (icon, title) = state.describe();
    let s = began.elapsed().as_secs();
    let clock = match state {
        State::Approval => "Revisar".into(),
        State::Chat => "•••".into(),
        _ => format!("{:02}:{:02}", s / 60, s % 60),
    };
    Some((icon, title, clock))
}
pub fn tint() -> Option<[f32; 3]> {
    let (state, _) = WATCH.with_borrow(|s| s.current)?;
    Some(match state {
        State::Recording | State::Approval => [1., 0.38, 0.37],
        State::Chat => [0.72, 0.63, 1.],
        State::Call(_) | State::Voice(_) => [0.32, 0.94, 0.58],
        State::Mic(_) => [1., 0.73, 0.27],
    })
}
pub fn active() -> bool {
    WATCH.with_borrow(|s| s.current.is_some())
}

impl Monitor {
    fn accept(&mut self, next: Option<State>) {
        // UI Automation can miss multiple probes while a window is changing
        // focus. Keep the original start instant for up to two missing samples.
        if next.is_none() && self.missed < 2 && matches!(self.current, Some((State::Call(_) | State::Recording, _))) {
            self.missed += 1;
            return;
        }
        self.missed = 0;
        if self.current.map(|v| v.0) != next {
            self.current = next.map(|v| (v, Instant::now()));
        }
    }
}
pub fn tick() {
    let cfg = if crate::game::active()
        || !crate::config::topbar_enabled()
        || !crate::config::module_on(crate::config::Module::Island)
    {
        (false, false)
    } else {
        (crate::config::watch_chat(), crate::config::watch_voice())
    };
    let redraw = WATCH.with_borrow_mut(|s| {
        let had = s.current.is_some();
        if s.options != cfg {
            s.options = cfg;
            s.web = None;
            s.calls = CallScan::default();
            s.missed = 0;
            s.current = None;
            s.last = None;
            // Drain a previous job before starting another one. Discard its result.
        }
        if cfg == (false, false) {
            s.pending = None;
            return had;
        }
        if let Some(rx) = &s.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    if s.last.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) {
                        s.current = None;
                    }
                    return had;
                }
                result => {
                    s.pending = None;
                    if s.last.is_some() {
                        let reading = result.unwrap_or_default();
                        s.web = reading.web;
                        let native = s.calls.update(reading.calls);
                        s.accept(reading.state.max(native));
                    }
                }
            }
        }
        let confirmed = s.calls.confirmed.map(|(w, _)| w);
        let web = s.web.filter(|session| session.valid(Instant::now()));
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("island-activity".into())
            .spawn(move || {
                crate::bluetooth::mta();
                let _ = tx.send(probe(cfg, web, confirmed));
            })
            .is_ok()
        {
            s.pending = Some(rx);
            s.last = Some(Instant::now());
        }
        had || s.current.is_some()
    });
    if redraw {
        crate::topbar::island_changed();
        crate::panel::notify(crate::island_alerts::WM_NOTICE, 0);
    }
}

fn app(path: &str) -> Option<&'static str> {
    let file = Path::new(path).file_name()?.to_str()?.to_ascii_lowercase();
    match file.as_str() {
        "soundrec.exe" | "soundrecorder.exe" | "voicerecorder.exe" => Some("Gravador"),
        "audacity.exe" => Some("Audacity"),
        "whatsapp.exe" | "whatsapp.root.exe" => Some("WhatsApp"),
        "discord.exe" | "discordptb.exe" => Some("Discord"),
        "teams.exe" | "ms-teams.exe" => Some("Teams"),
        "zoom.exe" | "cpthost.exe" => Some("Zoom"),
        "telegram.exe" => Some("Telegram"),
        "chatgpt.exe" | "chatgpt classic.exe" => Some("ChatGPT"),
        _ => None,
    }
}

// No audio streams are opened. Session state is independent of audio samples.
fn sessions(flow: EDataFlow) -> windows::core::Result<HashSet<&'static str>> {
    unsafe {
        let mut names = HashSet::new();
        let mm: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = mm.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        for n in 0..devices.GetCount()? {
            let Ok(device) = devices.Item(n) else { continue };
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let Ok(list) = manager.GetSessionEnumerator() else { continue };
            for i in 0..list.GetCount().unwrap_or_default() {
                let Ok(session) = list.GetSession(i) else { continue };
                if session.GetState().ok() != Some(AudioSessionStateActive) {
                    continue;
                }
                if let Ok(pid) = session.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId())
                    && let Some(name) = app(&crate::apps::process_path(pid))
                {
                    names.insert(name);
                }
            }
        }
        Ok(names)
    }
}
fn microphone(name: &'static str, output: bool) -> State {
    match name {
        "Gravador" => State::Recording,
        "Audacity" => State::Mic(name),
        _ if output => State::Voice(name),
        _ => State::Mic(name),
    }
}

unsafe extern "system" fn collect(hwnd: HWND, lp: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd).as_bool() {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let items = &mut *(lp.0 as *mut Vec<(HWND, u32)>);
            items.push((hwnd, pid));
        }
    }
    BOOL(1)
}

fn button(ui: &IUIAutomation, root: &IUIAutomationElement, names: &[&str]) -> windows::core::Result<bool> {
    unsafe {
        let kind = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
        let label = |name: &str| ui.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(name));
        let mut any = label(names[0])?;
        for &name in &names[1..] {
            any = ui.CreateOrCondition(&any, &label(name)?)?;
        }
        let filter = ui.CreateAndCondition(&kind, &any)?;
        let Ok(found) = root.FindFirst(TreeScope_Descendants, &filter) else { return Ok(false) };
        Ok(found.CurrentIsEnabled()?.as_bool() && !found.CurrentIsOffscreen()?.as_bool())
    }
}
// Shared desktop clients can also host Codex. A generic Stop button alone
// is never a signal, even if the process is named ChatGPT.
const CHAT_MODES: &[&str] = &[
    "Alternar modo, modo atual: ChatGPT",
    "Alternar modo, modo atual: ChatGPT Work",
    "Switch mode, current mode: ChatGPT",
    "Switch mode, current mode: ChatGPT Work",
    "Selecionar modelo do ChatGPT",
    "Select ChatGPT model",
];
const RECORDING: &[&str] = &["Pausar gravação", "Pause recording", "Parar gravação", "Stop recording"];
fn browser(path: &str) -> bool {
    matches!(
        Path::new(path).file_name().and_then(|v| v.to_str()).unwrap_or_default().to_ascii_lowercase().as_str(),
        "msedge.exe" | "chrome.exe" | "brave.exe" | "firefox.exe" | "opera.exe" | "vivaldi.exe"
    )
}

const ANSWERING: &[&str] = &[
    "Stop generating",
    "Stop streaming",
    "Interromper geração",
    "Parar de gerar",
    "Parar geração",
    "Interromper resposta",
    "Parar de responder",
];
const HANG_UP: &[&str] = &[
    "End call",
    "Hang up",
    "Leave call",
    "Disconnect voice",
    "Encerrar chamada",
    "Finalizar chamada",
    "Desligar chamada",
    "Sair da chamada",
    "Encerrar ligação",
    "Leave meeting",
    "Sair da reunião",
];
const PERMISSION: &[&str] =
    &["Allow once", "Allow this action", "Permitir uma vez", "Permitir esta ação", "Aprovar ação"];
fn web_controls(mut inspect: impl FnMut() -> Option<State>, retry: bool) -> Option<State> {
    // A browser can replace its accessibility tree as the media status changes.
    // Retry on the worker only after a previously confirmed activity disappears.
    let state = inspect();
    if state.is_some() || !retry {
        return state;
    }
    std::thread::sleep(Duration::from_millis(125));
    inspect()
}

// Some communication clients take several seconds to traverse their UI tree.
// A single in-flight native lookup must not block web, recorder or chat updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CallWindow {
    hwnd: isize,
    pid: u32,
    name: &'static str,
}

#[derive(Default)]
struct CallScan {
    pending: Option<Receiver<Option<CallWindow>>>,
    confirmed: Option<(CallWindow, Instant)>,
}

impl CallScan {
    fn update(&mut self, candidates: Vec<CallWindow>) -> Option<State> {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => (),
                result => {
                    self.pending = None;
                    self.confirmed = result.ok().flatten().map(|w| (w, Instant::now()));
                }
            }
        }
        self.confirmed =
            self.confirmed.filter(|(w, seen)| candidates.contains(w) && seen.elapsed() < Duration::from_secs(5));
        if self.pending.is_none() && !candidates.is_empty() {
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("island-calls".into())
                .spawn(move || {
                    crate::bluetooth::mta();
                    let found = automation().and_then(|ui| {
                        candidates.into_iter().find(|w| {
                            let hwnd = HWND(w.hwnd as *mut _);
                            let mut pid = 0;
                            unsafe {
                                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                                if pid != w.pid || !IsWindowVisible(hwnd).as_bool() {
                                    return false;
                                }
                                let Ok(root) = ui.ElementFromHandle(hwnd) else { return false };
                                button(&ui, &root, HANG_UP).unwrap_or(false)
                            }
                        })
                    });
                    let _ = tx.send(found);
                })
                .is_ok()
            {
                self.pending = Some(rx);
            }
        }
        self.confirmed.map(|(w, _)| State::Call(w.name))
    }
}

fn automation() -> Option<IUIAutomation> {
    let ui: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL).ok()? };
    if let Ok(ui2) = ui.cast::<IUIAutomation2>() {
        unsafe {
            let _ = ui2.SetConnectionTimeout(400);
            let _ = ui2.SetTransactionTimeout(500);
        }
    }
    Some(ui)
}

fn probe((chat, voice): Options, previous: Option<WebSession>, confirmed: Option<CallWindow>) -> Reading {
    let capture = if voice { sessions(eCapture).unwrap_or_default() } else { HashSet::new() };
    let output = if capture.is_empty() { HashSet::new() } else { sessions(eRender).unwrap_or_default() };
    let mut best = capture.iter().map(|&name| microphone(name, output.contains(name))).max();
    let mut visible = Vec::<(HWND, u32)>::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut visible as *mut _ as isize));
    }
    let mut processes = std::collections::HashMap::new();
    let foreground = unsafe { GetForegroundWindow() };
    // A known call or recording can outlive a focus change. Only recheck the
    // same process and window, while its standard controls remain available.
    let mut web_session = previous;
    let mut calls = Vec::new();
    let Some(ui) = automation() else {
        return Reading { state: best, web: web_session, calls };
    };
    for (hwnd, pid) in visible {
        let path = processes.entry(pid).or_insert_with(|| crate::apps::process_path(pid));
        let known = previous.is_some_and(|w| w.hwnd == hwnd.0 as isize && w.pid == pid);
        if voice && (hwnd == foreground || known) && browser(path) {
            let state = web_controls(
                || {
                    let root = unsafe { ui.ElementFromHandle(hwnd) }.ok()?;
                    if button(&ui, &root, HANG_UP).unwrap_or(false) {
                        Some(State::Call("Web"))
                    } else {
                        button(&ui, &root, RECORDING).unwrap_or(false).then_some(State::Recording)
                    }
                },
                known,
            );
            if state.is_some()
                && (web_session.is_none()
                    || hwnd == foreground
                    || known && web_session.is_some_and(|w| w.hwnd == hwnd.0 as isize))
            {
                web_session = Some(WebSession { hwnd: hwnd.0 as isize, pid, last_seen: Instant::now() });
            }
            best = best.max(state);
            continue;
        }
        let Some(name) = app(path) else {
            continue;
        };
        let is_chat = name == "ChatGPT";
        if (is_chat && !chat) || (!is_chat && !voice) || name == "Audacity" {
            continue;
        }
        if !is_chat && name != "Gravador" {
            let target = CallWindow { hwnd: hwnd.0 as isize, pid, name };
            if hwnd == foreground || capture.contains(name) || Some(target) == confirmed {
                calls.push(target);
            }
            continue;
        }
        let classic = path.to_ascii_lowercase().contains("openai.chatgpt-desktop_");
        if is_chat && !classic {
            let mut title = [0u16; 64];
            let len = unsafe { GetWindowTextW(hwnd, &mut title) } as usize;
            if !matches!(String::from_utf16_lossy(&title[..len]).as_str(), "ChatGPT" | "ChatGPT Work") {
                continue;
            }
        }
        let Ok(root) = (unsafe { ui.ElementFromHandle(hwnd) }) else { continue };
        let has = |names: &[&str]| button(&ui, &root, names).unwrap_or(false);
        let state = if is_chat {
            if has(&["Alternar modo, modo atual: Codex", "Switch mode, current mode: Codex"]) {
                continue;
            }
            let chat_mode = has(CHAT_MODES);
            if has(ANSWERING) || (chat_mode && has(&["Parar", "Stop"])) {
                Some(State::Chat)
            } else if has(PERMISSION)
                && (chat_mode || has(&["Start voice mode", "Iniciar modo de voz", "Usar modo de voz", "Voice mode"]))
            {
                Some(State::Approval)
            } else {
                None
            }
        } else {
            has(RECORDING).then_some(State::Recording)
        };
        best = best.max(state);
    }
    Reading { state: best, web: web_session, calls }
}

#[cfg(test)]
#[test]
#[ignore = "manual live desktop run, isolated profile only"]
fn live_check() {
    let profile = std::env::var("APPDATA").unwrap();
    assert!(Path::new(&profile).ends_with("windowsos-live-profile"));
    let seconds = std::env::var("WINDOWSOS_LIVE_SECS").unwrap().parse::<u64>().unwrap().min(300);
    crate::config::set_watch_chat(true);
    crate::config::set_watch_voice(true);
    crate::config::set_topbar_enabled(true);
    crate::config::set_module_on(crate::config::Module::Island, true);
    crate::config::set_pause_for_games(true);
    if let Ok(path) = std::env::var("WINDOWSOS_LIVE_GAME") {
        crate::config::set_game_paths(&[path]);
    }
    let start = Instant::now();
    let mut previous = None;
    while start.elapsed().as_secs() < seconds {
        crate::game::refresh();
        tick();
        let frame = (crate::game::active(), WATCH.with_borrow(|m| m.current.map(|pair| pair.0)));
        if previous != Some(frame) {
            println!("{:.2}s game={} activity={:?}", start.elapsed().as_secs_f32(), frame.0, frame.1);
            previous = Some(frame);
        }
        if frame.0 {
            assert!(!active());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slow_call_client_does_not_interrupt_other_indicators() {
        let target = CallWindow { hwnd: 2, pid: 3, name: "Teams" };
        let (tx, rx) = mpsc::channel();
        let mut m = Monitor::default();
        m.calls.pending = Some(rx);
        m.accept(Some(State::Recording));
        let start = m.current;
        for _ in 0..8 {
            let native = m.calls.update(vec![target]);
            m.accept(Some(State::Recording).max(native));
            assert_eq!(m.current, start);
        }
        // Late results for a window which has already closed must be discarded.
        tx.send(Some(target)).unwrap();
        assert_eq!(m.calls.update(vec![]), None);
        assert!(m.calls.pending.is_none());
        assert!(m.calls.confirmed.is_none());
    }
    #[test]
    fn retry_web_only_when_already_confirmed() {
        let mut calls = 0;
        let mut inspect = || {
            calls += 1;
            (calls == 2).then_some(State::Recording)
        };
        assert_eq!(web_controls(&mut inspect, true), Some(State::Recording));
        assert_eq!(calls, 2);
        let now = Instant::now();
        let prior = WebSession { hwnd: 1, pid: 2, last_seen: now };
        assert!(prior.valid(now + Duration::from_secs(2)));
        assert!(!prior.valid(now + Duration::from_secs(5)));
        let mut checks = 0;
        assert_eq!(
            web_controls(
                || {
                    checks += 1;
                    None
                },
                false
            ),
            None
        );
        assert_eq!(checks, 1);
    }
    #[test]
    fn intermittent_button_visibility_keeps_the_timer() {
        let mut m = Monitor::default();
        for state in [State::Call("Web"), State::Recording] {
            m.accept(Some(state));
            let start = m.current;
            m.accept(None);
            m.accept(None);
            assert_eq!(m.current, start);
            m.accept(Some(state));
            assert_eq!(m.current, start);
            m.accept(None);
            m.accept(None);
            m.accept(None);
            assert_eq!(m.current, None);
        }
        m.accept(Some(State::Chat));
        m.accept(None);
        assert!(m.current.is_none());
    }
    #[test]
    fn mic_use_is_not_a_call() {
        assert_eq!(app(r"C:\Tools\whatsapp.root.exe"), Some("WhatsApp"));
        assert_eq!(app("codex.exe"), None);
        assert_eq!(app("ChatGPT Classic.exe"), Some("ChatGPT"));
        assert!(browser("msedge.exe"));
        assert!(!browser("codex.exe"));
        assert!(!ANSWERING.contains(&"Parar"));
        assert_eq!(app("browser.exe"), None);
        assert_eq!(microphone("Teams", false), State::Mic("Teams"));
        assert_eq!(microphone("Teams", true), State::Voice("Teams"));
        assert_eq!(microphone("Gravador", false), State::Recording);
        assert!(State::Call("Teams") > State::Voice("Teams"));
        assert!(State::Approval > State::Recording);
    }
    #[test]
    #[ignore = "requires the Windows desktop and UI Automation"]
    fn automation_observes_actions_without_invoking_them() {
        use windows::core::{HSTRING, w};
        // Each control belongs to a synthetic QA window. Only the worker calls UI Automation.
        unsafe {
            let host = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("WindowsOS QA"),
                WS_POPUP,
                30,
                60,
                180,
                102,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            for (n, title) in ["Stop generating", "Encerrar chamada", "Permitir uma vez"].iter().enumerate() {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("BUTTON"),
                    &HSTRING::from(*title),
                    WS_VISIBLE | WS_CHILD,
                    0,
                    34 * n as i32,
                    180,
                    34,
                    Some(host),
                    None,
                    None,
                    None,
                )
                .unwrap();
            }
            SetWindowPos(
                host,
                Some(HWND_BOTTOM),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE,
            )
            .unwrap();
            let id = host.0 as isize;
            let job = std::thread::spawn(move || {
                crate::bluetooth::mta();
                let ui: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL).unwrap();
                let root = ui.ElementFromHandle(HWND(id as *mut _)).unwrap();
                assert!(button(&ui, &root, ANSWERING).unwrap());
                assert!(button(&ui, &root, HANG_UP).unwrap());
                assert!(button(&ui, &root, PERMISSION).unwrap());
                assert!(!button(&ui, &root, &["Pausar gravação"]).unwrap());
            });
            let start = Instant::now();
            while !job.is_finished() && start.elapsed() < Duration::from_secs(8) {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            DestroyWindow(host).unwrap();
            assert!(job.is_finished());
            job.join().unwrap();
        }
    }
    #[test]
    #[ignore = "requires Windows Audio and UI Automation"]
    fn windows_session_probe() {
        crate::bluetooth::mta();
        assert!(sessions(eCapture).is_ok());
        assert!(sessions(eRender).is_ok());
        let _: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL).unwrap() };
    }
}
