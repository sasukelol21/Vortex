use std::time::Instant;

use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke, Text as CanvasText};
use iced::widget::{
    button, column, container, horizontal_space, mouse_area, row, scrollable, slider,
    text_input, Space,
};
use iced::{
    event, mouse, Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Shadow,
    Size, Vector,
};

use crate::app::{Message, SleepTarget, SoundTab, VortexApp};
use crate::audio::{
    eq_response_db, log_frequencies, EQ_BAND_NAMES, EQ_FREQS, EQ_LABELS, EQ_PRESETS, TEMPO_PRESETS,
};
use crate::theme::Palette;
use crate::ui::motion::{ShellExpand, SlidingLensBar, TabSlideFade};
use crate::ui::{
    format_ms, ghost_icon_style, icons, panel_rim, popover_bg, subtle_button_style,
    thin_scrollbar_style, tray_rim, txt, txt_med, txt_semi, TopLayer,
};

const PLOT_HEIGHT: f32 = 128.0;
const PLOT_PAD: f32 = 12.0;
const MIN_HZ: f32 = 20.0;
const MAX_HZ: f32 = 20000.0;

fn x_frac(hz: f32) -> f32 {
    let log_span = (MAX_HZ / MIN_HZ).ln();
    ((hz / MIN_HZ).ln() / log_span).clamp(0.0, 1.0)
}

fn y_for_db(db: f32) -> f32 {
    let clamped = db.clamp(-12.0, 12.0);
    PLOT_PAD + ((12.0 - clamped) / 24.0) * (PLOT_HEIGHT - PLOT_PAD * 2.0)
}

fn db_for_y(y: f32) -> f32 {
    let usable = (PLOT_HEIGHT - PLOT_PAD * 2.0).max(1.0);
    let frac = ((y - PLOT_PAD) / usable).clamp(0.0, 1.0);
    let raw = 12.0 - frac * 24.0;
    // Snap to 0.5 dB steps like Nuvo
    let snapped = (raw * 2.0).round() * 0.5;
    if snapped.abs() < 0.05 {
        0.0
    } else {
        snapped.clamp(-12.0, 12.0)
    }
}

/// Interactive Nuvo 10-band EQ curve plot + live glowing 2-layer spectrum wave + frequency labels
pub struct EqCurveCanvas {
    pub gains: [f32; 10],
    pub spectrum_front: [f32; 16],
    pub spectrum_back: [f32; 16],
    pub live: bool,
    pub clipping: bool,
    pub palette: Palette,
}

#[derive(Default)]
pub struct EqCanvasState {
    dragging: Option<usize>,
    hovered: Option<usize>,
    last_click: Option<(usize, Instant)>,
}

impl canvas::Program<Message> for EqCurveCanvas {
    type State = EqCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        let plot_bounds = Rectangle {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width,
            height: PLOT_HEIGHT,
        };
        let pad_x = 14.0_f32;
        let inner_w = (bounds.width - pad_x * 2.0).max(10.0);

        let nearest_band = |local_x: f32| -> usize {
            let mut best = 0;
            let mut best_dist = f32::MAX;
            for (i, &hz) in EQ_FREQS.iter().enumerate() {
                let bx = pad_x + x_frac(hz) * inner_w;
                let d = (local_x - bx).abs();
                if d < best_dist {
                    best_dist = d;
                    best = i;
                }
            }
            best
        };

        match ev {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(plot_bounds) {
                    let band = nearest_band(pos.x);
                    let now = Instant::now();
                    if let Some((prev_band, prev_t)) = state.last_click {
                        if prev_band == band && now.duration_since(prev_t).as_millis() < 340 {
                            state.last_click = None;
                            state.dragging = None;
                            return (event::Status::Captured, Some(Message::SetEqBand(band, 0.0)));
                        }
                    }
                    state.last_click = Some((band, now));
                    state.dragging = Some(band);
                    state.hovered = Some(band);
                    let db = db_for_y(pos.y);
                    return (event::Status::Captured, Some(Message::SetEqBand(band, db)));
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(band) = state.dragging {
                    if let Some(global) = cursor.position() {
                        let local_y = global.y - plot_bounds.y;
                        let db = db_for_y(local_y);
                        return (event::Status::Captured, Some(Message::SetEqBand(band, db)));
                    }
                } else if let Some(pos) = cursor.position_in(plot_bounds) {
                    let band = nearest_band(pos.x);
                    let bx = pad_x + x_frac(EQ_FREQS[band]) * inner_w;
                    state.hovered = if (pos.x - bx).abs() < 26.0 {
                        Some(band)
                    } else {
                        None
                    };
                } else {
                    state.hovered = None;
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging.is_some() {
                    state.dragging = None;
                    return (event::Status::Captured, None);
                }
            }
            _ => {}
        }

        (event::Status::Ignored, None)
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging.is_some() {
            return mouse::Interaction::Grabbing;
        }
        let plot_bounds = Rectangle {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width,
            height: PLOT_HEIGHT,
        };
        if cursor.is_over(plot_bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let p = self.palette;
        let w = bounds.width;
        let pad_x = 14.0_f32;
        let inner_w = (w - pad_x * 2.0).max(10.0);

        // 1. Deep theme-tinted studio plot background + crisp subtle rim
        let bg_rect = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, PLOT_HEIGHT), 12.0.into());
        frame.fill(&bg_rect, Color { a: 0.78, ..p.deep });
        frame.stroke(
            &bg_rect,
            Stroke::default()
                .with_width(1.0)
                .with_color(Color {
                    a: if self.live { 0.28 } else { 0.12 },
                    ..p.accent
                }),
        );

        // 1b. Studio dB reference grid (+6, 0, -6 dB) and vertical band guides
        for &db_mark in &[6.0_f32, -6.0_f32] {
            let gy = y_for_db(db_mark);
            let gl = Path::line(Point::new(8.0, gy), Point::new(w - 8.0, gy));
            frame.stroke(
                &gl,
                Stroke::default()
                    .with_width(1.0)
                    .with_color(Color { a: 0.06, ..p.ink }),
            );
        }
        for &hz in &EQ_FREQS {
            let gx = pad_x + x_frac(hz) * inner_w;
            let vl = Path::line(Point::new(gx, 10.0), Point::new(gx, PLOT_HEIGHT - 10.0));
            frame.stroke(
                &vl,
                Stroke::default()
                    .with_width(1.0)
                    .with_color(Color { a: 0.045, ..p.ink }),
            );
        }
        for &(db_val, lbl) in &[(12.0_f32, "+12"), (0.0_f32, "0"), (-12.0_f32, "-12")] {
            frame.fill_text(CanvasText {
                content: lbl.to_string(),
                position: Point::new(6.0, y_for_db(db_val)),
                color: Color { a: 0.36, ..p.ink3 },
                size: iced::Pixels(8.5),
                horizontal_alignment: iced::alignment::Horizontal::Left,
                vertical_alignment: iced::alignment::Vertical::Center,
                ..CanvasText::default()
            });
        }

