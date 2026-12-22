//! Painel de calendário (clique na hora da topbar): data por extenso e o mês em grade.

use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::panel::{Cell, CellStyle, Event, PanelContent, Widget, glyph};

const DAYS: [&str; 7] =
    ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"];
const DAYS_EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const SHORT_EN: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const SHORT: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
const MONTHS: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];
const PREV: u32 = 1001;
const NEXT: u32 = 1002;
const ADD: u32 = 1003;
const SAVE: u32 = 1004;
const CANCEL: u32 = 1005;
const TITLE: u32 = 1006;
const TIME: u32 = 1007;
const MORE: u32 = 1008;
const PAGE_BACK: u32 = 1009;
const DATE: u32 = 1010;
const DAY: u32 = 1020;
const EDIT: u32 = 1100;
const PAGE_SIZE: usize = 4;
const EVENTS_FILE: &str = "agenda-local.json";
const IMPORT_EDITS: &str = "agenda-ics-edicoes.json";

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct LocalEvent {
    #[serde(default)]
    repeat: Repeat,
    date: String,
    time: String,
    title: String,
}

#[derive(Clone)]
enum EventSource {
    Local(usize, String),
    Import(String),
}

const REPEAT: u32 = 1011;
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize, PartialEq)]
enum Repeat {
    #[default]
    Once,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}
impl Repeat {
    fn label(self) -> &'static str {
        match self {
            Self::Once => "Não repetir",
            Self::Daily => "Todo dia",
            Self::Weekly => "Toda semana",
            Self::Monthly => "Todo mês",
            Self::Yearly => "Todo ano",
        }
    }
    fn next(self) -> Self {
        match self {
            Self::Once => Self::Daily,
            Self::Daily => Self::Weekly,
            Self::Weekly => Self::Monthly,
            Self::Monthly => Self::Yearly,
            Self::Yearly => Self::Once,
        }
    }
    fn rule(self) -> Option<&'static str> {
        Some(match self {
            Self::Once => return None,
            Self::Daily => "DAILY",
            Self::Weekly => "WEEKLY",
            Self::Monthly => "MONTHLY",
            Self::Yearly => "YEARLY",
        })
    }
}
fn day_key(s: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s, "%Y%m%d").ok()
}
impl LocalEvent {
    fn falls_on(&self, day: &str) -> bool {
        use chrono::Datelike;
        if day == self.date {
            return true;
        }
        if day < self.date.as_str() || self.repeat == Repeat::Once {
            return false;
        }
        let (Some(a), Some(b)) = (day_key(&self.date), day_key(day)) else { return false };
        match self.repeat {
            Repeat::Daily => true,
            Repeat::Weekly => a.weekday() == b.weekday(),
            Repeat::Monthly => a.day() == b.day(),
            Repeat::Yearly => a.day() == b.day() && a.month() == b.month(),
            _ => false,
        }
    }
    // Only two arrivals per series are needed by the island. The calendar
    // itself evaluates the selected date directly, without a rolling horizon.
    fn next_two(self, today: chrono::NaiveDate, now: &str) -> Vec<LocalEvent> {
        use chrono::{Datelike, Days, Months};
        let Some(start) = day_key(&self.date) else { return vec![] };
        if self.repeat == Repeat::Once {
            return vec![self];
        }
        let first = start.max(today);
        let mut out = Vec::new();
        for k in 0..=12 {
            let date = match self.repeat {
                Repeat::Daily => first.checked_add_days(Days::new(k)),
                Repeat::Weekly => {
                    let delta =
                        (start.weekday().num_days_from_monday() + 7 - first.weekday().num_days_from_monday()) % 7;
                    first.checked_add_days(Days::new(k * 7 + delta as u64))
                }
                Repeat::Monthly => first
                    .with_day(1)
                    .and_then(|d| d.checked_add_months(Months::new(k as u32)))
                    .and_then(|day| day.with_day(start.day())),
                Repeat::Yearly => start.with_year(first.year() + k as i32),
                _ => None,
            };
            let Some(date) = date else { continue };
            if date < first || (date == today && !self.time.is_empty() && self.time.as_str() < now) {
                continue;
            }
            out.push(LocalEvent { date: date.format("%Y%m%d").to_string(), ..self.clone() });
            if out.len() == 2 {
                break;
            }
        }
        out
    }
}

