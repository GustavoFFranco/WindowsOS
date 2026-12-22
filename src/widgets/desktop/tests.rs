use super::*;

#[test]
fn desktop_does_not_expose_personal_cards_by_default() {
    let mut layout = Layout::default();
    assert!(!layout.enabled);
    assert!(!layout.cards.contains(&NOTES) && !layout.cards.contains(&PHOTO));
    assert!(layout.apply(&Event::Toggle(ENABLE, true)));
    layout.apply(&Event::Click(SELECT + NOTES));
    layout.apply(&Event::Click(UP + NOTES));
    assert_eq!(layout.cards, vec![AGENDA, TASKS, TIMER, NOTES, BATTERY]);
    let mut restored: Layout = serde_json::from_str(&serde_json::to_string(&layout).unwrap()).unwrap();
    assert_eq!(restored, layout);
    for &id in &layout.cards {
        restored.apply(&Event::Click(SELECT + id));
    }
    assert!(!restored.enabled);
    restored.apply(&Event::Toggle(ENABLE, true));
    assert_eq!(restored.cards, Layout::default().cards);
    restored.cards = vec![TASKS, 40, TASKS, BATTERY, 0];
    restored.normalize();
    assert_eq!(restored.cards, [TASKS, BATTERY]);
}
#[test]
fn all_combinations_fit_laptop_and_portrait_without_overlap() {
    for mask in 1..128 {
        let ids: Vec<_> = CARDS.iter().filter(|c| mask & (1 << (c.0 - 1)) != 0).map(|c| c.0).collect();
        let (slots, h) = slots(&ids);
        assert_eq!(slots.len(), ids.len());
        for (i, item) in slots.iter().enumerate() {
            assert!(item.x + item.w <= WIDTH && item.y + HEIGHT <= h);
            assert!(slots.iter().skip(i + 1).all(|n| n.x >= item.x + item.w || n.y >= item.y + HEIGHT));
        }
        for (w, height, dpi) in [(1366, 720, 1.), (1920, 1010, 1.25), (1080, 1810, 1.5), (2560, 1350, 2.)] {
            let area = RECT { left: -w, top: -200, right: 0, bottom: height - 200 };
            for pos in [None, Some((0, 1000)), Some((750, 400))] {
                let layout = Layout { position: pos, ..Default::default() };
                let g = Geometry::fit(area, dpi, &layout, h).unwrap();
                assert!(g.x >= area.left && g.y >= area.top && g.x + g.w <= area.right && g.y + g.h <= area.bottom);
                let corner = g.clamp(-100000, -100000);
                assert_eq!(g.offset(corner.0, corner.1), (0, 0));
            }
        }
    }
}

fn screenshot(buf: panel::Buffer, path: std::path::PathBuf) {
    let mut data = unsafe { std::slice::from_raw_parts(buf.bits, (buf.w * buf.h * 4) as usize) }.to_vec();
    for px in data.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(buf.w as u32, buf.h as u32).unwrap())
        .unwrap()
        .save_png(path)
        .unwrap();
}