        // 2. Live 2-layer spectrum waves behind the EQ curve (Nuvo EqPanel `waves`)
        let draw_wave = |frame: &mut Frame, bands: &[f32; 16], fill_alpha: f32, stroke_alpha: f32| {
            let max_e = bands.iter().copied().fold(0.0_f32, f32::max);
            if max_e < 0.004 {
                return;
            }
            let span = PLOT_HEIGHT - PLOT_PAD * 2.5;
            let wave_color = Color {
                r: p.accent.r * 0.8 + p.ink.r * 0.2,
                g: p.accent.g * 0.8 + p.ink.g * 0.2,
                b: p.accent.b * 0.8 + p.ink.b * 0.2,
                a: fill_alpha,
            };
            let n = bands.len();
            let pts: Vec<Point> = (0..n)
                .map(|i| {
                    let x = (i as f32 / (n - 1) as f32) * w;
                    let y = PLOT_HEIGHT - bands[i].clamp(0.0, 1.0) * span;
                    Point::new(x, y)
                })
                .collect();
            let area = Path::new(|b| {
                b.move_to(Point::new(0.0, PLOT_HEIGHT));
                b.line_to(pts[0]);
                for i in 0..(n - 1) {
                    let mid = Point::new((pts[i].x + pts[i + 1].x) * 0.5, (pts[i].y + pts[i + 1].y) * 0.5);
                    b.quadratic_curve_to(pts[i], mid);
                }
                b.line_to(pts[n - 1]);
                b.line_to(Point::new(w, PLOT_HEIGHT));
                b.close();
            });
            frame.fill(&area, wave_color);
            if stroke_alpha > 0.0 {
                let top_line = Path::new(|b| {
                    b.move_to(pts[0]);
                    for i in 0..(n - 1) {
                        let mid = Point::new((pts[i].x + pts[i + 1].x) * 0.5, (pts[i].y + pts[i + 1].y) * 0.5);
                        b.quadratic_curve_to(pts[i], mid);
                    }
                    b.line_to(pts[n - 1]);
                });
                frame.stroke(
                    &top_line,
                    Stroke::default()
                        .with_width(1.0)
                        .with_color(Color { a: stroke_alpha, ..wave_color }),
                );
            }
        };
        draw_wave(&mut frame, &self.spectrum_back, 0.14, 0.0);
        draw_wave(&mut frame, &self.spectrum_front, 0.24, 0.48);

        // 3. Zero-dB center hairline
        let zero_y = y_for_db(0.0);
        let zero_line = Path::line(Point::new(0.0, zero_y), Point::new(w, zero_y));
        frame.stroke(
            &zero_line,
            Stroke::default()
                .with_width(1.0)
                .with_color(Color { a: 0.16, ..p.ink }),
        );

        // 4. Exact biquad response curve (128 log-spaced points) with glowing theme accent!
        let curve_color = if self.live { p.accent } else { p.ink3 };
        let freqs = log_frequencies(128, MIN_HZ, MAX_HZ);
        let levels = eq_response_db(&self.gains, &freqs, 48000.0);
        let curve_pts: Vec<Point> = levels
            .iter()
            .enumerate()
            .map(|(i, &db)| {
                let frac = i as f32 / (levels.len() - 1) as f32;
                let x = pad_x + frac * inner_w;
                Point::new(x, y_for_db(db))
            })
            .collect();

        let area_path = Path::new(|b| {
            b.move_to(Point::new(pad_x, zero_y));
            for pt in &curve_pts {
                b.line_to(*pt);
            }
            b.line_to(Point::new(pad_x + inner_w, zero_y));
            b.close();
        });
        frame.fill(
            &area_path,
            Color {
                a: if self.live { 0.16 } else { 0.05 },
                ..curve_color
            },
        );

        let line_path = Path::new(|b| {
            if let Some(first) = curve_pts.first() {
                b.move_to(*first);
                for pt in &curve_pts[1..] {
                    b.line_to(*pt);
                }
            }
        });
        if self.live {
            frame.stroke(
                &line_path,
                Stroke::default()
                    .with_width(5.2)
                    .with_color(Color { a: 0.22, ..p.accent }),
            );
        }
        frame.stroke(
            &line_path,
            Stroke::default()
                .with_width(2.2)
                .with_color(Color {
                    a: if self.live { 0.98 } else { 0.50 },
                    ..curve_color
                }),
        );

        // 5. 10 interactive circular handles with soft glowing accent halo
        let band_levels = eq_response_db(&self.gains, &EQ_FREQS, 48000.0);
        let active_band = state.dragging.or(state.hovered);
        let handle_fill = p.deep;
        for (i, &hz) in EQ_FREQS.iter().enumerate() {
            let cx = pad_x + x_frac(hz) * inner_w;
            let cy = y_for_db(band_levels[i]);
            let is_active = active_band == Some(i);
            let r = if is_active { 6.0 } else { 4.6 };
            if self.live && (is_active || self.gains[i].abs() > 0.1) {
                let halo = Path::circle(Point::new(cx, cy), r + 4.0);
                frame.fill(
                    &halo,
                    Color {
                        a: if is_active { 0.28 } else { 0.14 },
                        ..p.accent
                    },
                );
            }
            let circle = Path::circle(Point::new(cx, cy), r);
            frame.fill(
                &circle,
                if is_active && self.live {
                    p.accent
                } else {
                    handle_fill
                },
            );
            frame.stroke(
                &circle,
                Stroke::default()
                    .with_width(if is_active { 2.2 } else { 1.8 })
                    .with_color(if self.live {
                        if is_active { Color::WHITE } else { p.accent }
                    } else {
                        Color { a: 0.55, ..p.ink2 }
                    }),
            );
        }

        // 6. Top-right clip indicator LED dot
        let clip_dot = Path::circle(Point::new(w - 9.0, 9.0), 2.8);
        frame.fill(
            &clip_dot,
            if self.clipping && self.live {
                Color::from_rgb8(248, 113, 113)
            } else {
                Color { a: 0.14, ..p.ink }
            },
        );