pub(crate) fn export_local(path: &std::path::Path) -> std::io::Result<()> {
    let records: Vec<LocalEvent> = crate::profile_data::read_data(EVENTS_FILE);
    let mut text = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//WindowsOS//Agenda//PT\r\n");
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    for (i, event) in records.iter().enumerate() {
        if day_key(&event.date).is_none() || (!event.time.is_empty() && !valid_time(&event.time)) {
            continue;
        }
        text.push_str(&format!("BEGIN:VEVENT\r\nUID:windowsos-{i}@local\r\nDTSTAMP:{stamp}\r\n"));
        if event.time.is_empty() {
            text.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", event.date));
        } else {
            text.push_str(&format!("DTSTART:{}T{}00\r\n", event.date, event.time.replace(':', "")));
        }
        let title = event
            .title
            .replace('\\', "\\\\")
            .replace('\r', "")
            .replace('\n', "\\n")
            .replace(',', "\\,")
            .replace(';', "\\;");
        let mut width = 0;
        for ch in format!("SUMMARY:{title}").chars() {
            if width + ch.len_utf8() > 75 {
                text.push_str("\r\n ");
                width = 1;
            }
            text.push(ch);
            width += ch.len_utf8();
        }
        text.push_str("\r\n");
        if let Some(rule) = event.repeat.rule() {
            text.push_str(&format!("RRULE:FREQ={rule}\r\n"));
        }
        text.push_str("END:VEVENT\r\n");
    }
    text.push_str("END:VCALENDAR\r\n");
    use std::io::Write;
    std::fs::OpenOptions::new().create_new(true).write(true).open(path)?.write_all(text.as_bytes())
}

struct Draft {
    repeat: Repeat,
    source: Option<EventSource>,
    date: String,
    title: String,
    time: String,
}

