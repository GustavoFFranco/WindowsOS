//! Central de Controle (botão de controles da topbar), no estilo do macOS: cartões de Wi‑Fi,
//! Bluetooth, Modo Escuro e energia, mídia tocando agora e sliders de brilho e som. Os
//! painéis de cada item (wifi, bluetooth, volume, power) vivem aqui dentro: o círculo
//! liga/desliga por eles e, ao abrir um, o painel mostra o conteúdo dele com uma linha de
//! voltar no topo.

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_APP, WM_SETTINGCHANGE,
};
use windows::core::w;

use crate::bluetooth::BluetoothPanel;
use crate::brightness;
use crate::media::{self, Action};
use crate::panel::{Card, Event, PanelContent, Tile, Widget, glyph};
use crate::power::PowerPanel;
use crate::status::{self, Net};
use crate::volume::VolumePanel;
use crate::wallpaper::WallpaperPanel;
use crate::wifi::WifiPanel;

/// Repassada pela topbar a cada STATS_MS (via `panel::notify`): relê bateria e mídia.
pub const TICK: u32 = WM_APP + 60;
/// Postada por media/brightness ao terminar uma leitura em segundo plano.
pub const WM_UPDATE: u32 = WM_APP + 61;
/// Glifo do botão na topbar.
pub const GLYPH: u16 = 0xE9E9;

/// Ids da central bem acima dos usados pelos painéis de dentro (o slider do volume passa direto).
const BASE: u32 = 50_000;
const BACK: u32 = BASE;
const WIFI: u32 = BASE + 1;
const WIFI_OPEN: u32 = BASE + 2;
const BT: u32 = BASE + 3;
const BT_OPEN: u32 = BASE + 4;
const POWER: u32 = BASE + 5;
const SOUND: u32 = BASE + 6;
const DARK: u32 = BASE + 7;
const BRIGHT: u32 = BASE + 8;
const PREV: u32 = BASE + 9;
const PLAY: u32 = BASE + 10;
const NEXT: u32 = BASE + 11;
const WALL: u32 = BASE + 12;
const WALL_OPEN: u32 = BASE + 13;
const EDIT: u32 = BASE + 20;
const SHORTCUTS: u32 = BASE + 21;
const EXTRA: u32 = BASE + 100;
const MOVE_UP: u32 = BASE + 200;
const SHOW_DESKTOP: u32 = BASE + 300;

fn shortcut_order() -> Vec<usize> {
    let path = extra_path().with_file_name("control-order.json");
    let read = std::fs::read_to_string(path).ok()
        .and_then(|s| serde_json::from_str::<Vec<usize>>(&s).ok()).unwrap_or_default();
    let mut order = Vec::new();
    for i in read.into_iter().chain(0..OPTIONS.len()) {
        if i < OPTIONS.len() && !order.contains(&i) { order.push(i); }
    }
    order
}

fn save_order(order: &[usize]) {
    let path = extra_path().with_file_name("control-order.json");
    if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
    if let Ok(bytes) = serde_json::to_vec(order) { let _ = std::fs::write(path, bytes); }
}
const OPTIONS: [(&str, &str, u16); 8] = [
    ("Notificações", "ms-settings:notifications", 0xEA8F),
    ("Não incomodar", "ms-settings:quiethours", 0xE708),
    ("Tela", "ms-settings:display", 0xE7F4),
    ("Rede e internet", "ms-settings:network", 0xE701),
    ("Armazenamento", "ms-settings:storagesense", 0xEDA2),
    ("Aplicativos", "ms-settings:appsfeatures", 0xE71D),
    ("Acessibilidade", "ms-settings:easeofaccess", 0xE776),
    ("Configurações", "ms-settings:", 0xE713),
];

