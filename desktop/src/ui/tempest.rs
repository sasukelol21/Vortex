//! Vortex Tempest Edition: the same engine as Vortex with its own look.
//! Built with `cargo build --release --features tempest`; the normal build never shows any of this.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use chrono::Timelike;
use iced::widget::{
    button, column, container, image, mouse_area, row, scrollable, stack, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Radians};
use serde::{Deserialize, Serialize};

use crate::api::TrackItem;
use crate::app::{Message, Screen, SettingsTab, VortexApp, MAIN_SCROLL_ID};
use crate::config::{AppConfig, RepeatMode};
use crate::theme::{Palette, VisualStyle};
use crate::ui::scrubber::IslandScrubber;
use crate::ui::tempest_look::{self, CardStyle, Custom};
use crate::ui::{cover_box, format_ms, icons, thin_scrollbar_style, txt, txt_bold, txt_med, txt_semi};

#[path = "tempest_pages.rs"]
mod pages;
pub use pages::{artist, library, popup, search};

pub const ENABLED: bool = cfg!(feature = "tempest");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Layout {
    #[default]
    Clasica,
    Panel,
    Movil,
    Burbuja,
}

impl Layout {
    pub const ALL: [Layout; 4] = [Layout::Clasica, Layout::Panel, Layout::Movil, Layout::Burbuja];

    pub fn label(self) -> &'static str {
        match self {
            Layout::Clasica => "Clásica",
            Layout::Panel => "Panel",
            Layout::Movil => "Móvil",
            Layout::Burbuja => "Burbuja",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Layout::Clasica => "Menú a la izquierda y barra flotante",
            Layout::Panel => "Lo que suena, a la derecha",
            Layout::Movil => "Como la app del móvil",
            Layout::Burbuja => "Menú arriba y disco flotante",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tone {
    #[default]
    Tempestad,
    Morado,
    Amarillo,
    Rojo,
    Personalizado,
}

impl Tone {
    pub const ALL: [Tone; 5] =
        [Tone::Tempestad, Tone::Morado, Tone::Amarillo, Tone::Rojo, Tone::Personalizado];

    pub fn label(self) -> &'static str {
        match self {
            Tone::Tempestad => "Tempestad",
            Tone::Morado => "Morado oscuro",
            Tone::Amarillo => "Amarillo cristal",
            Tone::Rojo => "Rojo oscuro",
            Tone::Personalizado => "Personalizado",
        }
    }
}

/// Tempest keeps its appearance in its own file, so the normal app's settings are never touched.
/// Playlists, favourites and history stay in the shared Vortex data.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub layout: Layout,
    pub tone: Tone,
    pub custom: Custom,
    /// A picture chosen by the user is shown behind everything.
    pub wallpaper: bool,
    /// Changes with every new picture so the old one is not reused.
    pub wallpaper_rev: u32,
    /// How many pictures were added (a picture chosen before this existed counts as one).
    pub photos: u32,
    /// The picture on screen.
    pub photo: u32,
    /// Seconds between pictures; 0 keeps the same one.
    pub every: u32,
    pub dim: f32,
    pub blur: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            tone: Tone::default(),
            custom: Custom::default(),
            wallpaper: false,
            wallpaper_rev: 0,
            photos: 0,
            photo: 0,
            every: 60,
            dim: 0.55,
            blur: 0.0,
        }
    }
}

impl Look {
    fn path() -> std::path::PathBuf {
        AppConfig::config_path().with_file_name("tempest.json")
    }

    pub fn load() -> Self {
        if !ENABLED {
            return Self::default();
        }
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let path = Self::path();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(path, text);
        }
    }
}

