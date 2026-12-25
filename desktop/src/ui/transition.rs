use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{event, mouse, Background, Border, Color, Element, Event, Length, Point, Rectangle, Size};

use crate::ui::motion::nuvo_ease_out;

/// Direction of page navigation (matches Nuvo's `n-enter` rise vs Back/Forward directional glide!)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransitionDir {
    #[default]
    Rise,
    Forward,
    Back,
}

/// Smooth Nuvo screen-change transition container (`cubic-bezier(0.2, 0.7, 0.2, 1.0)` + subtle veil)
pub struct ScreenTransition<'a, Message> {
    content: Element<'a, Message>,
    progress: f32,
    dir: TransitionDir,
    veil_color: Color,
}

impl<'a, Message> ScreenTransition<'a, Message> {
    pub fn new(
        content: Element<'a, Message>,
        progress: f32,
        dir: TransitionDir,
        veil_color: Color,
    ) -> Self {
        Self {
            content,
            progress: progress.clamp(0.0, 1.0),
            dir,
            veil_color,
        }
    }

    fn eased(&self) -> f32 {
        nuvo_ease_out(self.progress)
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for ScreenTransition<'a, Message> {
    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(&self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let max = limits.max();
        let rem = 1.0 - self.eased();
        let (dx, dy) = match self.dir {
            TransitionDir::Rise => (0.0, rem * 14.0),
            TransitionDir::Forward => (rem * 18.0, rem * 5.0),
            TransitionDir::Back => (-rem * 18.0, rem * 4.0),
        };
        let child = self
            .content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
            .move_to(Point::new(dx, dy));
        Node::with_children(max, vec![child])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content
                .as_widget()
                .operate(&mut tree.children[0], child_layout, renderer, operation);
        }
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
        if let Some(child_layout) = layout.children().next() {
            return self.content.as_widget_mut().on_event(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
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
        if let Some(child_layout) = layout.children().next() {
            return self.content.as_widget().mouse_interaction(
                &tree.children[0],
                child_layout,
                cursor,
                viewport,
                renderer,
            );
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

        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }

        // Smooth Nuvo dissolve veil
        let rem = 1.0 - self.eased();
        if rem > 0.01 {
            renderer.fill_quad(
                Quad {
                    bounds: layout.bounds(),
                    border: Border::default(),
                    ..Quad::default()
                },
                Background::Color(Color {
                    a: rem * 0.44,
                    ..self.veil_color
                }),
            );
        }
    }
}

impl<'a, Message: 'a> From<ScreenTransition<'a, Message>> for Element<'a, Message> {
    fn from(t: ScreenTransition<'a, Message>) -> Self {
        Self::new(t)
    }
}
