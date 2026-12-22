//! Janela de Configurações do WindowsOS: janela normal do Windows (barra de título, Alt+Tab,
//! ícone no dock) com fundo Mica e navegação lateral por seção. O desenho usa
//! o mesmo kit dos painéis (`panel.rs`): paleta, texto, interruptor e controle deslizante.
//! As opções ficam em `config.rs` (a animação em `animcfg.rs`) e valem na hora.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};

use tiny_skia::{PixmapMut, Rect, Stroke, Transform};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromPoint, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, SetScrollInfo};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_LEFT, VK_RETURN,
    VK_NEXT, VK_PRIOR, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, w};

use crate::animcfg::{self, Effect};
use crate::config::{self, Module, Slot, Zone as BarZone};
use crate::i18n::tr;
use crate::panel::{self, Buffer, Font, Palette, Text, TextOp, WHITE, paint, rgba};
use crate::topbar::rounded_rect;

const URL: &str = "https://github.com/claudsondouglas/ArcDockWin";
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Área interna da janela e largura da barra lateral (px antes da escala).
const WIDTH: f32 = 990.0;
const HEIGHT: f32 = 700.0;
const SIDEBAR: f32 = 184.0;
const ROW: f32 = 51.0;
const ROW_COMPACT: f32 = 42.0;
const LOOK_PAGE: usize = 1;
const BAR_PAGE: usize = 3;
const GENERAL_PAGE: usize = 4;
const FOLDERS_PAGE: usize = 5;
const MODULES_PAGE: usize = 6;
const CLOCK_PAGE: usize = 7;
const ISLAND_PAGE: usize = 8;
const ABOUT_PAGE: usize = 9;
const HOME_PAGE: usize = 10;
const GAME_PAGE: usize = 11;
const CARD_RADIUS: f32 = 10.0;

/// Seções da barra lateral: nome e glifo (Segoe Fluent Icons).
const PAGES: [(&str, u16); 12] = [
    ("Dock", 0xE71D), ("Aparência do Dock", 0xE790), ("Animações", 0xE768),
    ("Barra superior", 0xE7F4), ("Geral", 0xE713), ("Atalhos de pastas", 0xE8B7),
    ("Módulos", 0xE9E9), ("Data e hora", 0xE823), ("Ilha dinâmica", 0xE8D6), ("Sobre", 0xE946),
    ("Início", 0xE80F), ("Jogos", 0xE7FC),
];
const PAGE_ORDER: [usize; 12] = [HOME_PAGE, 0, LOOK_PAGE, 2, BAR_PAGE, MODULES_PAGE, CLOCK_PAGE, ISLAND_PAGE, FOLDERS_PAGE, GAME_PAGE, GENERAL_PAGE, ABOUT_PAGE];

#[derive(Clone, Copy, PartialEq)]
enum Opt {
    IconSize,
    Radius,
    Opacity,
    ThemeIcons,
    Padding,
    Gap,
    BarGap,
    Margin,
    Magnify,
    MagnifySize,
    AutoHide,
    HideDelay,
    EdgeSize,
    NarrowEdge,
    Downloads,
    Trash,
    TaskbarMode,
    TopbarEnabled,
    IslandHover,
    IslandDelay,
    IslandWidth,
    IslandAudio,
    IslandSolid,
    IslandAlerts,
    IslandAlertDuration,
    IslandPrivacy,
    ReduceMotion,
    IconMotion,
    Drawer,
    AnimatedArt,
    ChatActivity,
    VoiceActivity,
    DockFolders,
    DockContrast,
    DockOutline,
    PauseGames,
    GameAllScreens,
    Widgets,
    DesktopWidgets,
    DockAllMonitors,
    Previews,
    Anim,
    Clock24,
    ClockSeconds,
    ClockDate,
    AllMonitors,
    Autostart,
    WinKey,
    AutoUpdate,
}

/// O que uma área clicável faz.
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Page(usize),
    Toggle(Opt),
    /// Trilho do controle deslizante: x inicial e final.
    Slider(Opt, f32, f32),
    Effect(Effect),
    Link,
    /// Procurar / instalar atualização, ou abrir a página do release se falhou.
    Update,
    /// Traz de novo os fixados da barra de tarefas do Windows.
    ImportPins,
    InspectPins,
    AddPin,
    ChooseNoteCraft,
    ChooseSection,
    DisconnectNoteCraft,
    /// Módulo da barra do topo: liga/desliga, zona, sobe (-1) ou desce (+1).
    ModOn(Module),
    ModZone(Module, BarZone),
    ModMenu(Module, BarZone),
    DateFormat(bool),
    BarStyle(bool),
    IconStyle(bool),
    AddFolder,
    AddGame,
    ImportAgenda,
    LinkAgenda,
    UnlinkAgenda,
    ExportAgenda,
    RemoveGame(usize),
    ChooseGameMonitor,
    AppNotices,
    ObsRecording,
    Backup(bool),
    Reset(usize),
    Search,
    OpenControl,
    Studio(&'static str),
    FeaturePreview,
    EditFolder(usize, Option<isize>),
    ModMove(Module, i32),
}

