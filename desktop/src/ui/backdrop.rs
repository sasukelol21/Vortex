use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Program};
use iced::{Color, Point, Rectangle, Renderer, Size};

use crate::config::HomeLayout;
use crate::theme::{Palette, ThemeId, ThemeMode};

/// Soft GPU-rendered atmospheric nebula/sky canvas behind the app
#[allow(dead_code)]
pub struct BackdropCanvas {
    pub palette: Palette,
    pub mode: ThemeMode,
    pub phase: f32,
}

impl<Message> Program<Message> for BackdropCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let p = self.palette;

        // Base fill
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), p.field);

        // Drifting layered atmospheric glow clouds (concentric translucent circles for smooth nebula look)
        let t = self.phase;
        let orbs = [
            (
                Point::new(w * (0.28 + 0.06 * (t * 0.35).sin()), h * (0.28 + 0.05 * (t * 0.27).cos())),
                w.max(h) * 0.42,
                p.accent,
                if self.mode == ThemeMode::Dark { 0.16 } else { 0.13 },
            ),
            (
                Point::new(w * (0.72 + 0.07 * (t * 0.29 + 1.4).cos()), h * (0.34 + 0.06 * (t * 0.31).sin())),
                w.max(h) * 0.38,
                mix(p.accent, p.ink, 0.25),
                if self.mode == ThemeMode::Dark { 0.11 } else { 0.09 },
            ),
            (
                Point::new(w * (0.50 + 0.05 * (t * 0.22 + 2.8).sin()), h * (0.74 + 0.04 * (t * 0.25).cos())),
                w.max(h) * 0.48,
                p.deep,
                if self.mode == ThemeMode::Dark { 0.55 } else { 0.30 },
            ),
        ];

        for (center, radius, color, base_alpha) in orbs {
            let rings = 8;
            for r_i in 0..rings {
                let frac = 1.0 - (r_i as f32 / rings as f32);
                let rad = radius * frac;
                let a = base_alpha * (1.0 - frac * 0.55) / (rings as f32 * 0.42);
                frame.fill(&Path::circle(center, rad), Color { a, ..color });
            }
        }

        // Subtle stardust particles in dark mode (or soft pollen specks in light mode)
        let star_count = 36;
        for i in 0..star_count {
            let fi = i as f32;
            let sx = ((fi * 73.13 + (t * 2.5 * (0.4 + (fi % 5.0) * 0.12))).rem_euclid(1000.0)) / 1000.0 * w;
            let sy = ((fi * 137.51).rem_euclid(1000.0)) / 1000.0 * (h * 0.72);
            let twinkle = 0.25 + 0.75 * (0.5 + 0.5 * (t * 1.4 + fi * 1.9).sin());
            let radius = 0.9 + (fi % 3.0) * 0.55;
            let alpha = if self.mode == ThemeMode::Dark {
                0.28 * twinkle
            } else {
                0.18 * twinkle
            };
            frame.fill(&Path::circle(Point::new(sx, sy), radius), Color { a: alpha, ..p.ink });
        }

        vec![frame.into_geometry()]
    }
}

/// Live animated 10-band spectrum visualizer behind the EQ
pub struct SpectrumCanvas {
    pub palette: Palette,
    pub bands: [f32; 10],
    pub enabled: bool,
    pub playing: bool,
    pub phase: f32,
}

