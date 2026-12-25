use iced::Color;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeId {
    Violet,
    Lavender,
    Orchid,
    Plum,
    Nebula,
    Lilac,
    Velvet,
    Amethyst,
    Obsidian,
    Blossom,
    Dusk,
    Amber,
    Matcha,
    Moss,
    Frost,
    Ink,
    Midnight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub field: Color,
    pub deep: Color,
    pub raised: Color,
    pub ink: Color,
    pub ink2: Color,
    pub ink3: Color,
    pub hair: Color,
    pub tint: Color,
    pub accent: Color,
    pub on_accent: Color,
}

impl Palette {
    pub fn with_custom_accent(mut self, rgb: Option<[u8; 3]>, mode: ThemeMode) -> Self {
        if let Some([r, g, b]) = rgb {
            self.accent = Color::from_rgb8(r, g, b);
            let lum = 0.299 * (r as f32 / 255.0) + 0.587 * (g as f32 / 255.0) + 0.114 * (b as f32 / 255.0);
            self.on_accent = if lum > 0.62 {
                if mode == ThemeMode::Dark { self.deep } else { Color::from_rgb8(0x16, 0x10, 0x24) }
            } else {
                Color::WHITE
            };
        }
        self
    }
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::Violet,
        ThemeId::Lavender,
        ThemeId::Orchid,
        ThemeId::Plum,
        ThemeId::Nebula,
        ThemeId::Lilac,
        ThemeId::Velvet,
        ThemeId::Amethyst,
        ThemeId::Obsidian,
        ThemeId::Blossom,
        ThemeId::Dusk,
        ThemeId::Amber,
        ThemeId::Matcha,
        ThemeId::Moss,
        ThemeId::Frost,
        ThemeId::Ink,
        ThemeId::Midnight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Violet => "Violeta",
            ThemeId::Lavender => "Lavanda",
            ThemeId::Orchid => "Orquídea",
            ThemeId::Plum => "Ciruela",
            ThemeId::Nebula => "Nebulosa",
            ThemeId::Lilac => "Lila",
            ThemeId::Velvet => "Terciopelo",
            ThemeId::Amethyst => "Amatista",
            ThemeId::Obsidian => "Obsidiana",
            ThemeId::Blossom => "Flor",
            ThemeId::Dusk => "Ocaso",
            ThemeId::Amber => "Ámbar",
            ThemeId::Matcha => "Matcha",
            ThemeId::Moss => "Musgo",
            ThemeId::Frost => "Escarcha",
            ThemeId::Ink => "Tinta",
            ThemeId::Midnight => "Medianoche",
        }
    }

    pub fn is_purple_family(self) -> bool {
        matches!(
            self,
            ThemeId::Violet
                | ThemeId::Lavender
                | ThemeId::Orchid
                | ThemeId::Plum
                | ThemeId::Nebula
                | ThemeId::Lilac
                | ThemeId::Velvet
                | ThemeId::Amethyst
                | ThemeId::Obsidian
        )
    }

    pub fn palette(self, mode: ThemeMode) -> Palette {
        match (self, mode) {
            // === 6 PURPLE VARIATIONS ===
            (ThemeId::Violet, ThemeMode::Dark) => dark(
                0x231042, 0x190933, 0x311957, 0xf3ebff, 0xb6a0d9, 0xc89eff,
            ),
            (ThemeId::Violet, ThemeMode::Light) => light(
                0xdfc5ff, 0xd1b0ff, 0xf2e7ff, 0x1f1238, 0x4c3673, 0x5f1fd1,
            ),
            (ThemeId::Lavender, ThemeMode::Dark) => dark(
                0x272138, 0x1d182b, 0x342d49, 0xf4f1fa, 0xb7afc9, 0xd4befc,
            ),
            (ThemeId::Lavender, ThemeMode::Light) => light(
                0xecd8f7, 0xe1c7f0, 0xf8effd, 0x251c36, 0x56486e, 0x6f3eb3,
            ),
            (ThemeId::Orchid, ThemeMode::Dark) => dark(
                0x2b0d2c, 0x200621, 0x3c173d, 0xfcebf9, 0xc99ec8, 0xf59cf0,
            ),
            (ThemeId::Orchid, ThemeMode::Light) => light(
                0xf7cef5, 0xefbcf0, 0xfee8fd, 0x2c112d, 0x613863, 0x91168a,
            ),
            (ThemeId::Plum, ThemeMode::Dark) => dark(
                0x1f121e, 0x150a14, 0x2e1c2c, 0xf5eaf4, 0xb89db5, 0xe09cd0,
            ),
            (ThemeId::Plum, ThemeMode::Light) => light(
                0xe3c9df, 0xd6b7d1, 0xf3e3f1, 0x281525, 0x573953, 0x75205e,
            ),
            (ThemeId::Nebula, ThemeMode::Dark) => dark(
                0x0d081c, 0x060310, 0x181030, 0xeeeaff, 0xa49ac7, 0xb18cff,
            ),
            (ThemeId::Nebula, ThemeMode::Light) => light(
                0xd4cbf5, 0xc4b9ee, 0xeae5fb, 0x160e2c, 0x3f3363, 0x4d1ec2,
            ),
            (ThemeId::Lilac, ThemeMode::Dark) => dark(
                0x141d42, 0x0b1230, 0x1e2957, 0xededff, 0xa2a8d4, 0xa9b0ff,
            ),
            (ThemeId::Lilac, ThemeMode::Light) => light(
                0xd9ddff, 0xc8ceff, 0xeef0ff, 0x181938, 0x444673, 0x433dbf,
            ),
            // === 9 CLASSICS ===
            (ThemeId::Velvet, ThemeMode::Dark) => dark(
                0x1a1430, 0x130c26, 0x261f3f, 0xf0eefa, 0xaba8be, 0xbfafff,
            ),
            (ThemeId::Velvet, ThemeMode::Light) => light(
                0xefeaff, 0xe6e1ff, 0xfaf8ff, 0x201c2f, 0x5b5771, 0x6946bf,
            ),
            (ThemeId::Amethyst, ThemeMode::Dark) => dark(
                0x210b38, 0x160527, 0x321452, 0xf8ecff, 0xc39ee0, 0xe08cff,
            ),
            (ThemeId::Amethyst, ThemeMode::Light) => light(
                0xebd2ff, 0xdfbeff, 0xf7ebff, 0x240c3d, 0x5d367d, 0x7c22d6,
            ),
            (ThemeId::Obsidian, ThemeMode::Dark) => dark(
                0x0c0814, 0x05030a, 0x171126, 0xf4f0ff, 0x9b8db8, 0xb882ff,
            ),
            (ThemeId::Obsidian, ThemeMode::Light) => light(
                0xece6f7, 0xe0d7f2, 0xf8f5fd, 0x181026, 0x50426b, 0x6729cf,
            ),
            (ThemeId::Blossom, ThemeMode::Dark) => dark(
                0x2b0e1a, 0x210712, 0x391926, 0xfaecf0, 0xbca3ab, 0xfb9cc0,
            ),
            (ThemeId::Blossom, ThemeMode::Light) => light(
                0xffe5f0, 0xffdae7, 0xfff5fa, 0x2d1820, 0x6f515b, 0xb52e6f,
            ),
            (ThemeId::Dusk, ThemeMode::Dark) => dark(
                0x2d1001, 0x230900, 0x3b1c08, 0xfaede7, 0xbca69a, 0xff9670,
            ),
            (ThemeId::Dusk, ThemeMode::Light) => light(
                0xffe8d7, 0xffdeca, 0xfff7ef, 0x2d1a10, 0x6f5446, 0xb33700,
            ),
            (ThemeId::Amber, ThemeMode::Dark) => dark(
                0x231700, 0x1b0f00, 0x302303, 0xf5f0e5, 0xb4aa95, 0xffb84f,
            ),
            (ThemeId::Amber, ThemeMode::Light) => light(
                0xffedca, 0xf8e4bb, 0xfff9e9, 0x271e0a, 0x665940, 0x975800,
            ),
            (ThemeId::Matcha, ThemeMode::Dark) => dark(
                0x181c01, 0x101400, 0x232809, 0xeff2e6, 0xa9ae98, 0xcbe25c,
            ),
            (ThemeId::Matcha, ThemeMode::Light) => light(
                0xecf4d0, 0xe2ecc3, 0xf8fcec, 0x1e220e, 0x585e43, 0x5d6c00,
            ),
            (ThemeId::Moss, ThemeMode::Dark) => dark(
                0x02200f, 0x001708, 0x0c2d1a, 0xe8f3ec, 0x9cb1a2, 0x79dd9f,
            ),
            (ThemeId::Moss, ThemeMode::Light) => light(
                0xdef6e5, 0xd3eedb, 0xf3fdf6, 0x112418, 0x486251, 0x00713e,
            ),
            (ThemeId::Frost, ThemeMode::Dark) => dark(
                0x001e27, 0x00161e, 0x002a34, 0xe5f3f7, 0x95b0b8, 0x71d4ef,
            ),
            (ThemeId::Frost, ThemeMode::Light) => light(
                0xdaf5fd, 0xceecf6, 0xf1fdff, 0x08232a, 0x3f616b, 0x00718d,
            ),
            (ThemeId::Ink, ThemeMode::Dark) => dark(
                0x0a0a0a, 0x000000, 0x161616, 0xf5f5f5, 0xa3a3a3, 0xf5f5f5,
            ),
            (ThemeId::Ink, ThemeMode::Light) => light(
                0xffffff, 0xf4f4f5, 0xffffff, 0x0a0a0a, 0x5f5f66, 0x0a0a0a,
            ),
            (ThemeId::Midnight, ThemeMode::Dark) => dark(
                0x101320, 0x0b0e1a, 0x171c31, 0xf4f7ff, 0x98a4c2, 0xafc8f7,
            ),
            (ThemeId::Midnight, ThemeMode::Light) => light(
                0xf4f7ff, 0xe9eefb, 0xffffff, 0x101320, 0x5a6584, 0x4a69b0,
            ),
        }
    }

    #[allow(dead_code)]
    pub fn iced_theme(self, mode: ThemeMode) -> iced::Theme {
        let p = self.palette(mode);
        iced::Theme::custom(
            format!("Vortex {}", self.name()),
            iced::theme::Palette {
                background: p.field,
                text: p.ink,
                primary: p.accent,
                success: Color::from_rgb8(0x4a, 0xde, 0x80),
                danger: Color::from_rgb8(0xf8, 0x71, 0x71),
            },
        )
    }
}

fn hex(v: u32) -> Color {
    Color::from_rgb8(((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8)
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

fn dark(field: u32, deep: u32, raised: u32, ink: u32, ink3: u32, accent: u32) -> Palette {
    let field_c = hex(field);
    let ink_c = hex(ink);
    Palette {
        field: field_c,
        deep: hex(deep),
        raised: hex(raised),
        ink: ink_c,
        ink2: with_alpha(ink_c, 0.76),
        ink3: hex(ink3),
        hair: with_alpha(ink_c, 0.12),
        tint: with_alpha(ink_c, 0.07),
        accent: hex(accent),
        on_accent: field_c,
    }
}

fn light(field: u32, deep: u32, raised: u32, ink: u32, ink3: u32, accent: u32) -> Palette {
    let ink_c = hex(ink);
    Palette {
        field: hex(field),
        deep: hex(deep),
        raised: hex(raised),
        ink: ink_c,
        ink2: with_alpha(ink_c, 0.76),
        ink3: hex(ink3),
        hair: with_alpha(ink_c, 0.12),
        tint: with_alpha(ink_c, 0.06),
        accent: hex(accent),
        on_accent: Color::WHITE,
    }
}
