use super::*;
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};
use tiny_skia::Pixmap;
const INTERVALS: [u32; 7] = [5, 10, 30, 60, 300, 900, 3600];
pub(super) fn seconds(v: u32) -> u32 {
    if INTERVALS.contains(&v) { v } else { 30 }
}
pub(super) fn next_interval(v: u32) -> u32 {
    INTERVALS.iter().copied().find(|&n| n > seconds(v)).unwrap_or(5)
}
type Slide = (Vec<PathBuf>, usize, Option<Pixmap>);
#[derive(Default)]
struct Show {
    dir: String,
    files: Vec<PathBuf>,
    index: usize,
    photo: Option<Pixmap>,
    at: Option<Instant>,
    backwards: bool,
    pending: Option<Receiver<Slide>>,
    version: u64,
    seen: [u64; 3],
}
thread_local! {static SHOW:RefCell<Show>=RefCell::new(Show::default());}
fn images(dir: &str) -> Vec<PathBuf> {
    let mut files = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|s| s.to_str()).is_some_and(|s| {
                matches!(
                    s.to_ascii_lowercase().as_str(),
                    "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "avif"
                )
            })
        })
        .take(10000)
        .collect::<Vec<_>>();
    files.sort();
    files
}
pub(super) fn advance(back: bool) {
    SHOW.with_borrow_mut(|s| {
        s.backwards = back;
        s.at = None;
    })
}
pub(super) fn preview(data: &Data) -> Option<Pixmap> {
    if let Some(dir) = &data.album {
        return SHOW.with_borrow(|s| if s.dir == *dir { s.photo.clone() } else { None });
    }
    data.photo.as_deref().and_then(desktop::photo_bgra)
}
pub(super) fn poll(data: &Data, consumer: usize) -> bool {
    let Some(dir) = &data.album else { return false };
    SHOW.with_borrow_mut(|s| {
        if &s.dir != dir {
            *s = Show { dir: dir.clone(), ..Default::default() }
        }
        if let Some(rx) = &s.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                result => {
                    s.pending = None;
                    (s.files, s.index, s.photo) = result.unwrap_or_default();
                    s.version += 1;
                    s.at = Some(Instant::now());
                }
            }
        }
        if s.pending.is_none() && s.at.is_none_or(|t| t.elapsed().as_secs() >= seconds(data.interval) as u64) {
            let dir = dir.clone();
            let mut files = std::mem::take(&mut s.files);
            let index = s.index;
            let back = std::mem::take(&mut s.backwards);
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("album".into())
                .spawn(move || {
                    crate::bluetooth::mta();
                    let first = files.is_empty();
                    if first || index + 1 >= files.len() {
                        files = images(&dir)
                    }
                    let n = files.len();
                    let mut pos = 0;
                    let mut photo = None;
                    for k in 0..n.min(32) {
                        pos = if first {
                            k
                        } else if back {
                            (index + 2 * n - 1 - k) % n
                        } else {
                            (index + 1 + k) % n
                        };
                        photo = files[pos].to_str().and_then(desktop::photo_bgra);
                        if photo.is_some() {
                            break;
                        }
                    }
                    let _ = tx.send((files, pos, photo));
                })
                .is_ok()
            {
                s.pending = Some(rx)
            }
        }
        let changed = s.seen[consumer] != s.version;
        s.seen[consumer] = s.version;
        changed
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn album_ignores_non_images_and_cycles() {
        let dir = std::env::temp_dir().join(format!("wos-photos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["b.PNG", "a.jpg", "c.txt"] {
            std::fs::write(dir.join(name), []).unwrap()
        }
        assert_eq!(images(dir.to_str().unwrap()), vec![dir.join("a.jpg"), dir.join("b.PNG")]);
        assert_eq!(seconds(0), 30);
        assert_eq!(next_interval(3600), 5);
        for name in ["b.PNG", "a.jpg", "c.txt"] {
            std::fs::remove_file(dir.join(name)).unwrap()
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
