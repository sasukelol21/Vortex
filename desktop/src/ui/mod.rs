pub mod backdrop;
pub mod carousel;
pub mod context_menu;
pub mod covers;
pub mod icons;
pub mod motion;
pub mod notch;
pub mod profiles;
pub mod scrubber;
pub mod settings;
pub mod shader_bg;
pub mod smooth_scroll;
pub mod sound_popover;
pub mod tempest;
pub mod tempest_look;
pub mod transition;
pub mod views;

use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::font::{Family, Weight};
use iced::widget::scrollable;
use iced::widget::text::Shaping;
use iced::widget::{button, column, container, image, row, text, Space};
use iced::{event, mouse, Alignment, Background, Border, Color, Element, Event, Font, Length, Rectangle, Size};

/// Forces an overlay/modal/menu into its own dedicated GPU render layer (`renderer.with_layer`)
/// so underlying scrollable text NEVER bleeds through floating menus, modals, or the search palette!
pub struct TopLayer<'a, Message> {
    content: Element<'a, Message>,
}

impl<'a, Message> TopLayer<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>) -> Self {
        Self {
            content: content.into(),
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for TopLayer<'a, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(&self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        self.content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        renderer.with_layer(*viewport, |renderer| {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        });
    }
}

impl<'a, Message: 'a> From<TopLayer<'a, Message>> for Element<'a, Message> {
    fn from(layer: TopLayer<'a, Message>) -> Self {
        Element::new(layer)
    }
}

/// Popover surface background adapted to active `VisualStyle`
pub fn popover_bg(p: Palette) -> Color {
    match p.style {
        crate::theme::VisualStyle::LiquidGlass => Color::from_rgba(
            (p.deep.r * 0.52 + p.raised.r * 0.42 + p.ink.r * 0.06).clamp(0.0, 1.0),
            (p.deep.g * 0.52 + p.raised.g * 0.42 + p.ink.g * 0.06).clamp(0.0, 1.0),
            (p.deep.b * 0.52 + p.raised.b * 0.42 + p.ink.b * 0.06).clamp(0.0, 1.0),
            0.70,
        ),
        crate::theme::VisualStyle::Oled => Color::from_rgb8(0x08, 0x08, 0x0b),
        _ => Color::from_rgb(
            (p.deep.r * 0.88 + p.raised.r * 0.12).clamp(0.0, 1.0),
            (p.deep.g * 0.88 + p.raised.g * 0.12).clamp(0.0, 1.0),
            (p.deep.b * 0.88 + p.raised.b * 0.12).clamp(0.0, 1.0),
        ),
    }
}

/// Panel border rim adapted to active `VisualStyle` (specular frosted rim for Liquid Glass, neon accent for Glow!)
pub fn panel_rim(p: Palette) -> Color {
    match p.style {
        crate::theme::VisualStyle::LiquidGlass => Color { a: 0.34, ..p.ink },
        crate::theme::VisualStyle::Glow => Color { a: 0.82, ..p.accent },
        crate::theme::VisualStyle::Oled => Color { a: 0.14, ..p.ink },
        crate::theme::VisualStyle::Classic => Color::from_rgb(
            (p.deep.r * 0.62 + p.raised.r * 0.34 + p.ink.r * 0.04).clamp(0.0, 1.0),
            (p.deep.g * 0.62 + p.raised.g * 0.34 + p.ink.g * 0.04).clamp(0.0, 1.0),
            (p.deep.b * 0.62 + p.raised.b * 0.34 + p.ink.b * 0.04).clamp(0.0, 1.0),
        ),
    }
}

/// Optional neon/glass shadow adapted to `VisualStyle`
pub fn style_shadow(p: Palette, strong: bool) -> iced::Shadow {
    match p.style {
        crate::theme::VisualStyle::Glow => iced::Shadow {
            color: Color {
                a: if strong { 0.48 } else { 0.34 },
                ..p.accent
            },
            offset: iced::Vector::new(0.0, 0.0),
            blur_radius: if strong { 28.0 } else { 20.0 },
        },
        crate::theme::VisualStyle::LiquidGlass => iced::Shadow {
            color: Color {
                a: if strong { 0.38 } else { 0.26 },
                ..Color::BLACK
            },
            offset: iced::Vector::new(0.0, if strong { 12.0 } else { 8.0 }),
            blur_radius: if strong { 34.0 } else { 24.0 },
        },
        _ => iced::Shadow::default(),
    }
}