        // 7. Tooltip for hovered or dragged band (e.g. "Subgraves · +4.0 dB")
        if let Some(bi) = active_band {
            let cx = pad_x + x_frac(EQ_FREQS[bi]) * inner_w;
            let cy = y_for_db(band_levels[bi]);
            let db = self.gains[bi];
            let label = format!(
                "{} · {}{:.1} dB",
                EQ_BAND_NAMES[bi],
                if db > 0.0 { "+" } else { "" },
                db
            );
            let tip_w = (label.chars().count() as f32 * 6.2 + 16.0).max(80.0);
            let tip_h = 20.0;
            let tx = (cx - tip_w * 0.5).clamp(4.0, (w - tip_w - 4.0).max(4.0));
            let ty = if cy < 32.0 { cy + 12.0 } else { cy - tip_h - 10.0 };
            let tip_bg = Path::rounded_rectangle(
                Point::new(tx, ty),
                Size::new(tip_w, tip_h),
                6.0.into(),
            );
            frame.fill(&tip_bg, popover_bg(p));
            frame.stroke(
                &tip_bg,
                Stroke::default().with_width(1.0).with_color(panel_rim(p)),
            );
            frame.fill_text(CanvasText {
                content: label,
                position: Point::new(tx + tip_w * 0.5, ty + tip_h * 0.5),
                color: p.ink,
                size: iced::Pixels(10.5),
                horizontal_alignment: iced::alignment::Horizontal::Center,
                vertical_alignment: iced::alignment::Vertical::Center,
                ..CanvasText::default()
            });
        }

        // 8. Frequency axis labels dead-center under every circular handle
        for (i, &hz) in EQ_FREQS.iter().enumerate() {
            let cx = pad_x + x_frac(hz) * inner_w;
            let is_active = active_band == Some(i);
            frame.fill_text(CanvasText {
                content: EQ_LABELS[i].to_string(),
                position: Point::new(cx, PLOT_HEIGHT + 13.0),
                color: if is_active { p.ink } else { p.ink3 },
                size: iced::Pixels(10.5),
                horizontal_alignment: iced::alignment::Horizontal::Center,
                vertical_alignment: iced::alignment::Vertical::Center,
                ..CanvasText::default()
            });
        }

        vec![frame.into_geometry()]
    }
}

/// Crisp Nuvo-style pill toggle switch (white knob on subtle dark/accent track)
fn nuvo_switch<'a>(
    checked: bool,
    disabled: bool,
    p: Palette,
    on_toggle: Message,
) -> Element<'a, Message> {
    let track_bg = if checked {
        p.accent
    } else {
        Color { a: 0.14, ..p.ink }
    };
    let knob_color = if checked { p.on_accent } else { Color { a: 0.92, ..p.ink } };
    let knob = container(Space::with_width(14).height(14)).style(move |_| container::Style {
        background: Some(Background::Color(knob_color)),
        border: Border {
            radius: 7.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });
    let track_content = if checked {
        row![horizontal_space(), knob]
    } else {
        row![knob, horizontal_space()]
    }
    .align_y(Alignment::Center)
    .padding([2, 2]);

    let track = container(track_content)
        .width(34)
        .height(18)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color {
                a: if disabled { track_bg.a * 0.4 } else { track_bg.a },
                ..track_bg
            })),
            border: Border {
                color: if checked {
                    Color::TRANSPARENT
                } else {
                    Color { a: 0.14, ..p.ink }
                },
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        });

    let btn = button(track)
        .padding(0)
        .style(move |_, _| button::Style {
            background: None,
            ..Default::default()
        });
    if disabled {
        btn.into()
    } else {
        btn.on_press(on_toggle).into()
    }
}

fn panel_chip<'a>(
    label: impl Into<String>,
    pressed: bool,
    p: Palette,
    msg: Message,
) -> Element<'a, Message> {
    let label_str: String = label.into();
    button(txt_med(label_str).size(11.5).color(if pressed {
        p.accent
    } else {
        p.ink2
    }))
    .padding([6, 11])
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if pressed {
                Color { a: 0.22, ..p.accent }
            } else if hovered {
                Color { a: 0.11, ..p.ink }
            } else {
                Color { a: 0.055, ..p.ink }
            })),
            text_color: if pressed {
                p.accent
            } else if hovered {
                p.ink
            } else {
                p.ink2
            },
            border: Border {
                color: if pressed {
                    Color { a: 0.52, ..p.accent }
                } else {
                    Color { a: 0.07, ..p.ink }
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    })
    .on_press(msg)
    .into()
}

fn format_sleep_clock(ms: u64) -> String {
    let total_s = (ms + 999) / 1000;
    let h = total_s / 3600;
    let m = (total_s % 3600) / 60;
    let s = total_s % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Exact floating Nuvo "Sonido" popover anchored right above the bottom player bar!
pub fn sound_popover_overlay<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let tab = app.sound_tab;
    let card_width = app.sound_width_anim.clamp(420.0, 484.0);

    // ── Header row ("Sonido" + tab-specific trailing controls) ──
    let trailing: Element<'a, Message> = match tab {
        SoundTab::Eq => row![
            panel_chip(
                "Ganancia automática",
                app.config.eq_auto_gain,
                p,
                Message::ToggleEqAutoGain,
            ),
            panel_chip(
                "Comparar",
                app.eq_bypass,
                p,
                Message::ToggleEqBypass,
            ),
            container(Space::with_width(1).height(14)).style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.12, ..p.ink })),
                ..Default::default()
            }),
            nuvo_switch(app.config.eq_enabled, false, p, Message::ToggleEq),
        ]
        .align_y(Alignment::Center)
        .spacing(6)
        .into(),
        SoundTab::Space => nuvo_switch(
            app.config.moving_enabled,
            false,
            p,
            Message::ToggleMovingSound,
        ),
        SoundTab::Sleep => {
            if let Some(rem) = app.sleep_remaining_ms() {
                txt_semi(format!("Para en {}", format_sleep_clock(rem)))
                    .size(11.5)
                    .color(p.accent)
                    .into()
            } else if matches!(app.sleep_target, Some(SleepTarget::EndOfQueue)) {
                txt_semi("Para al acabar la cola")
                    .size(11.5)
                    .color(p.accent)
                    .into()
            } else {
                Space::with_width(0).into()
            }
        }
        _ => Space::with_width(0).into(),
    };

    let header = row![
        txt_semi("Sonido").size(15).color(p.ink),
        horizontal_space(),
        trailing,
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    // ── 5-Tab Segmented Bar with Nuvo Sliding Glass Lens (proportional widths -> zero text wrap!) ──
    let tabs = [
        (SoundTab::Eq, "Ecualizador"),
        (SoundTab::Speed, "Velocidad"),
        (SoundTab::Space, "Espacio"),
        (SoundTab::Sleep, "Temporizador"),
        (SoundTab::Moments, "Momentos"),
    ];
    let mut tab_items: Vec<Element<'a, Message>> = Vec::with_capacity(5);
    for (t_id, lbl) in tabs {
        let active = tab == t_id;
        tab_items.push(
            button(
                txt_med(lbl)
                    .size(11.5)
                    .color(if active { p.ink } else { p.ink2 }),
            )
            .padding([5, 11])
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered);
                button::Style {
                    background: if !active && hovered {
                        Some(Background::Color(Color { a: 0.06, ..p.ink }))
                    } else {
                        None
                    },
                    text_color: if active || hovered { p.ink } else { p.ink2 },
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }
            })
            .on_press(Message::SelectSoundTab(t_id))
            .into(),
        );
    }

    let segmented_bar: Element<'a, Message> = container(
        SlidingLensBar::new(tab_items, app.sound_lens_pos)
            .equal_width(false)
            .spacing(2.0)
            .padding(2.0, 3.0)
            .lens_style(
                Color { a: 0.22, ..p.accent },
                Color { a: 0.36, ..p.accent },
                8.0,
            )
            .tray_style(
                Color { a: 0.06, ..p.ink },
                tray_rim(p),
                10.0,
            ),
    )
    .width(Length::Fill)
    .center_x(Length::Fill)
    .into();

    let raw_panel_body: Element<'a, Message> = match tab {
        SoundTab::Eq => eq_tab_body(app, p),
        SoundTab::Speed => speed_tab_body(app, p),
        SoundTab::Space => space_tab_body(app, p),
        SoundTab::Sleep => sleep_tab_body(app, p),
        SoundTab::Moments => moments_tab_body(app, p),
    };
    let panel_body: Element<'a, Message> = TabSlideFade::new(
        raw_panel_body,
        app.sound_tab_anim,
        app.sound_tab_dir,
        popover_bg(p),
    )
    .into();

    let card_inner = column![header, segmented_bar, panel_body]
        .spacing(12)
        .padding([16, 16]);

    let card = mouse_area(
        container(card_inner)
            .width(Length::Fixed(card_width))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(popover_bg(p))),
                border: Border {
                    color: panel_rim(p),
                    width: 1.0,
                    radius: 18.0.into(),
                },
                shadow: Shadow {
                    color: Color { a: 0.52, ..Color::BLACK },
                    offset: Vector::new(0.0, 14.0),
                    blur_radius: 36.0,
                },
                ..Default::default()
            }),
    )
    .on_press(Message::Noop);

    // Expand organically upward and outward from the bottom-right equalizer icon with accent sheen!
    let expanding_card: Element<'a, Message> = ShellExpand::new(
        card,
        app.sound_anim,
        0.74,
        popover_bg(p),
        panel_rim(p),
        18.0,
    )
    .with_accent_rim(p.accent)
    .into();

    // Click-away overlay anchored cleanly bottom-right right above the player bar!
    let anchored = column![
        Space::with_height(Length::Fill),
        row![horizontal_space(), expanding_card, Space::with_width(18)],
        Space::with_height(84),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    TopLayer::new(
        mouse_area(
            container(anchored)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::CloseSoundPopover),
    )
    .into()
}

