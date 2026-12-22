//! Exercícios manuais reproduzíveis. Não criam a barra nem substituem a instância aberta.
use crate::{apps, media, render};
use std::{hint::black_box, time::Instant};

#[test]
#[ignore = "requires a disposable copy of pinned.txt and the Windows desktop"]
fn inspect_dock() {
    assert_eq!(apps::config_path().parent().unwrap().parent().unwrap().file_name().unwrap(), "dock-check");
    unsafe {
        use windows::Win32::System::Com::*;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    }
    let mut list = apps::load_pinned(48);
    apps::refresh(&mut list, 48);
    eprintln!("{} visible, {} without icons", list.len(), list.iter().filter(|a| a.icon.is_none()).count());
    for app in &list {
        eprintln!("{} {} open={} icon={}", if app.pinned { "pin" } else { "app" },
            std::path::Path::new(&app.source).file_name().unwrap_or_default().to_string_lossy(),
            app.windows.len(), app.icon.is_some());
    }
    let start = Instant::now();
    for _ in 0..100 { black_box(apps::refresh(&mut list, 48)); }
    eprintln!("refresh: {:?}/iteration", start.elapsed() / 100);
    if let Some(path) = std::env::var_os("WINDOWSOS_LAYOUT_FRAME") {
        let m = render::Metrics::new(1.0);
        let h = m.window_height() as u32;
        let mut buffer = tiny_skia::Pixmap::new(1920, h).unwrap();
        let theme = render::Theme::new(false, None);
        let items: Vec<_> = list.iter().collect();
        let mut times = Vec::new();
        for step in 0..160 {
            let begin = Instant::now();
            let slots = render::layout(items.len(), &[0], 1920., &m, 524. + (step % 80) as f32 * 11., 1.);
            render::draw(&mut buffer, &slots, &[0], &items, &m, &theme, None, None, true, None);
            times.push(begin.elapsed());
        }
        times.sort();
        eprintln!("draw: median={:?} p95={:?} (1920px, {} items)", times[80], times[151], items.len());
        let bytes = buffer.data();
        let mut bgra = [1920u32.to_le_bytes(), h.to_le_bytes()].concat();
        for c in bytes.chunks_exact(4) { bgra.extend([c[2], c[1], c[0], c[3]]); }
        crate::drawer::preview(&list, std::path::Path::new(&path));
        std::fs::write(path, bgra).unwrap();
    }
}

#[test]
#[ignore = "run separately for comparable timings"]
fn profile_dock() {
    let m = render::Metrics::new(1.5);
    let seps = [0, 14, 22, 26, 29];
    for n in [16, 32, 64] {
        let slots = render::layout(n, &seps, 1366., &m, 683., 1.);
        let clipped = slots.iter().filter(|s| s.x < 0. || s.x + s.size > 1366.).count();
        let start = Instant::now();
        for i in 0..20000 {
            black_box(render::layout(n, &seps, 1366., &m, (i % 1366) as f32, 1.));
        }
        eprintln!("n={n}, clipped={clipped}, layout={:?}/iteration", start.elapsed() / 20000);
    }
    media::preview_session();
    let start = Instant::now();
    for _ in 0..20000 { black_box(media::current()); }
    eprintln!("media: {:?}/iteration", start.elapsed() / 20000);
}
