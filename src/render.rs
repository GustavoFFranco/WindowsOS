//! Layout com zoom estilo macOS e desenho do dock.

use std::f32::consts::PI;

use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, PixmapPaint, Point,
    Rect, SpreadMode, Stroke, Transform,
};

use crate::apps::App;

pub struct Metrics {
    pub base: f32,   // tamanho normal do ícone
    pub max: f32,    // tamanho máximo com zoom
    pub gap: f32,    // espaço entre ícones
    pub sep: f32,    // espaço extra do separador (fixados | abertos)
    pub pad: f32,    // espaço interno do fundo (em cima e embaixo)
    pub pad_x: f32,  // espaço interno nas pontas
    pub margin: f32, // distância até a borda de baixo
    pub range: f32,  // raio de alcance do zoom
    pub radius: f32, // arredondamento do fundo
    pub dot: f32,    // raio do indicador de app aberto
}

impl Metrics {
    /// Tamanho dos ícones e ampliação vêm das Configurações (config.rs).
    pub fn new(scale: f32) -> Self {
        use crate::config;
        let (base, gap) = (config::icon_size() * scale, config::icon_gap() * scale);
        let pad = config::dock_padding() * scale;
        let zoom = if config::magnify() && !config::reduce_motion() { config::magnify_scale() } else { 1.0 };
        Self {
            base,
            max: base * zoom,
            gap,
            // Espaço extra em volta do divisor: o grupo fica bem separado, como no macOS.
            sep: gap + 1.0 * scale,
            pad,
            pad_x: pad,
            margin: config::dock_margin() * scale,
            range: 2.0 * (base + gap), // 2 slots de cada lado
            // No máximo meia altura: o máximo vira uma pílula.
            radius: (config::dock_radius() * scale).min(base / 2.0 + pad),
            dot: 1.7 * scale,
        }
    }

    pub fn window_height(&self) -> i32 {
        (self.margin + self.base + 2.0 * self.pad + (self.max - self.base) + self.pad).ceil() as i32
    }
}

pub struct Theme {
    tint: [u8; 4],
    border: [u8; 4],
    dot: [u8; 4],
    divider: [u8; 4],
    /// Brilho do vidro nas bordas de cima e de baixo (degradê por dentro).
    sheen: [u8; 4],
    /// Pontinhos do app em foco: cor de destaque do Windows.
    accent: [u8; 4],
    pub light: bool,
    theme_icons: bool,
}

impl Theme {
    pub fn new(light: bool, accent: Option<[u8; 4]>) -> Self {
        // Opacidade da tinta: a das Configurações (padrão 50%).
        let alpha = (crate::config::dock_opacity() / 100.0 * 255.0).round() as u8;
        let contrast = crate::config::dock_contrast();
        let alpha = if contrast { 255 } else { alpha };
        let (tint, mut border, dot, divider, mut sheen) = if light {
            ([250, 250, 252, alpha], [255, 255, 255, 178], [0, 0, 0, 170], [0, 0, 0, 45], [0, 0, 0, 0])
        } else {
            // Vidro escuro clássico (o brilho "sheen" fica zerado por padrão).
            ([40, 40, 44, alpha], [255, 255, 255, 58], [255, 255, 255, 210], [255, 255, 255, 60], [0, 0, 0, 0])
        };
        if contrast { border = if light { [55, 55, 63, 255] } else { [180, 180, 192, 255] }; }
        if crate::config::dock_glass_outline() {
            let mut color = accent.unwrap_or([190, 164, 248, 255]);
            color[3] = 160;
            border = color;
            color[3] = 38;
            sheen = color;
        }
        Self { tint, border, dot, divider, sheen, accent: accent.unwrap_or(dot), light, theme_icons: crate::config::theme_icons() }
    }
}

#[derive(Clone, Copy)]
pub struct Slot {
    pub x: f32,
    pub size: f32,
    /// Redução por falta de espaço, constante durante todo o zoom.
    pub scale: f32,
    /// Deslocamento só do desenho do ícone (arrastado), sem mexer no fundo nem no separador.
    pub dx: f32,
}

