//! Mídia e prateleira na própria barra.

use std::io::{self, Read};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GHND, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

use crate::i18n::tr;
use crate::media::{self, Action};
use crate::panel::{self, Event, Item, PanelContent, Widget, glyph};

const MEDIA: u32 = 1;
pub(crate) const SHELF: u32 = 2;
const PREVIOUS: u32 = 4;
const PLAY: u32 = 5;
const NEXT: u32 = 6;
const SEEK: u32 = 7;
const PASTE: u32 = 8;
const PASTE_TEXT: u32 = 9;
const PAGE_UP: u32 = 10;
const PAGE_DOWN: u32 = 11;
pub(crate) const CALENDAR: u32 = 12;
pub(crate) const EXPAND: u32 = 13;
pub(crate) const CALENDAR_ADD: u32 = 14;
const DISMISS: u32 = 15;
const OPEN_NOTIFICATIONS: u32 = 16;
const FOCUS_TOGGLE: u32 = 17;
const FOCUS_ADD: u32 = 18;
const FOCUS_STOP: u32 = 19;
const FOCUS_SETTINGS: u32 = 20;
const ITEM: u32 = 100;
const REMOVE: u32 = 200;
const COPY: u32 = 300;
const LIMIT: usize = 64;
const ROWS: usize = 4;
const MAX_TEXT: usize = 16_384;
const MAX_SHELF_BYTES: usize = 2 * 1024 * 1024;
const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;

#[derive(Clone, PartialEq, Eq)]
enum Entry {
    File(PathBuf),
    Link(String),
    Text(String),
}

impl Entry {
    fn text(value: String) -> Option<Self> {
        let trimmed = value.trim();
        if trimmed.is_empty() || value.len() > MAX_TEXT || value.contains('\0') {
            return None;
        }
        Some(if is_link(trimmed) {
            Self::Link(trimmed.into())
        } else {
            Self::Text(value)
        })
    }
    fn glyph(&self) -> u16 {
        match self {
            Self::File(_) => 0xE8B7,
            Self::Link(_) => 0xE71B,
            Self::Text(_) => 0xE8A5,
        }
    }
    fn label(&self) -> String {
        let label = match self {
            Self::File(path) => path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy(),
            Self::Link(s) | Self::Text(s) => {
                std::borrow::Cow::Borrowed(s.lines().find(|l| !l.trim().is_empty()).unwrap_or(""))
            }
        };
        abbreviate(&label, 58)
    }
    fn to_json(&self) -> serde_json::Value {
        match self {
            Self::File(p) => serde_json::json!(["file", p.to_string_lossy()]),
            Self::Link(s) | Self::Text(s) => serde_json::json!(["text", s]),
        }
    }
    fn from_json(v: &serde_json::Value) -> Option<Self> {
        let value = v.get(1)?.as_str()?;
        match v.get(0)?.as_str()? {
            "file" if Path::new(value).is_absolute() && !value.contains('\0') => {
                Some(Self::File(value.into()))
            }
            "text" => Self::text(value.into()),
            _ => None,
        }
    }
}

fn is_link(s: &str) -> bool {
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"));
    rest.is_some_and(|r| {
        !r.is_empty()
            && !r.starts_with(['/', '\\', '?', '#'])
            && !s.contains('\\')
            && !s.chars().any(char::is_whitespace)
    })
}

fn abbreviate(s: &str, limit: usize) -> String {
    let mut chars = s.chars();
    let mut summary: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        summary.push('…');
    }
    summary
}

fn shelf_path() -> PathBuf {
    crate::apps::config_path().with_file_name("shelf.json")
}

fn load() -> Vec<Entry> {
    let Ok(file) = std::fs::File::open(shelf_path()) else {
        return Vec::new();
    };
    let Ok(value) =
        serde_json::from_reader::<_, Vec<serde_json::Value>>(file.take(MAX_SHELF_BYTES as u64))
    else {
        return Vec::new();
    };
    value
        .iter()
        .filter_map(Entry::from_json)
        .take(LIMIT)
        .collect()
}

fn save(items: &[Entry]) -> io::Result<()> {
    let path = shelf_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("new");
    let buffer = serde_json::to_vec(&items.iter().map(Entry::to_json).collect::<Vec<_>>())?;
    if buffer.len() > MAX_SHELF_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Prateleira muito grande"));
    }
    std::fs::write(&tmp, buffer)?;
    std::fs::rename(tmp, path)
}