/// Borderless / ultra-clean tray rim (opaque tinted surface edge, zero bright white dots)
pub fn tray_rim(p: Palette) -> Color {
    Color::from_rgba(
        (p.deep.r * 0.55 + p.raised.r * 0.45).clamp(0.0, 1.0),
        (p.deep.g * 0.55 + p.raised.g * 0.45).clamp(0.0, 1.0),
        (p.deep.b * 0.55 + p.raised.b * 0.45).clamp(0.0, 1.0),
        0.55,
    )
}

pub fn thin_scrollbar_style(p: Palette) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style {
    move |_theme, status| {
        let hovered = matches!(
            status,
            scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
        );
        let scroller_alpha = if hovered { 0.24 } else { 0.0 };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                color: Color {
                    a: scroller_alpha,
                    ..p.ink
                },
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 4.0.into(),
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
        }
    }
}

pub const UI_FONT: &str = if cfg!(feature = "tempest") { "Outfit" } else { "Onest" };

pub const FONT_MEDIUM: Font = Font {
    family: Family::Name(UI_FONT),
    weight: Weight::Medium,
    ..Font::DEFAULT
};

pub const FONT_SEMIBOLD: Font = Font {
    family: Family::Name(UI_FONT),
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

pub const FONT_BOLD: Font = Font {
    family: Family::Name(UI_FONT),
    weight: Weight::Bold,
    ..Font::DEFAULT
};

/// Text helper with Advanced shaping + live ES/EN i18n translation so Japanese/CJK characters
/// always fall back cleanly while Latin/Spanish/English UI renders in crisp Onest.
pub fn txt<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a> {
    let frag = content.into_fragment();
    let translated: std::borrow::Cow<'a, str> = match frag {
        std::borrow::Cow::Borrowed(s) => crate::i18n::t(s),
        std::borrow::Cow::Owned(s) => match crate::i18n::t(&s) {
            std::borrow::Cow::Borrowed(_) => std::borrow::Cow::Owned(s),
            std::borrow::Cow::Owned(o) => std::borrow::Cow::Owned(o),
        },
    };
    text(translated).shaping(Shaping::Advanced)
}

pub fn txt_med<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a> {
    txt(content).font(FONT_MEDIUM)
}

pub fn txt_semi<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a> {
    txt(content).font(FONT_SEMIBOLD)
}

pub fn txt_bold<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a> {
    txt(content).font(FONT_BOLD)
}

use crate::api::TrackItem;
use crate::app::Message;
use crate::theme::Palette;

pub fn glass_card_style(p: Palette) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| {
        let (bg, bw, rad) = match p.style {
            crate::theme::VisualStyle::LiquidGlass => (
                Color::from_rgba(
                    (p.raised.r * 0.75 + p.ink.r * 0.12).clamp(0.0, 1.0),
                    (p.raised.g * 0.75 + p.ink.g * 0.12).clamp(0.0, 1.0),
                    (p.raised.b * 0.75 + p.ink.b * 0.12).clamp(0.0, 1.0),
                    0.34,
                ),
                1.25,
                20.0,
            ),
            crate::theme::VisualStyle::Glow => (
                Color { a: 0.68, ..p.deep },
                1.5,
                18.0,
            ),
            crate::theme::VisualStyle::Oled => (
                Color::from_rgba(0.04, 0.04, 0.05, 0.94),
                1.0,
                14.0,
            ),
            crate::theme::VisualStyle::Classic => (
                Color { a: 0.65, ..p.raised },
                1.0,
                16.0,
            ),
        };
        container::Style {
            background: Some(Background::Color(bg)),
            text_color: Some(p.ink),
            border: Border {
                color: panel_rim(p),
                width: bw,
                radius: rad.into(),
            },
            shadow: style_shadow(p, false),
        }
    }
}

