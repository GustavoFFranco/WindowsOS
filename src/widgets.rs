//! Painel lateral. Notas, tarefas e preferências ficam no perfil local.
use std::cell::Cell;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, WM_APP};

use crate::profile_data::{read_data, write_data};
use crate::{calendar, panel, peripherals, weather};
use panel::{Event, PanelContent, Widget};

pub(crate) mod desktop;
mod slides;
pub(crate) mod studio;
const STUDIO: u32 = 26;
const QUICK_TIMER: u32 = 32;
const LOW: u32 = 33;
const ADD_TIMER: u32 = 34;
pub(crate) fn low_threshold() -> u8 {
    match read_data::<u8>("battery-threshold.json") {
        x @ (5 | 10 | 15 | 20 | 25 | 30) => x,
        _ => 15,
    }
}
const SLIDE_TICK: u32 = WM_APP + 199;
const STUDY: u32 = 27;
const LIBRARY: u32 = 35;
const DRAFTS: u32 = 36;
const ALBUM: u32 = 28;
const INTERVAL: u32 = 29;
const NEXT: u32 = 30;
const PREV: u32 = 31;
const DESKTOP: u32 = 25;
const AGENDA: u32 = 1;
const TASKS: u32 = 2;
const NOTES: u32 = 3;
const TIMER: u32 = 4;
const BATTERY: u32 = 5;
const WEATHER: u32 = 6;
const PHOTO: u32 = 7;
const EDIT: u32 = 8;
const BACK: u32 = 9;
const ADD_TASK: u32 = 10;
const SAVE_NOTE: u32 = 11;
const START_FOCUS: u32 = 12;
const START_BREAK: u32 = 13;
const STOP: u32 = 14;
const CHOOSE_PHOTO: u32 = 15;
const CLEAR_PHOTO: u32 = 16;
const SEARCH_CITY: u32 = 17;
const WEATHER_REFRESH: u32 = 18;
const PIN_PANEL: u32 = 19;
const TASK_PAGE_BACK: u32 = 20;
const TASK_PAGE_FORWARD: u32 = 21;
const PAUSE_TIMER: u32 = 22;
const SEND_NOTE: u32 = 23;
const LINK_NOTECRAFT: u32 = 24;
const TASK_ROWS: usize = 5;
const LOCATION: u32 = 600;
const TASK_NEXT: u32 = 100;
const TASK_REMOVE: u32 = 200;
const TOGGLE: u32 = 300;
const PROMOTE: u32 = 400;
const CARDS: [(u32, &str, u16); 7] = [
    (AGENDA, "Agenda", 0xE787),
    (TASKS, "Tarefas", 0xE73A),
    (NOTES, "Notas", 0xE70B),
    (TIMER, "Modo Foco", 0xE916),
    (BATTERY, "Baterias", 0xE83F),
    (PHOTO, "Foto", 0xEB9F),
    (WEATHER, "Clima", 0xE706),
];
pub(crate) const WM_TICK: u32 = WM_APP + 181;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
enum Stage {
    Todo,
    Waiting,
    Done,
}

impl Stage {
    const ALL: [Stage; 3] = [Self::Todo, Self::Waiting, Self::Done];
    fn label(self) -> &'static str {
        match self {
            Self::Todo => "A fazer",
            Self::Waiting => "Aguardando",
            Self::Done => "Concluído",
        }
    }
    fn next(self) -> Self {
        match self {
            Self::Todo => Self::Waiting,
            Self::Waiting => Self::Done,
            Self::Done => Self::Todo,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct Task {
    text: String,
    stage: Stage,
}

#[derive(Clone, Deserialize, Serialize)]
struct Data {
    note: String,
    #[serde(default)]
    study_note: String,
    tasks: Vec<Task>,
    photo: Option<String>,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    interval: u32,
    #[serde(deserialize_with = "unique_cards")]
    shown: Vec<u32>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    place: Option<weather::Place>,
}

fn unique_cards<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<u32>, D::Error> {
    let mut seen = Vec::new();
    for id in Vec::<u32>::deserialize(input)? {
        if CARDS.iter().any(|c| c.0 == id) && !seen.contains(&id) {
            seen.push(id);
        }
    }
    Ok(seen)
}

impl Default for Data {
    fn default() -> Self {
        Self {
            note: String::new(),
            study_note: String::new(),
            tasks: Vec::new(),
            photo: None,
            album: None,
            interval: 30,
            pinned: false,
            shown: vec![AGENDA, TASKS, NOTES, TIMER, BATTERY],
            place: None,
        }
    }
}

#[derive(Clone, Copy)]
struct Timer {
    ends: Instant,
    total: Duration,
    rest: bool,
    paused: Option<Duration>,
}

impl Timer {
    fn new(now: Instant, rest: bool, minutes: u64) -> Self {
        let total = Duration::from_secs(minutes * 60);
        Self { ends: now + total, total, rest, paused: None }
    }
    fn extend(&mut self) {
        let extra = Duration::from_secs(5 * 60);
        self.total += extra;
        if let Some(left) = &mut self.paused {
            *left += extra;
        } else {
            self.ends += extra;
        }
    }
    fn left(self, now: Instant) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(now))
    }
    fn toggle(&mut self, now: Instant) {
        if let Some(left) = self.paused.take() {
            self.ends = now + left;
        } else {
            self.paused = Some(self.left(now));
        }
    }
}