enum Row {
    Toggle(Opt, &'static str, bool),
    /// Interruptor com uma linha de explicação embaixo do texto.
    ToggleSub(Opt, &'static str, &'static str, bool),
    /// Opção, texto, valor (0..1), rótulo do valor, habilitado.
    Slider(Opt, &'static str, f32, String, bool),
    /// Gênio/Escala; habilitado.
    Effect(bool),
    Info(&'static str, String),
    Link(&'static str, &'static str),
    /// Botão numa linha: texto, texto do botão e o que faz.
    Button(&'static str, &'static str, Act),
    NamedButton(String, &'static str, Act),
    /// Atualizações: texto, valor (já traduzidos) e se dá para clicar.
    Update(String, String, bool),
    /// Módulo da barra; pode subir / descer dentro da zona.
    Module(Slot, bool, bool),
    Choice(&'static str, [(&'static str, Act); 2], bool),
    DatePreview,
    Folder(usize, String, bool, bool),
}

enum Block {
    Title(&'static str),
    Label(&'static str),
    Card(Vec<Row>),
    /// Esquema da barra do topo: as três zonas com os módulos visíveis.
    Preview,
    DockPreview,
}

struct Zone {
    r: [f32; 4],
    radius: f32,
    act: Act,
}

struct Win {
    hwnd: HWND,
    scale: f32,
    text: Text,
    title_icon: Option<(bool, u32, crate::icon_theme::WindowIcon)>,
    buf: Option<Buffer>,
    page: usize,
    scroll: i32,
    scroll_max: i32,
    zones: Vec<Zone>,
    hot: Option<usize>,
    pressed: Option<usize>,
    /// Arrastando um controle deslizante: opção e trilho.
    drag: Option<(Opt, f32, f32)>,
    /// Área com o foco do teclado (só aparece depois do Tab).
    focus: Option<usize>,
    tracking: bool,
}

thread_local! {
    static WIN: RefCell<Option<Win>> = const { RefCell::new(None) };
}

/// Janela aberta (HWND como número; 0 = fechada), para o dock listá-la como app.
static HWND_OPEN: AtomicIsize = AtomicIsize::new(0);

pub fn hwnd() -> HWND {
    HWND(HWND_OPEN.load(Ordering::Relaxed) as *mut c_void)
}

fn with_win<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    // try_borrow_mut: chamadas do Windows podem reentrar no wndproc.
    WIN.with(|w| w.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

/// Controles deslizantes em px (ou %) inteiros: mínimo, máximo, leitura e gravação.
fn px_slider(o: Opt) -> Option<(f32, f32, fn() -> f32, fn(f32))> {
    Some(match o {
        Opt::IconSize => (32.0, 72.0, config::icon_size as fn() -> f32, config::set_icon_size as fn(f32)),
        Opt::Radius => (0.0, 40.0, config::dock_radius, config::set_dock_radius),
        Opt::Opacity => (0.0, 100.0, config::dock_opacity, config::set_dock_opacity),
        Opt::Padding => (2.0, 24.0, config::dock_padding, config::set_dock_padding),
        Opt::BarGap => (0.0, 24.0, config::bar_gap, config::set_bar_gap),
        Opt::Gap => (0.0, 24.0, config::icon_gap, config::set_icon_gap),
        Opt::Margin => (0.0, 32.0, config::dock_margin, config::set_dock_margin),
        Opt::HideDelay => (0.0, 3000.0, config::dock_hide_delay, config::set_dock_hide_delay),
        Opt::EdgeSize => (1.0, 12.0, config::dock_edge_size, config::set_dock_edge_size),
        Opt::IslandAlertDuration => (0.5, 2.0, config::island_alert_duration, config::set_island_alert_duration),
        Opt::IslandDelay => (100.0, 900.0, config::island_hover_delay, config::set_island_hover_delay),
        Opt::IslandWidth => (580.0, 1000.0, config::island_width, config::set_island_width),
        _ => return None,
    })
}

/// Valor (0..1) de um controle deslizante.
fn value(o: Opt) -> f32 {
    if let Some((min, max, get, _)) = px_slider(o) {
        return (get() - min) / (max - min);
    }
    match o {
        Opt::MagnifySize => (config::magnify_scale() - 1.1) / 0.9,
        _ => 0.0,
    }
}

/// Passo do teclado em cada controle deslizante (1 px ou 1%; 0,05×).
fn step(o: Opt) -> f32 {
    match px_slider(o) {
        Some((min, max, ..)) => 1.0 / (max - min),
        None => 0.05 / 0.9,
    }
}

/// Texto do valor ao lado do controle deslizante.
fn slider_label(o: Opt) -> String {
    match o {
        Opt::Opacity => format!("{}%", config::dock_opacity()),
        Opt::HideDelay => format!("{} ms", config::dock_hide_delay()),
        Opt::IslandAlertDuration => format!("{:.0}%", config::island_alert_duration() * 100.0),
        Opt::IslandDelay => format!("{} ms", config::island_hover_delay()),
        _ => px_slider(o).map(|(_, _, get, _)| format!("{} px", get())).unwrap_or_default(),
    }
}

/// Muda um controle deslizante e aplica no dock; `reload`: recarrega os ícones (fim do arrasto).
fn slide(o: Opt, v: f32, reload: bool) {
    let v = v.clamp(0.0, 1.0);
    let changed = match o {
        o if px_slider(o).is_some() => {
            let (min, max, get, set) = px_slider(o).unwrap();
            let px = (min + v * (max - min)).round();
            let changed = px != get();
            if changed {
                set(px);
            }
            changed
        }
        Opt::MagnifySize => {
            let x = ((1.1 + v * 0.9) * 20.0).round() / 20.0;
            let changed = (x - config::magnify_scale()).abs() > 0.001;
            if changed {
                config::set_magnify_scale(x);
            }
            changed
        }
        _ => false,
    };
    if o == Opt::BarGap {
        if changed { crate::topbar::peripherals_changed(); }
    } else if changed || reload {
        crate::apply_settings(reload);
    }
}

fn toggle(o: Opt) {
    match o {
        Opt::Magnify => {
            config::set_magnify(!config::magnify());
            crate::apply_settings(true);
        }
        Opt::NarrowEdge => {
            config::set_dock_edge_narrow(!config::dock_edge_narrow());
            crate::apply_settings(false);
        }
        Opt::AutoHide => {
            config::set_autohide(!config::autohide());
            crate::apply_settings(false);
        }
        Opt::Downloads => {
            config::set_show_downloads(!config::show_downloads());
            crate::apply_settings(false);
        }
        Opt::Trash => {
            config::set_show_trash(!config::show_trash());
            crate::apply_settings(false);
        }
        Opt::ThemeIcons => {
            config::set_theme_icons(!config::theme_icons());
            crate::apply_settings(false);
            crate::topbar::settings_changed();
            crate::panel::refresh();
            crate::preview::theme_changed();
        }
        Opt::TaskbarMode => crate::set_taskbar_mode(!config::taskbar_mode()),
        Opt::TopbarEnabled => crate::set_topbar_enabled(!config::topbar_enabled()),
        Opt::IslandAudio => {
            config::set_island_audio_meter(!config::island_audio_meter());
            crate::topbar::island_changed();
        }
        Opt::IslandPrivacy => {
            config::set_island_private(!config::island_private());
            crate::topbar::island_changed();
        }
        Opt::IslandAlerts => {
            config::set_island_alerts(!config::island_alerts());
            if !config::island_alerts() { crate::island_alerts::clear(); }
            crate::topbar::settings_changed();
        }
        Opt::IslandSolid => {
            config::set_island_solid(!config::island_solid());
            crate::topbar::island_changed();
        }
        Opt::IslandHover => config::set_island_hover(!config::island_hover()),
        Opt::GameAllScreens => {
            config::set_game_all_screens(!config::game_all_screens());
            crate::topbar::game_mode_changed();
        }
        Opt::Widgets => crate::widgets::open(),
        Opt::DesktopWidgets => crate::widgets::open_desktop(),
        Opt::PauseGames => {
            config::set_pause_for_games(!config::pause_for_games());
            crate::game::refresh();
        }
        Opt::DockOutline => {
            config::set_dock_glass_outline(!config::dock_glass_outline());
            crate::apply_settings(false);
        }
        Opt::DockContrast => {
            config::set_dock_contrast(!config::dock_contrast());
            crate::apply_settings(false);
        }
        Opt::DockFolders => {
            config::set_dock_folders(!config::dock_folders());
            crate::apply_settings(false);
        }
        Opt::ReduceMotion => {
            config::set_reduce_motion(!config::reduce_motion());
            crate::minimize::config_changed();
            crate::apply_settings(true);
            crate::topbar::island_changed();
        }
        Opt::Drawer => { config::set_drawer(!config::drawer()); crate::apply_settings(false); }
        Opt::ChatActivity => { config::set_watch_chat(!config::watch_chat()); crate::activity::tick(); }
        Opt::VoiceActivity => { config::set_watch_voice(!config::watch_voice()); crate::activity::tick(); }
        Opt::AnimatedArt => { config::set_animated_art(!config::animated_art()); crate::apply_settings(false); }
        Opt::IconMotion => config::set_icon_motion(!config::icon_motion()),
        Opt::DockAllMonitors => {
            config::set_dock_all_monitors(!config::dock_all_monitors());
            crate::rebuild_docks();
        }
        Opt::Previews => {
            config::set_window_previews(!config::window_previews());
            crate::preview::dismiss();
        }
        Opt::Anim => {
            animcfg::set_enabled(!animcfg::enabled());
            crate::minimize::config_changed();
        }
        Opt::Clock24 => {
            config::set_clock_24h(!config::clock_24h());
            crate::topbar::settings_changed();
        }
        Opt::ClockSeconds => {
            config::set_clock_seconds(!config::clock_seconds());
            crate::topbar::settings_changed();
        }
        Opt::ClockDate => {
            config::set_clock_date(!config::clock_date());
            crate::topbar::settings_changed();
        }
        Opt::AllMonitors => {
            config::set_bar_all_monitors(!config::bar_all_monitors());
            crate::topbar::monitors_changed();
        }
        Opt::Autostart => {
            config::set_autostart(!config::autostart());
            crate::autostart();
        }
        Opt::WinKey => {
            config::set_win_key_launcher(!config::win_key_launcher());
            crate::winkey::config_changed();
        }
        Opt::AutoUpdate => {
            config::set_auto_update(!config::auto_update());
            if config::auto_update() {
                crate::update::check_now();
            }
        }
        Opt::IconSize | Opt::MagnifySize | Opt::Radius | Opt::Opacity | Opt::Padding | Opt::Gap | Opt::BarGap | Opt::Margin | Opt::HideDelay | Opt::EdgeSize | Opt::IslandDelay | Opt::IslandWidth | Opt::IslandAlertDuration => {}
    }
}

/// Executa uma ação fora do empréstimo da janela (as ações mexem no dock e na barra).
fn run(act: Act) {
    match act {
        Act::Page(i) => {
            with_win(|w| {
                if w.page != i {
                    w.page = i;
                    w.scroll = 0;
                    w.hot = None;
                    w.focus = Some(PAGE_ORDER.iter().position(|&page| page == i).unwrap_or(0));
                }
            });
        }
        Act::Toggle(o) => toggle(o),
        Act::Effect(e) => {
            animcfg::set_effect(e);
            crate::minimize::config_changed();
        }
        Act::Link => unsafe {
            ShellExecuteW(None, w!("open"), &HSTRING::from(URL), None, None, SW_SHOWNORMAL);
        },
        Act::Update => match crate::update::status() {
            crate::update::Status::Available(_) => crate::update::install(),
            crate::update::Status::Failed => crate::update::open_release_page(),
            _ => crate::update::check_now(),
        },
        Act::ModOn(m) => {
            config::set_module_on(m, !config::module_on(m));
            crate::topbar::settings_changed();
        }
        Act::ModMenu(m, zone) => zone_menu(m, zone),
        Act::DateFormat(abbreviated) => {
            config::set_clock_abbreviated(abbreviated);
            crate::topbar::settings_changed();
        }
        Act::BarStyle(translucent) => {
            config::set_bar_translucent(translucent);
            crate::topbar::settings_changed();
        }
        Act::IconStyle(outline) => {
            config::set_bar_outline_icons(outline);
            crate::topbar::settings_changed();
        }
        Act::Search => search(),
        Act::FeaturePreview => features_preview(),
        Act::Studio(page) => crate::widgets::studio::open(page),
        Act::OpenControl => {
            let mut bounds = RECT::default();
            if unsafe { GetWindowRect(hwnd(), &mut bounds) }.is_ok() {
                bounds.bottom = bounds.top + 38;
                panel::toggle("settings-control", bounds, || Box::new(crate::control::ControlCenter::new()));
            }
        }
        Act::ChooseGameMonitor => game_monitor_picker(),
        Act::AppNotices => app_notices_settings(),
        Act::ObsRecording => obs_settings(),
        Act::ImportAgenda | Act::LinkAgenda => {
            let follow=matches!(act,Act::LinkAgenda);
            if let Some(file)=choose_file(hwnd(),false){
                feedback(if crate::agenda_sync::choose(Some(&file),follow).is_ok() {
                    if follow {"Agenda vinculada. A origem será consultada a cada minuto."}
                    else {"Cópia importada. A atualização automática foi desligada."}
                } else {"Confira se o arquivo .ics está completo e tem até 2 MB."});
            }
        }
        Act::UnlinkAgenda => {
            if crate::agenda_sync::choose(None,false).is_err(){feedback("Não foi possível remover o vínculo.");}
        }
        Act::ExportAgenda => {
            if let Some(file)=file_dialog(hwnd(),true,false,true) {
                if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("ics")) {
                    feedback("Escolha um arquivo .ics.");
                } else if file.exists() {
                    feedback("Escolha um nome novo para manter o arquivo existente.");
                } else if crate::calendar::export_local(&file).is_err() {
                    feedback("Não foi possível exportar a agenda.");
                } else { feedback("Eventos locais exportados."); }
            }
        }
        Act::AddGame => {
            if let Some(path) = choose_file(hwnd(), false)
                && path.is_file()
                && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            {
                let mut paths = config::game_paths();
                let path = path.to_string_lossy();
                if paths.len() < 32 && !paths.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
                    paths.push(path.into_owned());
                    config::set_game_paths(&paths);
                }
            }
        }
        Act::RemoveGame(i) => {
            let mut paths = config::game_paths();
            if i < paths.len() {
                paths.remove(i);
                config::set_game_paths(&paths);
            }
        }
        Act::Backup(export) => {
            if let Some(path) = choose_file(hwnd(), export) {
                let result = if export { config::export_preferences(&path) } else { config::import_preferences(&path) };
                if !export && result.is_ok() { refresh_preferences(); }
                feedback(if result.is_err() { "Não foi possível usar esse arquivo." }
                    else if export { "Preferências exportadas." } else { "Preferências importadas." });
            }
        }
        Act::Reset(page) => {
            let keys = match page {
                0 | LOOK_PAGE => config::DOCK_KEYS,
                2 => config::MOTION_KEYS,
                BAR_PAGE | MODULES_PAGE | CLOCK_PAGE => config::BAR_KEYS,
                ISLAND_PAGE => config::ISLAND_KEYS,
                _ => return,
            };
            let restore = unsafe {
                MessageBoxW(Some(hwnd()), w!("Restaurar as preferências deste grupo aos valores de fábrica?"),
                    w!("WindowsOS"), MB_YESNO | MB_DEFBUTTON2) == IDYES
            };
            if restore {
                if config::reset_preferences(keys, page == MODULES_PAGE).is_ok() { refresh_preferences(); }
                else { feedback("Não foi possível restaurar as preferências."); }
            }
        }
        Act::AddFolder => crate::folders::add(hwnd()),
        Act::EditFolder(i, dir) => crate::folders::edit(i, dir),
        Act::ModZone(m, z) => {
            config::set_module_zone(m, z);
            crate::topbar::settings_changed();
        }
        Act::ModMove(m, dir) => {
            config::move_module(m, dir);
            crate::topbar::settings_changed();
        }
        Act::ImportPins => {
            let count = crate::apps::import_taskbar_pins();
            crate::reload_pins();
            feedback(&format!("Novos atalhos importados do Windows: {count}"));
        }
        Act::InspectPins => {
            crate::reload_pins();
            feedback(&crate::apps::pin_report());
        }
        Act::ChooseNoteCraft => {
            if let Some(path) = choose_file(hwnd(), false)
                && let Err(error) = crate::notecraft::configure(Some(path), None)
            { feedback(error); }
        }
        Act::ChooseSection => {
            if let Some(path) = crate::folders::choose_folder(hwnd(), "Escolha a pasta de uma seção do NoteCraft")
                && let Err(error) = crate::notecraft::configure(None, Some(path.into()))
            { feedback(error); }
        }
        Act::DisconnectNoteCraft => {
            if let Err(error) = crate::notecraft::configure(None, None) { feedback(error); }
        }
        Act::AddPin => {
            if let Some(file) = file_dialog(hwnd(), false, true, false) {
                let Some(source) = crate::apps::dropped_source(&file) else {
                    feedback("Escolha um aplicativo .exe ou um atalho .lnk ou .url.");
                    return;
                };
                if crate::dockgroups::contains(&source) {
                    feedback("Este aplicativo já faz parte de um grupo do Dock. Use Grupos do Dock para movê-lo.");
                    return;
                }
                let key = crate::apps::source_key(&source);
                let mut duplicate = false;
                crate::with_docks(|d| {
                    if d.primary {
                        if d.apps.iter().any(|app| app.pinned && app.key == key) {
                            duplicate = true;
                            return;
                        }
                        let end = d.apps.len();
                        crate::apps::pin_from_drop(&mut d.apps, std::slice::from_ref(&file), end, d.icon_size);
                    }
                });
                crate::reload_pins();
                let mut found = false;
                crate::with_docks(|d| found |= d.apps.iter().any(|app| app.pinned && app.key == key));
                if !found {
                    feedback("Não foi possível salvar o atalho. Verifique o arquivo e as permissões do perfil.");
                } else if duplicate {
                    feedback("Este aplicativo já está fixado no Dock.");
                }
            }
        }
        Act::Slider(..) => {}
    }
}

fn zone_menu(module: Module, current: BarZone) {
    let act = Act::ModMenu(module, current);
    let Some(mut point) = with_win(|w| {
        w.zones.iter().find(|z| z.act == act).map(|z| POINT {
            x: z.r[0] as i32, y: (z.r[1] + z.r[3]) as i32,
        })
    }).flatten() else { return };
    let owner = hwnd();
    let choice = unsafe {
        let _ = ClientToScreen(owner, &mut point);
        let Ok(menu) = CreatePopupMenu() else { return };
        for (i, zone) in BarZone::ALL.into_iter().enumerate() {
            let flags = if current == zone { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = AppendMenuW(menu, flags, i + 1, &HSTRING::from(tr(zone.label())));
        }
        let selected = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, owner, None);
        let _ = DestroyMenu(menu);
        selected.0 as usize
    };
    if let Some(&zone) = choice.checked_sub(1).and_then(|i| BarZone::ALL.get(i)) {
        run(Act::ModZone(module, zone));
    }
}

fn clock_blocks() -> Vec<Block> {
    let mut rows = vec![
        Row::Toggle(Opt::ClockDate, "Mostrar a data", config::clock_date()),
        Row::Toggle(Opt::Clock24, "Relógio em 24 horas", config::clock_24h()),
        Row::Toggle(Opt::ClockSeconds, "Mostrar segundos", config::clock_seconds()),
    ];
    if config::clock_date() {
        rows.push(Row::Choice("Formato da data", [
            ("Compacto", Act::DateFormat(false)), ("Abreviado", Act::DateFormat(true)),
        ], config::clock_abbreviated()));
        rows.push(Row::DatePreview);
    }
    vec![Block::Card(rows)]
}

fn folder_blocks() -> Vec<Block> {
    let paths = crate::folders::paths();
    let mut rows: Vec<_> = paths.iter().enumerate().map(|(i, path)| {
        Row::Folder(i, crate::folders::label(path), i > 0, i + 1 < paths.len())
    }).collect();
    rows.push(Row::Button("Adicionar pasta", "+", Act::AddFolder));
    vec![Block::Card(rows)]
}

/// Número com vírgula em pt-BR.
fn decimal(v: f32) -> String {
    let s = format!("{v:.2}");
    if crate::i18n::is_traditional_chinese() || crate::i18n::is_english() { s } else { s.replace('.', ",") }
}

/// Linha de atualizações do "Sobre", conforme o estado da busca.
fn update_row() -> Row {
    use crate::update::Status;
    if !crate::update::has_channel() {
        return Row::Info("Atualizações", tr("Instale a próxima versão pelo instalador do WindowsOS."));
    }
    let (label, value, active) = match crate::update::status() {
        Status::Idle => ("Atualizações", tr("Procurar agora"), true),
        Status::Checking => ("Atualizações", tr("Procurando…"), false),
        Status::UpToDate => ("Você tem a versão mais recente", tr("Procurar agora"), true),
        Status::Available(v) => ("Nova versão disponível", format!("{} v{v}", tr("Instalar")), true),
        Status::Downloading => ("Atualizando…", String::new(), false),
        Status::Failed => ("Não foi possível atualizar", tr("Baixar manualmente"), true),
    };
    Row::Update(tr(label), value, active)
}

/// Estado da atualização mudou: redesenha, se a janela estiver aberta.
pub fn refresh() {
    with_win(|w| w.redraw());
}

/// Conteúdo da seção `page`.
fn blocks(page: usize) -> Vec<Block> {
    match page {
        HOME_PAGE => vec![Block::Card(vec![
            Row::Button("Buscar nas configurações", "Buscar", Act::Search),
        ]), Block::Label("Aplicativos do WindowsOS"), Block::Card(vec![
            Row::Button("Biblioteca", "Abrir", Act::Studio("library")),
            Row::Button("Modo Foco", "Abrir", Act::Studio("study")),
            Row::Button("Widgets", "Abrir", Act::Studio("widgets")),
        ]), Block::Label("Área de trabalho"), Block::Card(vec![
            Row::Button("Dock", "Abrir", Act::Page(0)),
            Row::Button("Barra superior", "Abrir", Act::Page(BAR_PAGE)),
            Row::Button("Ilha dinâmica", "Abrir", Act::Page(ISLAND_PAGE)),
            Row::Button("Jogos", "Abrir", Act::Page(GAME_PAGE)),
            Row::Button("Central de controle", "Abrir", Act::OpenControl),
        ]), Block::Label("Outras opções"), Block::Card(vec![
            Row::Button("Painel lateral", "Abrir", Act::Toggle(Opt::Widgets)),
            Row::Button("Cartões clássicos", "Configurar", Act::Toggle(Opt::DesktopWidgets)),
            Row::Button("14 estados da ilha", "Ver imagens", Act::FeaturePreview),
            Row::Button("Geral", "Abrir", Act::Page(GENERAL_PAGE)),
        ])],
        GAME_PAGE => {
            let mut rows = vec![
                Row::ToggleSub(Opt::PauseGames, "Suspender ao jogar", "Oculta a barra e o Dock no monitor em uso", config::pause_for_games()),
                Row::ToggleSub(Opt::GameAllScreens, "Ocultar em todos os monitores", "Inclui a ilha, mesmo no monitor escolhido", config::game_all_screens()),
                Row::NamedButton(
                    crate::config::game_island_monitor().and_then(|id| crate::game::displays().into_iter()
                        .find(|(_, name, _)| name == &id).map(|(_, _, label)| label))
                        .map_or_else(|| tr("Monitor da ilha · Automático"), |label| format!("{} · {label}", tr("Monitor da ilha"))),
                    "Escolher", Act::ChooseGameMonitor),
                Row::Info("Tela cheia", tr("Detecção automática com a opção ativada")),
                Row::Button("Jogos em janela", "Adicionar executável", Act::AddGame),
            ];
            rows.extend(config::game_paths().iter().enumerate().map(|(i, path)| {
                Row::NamedButton(crate::folders::label(path), "Remover", Act::RemoveGame(i))
            }));
            vec![Block::Card(rows)]
        }
        0 => {
            let zoom = config::magnify();
            vec![Block::Label("Comportamento"), Block::Card(vec![
                Row::Slider(Opt::IconSize, "Tamanho dos ícones", value(Opt::IconSize), slider_label(Opt::IconSize), true),
                Row::Toggle(Opt::Magnify, "Ampliação ao passar o mouse", zoom),
                Row::Slider(
                    Opt::MagnifySize,
                    "Tamanho da ampliação",
                    value(Opt::MagnifySize),
                    format!("{}×", decimal(config::magnify_scale())),
                    zoom,
                ),
                Row::Toggle(Opt::AutoHide, "Ocultar automaticamente", config::autohide()),
                Row::Slider(Opt::HideDelay, "Tempo para ocultar", value(Opt::HideDelay), slider_label(Opt::HideDelay), config::autohide()),
                Row::Slider(Opt::EdgeSize, "Área de ativação na borda", value(Opt::EdgeSize), slider_label(Opt::EdgeSize), config::autohide()),
                Row::ToggleSub(Opt::NarrowEdge, "Ativar apenas na área do Dock", "Evita abrir o Dock em qualquer ponto da borda", config::dock_edge_narrow()),
                Row::Toggle(Opt::Previews, "Prévia das janelas ao passar o mouse", config::window_previews()),
                Row::Toggle(Opt::DockAllMonitors, "Mostrar Dock em todos os monitores", config::dock_all_monitors()),
                Row::ToggleSub(Opt::TaskbarMode, "Modo barra de tarefas",
                    "Dock sempre à vista; janelas maximizadas param acima dele", config::taskbar_mode()),
            ]), Block::Label("Atalhos do Dock"), Block::Card(vec![
                Row::Toggle(Opt::DockFolders, "Mostrar pastas no Dock", config::dock_folders()),
                Row::Button("Escolher pastas do Dock e da barra", "Abrir", Act::Page(FOLDERS_PAGE)),
                Row::Toggle(Opt::Downloads, "Mostrar Downloads", config::show_downloads()),
                Row::Toggle(Opt::Trash, "Mostrar Lixeira", config::show_trash()),
                Row::Toggle(Opt::Drawer, "Gaveta quando faltar espaço", config::drawer()),
                Row::Button("Adicionar aplicativo ou atalho", "Escolher…", Act::AddPin),
                Row::Button("Verificar atalhos e recarregar o Dock", "Verificar", Act::InspectPins),
                Row::Button("Fixados da barra de tarefas do Windows", "Importar", Act::ImportPins),
            ])]
        }
        LOOK_PAGE => {
            let slider = |o: Opt, t: &'static str| Row::Slider(o, t, value(o), slider_label(o), true);
            vec![
                Block::DockPreview,
                Block::Card(vec![
                    slider(Opt::Radius, "Arredondamento dos cantos"),
                    slider(Opt::Opacity, "Opacidade do fundo"),
                    slider(Opt::Padding, "Espaço entre os ícones e a borda"),
                    slider(Opt::Gap, "Espaço entre os ícones do dock"),
                    slider(Opt::Margin, "Distância da borda da tela"),
                    Row::Toggle(Opt::DockOutline, "Contorno luminoso do Dock", config::dock_glass_outline()),
                    Row::Toggle(Opt::DockContrast, "Aumentar o contraste do Dock", config::dock_contrast()),
                    Row::Toggle(Opt::ThemeIcons, "Ícones em preto e branco", config::theme_icons()),
                ]),
            ]
        }
        2 => {
            let on = animcfg::enabled();
            vec![Block::Card(vec![
                Row::ToggleSub(Opt::ReduceMotion, "Reduzir movimento", "Simplifica ampliações e transições", config::reduce_motion()),
                Row::Toggle(Opt::AnimatedArt, "Usar os novos ícones animados", config::animated_art()),
                Row::Toggle(Opt::IconMotion, "Animar ícones ao clicar no Dock", config::icon_motion()),
                Row::Toggle(Opt::Anim, "Animação ao minimizar janelas", on),
                Row::Effect(on),
            ])]
        }
        BAR_PAGE => {
            // Desligada, a barra não existe: só o interruptor (e o aviso sobre a bandeja).
            if !config::topbar_enabled() {
                return vec![Block::Card(vec![Row::ToggleSub(
                    Opt::TopbarEnabled,
                    "Mostrar barra superior",
                    "Sem ela, os ícones da bandeja do sistema ficam ocultos",
                    false,
                )])];
            }
            vec![
                Block::Card(vec![
                    Row::ToggleSub(Opt::TopbarEnabled, "Mostrar barra superior", "Desligar economiza memória e CPU", true),
                    Row::Slider(Opt::BarGap, "Espaço entre os ícones da barra", value(Opt::BarGap), slider_label(Opt::BarGap), true),
                    Row::Toggle(Opt::AllMonitors, "Mostrar em todos os monitores", config::bar_all_monitors()),
                    Row::Choice("Estilo da barra", [
                        ("Atual", Act::BarStyle(false)), ("Translúcido", Act::BarStyle(true)),
                    ], config::bar_translucent()),
                    Row::Choice("Ícones do sistema", [
                        ("Atual", Act::IconStyle(false)), ("Contorno", Act::IconStyle(true)),
                    ], config::bar_outline_icons()),
                ]),
                Block::Card(vec![Row::Button("Posição e visibilidade dos módulos", "Abrir", Act::Page(MODULES_PAGE))]),
            ]
        }
        FOLDERS_PAGE => folder_blocks(),
        CLOCK_PAGE => clock_blocks(),
        MODULES_PAGE => {
            let list = config::modules();
            let mut out = vec![Block::Preview];
            for zone in BarZone::ALL {
                let group: Vec<_> = list.iter().filter(|slot| slot.zone == zone).collect();
                if group.is_empty() { continue; }
                out.push(Block::Label(zone.label()));
                out.push(Block::Card(group.iter().enumerate().map(|(i, slot)| {
                    Row::Module(**slot, i > 0, i + 1 < group.len())
                }).collect()));
            }
            out
        }
        ISLAND_PAGE => {
            let slots = config::modules();
            let mut rows = Vec::new();
            if let Some((i, slot)) = slots.iter().enumerate().find(|(_, s)| s.module == Module::Island) {
                let can_move_up = i > 0 && slots[i - 1].zone == slot.zone;
                let can_move_down = slots.get(i + 1).is_some_and(|s| s.zone == slot.zone);
                rows.push(Row::Module(*slot, can_move_up, can_move_down));
            }
            rows.push(Row::ToggleSub(Opt::IslandHover, "Abrir ao passar o mouse",
                "Você também pode abrir com um clique", config::island_hover()));
            rows.push(Row::Slider(Opt::IslandDelay, "Tempo para abrir com o mouse", value(Opt::IslandDelay), slider_label(Opt::IslandDelay), config::island_hover()));
            rows.push(Row::Toggle(Opt::IslandAudio, "Animar com o nível de áudio", config::island_audio_meter()));
            rows.push(Row::Toggle(Opt::IslandSolid, "Fundo sólido da cápsula", config::island_solid()));
            rows.push(Row::ToggleSub(Opt::IslandAlerts, "Avisos na ilha",
                "Energia, acessórios, rede, volume e agenda", config::island_alerts()));
            rows.push(Row::Slider(Opt::IslandAlertDuration, "Duração dos avisos", value(Opt::IslandAlertDuration),
                slider_label(Opt::IslandAlertDuration), config::island_alerts()));
            rows.push(Row::Toggle(Opt::IslandPrivacy, "Ocultar título de compromissos nos avisos", config::island_private()));
            rows.push(Row::Button("Gravação do OBS", "Configurar", Act::ObsRecording));
            rows.push(Row::Button("Notificações de aplicativos", "Configurar", Act::AppNotices));
            rows.push(Row::ToggleSub(Opt::ChatActivity, "Atividade do ChatGPT", "Consultar botões de resposta e aprovação", config::watch_chat()));
            rows.push(Row::ToggleSub(Opt::VoiceActivity, "Chamadas e gravações", "Verificar botões de apps e do navegador ativo, sem gravar", config::watch_voice()));
            rows.push(Row::Button("14 estados da ilha", "Ver imagens", Act::FeaturePreview));
            rows.push(Row::Button("Importar uma cópia sem vínculo", "Importar .ics", Act::ImportAgenda));
            rows.push(Row::Button("Atualizar do arquivo a cada minuto", "Vincular .ics", Act::LinkAgenda));
            if let Some(label)=crate::agenda_sync::status() {
                rows.push(Row::NamedButton(label,"Desvincular",Act::UnlinkAgenda));
            }
            rows.push(Row::Button("Eventos criados no WindowsOS", "Exportar .ics", Act::ExportAgenda));
            rows.push(Row::Slider(Opt::IslandWidth, "Largura do painel", value(Opt::IslandWidth), slider_label(Opt::IslandWidth), true));
            if !config::topbar_enabled() {
                rows.push(Row::Button("A barra superior está desligada", "Abrir", Act::Page(BAR_PAGE)));
            }
            vec![Block::Card(rows)]
        }
        GENERAL_PAGE => {
            let link = crate::notecraft::load();
            let mut study = vec![
                Row::Button("Selecionar notecraft-cli.exe", "Escolher…", Act::ChooseNoteCraft),
                Row::NamedButton(link.section.as_ref().and_then(|p| p.file_name()).map(|n| format!("Seção · {}", n.to_string_lossy()))
                    .unwrap_or_else(|| "Pasta da seção de estudos".into()), "Escolher…", Act::ChooseSection),
            ];
            if link.cli.is_some() || link.section.is_some() {
                study.push(Row::Button(if link.cli.is_some() && link.section.is_some() { "Envio manual configurado" }
                    else { "Vínculo incompleto" }, "Desvincular", Act::DisconnectNoteCraft));
            }
            vec![
            Block::Card(vec![
                Row::Button("Preferências de aparência e comportamento", "Exportar", Act::Backup(true)),
                Row::Button("Restaurar preferências de outro computador", "Importar", Act::Backup(false)),
                Row::Toggle(Opt::Autostart, "Iniciar com o Windows", config::autostart()),
                Row::Toggle(Opt::WinKey, "Tecla Windows abre o lançador", config::win_key_launcher()),
                if crate::update::has_channel() {
                    Row::Toggle(Opt::AutoUpdate, "Procurar atualizações automaticamente", config::auto_update())
                } else {
                    Row::Info("Atualizações", tr("Instale a próxima versão pelo instalador do WindowsOS."))
                },
            ]),
            Block::Label("Modo estudo · NoteCraft"),
            Block::Card(study),
        ]},
        ABOUT_PAGE => vec![
            Block::Card(vec![
                Row::Info("WindowsOS", format!("{} {}", tr("Versão"), env!("CARGO_PKG_VERSION"))),
                update_row(),
                Row::Link("Repositório", "github.com/claudsondouglas/ArcDockWin"),
            ]),
        ],
        _ => Vec::new(),
    }
}

fn page_blocks(page: usize) -> Vec<Block> {
    let mut out = vec![Block::Title(PAGES[page].0)];
    out.extend(blocks(page));
    if matches!(page, 0 | LOOK_PAGE | 2 | BAR_PAGE | MODULES_PAGE | CLOCK_PAGE | ISLAND_PAGE) {
        out.push(Block::Card(vec![Row::Button("Preferências deste grupo", "Restaurar padrões", Act::Reset(page))]));
    }
    out
}

fn block_height(block: &Block, row_height: f32, gap: f32) -> f32 {
    match block {
        Block::Title(_) => 56.0,
        Block::Label(_) => 34.0,
        Block::Preview => 54.0,
        Block::DockPreview => 88.0,
        Block::Card(rows) => rows.len() as f32 * row_height + gap,
    }
}

impl Win {
    fn update_title_icon(&mut self) {
        let enabled = config::theme_icons();
        let light = crate::light_theme();
        let size = (32.0 * self.scale).round() as u32;
        if !enabled && self.title_icon.is_none()
            || enabled && self.title_icon.as_ref().is_some_and(|(l, px, _)| *l == light && *px == size)
        {
            return;
        }

        unsafe {
            let base = HICON(GetClassLongPtrW(self.hwnd, GCLP_HICON) as *mut _);
            let next = if enabled {
                crate::icon_theme::WindowIcon::from_asset(base, size, light).map(|i| (light, size, i))
            } else {
                None
            };
            let icon = next.as_ref().map_or(base, |(_, _, i)| i.handle());
            for which in [ICON_SMALL, ICON_BIG] {
                let _ = SendMessageW(self.hwnd, WM_SETICON, Some(WPARAM(which as usize)), Some(LPARAM(icon.0 as isize)));
            }
            self.title_icon = next;
        }
    }

    fn redraw(&mut self) {
        self.update_title_icon();
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let (bw, bh) = (rc.right, rc.bottom);
        if bw <= 0 || bh <= 0 {
            return;
        }
        if self.buf.as_ref().is_none_or(|b| b.w != bw || b.h != bh) {
            self.buf = None;
            self.buf = Buffer::new(bw, bh);
        }
        let Some(buf) = &self.buf else { return };
        let (memdc, bits) = (buf.memdc, buf.bits);
        let s = self.scale;
        let pal = Palette::new();
        // Fundo transparente: o Mica aparece por trás (moldura estendida sobre a janela toda).
        let bytes = unsafe { std::slice::from_raw_parts_mut(bits, (bw * bh * 4) as usize) };
        bytes.fill(0);
        let Some(mut pm) = PixmapMut::from_bytes(bytes, bw as u32, bh as u32) else { return };
        let tf = Transform::identity();
        let fill = |pm: &mut PixmapMut, [x, y, w, h]: [f32; 4], r: f32, c: [u8; 4]| {
            if let Some(p) = rounded_rect(x, y, w, h, r) {
                pm.fill_path(&p, &paint(c), tiny_skia::FillRule::Winding, tf, None);
            }
        };
        let stroke = |pm: &mut PixmapMut, [x, y, w, h]: [f32; 4], r: f32, c: [u8; 4], width: f32| {
            if let Some(p) = rounded_rect(x, y, w, h, r) {
                pm.stroke_path(&p, &paint(c), &Stroke { width, ..Default::default() }, tf, None);
            }
        };
        let mut texts: Vec<TextOp> = Vec::new();
        let mut text = |t: &str, font: Font, rect: [f32; 4], align: DWRITE_TEXT_ALIGNMENT, color: [f32; 4]| {
            texts.push(TextOp { text: t.encode_utf16().collect(), font, rect, align, color, wrap: false, clip: None });
        };
        let glyph = |g: u16| String::from_utf16_lossy(&[g]);
        let (lead, trail, center) = (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_ALIGNMENT_CENTER);
        let mut zones = Vec::new();

        let side = SIDEBAR * s;
        if let Some(line) = Rect::from_xywh(side, 12.0 * s, 1.0, (bh as f32 - 24.0 * s).max(1.0)) {
            pm.fill_rect(line, &paint(pal.line), tf, None);
        }
        let nav_row = ((bh as f32 / s - 28.0) / PAGE_ORDER.len() as f32).clamp(24.0, 38.0);
        for (index, i) in PAGE_ORDER.into_iter().enumerate() {
            let (name, g) = PAGES[i];
            let r = [12.0 * s, (12.0 + index as f32 * nav_row) * s, side - 24.0 * s, (nav_row - 3.0) * s];
            if i == self.page {
                fill(&mut pm, r, 6.0 * s, pal.hover);
                let marker = (r[3] * 0.46).max(4.0 * s);
                fill(&mut pm, [r[0], r[1] + (r[3] - marker) * 0.5, 3.0 * s, marker], 1.5 * s, pal.accent);
            }
            zones.push(Zone { r, radius: 6.0 * s, act: Act::Page(i) });
            text(&glyph(g), Font::Icon, [r[0] + 8.0 * s, r[1], 18.0 * s, r[3]], center, pal.ink);
            text(&tr(name), Font::Body, [r[0] + 32.0 * s, r[1], r[2] - 35.0 * s, r[3]], lead, pal.ink);
        }

        let cx = side + 24.0 * s;
        let cw = (bw as f32 - cx - 24.0 * s).min(760.0 * s);
        let blocks = page_blocks(self.page);
        let row_height = if matches!(self.page, MODULES_PAGE | FOLDERS_PAGE) { ROW_COMPACT } else { ROW };
        let gap = 14.0;
        let content_height = blocks.iter().map(|b| block_height(b, row_height, gap)).sum::<f32>();
        let page_height = (bh as f32 / s).floor().max(1.0) as u32;
        let total = (content_height + 22.0).ceil() as i32;
        self.scroll_max = (total - page_height as i32).max(0);
        self.scroll = self.scroll.clamp(0, self.scroll_max);
        let scroll_info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS | SIF_DISABLENOSCROLL,
            nMin: 0, nMax: total.saturating_sub(1), nPage: page_height, nPos: self.scroll,
            ..Default::default()
        };
        unsafe { SetScrollInfo(self.hwnd, SB_VERT, &scroll_info, true); }
        let viewport = [0.0, 0.0, bw as f32, bh as f32];

        {
            let cr = cx + cw;
            let mut y = (12.0 - self.scroll as f32) * s;
            let rh = row_height * s;
            for block in blocks {
                let height = block_height(&block, row_height, gap) * s;
                if y + height <= 0.0 || y >= viewport[3] {
                    y += height;
                    continue;
                }
                let rows = match block {
                    Block::Title(t) => {
                        text(&tr(t), Font::Header, [cx, y, cw, 46.0 * s], lead, pal.ink);
                        y += height;
                        continue;
                    }
                    Block::Label(t) => {
                        text(&tr(t), Font::Bold, [cx + 4.0 * s, y + 3.0 * s, cw, 27.0 * s], lead, pal.ink);
                        y += height;
                        continue;
                    }
                    Block::Preview => {
                        preview(&mut pm, &mut text, &pal, [cx, y, cw, 44.0 * s], s);
                        y += height;
                        continue;
                    }
                    Block::DockPreview => {
                        let sample = [cx, y, cw, 78.0 * s];
                        fill(&mut pm, sample, CARD_RADIUS * s, if pal.ink[0] < 0.5 { [141, 157, 183, 255] } else { [62, 75, 110, 255] });
                        let m = crate::render::Metrics::new(s * 0.7);
                        let size = m.base;
                        let dock_width = (4.0 * size + 3.0 * m.gap + 2.0 * m.pad_x).min(cw - 12.0 * s);
                        let dock_height = size + 2.0 * m.pad;
                        let dx = cx + (cw - dock_width) / 2.0;
                        let offset = m.margin.min(78.0 * s - dock_height - 2.0 * s).max(0.0);
                        let dy = y + 78.0 * s - dock_height - offset;
                        let light = pal.ink[0] < 0.5;
                        let alpha = if config::dock_contrast() { 255 } else { (255.0 * config::dock_opacity() / 100.0) as u8 };
                        let bg = if light { [250, 250, 252, alpha] } else { [40, 40, 44, alpha] };
                        fill(&mut pm, [dx, dy, dock_width, dock_height], m.radius, bg);
                        let cell = ((dock_width - 2.0 * m.pad_x - 3.0 * m.gap) / 4.0).min(size);
                        for (i, icon) in [0xE8B7, 0xE768, 0xE770, 0xE713].into_iter().enumerate() {
                            let x = dx + m.pad_x + (cell + m.gap) * i as f32;
                            if cell > 0.0 {
                                fill(&mut pm, [x, dy + m.pad, cell, size], 6.0 * s, pal.card);
                                text(&glyph(icon), Font::Icon, [x, dy + m.pad, cell, size], center, pal.ink);
                            }
                        }
                        y += height;
                        continue;
                    }
                    Block::Card(rows) => rows,
                };
                let card = [cx, y, cw, rows.len() as f32 * rh];
                fill(&mut pm, card, CARD_RADIUS * s, pal.card);
                stroke(&mut pm, [cx + 0.5, y + 0.5, cw - 1.0, card[3] - 1.0], CARD_RADIUS * s - 0.5, pal.card_line, 1.0);
                for (k, row) in rows.iter().enumerate() {
                    let ry = y + k as f32 * rh;
                    if ry + rh <= 0.0 || ry >= viewport[3] {
                        continue;
                    }
                    if k > 0
                        && let Some(line) = Rect::from_xywh(cx + 16.0 * s, ry, cw - 32.0 * s, 1.0)
                    {
                        pm.fill_rect(line, &paint(pal.line), tf, None);
                    }
                    let inset = 16.0 * s;
                    let (lx, rx, cy) = (cx + inset, cr - inset, ry + rh / 2.0);
                    let label = [lx, ry, rx - lx, rh];
                    let whole = [cx + 4.0 * s, ry + 4.0 * s, cw - 8.0 * s, rh - 8.0 * s];
                    match row {
                        Row::Toggle(o, t, on) => {
                            let sx = panel::switch(&mut pm, tf, &pal, rx, cy, s, *on);
                            zones.push(Zone { r: whole, radius: 8.0 * s, act: Act::Toggle(*o) });
                            text(&tr(t), Font::Body, [lx, ry, sx - lx - 8.0 * s, rh], lead, pal.ink);
                        }
                        Row::ToggleSub(o, t, sub, on) => {
                            let sx = panel::switch(&mut pm, tf, &pal, rx, cy, s, *on);
                            zones.push(Zone { r: whole, radius: 8.0 * s, act: Act::Toggle(*o) });
                            let w = sx - lx - 8.0 * s;
                            text(&tr(t), Font::Body, [lx, cy - 19.0 * s, w, 20.0 * s], lead, pal.ink);
                            text(&tr(sub), Font::Small, [lx, cy + 1.0 * s, w, 18.0 * s], lead, pal.dim);
                        }
                        Row::Slider(o, t, v, value, on) => {
                            let vw = 64.0 * s;
                            let track = (cw * 0.32).clamp(65.0 * s, 220.0 * s);
                            let (tl, tr_) = (rx - vw - 8.0 * s - track, rx - vw - 8.0 * s);
                            let color = if *on { pal.accent } else { pal.strong };
                            panel::slider(&mut pm, tf, &pal, tl, tr_, cy, s, v.clamp(0.0, 1.0), color);
                            if *on {
                                let r = [tl - 10.0 * s, ry, tr_ - tl + 20.0 * s, rh];
                                zones.push(Zone { r, radius: 0.0, act: Act::Slider(*o, tl, tr_) });
                            }
                            let ink = if *on { pal.ink } else { pal.dim };
                            text(&tr(t), Font::Body, [lx, ry, tl - lx - 16.0 * s, rh], lead, ink);
                            text(value, Font::Body, [rx - vw, ry, vw, rh], trail, ink);
                        }
                        Row::Choice(label, choices, second) => {
                            let (sw, sh) = ((80.0 * s).min(cw * 0.28), 28.0 * s);
                            let x0 = rx - 2.0 * sw;
                            fill(&mut pm, [x0, cy - sh / 2.0, 2.0 * sw, sh], 6.0 * s, pal.control);
                            for (i, (name, act)) in choices.iter().enumerate() {
                                let r = [x0 + i as f32 * sw, cy - sh / 2.0, sw, sh];
                                let selected = (i == 1) == *second;
                                if selected {
                                    fill(&mut pm, [r[0]+2.0*s, r[1]+2.0*s, sw-4.0*s, sh-4.0*s], 5.0*s, pal.accent);
                                } else {
                                    zones.push(Zone { r, radius: 6.0 * s, act: *act });
                                }
                                text(&tr(name), Font::Small, r, center, if selected { WHITE } else { pal.ink });
                            }
                            text(&tr(label), Font::Body, [lx, ry, x0 - lx - 5.0 * s, rh], lead, pal.ink);
                        }
                        Row::DatePreview => {
                            let (clock, _) = crate::status::clock();
                            text(&clock, Font::Body, label, center, pal.dim);
                        }
                        Row::Folder(i, name, up, down) => {
                            let bw = 24.0 * s;
                            let ix = rx - 3.0 * (bw + 4.0 * s);
                            text(&glyph(0xE8B7), Font::Icon, [lx, ry, 20.0*s, rh], center, pal.dim);
                            text(name, Font::Body, [lx + 24.0 * s, ry, ix - lx - 28.0 * s, rh], lead, pal.ink);
                            for (j, (arrow, enabled, dir)) in [(0xE70E, *up, Some(-1)), (0xE70D, *down, Some(1)), (0xE711, true, None)].into_iter().enumerate() {
                                let r = [ix + j as f32 * (bw + 4.0 * s), cy - bw / 2.0, bw, bw];
                                fill(&mut pm, r, 5.0 * s, pal.control);
                                text(&glyph(arrow), Font::Icon, r, center, if enabled { pal.ink } else { pal.dim });
                                if enabled {
                                    zones.push(Zone { r, radius: 5.0 * s, act: Act::EditFolder(*i, dir) });
                                }
                            }
                        }
                        Row::Effect(on) => {
                            let (sw, sh) = ((94.0 * s).min(cw * 0.26), 28.0 * s);
                            let x0 = rx - 2.0 * sw;
                            fill(&mut pm, [x0, cy - sh / 2.0, 2.0 * sw, sh], 8.0 * s, pal.control);
                            for (i, e) in Effect::ALL.into_iter().enumerate() {
                                let r = [x0 + i as f32 * sw, cy - sh / 2.0, sw, sh];
                                let selected = e == animcfg::effect();
                                if selected {
                                    let c = if *on { pal.accent } else { pal.strong };
                                    fill(&mut pm, [r[0] + 3.0 * s, r[1] + 3.0 * s, sw - 6.0 * s, sh - 6.0 * s], 6.0 * s, c);
                                } else if *on {
                                    zones.push(Zone { r, radius: 8.0 * s, act: Act::Effect(e) });
                                }
                                let ink = match (*on, selected) {
                                    (true, true) => WHITE,
                                    (true, false) => pal.ink,
                                    _ => pal.dim,
                                };
                                text(&tr(e.label()), Font::Body, r, center, ink);
                            }
                            text(&tr("Efeito"), Font::Body, [lx, ry, x0 - lx - 8.0 * s, rh], lead, if *on { pal.ink } else { pal.dim });
                        }
                        Row::Module(slot, up, down) => {
                            let m = slot.module;
                            let sx = panel::switch(&mut pm, tf, &pal, rx, cy, s, slot.on);
                            zones.push(Zone { r: [sx - 4.0 * s, cy - 14.0 * s, rx - sx + 8.0 * s, 28.0 * s], radius: 14.0 * s, act: Act::ModOn(m) });
                            // Botões discretos de ordem e seletor de posição compactos.
                            let bw = 24.0 * s;
                            let bx = sx - 10.0 * s - 2.0 * bw - 4.0 * s;
                            for (i, (dir, g, enabled)) in [(-1, 0xE70E, *up), (1, 0xE70D, *down)].into_iter().enumerate() {
                                let r = [bx + i as f32 * (bw + 4.0 * s), cy - bw / 2.0, bw, bw];
                                fill(&mut pm, r, 5.0 * s, pal.control);
                                if enabled {
                                    zones.push(Zone { r, radius: 5.0 * s, act: Act::ModMove(m, dir) });
                                }
                                text(&glyph(g), Font::Icon, r, center, if enabled { pal.ink } else { pal.dim });
                            }
                            let (sw, sh) = (85.0 * s, 26.0 * s);
                            let x0 = bx - sw - 8.0 * s;
                            let r = [x0, cy - sh / 2.0, sw, sh];
                            fill(&mut pm, r, 5.0 * s, pal.control);
                            zones.push(Zone { r, radius: 5.0 * s, act: Act::ModMenu(m, slot.zone) });
                            text(&tr(slot.zone.label()), Font::Small, [x0+3.0*s, r[1], sw-19.0*s, sh], center, pal.ink);
                            text(&glyph(0xE70D), Font::Icon, [x0+sw-17.0*s, r[1], 14.0*s, sh], center, pal.dim);
                            text(&tr(m.label()), Font::Body, [lx, ry, x0 - lx - 6.0 * s, rh], lead, if slot.on { pal.ink } else { pal.dim });
                        }
                        Row::NamedButton(t, b, act) => {
                            zones.push(Zone { r: whole, radius: 8.0 * s, act: *act });
                            text(t, Font::Body, [lx, ry, (rx - lx - 100.0 * s).max(1.0), rh], lead, pal.ink);
                            text(&tr(b), Font::Body, [lx, ry, rx - lx, rh], trail, rgba(pal.accent));
                        }
                        Row::Button(t, b, act) => {
                            zones.push(Zone { r: whole, radius: 8.0 * s, act: *act });
                            text(&tr(t), Font::Body, label, lead, pal.ink);
                            text(&tr(b), Font::Body, [lx, ry, rx - lx, rh], trail, rgba(pal.accent));
                        }
                        Row::Info(t, v) => {
                            text(t, Font::Bold, label, lead, pal.ink);
                            text(v, Font::Body, label, trail, pal.dim);
                        }
                        Row::Update(t, v, active) => {
                            let ink = if *active { rgba(pal.accent) } else { pal.dim };
                            if *active {
                                zones.push(Zone { r: whole, radius: 8.0 * s, act: Act::Update });
                            }
                            text(t, Font::Body, label, lead, pal.ink);
                            text(v, Font::Body, [lx, ry, rx - lx, rh], trail, ink);
                        }
                        Row::Link(t, v) => {
                            zones.push(Zone { r: whole, radius: 8.0 * s, act: Act::Link });
                            text(&tr(t), Font::Body, label, lead, pal.ink);
                            text(&glyph(0xE8A7), Font::Icon, [rx - 18.0 * s, ry, 18.0 * s, rh], center, rgba(pal.accent));
                            text(v, Font::Body, [lx, ry, rx - lx - 26.0 * s, rh], trail, rgba(pal.accent));
                        }
                    }
                }
                y += height;
            }
        }

        // Realce do mouse (menos na seção atual e nos controles deslizantes) e anel do foco.
        if let Some(z) = self.hot.and_then(|i| zones.get(i))
            && !matches!(z.act, Act::Slider(..))
            && z.act != Act::Page(self.page)
        {
            fill(&mut pm, z.r, z.radius, pal.hover);
        }
        if let Some(z) = self.focus.and_then(|i| zones.get(i)) {
            let [x, y, w, h] = z.r;
            let ink = pal.ink.map(|v| (v * 255.0) as u8);
            stroke(&mut pm, [x - 1.0 * s, y - 1.0 * s, w + 2.0 * s, h + 2.0 * s], z.radius + 1.0 * s, ink, 2.0 * s);
        }
        self.zones = zones;
        drop(pm);
        self.text.draw(memdc, bw, bh, &texts);
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn scroll_to(&mut self, next: i32) {
        let next = next.clamp(0, self.scroll_max);
        if self.scroll != next {
            self.scroll = next;
            self.hot = None;
            self.focus = None;
            if self.drag.is_none() {
                self.pressed = None;
            }
            self.redraw();
        }
    }

    fn hit(&self, lp: LPARAM) -> (f32, Option<usize>) {
        let (x, y) = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
        let i = self.zones.iter().position(|z| x >= z.r[0] && x < z.r[0] + z.r[2] && y >= z.r[1] && y < z.r[1] + z.r[3]);
        (x, i)
    }

    /// Valor (0..1) do controle deslizante arrastado com o mouse em `x`.
    fn drag_value(&self, x: f32) -> Option<(Opt, f32)> {
        let (o, l, r) = self.drag?;
        Some((o, (x - l) / (r - l).max(1.0)))
    }

    /// Teclado: Tab/Shift+Tab move o foco, Espaço/Enter aciona, setas mudam valor ou seção.
    fn key(&mut self, vk: u16) -> Option<(Act, f32)> {
        let n = self.zones.len();
        if n == 0 {
            return None;
        }
        if vk == VK_PRIOR.0 || vk == VK_NEXT.0 {
            let page = self.buf.as_ref().map_or(360, |b| (b.h as f32 / self.scale) as i32 - 40);
            self.scroll_to(self.scroll + if vk == VK_PRIOR.0 { -page } else { page });
            return None;
        }
        if vk == VK_TAB.0 {
            let back = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
            self.focus = Some(match self.focus {
                None if back => n - 1,
                None => 0,
                Some(i) if back => (i + n - 1) % n,
                Some(i) => (i + 1) % n,
            });
            self.redraw();
            return None;
        }
        let i = self.focus.filter(|&i| i < n)?;
        let act = self.zones[i].act;
        let dir = match vk {
            v if v == VK_LEFT.0 || v == VK_UP.0 => -1.0,
            v if v == VK_RIGHT.0 || v == VK_DOWN.0 => 1.0,
            v if v == VK_SPACE.0 || v == VK_RETURN.0 => return Some((act, 0.0)),
            _ => return None,
        };
        match act {
            Act::Slider(o, ..) => Some((act, value(o) + dir * step(o))),
            Act::Page(p) => {
                let index = PAGE_ORDER.iter().position(|&page| p == page)?;
                let next = (index as i32 + dir as i32).clamp(0, PAGE_ORDER.len() as i32 - 1) as usize;
                self.focus = Some(next);
                Some((Act::Page(PAGE_ORDER[next]), 0.0))
            }
            _ => None,
        }
    }
}

/// Esquema da barra do topo em `r`: três zonas com os módulos visíveis, na ordem.
fn preview(
    pm: &mut PixmapMut,
    text: &mut impl FnMut(&str, Font, [f32; 4], DWRITE_TEXT_ALIGNMENT, [f32; 4]),
    pal: &Palette,
    [x, y, w, h]: [f32; 4],
    s: f32,
) {
    let tf = Transform::identity();
    let fill = |pm: &mut PixmapMut, [x, y, w, h]: [f32; 4], r: f32, c: [u8; 4]| {
        if let Some(p) = rounded_rect(x, y, w, h, r) {
            pm.fill_path(&p, &paint(c), tiny_skia::FillRule::Winding, tf, None);
        }
    };
    fill(pm, [x, y, w, h], CARD_RADIUS * s, pal.card);
    let zw = w / 3.0;
    let list = config::modules();
    for (zi, zone) in BarZone::ALL.into_iter().enumerate() {
        let zx = x + zi as f32 * zw;
        if zi > 0
            && let Some(line) = Rect::from_xywh(zx, y + 10.0 * s, 1.0, h - 20.0 * s)
        {
            pm.fill_rect(line, &paint(pal.line), tf, None);
        }
        let mods: Vec<&Slot> = list.iter().filter(|m| m.zone == zone && m.on).collect();
        if mods.is_empty() {
            text(&tr(zone.label()), Font::Small, [zx, y, zw, h], DWRITE_TEXT_ALIGNMENT_CENTER, pal.dim);
            continue;
        }
        // Fichas do mesmo tamanho, encostadas no lado da zona (centro: centralizadas).
        let (pad, gap) = (8.0 * s, 4.0 * s);
        let n = mods.len() as f32;
        let cw = ((zw - 2.0 * pad - gap * (n - 1.0)) / n).min(84.0 * s);
        let total = cw * n + gap * (n - 1.0);
        let mut cx = match zone {
            BarZone::Left => zx + pad,
            BarZone::Center => zx + (zw - total) / 2.0,
            BarZone::Right => zx + zw - pad - total,
        };
        for m in mods {
            let r = [cx, y + 9.0 * s, cw, h - 18.0 * s];
            fill(pm, r, 6.0 * s, pal.control);
            text(&tr(m.module.short()), Font::Small, r, DWRITE_TEXT_ALIGNMENT_CENTER, pal.ink);
            cx += cw + gap;
        }
    }
}

/// Tema escuro na barra de título e fundo Mica (Windows 11), conforme o tema do sistema.
fn apply_theme(hwnd: HWND) {
    unsafe {
        let dark = BOOL::from(!crate::light_theme());
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const c_void, 4);
        let mica = DWMSBT_MAINWINDOW;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &mica as *const _ as *const c_void, 4);
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const c_void, 4);
        let all = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &all);
    }
}

