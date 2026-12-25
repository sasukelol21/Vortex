use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path};
use iced::{
    event, mouse, Background, Border, Color, Element, Event, Length, Point, Rectangle, Shadow, Size,
    Vector,
};

/// Exact Nuvo cubic-bezier(x1, y1, x2, y2) solver (Newton-Raphson, 5 iterations -> < 1e-5 error)
#[inline]
pub fn cubic_bezier(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let ax = 3.0 * x1 - 3.0 * x2 + 1.0;
    let bx = 3.0 * x2 - 6.0 * x1;
    let cx = 3.0 * x1;
    let mut u = t;
    for _ in 0..5 {
        let x = ((ax * u + bx) * u + cx) * u - t;
        let dx = (3.0 * ax * u + 2.0 * bx) * u + cx;
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - x / dx).clamp(0.0, 1.0);
    }
    let ay = 3.0 * y1 - 3.0 * y2 + 1.0;
    let by = 3.0 * y2 - 6.0 * y1;
    let cy = 3.0 * y1;
    ((ay * u + by) * u + cy) * u
}

/// Exact Nuvo `--n-ease-out`: `cubic-bezier(0.2, 0.7, 0.2, 1.0)`
#[inline]
pub fn nuvo_ease_out(t: f32) -> f32 {
    cubic_bezier(t, 0.2, 0.7, 0.2, 1.0)
}

/// Exact Nuvo `--n-ease-inout`: `cubic-bezier(0.65, 0.0, 0.35, 1.0)`
#[allow(dead_code)]
#[inline]
pub fn nuvo_ease_in_out(t: f32) -> f32 {
    cubic_bezier(t, 0.65, 0.0, 0.35, 1.0)
}

/// Exponential 60 FPS smooth chase helper (returns true when still moving)
#[inline]
pub fn chase(cur: &mut f32, target: f32, factor: f32, eps: f32) -> bool {
    let diff = target - *cur;
    if diff.abs() <= eps {
        *cur = target;
        false
    } else {
        *cur += diff * factor;
        true
    }
}

/// Advance linear 0..=1 animation progress over `duration_ms` at 16ms tick rate
#[inline]
pub fn advance_01(progress: &mut f32, duration_ms: f32, reduced_motion: bool) {
    if *progress >= 1.0 {
        return;
    }
    if reduced_motion || duration_ms <= 1.0 {
        *progress = 1.0;
    } else {
        *progress = (*progress + 16.0 / duration_ms).min(1.0);
    }
}

/// Exact Rust port of Nuvo's signature sliding frosted glass `<Lens />` indicator!
/// Draws an animated glass pill behind the items that glides smoothly between slots at 60 FPS.
pub struct SlidingLensBar<'a, Message> {
    items: Vec<Element<'a, Message>>,
    lens_pos: f32,
    show_lens: bool,
    radius: f32,
    gap: f32,
    pad_x: f32,
    pad_y: f32,
    equal_width: bool,
    lens_bg: Color,
    lens_rim: Color,
    tray_bg: Color,
    tray_rim: Color,
    tray_radius: f32,
}

impl<'a, Message> SlidingLensBar<'a, Message> {
    pub fn new(items: Vec<Element<'a, Message>>, lens_pos: f32) -> Self {
        Self {
            items,
            lens_pos,
            show_lens: true,
            radius: 17.0,
            gap: 2.0,
            pad_x: 4.0,
            pad_y: 2.0,
            equal_width: false,
            lens_bg: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            lens_rim: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
            tray_bg: Color::from_rgba(1.0, 1.0, 1.0, 0.06),
            tray_rim: Color::from_rgba(1.0, 1.0, 1.0, 0.05),
            tray_radius: 19.0,
        }
    }

    pub fn show_lens(mut self, show: bool) -> Self {
        self.show_lens = show;
        self
    }

    pub fn equal_width(mut self, eq: bool) -> Self {
        self.equal_width = eq;
        self
    }

