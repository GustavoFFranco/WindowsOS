//! A gaveta é um destino visual. Não entra na lista de fixados nem no perfil.
use super::*;

pub const KEY: &str = "::more-apps";

fn capacity(total: usize, width: f32, m: &Metrics, scale: f32, seps: &[usize]) -> usize {
    let min = (34.0 * scale).min(m.base);
    let available = (width - 2.0 * m.pad_x) * m.base / min;
    let space = |n: usize| {
        let separators = seps.partition_point(|&i| i + 1 < n);
        n as f32 * m.base
            + n.saturating_sub(1) as f32 * m.gap
            + separators as f32 * m.sep
            + n.min(2) as f32 * (m.max - m.base)
    };
    if space(total) <= available {
        return total;
    }
    let mut count = total.min((available / m.base) as usize);
    while count > 2 && space(count) > available {
        count -= 1;
    }
    count.max(2).min(total)
}

impl Dock {
    pub(crate) fn drawer(&self) -> Option<usize> {
        let n = self.apps.len() + self.stack_items().count();
        if !config::drawer() || n <= 2 {
            return None;
        }
        let cap = capacity(n, self.pixmap.width() as f32, &self.m, self.scale, &self.seps());
        (cap < n).then_some(cap - 1)
    }

    pub(crate) fn drawer_at(&self, x: f32) -> Option<usize> {
        let index = self.drawer()?;
        (render::hit_slot(&self.shown_slots(), x, self.m.gap) == Some(index)).then_some(index)
    }
}

pub fn item() -> App {
    App { key: KEY.into(), source: KEY.into(), icon: None, pinned: false, windows: vec![], sep_after: false }
}

pub fn open(hwnd: HWND, x: f32) -> bool {
    let Some((anchor, entries)) = with_dock(hwnd, |d| {
        let index = d.drawer_at(x)?;
        let entries: Vec<_> = d
            .apps
            .iter()
            .chain(d.stack_items())
            .skip(index)
            .map(|a| (a.key.clone(), a.source.clone(), !a.windows.is_empty()))
            .collect();
        Some((d.menu_anchor(index)?, entries))
    })
    .flatten() else {
        return false;
    };
    hide_tip(hwnd);
    preview::dismiss();
    let choice = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return true };
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &HSTRING::from(format!("Mais itens · {}", entries.len())));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        for (i, (_, source, running)) in entries.iter().enumerate() {
            let name = apps::display_name(source).replace('&', "&&");
            let label = if *running { format!("●  {name}") } else { name };
            let _ = AppendMenuW(menu, MF_STRING, i + 1, &HSTRING::from(label));
        }
        let _ = SetForegroundWindow(hwnd);
        MENU_OPEN.store(true, Ordering::Relaxed);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_BOTTOMALIGN | TPM_CENTERALIGN | TPM_RIGHTBUTTON,
            anchor.x,
            anchor.y,
            None,
            hwnd,
            None,
        );
        MENU_OPEN.store(false, Ordering::Relaxed);
        let _ = DestroyMenu(menu);
        id.0 as usize
    };
    let Some((key, source, _)) = entries.get(choice.wrapping_sub(1)) else { return true };
    if let Some(id) = dockgroups::id(source) {
        dockgroups::open(Some(id), anchor);
    } else if matches!(source.as_str(), stacks::TRASH | stacks::FOLDERS | stacks::DOWNLOADS) {
        stacks::click(source, anchor);
    } else if let Some(windows) =
        with_dock(hwnd, |d| d.apps.iter().find(|a| &a.key == key).map(|a| a.windows.clone())).flatten()
    {
        apps::activate(source, &windows);
    }
    true
}

#[cfg(test)]
pub(crate) fn preview(list:&[App], path: &std::path::Path) {
    let width=900;
    let m=render::Metrics::new(1.5);
    let theme=Theme::new(false,None);
    let seps=[0];
    let cap=capacity(list.len(),width as f32,&m,1.5,&seps);
    let mut buffer=Pixmap::new(width,m.window_height() as u32).unwrap();
    let item=item();
    let mut items:Vec<_>=list.iter().take(cap).collect();
    if cap<list.len() {items[cap-1]=&item;}
    let slots=render::layout(cap,&seps,width as f32,&m,width as f32-60.,1.);
    render::draw(&mut buffer,&slots,&seps,&items,&m,&theme,None,None,false,None);
    let mut data=[width.to_le_bytes(),buffer.height().to_le_bytes()].concat();
    for px in buffer.data().chunks_exact(4) {data.extend([px[2],px[1],px[0],px[3]]);}
    std::fs::write(path.with_extension("drawer.bgra"),data).unwrap();
    eprintln!("Drawer: {} of {} items inside", if cap<list.len() {list.len()-cap+1} else {0}, list.len());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overflow_keeps_one_slot_for_all_hidden_items() {
        for width in [900., 1366., 1920.] {
            for scale in [1., 1.5, 2.] {
                let m = Metrics::new(scale);
                let seps = [0, 7, 9, 11, 27];
                for total in [0, 1, 2, 14, 25, 45, 120] {
                    let cap = capacity(total, width, &m, scale, &seps);
                    let slots = render::layout(cap, &seps, width, &m, width * 0.5, 1.);
                    assert!(slots.iter().all(|s| s.size + 0.01 >= (34. * scale).min(m.base)));
                    if total == 120 {
                        assert!(cap < total);
                    }
                    if cap < total {
                        let last = slots.last().unwrap();
                        assert_eq!(render::hit_slot(&slots, last.x + last.size / 2., m.gap), Some(cap - 1));
                    }
                }
            }
        }
    }
}