#[test]
#[ignore = "uses an isolated desktop and a disposable profile"]
fn live_desktop_and_game() {
    let profile = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap());
    assert!(profile.ends_with("windowsos-widget-test"));
    unsafe {
        let _ =
            windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let _ = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let m = GetModuleHandleW(None).unwrap();
        crate::register(m.into(), w!("ArcDockWinGlass"), Some(crate::glass_proc)).unwrap();
    }
    crate::i18n::initialize();
    crate::config::set_game_all_screens(false);
    let data = Data {
        note: "Rever os capítulos e organizar o resumo da semana.".into(),
        tasks: vec![
            Task { text: "Preparar relatório".into(), stage: Stage::Todo },
            Task { text: "Confirmar reunião".into(), stage: Stage::Waiting },
            Task { text: "Revisar a agenda".into(), stage: Stage::Done },
        ],
        ..Data::default()
    };
    write_data("widgets.json", &data).unwrap();
    write_data(
        FILE,
        &Layout { cards: vec![AGENDA, WEATHER, TASKS, NOTES, TIMER, BATTERY, PHOTO], ..Default::default() },
    )
    .unwrap();
    assert_eq!(option_event(&Event::Toggle(ENABLE, true)), Some(true));
    let screens = screens();
    let first = screens[0].0;
    let hwnd = BOARD.with_borrow(|b| b.hwnd);
    assert!(!hwnd.is_invalid() && unsafe { IsWindowVisible(hwnd) }.as_bool());
    let styles = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    assert_ne!(styles & WS_EX_NOACTIVATE.0, 0);
    assert_eq!(styles & WS_EX_TOPMOST.0, 0);
    BOARD.with_borrow_mut(|b| {
        let g = b.geometry.unwrap();
        assert_eq!(b.slots.len(), 7);
        assert_eq!(b.hit(POINT { x: g.x + 18, y: g.y + 19 }), Some(AGENDA));
        assert_eq!(b.hit(POINT { x: g.x + 18, y: g.y + ((HEIGHT + 6.) * g.scale) as i32 }), None);
        for s in &b.slots {
            let p = POINT { x: g.x + ((s.x + 20.) * g.scale) as i32, y: g.y + ((s.y + 20.) * g.scale) as i32 };
            assert_eq!(b.hit(p), Some(s.id));
        }
        screenshot(b.render().unwrap(), profile.join("widgets.png"));
        // Fixture is limited to the exported layout preview and never saved to the user profile.
        b.data.place = serde_json::from_str(r#"{"name":"São Paulo","latitude":-23.55,"longitude":-46.63}"#).ok();
        b.forecast.value = Some(weather::Forecast {
            now: "26 °C · Céu limpo".into(),
            hours: vec![], codes: vec![],
            days: vec!["Mín. 18 °C     Máx. 28 °C     Chuva 10%".into()],
        });
        if let Ok(photo) = std::env::var("WINDOWSOS_TEST_PHOTO") {
            b.photo = photo_bgra(&photo);
            assert!(b.photo.is_some());
        }
        screenshot(b.render().unwrap(), profile.join("preview.png"));
        b.photo = None;
        b.forecast = Forecast::default();
        b.data.place = None;
        let t = Instant::now();
        for _ in 0..60 {
            b.update(false);
        }
        println!("60 idle checks in {:?}", t.elapsed());
        let p = POINT { x: g.x + 25, y: g.y + 25 };
        b.pointer(WM_LBUTTONDOWN, p);
        let dest = POINT { x: p.x - 76, y: p.y };
        b.pointer(WM_MOUSEMOVE, dest);
        assert_eq!(b.pointer(WM_LBUTTONUP, dest), None);
        assert!(b.geometry.unwrap().x < g.x);
    });
    let saved = Layout::load();
    assert!(saved.position.is_some());
    set_custom_focus(true);
    BOARD.with_borrow(|b| {
        assert_eq!(b.slots.len(), 6);
        assert!(!b.slots.iter().any(|s| s.id == TIMER));
    });
    assert_eq!(Layout::load(), saved);
    set_custom_focus(false);
    BOARD.with_borrow(|b| assert_eq!(b.slots.iter().filter(|s| s.id == TIMER).count(), 1));
    option_event(&Event::Click(LEFT));
    option_event(&Event::Toggle(SMALL, true));
    assert!(Layout::load().small && Layout::load().left);
    crate::game::simulate_monitor(first);
    assert!(!unsafe { IsWindowVisible(hwnd) }.as_bool());
    assert_eq!(crate::game::suspended_display(), Some(screens[0].1.clone()));
    if screens.len() > 1 {
        option_event(&Event::Click(SCREEN));
        assert!(unsafe { IsWindowVisible(hwnd) }.as_bool());
        crate::config::set_game_all_screens(true);
        assert!(crate::game::suspended_display().is_none());
        sync();
        assert!(!unsafe { IsWindowVisible(hwnd) }.as_bool());
    }
    crate::game::simulate_monitor(HMONITOR::default());
    assert!(unsafe { IsWindowVisible(hwnd) }.as_bool());
    for id in [AGENDA, TASKS, NOTES, TIMER, BATTERY, PHOTO, WEATHER, DESKTOP] {
        open_page(id);
        assert!(panel::is_open(if id == DESKTOP { "desktop-options" } else { "desktop-widgets" }));
        assert!(!panel::hwnd().is_invalid());
        panel::close();
    }
    option_event(&Event::Toggle(FREE, true));
    let saved = Layout::load();
    set_custom_focus(true);
    BOARD.with_borrow(|b| {
        assert_eq!(b.children.len(), 6);
        assert!(b.children.iter().all(|c| c.layout.cards != [TIMER]));
    });
    assert_eq!(Layout::load(), saved);
    set_custom_focus(false);
    BOARD.with_borrow_mut(|b| {
        assert_eq!(b.children.len(), 7);
        let child = &b.children[0];
        let id = child.layout.cards[0];
        let window = child.hwnd;
        let g = child.geometry.unwrap();
        let p = POINT { x: g.x + 20, y: g.y + 20 };
        let end = POINT { x: g.x + 75, y: g.y + 42 };
        b.dispatch(window, WM_LBUTTONDOWN, p);
        b.dispatch(window, WM_MOUSEMOVE, end);
        b.dispatch(window, WM_LBUTTONUP, end);
        assert!(Layout::load().individual.contains_key(&id));
        assert!(b.children.iter().all(|c| unsafe { IsWindowVisible(c.hwnd) }.as_bool()));
    });
    crate::game::simulate_monitor(first);
    BOARD.with_borrow(|b| assert!(b.children.iter().all(|c| !unsafe { IsWindowVisible(c.hwnd) }.as_bool())));
    crate::game::simulate_monitor(HMONITOR::default());
    if let Ok(dir) = std::env::var("WINDOWSOS_ALBUM") {
        let album = Data { album: Some(dir), interval: 5, ..Data::default() };
        let mut first = None;
        for _ in 0..2 {
            let start = Instant::now();
            while !slides::poll(&album, 0) {
                assert!(start.elapsed() < Duration::from_secs(12));
                std::thread::sleep(Duration::from_millis(50));
            }
            let image = slides::preview(&album).unwrap();
            if let Some(old) = first {
                assert_ne!(image.data(), old);
            }
            first = Some(image.data().to_vec());
        }
    }
    BOARD.with_borrow_mut(|b| b.layout.cards = vec![TIMER]);
    set_custom_focus(true);
    BOARD.with_borrow(|b| assert!(b.children.is_empty() && b.hwnd.is_invalid()));
    set_custom_focus(false);
    BOARD.with_borrow(|b| assert_eq!(b.children.len(), 1));
    crate::config::set_game_all_screens(false);
    assert_eq!(option_event(&Event::Toggle(ENABLE, false)), Some(true));
    assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
    assert!(!Layout::load().enabled);
    let restored: Data = read_data("widgets.json");
    assert_eq!(data.note, restored.note);
    assert_eq!(data.shown, restored.shown);
    shutdown();
}
