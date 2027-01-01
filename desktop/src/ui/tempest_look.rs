//! The user's own theme and background picture for Tempest, like in the phone app.

use std::cell::RefCell;

use iced::widget::{button, column, container, image, row, slider, stack, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};
use serde::{Deserialize, Serialize};

use crate::app::{Message, VortexApp};
use crate::config::AppConfig;
use crate::theme::Palette;
use crate::ui::{txt, txt_bold, txt_med, txt_semi};

use super::tempest::{alpha, rgb, Look, Tone};

const ACCENTS: [u32; 7] = [0x2FD18B, 0x3B9BFF, 0xA77BFF, 0xFF5FA2, 0xFF4D5E, 0xFF8A2A, 0xFFD400];
const BACKGROUNDS: [u32; 7] = [0x0B1512, 0x0A1022, 0x0D0818, 0x1C0509, 0x000000, 0xFFF6DC, 0xF4F4F8];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CardStyle {
    #[default]
    Cristal,
    Solido,
    Minimal,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Custom {
    pub accent: u32,
    pub background: u32,
    pub cards: CardStyle,
    pub opacity: f32,
    pub corners: f32,
    pub size: f32,
}

impl Default for Custom {
    fn default() -> Self {
        Self {
            accent: 0x3B9BFF,
            background: 0x0A1022,
            cards: CardStyle::Cristal,
            opacity: 0.68,
            corners: 1.0,
            size: 1.0,
        }
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

fn bright(c: Color) -> bool {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b > 0.55
}

impl Look {
    /// Dark text on a light background.
    pub fn is_light(&self) -> bool {
        match self.tone {
            Tone::Amarillo => true,
            Tone::Personalizado => bright(rgb(self.custom.background)),
            _ => false,
        }
    }

    /// Fill and text colour of the main buttons.
    pub fn button_colors(&self) -> Option<(Color, Color)> {
        match self.tone {
            Tone::Amarillo => Some((rgb(0xFFD400), rgb(0x1D1A08))),
            Tone::Personalizado => {
                let accent = rgb(self.custom.accent);
                let on = if bright(accent) { rgb(0x101018) } else { Color::WHITE };
                Some((accent, on))
            }
            _ => None,
        }
    }
}

pub fn palette(c: &Custom) -> Palette {
    let bg = rgb(c.background);
    let light = bright(bg);
    let raised = mix(bg, Color::WHITE, if light { 0.85 } else { 0.12 });
    let ink = rgb(if light { 0x16141F } else { 0xF5F2FF });
    let accent = rgb(c.accent);
    Palette {
        field: bg,
        deep: bg,
        raised,
        ink,
        ink2: alpha(ink, 0.80),
        ink3: rgb(if light { 0x66617A } else { 0x9A95AD }),
        hair: alpha(ink, 0.12),
        tint: alpha(ink, 0.06),
        accent: if light { mix(accent, Color::BLACK, 0.45) } else { accent },
        on_accent: if light || bright(accent) && !light { rgb(0x101018) } else { Color::WHITE },
        style: crate::theme::VisualStyle::Classic,
    }
}

// ---------------------------------------------------------------------------
// Background
// ---------------------------------------------------------------------------

/// Soft gradient made from the chosen colours.
fn gradient(c: &Custom) -> image::Handle {
    thread_local! {
        static CACHE: RefCell<Option<((u32, u32), image::Handle)>> = const { RefCell::new(None) };
    }
    CACHE.with(|cache| {
        let key = (c.background, c.accent);
        if let Some((k, h)) = cache.borrow().as_ref() {
            if *k == key {
                return h.clone();
            }
        }
        let (bg, accent) = (rgb(c.background), rgb(c.accent));
        let (w, h) = (320u32, 200u32);
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let glow = |cx: f32, cy: f32, r: f32| {
                    let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / r;
                    (1.0 - d).clamp(0.0, 1.0).powf(1.6)
                };
                let col = mix(bg, accent, glow(60.0, -10.0, 210.0) * 0.34 + glow(280.0, 215.0, 150.0) * 0.18);
                let n = ((x * 7 + y * 13) % 5) as f32 * 0.25 - 0.5;
                for v in [col.r, col.g, col.b] {
                    px.push((v * 255.0 + n) as u8);
                }
                px.push(255);
            }
        }
        let handle = image::Handle::from_rgba(w, h, px);
        *cache.borrow_mut() = Some((key, handle.clone()));
        handle
    })
}

pub const MAX_PHOTOS: u32 = 20;

fn wallpaper_path(slot: u32) -> std::path::PathBuf {
    let name = match slot {
        0 => "tempest_wallpaper.jpg".to_string(),
        n => format!("tempest_wallpaper_{n}.jpg"),
    };
    AppConfig::config_path().with_file_name(name)
}

/// Saves the chosen pictures after the ones already there; returns how many could be added.
pub fn import_wallpapers(sources: &[std::path::PathBuf], have: u32) -> Result<u32, String> {
    let mut added = 0;
    let mut error = "Ya tienes el máximo de 20 fotos".to_string();
    for source in sources {
        if have + added >= MAX_PHOTOS {
            break;
        }
        match import_wallpaper(source, have + added) {
            Ok(()) => added += 1,
            Err(e) => error = e,
        }
    }
    if added == 0 {
        Err(error)
    } else {
        Ok(added)
    }
}

/// Keeps a screen-sized copy, so the picture still works if the original is moved.
fn import_wallpaper(source: &std::path::Path, slot: u32) -> Result<(), String> {
    let img = ::image::open(source).map_err(|_| "No se pudo abrir esa imagen".to_string())?;
    let img = if img.width() > 1920 || img.height() > 1200 {
        img.resize(1920, 1200, ::image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let path = wallpaper_path(slot);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    img.to_rgb8()
        .save(&path)
        .map_err(|e| format!("No se pudo guardar el fondo: {e}"))
}

pub fn delete_wallpapers() {
    for slot in 0..MAX_PHOTOS {
        let _ = std::fs::remove_file(wallpaper_path(slot));
    }
    forget_thumbnails();
}

/// Removes one picture and moves the following ones up, so there are no gaps.
pub fn delete_wallpaper_at(slot: u32, count: u32) {
    let _ = std::fs::remove_file(wallpaper_path(slot));
    for next in slot + 1..count {
        let _ = std::fs::rename(wallpaper_path(next), wallpaper_path(next - 1));
    }
    forget_thumbnails();
}

thread_local! {
    static THUMBNAILS: RefCell<std::collections::HashMap<u32, Option<image::Handle>>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Call whenever the saved pictures change.
pub fn forget_thumbnails() {
    THUMBNAILS.with(|t| t.borrow_mut().clear());
}

/// Small preview of a saved picture, made once.
fn thumbnail(slot: u32) -> Option<image::Handle> {
    THUMBNAILS.with(|t| {
        t.borrow_mut()
            .entry(slot)
            .or_insert_with(|| {
                let small = ::image::open(wallpaper_path(slot))
                    .ok()?
                    .resize_to_fill(240, 150, ::image::imageops::FilterType::Triangle)
                    .to_rgba8();
                let (w, h) = small.dimensions();
                Some(image::Handle::from_rgba(w, h, small.into_raw()))
            })
            .clone()
    })
}

/// The added pictures: click one to show it, or remove just that one.
fn gallery<'a>(look: &Look, p: Palette, count: u32) -> Element<'a, Message> {
    let mut rows = column![].spacing(10);
    let slots: Vec<u32> = (0..count).collect();
    for chunk in slots.chunks(4) {
        let mut line = row![].spacing(10);
        for &slot in chunk {
            let current = slot == look.photo;
            let picture: Element<'a, Message> = match thumbnail(slot) {
                Some(h) => image(h).width(120).height(75).into(),
                None => Space::new(120, 75).into(),
            };
            let show = button(picture)
                .padding(3)
                .style(move |_, _| button::Style {
                    background: current.then(|| Background::Color(p.accent)),
                    border: Border { radius: 8.0.into(), ..Default::default() },
                    ..Default::default()
                })
                .on_press(Message::ShowWallpaper(slot));
            line = line.push(
                column![show, pill(p, "Quitar", false, Message::RemoveWallpaperAt(slot))]
                    .spacing(6)
                    .align_x(Alignment::Center),
            );
        }
        rows = rows.push(line);
    }
    rows.into()
}

struct Picture {
    rev: u32,
    source: Option<::image::RgbaImage>,
    shown: Option<(u32, image::Handle)>,
}

/// The picture with the wanted blur; decoded once and reused between frames.
fn wallpaper(rev: u32, slot: u32, blur: f32) -> Option<image::Handle> {
    thread_local! {
        static CACHE: RefCell<Option<Picture>> = const { RefCell::new(None) };
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.as_ref().map(|c| c.rev) != Some(rev) {
            let source = ::image::open(wallpaper_path(slot)).ok().map(|i| i.to_rgba8());
            *cache = Some(Picture { rev, source, shown: None });
        }
        let picture = cache.as_mut()?;
        let step = blur.round().clamp(0.0, 20.0) as u32;
        if picture.shown.as_ref().map(|s| s.0) != Some(step) {
            let source = picture.source.as_ref()?;
            let (w, h, pixels) = if step == 0 {
                (source.width(), source.height(), source.as_raw().clone())
            } else {
                // Blurring a small copy is quick and looks the same once stretched.
                let w = 480.min(source.width());
                let h = (source.height() * w / source.width()).max(1);
                let small = ::image::imageops::resize(source, w, h, ::image::imageops::FilterType::Triangle);
                (w, h, ::image::imageops::blur(&small, step as f32 * 0.5).into_raw())
            };
            picture.shown = Some((step, image::Handle::from_rgba(w, h, pixels)));
        }
        picture.shown.as_ref().map(|s| s.1.clone())
    })
}

/// Background for the custom theme and for a chosen picture; `None` keeps the built-in one.
pub fn background<'a>(look: &Look, p: Palette) -> Option<Element<'a, Message>> {
    let full = |h: image::Handle, fit: iced::ContentFit| {
        image(h).width(Length::Fill).height(Length::Fill).content_fit(fit)
    };
    if look.wallpaper {
        if let Some(handle) = wallpaper(look.wallpaper_rev, look.photo, look.blur) {
            let shade = alpha(p.deep, look.dim);
            return Some(
                stack![
                    full(handle, iced::ContentFit::Cover),
                    container(Space::new(Length::Fill, Length::Fill)).style(move |_| container::Style {
                        background: Some(Background::Color(shade)),
                        ..Default::default()
                    }),
                ]
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            );
        }
    }
    (look.tone == Tone::Personalizado)
        .then(|| full(gradient(&look.custom), iced::ContentFit::Fill).into())
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn pill<'a>(p: Palette, label: &'a str, active: bool, msg: Message) -> Element<'a, Message> {
    button(txt_semi(label).size(12))
        .padding([9, 15])
        .style(move |_, status| {
            let over = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if active {
                    p.accent
                } else {
                    alpha(p.ink, if over { 0.14 } else { 0.07 })
                })),
                text_color: if active { p.on_accent } else { p.ink },
                border: Border { radius: 14.0.into(), ..Default::default() },
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
}

fn dots<'a>(p: Palette, colors: &[u32], selected: u32, msg: impl Fn(u32) -> Message) -> Element<'a, Message> {
    let mut r = row![].spacing(10);
    for &c in colors {
        let active = c == selected;
        r = r.push(
            button(Space::new(30, 30))
                .padding(0)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(rgb(c))),
                    border: Border {
                        color: if active { p.ink } else { alpha(p.ink, 0.25) },
                        width: if active { 3.0 } else { 1.5 },
                        radius: 15.0.into(),
                    },
                    ..Default::default()
                })
                .on_press(msg(c)),
        );
    }
    r.into()
}