    pub fn spacing(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn padding(mut self, pad_y: f32, pad_x: f32) -> Self {
        self.pad_y = pad_y;
        self.pad_x = pad_x;
        self
    }

    pub fn lens_style(mut self, bg: Color, rim: Color, radius: f32) -> Self {
        self.lens_bg = bg;
        self.lens_rim = rim;
        self.radius = radius;
        self
    }

    pub fn tray_style(mut self, bg: Color, rim: Color, radius: f32) -> Self {
        self.tray_bg = bg;
        self.tray_rim = rim;
        self.tray_radius = radius;
        self
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for SlidingLensBar<'a, Message> {
    fn size(&self) -> Size<Length> {
        Size {
            width: if self.equal_width {
                Length::Fill
            } else {
                Length::Shrink
            },
            height: Length::Shrink,
        }
    }

    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.items);
    }

    fn layout(&self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) -> Node {
        let n = self.items.len();
        if n == 0 {
            return Node::new(Size::ZERO);
        }
        let max_w = limits.max().width;
        let max_h = limits.max().height;
        let mut children = Vec::with_capacity(n);
        let mut x = self.pad_x;
        let mut max_child_h = 0.0_f32;

        if self.equal_width && max_w.is_finite() {
            let total_gaps = self.gap * (n.saturating_sub(1) as f32);
            let slot_w = ((max_w - self.pad_x * 2.0 - total_gaps) / n as f32).max(16.0);
            let child_limits = Limits::new(Size::new(slot_w, 0.0), Size::new(slot_w, max_h));
            for (i, item) in self.items.iter().enumerate() {
                let node = item
                    .as_widget()
                    .layout(&mut tree.children[i], renderer, &child_limits)
                    .move_to(Point::new(x, self.pad_y));
                max_child_h = max_child_h.max(node.size().height);
                x += slot_w + self.gap;
                children.push(node);
            }
            // Vertically center all children inside max_child_h
            for child in &mut children {
                let dy = (max_child_h - child.size().height) * 0.5;
                if dy > 0.5 {
                    let b = child.bounds();
                    child.move_to_mut(Point::new(b.x, self.pad_y + dy));
                }
            }
            Node::with_children(Size::new(max_w, max_child_h + self.pad_y * 2.0), children)
        } else {
            let child_limits = Limits::new(Size::ZERO, Size::new(max_w, max_h));
            for (i, item) in self.items.iter().enumerate() {
                let node = item
                    .as_widget()
                    .layout(&mut tree.children[i], renderer, &child_limits)
                    .move_to(Point::new(x, self.pad_y));
                max_child_h = max_child_h.max(node.size().height);
                x += node.size().width + self.gap;
                children.push(node);
            }
            for child in &mut children {
                let dy = (max_child_h - child.size().height) * 0.5;
                if dy > 0.5 {
                    let b = child.bounds();
                    child.move_to_mut(Point::new(b.x, self.pad_y + dy));
                }
            }
            let total_w = (x - self.gap + self.pad_x).max(0.0);
            Node::with_children(Size::new(total_w, max_child_h + self.pad_y * 2.0), children)
        }
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((item, child_tree), child_layout) in self
            .items
            .iter()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            item.as_widget().operate(child_tree, child_layout, renderer, operation);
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
        for ((item, child_tree), child_layout) in self
            .items
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            let st = item.as_widget_mut().on_event(
                child_tree,
                event.clone(),
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if st == event::Status::Captured {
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
        for ((item, child_tree), child_layout) in self
            .items
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            let inter = item
                .as_widget()
                .mouse_interaction(child_tree, child_layout, cursor, viewport, renderer);
            if inter != mouse::Interaction::default() {
                return inter;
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

        // 1. Draw outer frosted tray pill (borderless SDF quad = silky anti-aliased pill corners!)
        renderer.fill_quad(
            Quad {
                bounds: layout.bounds(),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: self.tray_radius.into(),
                },
                ..Quad::default()
            },
            Background::Color(self.tray_bg),
        );

        // 2. Draw sliding frosted glass Lens pill interpolated smoothly between item rects!
        let rects: Vec<Rectangle> = layout.children().map(|c| c.bounds()).collect();
        if self.show_lens && !rects.is_empty() {
            let max_idx = (rects.len() - 1) as f32;
            let pos = self.lens_pos.clamp(0.0, max_idx);
            let i0 = (pos.floor() as usize).min(rects.len() - 1);
            let i1 = (pos.ceil() as usize).min(rects.len() - 1);
            let frac = pos - i0 as f32;
            let r0 = rects[i0];
            let r1 = rects[i1];
            let lens_rect = Rectangle {
                x: r0.x + (r1.x - r0.x) * frac,
                y: r0.y + (r1.y - r0.y) * frac,
                width: r0.width + (r1.width - r0.width) * frac,
                height: r0.height + (r1.height - r0.height) * frac,
            };
            renderer.fill_quad(
                Quad {
                    bounds: lens_rect,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: self.radius.into(),
                    },
                    shadow: Shadow {
                        color: Color { a: 0.24, ..Color::BLACK },
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 8.0,
                    },
                },
                Background::Color(self.lens_bg),
            );
        }

        // 3. Draw every child icon/label cleanly on top of the sliding lens
        for ((item, child_tree), child_layout) in self
            .items
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
        {
            item.as_widget()
                .draw(child_tree, renderer, theme, style, child_layout, cursor, viewport);
        }
    }
}

impl<'a, Message: 'a> From<SlidingLensBar<'a, Message>> for Element<'a, Message> {
    fn from(bar: SlidingLensBar<'a, Message>) -> Self {
        Self::new(bar)
    }
}

/// GPU-layered entrance motion wrapper for popovers, menus, modals, and toasts!
/// Port of Nuvo `Popover.module.css` (`pop-in` / `shell-rise`) & `Menu.module.css` (`unfold`).
pub struct AnimatedPop<'a, Message> {
    content: Element<'a, Message>,
    progress: f32,
    shift_y: f32,
    dim_alpha: f32,
}