pub(crate) fn timer_title() -> &'static str {
    match POMODORO.get() {
        Some(t) if t.paused.is_some() => "Pausado",
        Some(t) if t.rest => "Intervalo",
        _ => "Foco",
    }
}

pub(crate) fn timer_paused() -> bool {
    POMODORO.get().is_some_and(|t| t.paused.is_some())
}

pub(crate) fn focus_level() -> &'static str {
    if POMODORO.get().is_some_and(|t| t.rest) { return "Intervalo"; }
    match studio::level() {
        1 => "Equilibrado",
        2 => "Intenso",
        _ => "Leve",
    }
}

pub(crate) fn quiet_level() -> u8 {
    match POMODORO.get() {
        Some(timer) if !timer.rest && timer.paused.is_none() => studio::level(),
        _ => 0,
    }
}

fn timer_changed() {
    crate::island_alerts::focus_changed();
    studio::publish_clock();
    crate::topbar::island_changed();
    desktop::invalidate();
    panel::notify(WM_TICK, 0);
}

pub(crate) fn timer_action(action: &str) {
    if action == "open" {
        studio::open("study");
        return;
    }
    if change_timer(action, Instant::now()) {
        timer_changed();
    }
}

fn change_timer(action: &str, now: Instant) -> bool {
    match (action, POMODORO.get()) {
        ("start" | "rest", None) => {
            let rest = action == "rest";
            DONE.set(false);
            ALERT.set(None);
            POMODORO.set(Some(Timer::new(now, rest, studio::duration(rest))));
        }
        ("pause" | "hold" | "resume" | "add", Some(mut timer)) if !timer.left(now).is_zero() => {
            match action {
                "add" => timer.extend(),
                "hold" if timer.paused.is_some() => return false,
                "resume" if timer.paused.is_none() => return false,
                _ => timer.toggle(now),
            }
            POMODORO.set(Some(timer));
        }
        ("stop", Some(_)) => {
            POMODORO.set(None);
            DONE.set(false);
            ALERT.set(None);
        }
        _ => return false,
    }
    true
}

