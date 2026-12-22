//! Desenhos a 96 px. Apenas a posição do ponteiro e o clique mudam a pose.
use crate::{apps, drawer, render::rounded_rect, stacks};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use tiny_skia::*;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
enum Art {
    Start,
    Folder,
    Download,
    Bin,
    Group,
    More,
    Notes,
    Music,
    Chat,
    Gallery,
    Brand,
}
use Art::*;

fn kind(app: &apps::App) -> Art {
    match app.source.as_str() {
        apps::START => Start,
        stacks::FOLDERS => Folder,
        stacks::TRASH => Bin,
        stacks::DOWNLOADS => Download,
        drawer::KEY => More,
        source if crate::dockgroups::id(source).is_some() => Group,
        _ if app.key.ends_with("\\explorer.exe") => Folder,
        _ if app.key.contains("windowsnotepad_") || app.key.ends_with("\\notepad.exe") => Notes,
        _ if app.key.contains("windows.photos_") => Gallery,
        _ if app.key.ends_with("\\spotify.exe") || app.key.contains("zunemusic_") => Music,
        _ if app.key.contains("whatsappdesktop_") || app.key.ends_with("\\whatsapp.exe") => Chat,
        _ if app.icon.is_none() => Group,
        _ => Brand,
    }
}

type Tile = (Art, u8, bool);
thread_local! {
    static IMAGES: RefCell<HashMap<Tile, Rc<Pixmap>>> = RefCell::new(HashMap::new());
}
pub fn tile(app: &apps::App, pose: f32, mono: bool) -> (Rc<Pixmap>, bool) {
    let art = kind(app);
    let key = (art, (pose.clamp(0., 1.) * 10.).round() as u8, mono);
    let pm = IMAGES.with_borrow_mut(|cache| cache.entry(key).or_insert_with(|| Rc::new(paint(key))).clone());
    (pm, art == Brand && app.icon.is_some())
}
fn paint((art, step, mono): Tile) -> Pixmap {
    let mut pm = Pixmap::new(96, 96).unwrap();
    let t = step as f32 / 10.;
    let tr = Transform::identity();
    let (a, b) = match art {
        Start => (0x5ddafd, 0x1047da),
        Folder => (0xffd056, 0xf2770c),
        Download => (0x30e3cd, 0x05778c),
        Notes => (0xffc542, 0xe98615),
        Music => (0x4be584, 0x048452),
        Chat => (0x63ea7c, 0x069552),
        Gallery => (0xf59cfa, 0x8154eb),
        More | Group => (0xab94ff, 0x523bd1),
        Bin => (0xa9c5d9, 0x496688),
        Brand => (0x505469, 0x171b2b),
    };
    let c = |rgb: u32, alpha| Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha);
    let (a, b) = if mono { (0x696c76, 0x24252e) } else { (a, b) };
    let tile = rounded_rect(3., 3., 90., 90., 23.).unwrap();
    let mut ink = Paint::default();
    ink.shader = LinearGradient::new(
        Point::from_xy(29., -4.),
        Point::from_xy(60., 93.),
        vec![GradientStop::new(0., c(a, 255)), GradientStop::new(1., c(b, 255))],
        SpreadMode::Pad,
        tr,
    )
    .unwrap();
    pm.fill_path(&tile, &ink, FillRule::Winding, tr, None);
    ink.set_color(c(0xffffff, 85 + (t * 90.) as u8));
    pm.stroke_path(&tile, &ink, &Stroke { width: 1.8, ..Default::default() }, tr, None);
    let white = c(0xffffff, 252);
    let soft = c(0xffffff, 140);
    let dark = c(0x161932, 145);
    let mut rect = |x, y, w, h, r, color| {
        ink.set_color(color);
        pm.fill_path(&rounded_rect(x, y, w, h, r).unwrap(), &ink, FillRule::Winding, tr, None);
    };
    match art {
        Start | Group => {
            for i in 0..4 {
                let x = (i % 2) as f32;
                let y = (i / 2) as f32;
                rect(
                    21. + x * 29. + (x - 0.5) * 9. * t,
                    21. + y * 29. + (y - 0.5) * 9. * t,
                    25.,
                    25.,
                    if art == Group { 8. } else { 3. + 3. * t },
                    if i == 2 { soft } else { white },
                );
            }
        }
        More => {
            for i in 0..3 {
                rect(21. + i as f32 * 21., 42. - if i == 1 { 8. * t } else { 0. }, 12., 12., 6., white);
            }
        }
        Folder => {
            rect(16., 24., 29., 18., 6., soft);
            rect(16., 31., 64., 40., 7., soft);
            rect(22., 35. - 11. * t, 52., 30., 4., white);
            rect(14. - t, 40. + 4. * t, 68. + 2. * t, 33. - 4. * t, 7., if mono { white } else { c(0xfff5bd, 255) });
        }
        Download => {
            rect(18., 66., 60., 6., 3., white);
            rect(45., 19. + 7. * t, 6., 35., 3., white);
            for j in 0..=14 {
                let v = j as f32;
                for x in [45. - v, 45. + v] {
                    rect(x, 51. + 7. * t - v, 6., 6., 3., white);
                }
            }
        }
        Bin => {
            rect(26., 35., 44., 42., 7., white);
            for x in [36., 46., 56.] {
                rect(x, 42., 4., 27., 2., dark);
            }
            rect(22. - 3. * t, 25. - 8. * t, 52., 6., 3., white);
            rect(39. - 3. * t, 19. - 8. * t, 18., 6., 3., white);
        }
        Notes => {
            rect(22., 19., 52., 60., 7., white);
            for x in [31., 44., 57.] {
                rect(x, 14., 6., 13., 3., dark);
            }
            for j in 0..3 {
                rect(31., 36. + 12. * j as f32, if j == 2 { 17. + 16. * t } else { 34. }, 4., 2., dark);
            }
        }
        Music => {
            for (i, (h, change)) in [(15., 11.), (34., -12.), (51., 4.), (28., 15.), (16., -6.)].into_iter().enumerate()
            {
                let h = h + change * t;
                rect(20. + 12. * i as f32, 48. - h * 0.5, 8., h, 4., white);
            }
        }
        Chat => {
            rect(17., 23. - 3. * t, 62., 46., 21., white);
            for i in 0..10 {
                let i = i as f32;
                rect(31. - i, 58. + i * 1.3, 12. - i, 8., 2., white);
            }
            for i in 0..3 {
                rect(31. + 13. * i as f32, 43. - if i == 1 { 8. * t } else { 2. * t }, 7., 7., 3.5, dark);
            }
        }
        Gallery => {
            rect(16., 20., 64., 56., 10., soft);
            rect(25. + 14. * t, 28., 14., 14., 7., white);
            for i in 0..44 {
                let x = i as f32;
                let h = (25. - (x - 29.).abs()).max(18. - (x - 10.).abs());
                rect(26. + x, 67. - h, 1.2, h, 0., white);
            }
        }
        Brand => {
            rect(12. + t * 49., 8., 20., 1.5, 0.75, soft);
            rect(20., 80., 56., 3., 1.5, c(0x000000, 55));
        }
    }
    pm
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_tiles_have_motion_and_transparent_corners() {
        for art in [Start, Folder, Download, Bin, Group, More, Notes, Music, Chat, Gallery, Brand] {
            let a = paint((art, 0, false));
            let b = paint((art, 10, false));
            assert_ne!(a.data(), b.data(), "{art:?}");
            assert_eq!(a.data()[3], 0);
        }
    }
}