pub fn glass_bar_style(p: Palette) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(Color { a: 0.76, ..p.deep })),
        text_color: Some(p.ink),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn pill_tray_style(p: Palette) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| {
        let (bg, border_c, bw) = match p.style {
            crate::theme::VisualStyle::LiquidGlass => (
                Color { a: 0.14, ..p.ink },
                Color { a: 0.24, ..p.ink },
                1.0,
            ),
            crate::theme::VisualStyle::Glow => (
                Color { a: 0.56, ..p.deep },
                Color { a: 0.65, ..p.accent },
                1.2,
            ),
            _ => (Color { a: 0.07, ..p.ink }, Color::TRANSPARENT, 0.0),
        };
        container::Style {
            background: Some(Background::Color(bg)),
            text_color: Some(p.ink),
            border: Border {
                color: border_c,
                width: bw,
                radius: 999.0.into(),
            },
            shadow: if p.style == crate::theme::VisualStyle::Glow {
                style_shadow(p, false)
            } else {
                iced::Shadow::default()
            },
        }
    }
}

pub fn transparent_row_style(p: Palette, active: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let bg = if active {
            Some(Background::Color(match p.style {
                crate::theme::VisualStyle::LiquidGlass => Color { a: 0.16, ..p.ink },
                crate::theme::VisualStyle::Glow => Color { a: 0.18, ..p.accent },
                _ => Color { a: 0.08, ..p.ink },
            }))
        } else if hovered {
            Some(Background::Color(match p.style {
                crate::theme::VisualStyle::LiquidGlass => Color { a: 0.12, ..p.ink },
                _ => Color { a: 0.07, ..p.ink },
            }))
        } else {
            None
        };
        let (rim, bw) = if active || hovered {
            match p.style {
                crate::theme::VisualStyle::LiquidGlass => (Color { a: 0.24, ..p.ink }, 1.0),
                crate::theme::VisualStyle::Glow => (Color { a: 0.55, ..p.accent }, 1.0),
                _ => (Color::TRANSPARENT, 0.0),
            }
        } else {
            (Color::TRANSPARENT, 0.0)
        };
        button::Style {
            background: bg,
            text_color: if active { p.accent } else { p.ink },
            border: Border {
                color: rim,
                width: bw,
                radius: 11.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn accent_button_style(p: Palette, radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let mut bg = p.accent;
        if matches!(status, button::Status::Hovered) {
            bg.a = 0.88;
        } else if matches!(status, button::Status::Pressed) {
            bg.a = 0.75;
        }
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.on_accent,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

pub fn subtle_button_style(p: Palette, active: bool, radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let bg = if active {
            Color { a: 0.28, ..p.accent }
        } else if hovered {
            Color { a: 0.18, ..p.ink }
        } else {
            Color {
                a: match p.style {
                    crate::theme::VisualStyle::LiquidGlass => 0.14,
                    crate::theme::VisualStyle::Glow => 0.12,
                    _ => 0.11,
                },
                ..p.ink
            }
        };
        let fg = if active { p.accent } else { p.ink };
        let (border_c, bw) = match p.style {
            crate::theme::VisualStyle::LiquidGlass => (
                Color { a: if active || hovered { 0.36 } else { 0.20 }, ..p.ink },
                1.0,
            ),
            crate::theme::VisualStyle::Glow => (
                Color { a: if active || hovered { 0.82 } else { 0.42 }, ..p.accent },
                1.1,
            ),
            _ => (Color::TRANSPARENT, 0.0),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_c,
                width: bw,
                radius: radius.into(),
            },
            shadow: if p.style == crate::theme::VisualStyle::Glow && (active || hovered) {
                style_shadow(p, false)
            } else {
                iced::Shadow::default()
            },
        }
    }
}

pub fn toggle_accent_button_style(
    p: Palette,
    active: bool,
    radius: f32,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |theme, status| {
        if active {
            accent_button_style(p, radius)(theme, status)
        } else {
            subtle_button_style(p, false, radius)(theme, status)
        }
    }
}

pub fn ghost_icon_style(p: Palette, active: bool, radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            Color { a: 0.24, ..p.ink }
        } else if matches!(status, button::Status::Hovered) {
            Color { a: 0.13, ..p.ink }
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.ink } else { p.ink2 },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            ..Default::default()
        }
    }
}

