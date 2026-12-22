//! Suspende as superfícies no monitor do jogo que está em primeiro plano.
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONULL, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};

thread_local! {
    static MONITOR: Cell<HMONITOR> = Cell::new(HMONITOR::default());
    static ISLAND_MONITOR: Cell<HMONITOR> = Cell::new(HMONITOR::default());
    static GAME_WINDOW: Cell<HWND> = Cell::new(HWND::default());
    static APP: RefCell<(isize, u32, String)> = const { RefCell::new((0, 0, String::new())) };
}

pub(crate) fn active() -> bool { !MONITOR.get().is_invalid() }

pub(crate) fn paused(monitor: HMONITOR) -> bool {
    active() && (MONITOR.get() == monitor || crate::config::game_all_screens())
}

// None with an active game means suspend on every display, including unknown displays.
pub(crate) fn suspended_display() -> Option<String> {
    if !active() || crate::config::game_all_screens() { None } else { display_name(MONITOR.get()) }
}

pub(crate) fn display_name(monitor: HMONITOR) -> Option<String> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool().then(|| {
        let length = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
        String::from_utf16_lossy(&info.szDevice[..length])
    })
}

pub(crate) fn displays() -> Vec<(HMONITOR, String, String)> {
    crate::topbar::monitors().into_iter()
        .take(if crate::config::bar_all_monitors() { usize::MAX } else { 1 })
        .enumerate().filter_map(|(i, (monitor, rect))| {
            let name = display_name(monitor)?;
            let display = name.rsplit("DISPLAY").next().unwrap_or_default();
            let label = format!("{} {display} · {} × {}{}", crate::i18n::tr("Monitor"),
                rect.right - rect.left, rect.bottom - rect.top,
                if i == 0 { " · Principal" } else { "" });
            Some((monitor, name, label))
        }).collect()
}

pub(crate) fn update_island_monitor() {
    let target = crate::config::game_island_monitor().and_then(|id| {
        displays().into_iter().find(|(_, name, _)| name == &id).map(|(monitor, _, _)| monitor)
    }).unwrap_or_default();
    ISLAND_MONITOR.set(target);
}

pub(crate) fn island_allowed(monitor: HMONITOR) -> bool {
    let target = ISLAND_MONITOR.get();
    !active() || target.is_invalid() || target == monitor
}

pub(crate) fn refresh() {
    let monitor = foreground_monitor().unwrap_or_default();
    if MONITOR.replace(monitor) != monitor {
        if !monitor.is_invalid() {
            crate::island_alerts::clear();
            crate::panel::close();
            crate::preview::dismiss();
            crate::tooltip::hide();
        }
        crate::topbar::game_mode_changed();
    }
}

fn foreground_monitor() -> Option<HMONITOR> {
    if !crate::config::pause_for_games() {
        GAME_WINDOW.set(HWND::default());
        return None;
    }
    unsafe {
        let mut window = GetForegroundWindow();
        if window.is_invalid() || IsIconic(window).as_bool() || !IsWindowVisible(window).as_bool() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == windows::Win32::System::Threading::GetCurrentProcessId() {
            window = GAME_WINDOW.get();
            if window.is_invalid() || IsIconic(window).as_bool() || !IsWindowVisible(window).as_bool() {
                return None;
            }
            GetWindowThreadProcessId(window, Some(&mut pid));
        }
        if pid == 0 { return None; }
        classify_window(window,pid)
    }
}

fn classify_window(window:windows::Win32::Foundation::HWND,pid:u32)->Option<HMONITOR> {
    unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
        if monitor.is_invalid() { return None; }
        let mut rect = RECT::default();
        GetWindowRect(window, &mut rect).ok()?;
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() { return None; }
        let bounds = info.rcMonitor;
        let fullscreen = fills_monitor(rect, bounds);
        let selected = crate::config::has_games() && APP.with_borrow_mut(|app| {
            let id = window.0 as isize;
            if (app.0, app.1) != (id, pid) { *app = (id, pid, crate::apps::process_path(pid)); }
            crate::config::is_game(&app.2)
        });
        // Explorer can own a foreground desktop window with exactly the monitor dimensions.
        let mut class = [0u16; 64];
        let n = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(window, &mut class) as usize;
        let desktop = matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd");
        let game = (fullscreen && !desktop) || selected;
        GAME_WINDOW.set(if game { window } else { HWND::default() });
        game.then_some(monitor)
    }
}

#[cfg(test)]
pub(crate) fn simulate_monitor(monitor:HMONITOR) {
    MONITOR.set(monitor);
    crate::topbar::game_mode_changed();
}

fn fills_monitor(rect: RECT, bounds: RECT) -> bool {
    rect.left.abs_diff(bounds.left) <= 2 && rect.right.abs_diff(bounds.right) <= 2
        && rect.top.abs_diff(bounds.top) <= 2 && rect.bottom.abs_diff(bounds.bottom) <= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore="requires a Windows desktop"]
    fn each_physical_monitor_accepts_a_borderless_window() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::w;
        use windows::Win32::UI::HiDpi::*;
        unsafe {
            let old=SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let screens=crate::topbar::monitors();
            assert!(!screens.is_empty());
            for &(screen,r) in &screens {
                let (width,height)=(r.right-r.left,r.bottom-r.top);
                let window=CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,w!("STATIC"),w!("WindowsOS QA"),WS_POPUP,
                    r.left,r.top,width,height,None,None,None,None).unwrap();
                assert_eq!(classify_window(window,std::process::id()),Some(screen));
                eprintln!("Game surface: {}x{} at {},{}",width,height,r.left,r.top);
                MONITOR.set(screen);
                assert!(paused(screen));
                for &(other,_) in &screens {if other!=screen {assert!(!paused(other));}}
                SetWindowPos(window,None,r.left+20,r.top+20,width-60,height-60,SWP_NOACTIVATE|SWP_NOZORDER).unwrap();
                assert!(classify_window(window,std::process::id()).is_none());
                MONITOR.set(HMONITOR::default());
                assert!(!paused(screen));
                DestroyWindow(window).unwrap();
            }
            if !old.is_invalid(){let _=SetThreadDpiAwarenessContext(old);}
        }
    }
    #[test]
    fn matches_borderless_window_on_secondary_display() {
        let monitor = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert!(fills_monitor(monitor, monitor));
        assert!(fills_monitor(RECT { left: -1919, ..monitor }, monitor));
        assert!(!fills_monitor(RECT { bottom: 1032, ..monitor }, monitor));
        assert!(!fills_monitor(RECT { right: 1920, ..monitor }, monitor));
    }
}