pub(super) fn rgb(v: u32) -> Color {
    Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub(super) fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn palette(look: &Look) -> Palette {
    let tone = look.tone;
    if tone == Tone::Personalizado {
        return tempest_look::palette(&look.custom);
    }
    // field, deep, raised, ink, ink3, accent, on_accent
    let (field, deep, raised, ink, ink3, accent, on) = match tone {
        Tone::Tempestad => (0x0B1430, 0x070C1B, 0x17264A, 0xEEF4FF, 0x8A9BC2, 0x59E1FF, 0x04121F),
        Tone::Morado => (0x170E2E, 0x100A20, 0x2A1C4E, 0xF5F2FF, 0xA99FC4, 0xA77BFF, 0x140B26),
        Tone::Amarillo => (0xFFF8CF, 0xFFFBE4, 0xFFFFFF, 0x1D1A08, 0x575230, 0x8A6500, 0xFFFFFF),
        Tone::Rojo | Tone::Personalizado => (0x24060B, 0x180408, 0x440E17, 0xFFF1F1, 0xC79298, 0xFF3B4E, 0x1A0306),
    };
    Palette {
        field: rgb(field),
        deep: rgb(deep),
        raised: rgb(raised),
        ink: rgb(ink),
        ink2: alpha(rgb(ink), 0.78),
        ink3: rgb(ink3),
        hair: alpha(rgb(ink), 0.12),
        tint: alpha(rgb(ink), 0.06),
        accent: rgb(accent),
        on_accent: rgb(on),
        style: VisualStyle::Classic,
    }
}

/// Bright fill for buttons and progress (the mobile yellow is too light to use as text colour).
fn fill(app: &VortexApp, p: Palette) -> (Color, Color) {
    app.look.button_colors().unwrap_or((p.accent, p.on_accent))
}

trait HideShadow {
    fn hidden_if(self, hide: bool) -> Self;
}

impl HideShadow for iced::Shadow {
    fn hidden_if(self, hide: bool) -> Self {
        if hide {
            iced::Shadow::default()
        } else {
            self
        }
    }
}

fn glass(app: &VortexApp, p: Palette, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    let light = app.look.is_light();
    let custom = (app.look.tone == Tone::Personalizado).then_some(app.look.custom);
    let radius = radius * custom.map_or(1.0, |c| c.corners);
    let fill = match custom {
        Some(c) => alpha(
            p.raised,
            match c.cards {
                CardStyle::Cristal => c.opacity,
                CardStyle::Solido => 1.0,
                CardStyle::Minimal => 0.0,
            },
        ),
        None if light => alpha(Color::WHITE, 0.66),
        None => alpha(p.raised, 0.68),
    };
    // The software renderer draws blurred shadows as dark blocks, so it gets none.
    let flat = app.boot_ultra_light || custom.is_some_and(|c| c.cards == CardStyle::Minimal);
    let yellow = app.look.tone == Tone::Amarillo;
    move |_| container::Style {
        background: Some(Background::Color(fill)),
        // No outline: a one-pixel line around a rounded card comes out jagged.
        border: Border { radius: radius.into(), ..Default::default() },
        shadow: iced::Shadow {
            color: if yellow {
                Color::from_rgba8(150, 115, 0, 0.16)
            } else {
                alpha(Color::BLACK, if light { 0.12 } else { 0.30 })
            },
            offset: iced::Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        }
        .hidden_if(flat),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Background: painted once per colour into a small image and stretched.
// ---------------------------------------------------------------------------

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn triple(v: u32) -> [f32; 3] {
    [((v >> 16) & 255) as f32, ((v >> 8) & 255) as f32, (v & 255) as f32]
}

fn stops(t: f32, list: &[(f32, u32)]) -> [f32; 3] {
    for pair in list.windows(2) {
        if t <= pair[1].0 {
            return mix(triple(pair[0].1), triple(pair[1].1), (t - pair[0].0) / (pair[1].0 - pair[0].0));
        }
    }
    triple(list[list.len() - 1].1)
}

fn paint_background(tone: Tone) -> image::Handle {
    let (w, h) = (320u32, 200u32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            // Position on a 1280x800 window.
            let (fx, fy) = (x as f32 * 4.0, y as f32 * 4.0);
            let blob = |cx: f32, cy: f32, r: f32| {
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() / r;
                (1.0 - d).clamp(0.0, 1.0).powf(1.6)
            };
            let c = if tone == Tone::Amarillo {
                let t = ((fx * 0.26 + fy * 0.97) / (1280.0 * 0.26 + 800.0 * 0.97)).clamp(0.0, 1.0);
                let base = stops(t, &[(0.0, 0xFFE766), (0.38, 0xFFF8CF), (0.62, 0xFFFDF0), (1.0, 0xFFDD33)]);
                let base = mix(base, triple(0xFFFFFF), blob(380.0, 90.0, 420.0) * 0.8);
                mix(base, triple(0xFFC400), blob(1040.0, 780.0, 420.0) * 0.45)
            } else {
                let (top, mid, end) = match tone {
                    Tone::Morado => (0x3A2170, 0x170E2E, 0x0D0818),
                    Tone::Rojo => (0x5A0A14, 0x24060B, 0x120306),
                    _ => (0x1B3A7A, 0x0B1430, 0x05080F),
                };
                let d = (((fx - 256.0) / 1000.0).powi(2) + ((fy + 80.0) / 750.0).powi(2)).sqrt();
                let base = stops(d, &[(0.0, top), (0.48, mid), (1.0, end)]);
                mix(base, triple(top), blob(1100.0, 850.0, 500.0) * 0.45)
            };
            // Tiny ordered noise avoids visible bands when the image is stretched.
            let n = ((x * 7 + y * 13) % 5) as f32 * 0.25 - 0.5;
            px.extend_from_slice(&[(c[0] + n) as u8, (c[1] + n) as u8, (c[2] + n) as u8, 255]);
        }
    }
    image::Handle::from_rgba(w, h, px)
}

pub fn background<'a>(look: &Look, p: Palette) -> Element<'a, Message> {
    if let Some(own) = tempest_look::background(look, p) {
        return own;
    }
    let tone = look.tone;
    static CACHE: [OnceLock<image::Handle>; 5] =
        [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let idx = Tone::ALL.iter().position(|t| *t == tone).unwrap_or(0);
    let handle = CACHE[idx].get_or_init(|| paint_background(tone)).clone();
    image(handle)
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(iced::ContentFit::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Shared pieces
// ---------------------------------------------------------------------------

/// Circular copy of a cover (the normal one only has rounded corners).
fn round_art(handle: &image::Handle) -> image::Handle {
    thread_local! {
        static CACHE: RefCell<HashMap<iced::advanced::image::Id, image::Handle>> = RefCell::new(HashMap::new());
    }
    let image::Handle::Rgba { width, height, pixels, .. } = handle else {
        return handle.clone();
    };
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 24 {
            cache.clear();
        }
        cache
            .entry(handle.id())
            .or_insert_with(|| {
                let (w, h) = (*width, *height);
                let mut out = pixels.to_vec();
                let r = w.min(h) as f32 / 2.0;
                for y in 0..h {
                    for x in 0..w {
                        let dx = x as f32 + 0.5 - w as f32 / 2.0;
                        let dy = y as f32 + 0.5 - h as f32 / 2.0;
                        let cover = (r - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                        let a = ((y * w + x) * 4 + 3) as usize;
                        out[a] = (out[a] as f32 * cover) as u8;
                    }
                }
                image::Handle::from_rgba(w, h, out)
            })
            .clone()
    })
}

fn current_art(app: &VortexApp) -> Option<&image::Handle> {
    let track = app.current_track()?;
    app.current_cover.as_ref().or_else(|| app.cover_cache.get(&track.id))
}

/// The spinning record.
pub fn disc<'a>(app: &'a VortexApp, p: Palette, size: f32) -> Element<'a, Message> {
    let angle = app.disc_angle;
    button(record(current_art(app), p, size, angle))
        .padding(0)
        .style(|_, _| button::Style::default())
        .on_press(Message::Navigate(Screen::Lyrics))
        .into()
}

fn record<'a>(art: Option<&image::Handle>, p: Palette, size: f32, angle: f32) -> Element<'a, Message> {
    match art {
        Some(h) => image(round_art(h))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(iced::ContentFit::Cover)
            .rotation(Radians(angle % std::f32::consts::TAU))
            .into(),
        None => container(icons::music_note(size * 0.4, p.accent))
            .width(size)
            .height(size)
            .center_x(size)
            .center_y(size)
            .style(move |_| container::Style {
                background: Some(Background::Color(p.raised)),
                border: Border { radius: (size / 2.0).into(), ..Default::default() },
                ..Default::default()
            })
            .into(),
    }
}

fn round_button<'a>(
    icon: Element<'a, Message>,
    size: f32,
    bg: Color,
    hover: Color,
    msg: Message,
) -> Element<'a, Message> {
    button(container(icon).center_x(Length::Fill).center_y(Length::Fill))
        .width(size)
        .height(size)
        .padding(0)
        .style(move |_, status| {
            let over = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(Background::Color(if over { hover } else { bg })),
                border: Border { radius: (size / 2.0).into(), ..Default::default() },
                ..Default::default()
            }
        })
        .on_press(msg)
        .into()
}