fn eq_tab_body<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let live = app.config.eq_enabled && !app.eq_bypass;
    let plot = Canvas::new(EqCurveCanvas {
        gains: app.eq_display_gains,
        spectrum_front: app.eq_spectrum_front,
        spectrum_back: app.eq_spectrum_back,
        live,
        clipping: app.eq_clipping,
        palette: p,
    })
    .width(Length::Fill)
    .height(Length::Fixed(PLOT_HEIGHT + 24.0));

    // Built-in presets arranged in clean Nuvo rows (4 per row)
    let mut presets_col = column![].spacing(6);
    if app.config.eq_preset == "Personalizado" {
        presets_col = presets_col.push(
            row![container(txt_med("Personalizado").size(11.5).color(p.ink))
                .padding([5, 10])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.18, ..p.ink })),
                    border: Border {
                        color: Color { a: 0.16, ..p.ink },
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                })]
            .spacing(6),
        );
    }

    for chunk in EQ_PRESETS.chunks(4) {
        let mut r = row![].spacing(6);
        for &(name, _) in chunk {
            let active = app.config.eq_preset == name;
            r = r.push(panel_chip(
                name,
                active,
                p,
                Message::SelectEqPreset(name.to_string()),
            ));
        }
        presets_col = presets_col.push(r);
    }

    // Custom saved presets (click to apply, × to remove)
    if !app.config.eq_custom_presets.is_empty() {
        let mut custom_row = row![].spacing(6).align_y(Alignment::Center);
        for cp in &app.config.eq_custom_presets {
            let active = app.config.eq_preset == cp.name;
            let pill = container(
                row![
                    button(txt_med(&cp.name).size(11.5).color(if active { p.ink } else { p.ink2 }))
                        .padding([4, 8])
                        .style(move |_, _| button::Style {
                            background: None,
                            ..Default::default()
                        })
                        .on_press(Message::SelectEqPreset(cp.name.clone())),
                    button(icons::win_close(10.0, p.ink3))
                        .padding([4, 6])
                        .style(move |_, _| button::Style {
                            background: None,
                            ..Default::default()
                        })
                        .on_press(Message::DeleteCustomEqPreset(cp.name.clone())),
                ]
                .align_y(Alignment::Center),
            )
            .style(move |_| container::Style {
                background: Some(Background::Color(if active {
                    Color { a: 0.18, ..p.ink }
                } else {
                    Color { a: 0.06, ..p.ink }
                })),
                border: Border {
                    color: Color { a: if active { 0.18 } else { 0.06 }, ..p.ink },
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            });
            custom_row = custom_row.push(pill);
        }
        presets_col = presets_col.push(
            scrollable(custom_row)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(0).scroller_width(0),
                ))
                .width(Length::Fill),
        );
    }

    // Save custom preset row ("+ Guardar como preajuste")
    let save_row: Element<'a, Message> = if app.eq_naming_preset {
        row![
            text_input(&crate::i18n::t("Nombre del preajuste…"), &app.eq_preset_draft)
                .on_input(Message::EqPresetDraftChanged)
                .on_submit(Message::SaveCustomEqPreset)
                .padding([5, 10])
                .size(12)
                .width(Length::Fill)
                .style(move |_, _| text_input::Style {
                    background: Background::Color(Color { a: 0.07, ..p.ink }),
                    border: Border {
                        color: panel_rim(p),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    icon: p.ink3,
                    placeholder: p.ink3,
                    value: p.ink,
                    selection: Color { a: 0.35, ..p.accent },
                }),
            panel_chip("Guardar", true, p, Message::SaveCustomEqPreset),
            panel_chip("Cancelar", false, p, Message::CancelNamingEqPreset),
        ]
        .align_y(Alignment::Center)
        .spacing(6)
        .into()
    } else {
        row![
            horizontal_space(),
            button(
                row![icons::plus(12.0, p.ink2), txt_med("Guardar como preajuste").size(11.5).color(p.ink2)]
                    .align_y(Alignment::Center)
                    .spacing(6),
            )
            .padding([5, 11])
            .style(subtle_button_style(p, false, 8.0))
            .on_press(Message::StartNamingEqPreset),
        ]
        .into()
    };

    // Bottom hairline + Remember per track / per artist switches
    let cur_track = app.current_track();
    let track_rem = cur_track
        .map(|t| app.config.eq_by_track.contains_key(&t.id))
        .unwrap_or(false);
    let artist_key = cur_track
        .map(|t| t.artist.trim().to_lowercase())
        .filter(|a| !a.is_empty());
    let artist_rem = artist_key
        .as_deref()
        .map(|a| app.config.eq_by_artist.contains_key(a))
        .unwrap_or(false);

    let divider = container(Space::with_width(Length::Fill).height(1)).style(move |_| {
        container::Style {
            background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
            ..Default::default()
        }
    });

    let remember_row = row![
        row![
            nuvo_switch(
                track_rem,
                cur_track.is_none(),
                p,
                Message::ToggleRememberEqTrack,
            ),
            txt_med("Recordar para esta pista")
                .size(11.5)
                .color(if cur_track.is_some() { p.ink2 } else { p.ink3 }),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
        horizontal_space(),
        row![
            nuvo_switch(
                artist_rem,
                artist_key.is_none(),
                p,
                Message::ToggleRememberEqArtist,
            ),
            txt_med("Recordar para este artista")
                .size(11.5)
                .color(if artist_key.is_some() { p.ink2 } else { p.ink3 }),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
    ]
    .align_y(Alignment::Center);

    column![plot, presets_col, save_row, divider, remember_row]
        .spacing(10)
        .into()
}

fn studio_slider_style(p: Palette) -> impl Fn(&iced::Theme, slider::Status) -> slider::Style {
    move |_, status| {
        let active = matches!(status, slider::Status::Hovered | slider::Status::Dragged);
        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(p.accent),
                    Background::Color(Color { a: 0.14, ..p.ink }),
                ),
                width: 4.0,
                border: Border {
                    radius: 2.0.into(),
                    ..Default::default()
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle {
                    radius: if active { 7.0 } else { 5.8 },
                },
                background: Background::Color(if active { Color::WHITE } else { p.accent }),
                border_width: 1.8,
                border_color: if active { p.accent } else { Color::WHITE },
            },
        }
    }
}