fn query_files(drop: HDROP) -> Vec<PathBuf> {
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        (0..count.min(LIMIT as u32))
            .filter_map(|index| {
                let size = DragQueryFileW(drop, index, None);
                if size == 0 || size > 32767 {
                    return None;
                }
                let mut buffer = vec![0; size as usize + 1];
                let len = DragQueryFileW(drop, index, Some(&mut buffer)) as usize;
                let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len]));
                path.is_absolute().then_some(path)
            })
            .collect()
    }
}

pub(crate) fn dropped_files(drop: HDROP) -> Vec<PathBuf> {
    let result = query_files(drop);
    unsafe { DragFinish(drop) };
    result
}

struct Clipboard;
impl Clipboard {
    fn open() -> windows::core::Result<Self> {
        unsafe {
            OpenClipboard(Some(crate::topbar::hwnd()))?;
        }
        Ok(Self)
    }
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn read_clipboard() -> Vec<Entry> {
    let Ok(_guard) = Clipboard::open() else {
        return Vec::new();
    };
    unsafe {
        if let Ok(handle) = GetClipboardData(CF_HDROP) {
            let files = query_files(HDROP(handle.0));
            if !files.is_empty() {
                return files.into_iter().map(Entry::File).collect();
            }
        }
        let Ok(handle) = GetClipboardData(CF_UNICODETEXT) else {
            return Vec::new();
        };
        let memory = HGLOBAL(handle.0);
        let size = (GlobalSize(memory) / 2).min(MAX_TEXT + 1);
        let pointer = GlobalLock(memory);
        if pointer.is_null() {
            return Vec::new();
        }
        let bytes = std::slice::from_raw_parts(pointer.cast::<u16>(), size);
        let end = bytes.iter().position(|&c| c == 0);
        let result = end.and_then(|n| Entry::text(String::from_utf16_lossy(&bytes[..n])));
        let _ = GlobalUnlock(memory);
        result.into_iter().collect()
    }
}

fn copy(entry: &Entry) -> windows::core::Result<()> {
    let (format, bytes) = match entry {
        Entry::File(path) => {
            use std::os::windows::ffi::OsStrExt;
            let mut data = vec![0_u8; 20];
            data[0] = 20; // Offset of the UTF-16 filename list in DROPFILES.
            data[16] = 1;
            data.extend(
                path.as_os_str()
                    .encode_wide()
                    .chain([0, 0])
                    .flat_map(u16::to_le_bytes),
            );
            (CF_HDROP, data)
        }
        Entry::Link(text) | Entry::Text(text) => (
            CF_UNICODETEXT,
            text.encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect(),
        ),
    };
    let _guard = Clipboard::open()?;
    unsafe {
        let memory = GlobalAlloc(GHND, bytes.len())?;
        let pointer = GlobalLock(memory);
        if pointer.is_null() {
            let _ = GlobalFree(Some(memory));
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.cast(), bytes.len());
        let _ = GlobalUnlock(memory);
        let result = EmptyClipboard()
            .and_then(|_| {
                SetClipboardData(format, Some(windows::Win32::Foundation::HANDLE(memory.0)))
            })
            .map(|_| ());
        if result.is_err() {
            let _ = GlobalFree(Some(memory));
        }
        result
    }
}

fn open(target: &HSTRING) -> bool {
    unsafe { ShellExecuteW(None, w!("open"), target, None, None, SW_SHOWNORMAL).0 as isize > 32 }
}

pub(crate) fn update_bar() {
    if crate::config::module_on(crate::config::Module::Island) {
        crate::topbar::island_changed();
    }
}

/// A cápsula e o hover seguem a mesma prioridade. Uma conversa comum cede
/// lugar ao foco, mas microfone, chamadas, gravações e pedidos de aprovação continuam visíveis.
pub(crate) fn activity_badge() -> Option<(u16, String, String)> {
    crate::activity::badge().filter(|(icon, _, _)| {
        *icon != 0xE8BD || crate::widgets::island_badge().is_none()
    })
}

fn focus_strip(time: String, quick: bool) -> Widget {
    Widget::FocusStrip {
        time,
        title: crate::widgets::timer_title().into(),
        level: crate::widgets::focus_level().into(),
        paused: crate::widgets::timer_paused(),
        toggle: FOCUS_TOGGLE,
        add: FOCUS_ADD,
        stop: FOCUS_STOP,
        settings: FOCUS_SETTINGS,
        expand: quick.then_some(EXPAND),
    }
}

#[derive(PartialEq, Eq)]
enum Tab {
    Media,
    Shelf,
}

pub(crate) struct Island {
    from_dock: bool,
    quick: bool,
    tab: Tab,
    items: Vec<Entry>,
    start: usize,
    preview: Option<String>,
    message: Option<&'static str>,
    displayed: Option<(u64, i64, i64)>,
    seeking: Option<(u64, i64, i64)>,
    calendar: Option<crate::calendar::Calendar>,
}

impl Island {
    pub(crate) fn new() -> Self {
        media::refresh(None);
        Self {
            from_dock: false,
            quick: false,
            tab: Tab::Media,
            items: load(),
            start: 0,
            preview: None,
            message: None,
            displayed: None,
            seeking: None,
            calendar: None,
        }
    }