fn small<'a>(icon: Element<'a, Message>, p: Palette, msg: Message) -> Element<'a, Message> {
    round_button(icon, 30.0, Color::TRANSPARENT, alpha(p.ink, 0.12), msg)
}

fn heart<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    match app.current_track() {
        Some(tr) => {
            let liked = app.is_liked(&tr.id);
            small(
                icons::heart(17.0, if liked { p.accent } else { p.ink2 }, liked).into(),
                p,
                Message::ToggleLike(tr.clone()),
            )
        }
        None => Space::with_width(30).into(),
    }
}

fn transport<'a>(app: &'a VortexApp, p: Palette, big: f32) -> Element<'a, Message> {
    let dark = p.deep;
    let light = p.ink;
    let play: Element<'a, Message> = if app.is_playing {
        icons::pause(big * 0.38, dark).into()
    } else {
        icons::play(big * 0.38, dark).into()
    };
    row![
        small(icons::prev(16.0, p.ink).into(), p, Message::PrevTrack),
        round_button(play, big, light, alpha(light, 0.85), Message::TogglePlayPause),
        small(icons::next(16.0, p.ink).into(), p, Message::NextTrack),
    ]
    .align_y(Alignment::Center)
    .spacing(10)
    .into()
}

fn tools<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let on = |b: bool| if b { p.accent } else { p.ink2 };
    row![
        small(icons::shuffle(14.0, on(app.config.shuffle)).into(), p, Message::ToggleShuffle),
        small(
            icons::repeat(14.0, on(app.config.repeat != RepeatMode::Off)).into(),
            p,
            Message::CycleRepeat
        ),
        small(
            icons::equalizer(14.0, on(app.sound_open || app.config.eq_enabled)).into(),
            p,
            Message::ToggleSoundPopover
        ),
        small(icons::queue(14.0, on(app.show_queue)).into(), p, Message::ToggleQueue),
        crate::ui::sound_popover::VolumeTrigger::new(
            mouse_area(small(
                icons::volume(14.0, on(app.vol_open)).into(),
                p,
                Message::ToggleMute
            ))
            .on_enter(Message::VolumeHoverEnter)
            .on_exit(Message::VolumeHoverExit),
            Message::StepVolume,
        ),
    ]
    .align_y(Alignment::Center)
    .spacing(2)
    .into()
}

