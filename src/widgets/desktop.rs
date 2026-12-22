//! Independent, non-activating desktop surface. Reuses the sidebar's data and editors.
use super::*;
use std::cell::RefCell;
use tiny_skia::Pixmap;
use windows::Win32::{
    Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, SIZE, WPARAM},
    Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HMONITOR},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
        WindowsAndMessaging::*,
    },
};
use windows::core::w;
mod draw;
#[cfg(test)]
mod tests;

const FILE: &str = "desktop-widgets.json";
const ENABLE: u32 = 800;
const LEFT: u32 = 801;
const SMALL: u32 = 802;
const FREE: u32 = 804;
const LOCK: u32 = 805;
const SCREEN: u32 = 803;
const SELECT: u32 = 820;
const UP: u32 = 840;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
struct Layout {
    enabled: bool,
    cards: Vec<u32>,
    left: bool,
    small: bool,
    free: bool,
    locked: bool,
    individual: std::collections::BTreeMap<u32, (u16, u16, bool)>,
    screen: Option<String>,
    // Relative to the free area, so switching resolutions keeps the board in reach.
    position: Option<(u16, u16)>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            enabled: false,
            cards: vec![AGENDA, TASKS, TIMER, BATTERY],
            left: false,
            small: false,
            free: false,
            locked: false,
            individual: Default::default(),
            screen: None,
            position: None,
        }
    }
}
impl Layout {
    fn normalize(&mut self) {
        let mut seen = Vec::new();
        self.cards.retain(|id| {
            if seen.contains(id) || !CARDS.iter().any(|x| x.0 == *id) {
                return false;
            }
            seen.push(*id);
            true
        });
        if self.cards.is_empty() {
            self.enabled = false;
        }
        self.position = self.position.map(|(x, y)| (x.min(1000), y.min(1000)));
    }
    fn load() -> Self {
        let mut l: Self = read_data(FILE);
        l.normalize();
        l
    }
    fn apply(&mut self, event: &Event) -> bool {
        match *event {
            Event::Toggle(ENABLE, on) => {
                if on && self.cards.is_empty() {
                    self.cards = Self::default().cards;
                }
                self.enabled = on;
            }
            Event::Toggle(SMALL, on) => {
                self.small = on;
                for v in self.individual.values_mut() {
                    v.2 = on;
                }
            }
            Event::Toggle(FREE, on) => self.free = on,
            Event::Toggle(LOCK, on) => self.locked = on,
            Event::Click(LEFT) => {
                self.left = !self.left;
                self.individual.clear();
                self.position = None;
            }
            Event::Click(SCREEN) => {
                let screens = screens();
                let next = self
                    .screen
                    .as_ref()
                    .and_then(|name| screens.iter().position(|s| &s.1 == name))
                    .map_or(1, |i| i + 1);
                self.screen = screens.get(next).map(|s| s.1.clone());
                self.position = None;
            }
            Event::Click(n) if n > SELECT && n <= SELECT + 7 => {
                let id = n - SELECT;
                if self.cards.contains(&id) {
                    self.cards.retain(|x| *x != id);
                } else {
                    self.cards.push(id);
                }
            }
            Event::Click(n) if n > UP && n <= UP + 7 => {
                if let Some(i) = self.cards.iter().position(|x| *x == n - UP).filter(|i| *i > 0) {
                    self.cards.swap(i, i - 1)
                }
            }
            _ => return false,
        }
        self.normalize();
        true
    }
}

fn screens() -> Vec<(HMONITOR, String)> {
    crate::topbar::monitors().into_iter().filter_map(|(m, _)| Some((m, crate::game::display_name(m)?))).collect()
}