thread_local! {
    static POMODORO: Cell<Option<Timer>> = const { Cell::new(None) };
    static DONE: Cell<bool> = const { Cell::new(false) };
    static LAST_REST: Cell<bool> = const { Cell::new(false) };
    static ALERT: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(crate) fn remaining() -> Option<String> {
    let timer = POMODORO.get()?;
    let seconds = timer.left(Instant::now()).as_millis().div_ceil(1000);
    Some(format!("{:02}:{:02}", seconds / 60, seconds % 60))
}

pub(crate) fn island_badge() -> Option<String> {
    remaining().or_else(|| ALERT.get().map(|_| if LAST_REST.get() { "Fim do intervalo" } else { "Sessão concluída" }.into()))
}

pub(crate) fn tick() {
    let now = Instant::now();
    let timer = POMODORO.get().filter(|timer| timer.paused.is_none());
    let expired = ALERT.get().is_some_and(|until| now >= until);
    if expired {
        ALERT.set(None);
    }
    if let Some(timer) = timer.filter(|timer| now >= timer.ends) {
        POMODORO.set(None);
        DONE.set(true);
        LAST_REST.set(timer.rest);
        ALERT.set(Some(now + Duration::from_secs(6)));
        if !timer.rest {
            studio::complete(timer.total);
        }
        timer_changed();
    } else if timer.is_some() || expired {
        crate::topbar::island_changed();
        panel::notify(WM_TICK, 0);
    }
    studio::tick();
    desktop::tick();
    if panel::is_open("desktop-widgets") {
        panel::notify(SLIDE_TICK, 0);
    }
    if crate::notecraft::tick() {
        panel::notify(WM_TICK, 0);
    }
}

pub(crate) fn open() {
    if panel::is_open("desktop-widgets") {
        panel::close();
    } else {
        open_page(BACK)
    }
}

pub(crate) fn open_desktop() {
    open_page(DESKTOP)
}

fn open_page(page: u32) {
    let item = unsafe {
        let mut point = POINT::default();
        if GetCursorPos(&mut point).is_err() {
            return;
        }
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return;
        }
        let (right, top) = (info.rcWork.right - 6, info.rcWork.top + 6);
        RECT { left: right - 1, right, top: top - 1, bottom: top }
    };
    let key = if page == DESKTOP { "desktop-options" } else { "desktop-widgets" };
    if panel::is_open(key) {
        panel::close();
    }
    panel::toggle(key, item, || {
        let content = Widgets {
            data: read_data("widgets.json"),
            page: BACK,
            error: false,
            offset: 0,
            agenda: None,
            photo: None,
            places: Vec::new(),
            forecast: None,
            weather_request: None,
            weather_message: None,
            draft: None,
            note_message: None,
        };
        Box::new(content)
    });
    if page != BACK {
        panel::select_page(key, page);
    }
}

struct Widgets {
    data: Data,
    draft: Option<String>,
    note_message: Option<&'static str>,
    page: u32,
    error: bool,
    offset: usize,
    agenda: Option<calendar::Calendar>,
    photo: Option<tiny_skia::Pixmap>,
    places: Vec<weather::Place>,
    forecast: Option<weather::Forecast>,
    weather_request: Option<std::sync::mpsc::Receiver<weather::ResultData>>,
    weather_message: Option<&'static str>,
}

fn button(id: u32, label: &str) -> Widget {
    Widget::Button { id, text: label.into(), primary: false }
}

fn row(id: u32, glyph: u16, label: String, sub: Option<String>) -> Widget {
    Widget::Row { id, glyph: Some(glyph), text: label, sub, selected: false }
}

impl Widgets {
    fn save(&mut self, updated: Data) -> bool {
        self.error = write_data("widgets.json", &updated).is_err();
        if !self.error {
            self.data = updated;
            desktop::invalidate();
        }
        true
    }

    fn summary(&self, id: u32) -> String {
        match id {
            AGENDA => calendar::upcoming().into_iter().next().unwrap_or_else(|| calendar::week().0),
            NOTES if self.data.note.is_empty() => "Escreva uma nota rápida".into(),
            NOTES => self.data.note.clone(),
            TASKS => {
                let done = self.data.tasks.iter().filter(|t| matches!(t.stage, Stage::Done)).count();
                format!("{done}/{} concluídas", self.data.tasks.len())
            }
            TIMER => remaining()
                .map(|t| format!("{} · {t}", timer_title()))
                .unwrap_or_else(|| format!("{} min · {}", studio::duration(false), focus_level())),
            BATTERY => crate::status::battery().map_or_else(
                || "Bateria dos dispositivos".into(),
                |battery| format!("Computador · {}%", battery.percent),
            ),
            PHOTO if self.data.album.is_some() => "Apresentação de fotos".into(),
            PHOTO if self.data.photo.is_none() => "Escolha uma foto local".into(),
            PHOTO => "Foto selecionada".into(),
            WEATHER => self
                .forecast
                .as_ref()
                .map(|f| f.now.clone())
                .or_else(|| self.data.place.as_ref().map(|p| p.name.clone()))
                .unwrap_or_else(|| "Escolha uma cidade".into()),
            _ => String::new(),
        }
    }