fn extra_path() -> std::path::PathBuf { crate::apps::config_path().with_file_name("control-center.txt") }
fn load_extras() -> u16 {
    std::fs::read_to_string(extra_path()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(3)
}
fn save_extras(value: u16) {
    let path = extra_path();
    if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
    let _ = std::fs::write(path, value.to_string());
}
const GLYPH_WALL: u16 = 0xE771;

const GLYPH_POWER: u16 = 0xE7E8;
const GLYPH_DARK: u16 = 0xE793;
const ETHERNET: u16 = 0xE839;
const NO_NET: u16 = 0xF384;
const VOLUME_HIGH: u16 = 0xE995;
const BRIGHT_LOW: u16 = 0xEC8A;
const BRIGHT_HIGH: u16 = 0xE706;

#[derive(Clone, Copy, PartialEq)]
enum View {
    Main,
    Edit,
    Shortcuts,
    Wifi,
    Bluetooth,
    Sound,
    Power,
    Wallpaper,
}

pub struct ControlCenter {
    view: View,
    extras: u16,
    order: Vec<usize>,
    shortcut_failed: bool,
    wifi: WifiPanel,
    bt: BluetoothPanel,
    volume: VolumePanel,
    power: PowerPanel,
    /// Criado ao abrir (as miniaturas usam a placa de vídeo).
    wallpaper: Option<WallpaperPanel>,
    /// Rede cabeada (só quando não há Wi‑Fi).
    wired: Net,
}


/// Liga/desliga o tema escuro do Windows e dos apps e avisa todas as janelas.
fn set_dark(dark: bool) {
    let v: u32 = (!dark).into();
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
        unsafe {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(&v as *const u32 as _), 4);
        }
    }
    // Em outra thread: um app travado não segura a interface.
    std::thread::spawn(|| unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    });
}

impl ControlCenter {
    pub fn new() -> Self {
        let wifi = WifiPanel::new();
        // Rota da internet agora: com placa de Wi‑Fi também, para mostrar o cabo quando o
        // Wi‑Fi não está conectado.
        let wired = status::network(&status::Wlan::open());
        media::refresh(None);
        brightness::refresh();
        // Miniaturas dos planos de fundo prontas antes de alguém abrir a galeria.
        crate::wallpaper::prewarm();
        Self {
            view: View::Main,
            extras: load_extras(),
            order: shortcut_order(),
            shortcut_failed: false,
            wifi,
            bt: BluetoothPanel::new(),
            volume: VolumePanel::new(),
            power: PowerPanel { battery: false },
            wallpaper: None,
            wired,
        }
    }

    fn sub(&mut self) -> &mut dyn PanelContent {
        match self.view {
            View::Wifi => &mut self.wifi,
            View::Bluetooth => &mut self.bt,
            View::Power => &mut self.power,
            View::Wallpaper => self.wallpaper.get_or_insert_with(WallpaperPanel::new),
            View::Main | View::Edit | View::Shortcuts | View::Sound => &mut self.volume,
        }
    }