fn speed_tab_body<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let active_preset = app.active_tempo_preset_id();

    let mut chips_col = column![].spacing(6);
    for chunk in TEMPO_PRESETS.chunks(3) {
        let mut r = row![].spacing(6);
        for pr in chunk {
            r = r.push(panel_chip(
                pr.label,
                active_preset == Some(pr.id),
                p,
                Message::ApplyTempoPreset(pr.id.to_string()),
            ));
        }
        chips_col = chips_col.push(r);
    }
    if active_preset.is_none() {
        chips_col = chips_col.push(
            container(txt_med("Personalizado").size(11).color(p.ink))
                .padding([4, 9])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.16, ..p.ink })),
                    border: Border {
                        radius: 7.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
        );
    }

    // Speed & Pitch sliders with live clickable reset readout
    let speed_block = column![
        row![
            txt_med("Velocidad").size(12).color(p.ink2),
            horizontal_space(),
            button(txt_semi(format!("{:.2}×", app.config.speed)).size(12).color(p.ink))
                .padding([2, 6])
                .style(ghost_icon_style(p, false, 6.0))
                .on_press(Message::SetSpeed(1.0)),
        ]
        .align_y(Alignment::Center),
        slider(0.50..=2.00, app.config.speed, Message::SetSpeed)
            .step(0.05_f32)
            .style(studio_slider_style(p))
            .width(Length::Fill),
    ]
    .spacing(4);

    let pitch = app.config.pitch_semitones;
    let pitch_text = format!("{}{:.1} st", if pitch > 0.0 { "+" } else { "" }, pitch);
    let pitch_block = column![
        row![
            txt_med("Tono").size(12).color(p.ink2),
            horizontal_space(),
            button(txt_semi(pitch_text).size(12).color(p.ink))
                .padding([2, 6])
                .style(ghost_icon_style(p, false, 6.0))
                .on_press(Message::SetPitchSemitones(0.0)),
        ]
        .align_y(Alignment::Center),
        slider(-12.0..=12.0, pitch, Message::SetPitchSemitones)
            .step(0.5_f32)
            .style(studio_slider_style(p))
            .width(Length::Fill),
    ]
    .spacing(4);

    let divider1 = container(Space::with_width(Length::Fill).height(1)).style(move |_| {
        container::Style {
            background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
            ..Default::default()
        }
    });

    let opt_row = |title: &'a str, hint: &'a str, checked: bool, msg: Message| {
        row![
            column![
                txt_med(title).size(12).color(p.ink),
                txt(hint).size(10.5).color(p.ink3),
            ]
            .spacing(2)
            .width(Length::Fill),
            nuvo_switch(checked, false, p, msg),
        ]
        .align_y(Alignment::Center)
        .spacing(10)
    };

    let mut opts = column![
        opt_row(
            "Vincular velocidad y tono",
            if app.config.pitch_linked {
                "El tono sube o baja junto a la velocidad"
            } else {
                "Bloqueo de tono independiente de la velocidad"
            },
            app.config.pitch_linked,
            Message::TogglePitchLinked,
        ),
        opt_row(
            "Mantener velocidad entre pistas",
            "Conserva la velocidad y el tono al cambiar de canción",
            app.config.keep_speed_across_tracks,
            Message::ToggleKeepSpeedAcrossTracks,
        ),
        opt_row(
            "Reverberación",
            "Añade profundidad de sala y eco suave",
            app.config.reverb_enabled,
            Message::ToggleReverb,
        ),
    ]
    .spacing(8);

    if app.config.reverb_enabled {
        opts = opts.push(
            column![
                row![
                    txt_med("Cantidad de reverberación").size(11.5).color(p.ink2),
                    horizontal_space(),
                    txt_semi(format!("{}%", (app.config.reverb_level * 100.0).round() as i32))
                        .size(11.5)
                        .color(p.ink),
                ],
                slider(0.05..=1.0, app.config.reverb_level, Message::SetReverbLevel)
                    .step(0.05_f32)
                    .style(studio_slider_style(p))
                    .width(Length::Fill),
            ]
            .spacing(4),
        );
    }

    let divider2 = container(Space::with_width(Length::Fill).height(1)).style(move |_| {
        container::Style {
            background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
            ..Default::default()
        }
    });

    let cur_track = app.current_track();
    let track_rem = cur_track
        .map(|t| app.config.tempo_by_track.contains_key(&t.id))
        .unwrap_or(false);
    let artist_key = cur_track
        .map(|t| t.artist.trim().to_lowercase())
        .filter(|a| !a.is_empty());
    let artist_rem = artist_key
        .as_deref()
        .map(|a| app.config.tempo_by_artist.contains_key(a))
        .unwrap_or(false);

    let remember_row = row![
        row![
            nuvo_switch(
                track_rem,
                cur_track.is_none(),
                p,
                Message::ToggleRememberTempoTrack,
            ),
            txt_med("Recordar para esta pista")
                .size(11.5)
                .color(if cur_track.is_some() { p.ink2 } else { p.ink3 }),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
        horizontal_space(),
        row![
            nuvo_switch(
                artist_rem,
                artist_key.is_none(),
                p,
                Message::ToggleRememberTempoArtist,
            ),
            txt_med("Recordar para este artista")
                .size(11.5)
                .color(if artist_key.is_some() { p.ink2 } else { p.ink3 }),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
    ]
    .align_y(Alignment::Center);

    column![chips_col, speed_block, pitch_block, divider1, opts, divider2, remember_row]
        .spacing(10)
        .into()
}

/// Live 60 FPS Spatial Audio Orbit Radar visualizer for the Espacio (4D/8D/16D) tab!
struct SpatialOrbitCanvas {
    time: f32,
    enabled: bool,
    preset: &'static str,
    speed: &'static str,
    palette: Palette,
}

impl canvas::Program<Message> for SpatialOrbitCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let p = self.palette;
        let w = bounds.width;
        let h = bounds.height;
        let cx = w * 0.5;
        let cy = h * 0.5;

        let bg = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), 12.0.into());
        frame.fill(&bg, Color { a: 0.78, ..p.deep });
        frame.stroke(
            &bg,
            Stroke::default().with_width(1.0).with_color(Color {
                a: if self.enabled { 0.28 } else { 0.12 },
                ..p.accent
            }),
        );

        let rx = (w * 0.34).min(96.0);
        let ry = (h * 0.34).min(30.0);

        // Orbit guide rings
        for &(scale, a) in &[(1.0_f32, 0.14_f32), (0.58_f32, 0.08_f32)] {
            let ring = Path::new(|b| {
                let steps = 48;
                for i in 0..=steps {
                    let ang = (i as f32 / steps as f32) * std::f32::consts::TAU;
                    let pt = Point::new(cx + ang.cos() * rx * scale, cy + ang.sin() * ry * scale);
                    if i == 0 {
                        b.move_to(pt);
                    } else {
                        b.line_to(pt);
                    }
                }
            });
            frame.stroke(
                &ring,
                Stroke::default()
                    .with_width(1.0)
                    .with_color(Color { a, ..p.ink }),
            );
        }

        // Listener head center marker
        let head = Path::circle(Point::new(cx, cy), 6.0);
        frame.fill(&head, Color { a: 0.18, ..p.ink });
        frame.stroke(
            &head,
            Stroke::default()
                .with_width(1.4)
                .with_color(Color { a: 0.55, ..p.ink2 }),
        );

        // L / R channel markers
        for &(lx, lbl) in &[(14.0_f32, "L"), (w - 14.0_f32, "R")] {
            frame.fill_text(CanvasText {
                content: lbl.to_string(),
                position: Point::new(lx, cy),
                color: Color { a: 0.40, ..p.ink3 },
                size: iced::Pixels(10.0),
                horizontal_alignment: iced::alignment::Horizontal::Center,
                vertical_alignment: iced::alignment::Vertical::Center,
                ..CanvasText::default()
            });
        }

        // Animated glowing orbiting sound source
        let omega = match self.speed {
            "slow" => 0.65_f32,
            "fast" => 2.1_f32,
            _ => 1.25_f32,
        };
        let phase = if self.enabled { self.time * omega } else { 0.4 };
        let orb_pos = |ph: f32| -> (Point, f32) {
            match self.preset {
                "4d" => (Point::new(cx + ph.sin() * rx, cy), 1.0),
                "16d" => {
                    let x = cx + ph.cos() * rx;
                    let y = cy + (ph * 2.0).sin() * ry * 0.92;
                    let depth = 0.78 + 0.35 * (ph.sin() * 0.5 + 0.5);
                    (Point::new(x, y), depth)
                }
                _ => {
                    let x = cx + ph.cos() * rx;
                    let y = cy + ph.sin() * ry;
                    let depth = 0.8 + 0.3 * (ph.sin() * 0.5 + 0.5);
                    (Point::new(x, y), depth)
                }
            }
        };

        // Soft luminous trail behind the sound orb
        if self.enabled {
            for t in 1..=8 {
                let (tp, d) = orb_pos(phase - t as f32 * 0.14);
                let frac = 1.0 - (t as f32 / 9.0);
                let dot = Path::circle(tp, 3.6 * d * frac);
                frame.fill(&dot, Color { a: 0.24 * frac, ..p.accent });
            }
        }

        let (pt, depth) = orb_pos(phase);
        let orb_col = if self.enabled { p.accent } else { p.ink3 };
        if self.enabled {
            let glow = Path::circle(pt, 12.0 * depth);
            frame.fill(&glow, Color { a: 0.24, ..p.accent });
        }
        let core = Path::circle(pt, 5.2 * depth);
        frame.fill(&core, orb_col);
        frame.stroke(
            &core,
            Stroke::default().with_width(1.6).with_color(Color::WHITE),
        );

        vec![frame.into_geometry()]
    }
}