impl<Message> Program<Message> for SpectrumCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let p = self.palette;

        // Horizontal 0 dB center line
        let mid_y = h * 0.5;
        frame.fill_rectangle(
            Point::new(0.0, mid_y),
            Size::new(w, 1.0),
            Color { a: 0.16, ..p.ink },
        );

        // Animated spectrum columns
        let cols = 40;
        let gap = 4.0;
        let col_w = ((w - gap * (cols as f32 - 1.0)) / cols as f32).max(2.0);
        for i in 0..cols {
            let norm = i as f32 / (cols as f32 - 1.0);
            let band_pos = norm * 9.0;
            let b0 = (band_pos.floor() as usize).min(9);
            let b1 = (b0 + 1).min(9);
            let frac = band_pos - b0 as f32;
            let gain = if self.enabled {
                self.bands[b0] * (1.0 - frac) + self.bands[b1] * frac
            } else {
                0.0
            };
            let eq_factor = ((gain + 12.0) / 24.0).clamp(0.08, 1.0);
            let energy = if self.playing {
                0.25 + 0.55 * (0.5 + 0.5 * (self.phase * 5.2 + i as f32 * 0.47).sin())
                    * (0.55 + 0.45 * (self.phase * 3.1 + i as f32 * 0.91).cos())
            } else {
                0.18
            };
            let bar_h = (h * 0.85 * energy * (0.45 + 0.75 * eq_factor)).clamp(6.0, h * 0.92);
            let x = i as f32 * (col_w + gap);
            let y = h - bar_h;
            frame.fill_rectangle(
                Point::new(x, y),
                Size::new(col_w, bar_h),
                Color {
                    a: if self.playing { 0.34 } else { 0.16 },
                    ..p.accent
                },
            );
        }

        // Smooth EQ curve line across the 10 bands
        let curve = Path::new(|b| {
            for i in 0..10 {
                let x = (i as f32 + 0.5) / 10.0 * w;
                let g = if self.enabled { self.bands[i] } else { 0.0 };
                let y = mid_y - (g / 12.0) * (h * 0.40);
                if i == 0 {
                    b.move_to(Point::new(x, y));
                } else {
                    b.line_to(Point::new(x, y));
                }
            }
        });
        frame.stroke(
            &curve,
            canvas::Stroke::default()
                .with_width(2.5)
                .with_color(p.accent),
        );

        vec![frame.into_geometry()]
    }
}

/// Sleek miniature Vortex window preview card for every theme tile
/// (layered aurora glow + mini TopBar pill + mini 3-cover arc + mini PlayerBar with accent progress!)
pub struct ThemeTileCanvas {
    pub id: ThemeId,
    pub mode: ThemeMode,
    pub active: bool,
}

impl<Message> Program<Message> for ThemeTileCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let tp = self.id.palette(self.mode);
        let r = 12.0_f32;

        // 1. Rounded deep base window
        let outer = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), r.into());
        frame.fill(&outer, tp.deep);

        // 2. Layered atmospheric aurora glow inside the preview card
        frame.fill(
            &Path::circle(Point::new(w * 0.24, h * 0.26), w * 0.44),
            Color { a: 0.65, ..tp.field },
        );
        frame.fill(
            &Path::circle(Point::new(w * 0.78, h * 0.28), w * 0.36),
            Color { a: 0.28, ..tp.accent },
        );
        frame.fill(
            &Path::circle(Point::new(w * 0.48, h * 0.85), w * 0.42),
            Color { a: 0.36, ..tp.raised },
        );

        // 3. Mini TopBar pill + search pill
        let top_y = 8.0;
        let nav_pill = Path::rounded_rectangle(Point::new(8.0, top_y), Size::new(26.0, 8.0), 4.0.into());
        frame.fill(&nav_pill, Color { a: 0.14, ..tp.ink });
        let nav_dot = Path::circle(Point::new(13.0, top_y + 4.0), 2.2);
        frame.fill(&nav_dot, tp.ink);

        let search_pill = Path::rounded_rectangle(
            Point::new(w * 0.38, top_y),
            Size::new(w * 0.34, 8.0),
            4.0.into(),
        );
        frame.fill(&search_pill, Color { a: 0.12, ..tp.ink });

        // 4. Mini 3-cover hero fan in center
        let mid_y = h * 0.44;
        let left_card = Path::rounded_rectangle(
            Point::new(w * 0.18, mid_y - 11.0),
            Size::new(22.0, 22.0),
            4.0.into(),
        );
        frame.fill(&left_card, Color { a: 0.65, ..tp.raised });
        let right_card = Path::rounded_rectangle(
            Point::new(w * 0.82 - 22.0, mid_y - 11.0),
            Size::new(22.0, 22.0),
            4.0.into(),
        );
        frame.fill(&right_card, Color { a: 0.55, ..tp.raised });

        let center_card = Path::rounded_rectangle(
            Point::new(w * 0.5 - 15.0, mid_y - 15.0),
            Size::new(30.0, 30.0),
            6.0.into(),
        );
        frame.fill(&center_card, tp.accent);
        frame.fill(
            &Path::circle(Point::new(w * 0.5, mid_y), 5.5),
            Color { a: 0.32, ..tp.deep },
        );
        frame.fill(
            &Path::circle(Point::new(w * 0.5, mid_y), 2.0),
            tp.ink,
        );

        // 5. Floating mini PlayerBar at bottom with accent progress strip
        let bar_h = 13.0;
        let bar_y = h - bar_h - 6.0;
        let bar_w = w - 16.0;
        let bar = Path::rounded_rectangle(Point::new(8.0, bar_y), Size::new(bar_w, bar_h), 5.0.into());
        frame.fill(&bar, Color { a: 0.78, ..tp.raised });
        let prog = Path::rounded_rectangle(
            Point::new(8.0, bar_y),
            Size::new(bar_w * 0.42, bar_h),
            5.0.into(),
        );
        frame.fill(&prog, Color { a: 0.34, ..tp.accent });
        // Mini play button dot in center of player bar
        frame.fill(&Path::circle(Point::new(w * 0.5, bar_y + bar_h * 0.5), 3.4), tp.ink);
        // Mini cover square on left of player bar
        let mini_cov = Path::rounded_rectangle(
            Point::new(11.0, bar_y + 2.5),
            Size::new(8.0, 8.0),
            2.0.into(),
        );
        frame.fill(&mini_cov, tp.accent);

        // 6. Crisp outer rim & active checkmark badge
        frame.stroke(
            &outer,
            canvas::Stroke::default()
                .with_width(if self.active { 2.0 } else { 1.0 })
                .with_color(if self.active {
                    tp.accent
                } else {
                    Color { a: 0.14, ..tp.ink }
                }),
        );

        if self.active {
            let badge_c = Point::new(w - 11.0, 11.0);
            frame.fill(&Path::circle(badge_c, 6.5), tp.accent);
            let check = Path::new(|b| {
                b.move_to(Point::new(badge_c.x - 2.8, badge_c.y + 0.1));
                b.line_to(Point::new(badge_c.x - 0.6, badge_c.y + 2.3));
                b.line_to(Point::new(badge_c.x + 3.0, badge_c.y - 2.1));
            });
            frame.stroke(
                &check,
                canvas::Stroke::default()
                    .with_width(1.7)
                    .with_color(tp.on_accent),
            );
        }

        vec![frame.into_geometry()]
    }
}