    fn main(&mut self) -> Vec<Widget> {
        let (has_wifi, radio, ssid) = self.wifi.summary();
        let on_cable = self.wired == Net::Ethernet;
        // Wi‑Fi sem rede e internet pelo cabo: o cartão mostra o cabo (o clique abre a lista
        // de redes, onde o Wi‑Fi continua controlável).
        let wifi = if has_wifi && (ssid.is_some() || !on_cable) {
            let sub = match (radio, ssid) {
                (Some(false), _) => "Desligado".into(),
                (_, Some(name)) => name,
                _ => "Não conectado".into(),
            };
            // Sem como alternar o rádio: o círculo também abre a lista.
            let toggle = if radio.is_some() { WIFI } else { WIFI_OPEN };
            Tile { glyph: glyph::WIFI, title: "Wi‑Fi".into(), sub, on: radio != Some(false), toggle, open: WIFI_OPEN }
        } else {
            let (g, sub) = match self.wired {
                Net::None => (NO_NET, "Sem conexão"),
                Net::Other => (0xE774, "Conectado"),
                _ => (ETHERNET, "Ethernet"),
            };
            Tile { glyph: g, title: "Rede".into(), sub: sub.into(), on: self.wired != Net::None, toggle: WIFI_OPEN, open: WIFI_OPEN }
        };
        // Ordem pensada para a grade: com mídia, ela ocupa a coluna da direita ao lado de
        // Wi‑Fi e Bluetooth.
        let mut cards = vec![Card::Tile(wifi)];
        if let Some(m) = media::current() {
            let cover = m.cover;
            let play = if m.playing { 0xE769 } else { 0xE768 };
            let enabled = |i: usize, id| if m.transport[i] { id } else { 0 };
            cards.push(Card::Media {
                cover,
                title: m.title,
                artist: m.artist,
                buttons: [(0xE892, enabled(0, PREV)), (play, enabled(1, PLAY)), (0xE893, enabled(2, NEXT))],
            });
        }
        let (bt_on, device) = self.bt.summary();
        if let Some(on) = bt_on {
            let sub = match device {
                Some(d) if on => d,
                _ => if on { "Ligado" } else { "Desligado" }.into(),
            };
            cards.push(Card::Tile(Tile { glyph: glyph::BLUETOOTH, title: "Bluetooth".into(), sub, on, toggle: BT, open: BT_OPEN }));
        } else {
            cards.push(Card::Tile(Tile { glyph: glyph::BLUETOOTH, title: "Bluetooth".into(),
                sub: "Rádio indisponível".into(), on: false, toggle: BT_OPEN, open: BT_OPEN }));
        }
        let dark = !crate::light_theme();
        let sub = if dark { "Ligado" } else { "Desligado" };
        cards.push(Card::Tile(Tile { glyph: GLYPH_DARK, title: "Modo Escuro".into(), sub: sub.into(), on: dark, toggle: DARK, open: DARK }));
        let (g, sub) = match status::battery() {
            Some(b) => (status::battery_glyph(&b), format!("Bateria {}%", b.percent)),
            None => (GLYPH_POWER, "Desligar, reiniciar…".into()),
        };
        cards.push(Card::Tile(Tile { glyph: g, title: "Energia".into(), sub, on: false, toggle: POWER, open: POWER }));

        if let Some(v) = brightness::level() {
            cards.push(Card::Slider { id: BRIGHT, title: "Tela".into(), value: v, left: (BRIGHT_LOW, None), right: BRIGHT_HIGH, button: None });
        }
        // Volume: o slider do painel de som, com os ids dele (o evento volta para ele).
        if let Some(Widget::Slider { id, button: Some((g, mute)), value, .. }) =
            self.volume.build().into_iter().find(|w| matches!(w, Widget::Slider { .. }))
        {
            cards.push(Card::Slider {
                id,
                title: "Som".into(),
                value,
                left: (g, Some(mute)),
                right: VOLUME_HIGH,
                button: Some((glyph::CHEVRON_RIGHT, SOUND)),
            });
        }
        let wall = crate::wallpaper::current_name();
        cards.push(Card::WideTile(Tile {
            glyph: GLYPH_WALL,
            title: "Plano de fundo".into(),
            sub: wall.unwrap_or("Desligado").into(),
            on: wall.is_some(),
            toggle: WALL,
            open: WALL_OPEN,
        }));
        vec![Widget::Cards(cards), Widget::Button { id: SHORTCUTS, text: "Funções do sistema".into(), primary: false }]

    }
}

impl PanelContent for ControlCenter {
    fn width(&self) -> f32 {
        // Larga o bastante para "Modo Escuro" caber inteiro no bloco.
        360.0
    }

    fn padded(&self) -> bool {
        self.view != View::Main
    }

    fn liquid(&self) -> bool {
        true
    }

    fn build(&mut self) -> Vec<Widget> {
        if self.view == View::Main {
            return self.main();
        }
        if self.view == View::Shortcuts {
            let mut out = vec![Widget::Row { id: BACK, glyph: Some(glyph::CHEVRON_LEFT), text: "Central de Controle".into(), sub: None, selected: false }, Widget::Heading { text: "Funções do sistema".into(), buttons: vec![(0xE70F, EDIT)] }];
            out.push(Widget::Row { id: SHOW_DESKTOP, glyph: Some(0xE7F4), text: "Mostrar área de trabalho".into(), sub: None, selected: false });
            if self.shortcut_failed { out.push(Widget::Text("Recurso indisponível nesta instalação do Windows.".into())); }
            let items = self.order.iter().enumerate().filter_map(|(position, &i)| {
                if self.extras & (1 << i) == 0 { return None; }
                let (title, _, icon) = OPTIONS[i];
                let has_previous = self.order[..position].iter().any(|&prev| self.extras & (1 << prev) != 0);
                Some(crate::panel::Item { id: EXTRA + i as u32, icon: None, glyph: icon,
                    text: title.into(), hint: "Abrir no Windows".into(),
                    button: has_previous.then(|| (0xE70E, "Mover para cima".into(), MOVE_UP + i as u32)),
                })
            }).collect::<Vec<_>>();
            if !items.is_empty() {
                out.push(Widget::List { rows: items.len(), items, selected: None, scroll: None, big: false });
            }
            out.push(Widget::Button { id: EDIT, text: "Editar funções".into(), primary: false });
            return out;
        }
        if self.view == View::Edit {
            let mut out = vec![Widget::Row { id: BACK, glyph: Some(glyph::CHEVRON_LEFT), text: "Central de Controle".into(), sub: None, selected: false }, Widget::Title("Editar controles".into()), Widget::Text("Escolha os atalhos do Windows que aparecem na central.".into())];
            for &i in &self.order {
                out.push(Widget::Toggle { id: EXTRA + i as u32, text: OPTIONS[i].0.into(), on: self.extras & (1 << i) != 0, icon: None });
            }
            return out;
        }
        let mut out = vec![Widget::Row {
            id: BACK,
            glyph: Some(glyph::CHEVRON_LEFT),
            text: "Central de Controle".into(),
            sub: None,
            selected: false,
        }];
        out.extend(self.sub().build());
        out
    }

