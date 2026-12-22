use std::cell::RefCell;
use std::path::PathBuf;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_YESNO, MessageBoxW};
use windows::core::w;

use crate::{apps, panel, reload_pins};
use panel::{Event, Item, PanelContent, Widget};

const PREFIX: &str = "::group:";
const GROUP: u32 = 100;
const MEMBER: u32 = 500;
const CANDIDATE: u32 = 1000;
const CREATE: u32 = 1;
const RENAME: u32 = 2;
const MANAGE: u32 = 3;
const BACK: u32 = 4;
const DELETE: u32 = 5;
const VISIBLE: usize = 6;
const LIMIT: usize = 32;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Group {
    id: u32,
    name: String,
    items: Vec<String>,
}

thread_local! {
    static GROUPS: RefCell<Vec<Group>> = RefCell::new(load_groups());
    static VISIBLE_GROUPS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

fn load_groups() -> Vec<Group> {
    let mut groups: Vec<Group> = crate::profile_data::read_data("dock-groups.json");
    for item in groups.iter_mut().flat_map(|g| &mut g.items) {
        if let Some(updated) = crate::pins::resolve(item) { *item = updated; }
    }
    groups
}

pub(crate) fn set_visible(groups: impl Iterator<Item = u32>) {
    VISIBLE_GROUPS.replace(groups.collect());
}

pub(crate) fn id(source: &str) -> Option<u32> {
    source.strip_prefix(PREFIX)?.parse().ok()
}

pub(crate) fn name(id: u32) -> Option<String> {
    GROUPS.with_borrow(|groups| groups.iter().find(|group| group.id == id).map(|group| group.name.clone()))
}

pub(crate) fn contains(source: &str) -> bool {
    // Um grupo removido por arraste não pode esconder os aplicativos de dentro.
    VISIBLE_GROUPS.with_borrow(|visible| GROUPS.with_borrow(|groups| groups.iter().any(|group|
        visible.contains(&group.id) && group.items.iter().any(|item| item.eq_ignore_ascii_case(source)
            || apps::source_key(item) == apps::source_key(source))
    )))
}

fn change(apply: impl FnOnce(&mut Vec<Group>)) -> bool {
    GROUPS.with_borrow_mut(|groups| {
        let mut next = groups.clone();
        apply(&mut next);
        if crate::profile_data::write_data("dock-groups.json", &next).is_err() { return false; }
        *groups = next;
        true
    })
}

pub(crate) fn add_items(group: u32, files: &[PathBuf]) {
    let candidates: Vec<_> = files.iter().filter_map(|p| apps::dropped_source(p)).collect();
    change(|groups| {
        let taken: Vec<_> = groups.iter().flat_map(|g| g.items.iter().map(|s| s.to_lowercase())).collect();
        if let Some(group) = groups.iter_mut().find(|g| g.id == group) {
            for item in candidates {
                if group.items.len() < 128 && !taken.contains(&item.to_lowercase())
                    && !group.items.iter().any(|s| s.eq_ignore_ascii_case(&item))
                {
                    group.items.push(item);
                }
            }
        }
    });
}

pub(crate) fn open(group: Option<u32>, anchor: POINT) {
    show(group, false, anchor);
}

pub(crate) fn edit(group: u32, anchor: POINT) {
    show(Some(group), true, anchor);
}

fn show(group: Option<u32>, edit: bool, p: POINT) {
    let item = RECT { left: p.x, right: p.x, top: p.y, bottom: p.y };
    if edit && panel::is_open("dock-groups") { panel::close(); }
    panel::toggle("dock-groups", item, || Box::new(Panel { group, edit, page: 0, message: None }));
}

struct Panel {
    group: Option<u32>,
    edit: bool,
    page: usize,
    message: Option<&'static str>,
}

impl Panel {
    fn group(&self) -> Option<Group> {
        GROUPS.with_borrow(|groups| groups.iter().find(|g| Some(g.id) == self.group).cloned())
    }

    fn candidates(&self, group: &Group) -> Vec<String> {
        let mut apps = group.items.clone();
        apps.extend(apps::group_sources().into_iter().filter(|s| !contains(s)));
        apps
    }

    fn change(&mut self, f: impl FnOnce(&mut Vec<Group>)) -> bool {
        self.message = if change(f) { reload_pins(); None } else { Some("Não foi possível salvar o grupo.") };
        true
    }
}

impl PanelContent for Panel {
    fn width(&self) -> f32 { 345.0 }
    fn above(&self) -> bool { true }
    fn centered(&self) -> bool { true }
    fn accepts_files(&self) -> bool { true }

    fn build(&mut self) -> Vec<Widget> {
        let group = self.group();
        let label = group.as_ref().map_or_else(|| "Grupos do Dock".into(), |g| g.name.clone());
        let mut rows = vec![Widget::Heading {
            text: label,
            buttons: if group.is_some() {
                vec![(panel::glyph::CHEVRON_LEFT, BACK), (0xE713, MANAGE)]
            } else { vec![] },
        }];
        if let Some(g) = group {
            if self.edit {
                rows.push(Widget::Field { id: RENAME, placeholder: "Novo nome do grupo".into(), password: false });
                rows.push(Widget::Text("Marque os aplicativos que quer agrupar ou solte atalhos neste painel.".into()));
                let items = self.candidates(&g);
                self.page = self.page.min(items.len().saturating_sub(VISIBLE));
                rows.extend(items.iter().enumerate().skip(self.page).take(VISIBLE).map(|(i, source)| Widget::Toggle {
                    id: CANDIDATE + i as u32, text: apps::display_name(source),
                    on: g.items.contains(source), icon: None,
                }));
                rows.push(Widget::Button { id: DELETE, text: "Desfazer grupo".into(), primary: false });
            } else if g.items.is_empty() {
                rows.push(Widget::Text("Solte um aplicativo, atalho ou pasta aqui.".into()));
            } else {
                self.page = self.page.min(g.items.len().saturating_sub(VISIBLE));
                let items: Vec<_> = g.items.iter().enumerate().skip(self.page).take(VISIBLE).map(|(i, source)| Item {
                    id: MEMBER + i as u32, icon: apps::load_icon(source, 28), glyph: 0xE7C5,
                    text: apps::display_name(source), hint: String::new(), button: None,
                }).collect();
                rows.push(Widget::List { rows: items.len(), items, selected: None,
                    scroll: (g.items.len() > VISIBLE).then(|| (self.page as f32 / g.items.len() as f32, VISIBLE as f32 / g.items.len() as f32)), big: false });
            }
        } else {
            rows.push(Widget::Field { id: CREATE, placeholder: "Nome do grupo · pressione Enter".into(), password: false });
            GROUPS.with_borrow(|groups| {
                self.page = self.page.min(groups.len().saturating_sub(VISIBLE));
                rows.extend(groups.iter().enumerate().skip(self.page).take(VISIBLE).map(|(i, group)| Widget::Row {
                    id: GROUP + i as u32, glyph: Some(0xE8B7), text: group.name.clone(),
                    sub: Some(format!("{} itens", group.items.len())), selected: false,
                }));
            });
        }
        if let Some(message) = self.message { rows.push(Widget::Text(message.into())); }
        rows
    }

    fn event(&mut self, event: Event) -> bool {
        self.message = None;
        match event {
            Event::Key(key) if key == VK_DOWN.0 => { self.page = self.page.saturating_add(1); true }
            Event::Key(key) if key == VK_UP.0 => { self.page = self.page.saturating_sub(1); true }
            Event::Click(BACK) => { self.group = None; self.edit = false; self.page = 0; true }
            Event::Click(MANAGE) => { self.edit = !self.edit; self.page = 0; true }
            Event::Click(i) if (GROUP..MEMBER).contains(&i) => {
                self.group = GROUPS.with_borrow(|groups| groups.get((i - GROUP) as usize).map(|g| g.id));
                self.edit = false;
                self.page = 0;
                true
            }
            Event::Submit(CREATE, text) if self.group.is_none() => {
                let name = text.trim().chars().take(42).collect::<String>();
                if name.is_empty() { return false; }
                let pinned = std::fs::read_to_string(apps::config_path()).unwrap_or_default();
                let last_pin = pinned.lines().filter_map(|line| id(line.trim())).max().unwrap_or(0);
                let id = GROUPS.with_borrow(|groups| {
                    if groups.len() >= LIMIT { return None; }
                    groups.iter().map(|g| g.id).max().unwrap_or(0).max(last_pin).checked_add(1)
                });
                let Some(id) = id else { return false; };
                if !change(|groups| groups.push(Group { id, name, items: Vec::new() })) {
                    self.message = Some("Não foi possível salvar o grupo.");
                    return true;
                }
                use std::io::Write;
                let cfg = apps::config_path();
                if std::fs::OpenOptions::new().append(true).create(true).open(cfg)
                    .and_then(|mut file| writeln!(file, "\n{PREFIX}{id}")).is_err()
                {
                    change(|groups| groups.retain(|g| g.id != id));
                    self.message = Some("Não foi possível adicionar o grupo ao Dock.");
                    return true;
                }
                self.group = Some(id);
                self.edit = true;
                self.page = 0;
                reload_pins();
                true
            }
            Event::Submit(RENAME, text) => {
                let Some(id) = self.group else { return false; };
                let name = text.trim().chars().take(42).collect::<String>();
                if name.is_empty() { return false; }
                self.change(|groups| {
                    if let Some(group) = groups.iter_mut().find(|g| g.id == id) { group.name = name; }
                })
            }
            Event::Toggle(key, on) if key >= CANDIDATE => {
                let Some(group) = self.group() else { return false; };
                let Some(source) = self.candidates(&group).get((key - CANDIDATE) as usize).cloned() else { return false; };
                self.change(|groups| {
                    if let Some(group) = groups.iter_mut().find(|g| g.id == group.id) {
                        if on {
                            if group.items.len() < 128 && !group.items.contains(&source) { group.items.push(source); }
                        } else { group.items.retain(|item| item != &source); }
                    }
                })
            }
            Event::DropFiles(files) => {
                let Some(group) = self.group else { return false; };
                crate::with_docks(|dock| {
                    if dock.primary {
                        let index = dock.apps.len();
                        apps::pin_from_drop(&mut dock.apps, files, index, dock.icon_size);
                    }
                });
                add_items(group, files);
                reload_pins();
                true
            }
            Event::Click(DELETE) => {
                let Some(group) = self.group else { return false; };
                let yes = unsafe { MessageBoxW(Some(panel::hwnd()), w!("Desfazer o grupo e devolver os aplicativos ao Dock?"),
                    w!("WindowsOS"), MB_YESNO | MB_DEFBUTTON2) == IDYES };
                if yes && change(|groups| groups.retain(|g| g.id != group)) {
                    self.group = None;
                    self.page = 0;
                    reload_pins();
                    return true;
                }
                false
            }
            Event::Click(i) if (MEMBER..CANDIDATE).contains(&i) => {
                if let Some(source) = self.group().and_then(|g| g.items.get((i - MEMBER) as usize).cloned()) {
                    panel::close();
                    apps::activate_group_member(&source);
                }
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an isolated Windows APPDATA profile"]
    fn explorer_pins_survive_grouping_and_ungrouping() {
        let profile = PathBuf::from(std::env::var_os("APPDATA").unwrap());
        assert_eq!(profile.file_name().unwrap(), "windowsos-dock-test-profile");
        let one = profile.join("Pasta A");
        let two = profile.join("Pasta B");
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&two).unwrap();
        let mut pins = apps::load_pinned(32);
        let insertion = 1.min(pins.len());
        apps::pin_from_drop(&mut pins, &[one.clone(), two.clone(), one.clone()], insertion, 32);
        let read_pins = || apps::load_pinned(32);
        let expected_a = one.to_string_lossy();
        let expected_b = two.to_string_lossy();
        let actual = read_pins();
        assert_eq!(actual[insertion].source, expected_a);
        assert_eq!(actual[insertion + 1].source, expected_b);
        assert_eq!(actual.iter().filter(|a| a.source == expected_a).count(), 1);

        let mut ui = Panel { group: None, edit: false, page: 0, message: None };
        assert!(ui.event(Event::Submit(CREATE, "Trabalho")));
        let id = ui.group.unwrap();
        assert!(read_pins().iter().any(|item| super::id(&item.source) == Some(id)));
        add_items(id, std::slice::from_ref(&one));
        assert!(contains(&expected_a));
        assert!(!read_pins().iter().any(|item| item.source == expected_a));
        let saved: Vec<Group> = crate::profile_data::read_data("dock-groups.json");
        assert_eq!(saved[0].items, vec![expected_a.to_string()]);
        // Simula a retirada do grupo por arraste, preservando dock-groups.json.
        let mut visible = read_pins();
        visible.retain(|a| super::id(&a.source) != Some(id));
        apps::save_pinned(&visible, Some(&format!("{PREFIX}{id}")));
        assert!(read_pins().iter().any(|item| item.source == expected_a));
        assert!(!contains(&expected_a));
        assert!(change(|groups| groups.retain(|g| g.id != id)));
        assert!(read_pins().iter().any(|item| item.source == expected_a));
    }
}