impl<'a, Message> AnimatedPop<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, progress: f32, shift_y: f32) -> Self {
        Self {
            content: content.into(),
            progress: progress.clamp(0.0, 1.0),
            shift_y,
            dim_alpha: 0.0,
        }
    }

    pub fn dim_backdrop(mut self, max_alpha: f32) -> Self {
        self.dim_alpha = max_alpha.clamp(0.0, 0.85);
        self
    }

    fn eased(&self) -> f32 {
        nuvo_ease_out(self.progress)
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for AnimatedPop<'a, Message> {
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
        let dy = (1.0 - self.eased()) * self.shift_y;
        let child = self
            .content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits);
        let sz = child.size();
        Node::with_children(sz, vec![child.move_to(Point::new(0.0, dy))])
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

        let eased = self.eased();
        renderer.with_layer(*viewport, |renderer| {
            if self.dim_alpha > 0.001 {
                renderer.fill_quad(
                    Quad {
                        bounds: *viewport,
                        border: Border::default(),
                        ..Quad::default()
                    },
                    Background::Color(Color {
                        a: self.dim_alpha * eased,
                        ..Color::BLACK
                    }),
                );
            }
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
        });
    }
}

impl<'a, Message: 'a> From<AnimatedPop<'a, Message>> for Element<'a, Message> {
    fn from(w: AnimatedPop<'a, Message>) -> Self {
        Self::new(w)
    }
}