    fn event(&mut self, ev: Event) -> bool {
        let view = match ev {
            Event::Click(BACK) => if self.view == View::Edit { View::Shortcuts } else { View::Main },
            Event::Click(SHORTCUTS) => {
                self.shortcut_failed = false;
                View::Shortcuts
            }
            Event::Click(SHOW_DESKTOP) if self.view == View::Shortcuts => {
                crate::panel::close();
                crate::apps::show_desktop();
                return false;
            }
            Event::Click(id) if self.view == View::Shortcuts && (MOVE_UP..MOVE_UP + OPTIONS.len() as u32).contains(&id) => {
                let i = (id - MOVE_UP) as usize;
                if let Some(position) = self.order.iter().position(|&item| item == i)
                    && let Some(previous) = self.order[..position].iter().rposition(|&item| self.extras & (1 << item) != 0)
                {
                    self.order.swap(position, previous);
                    save_order(&self.order);
                }
                return true;
            }
            Event::Click(EDIT) => View::Edit,
            Event::Toggle(id, on) if self.view == View::Edit && (EXTRA..EXTRA + OPTIONS.len() as u32).contains(&id) => {
                let bit = 1 << (id - EXTRA);
                if on { self.extras |= bit; } else { self.extras &= !bit; }
                save_extras(self.extras);
                return true;
            }
            Event::Click(id) if self.view == View::Shortcuts && (EXTRA..EXTRA + OPTIONS.len() as u32).contains(&id) => {
                use windows::Win32::UI::Shell::ShellExecuteW;
                use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
                let target = windows::core::HSTRING::from(OPTIONS[(id - EXTRA) as usize].1);
                self.shortcut_failed = unsafe { ShellExecuteW(None, w!("open"), &target, None, None, SW_SHOWNORMAL).0 as isize <= 32 };
                return self.shortcut_failed;
            }
            Event::Click(WIFI_OPEN) => View::Wifi,
            Event::Click(BT_OPEN) => View::Bluetooth,
            Event::Click(SOUND) => View::Sound,
            Event::Click(POWER) => View::Power,
            Event::Click(WALL_OPEN) => View::Wallpaper,
            Event::Click(WALL) => {
                crate::wallpaper::toggle();
                return true;
            }
            Event::Click(WIFI) => {
                let on = self.wifi.summary().1 == Some(true);
                return self.wifi.set_radio(!on);
            }
            Event::Click(BT) => {
                let on = self.bt.summary().0 == Some(true);
                return self.bt.set_on(!on);
            }
            Event::Click(DARK) => {
                set_dark(crate::light_theme());
                return true;
            }
            Event::Slide(BRIGHT, v) => {
                brightness::set(v);
                return true;
            }
            Event::Click(id @ (PREV | PLAY | NEXT)) => {
                let a = match id {
                    PREV => Action::Previous,
                    PLAY => Action::PlayPause,
                    _ => Action::Next,
                };
                media::refresh(Some(a));
                return false;
            }
            // Resto: do painel aberto (no principal, só o slider do volume).
            ev => return self.sub().event(ev),
        };
        self.view = view;
        true
    }

    fn notify(&mut self, msg: u32, wparam: usize) -> bool {
        match msg {
            TICK => {
                media::refresh(None);
                return self.view == View::Main;
            }
            WM_UPDATE => return self.view == View::Main,
            _ => {}
        }
        // Todos ouvem: os blocos da tela principal mostram o estado deles.
        let a = self.wifi.notify(msg, wparam);
        let b = self.bt.notify(msg, wparam);
        let c = self.volume.notify(msg, wparam);
        a || b || c
    }
}
