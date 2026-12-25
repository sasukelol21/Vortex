use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Radius;
use iced::{event, mouse, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, Vector};

/// Smooth 60 FPS overlapping curved 3D-arc cover carousel inspired by Nuvo's DiscoverArc.
/// Supports continuous floating-point slot offsets, mouse wheel spin, and click-drag with inertia.
pub struct CoverArc<'a, Message> {
    slots: Vec<(f32, Element<'a, Message>)>,
    height: f32,
    on_scroll: Option<Box<dyn Fn(f32) -> Message + 'a>>,
    on_drag: Option<Box<dyn Fn(f32) -> Message + 'a>>,
    on_drag_end: Option<Box<dyn Fn(f32) -> Message + 'a>>,
}

#[derive(Default)]
struct ArcState {
    dragging: bool,
    moved: bool,
    start_x: f32,
    last_x: f32,
    last_dx: f32,
}

impl<'a, Message> CoverArc<'a, Message> {
    pub fn new(slots: Vec<(f32, Element<'a, Message>)>) -> Self {
        Self {
            slots,
            height: 266.0,
            on_scroll: None,
            on_drag: None,
            on_drag_end: None,
        }
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn on_scroll(mut self, f: impl Fn(f32) -> Message + 'a) -> Self {
        self.on_scroll = Some(Box::new(f));
        self
    }

    pub fn on_drag(mut self, f: impl Fn(f32) -> Message + 'a) -> Self {
        self.on_drag = Some(Box::new(f));
        self
    }

    pub fn on_drag_end(mut self, f: impl Fn(f32) -> Message + 'a) -> Self {
        self.on_drag_end = Some(Box::new(f));
        self
    }

    fn slot_rect(width: f32, height: f32, offset: f32) -> (Rectangle, f32) {
        // Match Nuvo DiscoverArc (Image 3): wide horizontal spread, gentle shallow smile arc,
        // and clean ~10% centre emphasis so side covers stay clearly visible!
        let base = (width * 0.115).clamp(144.0, 182.0);
        let radius = (width * 0.86).max(680.0);
        let depth = radius * 0.54;
        let step = (base * 0.86) / radius;
        let angle = offset * step;
        let perspective = 1150.0_f32;
        let depth_scale = perspective / (perspective + depth * (1.0 - angle.cos()));
        let centre_lift = 1.0 + 0.10 * (1.0 - offset.abs().min(1.0));
        let scale = depth_scale * centre_lift;
        let size = base * scale;

        let cx = width * 0.5 + radius * angle.sin() * depth_scale;
        let centre_y = height * 0.55;
        let arc_rise = offset.abs().powf(1.35) * 3.4;
        let cy = centre_y - arc_rise;

        let rect = Rectangle {
            x: cx - size * 0.5,
            y: cy - size * 0.5,
            width: size,
            height: size,
        };
        let corner = (12.0 * scale).clamp(8.0, 14.0);
        (rect, corner)
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for CoverArc<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ArcState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ArcState::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fixed(self.height),
        }
    }

    fn children(&self) -> Vec<Tree> {
        self.slots.iter().map(|(_, el)| Tree::new(el)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let elems: Vec<&Element<'a, Message>> = self.slots.iter().map(|(_, el)| el).collect();
        tree.diff_children(&elems);
    }

    fn layout(&self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let max = limits.max();
        let width = max.width.max(320.0);
        let height = self.height;

        let mut nodes = Vec::with_capacity(self.slots.len());
        for ((offset, el), child_tree) in self.slots.iter().zip(tree.children.iter_mut()) {
            let (rect, _) = Self::slot_rect(width, height, *offset);
            let child_limits = Limits::new(
                Size::new(rect.width, rect.height),
                Size::new(rect.width, rect.height),
            );
            let node = el
                .as_widget()
                .layout(child_tree, renderer, &child_limits)
                .move_to(Point::new(rect.x, rect.y));
            nodes.push(node);
        }

        Node::with_children(Size::new(width, height), nodes)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds(), &mut |operation| {
            for ((_, el), (child_tree, child_layout)) in self
                .slots
                .iter()
                .zip(tree.children.iter_mut().zip(layout.children()))
            {
                el.as_widget()
                    .operate(child_tree, child_layout, renderer, operation);
            }
        });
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
        let state = tree.state.downcast_mut::<ArcState>();
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(bounds) {
                    if let Some(ref on_scroll) = self.on_scroll {
                        let dy = match delta {
                            mouse::ScrollDelta::Lines { x, y } => {
                                if x.abs() > y.abs() { x } else { y }
                            }
                            mouse::ScrollDelta::Pixels { x, y } => {
                                (if x.abs() > y.abs() { x } else { y }) / 60.0
                            }
                        };
                        if dy.abs() > 0.05 {
                            shell.publish(on_scroll(if dy > 0.0 { -1.0 } else { 1.0 }));
                            return event::Status::Captured;
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    state.dragging = true;
                    state.moved = false;
                    state.start_x = pos.x;
                    state.last_x = pos.x;
                    state.last_dx = 0.0;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.dragging {
                    if let Some(pos) = cursor.position() {
                        let local_x = pos.x - bounds.x;
                        let dx = local_x - state.last_x;
                        state.last_x = local_x;
                        if !state.moved && (local_x - state.start_x).abs() > 6.0 {
                            state.moved = true;
                        }
                        if state.moved && dx.abs() > 0.01 {
                            state.last_dx = dx;
                            let per_track = (bounds.width * 0.11).max(95.0);
                            if let Some(ref on_drag) = self.on_drag {
                                shell.publish(on_drag(-dx / per_track));
                            }
                            return event::Status::Captured;
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    let was_drag = state.moved;
                    let vel = state.last_dx;
                    state.dragging = false;
                    state.moved = false;
                    if was_drag {
                        let per_track = (bounds.width * 0.11).max(95.0);
                        if let Some(ref on_end) = self.on_drag_end {
                            shell.publish(on_end((-vel / per_track) * 2.5));
                        }
                        return event::Status::Captured;
                    }
                }
            }
            _ => {}
        }

        // Dispatch clicks FRONT-TO-BACK so overlapping front covers capture clicks first
        let children_layouts: Vec<Layout<'_>> = layout.children().collect();
        for i in (0..self.slots.len()).rev() {
            let status = self.slots[i].1.as_widget_mut().on_event(
                &mut tree.children[i],
                event.clone(),
                children_layouts[i],
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if status == event::Status::Captured {
                return event::Status::Captured;
            }
        }

        event::Status::Ignored
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<ArcState>();
        if state.dragging && state.moved {
            return mouse::Interaction::Grabbing;
        }
        let children_layouts: Vec<Layout<'_>> = layout.children().collect();
        for i in (0..self.slots.len()).rev() {
            if cursor.is_over(children_layouts[i].bounds()) {
                return self.slots[i].1.as_widget().mouse_interaction(
                    &tree.children[i],
                    children_layouts[i],
                    cursor,
                    viewport,
                    renderer,
                );
            }
        }
        mouse::Interaction::default()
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

        let bounds = layout.bounds();
        for (((offset, el), child_tree), child_layout) in self
            .slots
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            let child_bounds = child_layout.bounds();
            let (_, corner) = Self::slot_rect(bounds.width, bounds.height, *offset);
            let dist = offset.abs();
            let shadow_alpha = if dist < 0.5 { 0.62 } else { 0.44 };
            let shadow_blur = if dist < 0.5 { 28.0 } else { 18.0 };

            renderer.fill_quad(
                Quad {
                    bounds: child_bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: Radius::from(corner),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, shadow_alpha),
                        offset: Vector::new(0.0, 10.0),
                        blur_radius: shadow_blur,
                    },
                },
                Color::TRANSPARENT,
            );

            el.as_widget().draw(
                child_tree,
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
    }
}

impl<'a, Message: 'a> From<CoverArc<'a, Message>> for Element<'a, Message> {
    fn from(arc: CoverArc<'a, Message>) -> Self {
        Self::new(arc)
    }
}