    pub(crate) fn quick() -> Self {
        Self { quick: true, ..Self::new() }
    }

    pub(crate) fn from_dock() -> Self {
        Self {
            from_dock: true,
            ..Self::new()
        }
    }

    fn switch(&mut self, tab: Tab) {
        self.tab = tab;
        self.calendar = None;
        self.message = None;
        self.preview = None;
    }

    fn change_items(&mut self, new: Vec<Entry>) -> bool {
        if save(&new).is_ok() {
            self.items = new;
            self.start = self
                .start
                .min(self.items.len().saturating_sub(1) / ROWS * ROWS);
            self.preview = None;
            self.message = None;
        } else {
            self.message = Some("Não foi possível salvar a prateleira.");
        }
        true
    }

    fn add(&mut self, entries: Vec<Entry>) -> bool {
        self.switch(Tab::Shelf);
        let mut new = self.items.clone();
        for entry in entries {
            let exists = new.iter().any(|saved| match (saved, &entry) {
                (Entry::File(a), Entry::File(b)) => a
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&b.to_string_lossy()),
                (a, b) => a == b,
            });
            if !exists && new.len() < LIMIT {
                new.push(entry);
            }
        }
        if new.len() == self.items.len() {
            self.message = Some(if new.len() == LIMIT {
                "A prateleira está cheia."
            } else {
                "Nenhum item novo para adicionar."
            });
            return true;
        }
        let page = (new.len() - 1) / ROWS * ROWS;
        self.change_items(new);
        if self.message.is_none() {
            self.start = page;
        }
        true
    }

    fn music(&mut self, widgets: &mut Vec<Widget>) {
        self.displayed = None;
        if let Some(calendar) = &mut self.calendar {
            widgets.extend(calendar.build());
            return;
        }
        let song = media::current();
        let cover = song.as_ref().and_then(|m| m.cover.clone());
        let playing = song.as_ref().is_some_and(|m| m.playing);
        let enabled = |i: usize, id| if song.as_ref().is_some_and(|m| m.transport[i]) { id } else { 0 };
        let buttons = [
            (0xE892, enabled(0, PREVIOUS)),
            (if playing { 0xE769 } else { 0xE768 }, enabled(1, PLAY)),
            (0xE893, enabled(2, NEXT)),
        ];
        let time = |ticks: i64| {
            let sec = ticks / 10_000_000;
            format!("{}:{:02}", sec / 60, sec % 60)
        };
        let position = song.as_ref().filter(|m| m.duration > 0).map(|m| {
            if m.seekable {
                self.displayed = Some((m.source, m.start, m.duration));
            }
            (
                m.position as f32 / m.duration as f32,
                time(m.position),
                time(m.duration),
                m.seekable.then_some(SEEK),
            )
        });
        if self.quick {
            widgets.push(Widget::IslandQuick {
                cover,
                title: song.as_ref().map_or_else(|| tr("Nada em reprodução"), |m| m.title.clone()),
                artist: song.map_or_else(|| tr("Clique para abrir o painel"), |m| m.artist),
                buttons,
                position,
                expand: EXPAND,
            });
            return;
        }
        let (date, week) = crate::calendar::week();
        widgets.push(Widget::IslandMedia {
            cover,
            title: song
                .as_ref()
                .map_or_else(|| tr("Nada em reprodução"), |m| m.title.clone()),
            artist: song.map_or_else(
                || tr("Abra um aplicativo de música ou vídeo."),
                |m| m.artist,
            ),
            buttons,
            position,
            date,
            week,
            calendar: CALENDAR,
            calendar_label: tr("Abrir calendário"),
            agenda: crate::calendar::upcoming(),
            playing,
            calendar_add: CALENDAR_ADD,
        });
    }