fn timing(app: &VortexApp) -> (u64, u64) {
    let dur = app
        .duration_ms
        .or_else(|| app.current_track().map(|t| t.duration_ms).filter(|&d| d > 0))
        .unwrap_or(0);
    (app.position_ms.min(if dur > 0 { dur } else { u64::MAX }), dur)
}

fn progress<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let (pos, dur) = timing(app);
    let ratio = if dur > 0 { pos as f32 / dur as f32 } else { 0.0 };
    let bar = IslandScrubber::new(
        ratio,
        dur,
        alpha(p.ink, 0.16),
        fill(app, p).0,
        Color::TRANSPARENT,
        Message::Seek,
    )
    .solid(3.0);
    row![
        txt(format_ms(pos)).size(11).color(p.ink3),
        container(bar).width(Length::Fill).height(6),
        txt(format_ms(dur)).size(11).color(p.ink3),
    ]
    .align_y(Alignment::Center)
    .spacing(8)
    .into()
}

fn title_block<'a>(app: &'a VortexApp, p: Palette, chars: usize) -> Element<'a, Message> {
    let (title, artist) = match app.current_track() {
        Some(t) => (fit(&t.title, chars as f32 * 7.6, 14.0), fit(&t.artist, chars as f32 * 7.6, 12.0)),
        None => ("Nada sonando".to_string(), "Elige una canción".to_string()),
    };
    column![
        txt_bold(title).size(14).color(p.ink).wrapping(iced::widget::text::Wrapping::None),
        txt(artist).size(12).color(p.ink3).wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(2)
    .into()
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Cuts a title so it stays on one line; Japanese and Chinese letters count double.
pub fn fit(s: &str, width: f32, size: f32) -> String {
    let room = width / size;
    let cost = |c: char| if (c as u32) >= 0x2E80 { 1.05 } else { 0.55 };
    if s.chars().map(cost).sum::<f32>() <= room {
        return s.to_string();
    }
    let mut used = 0.6;
    let mut out: String = s
        .chars()
        .take_while(|&c| {
            used += cost(c);
            used <= room
        })
        .collect();
    out.push('…');
    out
}

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

type IconFn = fn(f32, Color) -> iced::widget::svg::Svg<'static>;

fn nav_items() -> [(Screen, IconFn); 5] {
    [
        (Screen::Home, icons::home),
        (Screen::Search, icons::search),
        (Screen::Library, icons::library),
        (Screen::Lyrics, icons::lyrics),
        (Screen::Stats, icons::stats),
    ]
}

fn nav_button<'a>(app: &'a VortexApp, p: Palette, screen: Screen, icon: IconFn, w: f32) -> Element<'a, Message> {
    let active = app.screen == screen
        || (screen == Screen::Library && app.screen == Screen::PlaylistDetail);
    let soft = alpha(fill(app, p).0, if app.look.is_light() { 0.45 } else { 0.22 });
    let color = if active { p.accent } else { p.ink2 };
    button(container(icon(18.0, color)).center_x(Length::Fill).center_y(Length::Fill))
        .width(w)
        .height(40)
        .padding(0)
        .style(move |_, status| button::Style {
            background: if active {
                Some(Background::Color(soft))
            } else if matches!(status, button::Status::Hovered) {
                Some(Background::Color(alpha(p.ink, 0.08)))
            } else {
                None
            },
            border: Border { radius: 14.0.into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(Message::Navigate(screen))
        .into()
}

pub fn horizontal_nav<'a>(app: &'a VortexApp, p: Palette, w: f32) -> Element<'a, Message> {
    let mut r = row![].spacing(6).align_y(Alignment::Center);
    for (screen, icon) in nav_items() {
        r = r.push(nav_button(app, p, screen, icon, w));
    }
    r = r.push(
        button(container(icons::settings(18.0, p.ink2)).center_x(Length::Fill).center_y(Length::Fill))
            .width(w)
            .height(40)
            .padding(0)
            .style(|_, _| button::Style::default())
            .on_press(Message::OpenSettings(SettingsTab::Theme)),
    );
    container(r).padding(4).style(glass(app, p, 20.0)).into()
}

fn sidebar<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let mut c = column![
        button(icons::vortex_logo(30.0, p.accent))
            .padding(8)
            .style(|_, _| button::Style::default())
            .on_press(Message::Navigate(Screen::Home)),
        Space::with_height(8),
    ]
    .spacing(6)
    .align_x(Alignment::Center);
    for (screen, icon) in nav_items() {
        c = c.push(nav_button(app, p, screen, icon, 44.0));
    }
    c = c.push(Space::with_height(Length::Fill));
    c = c.push(small(
        icons::settings(18.0, p.ink2).into(),
        p,
        Message::OpenSettings(SettingsTab::Theme),
    ));
    container(
        container(c)
            .padding([10, 6])
            .height(Length::Fill)
            .style(glass(app, p, 26.0)),
    )
    .padding(iced::Padding { top: 10.0, right: 4.0, bottom: 12.0, left: 12.0 })
    .height(Length::Fill)
    .into()
}

// ---------------------------------------------------------------------------
// The four players
// ---------------------------------------------------------------------------

