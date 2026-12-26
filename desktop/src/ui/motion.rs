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
    advance_01_dt(progress, 16.0, duration_ms, reduced_motion);
}

/// Frame-rate-independent 0..=1 animation progress using actual elapsed `dt_ms`
#[inline]
pub fn advance_01_dt(progress: &mut f32, dt_ms: f32, duration_ms: f32, reduced_motion: bool) {
    if *progress >= 1.0 {
        return;
    }
    if reduced_motion || duration_ms <= 1.0 {
        *progress = 1.0;
    } else {
        let clamped_dt = dt_ms.clamp(1.0, 34.0);
        *progress = (*progress + clamped_dt / duration_ms).min(1.0);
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

/// Smooth studio popover shell expansion (`shell-in` / `shell-out`):
/// Expands organically UPWARD and OUTWARD from a sleek pill anchored above the trigger button
/// with two-axis Apple-style fluid easing, subtle accent border sheen, and a silky dissolving
/// frosted reveal so controls never jump or clip mid-expansion.
pub struct ShellExpand<'a, Message> {
    content: Element<'a, Message>,
    progress: f32,
    origin_x_frac: f32,
    bg: Color,
    rim: Color,
    accent_rim: Option<Color>,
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
            accent_rim: None,
            radius,
        }
    }

    pub fn with_accent_rim(mut self, accent: Color) -> Self {
        self.accent_rim = Some(accent);
        self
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
        let raw = self.progress.clamp(0.0, 1.0);
        if raw <= 0.004 {
            return;
        }
        if raw >= 0.996 {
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

        // Two-axis Apple-style fluid curve: width glides slightly ahead while height rises smoothly
        let e_w = cubic_bezier(raw, 0.14, 1.0, 0.26, 1.0);
        let e_h = cubic_bezier(raw, 0.20, 0.96, 0.28, 1.0);
        let e = e_h;

        let start_w = 64.0_f32.min(bounds.width);
        let start_h = 20.0_f32.min(bounds.height);
        let cur_w = start_w + (bounds.width - start_w) * e_w;
        let cur_h = (start_h + (bounds.height - start_h) * e_h).max(start_h);
        let anchor_x = bounds.x + bounds.width * self.origin_x_frac;
        let cur_x = (anchor_x - cur_w * self.origin_x_frac)
            .clamp(bounds.x, bounds.x + bounds.width - cur_w);
        let lift_y = (1.0 - e) * 10.0;
        let cur_y = bounds.y + bounds.height - cur_h + lift_y;
        let shell_rect = Rectangle {
            x: cur_x,
            y: cur_y,
            width: cur_w,
            height: cur_h,
        };
        let r = self.radius.min(cur_h * 0.5).min(cur_w * 0.5);
        let alpha = cubic_bezier((raw / 0.22).min(1.0), 0.2, 0.8, 0.2, 1.0);

        // Subtle glowing accent rim during expansion that gracefully settles into the crisp rim
        let rim_color = if let Some(ac) = self.accent_rim {
            let sheen = ((1.0 - raw) * 0.55).clamp(0.0, 0.55);
            Color {
                r: self.rim.r * (1.0 - sheen) + ac.r * sheen,
                g: self.rim.g * (1.0 - sheen) + ac.g * sheen,
                b: self.rim.b * (1.0 - sheen) + ac.b * sheen,
                a: (self.rim.a + sheen * 0.45).min(0.85) * alpha,
            }
        } else {
            Color {
                a: self.rim.a * alpha,
                ..self.rim
            }
        };

        renderer.with_layer(*viewport, |renderer| {
            // 1. Expanding rounded frosted shell with soft elevation shadow
            renderer.fill_quad(
                Quad {
                    bounds: shell_rect,
                    border: Border {
                        color: rim_color,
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

            // 2. Silky content bloom from 46% -> 100% with cubic ease-out dissolving veil + gentle settle
            if raw > 0.46 && cur_h > 36.0 && cur_w > 60.0 {
                let reveal = cubic_bezier(((raw - 0.46) / 0.54).clamp(0.0, 1.0), 0.16, 1.0, 0.3, 1.0);
                let inner_clip = Rectangle {
                    x: shell_rect.x + 1.0,
                    y: shell_rect.y + 1.0,
                    width: (shell_rect.width - 2.0).max(1.0),
                    height: (shell_rect.height - 2.0).max(1.0),
                };
                let settle_dy = (1.0 - reveal) * 8.0;
                renderer.with_layer(inner_clip, |renderer| {
                    renderer.with_translation(Vector::new(0.0, settle_dy), |renderer| {
                        self.content.as_widget().draw(
                            &tree.children[0],
                            renderer,
                            theme,
                            style,
                            layout,
                            cursor,
                            &inner_clip,
                        );
                    });
                    let veil_a = (1.0 - reveal) * 0.94;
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

            // 3. Crisp rim highlight pass over top edge
            renderer.fill_quad(
                Quad {
                    bounds: shell_rect,
                    border: Border {
                        color: rim_color,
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

/// Smooth horizontal slide + dissolving veil transition for switching tabs inside popovers.
pub struct TabSlideFade<'a, Message> {
    content: Element<'a, Message>,
    progress: f32,
    dir: i8,
    bg: Color,
}

impl<'a, Message> TabSlideFade<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        progress: f32,
        dir: i8,
        bg: Color,
    ) -> Self {
        Self {
            content: content.into(),
            progress: progress.clamp(0.0, 1.0),
            dir,
            bg,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for TabSlideFade<'a, Message> {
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

        if self.progress >= 0.996 || self.dir == 0 {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
            return;
        }

        let e = cubic_bezier(self.progress, 0.16, 1.0, 0.3, 1.0);
        let dx = (1.0 - e) * 18.0 * (self.dir as f32);
        let bounds = layout.bounds();

        renderer.with_layer(bounds, |renderer| {
            renderer.with_translation(Vector::new(dx, 0.0), |renderer| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    layout,
                    cursor,
                    &bounds,
                );
            });
            let veil_a = (1.0 - e) * 0.72;
            if veil_a > 0.01 {
                renderer.fill_quad(
                    Quad {
                        bounds,
                        ..Quad::default()
                    },
                    Background::Color(Color { a: veil_a, ..self.bg }),
                );
            }
        });
    }
}

impl<'a, Message: 'a> From<TabSlideFade<'a, Message>> for Element<'a, Message> {
    fn from(w: TabSlideFade<'a, Message>) -> Self {
        Self::new(w)
    }
}

/// Smooth right-side sliding drawer (used by Cola de reproducción):
/// Keeps inner child laid out at full `target_width` (zero text reflow/jitter) while
/// smoothly animating outer width from 0 -> target_width, sliding in from the right edge
/// with a subtle accent edge sheen and dissolving frosted veil.
pub struct DrawerSlide<'a, Message> {
    content: Element<'a, Message>,
    progress: f32,
    target_width: f32,
    bg: Color,
    accent: Color,
}

impl<'a, Message> DrawerSlide<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        progress: f32,
        target_width: f32,
        bg: Color,
        accent: Color,
    ) -> Self {
        Self {
            content: content.into(),
            progress: progress.clamp(0.0, 1.0),
            target_width,
            bg,
            accent,
        }
    }

    #[inline]
    fn eased(&self) -> f32 {
        cubic_bezier(self.progress, 0.16, 1.0, 0.3, 1.0)
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for DrawerSlide<'a, Message> {
    fn size(&self) -> Size<Length> {
        let w = (self.target_width * self.eased()).max(0.0);
        Size::new(Length::Fixed(w), Length::Fill)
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
        let e = self.eased();
        let vis_w = (self.target_width * e).clamp(0.0, limits.max().width);
        let h = limits.max().height;
        // Always lay out child at full target_width so rows/titles never wrap or jump mid-slide!
        let child_limits = Limits::new(
            Size::new(self.target_width, 0.0),
            Size::new(self.target_width, h),
        );
        let child = self
            .content
            .as_widget()
            .layout(&mut tree.children[0], renderer, &child_limits);
        Node::with_children(Size::new(vis_w, h), vec![child])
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
        if self.progress < 0.85 {
            return event::Status::Ignored;
        }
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
        if self.progress < 0.85 {
            return mouse::Interaction::default();
        }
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

        let bounds = layout.bounds();
        if bounds.width < 1.0 {
            return;
        }
        let Some(child_layout) = layout.children().next() else {
            return;
        };

        let e = self.eased();
        if e >= 0.996 {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
            return;
        }

        // Slide smoothly in from the right edge + dissolving frosted veil + subtle accent edge line
        let slide_dx = (1.0 - e) * 28.0;
        renderer.with_layer(bounds, |renderer| {
            renderer.with_translation(Vector::new(slide_dx, 0.0), |renderer| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    cursor,
                    &bounds,
                );
            });

            let veil_a = (1.0 - e) * 0.72;
            if veil_a > 0.01 {
                renderer.fill_quad(
                    Quad {
                        bounds,
                        ..Quad::default()
                    },
                    Background::Color(Color { a: veil_a, ..self.bg }),
                );
            }

            // Subtle glowing left border accent while sliding
            let edge_a = (1.0 - e) * 0.45 * e.min(1.0);
            if edge_a > 0.01 {
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle {
                            x: bounds.x,
                            y: bounds.y,
                            width: 1.5,
                            height: bounds.height,
                        },
                        ..Quad::default()
                    },
                    Background::Color(Color { a: edge_a, ..self.accent }),
                );
            }
        });
    }
}

impl<'a, Message: 'a> From<DrawerSlide<'a, Message>> for Element<'a, Message> {
    fn from(w: DrawerSlide<'a, Message>) -> Self {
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
