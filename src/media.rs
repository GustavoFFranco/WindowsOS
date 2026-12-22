//! Mídia tocando agora (Windows.Media.Control): título, artista, capa e os botões
//! anterior/tocar/próximo. As chamadas WinRT rodam numa thread à parte, que guarda o estado
//! aqui e avisa a topbar com `control::WM_UPDATE`.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapBounds, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Lado (px) da capa guardada.
pub const COVER: u32 = 96;
pub type Artwork = Arc<tiny_skia::Pixmap>;

fn artwork(bytes: Vec<u8>) -> Option<Artwork> {
    tiny_skia::Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(COVER, COVER)?).map(Arc::new)
}

#[derive(Clone, Copy)]
pub enum Action {
    Previous,
    PlayPause,
    Next,
    Seek { source: u64, position: i64 },
}

#[derive(Clone)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Capa COVER×COVER em BGRA pré-multiplicado.
    pub cover: Option<Artwork>,
    pub position: i64,
    pub duration: i64,
    pub start: i64,
    pub seekable: bool,
    pub transport: [bool; 3],
    pub source: u64,
}

static NOW: Mutex<Option<Media>> = Mutex::new(None);
static READING: AtomicBool = AtomicBool::new(false);

/// O que está tocando (última leitura).
pub fn current() -> Option<Media> {
    NOW.lock().ok()?.clone()
}

pub fn playing() -> bool {
    NOW.lock().is_ok_and(|now| now.as_ref().is_some_and(|m| m.playing))
}