    fn shelf(&self, widgets: &mut Vec<Widget>) {
        let buttons = if self.items.len() > ROWS {
            vec![
                (glyph::CHEVRON_LEFT, PAGE_UP),
                (glyph::CHEVRON_RIGHT, PAGE_DOWN),
            ]
        } else {
            Vec::new()
        };
        widgets.push(Widget::Heading {
            text: format!("{} · {}/{}", tr("Prateleira"), self.items.len(), LIMIT),
            buttons,
        });
        widgets.push(Widget::Text(tr(
            "Solte arquivos aqui ou cole arquivos, textos e links.",
        )));
        widgets.push(Widget::Button {
            id: PASTE,
            text: tr("Colar na prateleira"),
            primary: false,
        });
        widgets.push(Widget::Field {
            id: PASTE_TEXT,
            placeholder: tr("Digite texto ou link e pressione Enter"),
            password: false,
        });
        let items = self
            .items
            .iter()
            .enumerate()
            .skip(self.start)
            .take(ROWS)
            .map(|(index, entry)| Item {
                id: ITEM + index as u32,
                icon: match entry {
                    Entry::File(path) => crate::apps::file_preview(&path.to_string_lossy(), 32),
                    _ => None,
                },
                glyph: entry.glyph(),
                text: entry.label(),
                hint: tr(if matches!(entry, Entry::File(_)) { "Arraste para copiar ou clique para abrir." }
                    else { "Clique para abrir. Botão direito para copiar." }),
                button: Some((0xE711, tr("Remover"), REMOVE + index as u32)),
            })
            .collect::<Vec<_>>();
        if !items.is_empty() {
            widgets.push(Widget::List {
                rows: items.len(),
                items,
                selected: None,
                scroll: None,
                big: false,
            });
        }
        if let Some(value) = &self.preview {
            widgets.push(Widget::Text(abbreviate(value, 240)));
        }
    }
}

impl PanelContent for Island {
    fn width(&self) -> f32 {
        if self.quick { 278.0 } else { crate::config::island_width() }
    }
    fn island_quick(&self) -> bool {
        self.quick
    }
    fn centered(&self) -> bool {
        true
    }
    fn above(&self) -> bool {
        self.from_dock
    }
    fn notch(&self) -> bool {
        true
    }
    fn accepts_files(&self) -> bool {
        true
    }
    fn drag_file(&self, id: u32) -> Option<PathBuf> {
        if self.tab != Tab::Shelf || !(ITEM..REMOVE).contains(&id) { return None; }
        match self.items.get((id - ITEM) as usize)? {
            Entry::File(path) if path.exists() => Some(path.clone()),
            _ => None,
        }
    }

    fn field_value(&self, id: u32) -> Option<&str> {
        self.calendar.as_ref()?.field_value(id)
    }