/// Abre a janela de Configurações; se já está aberta, traz para a frente.
pub fn open() {
    unsafe {
        let open = hwnd();
        if !open.is_invalid() {
            if IsIconic(open).as_bool() {
                let _ = ShowWindow(open, SW_RESTORE);
            }
            let _ = SetForegroundWindow(open);
            return;
        }
        let Ok(module) = GetModuleHandleW(None) else { return };
        let hinst: HINSTANCE = module.into();
        let class = w!("ArcDockWinSettings");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            // Ícone do app (recurso 1, embutido pelo build.rs).
            hIcon: LoadIconW(Some(hinst), windows::core::PCWSTR(1 as *const u16)).unwrap_or_default(),
            ..Default::default()
        };
        // Falha a partir da segunda vez (classe já existe): tudo bem.
        RegisterClassW(&wc);

        // No monitor do mouse (onde está o dock), centrada na área de trabalho.
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut mi);
        let (mut dpi, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
        let s = dpi as f32 / 96.0;
        let style = WS_OVERLAPPEDWINDOW | WS_VSCROLL;
        let work = mi.rcWork;
        let right = ((WIDTH * s).round() as i32).min((work.right - work.left - (52.0 * s) as i32).max(420));
        let bottom = ((HEIGHT * s).round() as i32).min((work.bottom - work.top - (72.0 * s) as i32).max(380));
        let mut r = RECT { left: 0, top: 0, right, bottom };
        let _ = AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), dpi);
        let (ww, wh) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = ((work.left + work.right - ww) / 2, (work.top + work.bottom - wh) / 2);
        let title = HSTRING::from(tr("Configurações do WindowsOS"));
        let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), class, &title, style, x, y, ww, wh, None, None, Some(hinst), None)
        else {
            return;
        };
        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
        let Ok(text) = Text::new(scale) else {
            let _ = DestroyWindow(hwnd);
            return;
        };
        apply_theme(hwnd);
        let mut win = Win {
            hwnd,
            scale,
            text,
            title_icon: None,
            buf: None,
            page: HOME_PAGE,
            scroll: 0,
            scroll_max: 0,
            zones: Vec::new(),
            hot: None,
            pressed: None,
            drag: None,
            focus: None,
            tracking: false,
        };
        win.redraw();
        WIN.with(|w| *w.borrow_mut() = Some(win));
        HWND_OPEN.store(hwnd.0 as isize, Ordering::Relaxed);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn open_folders() {
    open_page(FOLDERS_PAGE);
}