fn space_tab_body<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let cur_preset = app.config.moving_preset.as_str();
    let cur_speed = app.config.moving_speed.as_str();
    let preset_static = match cur_preset {
        "4d" => "4d",
        "16d" => "16d",
        _ => "8d",
    };
    let speed_static = match cur_speed {
        "slow" => "slow",
        "fast" => "fast",
        _ => "medium",
    };

    let radar = Canvas::new(SpatialOrbitCanvas {
        time: app.anim_phase,
        enabled: app.config.moving_enabled,
        preset: preset_static,
        speed: speed_static,
        palette: p,
    })
    .width(Length::Fill)
    .height(Length::Fixed(86.0));

    let paths = row![
        panel_chip("4D", cur_preset == "4d", p, Message::SetMovingPreset("4d".into())),
        panel_chip("8D", cur_preset == "8d", p, Message::SetMovingPreset("8d".into())),
        panel_chip("16D", cur_preset == "16d", p, Message::SetMovingPreset("16d".into())),
    ]
    .spacing(6);

    let path_desc = match cur_preset {
        "4d" => "Movimiento suave de un oído a otro manteniendo el audio directo y limpio.",
        "16d" => "Órbita amplia de 360° con sensación de altura y sala inmersiva.",
        _ => "El sonido gira alrededor de tu cabeza pasando por delante y por detrás con sala.",
    };

    let divider = container(Space::with_width(Length::Fill).height(1)).style(move |_| {
        container::Style {
            background: Some(Background::Color(Color { a: 0.08, ..p.ink })),
            ..Default::default()
        }
    });

    let speeds = row![
        panel_chip("Lento", cur_speed == "slow", p, Message::SetMovingSpeed("slow".into())),
        panel_chip("Medio", cur_speed == "medium", p, Message::SetMovingSpeed("medium".into())),
        panel_chip("Rápido", cur_speed == "fast", p, Message::SetMovingSpeed("fast".into())),
    ]
    .spacing(6);

    column![
        radar,
        paths,
        txt(path_desc).size(12).color(p.ink2),
        divider,
        txt_med("Velocidad de giro").size(11.5).color(p.ink3),
        speeds,
        txt("Funciona mucho mejor con auriculares.").size(11).color(p.ink3),
    ]
    .spacing(10)
    .into()
}