    fn build(&mut self) -> Vec<Widget> {
        if self.quick {
            let mut widgets = Vec::new();
            if let Some(notice) = crate::island_alerts::current() {
                widgets.push(Widget::Row {
                    id: EXPAND, glyph: Some(notice.glyph()), text: notice.title,
                    sub: Some(notice.value).filter(|value| !value.is_empty()), selected: false,
                });
                if notice.kind == crate::island_alerts::Kind::App {
                    if crate::config::island_app_preview()
                        && let Some(detail) = notice.detail
                    {
                        widgets.push(Widget::Text(detail));
                    }
                    widgets.push(Widget::Button { id: OPEN_NOTIFICATIONS, text: tr("Abrir Central de Notificações"), primary: false });
                }
                widgets.push(Widget::Button { id: DISMISS, text: tr("Dispensar"), primary: false });
            } else if let Some((title, time)) = crate::obs::badge() {
                widgets.push(Widget::Row {
                    id: EXPAND, glyph: Some(0xE7C8), text: title, sub: Some(time), selected: false,
                });
            } else if let Some((icon,title,clock)) = activity_badge() {
                widgets.push(Widget::Row { id: EXPAND, glyph: Some(icon), text: title, sub: Some(clock), selected: false });
            } else if let Some(time) = crate::widgets::remaining() {
                widgets.push(focus_strip(time, true));
            } else if let Some(message) = crate::widgets::island_badge() {
                widgets.push(Widget::RowBadge {
                    id: FOCUS_SETTINGS, glyph: Some(0xE916), text: tr(&message),
                    sub: Some(tr("Abrir modo foco")), selected: false, badge: glyph::CHEVRON_RIGHT,
                });
            } else if !media::playing() && let Some(battery) = crate::status::battery() {
                widgets.push(Widget::Row {
                    id: EXPAND, glyph: Some(crate::status::battery_glyph(&battery)),
                    text: tr(if battery.charging { "Na tomada" } else { "Bateria" }),
                    sub: Some(format!("{}%", battery.percent)), selected: false,
                });
            } else {
                self.music(&mut widgets);
            }
            return widgets;
        }
        let mut widgets = vec![Widget::IslandHeader {
            tabs: [
                (MEDIA, 0xE80F, tr("Início")),
                (SHELF, 0xE8B7, tr("Prateleira")),
            ],
            active: if self.tab == Tab::Media { MEDIA } else { SHELF },
            battery: None,
        }];
        match self.tab {
            Tab::Media => {
                self.music(&mut widgets);
                if self.calendar.is_none() && let Some(time) = crate::widgets::remaining() {
                    widgets.push(focus_strip(time, false));
                }
            }
            Tab::Shelf => self.shelf(&mut widgets),
        }
        if let Some(message) = self.message {
            widgets.push(Widget::Text(tr(message)));
        }
        widgets
    }

    fn event(&mut self, event: Event) -> bool {
        if let Some(calendar) = &mut self.calendar {
            match event {
                Event::Click(id) | Event::Text(id, _) | Event::Submit(id, _) if id >= 1000 => {
                    return calendar.event(event);
                }
                _ => {}
            }
        }
        match event {
            Event::Click(EXPAND) if self.quick => self.quick = false,
            Event::Click(FOCUS_TOGGLE) => crate::widgets::timer_action("pause"),
            Event::Click(FOCUS_ADD) => crate::widgets::timer_action("add"),
            Event::Click(FOCUS_STOP) => crate::widgets::timer_action("stop"),
            Event::Click(FOCUS_SETTINGS) => {
                panel::close();
                crate::widgets::timer_action("open");
            }
            Event::Click(DISMISS) if self.quick => crate::island_alerts::dismiss(),
            Event::Click(OPEN_NOTIFICATIONS) if self.quick => {
                crate::island_alerts::dismiss();
                crate::apps::open_notifications();
            }
            Event::Click(MEDIA) => self.switch(Tab::Media),
            Event::Click(id @ (CALENDAR | CALENDAR_ADD)) => {
                let mut calendar = crate::calendar::Calendar::new();
                if id == CALENDAR_ADD { calendar.add(); }
                self.calendar = Some(calendar);
            }
            Event::Click(SHELF) => self.switch(Tab::Shelf),
            Event::Click(PREVIOUS | PLAY | NEXT) => {
                if let Event::Click(id) = event {
                    media::refresh(Some(match id {
                        PREVIOUS => Action::Previous,
                        NEXT => Action::Next,
                        _ => Action::PlayPause,
                    }));
                }
                return false;
            }
            Event::Slide(SEEK, _) => {
                if self.seeking.is_none() {
                    self.seeking = self.displayed;
                }
                return false;
            }
            Event::SlideFinished(SEEK, fraction) => {
                if let Some((source, start, duration)) = self.seeking.take() {
                    let position =
                        start.saturating_add((f64::from(fraction) * duration as f64) as i64);
                    media::refresh(Some(Action::Seek { source, position }));
                }
            }
            Event::DropFiles(files) => {
                self.quick = false;
                return self.add(files.iter().cloned().map(Entry::File).collect());
            }
            Event::Paste | Event::Click(PASTE) => {
                self.quick = false;
                return self.add(read_clipboard());
            }
            Event::Submit(PASTE_TEXT, s) => {
                return self.add(Entry::text(s.into()).into_iter().collect());
            }
            Event::Click(PAGE_UP) => self.start = self.start.saturating_sub(ROWS),
            Event::Click(PAGE_DOWN) => {
                if self.start + ROWS < self.items.len() {
                    self.start += ROWS;
                }
            }
            Event::Click(id) if (ITEM..REMOVE).contains(&id) => {
                self.message = None;
                match self.items.get((id - ITEM) as usize) {
                    Some(Entry::Text(text)) => {
                        self.tab = Tab::Shelf;
                        self.preview = Some(text.clone());
                    }
                    Some(Entry::Link(link)) if is_link(link) && open(&HSTRING::from(link)) => {
                        panel::close()
                    }
                    Some(Entry::File(path))
                        if path.exists() && open(&HSTRING::from(path.as_os_str())) =>
                    {
                        panel::close()
                    }
                    Some(_) => self.message = Some("Item indisponível."),
                    None => {}
                }
            }
            Event::RightClick(id) if (ITEM..REMOVE).contains(&id) => {
                if let Some(item) = self.items.get((id - ITEM) as usize) {
                    self.message = Some(if copy(item).is_ok() {
                        "Copiado."
                    } else {
                        "Área de transferência indisponível."
                    });
                }
            }
            Event::Click(id) if (REMOVE..COPY).contains(&id) => {
                let index = (id - REMOVE) as usize;
                if index < self.items.len() {
                    let mut new = self.items.clone();
                    new.remove(index);
                    return self.change_items(new);
                }
            }
            _ => return false,
        }
        true
    }