fn capsule<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let body = row![
        disc(app, p, 64.0),
        container(title_block(app, p, 18)).width(140).clip(true),
        heart(app, p),
        column![transport(app, p, 40.0), progress(app, p)]
            .spacing(4)
            .align_x(Alignment::Center)
            .width(Length::Fill),
        tools(app, p),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    container(
        container(body)
            .padding(iced::Padding { top: 8.0, right: 18.0, bottom: 8.0, left: 10.0 })
            .max_width(900)
            .style(glass(app, p, 40.0)),
    )
    .width(Length::Fill)
    .center_x(Length::Fill)
    .padding(iced::Padding { top: 4.0, right: 12.0, bottom: 14.0, left: 12.0 })
    .into()
}

fn right_card<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let c = column![
        disc(app, p, if app.main_width < 1360.0 { 170.0 } else { 190.0 }),
        Space::with_height(6),
        title_block(app, p, 24),
        heart(app, p),
        progress(app, p),
        transport(app, p, 52.0),
        tools(app, p),
    ]
    .spacing(10)
    .align_x(Alignment::Center);
    container(
        container(scrollable(c).style(thin_scrollbar_style(p)))
            .padding([22, 16])
            .width(if app.main_width < 1360.0 { 232.0 } else { 260.0 })
            .height(Length::Fill)
            .center_y(Length::Fill)
            .style(glass(app, p, 30.0)),
    )
    .padding(iced::Padding { top: 10.0, right: 12.0, bottom: 12.0, left: 6.0 })
    .height(Length::Fill)
    .into()
}

fn mini_and_nav<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let mini = row![
        disc(app, p, 46.0),
        container(title_block(app, p, 22)).width(Length::Fill).clip(true),
        heart(app, p),
        transport(app, p, 38.0),
        tools(app, p),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    let mini = container(column![mini, progress(app, p)].spacing(4))
        .padding([8, 14])
        .max_width(660)
        .style(glass(app, p, 26.0));
    container(
        column![mini, horizontal_nav(app, p, 56.0)]
            .spacing(8)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .center_x(Length::Fill)
    .padding(iced::Padding { top: 4.0, right: 12.0, bottom: 10.0, left: 12.0 })
    .into()
}

/// Progress ring around the floating disc, painted with smooth edges into a picture.
/// (Turning on the renderer's smoothing instead leaves remains of the notch on the window.)
fn ring(ratio: f32, track: Color, done: Color) -> image::Handle {
    type Key = (u16, [u8; 4], [u8; 4]);
    thread_local! {
        static LAST: std::cell::RefCell<Option<(Key, image::Handle)>> =
            const { std::cell::RefCell::new(None) };
    }
    let bytes = |c: Color| [c.r, c.g, c.b, c.a].map(|v| (v * 255.0).round() as u8);
    let step = (ratio.clamp(0.0, 1.0) * 400.0).round() as u16;
    let key = (step, bytes(track), bytes(done));
    LAST.with(|last| {
        if let Some((k, handle)) = last.borrow().as_ref() {
            if *k == key {
                return handle.clone();
            }
        }
        // Twice the size on screen: a 120 point ring, 5 points thick.
        const SIZE: u32 = 240;
        let (centre, radius, half) = (120.0_f32, 112.0_f32, 5.0_f32);
        let sweep = f32::from(step) / 400.0 * std::f32::consts::TAU;
        let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
        for (i, px) in pixels.chunks_exact_mut(4).enumerate() {
            let x = (i as u32 % SIZE) as f32 + 0.5 - centre;
            let y = (i as u32 / SIZE) as f32 + 0.5 - centre;
            let cover = (half + 0.5 - ((x * x + y * y).sqrt() - radius).abs()).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            // Angle from twelve o'clock, going clockwise.
            let angle = x.atan2(-y).rem_euclid(std::f32::consts::TAU);
            let colour = if step > 0 && angle <= sweep { key.2 } else { key.1 };
            px.copy_from_slice(&colour);
            px[3] = (f32::from(colour[3]) * cover).round() as u8;
        }
        let handle = image::Handle::from_rgba(SIZE, SIZE, pixels);
        *last.borrow_mut() = Some((key, handle.clone()));
        handle
    })
}

fn bubble<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let (pos, dur) = timing(app);
    let ratio = if dur > 0 { pos as f32 / dur as f32 } else { 0.0 };
    let ring = image(ring(ratio, alpha(p.ink, 0.16), fill(app, p).0))
        .width(120)
        .height(120);
    let ball = stack![
        container(disc(app, p, 100.0)).width(120).height(120).center_x(120).center_y(120),
        ring,
    ];
    let pill = container(
        column![
            row![
                container(title_block(app, p, 18)).width(150).clip(true),
                heart(app, p),
                transport(app, p, 40.0),
                tools(app, p),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            container(progress(app, p)).width(520),
        ]
        .spacing(4),
    )
    .padding([10, 20])
    .style(glass(app, p, 34.0));
    container(row![pill, ball].spacing(10).align_y(Alignment::Center))
        .width(Length::Fill)
        .align_right(Length::Fill)
        .padding(iced::Padding { top: 2.0, right: 16.0, bottom: 8.0, left: 12.0 })
        .into()
}

/// Puts navigation and player around the screen content, depending on the chosen layout.
pub fn frame<'a>(
    app: &'a VortexApp,
    p: Palette,
    top: Element<'a, Message>,
    mid: Element<'a, Message>,
) -> Element<'a, Message> {
    let fill_both = |c: iced::widget::Column<'a, Message>| c.width(Length::Fill).height(Length::Fill);
    match app.look.layout {
        Layout::Clasica => row![sidebar(app, p), fill_both(column![top, mid, capsule(app, p)])]
            .height(Length::Fill)
            .into(),
        Layout::Panel => row![sidebar(app, p), fill_both(column![top, mid]), right_card(app, p)]
            .height(Length::Fill)
            .into(),
        Layout::Movil => fill_both(column![top, mid, mini_and_nav(app, p)]).into(),
        Layout::Burbuja => fill_both(column![top, mid, bubble(app, p)]).into(),
    }
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