pub(crate) fn open_study_settings() {
    open_page(GENERAL_PAGE);
}

fn open_page(page: usize) {
    open();
    with_win(|w| {
        w.page = page;
        w.scroll = 0;
        w.hot = None;
        w.focus = None;
        w.redraw();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a Windows desktop and a temporary APPDATA"]
    fn settings_pages_remain_separate_when_resized() {
        let profile = std::path::PathBuf::from(std::env::var_os("APPDATA").expect("test profile"));
        assert_eq!(profile.file_name().unwrap(), "arc-settings-test-profile");
        crate::i18n::initialize();
        open();
        let window = hwnd();
        assert!(!window.is_invalid());
        for width in [770, 1350] {
            unsafe {
                SetWindowPos(window, None, 0, 0, width, 680, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
            }
            for page in PAGE_ORDER {
                run(Act::Page(page));
                with_win(|w| {
                    w.redraw();
                    assert_eq!(w.page, page);
                    assert_eq!(w.zones.iter().take(PAGE_ORDER.len()).map(|z| match z.act {
                        Act::Page(i) => i, _ => usize::MAX,
                    }).collect::<Vec<_>>(), PAGE_ORDER);
                    if page == HOME_PAGE {
                        let mut entries = Vec::new();
                        for block in blocks(page) {
                            if let Block::Card(rows) = block {
                                for row in rows {
                                    if let Row::Button(label,_,Act::Studio(id)) = row {
                                        entries.push((label,id));
                                    }
                                }
                            }
                        }
                        assert_eq!(entries,[("Biblioteca","library"),("Modo Foco","study"),("Widgets","widgets")]);
                    }
                    if page == ISLAND_PAGE {
                        assert!(w.zones.iter().any(|z| z.act == Act::Toggle(Opt::IslandHover)));
                        assert!(!w.zones.iter().any(|z| z.act == Act::Toggle(Opt::Autostart)));
                        if width == 770 && let Some(path) = std::env::var_os("ARCDOCK_SETTINGS_PREVIEW") {
                            let buf = w.buf.as_ref().unwrap();
                            let bytes = unsafe { std::slice::from_raw_parts(buf.bits.cast::<u8>(), (buf.w * buf.h * 4) as usize) };
                            let mut snapshot = Vec::with_capacity(8 + bytes.len());
                            snapshot.extend(buf.w.to_le_bytes());
                            snapshot.extend(buf.h.to_le_bytes());
                            snapshot.extend_from_slice(bytes);
                            std::fs::write(path, snapshot).unwrap();
                        }
                    }
                }).unwrap();
            }
        }
        let hover = config::island_hover();
        run(Act::Toggle(Opt::IslandHover));
        assert_eq!(config::island_hover(), !hover);
        assert!(std::fs::read_to_string(profile.join("ArcDockWin/settings.txt")).unwrap().contains(
            if hover { "island_hover=0" } else { "island_hover=1" },
        ));
        let backup = profile.join("preferencias.json");
        config::export_preferences(&backup).unwrap();
        config::set_island_hover(hover);
        config::import_preferences(&backup).unwrap();
        assert_eq!(config::island_hover(), !hover);

        open_folders();
        assert_eq!(with_win(|w| w.page), Some(FOLDERS_PAGE));
        unsafe { DestroyWindow(window).unwrap(); }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                with_win(|w| {
                    if let Some(b) = &w.buf {
                        let _ = BitBlt(hdc, 0, 0, b.w, b.h, Some(b.memdc), 0, 0, SRCCOPY);
                    }
                });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_SIZE => {
                with_win(|w| {
                    w.hot = None;
                    w.focus = None;
                    w.redraw();
                });
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let info = &mut *(lp.0 as *mut MINMAXINFO);
                let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
                info.ptMinTrackSize.x = (590.0 * scale) as i32;
                info.ptMinTrackSize.y = (370.0 * scale) as i32;
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wp.0 >> 16) as i16) as i32;
                with_win(|w| {
                    if w.drag.is_none() {
                        w.scroll_to(w.scroll - delta * 90 / WHEEL_DELTA as i32);
                    }
                });
                LRESULT(0)
            }
            WM_VSCROLL => {
                let request = (wp.0 & 0xffff) as i32;
                with_win(|w| {
                    let page = w.buf.as_ref().map_or(360, |b| (b.h as f32 / w.scale) as i32 - 40);
                    let next = match request {
                        v if v == SB_LINEUP.0 => w.scroll - 36,
                        v if v == SB_LINEDOWN.0 => w.scroll + 36,
                        v if v == SB_PAGEUP.0 => w.scroll - page,
                        v if v == SB_PAGEDOWN.0 => w.scroll + page,
                        v if v == SB_THUMBTRACK.0 || v == SB_THUMBPOSITION.0 => (wp.0 >> 16) as u16 as i32,
                        v if v == SB_TOP.0 => 0,
                        v if v == SB_BOTTOM.0 => w.scroll_max,
                        _ => return,
                    };
                    w.scroll_to(next);
                });
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (x, slide_to) = (lp, with_win(|w| w.drag_value(w.hit(lp).0)).flatten());
                if let Some((o, v)) = slide_to {
                    slide(o, v, false);
                }
                with_win(|w| {
                    if !w.tracking {
                        w.tracking = true;
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                    }
                    let hot = w.hit(x).1;
                    if hot != w.hot || slide_to.is_some() {
                        w.hot = hot;
                        w.redraw();
                    }
                });
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                with_win(|w| {
                    w.tracking = false;
                    if w.hot.take().is_some() {
                        w.redraw();
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let slide_to = with_win(|w| {
                    w.focus = None;
                    let (x, i) = w.hit(lp);
                    SetCapture(hwnd);
                    match i.map(|i| (i, w.zones[i].act)) {
                        Some((_, Act::Slider(o, l, r))) => {
                            w.drag = Some((o, l, r));
                            w.drag_value(x)
                        }
                        Some((i, _)) => {
                            w.pressed = Some(i);
                            None
                        }
                        None => None,
                    }
                })
                .flatten();
                if let Some((o, v)) = slide_to {
                    slide(o, v, false);
                }
                with_win(|w| w.redraw());
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let done = with_win(|w| {
                    if let Some((o, _, _)) = w.drag.take() {
                        return Some((Act::Slider(o, 0.0, 0.0), true));
                    }
                    let i = w.pressed.take()?;
                    (w.hit(lp).1 == Some(i)).then(|| (w.zones[i].act, false))
                })
                .flatten();
                match done {
                    // Fim do arrasto: recarrega os ícones no tamanho novo.
                    Some((Act::Slider(o, ..), true)) => slide(o, value(o), true),
                    Some((act, _)) => run(act),
                    None => {}
                }
                with_win(|w| w.redraw());
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let act = match with_win(|w| w.key(wp.0 as u16)).flatten() {
                    Some((Act::Slider(o, ..), v)) => {
                        slide(o, v, true);
                        None
                    }
                    Some((act, _)) => {
                        run(act);
                        Some(act)
                    }
                    None => return LRESULT(0),
                };
                with_win(|w| {
                    w.redraw();
                    // A lista pode ter mudado (módulo subiu/desceu): o foco segue a mesma ação.
                    if let Some(i) = act.and_then(|a| w.zones.iter().position(|z| z.act == a))
                        && w.focus != Some(i)
                    {
                        w.focus = Some(i);
                        w.redraw();
                    }
                });
                LRESULT(0)
            }
            WM_DPICHANGED => {
                // Outro monitor (ou escala mudou): fontes na escala nova e o tamanho sugerido.
                let scale = (wp.0 & 0xffff) as f32 / 96.0;
                if let Ok(text) = Text::new(scale) {
                    with_win(|w| {
                        w.scale = scale;
                        w.text = text;
                    });
                }
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                with_win(|w| w.redraw());
                LRESULT(0)
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
                // Pode ser a troca de tema claro/escuro.
                apply_theme(hwnd);
                with_win(|w| w.redraw());
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_DESTROY => {
                HWND_OPEN.store(0, Ordering::Relaxed);
                let old = WIN.with(|w| w.try_borrow_mut().ok().and_then(|mut g| g.take()));
                drop(old);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}



pub(crate) fn choose_file(owner: HWND, save: bool) -> Option<std::path::PathBuf> {
    file_dialog(owner, save, false, false)
}

fn file_dialog(owner: HWND, save: bool, keep_link: bool, calendar: bool) -> Option<std::path::PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::{FileOpenDialog, FileSaveDialog, FOS_FORCEFILESYSTEM, FOS_NODEREFERENCELINKS, IFileDialog, SIGDN_FILESYSPATH};
    unsafe {
        let dialog: IFileDialog = CoCreateInstance(
            if save { &FileSaveDialog } else { &FileOpenDialog }, None, CLSCTX_INPROC_SERVER).ok()?;
        if save {
            dialog.SetFileName(if calendar {w!("WindowsOS-agenda.ics")} else {w!("WindowsOS-preferencias.json")}).ok()?;
            dialog.SetDefaultExtension(if calendar {w!("ics")} else {w!("json")}).ok()?;
        }
        let mut options = dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM;
        // Preserve o próprio .lnk ao fixar um perfil de navegador ou inicializador.
        if keep_link { options |= FOS_NODEREFERENCELINKS; }
        dialog.SetOptions(options).ok()?;
        dialog.Show(Some(owner)).ok()?;
        let raw = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        path.map(std::path::PathBuf::from)
    }
}

fn refresh_preferences() {
    crate::rebuild_docks();
    crate::apply_settings(true);
    let enabled = config::topbar_enabled();
    if enabled == crate::topbar::hwnd().is_invalid() {
        crate::set_topbar_enabled(enabled);
    } else if enabled {
        crate::topbar::monitors_changed();
    }
    crate::topbar::settings_changed();
    if enabled { crate::topbar::island_changed(); }
    crate::minimize::config_changed();
}

fn feedback(message: &str) {
    unsafe { MessageBoxW(Some(hwnd()), &HSTRING::from(tr(message)), w!("WindowsOS"), MB_OK); }
}

struct SettingsSearch {
    query: String,
    pages: Vec<(usize, String)>,
}

impl panel::PanelContent for SettingsSearch {
    fn width(&self) -> f32 { 390.0 }
    fn centered(&self) -> bool { true }
    fn build(&mut self) -> Vec<panel::Widget> {
        use panel::Widget;
        let mut rows = vec![Widget::Search { id: 1, placeholder: tr("Buscar nas configurações"),
            glyph: 0xE721, completion: String::new() }];
        rows.extend(self.pages.iter().filter(|(_, terms)| self.query.split_whitespace()
            .all(|word| terms.contains(word))).take(7).map(|(page, _)| Widget::Row {
                id: *page as u32 + 10, glyph: Some(PAGES[*page].1), text: tr(PAGES[*page].0),
                sub: None, selected: false,
            }));
        if rows.len() == 1 { rows.push(Widget::Text(tr("Nenhuma seção encontrada."))); }
        rows
    }

    fn event(&mut self, event: panel::Event) -> bool {
        match event {
            panel::Event::Text(1, text) => { self.query = text.to_lowercase(); true }
            panel::Event::Click(id) if id >= 10 && (id - 10) < PAGES.len() as u32 => {
                panel::close();
                run(Act::Page((id - 10) as usize));
                refresh();
                false
            }
            _ => false,
        }
    }
}

fn search() {
    let mut bounds = RECT::default();
    if unsafe { GetWindowRect(hwnd(), &mut bounds) }.is_err() { return; }
    bounds.bottom = bounds.top + 38;
    let pages = PAGE_ORDER.into_iter().map(|page| {
        let mut terms = tr(PAGES[page].0);
        for block in blocks(page) {
            if let Block::Card(rows) = block {
                for row in rows {
                    if let Row::Toggle(_, text, _) | Row::ToggleSub(_, text, _, _)
                        | Row::Slider(_, text, ..) | Row::Button(text, ..) | Row::Info(text, _) = row {
                        terms.push(' ');
                        terms.push_str(&tr(text));
                    }
                }
            }
        }
        (page, terms.to_lowercase())
    }).collect();
    panel::toggle("settings-search", bounds, || Box::new(SettingsSearch { query: String::new(), pages }));
}

fn obs_settings() {
    struct Connection {
        port: String,
        password: String,
        invalid_port: bool,
    }

    impl panel::PanelContent for Connection {
        fn width(&self) -> f32 { 410.0 }
        fn field_value(&self, id: u32) -> Option<&str> {
            (id == 1).then_some(self.port.as_str())
        }
        fn build(&mut self) -> Vec<panel::Widget> {
            use panel::Widget;
            let mut rows = vec![
                Widget::Title("Gravação do OBS".into()),
                Widget::Text("No OBS, abra Ferramentas → Configurações do servidor WebSocket. Informe a porta e a senha. A senha vale para esta sessão do WindowsOS.".into()),
                Widget::Label(crate::obs::label().into()),
                Widget::Field { id: 1, placeholder: "Porta do OBS".into(), password: false },
                Widget::Field { id: 2, placeholder: "Senha do servidor WebSocket".into(), password: true },
                Widget::Button { id: 3, text: "Conectar".into(), primary: true },
            ];
            if crate::obs::connected() {
                rows.push(Widget::Button { id: 4, text: "Desconectar".into(), primary: false });
            }
            if self.invalid_port {
                rows.push(Widget::Text("Informe uma porta de 1 a 65535.".into()));
            }
            rows
        }
        fn event(&mut self, event: panel::Event) -> bool {
            match event {
                panel::Event::Text(1, value) => { self.port = value.into(); return false; }
                panel::Event::Text(2, value) => { self.password = value.into(); return false; }
                panel::Event::Click(3) | panel::Event::Submit(1 | 2, _) => {
                    if let Ok(port @ 1..=65535) = self.port.trim().parse::<u16>() {
                        crate::obs::connect(port, self.password.clone());
                        self.invalid_port = false;
                    } else {
                        self.invalid_port = true;
                    }
                }
                panel::Event::Click(4) => crate::obs::disconnect(),
                _ => return false,
            }
            true
        }
        fn notify(&mut self, msg: u32, _: usize) -> bool {
            msg == crate::island_alerts::WM_NOTICE
        }
    }

    let mut bounds = RECT::default();
    if unsafe { GetWindowRect(hwnd(), &mut bounds) }.is_ok() {
        bounds.bottom = bounds.top + 38;
        panel::toggle("obs-recording", bounds, || Box::new(Connection {
            port: "4455".into(), password: String::new(), invalid_port: false,
        }));
    }
}

fn app_notices_settings() {
    struct Notifications;

    impl panel::PanelContent for Notifications {
        fn width(&self) -> f32 { 390.0 }
        fn build(&mut self) -> Vec<panel::Widget> {
            use panel::Widget;
            let mut rows = vec![
                Widget::Title("Notificações de aplicativos".into()),
                Widget::Text("A ilha mostra o nome do aplicativo. Você pode permitir uma prévia da mensagem ao passar o mouse.".into()),
                Widget::Label(crate::app_notices::label().into()),
            ];
            if !crate::app_notices::asking() {
                rows.push(Widget::Button { id: 1, text: "Solicitar autorização".into(), primary: true });
            }
            if config::island_app_notices() {
                rows.push(Widget::Toggle { id: 3, text: "Mostrar prévia ao passar o mouse".into(),
                    on: config::island_app_preview(), icon: None });
                rows.push(Widget::Button { id: 2, text: "Desativar leitura".into(), primary: false });
            }
            rows
        }
        fn event(&mut self, event: panel::Event) -> bool {
            match event {
                panel::Event::Click(1) => crate::app_notices::request(),
                panel::Event::Click(2) => crate::app_notices::disable(),
                panel::Event::Toggle(3, on) => {
                    config::set_island_app_preview(on);
                    if !on { crate::island_alerts::remove_app_notices(); }
                }

                _ => return false,
            }
            true
        }
        fn notify(&mut self, msg: u32, _: usize) -> bool {
            msg == crate::island_alerts::WM_NOTICE
        }
    }

    let mut bounds = RECT::default();
    if unsafe { GetWindowRect(hwnd(), &mut bounds) }.is_ok() {
        bounds.bottom = bounds.top + 38;
        panel::toggle("app-notices", bounds, || Box::new(Notifications));
    }
}

fn game_monitor_picker() {
    struct Picker(Vec<(String, String)>);

    impl panel::PanelContent for Picker {
        fn width(&self) -> f32 { 370.0 }
        fn build(&mut self) -> Vec<panel::Widget> {
            use panel::Widget;
            let selected = config::game_island_monitor();
            let mut rows = vec![
                Widget::Title("Monitor da ilha durante jogos".into()),
                Widget::Row { id: 1, glyph: Some(0xE7F4), text: "Automático".into(), sub: None, selected: selected.is_none() },
            ];
            for (i, (name, label)) in self.0.iter().enumerate() {
                rows.push(Widget::Row { id: 2 + i as u32, glyph: Some(0xE7F4), text: label.clone(),
                    sub: None, selected: selected.as_ref() == Some(name) });
            }
            if !config::bar_all_monitors() {
                rows.push(Widget::Text("Ative a barra superior em todos os monitores para escolher uma tela secundária.".into()));
            }
            rows.push(Widget::Text("A ilha fica oculta na tela do jogo e quando a suspensão estiver ativa em todos os monitores.".into()));
            rows
        }
        fn event(&mut self, event: panel::Event) -> bool {
            let panel::Event::Click(id) = event else { return false };
            let selected = if id == 1 { None }
                else if let Some((name, _)) = id.checked_sub(2).and_then(|n| self.0.get(n as usize)) { Some(name.as_str()) }
                else { return false };
            config::set_game_island_monitor(selected);
            crate::game::update_island_monitor();
            crate::topbar::game_mode_changed();
            true
        }
    }

    let mut bounds = RECT::default();
    if unsafe { GetWindowRect(hwnd(), &mut bounds) }.is_ok() {
        bounds.bottom = bounds.top + 38;
        let displays = crate::game::displays().into_iter().map(|(_, name, label)| (name, label)).collect();
        panel::toggle("game-monitor", bounds, || Box::new(Picker(displays)));
    }
}

fn features_preview() {
    use panel::{Event, PanelContent, Widget};

    use crate::island_art::ALL;
    struct Preview { selected: usize }
    impl PanelContent for Preview {
        fn width(&self) -> f32 { 416.0 }
        fn build(&mut self) -> Vec<Widget> {
            let art = ALL[self.selected];
            let mut out = vec![
                Widget::Heading { text: format!("{} de 14 · {}", self.selected + 1, art.sample().0),
                    buttons: vec![(0xE76B, 101), (0xE76C, 102)] },
                Widget::IslandSample(art.panel_preview()),
                Widget::Button { id: 100, text: "Simular na ilha".into(), primary: true },
            ];
            let first = self.selected / 7 * 7;
            for (i, item) in ALL.iter().enumerate().skip(first).take(7) {
                let (label, _, glyph) = item.sample();
                out.push(Widget::Row { id: i as u32 + 1, glyph: Some(glyph),
                    text: format!("{:02}  {label}", i+1), sub: None, selected: i == self.selected });
            }
            out.push(Widget::Button { id: 103, text: if first == 0 { "Ver estados 8 a 14" } else { "Ver estados 1 a 7" }.into(), primary: false });
            out
        }
        fn event(&mut self, event: Event) -> bool {
            self.selected = match event {
                Event::Click(100) => {
                    let art = ALL[self.selected];
                    let (label, value, _) = art.sample();
                    crate::island_alerts::show(crate::island_alerts::Kind::Example(art), format!("Prévia · {label}"), value);
                    return false;
                }
                Event::Click(101) => (self.selected + ALL.len() - 1) % ALL.len(),
                Event::Click(102) => (self.selected + 1) % ALL.len(),
                Event::Click(103) => if self.selected < 7 { 7 } else { 0 },
                Event::Click(id @ 1..=14) => id as usize - 1,
                _ => return false,
            };
            true
        }
    }

    let mut bounds = RECT::default();
    if unsafe { GetWindowRect(hwnd(), &mut bounds) }.is_ok() {
        bounds.bottom = bounds.top + 38;
        panel::toggle("feature-preview", bounds, || Box::new(Preview { selected: 0 }));
    }
}
