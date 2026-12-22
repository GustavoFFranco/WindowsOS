//! Read-only subscription to a user-selected calendar. Keep a usable copy offline.
use std::{
    cell::RefCell,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

const LINK: &str = "agenda-vinculo.json";
#[derive(Default)]
struct Sync {
    file: Option<PathBuf>,
    due: Option<Instant>,
    job: Option<Receiver<io::Result<String>>>,
    failed: bool,
}
thread_local! {
    static SYNC:RefCell<Sync>=RefCell::new(Sync{
        file:crate::profile_data::read_data(LINK), ..Default::default()
    });
}
pub fn status() -> Option<String> {
    SYNC.with_borrow(|s| {
        let file = s.file.as_ref()?.file_name()?.to_string_lossy();
        let label = if s.failed {
            "Última cópia local"
        } else if s.job.is_some() {
            "Verificando"
        } else {
            "Atualização automática"
        };
        Some(format!("{label} · {file}"))
    })
}
fn read(file: &Path) -> io::Result<String> {
    let mut input = String::new();
    std::fs::File::open(file)?.take(2_000_001).read_to_string(&mut input)?;
    let input = input.trim_start_matches('\u{feff}');
    let mut depth = 0;
    for line in input.lines() {
        if line.eq_ignore_ascii_case("BEGIN:VEVENT") {
            depth += 1;
        }
        if line.eq_ignore_ascii_case("END:VEVENT") {
            depth -= 1;
        }
        if !(0..=1).contains(&depth) {
            break;
        }
    }
    if input.len() > 2_000_000
        || depth != 0
        || !input.lines().next().is_some_and(|s| s.eq_ignore_ascii_case("BEGIN:VCALENDAR"))
        || !input.trim_end().lines().next_back().is_some_and(|s| s.eq_ignore_ascii_case("END:VCALENDAR"))
    {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Arquivo iCalendar incompleto"));
    }
    Ok(input.to_owned())
}
fn store(input: &str) -> io::Result<bool> {
    let file = crate::calendar::agenda_path();
    if std::fs::read_to_string(&file).is_ok_and(|data| data == input) {
        return Ok(false);
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = file.with_extension("ics.tmp");
    std::fs::write(&tmp, input)?;
    std::fs::rename(tmp, file)?;
    Ok(true)
}
pub fn choose(path: Option<&Path>, follow: bool) -> io::Result<()> {
    let source = path.filter(|_| follow);
    if let Some(p) = source
        && (!p.is_absolute()
            || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ics"))
            || p == crate::calendar::agenda_path())
    {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Escolha um arquivo .ics externo"));
    }
    let data = path.map(read).transpose()?;
    let previous = SYNC.with_borrow(|state| state.file.clone());
    crate::profile_data::write_data(LINK, &source)?;
    if let Some(data) = data
        && let Err(e) = store(&data)
    {
        let _ = crate::profile_data::write_data(LINK, &previous);
        return Err(e);
    }
    SYNC.replace(Sync {
        file: source.map(Path::to_owned),
        due: Some(Instant::now() + Duration::from_secs(60)),
        ..Default::default()
    });
    Ok(())
}
pub fn tick() {
    let changed = SYNC.with_borrow_mut(|s| {
        let Some(file) = &s.file else { return false };
        if let Some(rx) = &s.job {
            let result = match rx.try_recv() {
                Ok(result) => result.and_then(|data| store(&data)),
                Err(mpsc::TryRecvError::Empty) => return false,
                _ => Err(io::Error::other("Tarefa interrompida")),
            };
            s.job = None;
            s.failed = result.is_err();
            s.due = Some(Instant::now() + Duration::from_secs(60));
            return result.unwrap_or(false);
        }
        if s.due.is_none_or(|deadline| Instant::now() >= deadline) {
            let file = file.clone();
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("agenda".into())
                .spawn(move || {
                    let _ = tx.send(read(&file));
                })
                .is_ok()
            {
                s.job = Some(rx);
            }
        }
        false
    });
    if changed {
        crate::panel::refresh();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires isolated APPDATA and file access"]
    fn refresh_and_disconnect() {
        let base = PathBuf::from(std::env::var_os("APPDATA").unwrap());
        assert_eq!(base.file_name().unwrap(), "calendar-sync-test");
        let file = base.join("calendar.ics");
        let data = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20301001\r\nSUMMARY:Primeiro\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let update = || {
            SYNC.with_borrow_mut(|s| s.due = None);
            tick();
            for _ in 0..80 {
                if SYNC.with_borrow(|s| s.job.is_none()) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
                tick();
            }
        };
        std::fs::write(&file, data).unwrap();
        choose(Some(&file), true).unwrap();
        let copy = crate::calendar::agenda_path();
        let changed = data.replace("Primeiro", "Segundo");
        std::fs::write(&file, &changed).unwrap();
        update();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), changed);
        std::fs::write(&file, "BEGIN:VCALENDAR").unwrap();
        update();
        assert!(SYNC.with_borrow(|s| s.failed));
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), changed);
        choose(None, false).unwrap();
        std::fs::write(&file, data).unwrap();
        update();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), changed);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), data);
    }
}