pub(super) fn options(out: &mut Vec<Widget>) {
    let l = BOARD.with_borrow(|b| b.layout.clone());
    out.push(button(STUDIO, "Criar e importar widgets…"));
    out.push(Widget::Toggle { id: ENABLE, on: l.enabled, text: "Mostrar na área de trabalho".into(), icon: None });
    out.push(Widget::Toggle { id: FREE, on: l.free, text: "Mover cartões separadamente".into(), icon: None });
    out.push(Widget::Toggle { id: LOCK, on: l.locked, text: "Bloquear posições".into(), icon: None });
    out.push(Widget::Toggle { id: SMALL, on: l.small, text: "Tamanho compacto".into(), icon: None });
    let screens = screens();
    if screens.len() > 1 || l.screen.is_some() {
        let screen = l.screen.as_ref().and_then(|n| screens.iter().position(|s| &s.1 == n)).unwrap_or_default();
        out.push(button(
            SCREEN,
            &format!("Monitor {}{} · Trocar", screen + 1, if screen == 0 { " (principal)" } else { "" }),
        ));
    }
    out.push(button(LEFT, if l.left { "Alinhar à direita" } else { "Alinhar à esquerda" }));
    out.push(Widget::Label("Clique para escolher. A seta muda a ordem.".into()));
    let order = l.cards.iter().copied().chain(CARDS.iter().map(|c| c.0).filter(|id| !l.cards.contains(id)));
    let items: Vec<_> = order
        .filter_map(|id| {
            let &(_, name, icon) = CARDS.iter().find(|c| c.0 == id)?;
            let pos = l.cards.iter().position(|x| *x == id);
            Some(panel::Item {
                id: SELECT + id,
                icon: None,
                glyph: icon,
                text: name.into(),
                hint: if id == TIMER && CUSTOM_FOCUS.get() && pos.is_some() {
                    "Widget completo ativo".into()
                } else {
                    pos.map_or_else(|| "Oculto".into(), |p| format!("{} · Selecionado", p + 1))
                },
                button: pos.filter(|p| *p > 0).map(|_| (0xE70E, "Mover para cima".into(), UP + id)),
            })
        })
        .collect();
    out.push(Widget::List { rows: items.len(), items, selected: None, scroll: None, big: false });
    out.push(Widget::Text(
        "Arraste para mover. No modo separado, Ctrl + clique muda o tamanho. Botão direito configura.".into(),
    ));
}
pub(super) fn option_event(event: &Event) -> Option<bool> {
    let mut layout = BOARD.with_borrow(|b| b.layout.clone());
    if !layout.apply(event) {
        return None;
    }
    if write_data(FILE, &layout).is_err() {
        return Some(false);
    }
    BOARD.with_borrow_mut(|b| {
        b.layout = layout;
        b.dirty = true;
    });
    sync();
    Some(true)
}

pub(super) fn photo_bgra(path: &str) -> Option<Pixmap> {
    let mut image = crate::apps::load_photo(path)?;
    for p in image.data_mut().chunks_exact_mut(4) {
        p.swap(0, 2)
    }
    Some(image)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    id: u32,
    x: f32,
    y: f32,
    w: f32,
}