/// Crisp miniature wireframe preview for each selectable Home screen layout!
pub struct HomeLayoutPreviewCanvas {
    pub layout: HomeLayout,
    pub palette: Palette,
    pub active: bool,
}

impl<Message> Program<Message> for HomeLayoutPreviewCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let p = self.palette;

        let outer = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), 10.0.into());
        frame.fill(&outer, Color { a: 0.72, ..p.deep });

        let hi = if self.active { p.accent } else { Color { a: 0.32, ..p.ink } };
        let soft = Color { a: 0.14, ..p.ink };
        let mid = Color { a: 0.22, ..p.ink };

        match self.layout {
            HomeLayout::Classic => {
                // 3D CoverArc fan at top + 2 MIX cards + 3-col tracks
                for (dx, sz, c) in [(-24.0, 14.0, soft), (-12.0, 17.0, mid), (12.0, 17.0, mid), (24.0, 14.0, soft), (0.0, 21.0, hi)] {
                    let rect = Path::rounded_rectangle(
                        Point::new(w * 0.5 + dx - sz * 0.5, 19.0 - sz * 0.5),
                        Size::new(sz, sz),
                        3.5.into(),
                    );
                    frame.fill(&rect, c);
                }
                // 2 Mix cards
                frame.fill(&Path::rounded_rectangle(Point::new(8.0, 35.0), Size::new(18.0, 18.0), 3.5.into()), mid);
                frame.fill(&Path::rounded_rectangle(Point::new(30.0, 35.0), Size::new(15.0, 15.0), 3.5.into()), soft);
                // Bottom track pills
                for col in 0..3 {
                    let x = 8.0 + col as f32 * ((w - 22.0) / 3.0);
                    frame.fill(&Path::rounded_rectangle(Point::new(x, 58.0), Size::new((w - 28.0) / 3.0, 6.0), 2.5.into()), soft);
                }
            }
            HomeLayout::Bento => {
                // Big featured card left + 2x2 Bento tiles right + shelf bottom
                frame.fill(&Path::rounded_rectangle(Point::new(8.0, 9.0), Size::new(w * 0.44, 38.0), 5.0.into()), hi);
                let rx = 8.0 + w * 0.44 + 5.0;
                let rw = (w - rx - 13.0) * 0.5;
                for r in 0..2 {
                    for c in 0..2 {
                        frame.fill(
                            &Path::rounded_rectangle(
                                Point::new(rx + c as f32 * (rw + 4.0), 9.0 + r as f32 * 21.0),
                                Size::new(rw, 17.0),
                                3.5.into(),
                            ),
                            if r == 0 && c == 0 { mid } else { soft },
                        );
                    }
                }
                for i in 0..4 {
                    let sw = (w - 28.0) / 4.0;
                    frame.fill(&Path::rounded_rectangle(Point::new(8.0 + i as f32 * (sw + 4.0), 53.0), Size::new(sw, 12.0), 3.0.into()), soft);
                }
            }
            HomeLayout::Editorial => {
                // Big centered spotlight hero + sleek horizontal shelf below
                frame.fill(
                    &Path::rounded_rectangle(Point::new(w * 0.16, 8.0), Size::new(w * 0.68, 36.0), 6.0.into()),
                    Color { a: 0.24, ..hi },
                );
                frame.fill(&Path::rounded_rectangle(Point::new(w * 0.22, 14.0), Size::new(24.0, 24.0), 4.0.into()), hi);
                frame.fill(&Path::rounded_rectangle(Point::new(w * 0.22 + 30.0, 18.0), Size::new(34.0, 5.0), 2.0.into()), mid);
                frame.fill(&Path::rounded_rectangle(Point::new(w * 0.22 + 30.0, 27.0), Size::new(22.0, 5.0), 2.5.into()), soft);
                for i in 0..5 {
                    let sw = (w - 32.0) / 5.0;
                    frame.fill(&Path::rounded_rectangle(Point::new(8.0 + i as f32 * (sw + 4.0), 50.0), Size::new(sw, 15.0), 3.0.into()), soft);
                }
            }
            HomeLayout::Compact => {
                // 2 rows of 3 quick-resume pills + dense full-width tracklist
                let pw = (w - 24.0) / 3.0;
                for r in 0..2 {
                    for c in 0..3 {
                        frame.fill(
                            &Path::rounded_rectangle(
                                Point::new(8.0 + c as f32 * (pw + 4.0), 8.0 + r as f32 * 13.0),
                                Size::new(pw, 10.0),
                                3.0.into(),
                            ),
                            if r == 0 && c == 0 { hi } else { mid },
                        );
                    }
                }
                for row_i in 0..4 {
                    frame.fill(
                        &Path::rounded_rectangle(Point::new(8.0, 36.0 + row_i as f32 * 8.0), Size::new(w - 16.0, 5.5), 2.0.into()),
                        if row_i == 0 { mid } else { soft },
                    );
                }
            }
            HomeLayout::Aura => {
                // 3 floating dark glass panels with circular vinyl cover in center
                frame.fill(&Path::rounded_rectangle(Point::new(8.0, 14.0), Size::new(w * 0.20, 44.0), 4.0.into()), soft);
                frame.fill(&Path::rounded_rectangle(Point::new(w * 0.31, 10.0), Size::new(w * 0.38, 52.0), 6.0.into()), mid);
                frame.fill(&Path::circle(Point::new(w * 0.43, 36.0), 12.0), hi);
                frame.fill(&Path::rounded_rectangle(Point::new(w * 0.72, 14.0), Size::new(w * 0.20, 44.0), 4.0.into()), soft);
            }
            HomeLayout::Arcade => {
                // Left player deck + curved osu!-style right song banners
                frame.fill(&Path::rounded_rectangle(Point::new(6.0, 8.0), Size::new(w * 0.32, 56.0), 5.0.into()), soft);
                frame.fill(&Path::rounded_rectangle(Point::new(10.0, 12.0), Size::new(w * 0.24, 24.0), 4.0.into()), mid);
                for row_i in 0..5 {
                    let indent = ((row_i as i32 - 2).abs() as f32) * 5.0;
                    let col = if row_i == 2 { hi } else { Color { a: 0.42, ..p.accent } };
                    frame.fill(
                        &Path::rounded_rectangle(
                            Point::new(w * 0.42 + indent, 9.0 + row_i as f32 * 11.0),
                            Size::new(w * 0.54 - indent, 8.0),
                            2.5.into(),
                        ),
                        col,
                    );
                }
            }
        }

        frame.stroke(
            &outer,
            canvas::Stroke::default()
                .with_width(if self.active { 1.8 } else { 1.0 })
                .with_color(if self.active {
                    p.accent
                } else {
                    Color { a: 0.12, ..p.ink }
                }),
        );

        vec![frame.into_geometry()]
    }
}

#[allow(dead_code)]
fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r * (1.0 - t) + b.r * t,
        g: a.g * (1.0 - t) + b.g * t,
        b: a.b * (1.0 - t) + b.b * t,
        a: 1.0,
    }
}
