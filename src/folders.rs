//! Atalhos de pastas da barra do topo e seletor nativo de diretórios.

use std::path::Path;
use std::sync::OnceLock;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_RETURN, VK_UP};
use windows::Win32::UI::Shell::{
    FOLDERID_Documents, FOLDERID_Downloads, FileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS,
    IFileOpenDialog, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SIGDN_FILESYSPATH, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

use crate::i18n::tr;
use crate::panel::{self, Event, Item, PanelContent, Widget};

const FOLDER: u16 = 0xE8B7;
const MANAGE: u32 = u32::MAX;
const BACK: u32 = MANAGE - 1;
const VISIBLE: usize = 7;
const LIMIT: usize = 64;

fn defaults() -> &'static [(String, &'static str)] {
    static DEFAULTS: OnceLock<Vec<(String, &'static str)>> = OnceLock::new();
    DEFAULTS.get_or_init(|| {
        [(FOLDERID_Documents, "Documentos"), (FOLDERID_Downloads, "Downloads")]
            .into_iter()
            .filter_map(|(id, label)| unsafe {
                let p = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?;
                let path = p.to_string().ok();
                CoTaskMemFree(Some(p.0.cast()));
                path.map(|p| (p, label))
            })
            .collect()
    })
}

fn valid(path: &str) -> bool {
    Path::new(path).is_absolute() && !path.contains(['\0', '"'])
}

pub fn paths() -> Vec<String> {
    crate::config::shortcut_folders()
        .map(|paths| paths.into_iter().filter(|p| valid(p)).take(LIMIT).collect())
        .unwrap_or_else(|| defaults().iter().map(|(p, _)| p.clone()).collect())
}

pub fn label(path: &str) -> String {
    if let Some((_, label)) = defaults().iter().find(|(p, _)| p == path) {
        return tr(label);
    }
    Path::new(path).file_name().and_then(|p| p.to_str()).unwrap_or(path).to_owned()
}

pub fn add(hwnd: HWND) {
    let mut paths = paths();
    if paths.len() >= LIMIT {
        return;
    }
    if let Some(path) = choose_folder(hwnd, "Adicionar pasta")
        && valid(&path)
        && !paths.iter().any(|p| p.eq_ignore_ascii_case(&path))
    {
        paths.push(path);
        crate::config::set_shortcut_folders(&paths);
    }
}

pub(crate) fn choose_folder(hwnd: HWND, title: &str) -> Option<String> {
    (|| -> windows::core::Result<String> {
        unsafe {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            let title = HSTRING::from(tr(title));
            dialog.SetTitle(&title)?;
            dialog.Show(Some(hwnd))?;
            let p = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = p.to_string();
            CoTaskMemFree(Some(p.0.cast()));
            Ok(path?)
        }
    })().ok()
}

pub fn edit(i: usize, direction: Option<isize>) {
    let mut paths = paths();
    if i >= paths.len() {
        return;
    }
    if let Some(direction) = direction {
        let Some(j) = i.checked_add_signed(direction).filter(|&j| j < paths.len()) else { return };
        paths.swap(i, j);
    } else {
        paths.remove(i);
    }
    crate::config::set_shortcut_folders(&paths);
}

pub struct FoldersPanel {
    paths: Vec<String>,
    selected: usize,
    unavailable: bool,
    from_dock: bool,
    pile: Option<crate::stacks::Pile>,
}

impl FoldersPanel {
    pub fn new() -> Self {
        Self { paths: paths(), selected: 0, unavailable: false, from_dock: false, pile: None }
    }

    pub(crate) fn from_dock() -> Self {
        Self { from_dock: true, ..Self::new() }
    }

    fn open(&mut self, i: usize) -> bool {
        let Some(path) = self.paths.get(i) else { return false };
        if self.from_dock {
            if Path::new(path).is_dir() {
                let scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
                self.pile = Some(crate::stacks::Pile::new(path.into(), label(path), scale));
                self.unavailable = false;
            } else {
                self.unavailable = true;
            }
            return true;
        }
        // A ação explore é própria de pastas. Verifica o destino, que pode ter sido movido.
        let ok = Path::new(path).is_dir() && unsafe {
            ShellExecuteW(None, w!("explore"), &HSTRING::from(path), None, None, SW_SHOWNORMAL).0 as isize > 32
        };
        if ok {
            panel::close();
            false
        } else {
            self.unavailable = true;
            true
        }
    }
}

impl PanelContent for FoldersPanel {
    fn accepts_files(&self) -> bool { self.from_dock }
    fn drag_file(&self, id: u32) -> Option<std::path::PathBuf> { self.pile.as_ref()?.drag_file(id) }
    fn above(&self) -> bool { self.from_dock }
    fn centered(&self) -> bool { self.from_dock }

    fn build(&mut self) -> Vec<Widget> {
        if let Some(pile) = &mut self.pile {
            let mut rows = vec![Widget::Row { id: BACK, glyph: Some(panel::glyph::CHEVRON_LEFT), text: tr("Pastas"), sub: None, selected: false }];
            rows.extend(pile.build());
            return rows;
        }
        let mut widgets = vec![Widget::Title(tr("Pastas"))];
        let len = self.paths.len();
        if len == 0 {
            widgets.push(Widget::Text(tr("Adicione pastas nas Configurações.")));
        } else {
            let rows = len.min(VISIBLE);
            let start = self.selected.saturating_sub(rows - 1).min(len - rows);
            let items = self.paths.iter().enumerate().skip(start).take(rows).map(|(i, path)| Item {
                id: i as u32,
                icon: None,
                glyph: FOLDER,
                text: label(path),
                hint: String::new(),
                button: None,
            }).collect();
            widgets.push(Widget::List {
                items, rows, selected: Some(self.selected - start),
                scroll: (len > rows).then_some((start as f32 / len as f32, rows as f32 / len as f32)),
                big: false,
            });
        }
        if self.unavailable {
            widgets.push(Widget::Text(tr("Não foi possível abrir a pasta.")));
        }
        widgets.push(Widget::Row {
            id: MANAGE, glyph: Some(panel::glyph::SETTINGS), text: tr("Gerenciar pastas"), sub: None, selected: false,
        });
        widgets
    }

    fn event(&mut self, event: Event) -> bool {
        if let Some(pile) = &mut self.pile {
            if matches!(event, Event::Click(BACK)) {
                self.pile = None;
                return true;
            }
            return pile.event(event);
        }
        match event {
            Event::Click(MANAGE) => {
                panel::close();
                crate::settings::open_folders();
                false
            }
            Event::Click(i) => self.open(i as usize),
            Event::Key(key) if key == VK_RETURN.0 => self.open(self.selected),
            Event::Key(key) if key == VK_DOWN.0 && self.selected + 1 < self.paths.len() => {
                self.selected += 1;
                true
            }
            Event::Key(key) if key == VK_UP.0 && self.selected > 0 => {
                self.selected -= 1;
                true
            }
            _ => false,
        }
    }
}