const WIDTH: f32 = 336.;
const HEIGHT: f32 = 142.;
const GAP: f32 = 12.;
fn slots(ids: &[u32]) -> (Vec<Slot>, f32) {
    let small = |id| matches!(id, TIMER | NOTES | BATTERY | PHOTO);
    let mut items = Vec::new();
    let mut i = 0;
    let mut y = 0.;
    while i < ids.len() {
        let pair = small(ids[i]) && ids.get(i + 1).is_some_and(|&v| small(v));
        let w = if pair { (WIDTH - GAP) / 2. } else { WIDTH };
        items.push(Slot { id: ids[i], x: 0., y, w });
        if pair {
            i += 1;
            items.push(Slot { id: ids[i], x: w + GAP, y, w });
        }
        i += 1;
        y += HEIGHT + GAP;
    }
    (items, (y - GAP).max(0.))
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    area: RECT,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f32,
}
impl Geometry {
    fn fit(mut area: RECT, dpi: f32, layout: &Layout, h: f32) -> Option<Self> {
        if h <= 0. {
            return None;
        }
        let margin = (18. * dpi) as i32;
        area.left += margin;
        area.right -= margin;
        area.top += margin;
        area.bottom -= (88. * dpi) as i32;
        let aw = area.right - area.left;
        let ah = area.bottom - area.top;
        let scale = (dpi * if layout.small { 0.82 } else { 1. }).min(aw as f32 / WIDTH).min(ah as f32 / h);
        if scale <= 0. {
            return None;
        }
        let (w, h) = ((WIDTH * scale).round() as i32, (h * scale).round() as i32);
        let (fx, fy) = layout.position.unwrap_or((if layout.left { 0 } else { 1000 }, 0));
        Some(Self {
            area,
            scale,
            w,
            h,
            x: area.left + (aw - w) * fx as i32 / 1000,
            y: area.top + (ah - h) * fy as i32 / 1000,
        })
    }
    fn clamp(&self, x: i32, y: i32) -> (i32, i32) {
        (
            x.clamp(self.area.left, (self.area.right - self.w).max(self.area.left)),
            y.clamp(self.area.top, (self.area.bottom - self.h).max(self.area.top)),
        )
    }
    fn offset(&self, x: i32, y: i32) -> (u16, u16) {
        let (x, y) = self.clamp(x, y);
        (
            ((x - self.area.left) * 1000 / (self.area.right - self.w - self.area.left).max(1)) as u16,
            ((y - self.area.top) * 1000 / (self.area.bottom - self.h - self.area.top).max(1)) as u16,
        )
    }
}

#[derive(Default)]
pub(super) struct Forecast {
    city: Option<String>,
    pending: Option<std::sync::mpsc::Receiver<weather::ResultData>>,
    next: Option<Instant>,
    pub(super) value: Option<weather::Forecast>,
}
impl Forecast {
    pub(super) fn refresh(&mut self, place: Option<&weather::Place>, hwnd: HWND) -> bool {
        let Some(place) = place else {
            let changed = self.city.is_some();
            *self = Self::default();
            return changed;
        };
        let city = serde_json::to_string(place).ok();
        let mut changed = self.city != city;
        if changed {
            *self = Self { city, ..Self::default() };
        }
        if let Some(result) = self.pending.as_ref().map(|rx| rx.try_recv()) {
            match result {
                Err(std::sync::mpsc::TryRecvError::Empty) => return changed,
                Ok(weather::ResultData::Forecast(data)) => self.value = Some(data),
                _ => self.value = None,
            }
            changed = true;
            self.pending = None;
            self.next = Some(Instant::now() + Duration::from_secs(if self.value.is_some() { 1800 } else { 300 }));
        }
        if self.next.is_none_or(|t| Instant::now() >= t) && self.pending.is_none() {
            self.pending = Some(weather::load(hwnd, place.clone()));
            changed = true;
        }
        changed
    }
}

#[derive(Default)]
struct Board {
    layout: Layout,
    hwnd: HWND,
    data: Data,
    geometry: Option<Geometry>,
    slots: Vec<Slot>,
    dirty: bool,
    cache_until: Option<Instant>,
    photo: Option<Pixmap>,
    forecast: Forecast,
    timer: Option<String>,
    text: Option<panel::Text>,
    drag: Option<(POINT, u32, bool)>,
    children: Vec<Board>,
    separate: bool,
    rows: usize,
}
thread_local! {
    static BOARD:RefCell<Board>=RefCell::new(Board{layout:Layout::load(),dirty:true,..Default::default()});
}
thread_local! { static CUSTOM_FOCUS: Cell<bool> = const { Cell::new(false) }; }
thread_local! { static GALLERY: Cell<u32> = const { Cell::new(0) }; }
pub(super) fn gallery_mask(mask: u32) {
    if GALLERY.replace(mask) != mask { invalidate(); sync(); }
}
pub(super) fn set_custom_focus(on: bool) {
    if CUSTOM_FOCUS.replace(on) != on {
        invalidate();
        sync();
    }
}
pub(super) fn invalidate() {
    BOARD.with_borrow_mut(|b| b.dirty = true)
}
pub(crate) fn tick() {
    BOARD.with(|b| {
        if let Ok(mut b) = b.try_borrow_mut() {
            b.update(false)
        }
    })
}
pub(crate) fn sync() {
    BOARD.with(|b| {
        if let Ok(mut b) = b.try_borrow_mut() {
            b.update(true)
        }
    })
}
pub(crate) fn shutdown() {
    BOARD.with_borrow_mut(|b| b.close());
}