/// Posição e tamanho de cada ícone dado o mouse em `mx` e a intensidade do hover (0..1).
/// `seps`: índices dos itens com separador depois (último fixado; último app antes das pilhas).
pub fn layout(n: usize, seps: &[usize], width: f32, m: &Metrics, mx: f32, hover: f32) -> Vec<Slot> {
    if n == 0 {
        return Vec::new();
    }
    // Os separadores chegam ordenados, sem repetições (Dock::seps). A curva de
    // cosseno alcança dois vizinhos de cada lado e soma no máximo dois aumentos.
    // Reservar esse espaço antes do hover evita oscilações nas pontas.
    let dividers = seps.partition_point(|&i| i < n - 1);
    let rest = n as f32 * m.base + (n - 1) as f32 * m.gap + dividers as f32 * m.sep;
    let budget = (width - 2.0 * m.pad_x).max(1.0);
    let scale = (budget / (rest + n.min(2) as f32 * (m.max - m.base))).min(1.0);
    let range = m.range * scale;
    let zoom = (m.max - m.base) * scale * hover;
    let mut center = (width - rest * scale + m.base * scale) * 0.5;
    let mut slots = Vec::with_capacity(n);
    let mut x = 0.0;
    let mut next = 0;
    for i in 0..n {
        let d = (mx - center).abs();
        let grow = if zoom > 0.0 && d < range {
            zoom * 0.5 * (1.0 + (PI * d / range).cos())
        } else { 0.0 };
        let size = m.base * scale + grow;
        slots.push(Slot { x, size, scale, dx: 0.0 });
        let mut gap = m.gap;
        if next < dividers && seps[next] == i {
            next += 1;
            gap += m.sep;
        }
        center += (m.base + gap) * scale;
        x += size + gap * scale;
    }
    let left = (width - (x - m.gap * scale)) * 0.5;
    for slot in &mut slots { slot.x += left; }
    slots
}

/// Seleciona os limites efetivamente desenhados, inclusive durante a animação de arraste.
pub fn hit_slot(slots: &[Slot], x: f32, gap: f32) -> Option<usize> {
    let gap = gap * slots.first()?.scale;
    slots.iter().enumerate()
        .filter(|(_, s)| x >= s.x + s.dx - gap / 2.0 && x < s.x + s.dx + s.size + gap / 2.0)
        .min_by(|(_, a), (_, b)| {
            let da = (x - (a.x + a.dx + a.size / 2.0)).abs();
            let db = (x - (b.x + b.dx + b.size / 2.0)).abs();
            da.total_cmp(&db)
        }).map(|(i, _)| i)
}

