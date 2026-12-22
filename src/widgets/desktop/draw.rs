use super::*;
use crate::panel::{Buffer, Font, TextOp, fill_rr, rgba};
use tiny_skia::{
    FillRule, FilterQuality, GradientStop, LinearGradient, Paint, Pattern, PixmapMut, Point, SpreadMode, Transform,
};
use windows::Win32::Graphics::DirectWrite::{DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING};

type Color = [u8; 4];
const WHITE: Color = [248, 249, 254, 255];
const MUTED: Color = [186, 190, 205, 255];
const BLUE: Color = [105, 184, 255, 255];
const GREEN: Color = [95, 227, 149, 255];
const PURPLE: Color = [194, 169, 255, 255];
const GOLD: Color = [255, 208, 82, 255];
const RED: Color = [255, 105, 107, 255];

struct Canvas<'a> {
    pm: PixmapMut<'a>,
    scale: f32,
    transform: Transform,
    text: Vec<TextOp>,
    slot: Slot,
}

impl Canvas<'_> {
    fn block(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
        if w > 0. && h > 0. {
            fill_rr(
                &mut self.pm,
                self.transform,
                x + self.slot.x,
                y + self.slot.y,
                w,
                h,
                r.min(w / 2.).min(h / 2.),
                color,
            )
        }
    }
    fn label(&mut self, text: &str, font: Font, color: Color, x: f32, y: f32, width: f32, height: f32, center: bool) {
        let rect = [self.slot.x + x, self.slot.y + y, width, height].map(|f| f * self.scale);
        self.text.push(TextOp {
            text: text.encode_utf16().collect(),
            font,
            rect,
            align: if center { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING },
            color: rgba(color),
            wrap: false,
            clip: None,
        });
    }
    fn title(&mut self, text: &str, icon: u16, color: Color) {
        let symbol = String::from_utf16_lossy(&[icon]);
        self.label(&symbol, Font::Icon, color, 15., 10., 18., 24., true);
        self.label(text, Font::Bold, color, 39., 10., self.slot.w - 50., 24., false);
    }
    fn line(&mut self, text: &str, font: Font, color: Color, y: f32, h: f32) {
        self.label(text, font, color, 16., y, self.slot.w - 32., h, false);
    }
    fn ring(&mut self, x: f32, y: f32, r: f32, percent: u8, color: Color) {
        let stroke = tiny_skia::Stroke { width: 5.0, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
        let (x, y) = (self.slot.x + x, self.slot.y + y);
        if let Some(track) = tiny_skia::PathBuilder::from_circle(x, y, r) {
            self.pm.stroke_path(&track, &panel::paint([255, 255, 255, 30]), &stroke, self.transform, None);
        }
        if percent == 0 {
            return;
        }
        let mut arc = tiny_skia::PathBuilder::new();
        arc.move_to(x, y - r);
        for i in 1..=percent.min(100) {
            let radians = std::f32::consts::TAU * i as f32 / 100.;
            arc.line_to(x + r * radians.sin(), y - r * radians.cos());
        }
        if let Some(path) = arc.finish() {
            self.pm.stroke_path(&path, &panel::paint(color), &stroke, self.transform, None);
        }
    }
    fn card(&mut self, board: &Board) {
        let slot = self.slot;
        let width = slot.w;
        let path = crate::render::rounded_rect(slot.x, slot.y, width, HEIGHT, 21.).unwrap();
        let weather = slot.id == WEATHER;
        let (a, b) =
            if weather { ([67, 153, 238, 248], [28, 86, 182, 245]) } else { ([32, 34, 45, 243], [15, 17, 25, 241]) };
        let stop = |pos, c: Color| GradientStop::new(pos, tiny_skia::Color::from_rgba8(c[2], c[1], c[0], c[3]));
        let mut fill = Paint::default();
        if let Some(g) = LinearGradient::new(
            Point::from_xy(slot.x, slot.y),
            Point::from_xy(slot.x + width * 0.35, slot.y + HEIGHT),
            vec![stop(0., a), stop(1., b)],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            fill.shader = g;
        }
        self.pm.fill_path(&path, &fill, FillRule::Winding, self.transform, None);
        match slot.id {
            AGENDA => {
                let (heading, week) = calendar::week();
                self.line(&heading, Font::Header, RED, 10., 25.);
                let upcoming = calendar::upcoming();
                self.label(&String::from_utf16_lossy(&[0xE787]), Font::Icon, RED, width - 38., 11., 22., 23., true);
                for (n, (day, date, today)) in week.iter().enumerate() {
                    let x = 14. + n as f32 * 44.;
                    self.label(day, Font::Small, MUTED, x, 38., 44., 18., true);
                    if *today {
                        self.block(x + 8., 57., 28., 28., 14., [231, 64, 77, 255]);
                    }
                    self.label(date, Font::Bold, WHITE, x, 57., 44., 28., true);
                }
                self.block(16., 95., width - 32., 1., 0., [255, 255, 255, 26]);
                let label = match upcoming.first() {
                    Some(_) if crate::config::island_private() => "Próximo compromisso",
                    Some(title) => title,
                    None => "Sem eventos próximos",
                };
                self.line(label, Font::Body, if upcoming.is_empty() { MUTED } else { WHITE }, 102., 30.);
            }
            TASKS => {
                self.title("Tarefas", 0xE73A, BLUE);
                let tasks = &board.data.tasks;
                let complete = tasks.iter().filter(|t| t.stage == Stage::Done).count();
                self.label(&format!("{complete}/{}", tasks.len()), Font::Bold, MUTED, width - 79., 10., 64., 24., true);
                if complete == tasks.len() {
                    self.line(
                        if tasks.is_empty() { "Adicionar primeira tarefa" } else { "Tudo concluído" },
                        Font::Title,
                        WHITE,
                        53.,
                        32.,
                    );
                }
                for (n, task) in tasks.iter().filter(|t| t.stage != Stage::Done).take(3).enumerate() {
                    let y = 37. + n as f32 * 26.;
                    let color = if task.stage == Stage::Waiting { GOLD } else { BLUE };
                    self.block(14., y + 5., 15., 15., 5., color);
                    self.block(16., y + 7., 11., 11., 3., [28, 31, 41, 255]);
                    self.label(&task.text, Font::Body, WHITE, 36., y, width - 53., 25., false);
                }
                let track = width - 32.;
                self.block(16., 124., track, 4., 2., [255, 255, 255, 29]);
                self.block(16., 124., track * complete as f32 / tasks.len().max(1) as f32, 4., 2., GREEN);
            }
            NOTES => {
                self.title("Notas", 0xE70B, GOLD);
                self.block(16., 42., width - 32., 2., 1., GOLD);
                let note = board.data.note.trim();
                if note.is_empty() {
                    self.line("Escrever nota", Font::Body, MUTED, 55., 26.);
                } else {
                    // Clip a wrapped note inside the tile, never into another card.
                    let rect = [slot.x + 16., slot.y + 52., width - 32., 75.].map(|f| f * self.scale);
                    self.text.push(TextOp {
                        text: note.encode_utf16().collect(),
                        font: Font::Body,
                        rect,
                        align: DWRITE_TEXT_ALIGNMENT_LEADING,
                        color: rgba(WHITE),
                        wrap: true,
                        clip: Some([rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]]),
                    });
                }
            }
            TIMER => {
                let profile = studio::profile();
                self.title(if profile.is_empty() { "Modo Foco" } else { &profile }, 0xE916, PURPLE);
                let time = remaining();
                self.line(
                    time.as_deref().unwrap_or(&format!("{:02}:00", studio::duration(false))),
                    Font::WidgetValue,
                    WHITE,
                    42.,
                    46.,
                );
                let status = if time.is_some() {
                    if timer_title() == "Pausado" { "▶ Retomar" } else { "Ⅱ Pausar" }
                } else if DONE.get() {
                    "Reiniciar foco"
                } else {
                    "Iniciar foco"
                };
                self.line(status, Font::Body, MUTED, 87., 23.);
                let fraction = POMODORO
                    .get()
                    .map(|t| t.left(Instant::now()).as_secs_f32() / t.total.as_secs_f32())
                    .unwrap_or(1.);
                self.block(16., 121., width - 32., 4., 2., [255, 255, 255, 28]);
                self.block(16., 121., (width - 32.) * fraction.clamp(0., 1.), 4., 2., PURPLE);
            }
            BATTERY => {
                self.title("Baterias", 0xE83F, GREEN);
                let device = peripherals::devices()
                    .into_iter()
                    .filter_map(|d| d.percent.map(|p| (d.category.label().to_owned(), p)))
                    .min_by_key(|v| v.1);
                let battery = crate::status::battery();
                let main = battery
                    .map(|b| (if b.charging { "Na tomada" } else { "Computador" }.to_owned(), b.percent))
                    .or_else(|| device.clone());
                if let Some((label, percent)) = main {
                    let color = if percent <= low_threshold() {
                        RED
                    } else if percent <= 30 {
                        GOLD
                    } else {
                        GREEN
                    };
                    if width < WIDTH {
                        self.ring(width / 2., 69., 29., percent, color);
                        self.label(&format!("{percent}%"), Font::Title, WHITE, 0., 51., width, 36., true);
                        self.label(&label, Font::Small, MUTED, 8., 102., width - 16., 18., true);
                    } else {
                        self.ring(54., 81., 32., percent, color);
                        self.label(&format!("{percent}%"), Font::Title, WHITE, 17., 63., 74., 36., true);
                        self.label(&label, Font::Title, WHITE, 106., 54., width - 123., 36., false);
                    }
                    if battery.is_some()
                        && let Some((name, value)) = device
                    {
                        if width < WIDTH {
                            self.label(
                                &format!("{name} · {value}%"),
                                Font::Small,
                                GREEN,
                                8.,
                                118.,
                                width - 16.,
                                18.,
                                true,
                            );
                        } else {
                            self.label(
                                &format!("{name} · {value}%"),
                                Font::Body,
                                GREEN,
                                106.,
                                87.,
                                width - 123.,
                                22.,
                                false,
                            );
                        }
                    }
                } else {
                    self.line("Sem leitura", Font::Title, WHITE, 48., 32.);
                    self.line("Ver dispositivos", Font::Body, MUTED, 83., 25.);
                }
            }
            PHOTO => {
                if let Some(photo) = board.photo.as_ref() {
                    let scale = (width / photo.width() as f32).max(HEIGHT / photo.height() as f32);
                    let left = slot.x + (width - photo.width() as f32 * scale) / 2.;
                    let top = slot.y + (HEIGHT - photo.height() as f32 * scale) / 2.;
                    let mut brush = Paint::default();
                    brush.shader = Pattern::new(
                        photo.as_ref(),
                        SpreadMode::Pad,
                        FilterQuality::Bilinear,
                        1.,
                        Transform::from_scale(scale, scale).post_translate(left, top),
                    );
                    self.pm.fill_path(&path, &brush, FillRule::Winding, self.transform, None);
                } else {
                    self.title("Foto", 0xEB9F, PURPLE);
                    self.label(&String::from_utf16_lossy(&[0xE710]), Font::IconLarge, WHITE, 0., 44., width, 37., true);
                    self.label("Escolher foto", Font::Body, MUTED, 6., 88., width - 12., 27., true);
                }
            }
            WEATHER => {
                let city = board.data.place.as_ref().map_or("Clima", |p| p.name.as_str());
                self.title(city, 0xE707, WHITE);
                if let Some(data) = board.forecast.value.as_ref() {
                    let (temp, condition) = data.now.split_once(" · ").unwrap_or((&data.now, ""));
                    self.label(temp, Font::WidgetValue, WHITE, 16., 40., 135., 48., false);
                    let (glyph, ink) = match condition {
                        "Céu limpo" => (0xE706, GOLD),
                        "Trovoadas" => (0xE945, GOLD),
                        "Neve" => (0xE9C8, WHITE),
                        "Chuva" => (0xE9C4, WHITE),
                        _ => (0xE753, WHITE),
                    };
                    self.label(&String::from_utf16_lossy(&[glyph]), Font::IconHero, ink, 209., 15., 80., 46., true);
                    self.label(condition, Font::Bold, WHITE, 162., 60., width - 175., 26., true);
                    self.block(15., 99., width - 30., 29., 11., [12, 40, 98, 76]);
                    if let Some(day) = data.days.first() {
                        self.label(day, Font::Body, WHITE, 22., 99., width - 44., 29., true);
                    }
                } else {
                    self.line(
                        if board.data.place.is_none() {
                            "Escolher uma cidade"
                        } else if board.forecast.pending.is_some() {
                            "Buscando previsão…"
                        } else {
                            "Previsão indisponível"
                        },
                        Font::Header,
                        WHITE,
                        46.,
                        36.,
                    );
                    self.line("Abrir previsão do tempo", Font::Body, [224, 238, 255, 255], 92., 26.);
                }
            }
            _ => {}
        }
        let stroke = tiny_skia::Stroke { width: 1.8, ..Default::default() };
        self.pm.stroke_path(&path, &panel::paint([255, 255, 255, 42]), &stroke, self.transform, None);
    }
}
impl Board {
    pub(super) fn render(&self) -> Option<Buffer> {
        let g = self.geometry?;
        let buf = Buffer::new(g.w, g.h)?;
        let bytes = unsafe { std::slice::from_raw_parts_mut(buf.bits, (g.w * g.h * 4) as usize) };
        bytes.fill(0);
        let pm = PixmapMut::from_bytes(bytes, g.w as u32, g.h as u32)?;
        let mut c = Canvas {
            pm,
            scale: g.scale,
            transform: Transform::from_scale(g.scale, g.scale),
            text: Vec::new(),
            slot: *self.slots.first()?,
        };
        for &slot in &self.slots {
            c.slot = slot;
            c.card(self);
        }
        let ops = c.text;
        drop(c.pm);
        self.text.as_ref()?.draw(buf.memdc, g.w, g.h, &ops);
        Some(buf)
    }
}