fn content_width(app: &VortexApp) -> f32 {
    let chrome = match app.look.layout {
        Layout::Clasica => 130.0,
        Layout::Panel => {
            if app.main_width < 1360.0 {
                392.0
            } else {
                420.0
            }
        }
        Layout::Movil | Layout::Burbuja => 56.0,
    };
    let queue = if app.show_queue { 312.0 } else { 0.0 };
    let w = (app.main_width - chrome - queue).max(320.0);
    if app.look.layout == Layout::Movil {
        w.min(820.0)
    } else {
        w
    }
}

fn song_row<'a>(app: &'a VortexApp, p: Palette, pool: &[TrackItem], idx: usize, room: f32) -> Element<'a, Message> {
    let tr = pool[idx].clone();
    let current = app.current_track().is_some_and(|c| c.id == tr.id);
    let liked = app.is_liked(&tr.id);
    let play = button(
        row![
            cover_box(app.cover_cache.get(&tr.id), 48.0, 16.0, p),
            container(
                column![
                    txt_semi(fit(&tr.title, room, 14.0))
                        .size(14)
                        .color(if current { p.accent } else { p.ink })
                        .wrapping(iced::widget::text::Wrapping::None),
                    txt(fit(&tr.artist, room, 12.0))
                        .size(12)
                        .color(p.ink3)
                        .wrapping(iced::widget::text::Wrapping::None),
                ]
                .spacing(2)
            )
            .width(Length::Fill)
            .clip(true),
            txt(if tr.duration_ms > 0 { format_ms(tr.duration_ms) } else { String::new() })
                .size(11)
                .color(p.ink3),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([6, 8])
    .style(crate::ui::nav_button_style(p, current))
    .on_press(Message::PlayFromList(pool.to_vec(), idx));
    let like = small(
        icons::heart(14.0, if liked { p.accent } else { p.ink2 }, liked).into(),
        p,
        Message::ToggleLike(tr.clone()),
    );
    mouse_area(row![play, like].align_y(Alignment::Center).spacing(2))
        .on_right_press(Message::OpenTrackMenu { track: tr, playlist_ctx: None })
        .into()
}

fn pill_button<'a>(label: &'a str, bg: Color, ink: Color, msg: Message) -> Element<'a, Message> {
    button(txt_bold(label).size(14).color(ink))
        .padding([11, 26])
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                alpha(bg, 0.85)
            } else {
                bg
            })),
            border: Border { radius: 22.0.into(), ..Default::default() },
            ..Default::default()
        })
        .on_press(msg)
        .into()
}

