use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path};
use iced::widget::{
    button, column, container, horizontal_space, image, mouse_area, row, scrollable, slider, stack,
    Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::app::{Message, NotchPage, VortexApp};
use crate::config::{NotchExpand, NotchPosition};
use crate::theme::Palette;
use crate::ui::{
    format_ms, ghost_icon_style, icons, thin_scrollbar_style, transparent_row_style, txt, txt_bold,
    txt_med, txt_semi,
};

pub const WING: f32 = 14.0;

#[derive(Debug, Clone, Copy)]
pub struct IslandDims {
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

pub fn island_dims(has_track: bool, expanded: bool, page: NotchPage) -> IslandDims {
    if expanded && has_track {
        let h = match page {
            NotchPage::Now => 136.0,
            NotchPage::Lyrics | NotchPage::UpNext => 228.0,
        };
        IslandDims {
            width: 416.0,
            height: h,
            radius: 28.0,
        }
    } else if has_track {
        // Exact Nuvo Live pill: sleek 252x34 pure black with cover left + bars right!
        IslandDims {
            width: 252.0,
            height: 34.0,
            radius: 15.0,
        }
    } else {
        IslandDims {
            width: 200.0,
            height: 32.0,
            radius: 14.0,
        }
    }
}

pub fn window_size_for(dims: IslandDims) -> Size {
    Size::new(dims.width + WING * 2.0 + 4.0, dims.height + 4.0)
}

#[cfg(windows)]
pub fn primary_logical_screen_width() -> f32 {
    #[link(name = "user32")]
    extern "system" {
        fn GetSystemMetrics(nIndex: i32) -> i32;
        fn GetDpiForSystem() -> u32;
    }
    unsafe {
        let px = GetSystemMetrics(0).max(800) as f32;
        let dpi = GetDpiForSystem();
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        px / scale
    }
}

#[cfg(not(windows))]
pub fn primary_logical_screen_width() -> f32 {
    1920.0
}

pub fn window_position_for(dims: IslandDims, pos: NotchPosition, offset: u16) -> Point {
    let sw = primary_logical_screen_width();
    let win = window_size_for(dims);
    let x = match pos {
        NotchPosition::Left => 24.0,
        NotchPosition::Center => ((sw - win.width) * 0.5).max(0.0),
        NotchPosition::Right => (sw - win.width - 24.0).max(0.0),
    };
    Point::new(x.round(), offset as f32)
}

/// Pure OLED black Nuvo-exact Dynamic Island silhouette with concave top wings!
struct NotchBackdrop {
    dims: IslandDims,
    expanded: bool,
    lamp: Color,
}

impl canvas::Program<Message> for NotchBackdrop {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = self.dims.width;
        let h = self.dims.height;
        let wing = WING;
        let total = w + wing * 2.0;
        let ox = ((bounds.width - total) * 0.5).max(0.0);
        let left = ox + wing;
        let right = left + w;
        let r = self.dims.radius.min((h - wing).max(4.0)).min(w * 0.5);
        let k = r * 0.5523;

        let path = Path::new(|b| {
            b.move_to(Point::new(ox, 0.0));
            b.line_to(Point::new(ox + total, 0.0));
            b.quadratic_curve_to(Point::new(right, 0.0), Point::new(right, wing));
            b.line_to(Point::new(right, h - r));
            b.bezier_curve_to(
                Point::new(right, h - r + k),
                Point::new(right - r + k, h),
                Point::new(right - r, h),
            );
            b.line_to(Point::new(left + r, h));
            b.bezier_curve_to(
                Point::new(left + r - k, h),
                Point::new(left, h - r + k),
                Point::new(left, h - r),
            );
            b.line_to(Point::new(left, wing));
            b.quadratic_curve_to(Point::new(left, 0.0), Point::new(ox, 0.0));
            b.close();
        });

        // Pure jet-black OLED body identical to Nuvo's Notch (Images 1 & 2!)
        frame.fill(&path, Color::from_rgba(0.01, 0.01, 0.015, 0.99));

        // Ultra-subtle cover-tinted warm lamp glow inside expanded card
        if self.expanded && self.lamp.a > 0.05 {
            frame.fill(
                &Path::circle(Point::new(left + w * 0.52, 8.0), 84.0),
                Color::from_rgba(self.lamp.r, self.lamp.g, self.lamp.b, 0.07),
            );
        }

        vec![frame.into_geometry()]
    }
}

/// 4-bar live cover-tinted equalizer matching Nuvo's compact pill (Image 2!)
struct NotchBars {
    phase: f32,
    playing: bool,
    color: Color,
}

impl canvas::Program<Message> for NotchBars {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let bar_w = 2.6_f32;
        let gap = 2.2_f32;
        let count = 4usize;
        let total_w = count as f32 * bar_w + (count - 1) as f32 * gap;
        let start_x = (bounds.width - total_w) * 0.5;
        let max_h = (bounds.height - 2.0).max(6.0);

        let freqs = [4.4_f32, 5.9, 3.8, 6.3];
        let offsets = [0.2_f32, 1.6, 2.9, 4.3];

        for i in 0..count {
            let level = if self.playing {
                let s = (self.phase * freqs[i] + offsets[i]).sin() * 0.5 + 0.5;
                let s2 = (self.phase * (freqs[i] * 0.53) + offsets[i] * 1.7).cos() * 0.5 + 0.5;
                0.24 + (s * 0.6 + s2 * 0.4) * 0.76
            } else {
                0.22
            };
            let h = (max_h * level).max(3.0);
            let x = start_x + i as f32 * (bar_w + gap);
            let y = (bounds.height - h) * 0.5;
            frame.fill_rectangle(
                Point::new(x, y),
                Size::new(bar_w, h),
                Color::from_rgba(self.color.r, self.color.g, self.color.b, 0.96),
            );
        }

        vec![frame.into_geometry()]
    }
}