#[cfg(test)]
mod hit_tests {
    use super::*;
    #[test]
    fn crowded_dock_keeps_edges_and_hit_targets_on_screen() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let mut m = Metrics::new(scale);
            m.max = m.base * 2.0;
            for width in [800., 1366., 1920., 3840.] {
                for n in [1, 2, 16, 32, 64, 120] {
                    let seps: Vec<_> = (0..n - 1).step_by(4).collect();
                    for hover in [0., 0.5, 1.] {
                        for x in [0., 30., width * 0.5, width - 20., width] {
                            let slots = layout(n, &seps, width, &m, x, hover);
                            let (l, _, r, _) = box_rect(&slots, &m, m.window_height() as f32).unwrap();
                            assert!(l >= 0 && r <= width as i32, "{n} {scale} {width} {l} {r}");
                            for (i, slot) in slots.iter().enumerate() {
                                assert_eq!(hit_slot(&slots, slot.x + 0.5 * slot.size, m.gap), Some(i));
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn hit_follows_drawn_offsets_and_boundaries() {
        let slots = [Slot { x: 10.0, size: 20.0, scale: 1.0, dx: 8.0 }, Slot { x: 40.0, size: 20.0, scale: 1.0, dx: 0.0 }];
        assert_eq!(hit_slot(&slots, 15.0, 0.0), None);
        assert_eq!(hit_slot(&slots, 35.0, 0.0), Some(0));
        assert_eq!(hit_slot(&slots, 50.0, 0.0), Some(1));
    }
}

/// Retângulo do fundo (esquerda, topo, direita, base), em pixels inteiros.
pub fn box_rect(slots: &[Slot], m: &Metrics, height: f32) -> Option<(i32, i32, i32, i32)> {
    let (first, last) = (slots.first()?, slots.last()?);
    let bottom = height - m.margin;
    Some((
        (first.x - m.pad_x).round() as i32,
        (bottom - m.base * first.scale - 2.0 * m.pad).round() as i32,
        (last.x + last.size + m.pad_x).round() as i32,
        bottom.round() as i32,
    ))
}

pub const CLICK_TIME: f32 = 0.30;

pub fn draw(
    pm: &mut Pixmap,
    slots: &[Slot],
    seps: &[usize],
    apps: &[&App],
    m: &Metrics,
    theme: &Theme,
    drop_slot: Option<Slot>,
    focus: Option<usize>,
    fast: bool,
    click: Option<(&str, f32)>,
) {
    pm.fill(Color::TRANSPARENT);
    let Some((l, t, r, b)) = box_rect(slots, m, pm.height() as f32) else {
        return;
    };
    let (l, t, r, b) = (l as f32, t as f32, r as f32, b as f32);
    let icon_bottom = b - m.pad;
    let id = Transform::identity();

    // Janelas em camadas ignoram pixels de alfa zero na detecção do mouse. Mantenha
    // uma área contínua desde antes do zoom começar, incluindo espaços entre ícones e
    // cantos do fundo, para não alternar entre entrar e sair com o cursor parado.
    if let Some(rect) = Rect::from_ltrb(l.max(0.0), (icon_bottom - m.max * slots[0].scale).max(0.0), r.min(pm.width() as f32), b.min(pm.height() as f32)) {
        pm.fill_rect(rect, &solid([0, 0, 0, 1]), id, None);
    }

    // Vidro: o desfoque vem da janela de fundo; aqui só a tinta e a borda.
    if let Some(bg) = rounded_rect(l, t, r - l, b - t, m.radius) {
        pm.fill_path(&bg, &solid(theme.tint), FillRule::Winding, id, None);
    }
    if theme.sheen[3] != 0 && let Some(bg) = rounded_rect(l, t, r - l, b - t, m.radius) {
        let [sr, sg, sb, sa] = theme.sheen;
        let c = |a: u8| Color::from_rgba8(sr, sg, sb, a);
        let stops = vec![
            GradientStop::new(0.0, c(sa)),
            GradientStop::new(0.4, c(0)),
            GradientStop::new(0.65, c(0)),
            GradientStop::new(1.0, c(sa)),
        ];
        if let Some(shader) =
            LinearGradient::new(Point::from_xy(0.0, t), Point::from_xy(0.0, b), stops, SpreadMode::Pad, id)
        {
            let paint = Paint { shader, anti_alias: true, ..Default::default() };
            pm.fill_path(&bg, &paint, FillRule::Winding, id, None);
        }
    }
    if let Some(border) = rounded_rect(l + 0.5, t + 0.5, r - l - 1.0, b - t - 1.0, (m.radius - 0.5).max(0.0)) {
        let stroke = Stroke { width: 1.0, ..Default::default() };
        pm.stroke_path(&border, &solid(theme.border), &stroke, id, None);
    }

    if let Some(slot) = drop_slot {
        let x = slot.x + slot.size * 0.5;
        let width = slot.size * 0.65;
        if let Some(mark) = rounded_rect(x - width / 2.0, b - 4.0, width, 3.0, 1.5) {
            pm.fill_path(&mark, &solid([170, 144, 245, 255]), FillRule::Winding, id, None);
        }
    }

    // Divisores: 1 px, quase a altura do ícone, centralizados no fundo.
    let div_h = (m.base * slots[0].scale * 0.9).round();
    let div_top = ((t + b - div_h) / 2.0).round();
    for &i in seps {
        let (Some(s), Some(next)) = (slots.get(i), slots.get(i + 1)) else { continue };
        let x = ((s.x + s.size + next.x) * 0.5).round() + 0.5;
        if let Some(rect) = Rect::from_xywh(x - 0.5, div_top, 1.0, div_h) {
            pm.fill_rect(rect, &solid(theme.divider), id, None);
        }
    }

    // Bilinear nos quadros intermediários da animação (~2,5x mais barato); o quadro final sai em Bicubic.
    let quality = if fast { FilterQuality::Bilinear } else { FilterQuality::Bicubic };
    let icon_paint = PixmapPaint { quality, ..Default::default() };
    let reduce_motion = crate::config::reduce_motion();
    let animated = crate::config::animated_art();
    for (i, (slot, app)) in slots.iter().zip(apps).enumerate() {
        // Ícone arrastado: desenhado fora do lugar (o espaço dele continua no layout).
        let sx = slot.x + slot.dx;
        // App pedindo atenção: pula no espaço livre acima (até meio ícone).
        let (lift, alert) = crate::attention::state(&app.windows);
        let pulse = click.filter(|(key, _)| *key == app.key && !reduce_motion)
            .map_or(0.0, |(_, t)| (PI * (t / CLICK_TIME).clamp(0., 1.)).sin().max(0.0));
        let y = icon_bottom - slot.size;
        let y = y - pulse * pulse * (slot.size * 0.16).min(y.max(0.0));
        let y = if reduce_motion { y } else { y - lift * y.min(slot.size * 0.5) };
        let pose = if reduce_motion { 0. } else {
            let z = (slot.size - m.base * slot.scale) / ((m.max - m.base) * slot.scale).max(0.1);
            z.max(pulse).max(lift).clamp(0., 1.)
        };
        let new_art = app.key == crate::drawer::KEY
            || (animated && !app.icon.as_ref().is_some_and(|icon| icon.custom()));
        let mut inset = 1.;
        let mut show_icon = true;
        if new_art {
            let (tile, brand) = crate::motion_icons::tile(app, pose, theme.theme_icons);
            let s = slot.size / tile.width() as f32;
            pm.draw_pixmap(0, 0, tile.as_ref().as_ref(), &icon_paint, Transform::from_row(s,0.,0.,s,sx,y), None);
            show_icon = brand;
            inset = 0.70 + pose * 0.07;
        }
        if show_icon { match &app.icon {
            Some(icon) => {
                let icon = icon.variant(theme.theme_icons, theme.light);
                let (iw, ih) = (icon.width() as f32, icon.height() as f32);
                let s = inset * slot.size * (1.0 - pulse * 0.055) / iw.max(ih);
                let ox = sx + (slot.size - iw * s) / 2.0;
                let oy = y + (slot.size - ih * s) / 2.0;
                let shift = if new_art { slot.size * 0.045 * pose } else { 0. };
                let rock = if new_art { pose * 0.12 } else { 0. };
                let (sin, cos) = rock.sin_cos();
                let tr = Transform::from_row(s * cos, -s * sin, s * sin, s * cos,
                    ox + s * (iw * (1. - cos) - ih * sin) * 0.5,
                    oy - shift + s * (ih * (1. - cos) + iw * sin) * 0.5);
                pm.draw_pixmap(0, 0, icon.as_ref(), &icon_paint, tr, None);
            }
            None => {
                if let Some(p) = rounded_rect(sx, y, slot.size, slot.size, slot.size * 0.22) {
                    let ink = if theme.theme_icons {
                        if theme.light { [0, 0, 0, 170] } else { [255, 255, 255, 200] }
                    } else {
                        [120, 120, 128, 220]
                    };
                    pm.fill_path(&p, &solid(ink), FillRule::Winding, id, None);
                }
            }
        }}
        if alert {
            let r = m.dot * 2.5;
            if let Some(badge) = PathBuilder::from_circle(sx + slot.size - r, y + r, r) {
                pm.fill_path(&badge, &solid([255, 59, 48, 255]), FillRule::Winding, id, None);
            }
        }
        // macOS-style single running-app indicator; the focused app uses the system accent.
        if !app.windows.is_empty() {
            let color = if focus == Some(i) { theme.accent } else { theme.dot };
            let w = m.dot * 3.6;
            let h = m.dot * 1.5;
            let x = sx + slot.size / 2.0 - w / 2.0;
            let y = icon_bottom + m.pad / 2.0 + 0.5 - h / 2.0;
            if let Some(indicator) = rounded_rect(x, y, w, h, h / 2.0) {
                pm.fill_path(&indicator, &solid(color), FillRule::Winding, id, None);
            }
        }
    }
}

fn solid([r, g, b, a]: [u8; 4]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(r, g, b, a);
    p.anti_alias = true;
    p
}

pub(crate) fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    // Constante de Bézier para quartos de círculo.
    let k = r * 0.5523;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}