fn ranged<'a>(
    p: Palette,
    label: &'a str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    row![
        txt_med(label).size(12).color(p.ink).width(Length::Fixed(100.0)),
        slider(range, value, change).step(step).on_release(Message::SaveTempestLook),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

pub fn settings<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let look = app.look;
    let custom = look.custom;
    // A button saves at once; a slider previews and saves when released.
    let set = move |change: &dyn Fn(&mut Look)| {
        let mut next = look;
        change(&mut next);
        Message::SetTempestLook(next)
    };
    let mut c = column![].spacing(10);

    if look.tone == Tone::Personalizado {
        c = c
            .push(txt_bold("Tu tema").size(15).color(p.ink))
            .push(txt("Color principal").size(12).color(p.ink3))
            .push(dots(p, &ACCENTS, custom.accent, move |v| set(&|l| l.custom.accent = v)))
            .push(txt("Color de fondo").size(12).color(p.ink3))
            .push(dots(p, &BACKGROUNDS, custom.background, move |v| set(&|l| l.custom.background = v)))
            .push(txt("Tarjetas").size(12).color(p.ink3))
            .push(
                row![
                    pill(p, "Cristal", custom.cards == CardStyle::Cristal, set(&|l| l.custom.cards = CardStyle::Cristal)),
                    pill(p, "Sólido", custom.cards == CardStyle::Solido, set(&|l| l.custom.cards = CardStyle::Solido)),
                    pill(p, "Minimalista", custom.cards == CardStyle::Minimal, set(&|l| l.custom.cards = CardStyle::Minimal)),
                ]
                .spacing(8),
            );
        if custom.cards == CardStyle::Cristal {
            c = c.push(ranged(p, "Opacidad", custom.opacity, 0.1..=1.0, 0.02, move |v| {
                let mut next = look;
                next.custom.opacity = v;
                Message::PreviewTempestLook(next)
            }));
        }
        c = c
            .push(ranged(p, "Esquinas", custom.corners, 0.0..=1.6, 0.05, move |v| {
                let mut next = look;
                next.custom.corners = v;
                Message::PreviewTempestLook(next)
            }))
            .push(txt("Tamaño de letra y botones").size(12).color(p.ink3))
            .push(
                row![
                    pill(p, "Pequeño", custom.size < 0.95, set(&|l| l.custom.size = 0.9)),
                    pill(p, "Normal", (0.95..=1.05).contains(&custom.size), set(&|l| l.custom.size = 1.0)),
                    pill(p, "Grande", custom.size > 1.05, set(&|l| l.custom.size = 1.1)),
                ]
                .spacing(8),
            )
            .push(pill(p, "Restablecer", false, set(&|l| l.custom = Custom::default())))
            .push(Space::with_height(8));
    }

    c.push(picture_settings(app, p)).into()
}