fn parse_date(value: &str) -> Option<(i32, u32, u32)> {
    let mut parts = value.split('/');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some()
        || day.len() != 2
        || month.len() != 2
        || year.len() != 4
        || !day.bytes().chain(month.bytes()).chain(year.bytes()).all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let (day, month, year) = (day.parse().ok()?, month.parse().ok()?, year.parse().ok()?);
    if year < 1 || !(1..=12).contains(&month) || !(1..=days_in(year, month)).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

fn valid_time(value: &str) -> bool {
    let Some((hours, minutes)) = value.split_once(':') else { return false };
    hours.len() == 2
        && minutes.len() == 2
        && hours.bytes().chain(minutes.bytes()).all(|c| c.is_ascii_digit())
        && hours < "24"
        && minutes < "60"
}

/// Dia da semana (0 = domingo), algoritmo de Sakamoto.
fn weekday(y: i32, m: u32, d: u32) -> usize {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    (y + y / 4 - y / 100 + y / 400 + T[m as usize - 1] + d as i32).rem_euclid(7) as usize
}

fn days_in(y: i32, m: u32) -> u32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub(crate) fn week() -> (String, [(String, String, bool); 7]) {
    let now = unsafe { GetLocalTime() };
    let (year, month, today) = (now.wYear as i32, now.wMonth as u32, now.wDay as i32);
    let first = today - (weekday(year, month, today as u32) as i32 + 6) % 7;
    let previous = if month == 1 { days_in(year - 1, 12) } else { days_in(year, month - 1) } as i32;
    let current = days_in(year, month) as i32;
    let english = crate::i18n::is_english();
    let chinese = crate::i18n::is_traditional_chinese();
    let heading = if chinese {
        format!("{month}月{today}日")
    } else if english {
        format!("{} {today}", MONTHS_EN[month as usize - 1])
    } else {
        format!("{today} de {}", MONTHS[month as usize - 1])
    };
    (
        heading,
        std::array::from_fn(|index| {
            let weekday = (index + 1) % 7;
            let day = first + index as i32;
            let label = if chinese {
                ["日", "一", "二", "三", "四", "五", "六"][weekday]
            } else if english {
                SHORT_EN[weekday]
            } else {
                SHORT[weekday]
            };
            let number = if day < 1 {
                previous + day
            } else if day > current {
                day - current
            } else {
                day
            };
            (label.into(), number.to_string(), day == today)
        }),
    )
}

/// Mês mostrado (o de hoje ao abrir).
pub struct Calendar {
    year: i32,
    month: u32,
    day: u32,
    draft: Option<Draft>,
    message: Option<&'static str>,
    page: usize,
    displayed_events: Vec<(EventSource, LocalEvent)>,
}

impl Calendar {
    pub fn new() -> Self {
        let t = unsafe { GetLocalTime() };
        Self {
            year: t.wYear as i32,
            month: t.wMonth as u32,
            day: t.wDay as u32,
            draft: None,
            message: None,
            page: 0,
            displayed_events: Vec::new(),
        }
    }
    fn date(&self) -> String {
        format!("{:04}{:02}{:02}", self.year, self.month, self.day)
    }

    fn date_label(&self) -> String {
        format!("{:02}/{:02}/{:04}", self.day, self.month, self.year)
    }

    pub(crate) fn add(&mut self) {
        self.draft = Some(Draft {
            repeat: Repeat::Once,
            source: None,
            date: self.date_label(),
            title: String::new(),
            time: String::new(),
        });
        self.message = None;
    }

    fn save(&mut self) -> bool {
        let Some(draft) = self.draft.as_ref() else { return false };
        let title = draft.title.trim();
        let time = draft.time.trim();
        if title.is_empty() || title.chars().count() > 110 || (!time.is_empty() && !valid_time(time)) {
            self.message = Some("Informe um título de até 110 caracteres e um horário no formato HH:MM.");
            return true;
        }
        let Some((year, month, day)) = parse_date(draft.date.trim()) else {
            self.message = Some("Informe uma data válida no formato DD/MM/AAAA.");
            return true;
        };
        let event = LocalEvent {
            repeat: draft.repeat,
            date: format!("{year:04}{month:02}{day:02}"),
            title: title.into(),
            time: time.into(),
        };
        let saved = match &draft.source {
            Some(EventSource::Import(key)) => {
                if !imported_entries().any(|(id, _)| id == *key) {
                    self.message = Some("O evento não está mais no calendário importado.");
                    return true;
                }
                let mut edits: std::collections::BTreeMap<String, LocalEvent> =
                    crate::profile_data::read_data(IMPORT_EDITS);
                if edits.len() >= 1000 && !edits.contains_key(key) {
                    self.message = Some("A agenda atingiu o limite de edições de eventos importados.");
                    return true;
                }
                edits.insert(key.clone(), event);
                crate::profile_data::write_data(IMPORT_EDITS, &edits)
            }
            source => {
                let mut events: Vec<LocalEvent> = crate::profile_data::read_data(EVENTS_FILE);
                if let Some(EventSource::Local(index, original)) = source {
                    let Some(current) = events.get_mut(*index).filter(|current| &current.date == original) else {
                        self.message = Some("O evento foi alterado. Volte à agenda e selecione-o novamente.");
                        return true;
                    };
                    *current = event;
                } else if events.len() < 1000 {
                    events.push(event);
                } else {
                    self.message = Some("A agenda atingiu o limite de eventos locais.");
                    return true;
                }
                crate::profile_data::write_data(EVENTS_FILE, &events)
            }
        };
        if saved.is_ok() {
            self.draft = None;
            self.message = None;
            self.page = 0;
            (self.year, self.month, self.day) = (year, month, day);
        } else {
            self.message = Some("Não foi possível salvar o evento.");
        }
        true
    }
}

impl PanelContent for Calendar {
    fn width(&self) -> f32 {
        370.0
    }
    fn centered(&self) -> bool {
        true
    }

    fn field_value(&self, id: u32) -> Option<&str> {
        let draft = self.draft.as_ref()?;
        match id {
            DATE => Some(&draft.date),
            TITLE => Some(&draft.title),
            TIME => Some(&draft.time),
            _ => None,
        }
    }

    fn build(&mut self) -> Vec<Widget> {
        let t = unsafe { GetLocalTime() };
        let (ty, tm, td) = (t.wYear as i32, t.wMonth as u32, t.wDay as u32);
        let title = if crate::i18n::is_traditional_chinese() {
            const DAYS_ZH: [&str; 7] = ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"];
            format!("{ty}年{tm}月{td}日 {}", DAYS_ZH[weekday(ty, tm, td)])
        } else if crate::i18n::is_english() {
            format!("{}, {} {}, {}", DAYS_EN[weekday(ty, tm, td)], MONTHS_EN[tm as usize - 1], td, ty)
        } else {
            format!("{}, {} de {} de {}", DAYS[weekday(ty, tm, td)], td, MONTHS[tm as usize - 1], ty)
        };

        if let Some(draft) = &self.draft {
            let mut form = vec![
                Widget::Title(if draft.source.is_some() { "Editar evento" } else { "Novo evento" }.into()),
                Widget::Label("Título".into()),
                Widget::Field { id: TITLE, placeholder: "Nome do compromisso".into(), password: false },
                Widget::Label("Data".into()),
                Widget::Field { id: DATE, placeholder: "DD/MM/AAAA".into(), password: false },
                Widget::Label("Horário".into()),
                Widget::Field { id: TIME, placeholder: "HH:MM ou em branco para dia inteiro".into(), password: false },
                Widget::Button { id: SAVE, text: "Salvar evento".into(), primary: true },
                Widget::Button { id: CANCEL, text: "Voltar à agenda".into(), primary: false },
            ];
            if !matches!(draft.source, Some(EventSource::Import(_))) {
                let label = if draft.source.is_some() { "Repetição da série" } else { "Repetição" };
                form.insert(
                    7,
                    Widget::Button { id: REPEAT, text: format!("{label} · {}", draft.repeat.label()), primary: false },
                );
            }
            if let Some(message) = self.message {
                form.push(Widget::Text(message.into()));
            }
            return form;
        }

        let (y, m) = (self.year, self.month);
        let mut cells: Vec<Cell> = if crate::i18n::is_traditional_chinese() {
            ["日", "一", "二", "三", "四", "五", "六"]
                .iter()
                .map(|d| Cell { text: (*d).into(), style: CellStyle::Header, id: None })
                .collect()
        } else if crate::i18n::is_english() {
            SHORT_EN.iter().map(|d| Cell { text: (*d).into(), style: CellStyle::Header, id: None }).collect()
        } else {
            SHORT.iter().map(|d| Cell { text: (*d).into(), style: CellStyle::Header, id: None }).collect()
        };
        // Sempre 6 semanas (a altura não muda ao trocar de mês), com os dias vizinhos apagados.
        let first = weekday(y, m, 1) as u32;
        let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
        let prev_days = days_in(py, pm);
        let days = days_in(y, m);
        for i in 0..42u32 {
            let (text, style) = if i < first {
                (prev_days - first + i + 1, CellStyle::Dim)
            } else if i - first < days {
                let d = i - first + 1;
                let selected = d == self.day;
                (d, if selected { CellStyle::Accent } else { CellStyle::Normal })
            } else {
                (i - first - days + 1, CellStyle::Dim)
            };
            let id = (i >= first && i < first + days).then_some(DAY + text);
            cells.push(Cell { text: text.to_string(), style, id });
        }

        let month_title = if crate::i18n::is_traditional_chinese() {
            format!("{y}年{m}月")
        } else if crate::i18n::is_english() {
            format!("{} {}", MONTHS_EN[m as usize - 1], y)
        } else {
            format!("{} de {}", MONTHS[m as usize - 1], y)
        };
        let mut widgets = vec![
            Widget::Title(title),
            Widget::Heading {
                text: month_title,
                buttons: vec![(glyph::CHEVRON_LEFT, PREV), (glyph::CHEVRON_RIGHT, NEXT)],
            },
            Widget::Grid { cols: 7, cells },
            Widget::Heading { text: format!("Eventos · {:02}/{m:02}", self.day), buttons: vec![(0xE710, ADD)] },
        ];
        let date = self.date();
        let local: Vec<LocalEvent> = crate::profile_data::read_data(EVENTS_FILE);
        let mut events: Vec<_> = local
            .into_iter()
            .enumerate()
            .map(|(i, event)| (EventSource::Local(i, event.date.clone()), event))
            .chain(imported_effective().map(|(id, event)| (EventSource::Import(id), event)))
            .filter(|(_, event)| event.falls_on(&date))
            .collect();
        events.sort_by(|(_, a), (_, b)| (&a.time, &a.title).cmp(&(&b.time, &b.title)));
        self.page = self.page.min(events.len().saturating_sub(1) / PAGE_SIZE);
        self.displayed_events = events.iter().skip(self.page * PAGE_SIZE).take(PAGE_SIZE).cloned().collect();
        if events.is_empty() {
            widgets.push(Widget::Label("Sem eventos neste dia".into()));
        }
        for (index, (source, event)) in self.displayed_events.iter().enumerate() {
            let time = if event.time.is_empty() { "Dia inteiro" } else { &event.time };
            let origin = if matches!(source, EventSource::Import(_)) {
                " · .ics"
            } else if event.repeat != Repeat::Once {
                " · Editar série"
            } else {
                ""
            };
            widgets.push(Widget::Row {
                id: EDIT + index as u32,
                glyph: Some(0xE787),
                text: event.title.clone(),
                sub: Some(format!("{time}{origin}")),
                selected: false,
            });
        }
        if events.len() > PAGE_SIZE {
            let mut buttons = Vec::new();
            if self.page > 0 {
                buttons.push((glyph::CHEVRON_LEFT, PAGE_BACK));
            }
            if (self.page + 1) * PAGE_SIZE < events.len() {
                buttons.push((glyph::CHEVRON_RIGHT, MORE));
            }
            widgets.push(Widget::Heading { text: format!("Página {}", self.page + 1), buttons });
        }
        widgets
    }

    fn event(&mut self, ev: Event) -> bool {
        match ev {
            Event::Click(PREV | NEXT) => {
                let delta = if matches!(ev, Event::Click(PREV)) { -1 } else { 1 };
                let month = self.month as i32 - 1 + delta;
                self.year += month.div_euclid(12);
                self.month = (month.rem_euclid(12) + 1) as u32;
                self.day = self.day.min(days_in(self.year, self.month));
                self.page = 0;
            }
            Event::Click(id) if (DAY + 1..=DAY + 31).contains(&id) => {
                self.day = id - DAY;
                self.page = 0;
            }
            Event::Click(REPEAT) => {
                if let Some(draft) = &mut self.draft {
                    draft.repeat = draft.repeat.next();
                }
            }
            Event::Click(ADD) => self.add(),
            Event::Click(CANCEL) => {
                self.draft = None;
                self.message = None;
            }
            Event::Click(PAGE_BACK) => self.page = self.page.saturating_sub(1),
            Event::Click(MORE) => self.page += 1,
            Event::Click(id) if (EDIT..EDIT + PAGE_SIZE as u32).contains(&id) => {
                if let Some((source, event)) = self.displayed_events.get((id - EDIT) as usize) {
                    let Some(date) = day_key(&event.date) else { return false };
                    self.draft = Some(Draft {
                        repeat: event.repeat,
                        source: Some(source.clone()),
                        date: date.format("%d/%m/%Y").to_string(),
                        title: event.title.clone(),
                        time: event.time.clone(),
                    });
                }
            }
            Event::Text(id @ (TITLE | DATE | TIME), text) => {
                if let Some(draft) = &mut self.draft {
                    let value = match id {
                        TITLE => &mut draft.title,
                        DATE => &mut draft.date,
                        _ => &mut draft.time,
                    };
                    *value = text.into();
                }
                return false;
            }
            Event::Click(SAVE) | Event::Submit(TITLE | DATE | TIME, _) => return self.save(),
            _ => return false,
        }
        true
    }
}

pub(crate) fn agenda_path() -> std::path::PathBuf {
    crate::apps::config_path().with_file_name("agenda.ics")
}

// Convert dates only after recurrence expansion in the event's own time zone.
fn occurrence_dates(start: &str, start_line: &str, rules: &[String], budget: usize) -> Vec<(String, String, String)> {
    use chrono::{Duration, Local};
    use rrule::{RRuleSet, Tz};
    if budget == 0 || start.len() < 8 || !start.is_ascii() || day_key(&start[..8]).is_none() {
        return vec![];
    }
    let all_day = start.len() == 8;
    let time = if all_day {
        String::new()
    } else {
        if start.len() < 13 || start.as_bytes()[8] != b'T' {
            return vec![];
        }
        let time = format!("{}:{}", &start[9..11], &start[11..13]);
        if !valid_time(&time) {
            return vec![];
        }
        time
    };
    if rules.is_empty() && !start.ends_with('Z') && !start_line.contains("TZID=") {
        return vec![(start[..8].to_owned(), time, start.into())];
    }
    let simple = || vec![(start[..8].to_owned(), time.clone(), start.into())];
    let mut spec = start_line.replace(";VALUE=DATE-TIME", "").replace(";VALUE=DATE", "");
    if all_day {
        spec.push_str("T000000");
    }
    let fallback = spec.clone();
    let mut recurring = false;
    for rule in rules {
        if rule.len() > 2048 {
            continue;
        }
        if let Some(args) = rule.strip_prefix("RRULE:") {
            if recurring
                || !args
                    .split(';')
                    .any(|field| matches!(field, "FREQ=YEARLY" | "FREQ=MONTHLY" | "FREQ=WEEKLY" | "FREQ=DAILY"))
                || args
                    .split(';')
                    .any(|v| v.starts_with("BYSECOND") || v.starts_with("BYMINUTE") || v.starts_with("BYHOUR"))
            {
                continue;
            }
            recurring = true;
        }
        spec.push('\n');
        spec.push_str(&rule.replace(";VALUE=DATE-TIME", "").replace(";VALUE=DATE", ""));
    }
    let singleton = || format!("{fallback}\nRRULE:FREQ=DAILY;COUNT=1").parse::<RRuleSet>();
    let mut single = spec == fallback;
    let Ok(set) = (if single {
        singleton()
    } else {
        spec.parse::<RRuleSet>().or_else(|_| {
            single = true;
            singleton()
        })
    }) else {
        return simple();
    };
    let first = *set.get_dt_start();
    let dates = if single || set.get_rrule().is_empty() && set.get_rdate().is_empty() {
        vec![first]
    } else {
        let now = Local::now().with_timezone(&Tz::LOCAL);
        let base = first.max(now - Duration::days(180));
        set.after(base - Duration::seconds(1)).before(base + Duration::days(1830)).all(budget.min(2200) as u16).dates
    };
    dates
        .into_iter()
        .map(|date| {
            let identity = date
                .format(if all_day {
                    "%Y%m%d"
                } else if start.ends_with('Z') {
                    "%Y%m%dT%H%M%SZ"
                } else {
                    "%Y%m%dT%H%M%S"
                })
                .to_string();
            let date = if all_day { date } else { date.with_timezone(&Tz::LOCAL) };
            (
                date.format("%Y%m%d").to_string(),
                if all_day { String::new() } else { date.format("%H:%M").to_string() },
                identity,
            )
        })
        .collect()
}

fn read_events(text: &str) -> Vec<(String, LocalEvent)> {
    #[derive(Default)]
    struct Entry {
        start: String,
        start_line: String,
        rules: Vec<String>,
        title: String,
        uid: String,
        occurrence: String,
        cancelled: bool,
    }
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix([' ', '\t']) {
            if let Some(previous) = lines.last_mut() {
                previous.push_str(value);
            }
        } else {
            lines.push(line.into());
        }
    }
    let mut result = Vec::new();
    let mut event = None;
    let mut depth = 0usize;
    let mut overridden = std::collections::HashSet::new();
    let mut series_left = 128;
    for line in lines {
        let Some((property, value)) = line.split_once(':') else { continue };
        let name = property.split(';').next().unwrap_or_default().to_ascii_uppercase();
        match name.as_str() {
            "BEGIN" if value.eq_ignore_ascii_case("VEVENT") => {
                event = Some(Entry::default());
                depth = 1;
            }
            "BEGIN" if depth > 0 => depth += 1,
            "END" if depth > 0 => {
                depth -= 1;
                if depth == 0
                    && let Some(entry) = event.take()
                {
                    let base = if entry.uid.is_empty() {
                        format!("date:{}:{}", entry.start, entry.title)
                    } else {
                        format!("uid:{}:{}:", entry.uid.len(), entry.uid)
                    };
                    if !entry.occurrence.is_empty() && !entry.uid.is_empty() {
                        overridden.insert(format!("{base}{}", entry.occurrence));
                    }
                    if entry.cancelled || entry.title.is_empty() {
                        continue;
                    }
                    let is_series = !entry.rules.is_empty();
                    if is_series {
                        if series_left == 0 {
                            continue;
                        }
                        series_left -= 1;
                    }
                    let dates = occurrence_dates(
                        &entry.start,
                        &entry.start_line,
                        &entry.rules,
                        10000usize.saturating_sub(result.len()),
                    );
                    for (date, time, identity) in dates {
                        let mut key = if entry.uid.is_empty() && !is_series {
                            format!("date:{date}:{time}:{}", entry.title)
                        } else {
                            format!("{base}{}", entry.occurrence)
                        };
                        let parent = if is_series {
                            if identity != entry.start {
                                key.push_str(&identity);
                            }
                            Some(format!("{base}{identity}"))
                        } else {
                            None
                        };
                        result.push((
                            key,
                            LocalEvent { date, time, title: entry.title.clone(), repeat: Repeat::Once },
                            parent,
                        ));
                    }
                }
            }
            _ if depth == 1 => {
                let Some(entry) = &mut event else { continue };
                match name.as_str() {
                    "DTSTART" if value.as_bytes().get(..8).is_some_and(|d| d.iter().all(u8::is_ascii_digit)) => {
                        entry.start = value.into();
                        entry.start_line = line.clone();
                    }
                    "RRULE" | "EXDATE" | "RDATE" if entry.rules.len() < 128 => entry.rules.push(line.clone()),
                    "UID" => entry.uid = value.chars().take(512).collect(),
                    "RECURRENCE-ID" => entry.occurrence = value.chars().take(60).collect(),
                    "SUMMARY" => {
                        let title = &mut entry.title;
                        let mut chars = value.chars();
                        while let Some(c) = chars.next() {
                            if title.chars().count() >= 110 {
                                break;
                            }
                            title.push(if c == '\\' {
                                match chars.next() {
                                    Some('n' | 'N') => ' ',
                                    Some(c) => c,
                                    None => break,
                                }
                            } else {
                                c
                            });
                        }
                    }
                    "STATUS" => entry.cancelled = value.eq_ignore_ascii_case("CANCELLED"),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let mut seen = std::collections::HashSet::new();
    result
        .into_iter()
        .filter_map(|(key, event, parent)| {
            if parent.is_some_and(|id| overridden.contains(&id)) || !seen.insert(key.clone()) {
                None
            } else {
                Some((key, event))
            }
        })
        .collect()
}

fn imported_entries() -> impl Iterator<Item = (String, LocalEvent)> {
    thread_local! {
        static IMPORT:std::cell::RefCell<Option<(std::time::SystemTime,chrono::NaiveDate,std::rc::Rc<Vec<(String,LocalEvent)>>)>> = const {std::cell::RefCell::new(None)};
    }
    let today = chrono::Local::now().date_naive();
    let file = agenda_path();
    let list = IMPORT.with_borrow_mut(|cache| {
        let Ok(date) = file.metadata().and_then(|m| m.modified()) else { return std::rc::Rc::new(Vec::new()) };
        if let Some((stamp, day, list)) = cache
            && *stamp == date
            && *day == today
        {
            return list.clone();
        }
        let list = std::rc::Rc::new(std::fs::read_to_string(file).map(|data| read_events(&data)).unwrap_or_default());
        *cache = Some((date, today, list.clone()));
        list
    });
    (0..list.len()).map(move |i| list[i].clone())
}

fn imported_effective() -> impl Iterator<Item = (String, LocalEvent)> {
    let mut edits: std::collections::BTreeMap<String, LocalEvent> = crate::profile_data::read_data(IMPORT_EDITS);
    imported_entries().map(move |(key, original)| {
        let event = edits.remove(&key).unwrap_or(original);
        (key, event)
    })
}

fn pending(event: &LocalEvent, today: &str, time: &str) -> bool {
    event.date.as_str() > today || (event.date == today && (event.time.is_empty() || event.time.as_str() >= time))
}

fn with_events<T>(use_events: impl FnOnce(&[LocalEvent]) -> T) -> T {
    use std::cell::RefCell;
    use std::time::SystemTime;
    thread_local! {
        static CACHE: RefCell<([Option<SystemTime>; 3], Vec<LocalEvent>,i64)> = Default::default();
    }
    let profile = crate::apps::config_path();
    let paths = [agenda_path(), profile.with_file_name(EVENTS_FILE), profile.with_file_name(IMPORT_EDITS)];
    let changed = paths.map(|path| path.metadata().and_then(|m| m.modified()).ok());
    let now = chrono::Local::now();
    CACHE.with_borrow_mut(|(previous, events, minute)| {
        if *previous != changed || *minute != now.timestamp() / 60 {
            *minute = now.timestamp() / 60;
            let local: Vec<LocalEvent> = crate::profile_data::read_data(EVENTS_FILE);
            let clock = now.format("%H:%M").to_string();
            *events = local.into_iter().flat_map(|e| e.next_two(now.date_naive(), &clock)).collect();
            events.extend(imported_effective().map(|(_, event)| event));
            events.retain(|event| event.date.len() == 8 && event.date.bytes().all(|c| c.is_ascii_digit()));
            events.sort_by(|a, b| (&a.date, &a.time, &a.title).cmp(&(&b.date, &b.time, &b.title)));
            *previous = changed;
        }
        use_events(events)
    })
}

pub(crate) fn upcoming() -> Vec<String> {
    let now = unsafe { GetLocalTime() };
    let today = format!("{:04}{:02}{:02}", now.wYear, now.wMonth, now.wDay);
    let time = format!("{:02}:{:02}", now.wHour, now.wMinute);
    with_events(|events| {
        events
            .iter()
            .filter(|event| pending(event, &today, &time))
            .take(2)
            .map(|event| {
                let date = &event.date;
                let when = if event.time.is_empty() { String::new() } else { format!("{}  ", event.time) };
                format!("{}/{}  {when}{}", &date[6..8], &date[4..6], event.title)
            })
            .collect()
    })
}

pub(crate) fn reminders() -> Vec<String> {
    use std::cell::RefCell;
    thread_local! { static LAST_MINUTE: RefCell<String> = const { RefCell::new(String::new()) }; }
    let now = unsafe { GetLocalTime() };
    let date = format!("{:04}{:02}{:02}", now.wYear, now.wMonth, now.wDay);
    let time = format!("{:02}:{:02}", now.wHour, now.wMinute);
    let stamp = format!("{date}{time}");
    if LAST_MINUTE.with_borrow_mut(|last| {
        if *last == stamp {
            false
        } else {
            *last = stamp;
            true
        }
    }) {
        with_events(|events| {
            events
                .iter()
                .filter(|event| event.date == date && event.time == time)
                .map(|event| event.title.clone())
                .collect()
        })
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod agenda_tests {
    #[test]
    fn earlier_appointments_leave_room_for_all_day_and_future_events() {
        use super::*;
        let visible = |date: &str, time: &str| {
            pending(
                &LocalEvent { date: date.into(), time: time.into(), title: "Revisão".into(), repeat: Repeat::Once },
                "20261213",
                "14:00",
            )
        };
        assert!(!visible("20261213", "13:59"));
        assert!(!visible("20261212", ""));
        assert!(visible("20261213", ""));
        assert!(visible("20261213", "14:00"));
        assert!(visible("20261214", "09:00"));
    }

    #[test]
    #[ignore = "requires an isolated Windows APPDATA profile"]
    fn creates_and_reschedules_local_events() {
        use super::*;
        let profile = std::env::var_os("APPDATA").unwrap();
        assert_eq!(std::path::Path::new(&profile).file_name().unwrap(), "arc-agenda-test-profile");
        std::fs::create_dir_all(agenda_path().parent().unwrap()).unwrap();
        std::fs::write(
            agenda_path(),
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20300110\nSUMMARY:Importado\nEND:VEVENT\nEND:VCALENDAR",
        )
        .unwrap();
        let mut calendar = Calendar::new();
        calendar.add();
        calendar.event(Event::Text(TITLE, "Reunião"));
        calendar.event(Event::Text(TIME, "26:00"));
        assert!(calendar.event(Event::Click(SAVE)) && calendar.draft.is_some());
        calendar.event(Event::Text(TIME, "13:30"));
        calendar.event(Event::Text(DATE, "29/02/2031"));
        assert!(calendar.event(Event::Click(SAVE)) && calendar.draft.is_some());
        calendar.event(Event::Text(DATE, "10/01/2030"));
        assert!(calendar.event(Event::Click(SAVE)) && calendar.draft.is_none());
        calendar.build();
        assert!(calendar.event(Event::Click(EDIT + 1)));
        assert_eq!(calendar.field_value(TITLE), Some("Reunião"));
        calendar.event(Event::Text(DATE, "11/01/2030"));
        calendar.event(Event::Text(TITLE, "Revisão"));
        assert!(calendar.event(Event::Click(SAVE)) && calendar.draft.is_none());
        let records: Vec<LocalEvent> = crate::profile_data::read_data(EVENTS_FILE);
        assert_eq!(records.len(), 1);
        assert_eq!((&*records[0].date, &*records[0].title, &*records[0].time), ("20300111", "Revisão", "13:30"));
        calendar.event(Event::Click(DAY + 10));
        calendar.build();
        assert!(calendar.event(Event::Click(EDIT)));
        assert_eq!(calendar.field_value(TITLE), Some("Importado"));
        calendar.event(Event::Text(TITLE, "Importado alterado"));
        calendar.event(Event::Text(DATE, "12/01/2030"));
        assert!(calendar.event(Event::Click(SAVE)));
        let original = imported_entries().next().unwrap().1;
        let edited = imported_effective().next().unwrap().1;
        assert_eq!((&*original.title, &*original.date), ("Importado", "20300110"));
        assert_eq!((&*edited.title, &*edited.date), ("Importado alterado", "20300112"));
    }

    use super::read_events;

    #[test]
    fn repeat_dates_skip_invalid_days_and_past_times() {
        use super::*;
        let item =
            LocalEvent { date: "20280131".into(), time: "15:30".into(), title: "A".into(), repeat: Repeat::Monthly };
        let dates = item.clone().next_two(day_key("20280201").unwrap(), "14:00");
        assert_eq!(dates[0].date, "20280331");
        assert_eq!(dates[1].date, "20280531");
        assert!(!item.falls_on("20280229"));
        assert!(item.falls_on("20280531"));
        let weekly = LocalEvent { repeat: Repeat::Weekly, ..item };
        assert_eq!(weekly.next_two(day_key("20280131").unwrap(), "16:00")[0].date, "20280207");
    }
    #[test]
    fn exceptions_moved_and_cancelled_occurrences_are_not_duplicated() {
        let data = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:weekly\nSUMMARY:Série\nDTSTART:20300101T090000\nRRULE:FREQ=WEEKLY;COUNT=5\nEXDATE:20300108T090000\nEND:VEVENT\nBEGIN:VEVENT\nUID:weekly\nRECURRENCE-ID:20300115T090000\nDTSTART:20300116T103000\nSUMMARY:Alterado\nEND:VEVENT\nBEGIN:VEVENT\nUID:weekly\nRECURRENCE-ID:20300122T090000\nSTATUS:CANCELLED\nEND:VEVENT\nEND:VCALENDAR";
        let mut dates = read_events(data).into_iter().map(|(_, e)| (e.date, e.time)).collect::<Vec<_>>();
        dates.sort();
        assert_eq!(
            dates,
            vec![
                ("20300101".into(), "09:00".into()),
                ("20300116".into(), "10:30".into()),
                ("20300129".into(), "09:00".into())
            ]
        );
    }
    #[test]
    fn all_day_and_utc_and_named_zones() {
        let daily = read_events(
            "BEGIN:VEVENT\nUID:day\nSUMMARY:Dia\nDTSTART;VALUE=DATE:20300101\nRRULE:FREQ=DAILY;COUNT=4\nEXDATE;VALUE=DATE:20300102\nEND:VEVENT",
        );
        assert_eq!(daily.len(), 3);
        assert!(daily.iter().all(|(_, e)| e.time.is_empty() && e.date != "20300102"));
        let utc = read_events("BEGIN:VEVENT\nSUMMARY:Teste\nDTSTART:20300101T140000Z\nEND:VEVENT");
        let zone =
            read_events("BEGIN:VEVENT\nSUMMARY:Teste\nDTSTART;TZID=America/New_York:20300101T090000\nEND:VEVENT");
        assert_eq!(utc[0].1.time, zone[0].1.time);
        assert_eq!(utc[0].1.date, zone[0].1.date);
    }
    #[test]
    #[ignore = "uses disposable agenda"]
    fn repeat_editor_and_export() {
        use super::*;
        let profile = crate::apps::config_path();
        assert_eq!(profile.parent().unwrap().parent().unwrap().file_name().unwrap(), "repeat-test");
        let mut calendar = Calendar::new();
        calendar.add();
        calendar.event(Event::Text(TITLE, "Café, estudo; parte 2"));
        calendar.event(Event::Text(DATE, "01/01/2030"));
        calendar.event(Event::Click(REPEAT));
        calendar.event(Event::Click(REPEAT));
        calendar.event(Event::Click(SAVE));
        calendar.event(Event::Click(DAY + 8));
        calendar.build();
        assert_eq!(calendar.displayed_events.len(), 1);
        calendar.event(Event::Click(EDIT));
        assert_eq!(calendar.field_value(DATE), Some("01/01/2030"));
        calendar.event(Event::Text(TITLE, "Aula, capítulo 3"));
        calendar.event(Event::Click(SAVE));
        let path = profile.with_file_name("export.ics");
        export_local(&path).unwrap();
        let data = std::fs::read_to_string(path).unwrap();
        assert!(data.contains("FREQ=WEEKLY"));
        let list = read_events(&data);
        assert!(list.len() > 10);
        assert_eq!(list[1].1.title, "Aula, capítulo 3");
        assert_eq!(list[1].1.date, "20300108");
    }

    #[test]
    fn reads_event_folding_and_ignores_cancelled_events_and_alarm_titles() {
        let input = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261208\r\nSUMMARY:Reunião\\, projeto\r\n A\r\nBEGIN:VALARM\r\nSUMMARY:Alarme\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261209T090000\r\nSUMMARY:Cancelado\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\nEND:VCALENDAR";
        assert_eq!(
            read_events(input).into_iter().map(|(_, e)| (e.date, e.title)).collect::<Vec<_>>(),
            vec![("20261208".to_owned(), "Reunião, projetoA".to_owned())]
        );
    }
}