fn sleep_tab_body<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let minutes_choices = [15u32, 30, 45, 60, 90];
    let mut mins_row = row![].spacing(4).padding(2);
    for m in minutes_choices {
        let active = matches!(app.sleep_target, Some(SleepTarget::Minutes(x)) if x == m);
        mins_row = mins_row.push(
            button(
                container(txt_med(format!("{m} min")).size(11.5).color(if active { p.ink } else { p.ink2 }))
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            )
            .width(Length::Fill)
            .padding([6, 4])
            .style(subtle_button_style(p, active, 8.0))
            .on_press(Message::ArmSleepTimer(SleepTarget::Minutes(m))),
        );
    }

    let eot_active = matches!(app.sleep_target, Some(SleepTarget::EndOfTrack));
    let eoq_active = matches!(app.sleep_target, Some(SleepTarget::EndOfQueue));
    let ends_row = row![
        button(
            container(txt_med("Al terminar la pista").size(11.5).color(if eot_active { p.ink } else { p.ink2 }))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .width(Length::Fill)
        .padding([7, 8])
        .style(subtle_button_style(p, eot_active, 8.0))
        .on_press(Message::ArmSleepTimer(SleepTarget::EndOfTrack)),
        button(
            container(txt_med("Al terminar la cola").size(11.5).color(if eoq_active { p.ink } else { p.ink2 }))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .width(Length::Fill)
        .padding([7, 8])
        .style(subtle_button_style(p, eoq_active, 8.0))
        .on_press(Message::ArmSleepTimer(SleepTarget::EndOfQueue)),
    ]
    .spacing(6);

    let custom_min = app.sleep_custom_input.trim().parse::<u32>().ok().filter(|&m| (1..=720).contains(&m));
    let mut custom_row = row![
        text_input(&crate::i18n::t("Minutos"), &app.sleep_custom_input)
            .on_input(Message::SleepCustomInputChanged)
            .on_submit(Message::SubmitCustomSleepTimer)
            .padding([6, 10])
            .size(12)
            .width(Length::Fixed(96.0))
            .style(move |_, _| text_input::Style {
                background: Background::Color(Color { a: 0.07, ..p.ink }),
                border: Border {
                    color: panel_rim(p),
                    width: 1.0,
                    radius: 8.0.into(),
                },
                icon: p.ink3,
                placeholder: p.ink3,
                value: p.ink,
                selection: Color { a: 0.35, ..p.accent },
            }),
        button(txt_med("Iniciar").size(11.5).color(if custom_min.is_some() { p.ink } else { p.ink3 }))
            .padding([6, 12])
            .style(subtle_button_style(p, custom_min.is_some(), 8.0))
            .on_press(Message::SubmitCustomSleepTimer),
    ]
    .align_y(Alignment::Center)
    .spacing(6);

    if app.sleep_target.is_some() {
        custom_row = custom_row.push(horizontal_space()).push(
            button(txt_med("Cancelar").size(11.5).color(Color::from_rgb8(248, 113, 113)))
                .padding([6, 12])
                .style(subtle_button_style(p, false, 8.0))
                .on_press(Message::CancelSleepTimer),
        );
    }

    column![
        mins_row,
        ends_row,
        custom_row,
        txt("El volumen bajará suavemente durante los últimos 30 segundos antes de pausar.")
            .size(11)
            .color(p.ink3),
    ]
    .spacing(10)
    .into()
}

fn moments_tab_body<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let cur_track = app.current_track();
    let clock = format_ms(app.position_ms);

    let mut mark_btn = button(
        row![
            icons::bookmark(14.0, if cur_track.is_some() { p.ink } else { p.ink3 }),
            txt_med(format!("Marcar momento ({clock})"))
                .size(12)
                .color(if cur_track.is_some() { p.ink } else { p.ink3 }),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(subtle_button_style(p, cur_track.is_some(), 10.0));

    if cur_track.is_some() {
        mark_btn = mark_btn.on_press(Message::AddMoment);
    }

    let mut list_col = column![].spacing(4);
    if let Some(tr) = cur_track {
        if let Some(moments) = app.config.track_moments.get(&tr.id) {
            let mut sorted = moments.clone();
            sorted.sort_by_key(|m| m.position_ms);
            if sorted.is_empty() {
                list_col = list_col.push(
                    txt("Guarda tus partes favoritas de esta canción para saltar a ellas con un clic.")
                        .size(11.5)
                        .color(p.ink3),
                );
            } else {
                for m in sorted {
                    let mid = m.id.clone();
                    let pos = m.position_ms;
                    list_col = list_col.push(
                        row![
                            button(
                                row![
                                    txt_semi(format_ms(pos)).size(11.5).color(p.accent),
                                    txt_med(m.label).size(12).color(p.ink),
                                ]
                                .align_y(Alignment::Center)
                                .spacing(10),
                            )
                            .width(Length::Fill)
                            .padding([6, 10])
                            .style(subtle_button_style(p, false, 8.0))
                            .on_press(Message::JumpToMoment(pos)),
                            button(icons::win_close(11.0, p.ink3))
                                .width(26)
                                .height(26)
                                .padding(7)
                                .style(ghost_icon_style(p, false, 8.0))
                                .on_press(Message::RemoveMoment(mid)),
                        ]
                        .align_y(Alignment::Center)
                        .spacing(4),
                    );
                }
            }
        } else {
            list_col = list_col.push(
                txt("Guarda tus partes favoritas de esta canción para saltar a ellas con un clic.")
                    .size(11.5)
                    .color(p.ink3),
            );
        }
    } else {
        list_col = list_col.push(
            txt("Reproduce una canción para marcar momentos en ella.")
                .size(11.5)
                .color(p.ink3),
        );
    }

    let list_scroll = scrollable(list_col)
        .style(thin_scrollbar_style(p))
        .height(Length::Shrink)
        .width(Length::Fill);

    column![
        mark_btn,
        container(list_scroll).max_height(190.0).width(Length::Fill),
    ]
    .spacing(10)
    .into()
}

/// Interactive Nuvo vertical capsule volume slider (drag + mouse wheel ±5%)
struct VolumeCapsuleCanvas {
    volume: f32,
    palette: Palette,
}

#[derive(Default)]
struct VolCanvasState {
    dragging: bool,
    hovered: bool,
}

impl canvas::Program<Message> for VolumeCapsuleCanvas {
    type State = VolCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        let level_at = |y: f32| -> f32 {
            let pad = 4.0_f32;
            let usable = (bounds.height - pad * 2.0).max(1.0);
            let frac = 1.0 - ((y - pad) / usable).clamp(0.0, 1.0);
            ((frac * 100.0).round() / 100.0).clamp(0.0, 1.0)
        };

        match ev {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    state.dragging = true;
                    return (event::Status::Captured, Some(Message::SetVolume(level_at(pos.y))));
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                state.hovered = cursor.is_over(bounds);
                if state.dragging {
                    if let Some(global) = cursor.position() {
                        let local_y = global.y - bounds.y;
                        return (event::Status::Captured, Some(Message::SetVolume(level_at(local_y))));
                    }
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
                    return (event::Status::Captured, None);
                }
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(bounds) {
                    let dy = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => y,
                        mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
                    };
                    if dy.abs() > 0.01 {
                        let step = if dy > 0.0 { 0.05 } else { -0.05 };
                        return (event::Status::Captured, Some(Message::StepVolume(step)));
                    }
                }
            }
            _ => {}
        }

        (event::Status::Ignored, None)
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let p = self.palette;
        let track_w = if state.hovered || state.dragging { 16.0 } else { 13.0 };
        let track_x = (bounds.width - track_w) * 0.5;
        let pad = 4.0;
        let track_h = (bounds.height - pad * 2.0).max(12.0);
        let r = track_w * 0.5;

        // Track background pill
        let track = Path::rounded_rectangle(
            Point::new(track_x, pad),
            Size::new(track_w, track_h),
            r.into(),
        );
        frame.fill(&track, Color { a: 0.14, ..p.ink });

        // Filled volume level growing smoothly from bottom up
        let frac = self.volume.clamp(0.0, 1.0);
        let fill_h = (track_h * frac).max(if frac > 0.005 { track_w } else { 0.0 });
        if fill_h > 0.5 {
            let fy = pad + track_h - fill_h;
            let fill = Path::rounded_rectangle(
                Point::new(track_x, fy),
                Size::new(track_w, fill_h),
                r.into(),
            );
            frame.fill(
                &fill,
                if state.hovered || state.dragging {
                    p.ink
                } else {
                    p.accent
                },
            );
        }

        vec![frame.into_geometry()]
    }
}

