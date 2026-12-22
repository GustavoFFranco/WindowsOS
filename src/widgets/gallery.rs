//! Native data for the local desktop surface. Website tiles have no IPC channel.
use super::*;
use crate::{media, status};
use std::collections::HashSet;
use windows::Win32::Security::Cryptography::{
    CRYPT_STRING, CRYPT_STRING_BASE64, CRYPT_STRING_NOCRLF, CryptBinaryToStringW,
};
use windows::core::PWSTR;

#[derive(Default)]
struct Feed {
    cards: HashSet<String>,
    last: Value,
    weather: desktop::Forecast,
    usage: Option<status::Usage>,
    photo: Option<(Option<String>, Option<String>)>,
    cover: Option<media::Artwork>,
    refresh: Option<Instant>,
}
thread_local! { static FEED:RefCell<Feed>=RefCell::new(Feed::default()); }

fn post(data: Value) {
    HOST.with_borrow(|h| {
        if let Some(h) = h {
            let _ = h.send.send(data);
        }
    });
}
pub(super) fn reset() {
    FEED.replace(Feed::default());
    crate::topbar::desktop_devices(false);
    desktop::gallery_mask(0);
}

fn covered(keys: &HashSet<String>) -> u32 {
    [
        ("calendar", AGENDA),
        ("tasks", TASKS),
        ("notes", NOTES),
        ("battery", BATTERY),
        ("photos", PHOTO),
        ("weather", WEATHER),
    ]
    .into_iter()
    .filter(|(key, _)| keys.contains(*key))
    .fold(0, |mask, (_, id)| mask | (1 << id))
}

fn move_task(data: &mut Data, m: &Value) -> bool {
    let Some(i) = m["index"].as_u64() else {
        return false;
    };
    let Some(t) = data.tasks.get_mut(i as usize) else {
        return false;
    };
    if m["text"].as_str() != Some(t.text.as_str())
        || m["stage"] != serde_json::to_value(t.stage).unwrap_or_default()
    {
        return false;
    }
    t.stage = match m["target"].as_str() {
        Some("Todo") => Stage::Todo,
        Some("Waiting") => Stage::Waiting,
        Some("Done") => Stage::Done,
        _ => t.stage.next(),
    };
    true
}

pub(super) fn event(m: &Value) {
    use media::Action;
    match m["action"].as_str().unwrap_or("") {
        "subscribe" => {
            let cards: HashSet<_> = m["keys"]
                .as_array()
                .into_iter()
                .flatten()
                .take(48)
                .filter_map(|s| s.as_str().map(String::from))
                .collect();
            let mask = covered(&cards);
            crate::topbar::desktop_devices(
                cards.contains("headphones") || cards.contains("devices"),
            );
            FEED.replace(Feed {
                cards,
                ..Default::default()
            });
            desktop::gallery_mask(mask);
        }
        "task" => {
            let mut data: Data = read_data("widgets.json");
            if move_task(&mut data, m) {
                if write_data("widgets.json", &data).is_ok() {
                    desktop::invalidate();
                    panel::notify(WM_TICK, 0);
                } else {
                    post(json!({"op":"error","text":"Não foi possível salvar a tarefa."}));
                }
            }
        }
        "previous" => media::refresh(Some(Action::Previous)),
        "play" => media::refresh(Some(Action::PlayPause)),
        "next" => media::refresh(Some(Action::Next)),
        "seek" => {
            if let Some(t) = media::current().filter(|t| {
                t.seekable && t.source.to_string() == m["source"].as_str().unwrap_or("")
            }) && let Some(v) = m["fraction"].as_f64().filter(|v| (0.0..=1.0).contains(v))
            {
                media::refresh(Some(Action::Seek {
                    source: t.source,
                    position: t.start.saturating_add((v * t.duration as f64) as i64),
                }));
            }
        }
        "slide" => slides::advance(false),
        _ => return,
    }
    tick()
}

