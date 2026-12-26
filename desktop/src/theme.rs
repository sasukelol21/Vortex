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
    Rose,
    Crimson,
    Coral,
    Dusk,
    Sunset,
    Amber,
    Gold,
    Matcha,
    Moss,
    Emerald,
    Sage,
    Teal,
    Frost,
    Cyan,
    Cobalt,
    Midnight,
    Ink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualStyle {
    Classic,
    LiquidGlass,
    Glow,
    Oled,
}

impl Default for VisualStyle {
    fn default() -> Self {
        Self::Classic
    }
}

impl VisualStyle {
    pub const ALL: &'static [VisualStyle] = &[
        VisualStyle::Classic,
        VisualStyle::LiquidGlass,
        VisualStyle::Glow,
        VisualStyle::Oled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            VisualStyle::Classic => "Clásico",
            VisualStyle::LiquidGlass => "Liquid Glass",
            VisualStyle::Glow => "Glow",
            VisualStyle::Oled => "OLED",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            VisualStyle::Classic => "Cristal esmerilado suave y equilibrado",
            VisualStyle::LiquidGlass => "Vidrio líquido traslúcido con brillos especulares",
            VisualStyle::Glow => "Bordes luminosos y resplandor de neón con tu color",
            VisualStyle::Oled => "Superficies negro puro con máximo contraste",
        }
    }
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
    pub style: VisualStyle,
}