pub fn notch_view<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let track = app.current_track();
    let has_track = track.is_some();
    let expanded = app.notch_expanded && has_track;
    let dims = island_dims(has_track, expanded, app.notch_page);
    let accent = if app.aurora_tint.a > 0.15 {
        app.aurora_tint
    } else {
        p.accent
    };

    let bg_canvas: Element<'a, Message> = Canvas::new(NotchBackdrop {
        dims,
        expanded,
        lamp: accent,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into();

    let face: Element<'a, Message> = if !has_track {
        container(icons::vortex_logo(15.0, Color::from_rgba(1.0, 1.0, 1.0, 0.55)))
            .width(dims.width)
            .height(dims.height)
            .center_x(dims.width)
            .center_y(dims.height)
            .into()
    } else if !expanded {
        // === EXACT NUVO COMPACT LIVE PILL (Image 2!): Cover left · Pure black middle · Equalizer right ===
        let cover_el: Element<'a, Message> = if let Some(h) = app.current_cover.as_ref() {
            image(h.clone())
                .width(22)
                .height(22)
                .content_fit(iced::ContentFit::Cover)
                .into()
        } else {
            container(icons::music_note(11.0, accent))
                .width(22)
                .height(22)
                .center_x(22)
                .center_y(22)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
                    border: Border {
                        radius: 11.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
        };

        let bars: Element<'a, Message> = Canvas::new(NotchBars {
            phase: app.anim_phase,
            playing: app.is_playing,
            color: accent,
        })
        .width(22)
        .height(15)
        .into();

        let inner = container(
            row![
                button(cover_el)
                    .padding(0)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(Message::NotchFocusMain),
                horizontal_space(),
                bars,
            ]
            .align_y(Alignment::Center)
            .padding([0, 14]),
        )
        .width(dims.width)
        .height(dims.height)
        .center_y(dims.height);

        let mut area = mouse_area(inner);
        if app.config.notch_expand == NotchExpand::Hover {
            area = area.on_enter(Message::NotchHover(true));
        }
        area.on_press(Message::NotchToggleExpand).into()
    } else {
        // === EXACT NUVO EXPANDED DYNAMIC ISLAND (Image 1!) ===
        let tr = track.unwrap();
        let liked = app.is_liked(&tr.id);
        let dur = app.duration_ms.unwrap_or(tr.duration_ms).max(1);
        let pos = app.position_ms.min(dur);
        let rem = dur.saturating_sub(pos);
        let ratio = (pos as f32 / dur as f32).clamp(0.0, 1.0);

        let body: Element<'a, Message> = match app.notch_page {
            NotchPage::Now => {
                // LEFT: Large 106x106 rounded album cover with bottom "A continuación" pill (flips to Queue!)
                let big_art: Element<'a, Message> = if let Some(h) = app.current_cover.as_ref() {
                    image(h.clone())
                        .width(106)
                        .height(106)
                        .content_fit(iced::ContentFit::Cover)
                        .into()
                } else {
                    container(icons::music_note(32.0, accent))
                        .width(106)
                        .height(106)
                        .center_x(106)
                        .center_y(106)
                        .style(|_| container::Style {
                            background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.10))),
                            border: Border {
                                radius: 16.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                        .into()
                };

                let next_badge_label = if !app.lyrics.is_empty() && app.config.notch_show_lyrics {
                    "Letras"
                } else {
                    "A continuación"
                };
                let next_badge_page = if !app.lyrics.is_empty() && app.config.notch_show_lyrics {
                    NotchPage::Lyrics
                } else {
                    NotchPage::UpNext
                };

                let cover_deck = stack![
                    button(big_art)
                        .padding(0)
                        .style(|_, _| button::Style {
                            background: None,
                            ..Default::default()
                        })
                        .on_press(Message::NotchFocusMain),
                    container(
                        button(
                            txt_semi(next_badge_label)
                                .size(10)
                                .color(Color::from_rgba(1.0, 1.0, 1.0, 0.92)),
                        )
                        .width(Length::Fill)
                        .padding([4, 8])
                        .style(|_, status| {
                            let a = if matches!(status, button::Status::Hovered) {
                                0.72
                            } else {
                                0.55
                            };
                            button::Style {
                                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, a))),
                                text_color: Color::WHITE,
                                border: Border {
                                    radius: iced::border::Radius {
                                        top_left: 0.0,
                                        top_right: 0.0,
                                        bottom_left: 12.0,
                                        bottom_right: 12.0,
                                    },
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        })
                        .on_press(Message::NotchSetPage(next_badge_page)),
                    )
                    .width(106)
                    .height(106)
                    .align_y(Alignment::End),
                ]
                .width(106)
                .height(106);

                let title_cut = if tr.title.chars().count() > 24 {
                    let s: String = tr.title.chars().take(23).collect();
                    format!("{s}…")
                } else {
                    tr.title.clone()
                };
                let artist_cut = if tr.artist.chars().count() > 26 {
                    let s: String = tr.artist.chars().take(25).collect();
                    format!("{s}…")
                } else {
                    tr.artist.clone()
                };

                // RIGHT TOP: Title + Artist on left, "+" button on right (flips to Queue!)
                let top_meta = row![
                    button(
                        column![
                            txt_bold(title_cut).size(15).color(Color::WHITE),
                            txt(artist_cut)
                                .size(12)
                                .color(Color::from_rgba(1.0, 1.0, 1.0, 0.62)),
                        ]
                        .spacing(1)
                        .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .padding(0)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(Message::NotchFocusMain),
                    button(icons::plus(16.0, Color::from_rgba(1.0, 1.0, 1.0, 0.78)))
                        .width(28)
                        .height(28)
                        .padding(6)
                        .style(ghost_icon_style(p, false, 14.0))
                        .on_press(Message::NotchSetPage(NotchPage::UpNext)),
                ]
                .align_y(Alignment::Start)
                .spacing(6);

                // RIGHT MIDDLE: Ultra-slim seek bar with "0:31" and "-2:51" remaining time!
                let progress_track = slider(0.0..=1.0, ratio, Message::Seek)
                    .step(0.002_f32)
                    .width(Length::Fill)
                    .height(12)
                    .style(move |_, _| slider::Style {
                        rail: slider::Rail {
                            backgrounds: (
                                Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.85)),
                                Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.20)),
                            ),
                            width: 3.0,
                            border: Border {
                                radius: 2.0.into(),
                                ..Default::default()
                            },
                        },
                        handle: slider::Handle {
                            shape: slider::HandleShape::Circle { radius: 0.0 },
                            background: Background::Color(Color::TRANSPARENT),
                            border_width: 0.0,
                            border_color: Color::TRANSPARENT,
                        },
                    });

                let prog_row = row![
                    txt(format_ms(pos))
                        .size(10)
                        .color(Color::from_rgba(1.0, 1.0, 1.0, 0.56)),
                    progress_track,
                    txt(format!("-{}", format_ms(rem)))
                        .size(10)
                        .color(Color::from_rgba(1.0, 1.0, 1.0, 0.56)),
                ]
                .align_y(Alignment::Center)
                .spacing(8);

                // RIGHT BOTTOM: Pure crisp white transport icons (NO white circle on Play/Pause, matching Image 1!)
                let play_icon = if app.is_playing {
                    icons::pause(24.0, Color::WHITE)
                } else {
                    icons::play(24.0, Color::WHITE)
                };

                let controls = row![
                    button(icons::lyrics(15.0, Color::from_rgba(1.0, 1.0, 1.0, 0.65)))
                        .width(28)
                        .height(28)
                        .padding(6)
                        .style(ghost_icon_style(p, false, 14.0))
                        .on_press(Message::NotchSetPage(NotchPage::Lyrics)),
                    horizontal_space(),
                    button(icons::prev(18.0, Color::WHITE))
                        .width(32)
                        .height(32)
                        .padding(7)
                        .style(ghost_icon_style(p, false, 16.0))
                        .on_press(Message::PrevTrack),
                    button(play_icon)
                        .width(36)
                        .height(36)
                        .padding(6)
                        .style(ghost_icon_style(p, false, 18.0))
                        .on_press(Message::TogglePlayPause),
                    button(icons::next(18.0, Color::WHITE))
                        .width(32)
                        .height(32)
                        .padding(7)
                        .style(ghost_icon_style(p, false, 16.0))
                        .on_press(Message::NextTrack),
                    horizontal_space(),
                    button(icons::heart(
                        16.0,
                        if liked { accent } else { Color::from_rgba(1.0, 1.0, 1.0, 0.72) },
                        liked
                    ))
                    .width(28)
                    .height(28)
                    .padding(6)
                    .style(ghost_icon_style(p, false, 14.0))
                    .on_press(Message::ToggleLike(tr.clone())),
                ]
                .align_y(Alignment::Center)
                .spacing(6);

                let right_col = column![
                    top_meta,
                    Space::with_height(10),
                    prog_row,
                    Space::with_height(6),
                    controls,
                ]
                .width(Length::Fill);

                row![cover_deck, Space::with_width(14), right_col]
                    .align_y(Alignment::Center)
                    .padding([14, 16])
                    .into()
            }
            NotchPage::Lyrics => {
                let top = row![
                    button(
                        row![
                            icons::chevron_left(13.0, Color::WHITE),
                            txt_semi("Volver").size(11).color(Color::WHITE),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(4),
                    )
                    .padding([4, 8])
                    .style(ghost_icon_style(p, false, 10.0))
                    .on_press(Message::NotchSetPage(NotchPage::Now)),
                    horizontal_space(),
                    txt_med(&tr.title)
                        .size(11)
                        .color(Color::from_rgba(1.0, 1.0, 1.0, 0.60)),
                ]
                .align_y(Alignment::Center);

                let mut lcol = column![].spacing(6);
                if app.lyrics.is_empty() {
                    lcol = lcol.push(
                        txt("Sin letras sincronizadas para esta pista.")
                            .size(12)
                            .color(Color::from_rgba(1.0, 1.0, 1.0, 0.55)),
                    );
                } else {
                    let active_idx = app
                        .lyrics
                        .iter()
                        .enumerate()
                        .rev()
                        .find(|(_, l)| l.time_ms.map(|t| t <= app.position_ms).unwrap_or(false))
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    let start = active_idx.saturating_sub(1);
                    let end = (active_idx + 5).min(app.lyrics.len());
                    for i in start..end {
                        let is_act = i == active_idx;
                        lcol = lcol.push(
                            txt_semi(&app.lyrics[i].text)
                                .size(if is_act { 14 } else { 12 })
                                .color(if is_act {
                                    Color::WHITE
                                } else {
                                    Color::from_rgba(1.0, 1.0, 1.0, 0.42)
                                }),
                        );
                    }
                }
                column![
                    top,
                    Space::with_height(6),
                    scrollable(lcol)
                        .style(thin_scrollbar_style(p))
                        .height(Length::Fill),
                ]
                .padding([12, 16])
                .height(Length::Fill)
                .into()
            }
            NotchPage::UpNext => {
                let top = row![
                    button(
                        row![
                            icons::chevron_left(13.0, Color::WHITE),
                            txt_semi("A continuación").size(12).color(Color::WHITE),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(4),
                    )
                    .padding([4, 8])
                    .style(ghost_icon_style(p, false, 10.0))
                    .on_press(Message::NotchSetPage(NotchPage::Now)),
                    horizontal_space(),
                ]
                .align_y(Alignment::Center);

                let mut qcol = column![].spacing(4);
                let cur = app.queue_index.unwrap_or(0);
                let upcoming: Vec<(usize, &crate::api::TrackItem)> = app
                    .queue
                    .iter()
                    .enumerate()
                    .skip(cur + 1)
                    .take(6)
                    .collect();
                if upcoming.is_empty() {
                    qcol = qcol.push(
                        txt("No hay más canciones en cola.")
                            .size(12)
                            .color(Color::from_rgba(1.0, 1.0, 1.0, 0.55)),
                    );
                } else {
                    for (idx, item) in upcoming {
                        qcol = qcol.push(
                            button(
                                row![
                                    txt_med(&item.title).size(12).color(Color::WHITE).width(Length::Fill),
                                    txt(&item.artist)
                                        .size(11)
                                        .color(Color::from_rgba(1.0, 1.0, 1.0, 0.52)),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding([5, 8])
                            .style(transparent_row_style(p, false))
                            .on_press(Message::PlayQueueIndex(idx)),
                        );
                    }
                }
                column![
                    top,
                    Space::with_height(6),
                    scrollable(qcol)
                        .style(thin_scrollbar_style(p))
                        .height(Length::Fill),
                ]
                .padding([12, 16])
                .height(Length::Fill)
                .into()
            }
        };

        let expanded_inner = container(body).width(dims.width).height(dims.height);
        let mut area = mouse_area(expanded_inner);
        if app.config.notch_expand == NotchExpand::Hover {
            area = area.on_exit(Message::NotchHover(false));
        }
        area.into()
    };

    let centered_face = container(face)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill);

    stack![bg_canvas, centered_face]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