/// The background picture controls, shown under "Tema" and under "Fondo".
pub fn picture_settings<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let look = app.look;
    let mut c = column![txt_bold("Tu fondo").size(15).color(p.ink)].spacing(10);
    let photos = if look.wallpaper { look.photos.max(1) } else { 0 };
    let add = if photos == 0 { "Elegir fotos" } else { "Añadir fotos" };
    let mut buttons = row![pill(p, add, false, Message::PickWallpaper)].spacing(8);
    if photos > 1 {
        buttons = buttons.push(pill(p, "Siguiente", false, Message::NextWallpaper));
    }
    if look.wallpaper {
        let remove = "Quitar todas";
        buttons = buttons.push(pill(p, remove, false, Message::RemoveWallpaper));
    }
    c = c.push(buttons).push(
        txt("Puedes elegir varias fotos para que vayan cambiando solas. Aviso: así la app usa más memoria, procesador y gráfica, y cuanto más rápido cambien, más gasta.")
            .size(12)
            .color(p.ink3),
    );
    if photos > 0 {
        c = c.push(gallery(&look, p, photos));
    }
    if photos > 1 {
        let every = |secs: u32| {
            let mut next = look;
            next.every = secs;
            Message::SetTempestLook(next)
        };
        c = c
            .push(txt(format!("{photos} fotos · cambiar cada")).size(12).color(p.ink3))
            .push(
                row![
                    pill(p, "15 s", look.every == 15, every(15)),
                    pill(p, "1 min", look.every == 60, every(60)),
                    pill(p, "5 min", look.every == 300, every(300)),
                    pill(p, "No cambiar", look.every == 0, every(0)),
                ]
                .spacing(8),
            );
    }
    if look.wallpaper {
        c = c
            .push(ranged(p, "Oscurecer", look.dim, 0.0..=0.9, 0.02, move |v| {
                let mut next = look;
                next.dim = v;
                Message::PreviewTempestLook(next)
            }))
            .push(ranged(p, "Desenfoque", look.blur, 0.0..=20.0, 1.0, move |v| {
                let mut next = look;
                next.blur = v;
                Message::PreviewTempestLook(next)
            }));
    }
    c.into()
}
