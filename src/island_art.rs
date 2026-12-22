//! All artwork comes from the original 1672 × 941 reference sheet.
//! Only the gallery uses the example text. Live values are drawn by DirectWrite.
use std::sync::OnceLock;
use tiny_skia::{IntRect, Pixmap};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Art {
    Music,
    Battery,
    Accessory,
    Recording,
    Call,
    Chat,
    Calendar,
    Weather,
    Network,
    Bluetooth,
    Volume,
    Notification,
    Focus,
    Cpu,
}

pub(crate) const ALL: [Art; 14] = [
    Art::Music,
    Art::Battery,
    Art::Accessory,
    Art::Recording,
    Art::Call,
    Art::Chat,
    Art::Calendar,
    Art::Weather,
    Art::Network,
    Art::Bluetooth,
    Art::Volume,
    Art::Notification,
    Art::Focus,
    Art::Cpu,
];

impl Art {
    pub(crate) fn sample(self) -> (&'static str, &'static str, u16) {
        match self {
            Self::Music => ("Música", "", 0xE8D6),
            Self::Battery => ("Bateria", "85%", 0xE83F),
            Self::Accessory => ("Acessório", "80%", 0xE7F6),
            Self::Recording => ("Gravação", "01:25", 0xE7C8),
            Self::Call => ("Ligação", "03:42", 0xE717),
            Self::Chat => ("ChatGPT", "•••", 0xE8BD),
            Self::Calendar => ("Calendário", "14:00", 0xE787),
            Self::Weather => ("Clima", "26°", 0xE706),
            Self::Network => ("Rede", "Conectado", 0xE701),
            Self::Bluetooth => ("Bluetooth", "Ligado", 0xE702),
            Self::Volume => ("Som", "65%", 0xE767),
            Self::Notification => ("Notificação", "", 0xEA8F),
            Self::Focus => ("Pomodoro", "18:42", 0xE916),
            Self::Cpu => ("Desempenho", "32%", 0xE9D9),
        }
    }

    fn images(self) -> &'static (Pixmap, Pixmap) {
        static CACHE: OnceLock<[(Pixmap, Pixmap); 14]> = OnceLock::new();
        &CACHE.get_or_init(|| {
            let sheet = Pixmap::decode_png(include_bytes!("../assets/ilha-14.png")).expect("embedded island sheet");
            ALL.map(|art| {
                let i = art as usize;
                let row = i % 7;
                let (x, w) = if i < 7 { (262, 538) } else { (1099, 531) };
                let (y, h) = [(154, 82), (266, 81), (375, 79), (479, 79), (581, 80), (682, 78), (789, 76)][row];
                let (cx, cy, side) = [
                    (328, 195, 54),
                    (334, 306, 74),
                    (331, 414, 54),
                    (329, 518, 55),
                    (331, 618, 54),
                    (332, 720, 60),
                    (334, 827, 58),
                    (1166, 194, 60),
                    (1170, 307, 66),
                    (1168, 413, 58),
                    (1170, 517, 58),
                    (1172, 617, 58),
                    (1168, 719, 58),
                    (1167, 826, 60),
                ][i];
                let crop = |x, y, w, h| sheet.clone_rect(IntRect::from_xywh(x, y, w, h).unwrap()).unwrap();
                let preview = crop(x, y, w, h);
                let icon = crop(cx - side / 2, cy - side / 2, side as u32, side as u32);
                (preview, icon)
            })
        })[self as usize]
    }
    pub(crate) fn icon(self) -> &'static Pixmap {
        &self.images().1
    }
    pub(crate) fn panel_preview(self) -> Pixmap {
        let mut pm = self.images().0.clone();
        // Panel DIB is BGRA. Leave the original RGBA sprites untouched.
        for pixel in pm.data_mut().chunks_exact_mut(4) {
            pixel.swap(0, 2)
        }
        pm
    }
}

#[test]
fn original_sheet_covers_each_island_state() {
    for (i, art) in ALL.into_iter().enumerate() {
        assert_eq!(i, art as usize);
        let (preview, icon) = art.images();
        assert!(preview.width() > 520 && preview.height() >= 76);
        assert!(icon.data().chunks_exact(4).filter(|p| p[..3].iter().any(|&v| v > 130)).count() > 170);
        assert!(
            art.panel_preview()
                .data()
                .chunks_exact(4)
                .zip(preview.data().chunks_exact(4))
                .all(|(b, r)| b == [r[2], r[1], r[0], r[3]])
        );
        if let Some(dir) = std::env::var_os("WINDOWSOS_ART_EXPORT") {
            let file = std::path::Path::new(&dir).join(format!("{:02}-{}.png", i + 1, art.sample().0));
            preview.save_png(file).unwrap();
        }
    }
}