pub fn play_circle_style(p: Palette) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let mut bg = p.ink;
        if matches!(status, button::Status::Hovered) {
            bg.a = 0.88;
        } else if matches!(status, button::Status::Pressed) {
            bg.a = 0.75;
        }
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.deep,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 22.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn nav_button_style(p: Palette, active: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            Color { a: 0.20, ..p.accent }
        } else if matches!(status, button::Status::Hovered) {
            Color { a: 0.09, ..p.ink }
        } else {
            Color::TRANSPARENT
        };
        let fg = if active { p.accent } else { p.ink2 };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: if active { Color { a: 0.35, ..p.accent } } else { Color::TRANSPARENT },
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn format_ms(ms: u64) -> String {
    let total_sec = ms / 1000;
    let min = total_sec / 60;
    let sec = total_sec % 60;
    format!("{min}:{sec:02}")
}

pub fn cover_box<'a>(
    handle: Option<&image::Handle>,
    size: f32,
    radius: f32,
    p: Palette,
) -> Element<'a, Message> {
    if let Some(h) = handle {
        container(
            image(h.clone())
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .content_fit(iced::ContentFit::Cover),
        )
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
    } else {
        container(icons::music_note(size * 0.42, p.accent))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.85, ..p.raised })),
                border: Border {
                    color: p.hair,
                    width: 1.0,
                    radius: radius.into(),
                },
                ..Default::default()
            })
            .into()
    }
}

pub fn track_row<'a>(
    track: &'a TrackItem,
    cover: Option<&image::Handle>,
    index: usize,
    is_current: bool,
    is_liked: bool,
    p: Palette,
    on_play: Message,
    extra_btn: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let title_col = if is_current { p.accent } else { p.ink };

    let play_area = button(
        row![
            text(format!("{:>2}", index + 1)).size(12).color(p.ink3).width(22),
            cover_box(cover, 38.0, 7.0, p),
            column![
                txt_med(&track.title).size(14).color(title_col),
                txt(if track.album.is_empty() {
                    track.artist.clone()
                } else {
                    format!("{} · {}", track.artist, track.album)
                })
                .size(12)
                .color(p.ink3),
            ]
            .spacing(2)
            .width(Length::Fill),
            container(text(track.source.label()).size(11).color(p.ink2))
                .padding([2, 8])
                .style(move |_| container::Style {
                    background: Some(Background::Color(p.tint)),
                    border: Border {
                        color: p.hair,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
            Space::with_width(6),
            text(if track.duration_ms > 0 {
                format_ms(track.duration_ms)
            } else {
                "--:--".into()
            })
            .size(12)
            .color(p.ink3)
            .width(42),
        ]
        .align_y(Alignment::Center)
        .spacing(10),
    )
    .width(Length::Fill)
    .padding([6, 8])
    .style(nav_button_style(p, is_current))
    .on_press(on_play);

    let like_btn = button(icons::heart(15.0, if is_liked { p.accent } else { p.ink2 }, is_liked))
        .padding([7, 9])
        .style(ghost_icon_style(p, false, 8.0))
        .on_press(Message::ToggleLike(track.clone()));

    let queue_btn = button(icons::plus(15.0, p.ink2))
        .padding([7, 9])
        .style(ghost_icon_style(p, false, 8.0))
        .on_press(Message::EnqueueTrack(track.clone()));

    let mut r = row![play_area, like_btn, queue_btn]
        .align_y(Alignment::Center)
        .spacing(4);

    if let Some(extra) = extra_btn {
        r = r.push(extra);
    }

    iced::widget::mouse_area(container(r).width(Length::Fill).padding([1, 2]))
        .on_right_press(Message::OpenTrackMenu {
            track: track.clone(),
            playlist_ctx: None,
        })
        .into()
}
