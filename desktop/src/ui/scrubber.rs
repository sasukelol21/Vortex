use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::Tree;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Radius;
use iced::gradient::Linear;
use iced::{event, mouse, Background, Border, Color, Element, Event, Gradient, Length, Radians, Rectangle, Size};

/// Nuvo-style full-bar interactive scrubber:
/// - Covers the entire 64 px height of the bottom player island behind the pill capsules.
/// - While dragging, updates ONLY visually at 60 FPS and emits `on_seek` ONCE on mouse release
///   (exact Nuvo Scrubber.tsx behavior — zero audio seek spam/glitches!).
pub struct IslandScrubber<Message> {
    progress: f32,
    duration_ms: u64,
    base_color: Color,
    played_color: Color,
    #[allow(dead_code)]
    border_color: Color,
    radius: f32,
    fade: f32,
    on_seek: Box<dyn Fn(f32) -> Message>,
}

#[derive(Default)]
struct ScrubberState {
    dragging: bool,
    drag_ratio: Option<f32>,
    hover_x: Option<f32>,
}

impl<Message> IslandScrubber<Message> {
    pub fn new(
        progress: f32,
        duration_ms: u64,
        base_color: Color,
        played_color: Color,
        border_color: Color,
        on_seek: impl Fn(f32) -> Message + 'static,
    ) -> Self {
        Self {
            progress: progress.clamp(0.0, 1.0),
            duration_ms,
            base_color,
            played_color,
            border_color,
            radius: 14.0,
            fade: 76.0,
            on_seek: Box::new(on_seek),
        }
    }

    /// Thin solid bar with no feathered edge (Tempest players).
    pub fn solid(mut self, radius: f32) -> Self {
        self.radius = radius;
        self.fade = 0.0;
        self
    }

    fn ratio_at(bounds: Rectangle, cursor_x: f32) -> f32 {
        if bounds.width <= 1.0 {
            return 0.0;
        }
        ((cursor_x - bounds.x) / bounds.width).clamp(0.0, 1.0)
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for IslandScrubber<Message> {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<ScrubberState>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(ScrubberState::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    fn layout(&self, _tree: &mut Tree, _renderer: &iced::Renderer, limits: &Limits) -> Node {
        Node::new(limits.max())
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) -> event::Status {
        let state = tree.state.downcast_mut::<ScrubberState>();
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    if self.duration_ms > 0 {
                        state.dragging = true;
                        state.drag_ratio = Some(Self::ratio_at(bounds, bounds.x + pos.x));
                        return event::Status::Captured;
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    state.hover_x = Some(pos.x);
                } else {
                    state.hover_x = None;
                }
                if state.dragging {
                    if let Some(pos) = cursor.position() {
                        state.drag_ratio = Some(Self::ratio_at(bounds, pos.x));
                        return event::Status::Captured;
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
                    let ratio = cursor
                        .position()
                        .map(|p| Self::ratio_at(bounds, p.x))
                        .or(state.drag_ratio)
                        .unwrap_or(self.progress);
                    state.drag_ratio = None;
                    if self.duration_ms > 0 {
                        let ms = ratio * (self.duration_ms as f32);
                        shell.publish((self.on_seek)(ms));
                    }
                    return event::Status::Captured;
                }
            }
            _ => {}
        }

        event::Status::Ignored
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<ScrubberState>();
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) && self.duration_ms > 0 {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;

        let state = tree.state.downcast_ref::<ScrubberState>();
        let bounds = layout.bounds();
        let rad = Radius::from(self.radius);
        let shown_progress = state.drag_ratio.unwrap_or(self.progress).clamp(0.0, 1.0);

        // 1. Dark unplayed base island pill (borderless smooth rounded edge — zero white fringe!)
        renderer.fill_quad(
            Quad {
                bounds,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: rad,
                },
                ..Quad::default()
            },
            Background::Color(self.base_color),
        );

        // 2. Played region wash across full height with soft feathered right edge
        let fill_w = (bounds.width * shown_progress).clamp(0.0, bounds.width);
        if fill_w > 1.0 {
            let fade_px = self.fade.min(fill_w);
            let solid_end = ((fill_w - fade_px) / fill_w).clamp(0.0, 0.98);
            let played_bounds = Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: fill_w,
                height: bounds.height,
            };
            let grad = Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                .add_stop(0.0, self.played_color)
                .add_stop(solid_end, self.played_color)
                .add_stop(
                    1.0,
                    Color {
                        a: if self.fade > 0.0 { 0.0 } else { self.played_color.a },
                        ..self.played_color
                    },
                );
            let fill_rad = Radius {
                top_left: self.radius,
                bottom_left: self.radius,
                top_right: if shown_progress > 0.985 { self.radius } else { 0.0 },
                bottom_right: if shown_progress > 0.985 { self.radius } else { 0.0 },
            };
            renderer.fill_quad(
                Quad {
                    bounds: played_bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: fill_rad,
                    },
                    ..Quad::default()
                },
                Background::Gradient(Gradient::Linear(grad)),
            );
        }

        // 3. Subtle hairline hover/drag guide (hidden over side control pills unless actively dragging!)
        let guide_x = if state.dragging {
            Some(fill_w)
        } else {
            state.hover_x.filter(|&hx| hx > 240.0 && hx < bounds.width - 230.0)
        };
        if let Some(hx) = guide_x.filter(|_| self.fade > 0.0) {
            if self.duration_ms > 0 && hx > 6.0 && hx < bounds.width - 6.0 {
                let line = Rectangle {
                    x: bounds.x + hx - 0.75,
                    y: bounds.y + 4.0,
                    width: 1.5,
                    height: (bounds.height - 8.0).max(2.0),
                };
                renderer.fill_quad(
                    Quad {
                        bounds: line,
                        border: Border {
                            radius: Radius::from(1.0),
                            ..Border::default()
                        },
                        ..Quad::default()
                    },
                    Background::Color(Color::from_rgba(1.0, 1.0, 1.0, if state.dragging { 0.45 } else { 0.22 })),
                );
            }
        }
    }
}

impl<'a, Message: 'a> From<IslandScrubber<Message>> for Element<'a, Message> {
    fn from(s: IslandScrubber<Message>) -> Self {
        Self::new(s)
    }
}
