//! Avisos temporários da ilha, alimentados pelos eventos do próprio WindowsOS.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub(crate) const WM_NOTICE: u32 = WM_APP + 182;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Battery,
    Accessory,
    LowBattery,
    Calendar,
    App,
    Network,
    Bluetooth,
    Volume,
    Weather,
    Performance,
    Example(crate::island_art::Art),
}

impl Kind {
    pub(crate) fn allowed_during_focus(self, level: u8) -> bool {
        match self {
            Self::App => level == 0,
            // Bateria baixa, retorno dos controles e prévias solicitadas pelo usuário.
            Self::LowBattery | Self::Volume | Self::Example(_) => true,
            _ => level < 2,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Notice {
    pub kind: Kind,
    pub title: String,
    pub value: String,
    pub detail: Option<String>,
}

impl Notice {
    pub(crate) fn glyph(&self) -> u16 {
        match self.kind {
            Kind::Battery | Kind::LowBattery => 0xE83F,
            Kind::Accessory => 0xE7F6,
            Kind::Calendar => 0xE787,
            Kind::App => 0xEA8F,
            Kind::Network if self.title == crate::i18n::tr("Ethernet") => 0xE839,
            Kind::Network if self.title == crate::i18n::tr("Rede") =>
                if self.value == crate::i18n::tr("Conectado") { 0xE774 } else { 0xF384 },
            Kind::Network => 0xE701,
            Kind::Bluetooth => 0xE702,
            Kind::Volume => 0xE767,
            Kind::Weather => 0xE706,
            Kind::Performance => 0xE9D9,
            Kind::Example(art) => art.sample().2,
        }
    }

    pub(crate) fn art(&self) -> crate::island_art::Art {
        use crate::island_art::Art;
        match self.kind {
            Kind::Battery | Kind::LowBattery => Art::Battery,
            Kind::Accessory => Art::Accessory,
            Kind::Calendar => Art::Calendar,
            Kind::App => Art::Notification,
            Kind::Network => Art::Network,
            Kind::Bluetooth => Art::Bluetooth,
            Kind::Volume => Art::Volume,
            Kind::Weather => Art::Weather,
            Kind::Performance => Art::Cpu,
            Kind::Example(art) => art,
        }
    }

    fn duration(&self) -> Duration {
        let seconds = match self.kind {
            Kind::Volume => 2,
            Kind::Network | Kind::Bluetooth | Kind::Weather | Kind::Performance => 3,
            Kind::Accessory | Kind::Battery => 4,
            Kind::Calendar | Kind::App | Kind::Example(_) => 5,
            Kind::LowBattery => 6,
        };
        Duration::from_secs_f32(seconds as f32 * crate::config::island_alert_duration())
    }

    fn priority(&self) -> u8 {
        match self.kind {
            Kind::LowBattery => 2,
            Kind::Calendar | Kind::App | Kind::Example(_) => 1,
            _ => 0,
        }
    }
}

#[derive(Default)]
struct Notices {
    active: Option<(Notice, Instant)>,
    pending: VecDeque<Notice>,
}

impl Notices {
    fn retain(&mut self, keep: impl Fn(Kind) -> bool, now: Instant) {
        self.pending.retain(|notice| keep(notice.kind));
        if self.active.as_ref().is_some_and(|(notice, _)| !keep(notice.kind)) {
            self.advance(now);
        }
    }

    fn advance(&mut self, now: Instant) {
        self.active = self.pending.pop_front().map(|notice| {
            let until = now + notice.duration();
            (notice, until)
        });
    }

    fn push(&mut self, notice: Notice, now: Instant) {
        let same = |other: &Notice| {
            other.kind == notice.kind && (notice.kind == Kind::Volume || (other.title == notice.title && (notice.kind != Kind::App || other.value == notice.value)))
        };
        if let Some((active, until)) = &mut self.active
            && now < *until && same(active)
        {
            *until = now + notice.duration();
            *active = notice;
            return;
        }
        self.pending.retain(|item| !same(item));
        let index = self.pending.iter().position(|item| item.priority() < notice.priority())
            .unwrap_or(self.pending.len());
        self.pending.insert(index, notice);
        self.pending.truncate(8);
        if self.active.as_ref().is_none_or(|(_, until)| now >= *until) {
            self.advance(now);
        }
    }
}

thread_local! {
    static NOTICES: RefCell<Notices> = RefCell::new(Notices::default());
}

pub(crate) fn current() -> Option<Notice> {
    let mut notice = NOTICES.with_borrow(|state| state.active.as_ref().map(|(notice, _)| notice.clone()))?;
    if !crate::config::island_alerts() && !matches!(notice.kind, Kind::Example(_)) {
        return None;
    }
    if notice.kind == Kind::Calendar && crate::config::island_private() {
        notice.title = crate::i18n::tr("Compromisso");
    }
    Some(notice)
}

pub(crate) fn show(kind: Kind, title: impl Into<String>, value: impl Into<String>) {
    publish(Notice { kind, title: title.into(), value: value.into(), detail: None });
}

pub(crate) fn publish(notice: Notice) {
    let kind = notice.kind;
    if !kind.allowed_during_focus(crate::widgets::quiet_level())
        || !crate::config::module_on(crate::config::Module::Island) || crate::game::active()
        || (!crate::config::island_alerts() && !matches!(kind, Kind::Example(_)))
    {
        return;
    }
    NOTICES.with_borrow_mut(|state| {
        if matches!(kind, Kind::Example(_)) {
            let until = Instant::now() + notice.duration();
            state.active = Some((notice, until));
        } else {
            state.push(notice, Instant::now());
        }
    });
    redraw();
}

pub(crate) fn tick() {
    let changed = NOTICES.with_borrow_mut(|state| {
        let now = Instant::now();
        if state.active.as_ref().is_some_and(|(_, until)| now >= *until) {
            state.advance(now);
            true
        } else {
            false
        }
    });
    if changed {
        redraw();
    }
}

pub(crate) fn dismiss() {
    NOTICES.with_borrow_mut(|state| state.advance(Instant::now()));
    redraw();
}

pub(crate) fn remove_app_notices() {
    NOTICES.with_borrow_mut(|state| state.retain(|kind| kind != Kind::App, Instant::now()));
    redraw();
}

/// O temporizador já redesenha a ilha. Retire avisos anteriores antes desse redesenho
/// e descarte leituras em andamento mesmo se houver pausa antes do próximo tick.
pub(crate) fn focus_changed() {
    let level = crate::widgets::quiet_level();
    if !Kind::App.allowed_during_focus(level) {
        crate::app_notices::suspend();
        NOTICES.with_borrow_mut(|state| {
            state.retain(|kind| kind.allowed_during_focus(level), Instant::now());
        });
    }
}

pub(crate) fn clear() {
    NOTICES.with_borrow_mut(|state| *state = Notices::default());
}

fn redraw() {
    crate::topbar::island_changed();
    let hwnd = crate::topbar::hwnd();
    if !hwnd.is_invalid() {
        let _ = unsafe { PostMessageW(Some(hwnd), WM_NOTICE, WPARAM(0), LPARAM(0)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cable_and_wireless_connections_are_distinct() {
        let notice = |name:&str| Notice { kind:Kind::Network,title:crate::i18n::tr(name),value:String::new(),detail:None };
        assert_eq!(notice("Wi-Fi").glyph(),0xE701);
        assert_eq!(notice("Ethernet").glyph(),0xE839);
    }

    #[test]
    fn focus_preserves_critical_battery_and_explicit_feedback() {
        for level in [0, 1, 2] {
            assert!(Kind::LowBattery.allowed_during_focus(level));
            assert!(Kind::Volume.allowed_during_focus(level));
            assert!(Kind::Example(crate::island_art::Art::Music).allowed_during_focus(level));
            assert_eq!(Kind::App.allowed_during_focus(level), level == 0);
            for kind in [Kind::Battery, Kind::Accessory, Kind::Calendar, Kind::Network,
                         Kind::Bluetooth, Kind::Weather, Kind::Performance] {
                assert_eq!(kind.allowed_during_focus(level), level < 2);
            }
        }
    }

    #[test]
    fn changing_focus_discards_active_and_queued_notices_permanently() {
        let now = Instant::now();
        let mut state = Notices::default();
        for (i, kind) in [Kind::App, Kind::Network, Kind::App, Kind::Calendar, Kind::LowBattery].into_iter().enumerate() {
            state.push(Notice { kind, title: i.to_string(), value: String::new(), detail: None }, now);
        }
        state.retain(|kind| kind.allowed_during_focus(1), now);
        assert!(state.active.as_ref().is_some_and(|(n, _)| n.kind == Kind::LowBattery));
        assert_eq!(state.pending.len(), 2);
        state.advance(now);
        assert!(state.active.as_ref().is_some_and(|(n, _)| n.kind == Kind::Calendar));
        state.retain(|kind| kind.allowed_during_focus(2), now);
        state.retain(|kind| kind.allowed_during_focus(0), now);
        assert!(state.active.is_none());
        assert!(state.pending.is_empty());
    }

    #[test]
    fn queues_high_priority_and_collapses_repeated_volume_changes() {
        let mut state = Notices::default();
        let now = Instant::now();
        let notice = |kind, title: &str, value: &str| Notice { kind, title: title.into(), value: value.into(), detail: None };
        state.push(notice(Kind::Volume, "Volume", "30%"), now);
        state.push(notice(Kind::Volume, "Volume", "35%"), now);
        assert_eq!(state.active.as_ref().unwrap().0.value, "35%");
        state.push(notice(Kind::Accessory, "Fone", "67%"), now);
        state.push(notice(Kind::LowBattery, "Mouse", "10%"), now);
        state.push(notice(Kind::Accessory, "Fone", "66%"), now);
        assert_eq!(state.pending.len(), 2);
        state.advance(now);
        assert_eq!(state.active.as_ref().unwrap().0.title, "Mouse");
        state.advance(now);
        assert_eq!(state.active.as_ref().unwrap().0.value, "66%");
        state.advance(now);
        assert!(state.active.is_none());
    }
}