    fn notify(&mut self, msg: u32, _: usize) -> bool {
        (matches!(msg, crate::control::WM_UPDATE | crate::widgets::WM_TICK)
            || (self.quick && msg == crate::island_alerts::WM_NOTICE))
            && self.tab == Tab::Media
            && self.seeking.is_none()
            && self.calendar.is_none()
    }
}

#[cfg(test)]
pub(crate) fn save_focus_image(path: PathBuf, w: u32, h: u32, mut pixels: Vec<u8>) {
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    tiny_skia::Pixmap::from_vec(pixels, tiny_skia::IntSize::from_wh(w, h).unwrap())
        .unwrap().save_png(path).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_controls_keep_one_timer_across_hover_expansion_and_shelf() {
        let mut island = Island {
            from_dock: false, quick: true, tab: Tab::Media, items: Vec::new(),
            start: 0, preview: None, message: None, displayed: None, seeking: None, calendar: None,
        };
        crate::widgets::timer_action("start");
        assert!(matches!(island.build().as_slice(), [
            Widget::FocusStrip { paused: false, expand: Some(EXPAND), .. }
        ]));
        assert!(island.event(Event::Click(FOCUS_TOGGLE)));
        let before = crate::widgets::remaining().unwrap();
        assert!(island.event(Event::Click(FOCUS_ADD)));
        let after = crate::widgets::remaining().unwrap();
        let mins = |t: &str| t.split_once(':').unwrap().0.parse::<u64>().unwrap();
        assert_eq!(mins(&after), mins(&before) + 5);
        assert!(island.event(Event::Click(EXPAND)));
        assert!(island.notify(crate::widgets::WM_TICK, 0));
        assert!(matches!(island.build().as_slice(), [
            Widget::IslandHeader { .. }, Widget::IslandMedia { .. },
            Widget::FocusStrip { time, paused: true, expand: None, .. }
        ] if *time == after));
        assert!(island.event(Event::Click(SHELF)));
        assert!(!island.notify(crate::widgets::WM_TICK, 0));
        assert!(!island.build().iter().any(|wd| matches!(wd, Widget::FocusStrip { .. })));
        assert!(island.event(Event::Click(MEDIA)));
        assert_eq!(crate::widgets::remaining(), Some(after));
        assert!(island.event(Event::Click(FOCUS_TOGGLE)));
        assert!(!crate::widgets::timer_paused());
        assert!(island.event(Event::Click(FOCUS_STOP)));
        assert!(crate::widgets::remaining().is_none());
    }

    #[test]
    fn only_files_on_the_shelf_are_draggable() {
        let path = std::env::current_exe().unwrap();
        let mut shelf = Island {
            from_dock: false, quick: false, tab: Tab::Shelf,
            items: vec![Entry::Text("nota".into()), Entry::File(path.clone())],
            start: 0, preview: None, message: None, displayed: None, seeking: None, calendar: None,
        };
        assert!(shelf.drag_file(ITEM).is_none());
        assert!(shelf.drag_file(REMOVE + 1).is_none());
        assert_eq!(shelf.drag_file(ITEM + 1), Some(path));
        shelf.switch(Tab::Media);
        assert!(shelf.drag_file(ITEM + 1).is_none());
    }
    #[test]
    fn shelf_recognizes_web_links_and_round_trips_entries() {
        for value in [
            "https://example.org/á",
            "file:///C:/example",
            "uma nota\nem duas linhas",
        ] {
            let entry = Entry::text(value.into()).unwrap();
            assert_eq!(matches!(entry, Entry::Link(_)), value.starts_with("https:"));
            assert!(Entry::from_json(&entry.to_json()).is_some_and(|saved| saved == entry));
        }
        assert!(Entry::text("   ".into()).is_none());
        assert!(Entry::text("a\0b".into()).is_none());
    }

    #[test]
    #[ignore = "needs an interactive Windows session and a temporary APPDATA"]
    fn bar_click_opens_island_and_accepts_windows_file_drop() {
        let fixture =
            PathBuf::from(std::env::var_os("ARCDOCK_ISLAND_FIXTURE").expect("fixture path"));
        let profile = PathBuf::from(std::env::var_os("APPDATA").unwrap());
        assert_eq!(profile.file_name().unwrap(), "arc-island-test-profile");
        assert!(fixture.is_file());
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowRect, SendMessageW, WM_DROPFILES, WM_LBUTTONUP,
        };
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            );
            let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
            crate::register(
                module.into(),
                w!("ArcDockWinGlass"),
                Some(crate::glass_proc),
            )
            .unwrap();
            crate::i18n::initialize();
            crate::topbar::create();
            let preview = std::env::var_os("ARCDOCK_ISLAND_PREVIEW").map(PathBuf::from);
            if let Some(preview) = &preview {
                media::preview_session();
                update_bar();
                crate::topbar::inspect_compact_island(preview);
            }
            let item = crate::topbar::island_rect().expect("island item in the bar");
            let bar = crate::topbar::main_rect().unwrap();
            let mut bounds = bar;
            GetWindowRect(crate::topbar::hwnd(), &mut bounds).unwrap();
            assert_eq!(
                bounds.bottom, bar.bottom,
                "idle island must fit inside the bar"
            );
            let click = ((item.left + item.right) / 2 - bar.left) as isize;
            let foreground = GetForegroundWindow();
            crate::topbar::island_hover_test(click);
            assert!(panel::is_open("island"));
            assert_eq!(GetForegroundWindow(), foreground);
            panel::inspect_island_hover();
            let quick = panel::hwnd();
            crate::widgets::timer_action("start");
            if let Some(path) = &preview {
                crate::topbar::inspect_compact_focus(path);
            }
            panel::inspect_focus(preview.as_deref());
            panel::test_focus_click(FOCUS_TOGGLE);
            assert!(crate::widgets::timer_paused());
            let old_time = crate::widgets::remaining();
            panel::test_focus_click(FOCUS_ADD);
            assert_ne!(old_time, crate::widgets::remaining());
            panel::test_focus_click(FOCUS_TOGGLE);
            assert!(!crate::widgets::timer_paused());
            SendMessageW(
                crate::topbar::hwnd(),
                WM_LBUTTONUP,
                Some(WPARAM(0)),
                Some(LPARAM(click)),
            );
            assert!(panel::is_open("island"));
            assert_eq!(panel::hwnd(), quick, "click promotes the quick view in the same window");
            panel::inspect_focus(preview.as_deref());
            panel::inspect_island_layouts();
            panel::test_focus_click(FOCUS_STOP);
            assert!(crate::widgets::remaining().is_none());
            panel::inspect_island_layouts();
            assert!(
                panel::inspect_island(preview.as_deref()),
                "black notch and curved lower corners"
            );
            let mut bytes = vec![0_u8; 20];
            bytes[0] = 20;
            bytes[16] = 1;
            bytes.extend(
                fixture
                    .as_os_str()
                    .encode_wide()
                    .chain([0, 0])
                    .flat_map(u16::to_le_bytes),
            );
            let memory = GlobalAlloc(GHND, bytes.len()).unwrap();
            let output = GlobalLock(memory);
            assert!(!output.is_null());
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), output.cast(), bytes.len());
            let _ = GlobalUnlock(memory);
            SendMessageW(
                panel::hwnd(),
                WM_DROPFILES,
                Some(WPARAM(memory.0 as usize)),
                Some(LPARAM(0)),
            );
            assert!(
                load()
                    .iter()
                    .any(|e| matches!(e, Entry::File(p) if p == &fixture))
            );
            panel::close();
            crate::topbar::destroy();
            windows::Win32::System::Com::CoUninitialize();
        }
    }
}