    fn timer(&self, out: &mut Vec<Widget>) {
        if let Some(time) = remaining() {
            out.push(Widget::FocusStrip {
                time, title: timer_title().into(), level: focus_level().into(), paused: timer_paused(),
                toggle: PAUSE_TIMER, add: ADD_TIMER, stop: STOP, settings: STUDY, expand: None,
            });
        } else {
            if DONE.get() {
                out.push(Widget::Text(if LAST_REST.get() { "Intervalo concluído." } else { "Sessão concluída." }.into()));
            }
            out.push(button(STUDY, &format!("Ajustar foco · {}", focus_level())));
            out.push(button(START_FOCUS, &format!("Iniciar {} min de foco", studio::duration(false))));
            out.push(button(START_BREAK, &format!("Iniciar {} min de pausa", studio::duration(true))));
        }
    }

    fn note(&self) -> &str {
        if self.page == TIMER { &self.data.study_note } else { &self.data.note }
    }

    fn save_note(&mut self, text: &str) -> bool {
        if text.chars().count() > 1000 || text.contains('\0') {
            self.note_message = Some("Use até 1.000 caracteres. A anotação anterior foi preservada.");
            return false;
        }
        let mut data = self.data.clone();
        let dest = if self.page == TIMER { &mut data.study_note } else { &mut data.note };
        *dest = text.trim().into();
        self.save(data);
        self.note_message = (!self.error).then_some("Anotação salva no WindowsOS.");
        !self.error
    }
}

impl PanelContent for Widgets {
    fn width(&self) -> f32 {
        if self.page == TASKS { 510.0 } else { 360.0 }
    }
    fn liquid(&self) -> bool {
        true
    }
    fn stays_open(&self) -> bool {
        self.data.pinned
    }
    fn field_value(&self, id: u32) -> Option<&str> {
        if id == SAVE_NOTE {
            return Some(self.note());
        }
        self.agenda.as_ref()?.field_value(id)
    }

