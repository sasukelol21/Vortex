use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{event, mouse, Element, Event, Length, Rectangle, Size};

/// Intercepts vertical mouse-wheel ticks BEFORE `iced::widget::scrollable` can perform its
/// abrupt 60px step-jump, forwarding the delta to Vortex's 60 FPS exponential smooth-scroll
/// animator (`Message::SmoothWheel(f32)`).
///
/// Supports an optional `passthrough_top` zone (used on Home so scrolling over the `CoverArc`
/// carousel still spins the 3D cover arc seamlessly!).
pub struct SmoothWheelCatcher<'a, Message> {
    content: Element<'a, Message>,
    on_wheel: Box<dyn Fn(f32) -> Message + 'a>,
    passthrough_top: f32,
    enabled: bool,
}

impl<'a, Message> SmoothWheelCatcher<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        on_wheel: impl Fn(f32) -> Message + 'a,
    ) -> Self {
        Self {
            content: content.into(),
            on_wheel: Box::new(on_wheel),
            passthrough_top: 0.0,
            enabled: true,
        }
    }

    pub fn passthrough_top(mut self, px: f32) -> Self {
        self.passthrough_top = px.max(0.0);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for SmoothWheelCatcher<'a, Message> {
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
        if self.enabled {
            if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
                let bounds = layout.bounds();
                if let Some(pos) = cursor.position_in(bounds) {
                    if pos.y >= self.passthrough_top {
                        let dy_px = match delta {
                            mouse::ScrollDelta::Lines { y, .. } => -y * 108.0,
                            mouse::ScrollDelta::Pixels { y, .. } => -y * 1.15,
                        };
                        if dy_px.abs() > 0.5 {
                            shell.publish((self.on_wheel)(dy_px));
                            return event::Status::Captured;
                        }
                    }
                }
            }
        }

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

impl<'a, Message: 'a> From<SmoothWheelCatcher<'a, Message>> for Element<'a, Message> {
    fn from(w: SmoothWheelCatcher<'a, Message>) -> Self {
        Element::new(w)
    }
}