/// Relê em segundo plano (com `action`, executa antes); avisa a topbar ao terminar.
pub fn refresh(action: Option<Action>) {
    #[cfg(test)]
    if std::env::var_os("ARCDOCK_ISLAND_PREVIEW").is_some() {
        return;
    }
    if action.is_none() && READING.swap(true, Ordering::AcqRel) {
        return;
    }
    let bar = crate::topbar::hwnd();
    let hwnd = if bar.is_invalid() { crate::panel::hwnd() } else { bar }.0 as isize;
    std::thread::spawn(move || {
        unsafe {
            let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            if let Some(a) = action {
                let _ = run(a);
                // O app leva um instante para trocar de faixa/estado.
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            let media = read().ok().flatten();
            let mut changed = action.is_some();
            if let Ok(mut now) = NOW.lock() {
                changed |= match (&*now, &media) {
                    (None, None) => false,
                    (Some(a), Some(b)) => a.source != b.source || a.playing != b.playing
                        || a.cover.is_some() != b.cover.is_some() || a.transport != b.transport
                        || a.seekable != b.seekable || a.start != b.start || a.duration != b.duration
                        || a.position != b.position,
                    _ => true,
                };
                *now = media;
            }
            if init {
                CoUninitialize();
            }
            if action.is_none() {
                READING.store(false, Ordering::Release);
            }
            if hwnd != 0 && changed {
                let _ = PostMessageW(Some(HWND(hwnd as _)), crate::control::WM_UPDATE, WPARAM(0), LPARAM(0));
            }
        }
    });
}

#[cfg(test)]
pub(crate) fn preview_session() {
    let cover = (0..COVER)
        .flat_map(|y| (0..COVER).flat_map(move |x| [63 + x as u8, 37 + y as u8, 155, 255]))
        .collect();
    *NOW.lock().unwrap() = Some(Media {
        title: "Faixa de exemplo".into(), artist: "Reprodutor do Windows".into(),
        playing: true, cover: artwork(cover), position: 844_000_000, duration: 2_640_000_000,
        start: 0, seekable: true, transport: [true; 3], source: 1,
    });
}

fn run(action: Action) -> windows::core::Result<bool> {
    let s = Manager::RequestAsync()?.join()?.GetCurrentSession()?;
    match action {
        Action::Previous => s.TrySkipPreviousAsync()?.join(),
        Action::PlayPause => {
            let info = s.GetPlaybackInfo()?;
            if info.Controls()?.IsPlayPauseToggleEnabled()? {
                s.TryTogglePlayPauseAsync()?.join()
            } else if info.PlaybackStatus()? == Status::Playing {
                s.TryPauseAsync()?.join()
            } else {
                s.TryPlayAsync()?.join()
            }
        }
        Action::Next => s.TrySkipNextAsync()?.join(),
        Action::Seek { source, position } => {
            let props = s.TryGetMediaPropertiesAsync()?.join()?;
            if source != track_key(&s.SourceAppUserModelId()?.to_string(), &props.Title()?.to_string(), &props.Artist()?.to_string()) {
                return Ok(false);
            }
            s.TryChangePlaybackPositionAsync(position)?.join()
        }
    }
}

fn read() -> windows::core::Result<Option<Media>> {
    let Ok(s) = Manager::RequestAsync()?.join()?.GetCurrentSession() else { return Ok(None) };
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let (title, artist) = (props.Title()?.to_string(), props.Artist()?.to_string());
    if title.is_empty() {
        return Ok(None);
    }
    let info = s.GetPlaybackInfo()?;
    let playing = info.PlaybackStatus()? == Status::Playing;
    let source = track_key(&s.SourceAppUserModelId()?.to_string(), &title, &artist);
    let (start, position, duration) = s.GetTimelineProperties().ok().and_then(|timeline| {
        let start = timeline.StartTime().ok()?.Duration;
        let duration = timeline.EndTime().ok()?.Duration.saturating_sub(start).max(0);
        let mut position = timeline.Position().ok()?.Duration.saturating_sub(start);
        if playing && let Ok(last) = timeline.LastUpdatedTime() && last.UniversalTime > 0 {
            let now = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
            let now = (i64::from(now.dwHighDateTime) << 32) | i64::from(now.dwLowDateTime);
            let since = now.saturating_sub(last.UniversalTime).clamp(0, duration);
            let rate = info.PlaybackRate().ok().and_then(|r| r.Value().ok()).unwrap_or(1.0);
            if rate.is_finite() {
                position = position.saturating_add((since as f64 * rate) as i64);
            }
        }
        let position = position.clamp(0, duration);
        Some((start, position, duration))
    }).unwrap_or_default();
    let controls = info.Controls().ok();
    let seekable = duration > 0 && controls.as_ref().is_some_and(|c| c.IsPlaybackPositionEnabled().unwrap_or(false));
    let transport = controls.map_or([false; 3], |c| [
        c.IsPreviousEnabled().unwrap_or(false),
        c.IsPlayPauseToggleEnabled().unwrap_or(false)
            || if playing { c.IsPauseEnabled().unwrap_or(false) } else { c.IsPlayEnabled().unwrap_or(false) },
        c.IsNextEnabled().unwrap_or(false),
    ]);
    // Mesma faixa: aproveita a capa já decodificada.
    // Uma capa pode chegar depois dos metadados. Tente de novo se ainda faltar.
    let cover = current().filter(|m| m.source == source).and_then(|m| m.cover)
        .or_else(|| props.Thumbnail().ok().and_then(|t| cover(&t).ok()).and_then(artwork));
    Ok(Some(Media { title, artist, playing, cover, position, duration, start, seekable, transport, source }))
}

fn track_key(app: &str, title: &str, artist: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::hash::DefaultHasher::new();
    (app, title, artist).hash(&mut hash);
    hash.finish()
}

/// Capa recortada no quadrado do centro e reduzida para COVER×COVER.
fn cover(r: &windows::Storage::Streams::IRandomAccessStreamReference) -> windows::core::Result<Vec<u8>> {
    let stream = r.OpenReadAsync()?.join()?;
    let dec = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let (w, h) = (dec.PixelWidth()?.max(1), dec.PixelHeight()?.max(1));
    let k = COVER as f32 / w.min(h) as f32;
    let (sw, sh) = (((w as f32 * k).round() as u32).max(COVER), ((h as f32 * k).round() as u32).max(COVER));
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(sw)?;
    t.SetScaledHeight(sh)?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    t.SetBounds(BitmapBounds { X: (sw - COVER) / 2, Y: (sh - COVER) / 2, Width: COVER, Height: COVER })?;
    let px = dec
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &t,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?
        .DetachPixelData()?;
    Ok(px.to_vec())
}