    fn build(&mut self) -> Vec<Widget> {
        let title = CARDS.iter().find(|(id, _, _)| *id == self.page).map(|(_, label, _)| *label);
        let mut out = vec![Widget::Heading {
            text: if self.page == DESKTOP {
                "Widgets na área de trabalho".into()
            } else if self.page == EDIT {
                "Editar painel".into()
            } else {
                title.unwrap_or("Painel lateral").into()
            },
            buttons: if self.page == BACK {
                vec![(0xE7F4, DESKTOP), (0xE713, EDIT)]
            } else {
                vec![(panel::glyph::CHEVRON_LEFT, BACK)]
            },
        }];
        match self.page {
            BACK => {
                out.push(Widget::Grid {
                    cols: 3,
                    cells: [(LIBRARY, "Biblioteca"), (STUDY, "Modo Foco"), (STUDIO, "Widgets")]
                        .into_iter().map(|(id, text)| panel::Cell {
                            text: text.into(), id: Some(id), style: panel::CellStyle::Action,
                        }).collect(),
                });
                for id in &self.data.shown {
                    if let Some((id, label, glyph)) = CARDS.iter().find(|(id2, _, _)| id2 == id) {
                        out.push(row(*id, *glyph, (*label).into(), Some(self.summary(*id))));
                    }
                }
                if self.data.shown.is_empty() {
                    out.push(button(EDIT, "Escolher widgets"));
                }
            }
            DESKTOP => desktop::options(&mut out),
            EDIT => {
                out.push(button(DESKTOP, "Widgets na área de trabalho"));
                out.push(Widget::Toggle {
                    id: PIN_PANEL,
                    on: self.data.pinned,
                    text: "Manter aberto ao clicar fora".into(),
                    icon: None,
                });
                let order = self
                    .data
                    .shown
                    .iter()
                    .copied()
                    .chain(CARDS.iter().map(|c| c.0).filter(|id| !self.data.shown.contains(id)));
                let items: Vec<_> = order
                    .filter_map(|id| {
                        let (_, label, icon) = CARDS.iter().find(|(value, _, _)| *value == id)?;
                        let position = self.data.shown.iter().position(|value| *value == id);
                        Some(panel::Item {
                            id: TOGGLE + id,
                            icon: None,
                            glyph: *icon,
                            text: (*label).into(),
                            hint: if position.is_some() { "Visível".into() } else { "Oculto".into() },
                            button: position
                                .filter(|&i| i > 0)
                                .map(|_| (0xE70E, "Mover para cima".into(), PROMOTE + id)),
                        })
                    })
                    .collect();
                out.push(Widget::List { rows: items.len(), items, selected: None, scroll: None, big: false });
            }
            AGENDA => {
                if let Some(agenda) = &mut self.agenda {
                    out.extend(agenda.build());
                }
            }
            NOTES | TIMER => {
                if self.page == TIMER {
                    self.timer(&mut out);
                    out.push(Widget::Separator);
                }
                out.push(Widget::Label(if self.page == TIMER { "Anotação de estudo" } else { "Nota rápida" }.into()));
                out.push(Widget::Field { id: SAVE_NOTE, placeholder: "Digite uma anotação".into(), password: false });
                out.push(Widget::Label("Enter salva no WindowsOS.".into()));
                out.push(button(SEND_NOTE, "Salvar e enviar ao NoteCraft"));
                out.push(button(LINK_NOTECRAFT, "Configurar NoteCraft…"));
                if let Some(message) = self.note_message.or_else(crate::notecraft::message) {
                    out.push(Widget::Text(message.into()));
                }
            }
            TASKS => {
                out.push(Widget::Field {
                    id: ADD_TASK,
                    placeholder: "Nova tarefa · pressione Enter".into(),
                    password: false,
                });
                let counts = Stage::ALL.map(|stage| self.data.tasks.iter().filter(|task| task.stage == stage).count());
                let pages = counts.iter().copied().max().unwrap_or(0).div_ceil(TASK_ROWS).max(1);
                self.offset = self.offset.min(pages - 1);
                let mut index = 0;
                let columns = Stage::ALL.map(|stage| {
                    let count = counts[index];
                    index += 1;
                    let cards = self
                        .data
                        .tasks
                        .iter()
                        .enumerate()
                        .filter(|(_, task)| task.stage == stage)
                        .skip(self.offset * TASK_ROWS)
                        .take(TASK_ROWS)
                        .map(|(i, task)| (TASK_NEXT + i as u32, task.text.clone(), TASK_REMOVE + i as u32))
                        .collect();
                    panel::TaskColumn { title: stage.label().into(), count, cards }
                });
                out.push(Widget::TaskBoard(columns));
                if pages > 1 {
                    let mut buttons = Vec::new();
                    if self.offset > 0 {
                        buttons.push((panel::glyph::CHEVRON_LEFT, TASK_PAGE_BACK));
                    }
                    if self.offset + 1 < pages {
                        buttons.push((panel::glyph::CHEVRON_RIGHT, TASK_PAGE_FORWARD));
                    }
                    out.push(Widget::Heading { text: format!("Página {} de {pages}", self.offset + 1), buttons });
                }
                out.push(Widget::Label("Arraste entre as colunas ou clique para avançar.".into()));
            }
            BATTERY => {
                out.push(Widget::Text(self.summary(BATTERY)));
                out.push(button(LOW, &format!("Alerta em {}% · Alterar", low_threshold())));
                let devices: Vec<_> = peripherals::devices()
                    .into_iter()
                    .filter_map(|d| d.percent.map(|p| format!("{} · {p}%", d.category.label())))
                    .take(5)
                    .collect();
                if devices.is_empty() {
                    out.push(Widget::Text("Nenhum periférico informou sua bateria.".into()));
                }
                out.extend(devices.into_iter().map(Widget::Text));
            }
            PHOTO => {
                if let Some(photo) = &self.photo {
                    out.push(Widget::WidgetPhoto(photo.clone()));
                } else {
                    out.push(Widget::Text("Escolha uma imagem que o Windows consiga abrir.".into()));
                }
                out.push(button(CHOOSE_PHOTO, "Escolher foto…"));
                out.push(button(ALBUM, "Escolher pasta de fotos…"));
                if let Some(folder) = &self.data.album {
                    out.push(Widget::Text(folder.clone()));
                    out.push(button(
                        INTERVAL,
                        &format!("Trocar a cada {} s · Alterar", slides::seconds(self.data.interval)),
                    ));
                    out.push(Widget::Heading {
                        text: "Apresentação".into(),
                        buttons: vec![(panel::glyph::CHEVRON_LEFT, PREV), (panel::glyph::CHEVRON_RIGHT, NEXT)],
                    });
                }
                if self.data.photo.is_some() || self.data.album.is_some() {
                    out.push(button(CLEAR_PHOTO, "Remover do painel"));
                }
            }
            WEATHER => {
                out.push(Widget::Field {
                    id: SEARCH_CITY,
                    placeholder: "Cidade · pressione Enter".into(),
                    password: false,
                });
                for (i, place) in self.places.iter().enumerate() {
                    out.push(row(
                        LOCATION + i as u32,
                        0xE707,
                        place.name.clone(),
                        Some(
                            [place.admin1.as_str(), place.country.as_str()]
                                .into_iter()
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "),
                        ),
                    ));
                }
                if let Some(place) = &self.data.place {
                    out.push(Widget::Heading { text: place.name.clone(), buttons: vec![(0xE72C, WEATHER_REFRESH)] });
                }
                if let Some(forecast) = &self.forecast {
                    out.push(Widget::Title(forecast.now.clone()));
                    if !forecast.hours.is_empty() {
                        out.push(Widget::Label(forecast.hours.iter().take(4).cloned().collect::<Vec<_>>().join("   ")))
                    }
                    out.extend(forecast.days.iter().cloned().map(Widget::Text));
                    out.push(Widget::Label("Previsão por Open-Meteo".into()));
                }
                if let Some(message) = self.weather_message {
                    out.push(Widget::Text(message.into()));
                }
            }
            _ => {}
        }
        if self.error {
            out.push(Widget::Text("Não foi possível salvar a alteração.".into()));
        }
        out
    }