/// Big card with the record: what is playing, or what was playing last.
fn hero<'a>(app: &'a VortexApp, p: Palette, list: Vec<TrackItem>, width: f32) -> Option<Element<'a, Message>> {
    let (bright, on_bright) = fill(app, p);
    let playing = app.current_track();
    let track = playing.or_else(|| list.first())?;
    let art = if playing.is_some() {
        current_art(app)
    } else {
        app.cover_cache.get(&track.id)
    };
    let side = if width > 640.0 { 172.0 } else { 116.0 };
    let angle = if playing.is_some() { app.disc_angle } else { 0.0 };
    let room = (width - side - 120.0).max(160.0);
    let (label, action, msg) = match playing {
        Some(_) if app.is_playing => ("SONANDO AHORA", "Pausar", Message::TogglePlayPause),
        Some(_) => ("EN PAUSA", "Seguir", Message::TogglePlayPause),
        None => ("SEGUIR ESCUCHANDO", "Reproducir", Message::PlayFromList(list.clone(), 0)),
    };
    let liked = app.is_liked(&track.id);
    let info = column![
        txt_bold(label).size(11).color(p.accent),
        txt_bold(fit(&track.title, room, 28.0))
            .size(28)
            .color(p.ink)
            .wrapping(iced::widget::text::Wrapping::None),
        txt_med(fit(&track.artist, room, 15.0))
            .size(15)
            .color(p.ink3)
            .wrapping(iced::widget::text::Wrapping::None),
        Space::with_height(10),
        row![
            pill_button(action, bright, on_bright, msg),
            round_button(
                icons::heart(18.0, if liked { p.accent } else { p.ink2 }, liked).into(),
                42.0,
                alpha(p.ink, 0.07),
                alpha(p.ink, 0.14),
                Message::ToggleLike(track.clone()),
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(3);
    Some(
        container(
            row![record(art, p, side, angle), container(info).width(Length::Fill).clip(true)]
                .spacing(24)
                .align_y(Alignment::Center),
        )
        .padding([18, 22])
        .width(Length::Fill)
        .style(glass(app, p, 36.0))
        .into(),
    )
}

pub fn home<'a>(app: &'a VortexApp, p: Palette, pool: Vec<TrackItem>) -> Element<'a, Message> {
    let hello = match chrono::Local::now().hour() {
        6..=12 => "Buenos días",
        13..=20 => "Buenas tardes",
        _ => "Buenas noches",
    };
    let width = content_width(app);
    let inner = width - 44.0;
    let mut c = column![row![
        image(themed_logo(app, p, true)).width(48).height(48),
        column![
            txt_bold(hello).size(28).color(p.ink),
            txt("Algo nuevo para escuchar").size(13).color(p.ink3),
        ]
        .spacing(0),
    ]
    .spacing(12)
    .align_y(Alignment::Center)]
    .spacing(18)
    .padding([4, 22]);

    let list: Vec<TrackItem> = if app.history.is_empty() { pool.clone() } else { app.history.clone() };
    if let Some(card) = hero(app, p, list, inner) {
        c = c.push(card);
    }

    // Square covers in cards, as many as fit.
    let n = ((inner + 12.0) / 164.0).floor().clamp(2.0, 7.0) as usize;
    let tile_w = ((inner - 12.0 * (n as f32 - 1.0)) / n as f32).floor().min(200.0);
    let side = tile_w - 16.0;
    let mut shelf = row![].spacing(12);
    for (idx, tr) in pool.iter().take(n).enumerate() {
        let tile = column![
            cover_box(app.cover_cache.get(&tr.id), side, 22.0, p),
            column![
                txt_semi(fit(&tr.title, side - 8.0, 14.0))
                    .size(14)
                    .color(p.ink)
                    .wrapping(iced::widget::text::Wrapping::None),
                txt(fit(&tr.artist, side - 8.0, 12.0))
                    .size(12)
                    .color(p.ink3)
                    .wrapping(iced::widget::text::Wrapping::None),
            ]
            .spacing(1)
            .padding([0, 4]),
        ]
        .spacing(8)
        .width(side);
        let card = container(tile).padding(8).clip(true).style(glass(app, p, 28.0));
        shelf = shelf.push(
            mouse_area(
                button(card)
                    .padding(0)
                    .style(|_, _| button::Style::default())
                    .on_press(Message::PlayFromList(pool.clone(), idx)),
            )
            .on_right_press(Message::OpenTrackMenu { track: tr.clone(), playlist_ctx: None }),
        );
    }
    c = c.push(txt_bold("Recomendado para ti").size(20).color(p.ink)).push(shelf);

    let start = if pool.len() > n + 1 { n } else { 0 };
    let rest: Vec<usize> = (start..pool.len()).take(10).collect();
    let columns = if inner > 620.0 { 2 } else { 1 };
    let mut songs = column![].spacing(2);
    for chunk in rest.chunks(columns) {
        let mut r = row![].spacing(12);
        for &i in chunk {
            r = r.push(container(song_row(app, p, &pool, i, inner / columns as f32 - 150.0)).width(Length::Fill));
        }
        if chunk.len() < columns {
            r = r.push(Space::with_width(Length::Fill));
        }
        songs = songs.push(r);
    }
    c = c.push(txt_bold("Canciones para ti").size(20).color(p.ink));
    c = c.push(container(songs).padding(10).width(Length::Fill).style(glass(app, p, 30.0)));
    c = c.push(Space::with_height(12));

    let body: Element<'a, Message> = if app.look.layout == Layout::Movil {
        container(c.max_width(820)).width(Length::Fill).center_x(Length::Fill).into()
    } else {
        c.into()
    };
    scrollable(body)
        .id(MAIN_SCROLL_ID.clone())
        .on_scroll(Message::MainScrolled)
        .style(thin_scrollbar_style(p))
        .height(Length::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Settings and intro
// ---------------------------------------------------------------------------

fn choice<'a>(
    app: &'a VortexApp,
    p: Palette,
    title: &'a str,
    hint: &'a str,
    active: bool,
    msg: Message,
) -> Element<'a, Message> {
    let (bright, _) = fill(app, p);
    let soft = alpha(bright, if app.look.is_light() { 0.40 } else { 0.20 });
    let mut c = column![txt_bold(title).size(14).color(p.ink)].spacing(3);
    if !hint.is_empty() {
        c = c.push(txt(hint).size(11).color(p.ink3));
    }
    button(c)
        .width(Length::Fill)
        .padding(14)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if active {
                soft
            } else if matches!(status, button::Status::Hovered) {
                alpha(p.ink, 0.10)
            } else {
                alpha(p.ink, 0.05)
            })),
            border: Border {
                color: if active { bright } else { p.hair },
                width: if active { 2.0 } else { 1.0 },
                radius: 16.0.into(),
            },
            ..Default::default()
        })
        .on_press(msg)
        .into()
}