impl Palette {
    pub fn with_visual_style(mut self, style: VisualStyle) -> Self {
        self.style = style;
        if style == VisualStyle::Oled {
            self.deep = Color::from_rgb8(0x04, 0x04, 0x06);
            self.field = Color::from_rgb8(0x08, 0x08, 0x0b);
            self.raised = Color::from_rgb8(0x11, 0x11, 0x16);
        }
        self
    }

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
        ThemeId::Rose,
        ThemeId::Crimson,
        ThemeId::Coral,
        ThemeId::Dusk,
        ThemeId::Sunset,
        ThemeId::Amber,
        ThemeId::Gold,
        ThemeId::Matcha,
        ThemeId::Moss,
        ThemeId::Emerald,
        ThemeId::Sage,
        ThemeId::Teal,
        ThemeId::Frost,
        ThemeId::Cyan,
        ThemeId::Cobalt,
        ThemeId::Midnight,
        ThemeId::Ink,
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
            ThemeId::Rose => "Rosa Neón",
            ThemeId::Crimson => "Carmesí",
            ThemeId::Coral => "Coral",
            ThemeId::Dusk => "Ocaso",
            ThemeId::Sunset => "Atardecer",
            ThemeId::Amber => "Ámbar",
            ThemeId::Gold => "Oro",
            ThemeId::Matcha => "Matcha",
            ThemeId::Moss => "Musgo",
            ThemeId::Emerald => "Esmeralda",
            ThemeId::Sage => "Salvia",
            ThemeId::Teal => "Turquesa",
            ThemeId::Frost => "Escarcha",
            ThemeId::Cyan => "Cian Eléctrico",
            ThemeId::Cobalt => "Cobalto",
            ThemeId::Midnight => "Medianoche",
            ThemeId::Ink => "Tinta",
        }
    }

    pub fn is_pack_color(self) -> bool {
        matches!(
            self,
            ThemeId::Rose
                | ThemeId::Crimson
                | ThemeId::Coral
                | ThemeId::Sunset
                | ThemeId::Gold
                | ThemeId::Emerald
                | ThemeId::Sage
                | ThemeId::Teal
                | ThemeId::Cyan
                | ThemeId::Cobalt
        )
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
            // === 10 NEW FULL-SPECTRUM COLORS ===
            (ThemeId::Rose, ThemeMode::Dark) => dark(
                0x290c1c, 0x1b0612, 0x3b1429, 0xfff0f7, 0xcf9ab8, 0xff5ca8,
            ),
            (ThemeId::Rose, ThemeMode::Light) => light(
                0xffe0ef, 0xffcde5, 0xfff5fa, 0x2e0c1f, 0x733a59, 0xd41c76,
            ),
            (ThemeId::Crimson, ThemeMode::Dark) => dark(
                0x26090d, 0x180407, 0x381016, 0xfff0f2, 0xc7959c, 0xff4d67,
            ),
            (ThemeId::Crimson, ThemeMode::Light) => light(
                0xffe0e4, 0xffccd3, 0xfff4f5, 0x2b0a0f, 0x733941, 0xc71834,
            ),
            (ThemeId::Coral, ThemeMode::Dark) => dark(
                0x2b1210, 0x1d0a08, 0x3d1c19, 0xfff2f0, 0xcba19c, 0xff7b6b,
            ),
            (ThemeId::Coral, ThemeMode::Light) => light(
                0xffe5e1, 0xffd5ce, 0xfff6f5, 0x2e1310, 0x75453f, 0xd13d2a,
            ),
            (ThemeId::Sunset, ThemeMode::Dark) => dark(
                0x2b1308, 0x1c0b04, 0x3e1e0f, 0xfff3eb, 0xcda48d, 0xff8c42,
            ),
            (ThemeId::Sunset, ThemeMode::Light) => light(
                0xffe8d6, 0xffd9bd, 0xfff7f0, 0x2e1608, 0x754b32, 0xc95208,
            ),
            (ThemeId::Gold, ThemeMode::Dark) => dark(
                0x211a04, 0x151002, 0x32280b, 0xfff9e6, 0xc7b98a, 0xffd24c,
            ),
            (ThemeId::Gold, ThemeMode::Light) => light(
                0xfff2c9, 0xfae6ad, 0xfffbeb, 0x292004, 0x6b5c2d, 0xa87700,
            ),
            (ThemeId::Emerald, ThemeMode::Dark) => dark(
                0x062118, 0x02150f, 0x0e3126, 0xebfff7, 0x8ec4b1, 0x2ee59d,
            ),
            (ThemeId::Emerald, ThemeMode::Light) => light(
                0xd8faec, 0xc2f2df, 0xf0fff9, 0x06261b, 0x2d6954, 0x008755,
            ),
            (ThemeId::Sage, ThemeMode::Dark) => dark(
                0x172121, 0x0f1717, 0x233030, 0xeef5f4, 0x9ab0ae, 0x84d6cf,
            ),
            (ThemeId::Sage, ThemeMode::Light) => light(
                0xdfeceb, 0xcfe2e0, 0xf2f8f8, 0x152221, 0x4b6361, 0x227871,
            ),
            (ThemeId::Teal, ThemeMode::Dark) => dark(
                0x042126, 0x02161a, 0x0b3138, 0xe8fbff, 0x88bac4, 0x2dd4bf,
            ),
            (ThemeId::Teal, ThemeMode::Light) => light(
                0xd4f7f4, 0xbceee9, 0xf0fffd, 0x062429, 0x2f646b, 0x007a6e,
            ),
            (ThemeId::Cyan, ThemeMode::Dark) => dark(
                0x051a29, 0x02101c, 0x0c283d, 0xeaf8ff, 0x8cb8d4, 0x38e8ff,
            ),
            (ThemeId::Cyan, ThemeMode::Light) => light(
                0xd6f4ff, 0xbeeaff, 0xf0fbff, 0x061d2e, 0x325d7a, 0x007aa6,
            ),
            (ThemeId::Cobalt, ThemeMode::Dark) => dark(
                0x081533, 0x040d21, 0x11224a, 0xedf4ff, 0x90a9d9, 0x5c9eff,
            ),
            (ThemeId::Cobalt, ThemeMode::Light) => light(
                0xdce9ff, 0xc8ddff, 0xf2f7ff, 0x0b1938, 0x3a5487, 0x1c5fd4,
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
        style: VisualStyle::Classic,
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
        style: VisualStyle::Classic,
    }
}