    fn event(&mut self, event: Event) -> bool {
        if let Some(agenda) = &mut self.agenda
            && matches!(event, Event::Click(id) | Event::Text(id, _) | Event::Submit(id, _) if id >= 1000)
        {
            return agenda.event(event);
        }
        if let Event::Text(SAVE_NOTE, text) = event {
            self.draft = Some(text.to_owned());
            self.note_message = Some("Pressione Enter para salvar.");
            return true;
        }
        if self.page == DESKTOP
            && let Some(saved) = desktop::option_event(&event)
        {
            self.error = !saved;
            return true;
        }
        let mut data = self.data.clone();
        match event {
            Event::Click(id @ (STUDIO | STUDY | LIBRARY | DRAFTS)) => {
                if let Some(draft) = self.draft.clone()
                    && !self.save_note(&draft)
                {
                    return true;
                }
                panel::close();
                studio::open(match id {
                    STUDY => "study",
                    LIBRARY => "library",
                    DRAFTS => "drafts",
                    _ => "widgets",
                });
                false
            }
            Event::Click(id)
                if id == BACK || id == EDIT || id == DESKTOP || CARDS.iter().any(|(value, _, _)| *value == id) =>
            {
                self.draft = None;
                self.note_message = None;
                self.page = id;
                self.agenda = (id == AGENDA).then(calendar::Calendar::new);
                if id == WEATHER
                    && self.forecast.is_none()
                    && self.weather_request.is_none()
                    && let Some(place) = self.data.place.clone()
                {
                    self.weather_request = Some(weather::load(panel::hwnd(), place));
                    self.weather_message = Some("Buscando previsão…");
                }
                if id == PHOTO {
                    self.photo = slides::preview(&self.data);
                }
                true
            }
            Event::Toggle(PIN_PANEL, on) => {
                data.pinned = on;
                self.save(data)
            }
            Event::Click(id) if CARDS.iter().any(|(value, _, _)| TOGGLE + *value == id) => {
                let id = id - TOGGLE;
                if data.shown.contains(&id) {
                    data.shown.retain(|&value| value != id);
                } else {
                    data.shown.push(id);
                }
                self.save(data)
            }
            Event::Click(id) if CARDS.iter().any(|(value, _, _)| PROMOTE + *value == id) => {
                let id = id - PROMOTE;
                if let Some(pos) = data.shown.iter().position(|&value| value == id).filter(|&i| i > 0) {
                    data.shown.swap(pos, pos - 1);
                    return self.save(data);
                }
                false
            }
            Event::Submit(SAVE_NOTE, text) => {
                self.save_note(text);
                true
            }
            Event::Click(SEND_NOTE) => {
                let note = self.draft.clone().unwrap_or_else(|| self.note().to_owned());
                if self.save_note(&note) {
                    self.note_message = None;
                    crate::notecraft::send(note.trim().to_owned());
                }
                true
            }
            Event::Click(LINK_NOTECRAFT) => {
                if let Some(draft) = self.draft.clone()
                    && !self.save_note(&draft)
                {
                    return true;
                }
                panel::close();
                crate::settings::open_study_settings();
                false
            }
            Event::Submit(ADD_TASK, text) if !text.trim().is_empty() && data.tasks.len() < 64 => {
                data.tasks.insert(0, Task { text: text.trim().chars().take(90).collect(), stage: Stage::Todo });
                self.offset = 0;
                self.save(data)
            }
            Event::Click(TASK_PAGE_BACK) if self.page == TASKS => {
                self.offset = self.offset.saturating_sub(1);
                true
            }
            Event::Click(TASK_PAGE_FORWARD) if self.page == TASKS => {
                self.offset += 1;
                true
            }
            Event::MoveTask(id, lane) if self.page == TASKS && (TASK_NEXT..TASK_REMOVE).contains(&id) => {
                let (Some(task), Some(&stage)) = (data.tasks.get_mut((id - TASK_NEXT) as usize), Stage::ALL.get(lane))
                else {
                    return false;
                };
                task.stage = stage;
                self.save(data)
            }
            Event::Key(key) if self.page == TASKS => {
                use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_UP};
                if key == VK_UP.0 {
                    self.offset = self.offset.saturating_sub(1);
                    true
                } else if key == VK_DOWN.0 {
                    self.offset += 1;
                    true
                } else {
                    false
                }
            }
            Event::Click(id) if (TASK_NEXT..TASK_REMOVE).contains(&id) => {
                if let Some(task) = data.tasks.get_mut((id - TASK_NEXT) as usize) {
                    task.stage = task.stage.next();
                    return self.save(data);
                }
                false
            }
            Event::Click(id) if (TASK_REMOVE..TOGGLE).contains(&id) => {
                let pos = (id - TASK_REMOVE) as usize;
                if pos < data.tasks.len() {
                    data.tasks.remove(pos);
                    return self.save(data);
                }
                false
            }
            Event::Click(START_FOCUS | START_BREAK) => {
                timer_action(if matches!(event, Event::Click(START_BREAK)) { "rest" } else { "start" });
                true
            }
            Event::Click(id @ (PAUSE_TIMER | ADD_TIMER | STOP)) => {
                timer_action(match id { PAUSE_TIMER => "pause", ADD_TIMER => "add", _ => "stop" });
                true
            }
            Event::Submit(SEARCH_CITY, text) if self.page == WEATHER && text.trim().len() >= 2 => {
                let city = text.trim().chars().take(80).collect();
                self.places.clear();
                self.weather_request = Some(weather::search(panel::hwnd(), city));
                self.weather_message = Some("Buscando cidades…");
                true
            }
            Event::Click(id) if (LOCATION..LOCATION + 5).contains(&id) => {
                let Some(place) = self.places.get((id - LOCATION) as usize).cloned() else {
                    return false;
                };
                data.place = Some(place.clone());
                self.save(data);
                if !self.error {
                    self.places.clear();
                    self.forecast = None;
                    self.weather_request = Some(weather::load(panel::hwnd(), place));
                    self.weather_message = Some("Buscando previsão…");
                }
                true
            }
            Event::Click(WEATHER_REFRESH) => {
                let Some(place) = self.data.place.clone() else {
                    return false;
                };
                self.weather_request = Some(weather::load(panel::hwnd(), place));
                self.weather_message = Some("Atualizando previsão…");
                true
            }
            Event::Click(LOW) => {
                let value = low_threshold();
                self.error = write_data("battery-threshold.json", &if value >= 30 { 5 } else { value + 5 }).is_err();
                desktop::invalidate();
                true
            }
            Event::Click(ALBUM) => {
                let Some(dir) = crate::folders::choose_folder(panel::hwnd(), "Escolha uma pasta de fotos") else {
                    return false;
                };
                data.photo = None;
                data.album = Some(dir);
                self.photo = None;
                self.save(data)
            }
            Event::Click(INTERVAL) => {
                data.interval = slides::next_interval(data.interval);
                self.save(data)
            }
            Event::Click(NEXT | PREV) => {
                slides::advance(matches!(event, Event::Click(PREV)));
                true
            }
            Event::Click(CHOOSE_PHOTO) => {
                let Some(path) = crate::settings::choose_file(panel::hwnd(), false) else {
                    return false;
                };
                let path = path.to_string_lossy();
                self.photo = desktop::photo_bgra(&path);
                if self.photo.is_none() {
                    return true;
                }
                data.album = None;
                data.photo = Some(path.into_owned());
                self.save(data)
            }
            Event::Click(CLEAR_PHOTO) => {
                self.photo = None;
                data.album = None;
                data.photo = None;
                self.save(data)
            }
            _ => false,
        }
    }

    fn notify(&mut self, msg: u32, _: usize) -> bool {
        if msg == weather::WM_WEATHER
            && let Some(result) = self.weather_request.as_ref().and_then(|rx| rx.try_recv().ok())
        {
            self.weather_request = None;
            self.weather_message = None;
            match result {
                weather::ResultData::Places(items) => {
                    if items.is_empty() {
                        self.weather_message = Some("Nenhuma cidade encontrada.");
                    }
                    self.places = items;
                }
                weather::ResultData::Forecast(forecast) => {
                    if self.page == WEATHER
                        && let Some((temp, condition)) = forecast.now.split_once(" · ")
                    {
                        crate::island_alerts::show(crate::island_alerts::Kind::Weather, condition, temp);
                    }
                    self.forecast = Some(forecast);
                }
                weather::ResultData::Unavailable => self.weather_message = Some("Clima indisponível. Tente novamente."),
            }
            return matches!(self.page, BACK | WEATHER);
        }
        if msg == SLIDE_TICK && self.page == PHOTO && self.data.album.is_some() {
            let changed = slides::poll(&self.data, 1);
            if changed || self.photo.is_none() {
                self.photo = slides::preview(&self.data);
                return true;
            }
        }
        if msg == WM_TICK {
            let latest:Data = read_data("widgets.json");
            self.data.tasks = latest.tasks;
        }
        msg == WM_TICK && matches!(self.page, TIMER | NOTES | TASKS | BACK)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn panel_removes_duplicate_cards_without_changing_the_order() {
        use super::*;
        let data: Data = serde_json::from_str(
            r#"{"note":"nota","tasks":[],"photo":null,"shown":[4,1,4,3,0,1,77]}"#
        ).unwrap();
        assert_eq!(data.shown, [TIMER, AGENDA, NOTES]);
        assert_eq!(data.note, "nota");
    }

    #[test]
    fn paused_study_preserves_time_and_legacy_notes() {
        use super::*;
        let data: Data =
            serde_json::from_str(r#"{"note":"minha nota","tasks":[],"photo":null,"shown":[3,4]}"#).unwrap();
        assert_eq!(data.note, "minha nota");
        assert!(data.study_note.is_empty());
        let start = Instant::now();
        let mut timer = Timer::new(start, false, 25);
        timer.toggle(start + Duration::from_secs(60));
        assert_eq!(timer.left(start + Duration::from_secs(5000)).as_secs(), 1440);
        timer.toggle(start + Duration::from_secs(5000));
        assert_eq!(timer.left(start + Duration::from_secs(5060)).as_secs(), 1380);
    }
    #[test]
    #[ignore = "uses a Windows desktop and an isolated APPDATA profile"]
    fn moves_task_to_waiting_lane_and_persists_it() {
        use super::*;
        let profile = std::env::var_os("APPDATA").unwrap();
        assert_eq!(std::path::Path::new(&profile).file_name().unwrap(), "arc-widgets-test-profile");
        use windows::core::w;
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            );
            let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
            crate::register(module.into(), w!("ArcDockWinGlass"), Some(crate::glass_proc)).unwrap();
        }
        crate::i18n::initialize();
        let data =
            Data { tasks: vec![Task { text: "Revisar orçamento".into(), stage: Stage::Todo }], ..Data::default() };
        panel::toggle("task-board-test", RECT { left: 600, right: 601, top: 42, bottom: 43 }, || {
            Box::new(Widgets {
                data,
                page: TASKS,
                error: false,
                offset: 0,
                agenda: None,
                photo: None,
                places: Vec::new(),
                forecast: None,
                weather_request: None,
                weather_message: None,
                draft: None,
                note_message: None,
            })
        });
        panel::test_move_first_task_to_second_lane();
        let saved: Data = read_data("widgets.json");
        assert_eq!(saved.tasks.len(), 1);
        assert!(saved.tasks[0].stage == Stage::Waiting);
        panel::close();
    }
}