impl Board {
    fn close(&mut self) {
        for mut c in self.children.drain(..) {
            c.close()
        }
        if !self.hwnd.is_invalid() {
            unsafe {
                let _ = DestroyWindow(std::mem::take(&mut self.hwnd));
            }
        }
        self.geometry = None;
        self.slots.clear();
        self.drag = None;
        self.photo = None;
        self.forecast = Forecast::default();
        self.text = None;
        self.data = Data::default();
        self.dirty = true;
    }
    fn ensure_window(&mut self) -> bool {
        if !self.hwnd.is_invalid() {
            return true;
        }
        unsafe {
            let Ok(module) = GetModuleHandleW(None) else { return false };
            let instance: HINSTANCE = module.into();
            let class = w!("WindowsOSDesktopWidgets");
            if crate::register(instance, class, Some(proc)).is_err() {
                return false;
            }
            let Ok(hwnd) = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                class,
                w!("WindowsOS · Widgets"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance),
                None,
            ) else {
                return false;
            };
            self.hwnd = hwnd;
            true
        }
    }
    fn update(&mut self, force: bool) {
        // Only filter the visible cards. Layout remains the user's saved selection.
        let hide_timer = !self.separate && CUSTOM_FOCUS.get() && self.layout.cards.contains(&TIMER);
        let mask = if self.separate { 0 } else { GALLERY.get() };
        let filtered = (hide_timer || mask != 0).then(|| {
            self.layout.cards.iter().copied().filter(|&id| !(id == TIMER && hide_timer) && mask & (1 << id) == 0).collect::<Vec<_>>()
        });
        let ids = filtered.as_ref().unwrap_or(&self.layout.cards);
        if !self.layout.enabled || ids.is_empty() {
            if !self.hwnd.is_invalid() || !self.children.is_empty() {
                self.close();
            }
            return;
        }
        if self.layout.free {
            if !self.hwnd.is_invalid() {
                self.close()
            }
            let ids = filtered.as_ref().unwrap_or(&self.layout.cards);
            self.children.retain_mut(|c| {
                if ids.contains(&c.layout.cards[0]) {
                    true
                } else {
                    c.close();
                    false
                }
            });
            let rows = ids.len().clamp(1, 4);
            for (n, &id) in ids.iter().enumerate() {
                if !self.children.iter().any(|c| c.layout.cards == [id]) {
                    self.children.push(Board {
                        layout: Layout { cards: vec![id], ..Default::default() },
                        dirty: true,
                        separate: true,
                        ..Default::default()
                    });
                }
                let c = self.children.iter_mut().find(|c| c.layout.cards == [id]).unwrap();
                let x = (n / rows * 1000 / ids.len().div_ceil(rows).saturating_sub(1).max(1)) as u16;
                let y = (n % rows * 1000 / (rows - 1).max(1)) as u16;
                let (x, y, small) = self.layout.individual.get(&id).copied().unwrap_or((
                    if self.layout.left { x } else { 1000 - x },
                    y,
                    self.layout.small,
                ));
                c.layout = Layout {
                    cards: vec![id],
                    enabled: true,
                    locked: self.layout.locked,
                    small,
                    screen: self.layout.screen.clone(),
                    position: Some((x.min(1000), y.min(1000))),
                    ..Default::default()
                };
                c.rows = rows;
                c.dirty |= self.dirty;
                c.update(force);
            }
            self.dirty = false;
            return;
        }
        if !self.children.is_empty() {
            self.close()
        }

        let screens = screens();
        let screen = screens.iter().find(|(_, id)| Some(id) == self.layout.screen.as_ref()).or_else(|| screens.first());
        let Some(&(monitor, _)) = screen else {
            self.close();
            return;
        };
        if crate::game::paused(monitor) {
            if !self.hwnd.is_invalid() && unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
                self.drag = None;
                unsafe {
                    if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == self.hwnd {
                        let _ = ReleaseCapture();
                    }
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
            }
            self.dirty = true;
            return;
        }
        if self.drag.is_some() || !self.ensure_window() {
            return;
        }
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return;
        }
        let (slots, height) = slots(filtered.as_ref().unwrap_or(&self.layout.cards));
        let mut dpi = crate::topbar::monitor_scale(monitor);
        if self.separate {
            dpi = dpi.min((info.rcWork.bottom - info.rcWork.top) as f32 / (106. + (HEIGHT + GAP) * self.rows as f32));
        }
        let Some(geo) = Geometry::fit(info.rcWork, dpi, &self.layout, height) else {
            self.close();
            return;
        };
        let moved = self.geometry != Some(geo);
        let visible = unsafe { IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() };
        let mut redraw = force || self.dirty || moved || !visible;
        if self.dirty {
            self.data = read_data("widgets.json");
            self.photo = if self.layout.cards.contains(&PHOTO) { slides::preview(&self.data) } else { None };
            self.dirty = false;
        }
        if self.layout.cards.contains(&PHOTO) && self.data.album.is_some() && slides::poll(&self.data, 0) {
            self.photo = slides::preview(&self.data);
            redraw = true;
        }
        if self.layout.cards.contains(&WEATHER) {
            redraw |= self.forecast.refresh(self.data.place.as_ref(), self.hwnd);
        } else {
            self.forecast = Forecast::default();
        }
        let timer = if !hide_timer && self.layout.cards.contains(&TIMER) {
            remaining().map(|v| format!("{} {v}", timer_title()))
        } else {
            None
        };
        redraw |= self.timer != timer;
        self.timer = timer;
        if self.cache_until.is_none_or(|t| Instant::now() >= t) {
            self.cache_until = Some(Instant::now() + Duration::from_secs(15));
            redraw = true;
        }
        if !redraw {
            return;
        }
        if self.geometry.is_none_or(|g| g.scale != geo.scale) || self.text.is_none() {
            self.text = panel::Text::new(geo.scale).ok();
        }
        self.slots = slots;
        self.geometry = Some(geo);
        let Some(buf) = self.render() else {
            self.dirty = true;
            return;
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        unsafe {
            if UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&POINT { x: geo.x, y: geo.y }),
                Some(&SIZE { cx: geo.w, cy: geo.h }),
                Some(buf.memdc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .is_err()
            {
                self.dirty = true;
                return;
            }
            if !visible || moved || force {
                if IsIconic(self.hwnd).as_bool() {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(above_shell(self.hwnd)),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }
    fn hit(&self, p: POINT) -> Option<u32> {
        let g = self.geometry?;
        let (x, y) = ((p.x - g.x) as f32 / g.scale, (p.y - g.y) as f32 / g.scale);
        self.slots.iter().find(|a| x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + HEIGHT).map(|a| a.id)
    }
    fn dispatch(&mut self, hwnd: HWND, msg: u32, p: POINT) -> Option<u32> {
        if self.hwnd == hwnd {
            return self.pointer(msg, p);
        }
        let c = self.children.iter_mut().find(|c| c.hwnd == hwnd)?;
        let before = c.layout.position;
        let id = c.layout.cards[0];
        let resize = msg == WM_LBUTTONUP
            && !c.layout.locked
            && c.drag.is_some_and(|(_, _, m)| !m)
            && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x11) } < 0;
        let hit = if resize {
            c.drag = None;
            unsafe {
                let _ = ReleaseCapture();
            }
            c.layout.small = !c.layout.small;
            c.update(true);
            None
        } else {
            c.pointer(msg, p)
        };
        if resize || c.layout.position != before {
            if let Some((x, y)) = c.layout.position {
                self.layout.individual.insert(id, (x, y, c.layout.small));
                let _ = write_data(FILE, &self.layout);
            }
        }
        hit
    }
    fn pointer(&mut self, msg: u32, p: POINT) -> Option<u32> {
        let g = self.geometry?;
        match msg {
            WM_RBUTTONUP => return Some(DESKTOP),
            WM_LBUTTONDOWN => {
                self.drag = Some((p, self.hit(p)?, false));
                unsafe {
                    SetCapture(self.hwnd);
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                let (start, id, mut moved) = self.drag?;
                let (dx, dy) = (p.x - start.x, p.y - start.y);
                moved |= dx.abs().max(dy.abs()) as f32 > 5. * g.scale;
                let (x, y) = g.clamp(g.x + dx, g.y + dy);
                if self.layout.locked && moved {
                    if msg == WM_LBUTTONUP {
                        self.drag = None;
                        unsafe {
                            let _ = ReleaseCapture();
                        }
                    }
                    return None;
                }
                if msg == WM_MOUSEMOVE {
                    if moved {
                        self.drag = Some((start, id, true));
                        unsafe {
                            let _ =
                                SetWindowPos(self.hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                        }
                    }
                } else {
                    self.drag = None;
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    if !moved && self.hit(p) == Some(id) {
                        let slot = self.slots.iter().find(|s| s.id == id)?;
                        let x = (p.x - g.x) as f32 / g.scale - slot.x;
                        let y = (p.y - g.y) as f32 / g.scale - slot.y;
                        if id == TIMER && y >= 83. {
                            return Some(QUICK_TIMER);
                        }
                        if id == TASKS && x <= 36. && (37.0..115.0).contains(&y) && !panel::is_open("desktop-widgets") {
                            let index = self
                                .data
                                .tasks
                                .iter()
                                .enumerate()
                                .filter(|(_, t)| t.stage != Stage::Done)
                                .nth(((y - 37.) / 26.) as usize)
                                .map(|(i, _)| i)?;
                            let mut data: Data = read_data("widgets.json");
                            if let Some(t) = data.tasks.get_mut(index)
                                && t.text == self.data.tasks[index].text
                            {
                                t.stage = Stage::Done;
                                if write_data("widgets.json", &data).is_ok() {
                                    self.dirty = true;
                                    self.update(true);
                                }
                            }
                            return None;
                        }
                        return Some(id);
                    }
                    if moved {
                        let mut layout = self.layout.clone();
                        layout.position = Some(g.offset(x, y));
                        if self.separate || write_data(FILE, &layout).is_ok() {
                            self.layout = layout;
                        }
                        self.update(true);
                    }
                }
            }
            WM_CAPTURECHANGED => {
                if self.drag.take().is_some() {
                    self.dirty = true;
                }
            }
            _ => {}
        }
        None
    }
}

// Set the z-order below application windows and above the Explorer desktop.
// Find the lowest desktop host that actually owns the desktop icons.
fn above_shell(hwnd: HWND) -> HWND {
    unsafe {
        let mut win = GetTopWindow(None).unwrap_or_default();
        let mut prev = HWND_BOTTOM;
        for _ in 0..2048 {
            if win.is_invalid() {
                break;
            }
            let mut name = [0u16; 32];
            let n = GetClassNameW(win, &mut name) as usize;
            if matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW")
                && FindWindowExW(Some(win), None, w!("SHELLDLL_DefView"), None).is_ok()
            {
                return prev;
            }
            if win != hwnd && (GetWindowLongPtrW(win, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0) == 0 {
                prev = win;
            }
            win = GetWindow(win, GW_HWNDNEXT).unwrap_or_default();
        }
        HWND_BOTTOM
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_RBUTTONUP | WM_CAPTURECHANGED => {
                let mut p = POINT::default();
                if GetCursorPos(&mut p).is_ok() {
                    let clicked = BOARD.with(|b| b.try_borrow_mut().ok()?.dispatch(hwnd, msg, p));
                    if let Some(id) = clicked {
                        if id == QUICK_TIMER {
                            timer_action(if POMODORO.get().is_some() { "pause" } else { "start" })
                        } else {
                            open_page(id);
                        }
                    }
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