pub fn settings_pane<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let mut c = column![txt_bold("Diseño de la pantalla").size(15).color(p.ink)].spacing(10);
    for pair in Layout::ALL.chunks(2) {
        let mut r = row![].spacing(10);
        for &l in pair {
            r = r.push(choice(app, p, l.label(), l.hint(), app.look.layout == l, Message::SetTempestLayout(l)));
        }
        c = c.push(r);
    }
    c = c.push(Space::with_height(8)).push(txt_bold("Color").size(15).color(p.ink));
    for pair in Tone::ALL.chunks(2) {
        let mut r = row![].spacing(10);
        for &t in pair {
            r = r.push(choice(app, p, t.label(), "", app.look.tone == t, Message::SetTempestTone(t)));
        }
        c = c.push(r);
    }
    c = c.push(Space::with_height(8)).push(tempest_look::settings(app, p));
    c.into()
}

pub const INTRO_SECONDS: f32 = 2.4;

/// The logo painted with the theme's colours: same drawing, new background and swirl.
fn themed_logo(app: &VortexApp, p: Palette, round: bool) -> image::Handle {
    #[cfg(feature = "tempest")]
    const ART: [&[u8]; 2] = [
        include_bytes!("../../assets/tempest_logo.png"),
        include_bytes!("../../assets/tempest_logo_round.png"),
    ];
    #[cfg(not(feature = "tempest"))]
    const ART: [&[u8]; 2] = [&[], &[]];

    let back = if app.look.tone == Tone::Amarillo {
        rgb(0xFFE45C)
    } else {
        let t = 0.22;
        Color {
            r: p.raised.r + (p.accent.r - p.raised.r) * t,
            g: p.raised.g + (p.accent.g - p.raised.g) * t,
            b: p.raised.b + (p.accent.b - p.raised.b) * t,
            a: 1.0,
        }
    };
    let swirl = p.accent;
    let bytes = |c: Color| [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8);
    let key = (round, bytes(back), bytes(swirl));

    type Key = (bool, [u8; 3], [u8; 3]);
    thread_local! {
        static CACHE: std::cell::RefCell<Vec<(Key, image::Handle)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }
    CACHE.with(|cache| {
        if let Some((_, handle)) = cache.borrow().iter().find(|(k, _)| *k == key) {
            return handle.clone();
        }
        let size = if round { 96 } else { 360 };
        let handle = match ::image::load_from_memory(ART[usize::from(round)]) {
            Ok(img) => {
                let mut img = img
                    .resize(size, size, ::image::imageops::FilterType::Lanczos3)
                    .to_rgba8();
                for px in img.pixels_mut() {
                    // The original is a light swirl on dark purple, so brightness tells them apart.
                    let light = (u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2])) as f32 / 3.0;
                    // Only the swirl is bright; the faint rim of the original stays background.
                    let m = ((light - 140.0) / 95.0).clamp(0.0, 1.0);
                    for i in 0..3 {
                        let (from, to) = (f32::from(key.1[i]), f32::from(key.2[i]));
                        px[i] = (from + (to - from) * m).round() as u8;
                    }
                }
                image::Handle::from_rgba(img.width(), img.height(), img.into_raw())
            }
            Err(_) => image::Handle::from_rgba(1, 1, vec![0, 0, 0, 0]),
        };
        let mut cache = cache.borrow_mut();
        if cache.len() >= 8 {
            cache.clear();
        }
        cache.push((key, handle.clone()));
        handle
    })
}

/// Same opening as the phone app: the logo spins in, stays a moment and fades away. Click to skip.
pub fn intro<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let secs = app.intro * INTRO_SECONDS;
    let t = ((secs - 0.25) / 0.9).clamp(0.0, 1.0);
    let enter = 1.0 - (1.0 - t).powi(3);
    let fade = ((INTRO_SECONDS - secs) / 0.45).clamp(0.0, 1.0);
    let still = app.config.reduced_motion;
    let scale = if still { 1.0 } else { 0.3 + 0.7 * enter };
    let turn = if still { 0.0 } else { -3.49 * (1.0 - enter) };
    let ink = enter * fade;
    let logo = image(themed_logo(app, p, false))
        .width(Length::Fixed(180.0 * scale))
        .height(Length::Fixed(180.0 * scale))
        .rotation(Radians(turn))
        .opacity(ink);
    let base = if app.look.tone == Tone::Amarillo { rgb(0xFFF8CF) } else { p.field };
    mouse_area(
        container(
            column![
                container(logo).center_x(200).center_y(200),
                txt_bold("V  O  R  T  E  X").size(34).color(alpha(p.ink, ink)),
                txt_med("T E M P E S T").size(13).color(alpha(p.accent, ink)),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(alpha(base, fade))),
            ..Default::default()
        }),
    )
    .on_press(Message::SkipTempestIntro)
    .into()
}