fn image(key: &str, mut image: Option<tiny_skia::Pixmap>) {
    let url = image.as_mut().and_then(|pm| {
        for p in pm.data_mut().chunks_exact_mut(4) {
            p.swap(0, 2)
        }
        let bytes = pm.encode_png().ok()?;
        let mut buf = vec![0u16; bytes.len().div_ceil(3) * 4 + 2];
        let mut len = buf.len() as u32;
        let flags = CRYPT_STRING(CRYPT_STRING_BASE64.0 | CRYPT_STRING_NOCRLF);
        if !unsafe { CryptBinaryToStringW(&bytes, flags, Some(PWSTR(buf.as_mut_ptr())), &mut len) }
            .as_bool()
        {
            return None;
        }
        Some(format!(
            "data:image/png;base64,{}",
            String::from_utf16_lossy(&buf[..len as usize]).trim_end_matches('\0')
        ))
    });
    post(json!({"op":"art","key":key,"url":url}));
}

pub(super) fn tick() {
    FEED.with_borrow_mut(|f|{
        if f.cards.is_empty() || crate::game::active() && crate::game::suspended_display().is_none(){return}
        let wants=|k:&str|f.cards.contains(k);
        let mut v=json!({"op":"feed"});
        if wants("tasks")||wants("kanban")||wants("notes")||wants("photos")||wants("weather"){
            let d:Data=read_data("widgets.json");
            if wants("tasks")||wants("kanban"){v["tasks"]=json!(d.tasks);}
            if wants("notes"){v["note"]=json!(d.note);}
            if wants("weather"){
                f.weather.refresh(d.place.as_ref(),crate::topbar::hwnd());
                v["city"]=json!(d.place.as_ref().map(|p|&p.name));
                if let Some(w)=&f.weather.value{v["forecast"]=json!({"now":w.now,"hours":w.hours,"codes":w.codes,"days":w.days});}
            }
            if wants("photos"){
                let key=(d.photo.clone(),d.album.clone());
                let changed=d.album.is_some()&&slides::poll(&d,2);
                if changed||f.photo.as_ref()!=Some(&key){
                    f.photo=Some(key);
                    image("photo",slides::preview(&d));
                }
            }
        }
        if wants("calendar"){
            let mut events=calendar::upcoming();
            if crate::config::island_private(){
                for title in &mut events{*title="Próximo compromisso".into();}
            }
            v["events"]=json!(events);
        }
        if wants("headphones")||wants("devices"){
            v["devices"]=Value::Array(peripherals::devices().iter().map(|d|json!({
                "name":d.name(),"headset":!d.is_usb()&&d.category==peripherals::Icon::Headphones,
                "usb":d.is_usb(),"percent":d.percent,"charging":d.charging,"cached":d.cached_battery()
            })).collect());
        }
        if wants("battery"){v["battery"]=json!(status::battery().map(|b|json!({"level":b.percent,"ac":b.charging})));}
        if wants("performance"){
            let u=f.usage.get_or_insert_with(status::Usage::new);
            v["cpu"]=json!(u.cpu());v["ram"]=json!(u.ram());
        }
        if wants("music")||wants("media"){
            if (!crate::config::module_on(crate::config::Module::Island) || crate::topbar::hwnd().is_invalid())
                && f.refresh.is_none_or(|t|t.elapsed()>=Duration::from_secs(2)) {
                media::refresh(None);f.refresh=Some(Instant::now());
            }
            let now=media::current();
            let cover=now.as_ref().and_then(|t|t.cover.clone());
            if f.cover.as_deref().map(|p|p.data())!=cover.as_deref().map(|p|p.data()){
                image("cover",cover.as_deref().cloned());
                f.cover=cover;
            }
            if let Some(t)=now{
                v["track"]=json!({"title":t.title,"artist":t.artist,"playing":t.playing,"buttons":t.transport,
                    "pos":t.position/10_000_000,"length":t.duration/10_000_000,"seekable":t.seekable,"source":t.source.to_string()});
            }
        }
        if v!=f.last{post(v.clone());f.last=v}
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_widgets_do_not_hide_unrelated_cards() {
        assert_eq!(
            covered(&HashSet::from([
                "kanban".into(),
                "photos".into(),
                "notes".into()
            ])),
            (1 << PHOTO) | (1 << NOTES)
        );
    }
    #[test]
    fn task_edits_reject_stale_rows() {
        let mut d = Data::default();
        d.tasks.push(Task {
            text: "Ler".into(),
            stage: Stage::Todo,
        });
        let m = json!({"index":0,"text":"Ler","stage":"Todo","target":"Done"});
        assert!(move_task(&mut d, &m));
        assert!(d.tasks[0].stage == Stage::Done);
        assert!(!move_task(&mut d, &m));
    }
}