/// Sleek Nuvo hover vertical Volume popover rising right above the bottom-right speaker icon!
/// Supports mouse-wheel adjustment, click+drag, and click-to-mute.
pub fn volume_popover_overlay<'a>(app: &'a VortexApp, p: Palette) -> Element<'a, Message> {
    let pct = (app.config.volume.clamp(0.0, 1.0) * 100.0).round() as u32;
    let bar = Canvas::new(VolumeCapsuleCanvas {
        volume: app.config.volume.clamp(0.0, 1.0),
        palette: p,
    })
    .width(Length::Fixed(34.0))
    .height(Length::Fixed(124.0));

    let mute_btn = button(icons::volume(
        14.0,
        if pct == 0 {
            Color::from_rgb8(248, 113, 113)
        } else {
            p.ink2
        },
    ))
    .width(30)
    .height(30)
    .padding(8)
    .style(ghost_icon_style(p, pct == 0, 15.0))
    .on_press(Message::ToggleMute);

    let card = mouse_area(
        container(
            column![
                txt_semi(format!("{pct}%"))
                    .size(11)
                    .color(if pct == 0 { p.ink3 } else { p.ink }),
                bar,
                mute_btn,
            ]
            .align_x(Alignment::Center)
            .spacing(6)
            .padding([10, 8]),
        )
        .width(Length::Fixed(52.0))
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(popover_bg(p))),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 26.0.into(),
            },
            shadow: Shadow {
                color: Color { a: 0.48, ..Color::BLACK },
                offset: Vector::new(0.0, 10.0),
                blur_radius: 26.0,
            },
            ..Default::default()
        }),
    )
    .on_enter(Message::VolumeHoverEnter)
    .on_exit(Message::VolumeHoverExit)
    .on_press(Message::Noop);

    let expanding: Element<'a, Message> = ShellExpand::new(
        card,
        app.vol_anim,
        0.5,
        popover_bg(p),
        Color::TRANSPARENT,
        26.0,
    )
    .into();

    // Tempest moves its player around, so the popover follows wherever the speaker was drawn.
    if crate::ui::tempest::ENABLED {
        const ROOM: f32 = 210.0;
        let (centre, top) = speaker_position();
        let anchored = column![
            Space::with_height((top - 6.0 - ROOM).max(0.0)),
            row![
                Space::with_width((centre - 26.0).max(0.0)),
                container(expanding).height(ROOM).align_bottom(ROOM),
            ],
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        return TopLayer::new(anchored).into();
    }

    // Positioned directly above the right-most speaker icon in the floating player bar!
    let anchored = column![
        Space::with_height(Length::Fill),
        row![horizontal_space(), expanding, Space::with_width(24)],
        Space::with_height(78),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    TopLayer::new(anchored).into()
}

/// Where the speaker button was last drawn: horizontal centre and top edge, in window points.
static SPEAKER: [std::sync::atomic::AtomicU32; 2] = [
    std::sync::atomic::AtomicU32::new(0),
    std::sync::atomic::AtomicU32::new(0),
];

fn speaker_position() -> (f32, f32) {
    let read = |i: usize| f32::from_bits(SPEAKER[i].load(std::sync::atomic::Ordering::Relaxed));
    (read(0), read(1))
}

/// Hover + mouse-wheel trigger button for the player bar speaker icon
pub struct VolumeTrigger<'a, Message> {
    content: Element<'a, Message>,
    on_wheel: Box<dyn Fn(f32) -> Message + 'a>,
}

impl<'a, Message> VolumeTrigger<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        on_wheel: impl Fn(f32) -> Message + 'a,
    ) -> Self {
        Self {
            content: content.into(),
            on_wheel: Box::new(on_wheel),
        }
    }
}

impl<'a, Message> iced::advanced::Widget<Message, iced::Theme, iced::Renderer>
    for VolumeTrigger<'a, Message>
{
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &iced::Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        self.content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn on_event(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        ev: iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        if let iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) = ev {
            if cursor.is_over(layout.bounds()) {
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
                };
                if dy.abs() > 0.01 {
                    shell.publish((self.on_wheel)(if dy > 0.0 { 0.05 } else { -0.05 }));
                    return event::Status::Captured;
                }
            }
        }
        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            ev,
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
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        SPEAKER[0].store(bounds.center_x().to_bits(), std::sync::atomic::Ordering::Relaxed);
        SPEAKER[1].store(bounds.y.to_bits(), std::sync::atomic::Ordering::Relaxed);
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}

impl<'a, Message: 'a> From<VolumeTrigger<'a, Message>> for Element<'a, Message> {
    fn from(w: VolumeTrigger<'a, Message>) -> Self {
        Self::new(w)
    }
}