/// Exact Rust port of Nuvo `Popover.tsx` + `Popover.module.css` (`shell-in` / `shell-out`)!
/// Expands smoothly UPWARD and OUTWARD from a 44px×2px bottom sliver directly above the anchor
/// icon until reaching full card size (`cubic-bezier(0.2, 0.7, 0.2, 1.0)`), and collapses back down on close.
pub struct ShellExpand<'a, Message> {
    content: Element<'a, Message>,
    progress: f32,
    origin_x_frac: f32,
    bg: Color,
    rim: Color,
    radius: f32,
}

impl<'a, Message> ShellExpand<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        progress: f32,
        origin_x_frac: f32,
        bg: Color,
        rim: Color,
        radius: f32,
    ) -> Self {
        Self {
            content: content.into(),
            progress: progress.clamp(0.0, 1.0),
            origin_x_frac: origin_x_frac.clamp(0.05, 0.95),
            bg,
            rim,
            radius,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for ShellExpand<'a, Message> {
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
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        let e = nuvo_ease_out(self.progress);
        if e <= 0.004 {
            return;
        }
        if e >= 0.996 {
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
            return;
        }

        // Nuvo `Popover.tsx`: 44px bottom sliver expanding smoothly UPWARD and OUTWARD to full bounds!
        let start_w = 44.0_f32.min(bounds.width);
        let cur_w = start_w + (bounds.width - start_w) * e;
        let cur_h = (2.0 + (bounds.height - 2.0) * e).max(2.0);
        let anchor_x = bounds.x + bounds.width * self.origin_x_frac;
        let cur_x = (anchor_x - cur_w * self.origin_x_frac)
            .clamp(bounds.x, bounds.x + bounds.width - cur_w);
        let cur_y = bounds.y + bounds.height - cur_h;
        let shell_rect = Rectangle {
            x: cur_x,
            y: cur_y,
            width: cur_w,
            height: cur_h,
        };
        let r = self.radius.min(cur_h * 0.5).min(cur_w * 0.5);
        let alpha = (e / 0.18).min(1.0);

        renderer.with_layer(*viewport, |renderer| {
            // 1. Expanding rounded shell container with soft drop shadow
            renderer.fill_quad(
                Quad {
                    bounds: shell_rect,
                    border: Border {
                        color: Color {
                            a: self.rim.a * alpha,
                            ..self.rim
                        },
                        width: 1.0,
                        radius: r.into(),
                    },
                    shadow: Shadow {
                        color: Color {
                            a: 0.52 * alpha,
                            ..Color::BLACK
                        },
                        offset: Vector::new(0.0, 14.0 * e),
                        blur_radius: 36.0 * e,
                    },
                },
                Background::Color(Color {
                    a: self.bg.a * alpha,
                    ..self.bg
                }),
            );

            // 2. Keep interior hidden while the frosted shell expands (`e < 0.72`), then gently
            // materialize the contents with a silky dissolving frosted veil (`0.72 -> 1.0`) so
            // controls NEVER visibly clip or jump mid-expansion!
            if e > 0.72 && cur_h > 24.0 && cur_w > 40.0 {
                let reveal = ((e - 0.72) / 0.28).clamp(0.0, 1.0);
                let inner_clip = Rectangle {
                    x: shell_rect.x + 1.0,
                    y: shell_rect.y + 1.0,
                    width: (shell_rect.width - 2.0).max(1.0),
                    height: (shell_rect.height - 2.0).max(1.0),
                };
                renderer.with_layer(inner_clip, |renderer| {
                    self.content.as_widget().draw(
                        &tree.children[0],
                        renderer,
                        theme,
                        style,
                        layout,
                        cursor,
                        &inner_clip,
                    );
                    // Dissolving frosted veil over interior so text softly fades in after expansion
                    let veil_a = (1.0 - reveal) * 0.96;
                    if veil_a > 0.01 {
                        renderer.fill_quad(
                            Quad {
                                bounds: inner_clip,
                                border: Border {
                                    radius: r.into(),
                                    ..Default::default()
                                },
                                ..Quad::default()
                            },
                            Background::Color(Color {
                                a: veil_a,
                                ..self.bg
                            }),
                        );
                    }
                });
            }

            // 3. Razor-sharp expanding rim over top edge
            renderer.fill_quad(
                Quad {
                    bounds: shell_rect,
                    border: Border {
                        color: Color {
                            a: self.rim.a * alpha,
                            ..self.rim
                        },
                        width: 1.0,
                        radius: r.into(),
                    },
                    ..Quad::default()
                },
                Background::Color(Color::TRANSPARENT),
            );
        });
    }
}

impl<'a, Message: 'a> From<ShellExpand<'a, Message>> for Element<'a, Message> {
    fn from(w: ShellExpand<'a, Message>) -> Self {
        Self::new(w)
    }
}

/// Nuvo's signature 3-bar bouncing miniature playing indicator for active track rows!
struct PlayingBarsProgram {
    time: f32,
    playing: bool,
    color: Color,
}

impl<Message> canvas::Program<Message> for PlayingBarsProgram {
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
        let w = bounds.width;
        let h = bounds.height;
        let bar_w = 2.4_f32;
        let gap = 2.2_f32;
        let total_w = bar_w * 3.0 + gap * 2.0;
        let x0 = (w - total_w) * 0.5;
        let phases = [0.0_f32, 2.1_f32, 4.3_f32];
        let speeds = [6.4_f32, 8.2_f32, 7.1_f32];

        for i in 0..3 {
            let level = if self.playing {
                let s1 = (self.time * speeds[i] + phases[i]).sin() * 0.5 + 0.5;
                let s2 = (self.time * (speeds[i] * 0.53) + phases[i] * 1.7).cos() * 0.5 + 0.5;
                0.24 + (s1 * 0.65 + s2 * 0.35) * 0.72
            } else {
                0.26
            };
            let bh = (h * level).max(2.6);
            let bx = x0 + i as f32 * (bar_w + gap);
            let by = h - bh;
            let bar = Path::rounded_rectangle(Point::new(bx, by), Size::new(bar_w, bh), 1.2.into());
            frame.fill(&bar, self.color);
        }

        vec![frame.into_geometry()]
    }
}

pub fn playing_bars<'a, Message: 'a>(time: f32, playing: bool, color: Color) -> Element<'a, Message> {
    Canvas::new(PlayingBarsProgram {
        time,
        playing,
        color,
    })
    .width(Length::Fixed(14.0))
    .height(Length::Fixed(14.0))
    .into()
}

/// Smooth spinning loader ring (port of Nuvo `Toaster.module.css` `.spinner`, 0.9s linear infinite)
struct SpinnerProgram {
    time: f32,
    color: Color,
    track: Color,
}

impl<Message> canvas::Program<Message> for SpinnerProgram {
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
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let r = (bounds.width.min(bounds.height) * 0.5 - 1.5).max(3.0);

        let bg = Path::circle(center, r);
        frame.stroke(
            &bg,
            canvas::Stroke::default()
                .with_width(1.7)
                .with_color(self.track),
        );

        let start = (self.time * std::f32::consts::TAU / 0.9) % std::f32::consts::TAU;
        let arc = Path::new(|b| {
            let steps = 16;
            let sweep = std::f32::consts::PI * 0.85;
            for i in 0..=steps {
                let a = start + sweep * (i as f32 / steps as f32);
                let pt = Point::new(center.x + r * a.cos(), center.y + r * a.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
        });
        frame.stroke(
            &arc,
            canvas::Stroke::default()
                .with_width(1.9)
                .with_color(self.color),
        );

        vec![frame.into_geometry()]
    }
}

pub fn spinner<'a, Message: 'a>(time: f32, color: Color, track: Color) -> Element<'a, Message> {
    Canvas::new(SpinnerProgram { time, color, track })
        .width(Length::Fixed(15.0))
        .height(Length::Fixed(15.0))
        .into()
}
