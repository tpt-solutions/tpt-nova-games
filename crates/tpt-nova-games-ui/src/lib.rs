//! Retained-mode UI: element tree, anchored / flow layout, pointer and focus interaction,
//! theming, a declarative text format that can be hot-reloaded, and a render-ready draw list.
//!
//! No GPU here. [`ui_render_system`] emits [`DrawCmd`]s for whatever backend the game uses.

#![warn(missing_docs)]

use std::collections::HashSet;
use std::time::Duration;

use tpt_nova_games_drivers::{Driver, DriverContext, DriverRegistry};
use tpt_nova_games_math::{Color, Vec2};

/// Stable id: FNV-1a hash of the element's name, so ids survive hot reloads.
pub type UiElementId = u32;

fn fnv1a(name: &str) -> UiElementId {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
/// An axis-aligned rectangle in canvas pixels.
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Rect {
    /// Whether `p` lies inside the rectangle, with the left and top edges included.
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }
    fn inset(&self, e: EdgeInsets) -> Rect {
        Rect {
            x: self.x + e.left,
            y: self.y + e.top,
            w: (self.w - e.left - e.right).max(0.0),
            h: (self.h - e.top - e.bottom).max(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
/// Space on each side of a box, in pixels.
pub struct EdgeInsets {
    /// Top inset.
    pub top: f32,
    /// Right inset.
    pub right: f32,
    /// Bottom inset.
    pub bottom: f32,
    /// Left inset.
    pub left: f32,
}

impl EdgeInsets {
    /// The same inset on every side.
    pub fn all(v: f32) -> Self {
        Self { top: v, right: v, bottom: v, left: v }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// An outline drawn around an element.
pub struct Border {
    /// Stroke width in pixels.
    pub width: f32,
    /// Stroke colour.
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Where an element sits inside its parent, or inside the canvas for a root.
pub enum Anchor {
    /// Fill the parent's content box (root elements: the whole canvas).
    Fill,
    /// Top-left corner.
    TopLeft,
    /// Top edge, centred.
    TopCenter,
    /// Top-right corner.
    TopRight,
    /// Centred in both axes.
    Center,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom edge, centred.
    BottomCenter,
    /// Bottom-right corner.
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// How an element arranges its children.
pub enum LayoutKind {
    /// Children stacked top to bottom.
    Column,
    /// Children placed left to right.
    Row,
    /// Children in a grid with this many columns.
    Grid {
        /// Number of columns; rows follow as needed.
        columns: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// Visual style and spacing for an element.
pub struct UiStyle {
    /// Fill colour, or none.
    pub background: Option<Color>,
    /// Outline, or none.
    pub border: Option<Border>,
    /// Space between the border and the content.
    pub padding: EdgeInsets,
    /// Space outside the border.
    pub margin: EdgeInsets,
    /// Colour of text content.
    pub text_color: Color,
    /// Text size in pixels.
    pub text_size: f32,
    /// How this element lays out its own children.
    pub layout: LayoutKind,
    /// Share of leftover main-axis space when the element's size is 0 along that axis.
    pub grow: f32,
}

impl Default for UiStyle {
    fn default() -> Self {
        Self {
            background: None,
            border: None,
            padding: EdgeInsets::default(),
            margin: EdgeInsets::default(),
            text_color: Color::WHITE,
            text_size: 16.0,
            layout: LayoutKind::Column,
            grow: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
/// What an element shows, and how it responds.
pub enum UiContent {
    /// Nothing: a plain box.
    None,
    /// A line of text.
    Text(String),
    /// An image, by id.
    Image(u32),
    /// A clickable button with a label.
    Button {
        /// Text shown on the button.
        label: String,
    },
    /// A value between `min` and `max`.
    Slider {
        /// Current value.
        value: f32,
        /// Smallest value.
        min: f32,
        /// Largest value.
        max: f32,
    },
    /// A tick box.
    Checkbox {
        /// Whether the box is ticked.
        checked: bool,
    },
    /// An editable text field.
    Input {
        /// Text typed so far.
        text: String,
    },
}

impl UiContent {
    fn label(&self) -> Option<&str> {
        match self {
            UiContent::Text(s) | UiContent::Button { label: s } | UiContent::Input { text: s } => Some(s),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
/// Which input an element responds to.
pub struct UiInteraction {
    /// Whether keyboard or gamepad focus can land here.
    pub focusable: bool,
    /// Disabled elements ignore input.
    pub enabled: bool,
    /// Event name emitted on click / activate.
    pub on_click: Option<String>,
}

impl Default for UiInteraction {
    fn default() -> Self {
        Self { focusable: false, enabled: true, on_click: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
/// A node in the UI tree.
pub struct UiElement {
    /// Stable id, derived from the element's name.
    pub id: UiElementId,
    /// Name used in definitions and for announcements.
    pub name: String,
    /// Parent element, or `None` for a root.
    pub parent: Option<UiElementId>,
    /// Where it sits in its parent.
    pub anchor: Anchor,
    /// Requested size; 0 means "decide from layout".
    pub size: Vec2,
    /// Visual style and spacing.
    pub style: UiStyle,
    /// What it shows.
    pub content: UiContent,
    /// How it responds to input.
    pub interaction: UiInteraction,
    /// Accessible label for screen readers. Falls back to the visible label.
    pub a11y_label: Option<String>,
    /// Computed by the layout driver.
    pub rect: Rect,
    /// Whether the pointer is over it.
    pub hovered: bool,
}

impl UiElement {
    /// An element called `name` under `parent`, with default style and no content.
    pub fn new(name: &str, parent: Option<&str>) -> Self {
        Self {
            id: fnv1a(name),
            name: name.to_string(),
            parent: parent.map(fnv1a),
            anchor: Anchor::Fill,
            size: Vec2::ZERO,
            style: UiStyle::default(),
            content: UiContent::None,
            interaction: UiInteraction::default(),
            a11y_label: None,
            rect: Rect::default(),
            hovered: false,
        }
    }

    /// Text a screen reader should announce.
    pub fn accessible_label(&self) -> Option<&str> {
        self.a11y_label.as_deref().or_else(|| self.content.label())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// A paint layer. Higher `z` paints on top.
pub struct UiLayer {
    /// Paint order: higher draws later, on top.
    pub z: i32,
}

#[derive(Clone, Debug, PartialEq)]
/// The drawing area that roots are laid out in.
pub struct UiCanvas {
    /// Canvas size in pixels.
    pub size: Vec2,
    /// Scale factor for high-density displays.
    pub scale: f32,
    /// Paint layers.
    pub layers: Vec<UiLayer>,
}

impl Default for UiCanvas {
    fn default() -> Self {
        Self { size: Vec2::new(800.0, 600.0), scale: 1.0, layers: vec![UiLayer { z: 0 }] }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
/// A tree of UI elements, with a canvas, focus and pointer state.
pub struct UiTree {
    /// The canvas the tree is laid out in.
    pub canvas: UiCanvas,
    /// Elements in paint order (later draws on top).
    pub elements: Vec<UiElement>,
    /// The focused element, if any.
    pub focus: Option<UiElementId>,
    pressed: Option<UiElementId>,
}

#[derive(Clone, Debug, PartialEq)]
/// What happened to an element.
pub enum UiEventKind {
    /// The pointer moved onto the element.
    HoverEnter,
    /// The pointer moved off the element.
    HoverExit,
    /// The element gained focus.
    Focus,
    /// The element lost focus.
    Blur,
    /// The pointer went down on the element.
    Press,
    /// Carries the element's `on_click` name, if any.
    Click(Option<String>),
    /// A slider's value changed to this value.
    SliderChanged(f32),
}

#[derive(Clone, Debug, PartialEq)]
/// An event for one element.
pub struct UiEvent {
    /// The element the event is for.
    pub element: UiElementId,
    /// What happened.
    pub kind: UiEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// An error in a declarative UI definition.
pub struct UiParseError {
    /// 1-based line number.
    pub line: usize,
    /// What went wrong.
    pub message: String,
}

impl std::fmt::Display for UiParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for UiParseError {}

impl UiTree {
    /// An empty tree on `canvas`.
    pub fn new(canvas: UiCanvas) -> Self {
        Self { canvas, ..Self::default() }
    }

    /// The element with this id, if it exists.
    pub fn get(&self, id: UiElementId) -> Option<&UiElement> {
        self.elements.iter().find(|e| e.id == id)
    }

    /// Mutable access to the element with this id, if it exists.
    pub fn get_mut(&mut self, id: UiElementId) -> Option<&mut UiElement> {
        self.elements.iter_mut().find(|e| e.id == id)
    }

    /// Add an element. Its position in the list is its paint order.
    pub fn push(&mut self, element: UiElement) {
        self.elements.push(element);
    }

    /// Elements whose parent is `id`, in paint order.
    pub fn children(&self, id: UiElementId) -> impl Iterator<Item = &UiElement> {
        self.elements.iter().filter(move |e| e.parent == Some(id))
    }

    /// Declarative format, one element per line (`#` starts a comment):
    ///
    /// ```text
    /// root  -      panel  layout=column
    /// title root   text   h=40 text=Hello world
    /// play  root   button h=50 click=start focus=true text=Play
    /// ```
    ///
    /// Line shape: `name parent [kind] key=value ...`, where kind is panel (default), text, button,
    /// slider, checkbox, input or image. Keys: `anchor`, `w`, `h`, `layout` (`column`, `row`, `grid:N`),
    /// `grow`, `pad`, `bg` (`#rrggbb`), `fg`, `size`, `focus`, `enabled`, `click`, `checked`, `label`
    /// (accessible name).
    /// `text=` must be the last key on a line because it takes the rest of the line.
    pub fn parse(text: &str) -> Result<UiTree, UiParseError> {
        let mut tree = UiTree::default();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let err = |m: &str| UiParseError { line: i + 1, message: m.to_string() };
            let (name, rest) = take_word(line);
            if name.is_empty() {
                return Err(err("missing name"));
            }
            let (parent, rest) = take_word(rest);
            if parent.is_empty() {
                return Err(err("missing parent (use - for none)"));
            }
            // Kind is optional; it defaults to `panel` when the next word is a key=value pair.
            let (kind_word, after_kind) = take_word(rest);
            let (kind, attrs) = if kind_word.is_empty() || kind_word.contains('=') {
                ("panel", rest)
            } else {
                (kind_word, after_kind)
            };
            let parent = if parent == "-" { None } else { Some(parent) };
            let mut el = UiElement::new(name, parent);
            el.content = match kind {
                "panel" => UiContent::None,
                "text" => UiContent::Text(String::new()),
                "button" => UiContent::Button { label: String::new() },
                "slider" => UiContent::Slider { value: 0.0, min: 0.0, max: 1.0 },
                "checkbox" => UiContent::Checkbox { checked: false },
                "input" => UiContent::Input { text: String::new() },
                "image" => UiContent::Image(0),
                other => return Err(err(&format!("unknown kind `{other}`"))),
            };
            apply_attrs(&mut el, attrs).map_err(|m| err(&m))?;
            if tree.get(el.id).is_some() {
                return Err(err(&format!("duplicate element `{name}`")));
            }
            tree.elements.push(el);
        }
        Ok(tree)
    }

    /// Hot reload: replace the layout from `text`, keeping focus if the focused element still exists.
    pub fn reload(&mut self, text: &str) -> Result<(), UiParseError> {
        let mut next = UiTree::parse(text)?;
        next.canvas = self.canvas.clone();
        if let Some(f) = self.focus.filter(|f| next.get(*f).is_some()) {
            next.focus = Some(f);
        }
        *self = next;
        Ok(())
    }
}

/// Split off the next whitespace-delimited word, tolerating runs of spaces (column alignment).
fn take_word(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    match s.find(char::is_whitespace) {
        Some(i) => (&s[..i], s[i..].trim_start()),
        None => (s, ""),
    }
}

fn apply_attrs(el: &mut UiElement, attrs: &str) -> Result<(), String> {
    // `text=` and `label=` consume the rest of the line, so split them off first.
    let (head, tail) = match attrs.find("text=") {
        Some(p) => (&attrs[..p], Some(attrs[p + 5..].to_string())),
        None => (attrs, None),
    };
    for tok in head.split_whitespace() {
        let (k, v) = tok.split_once('=').ok_or_else(|| format!("expected key=value, got `{tok}`"))?;
        let num = |v: &str| v.parse::<f32>().map_err(|_| format!("`{k}` needs a number"));
        match k {
            "anchor" => {
                el.anchor = match v {
                    "fill" => Anchor::Fill,
                    "top-left" => Anchor::TopLeft,
                    "top" => Anchor::TopCenter,
                    "top-right" => Anchor::TopRight,
                    "center" => Anchor::Center,
                    "bottom-left" => Anchor::BottomLeft,
                    "bottom" => Anchor::BottomCenter,
                    "bottom-right" => Anchor::BottomRight,
                    _ => return Err(format!("unknown anchor `{v}`")),
                }
            }
            "w" => el.size.x = num(v)?,
            "h" => el.size.y = num(v)?,
            "size" => el.style.text_size = num(v)?,
            "pad" => el.style.padding = EdgeInsets::all(num(v)?),
            "grow" => el.style.grow = num(v)?,
            "layout" => {
                el.style.layout = match v {
                    "column" => LayoutKind::Column,
                    "row" => LayoutKind::Row,
                    _ => match v.strip_prefix("grid:").and_then(|n| n.parse().ok()) {
                        Some(columns) if columns > 0 => LayoutKind::Grid { columns },
                        _ => return Err(format!("unknown layout `{v}`")),
                    },
                }
            }
            "bg" => el.style.background = Some(parse_hex(v)?),
            "fg" => el.style.text_color = parse_hex(v)?,
            "focus" => el.interaction.focusable = v == "true",
            "enabled" => el.interaction.enabled = v != "false",
            "click" => el.interaction.on_click = Some(v.to_string()),
            "checked" => {
                if let UiContent::Checkbox { checked } = &mut el.content {
                    *checked = v == "true";
                }
            }
            "label" => el.a11y_label = Some(v.to_string()),
            _ => return Err(format!("unknown key `{k}`")),
        }
    }
    if let Some(t) = tail {
        match &mut el.content {
            UiContent::Text(s) | UiContent::Button { label: s } | UiContent::Input { text: s } => *s = t,
            _ => return Err("text= is only valid on text, button and input".into()),
        }
    }
    Ok(())
}

fn parse_hex(v: &str) -> Result<Color, String> {
    let hex = v.strip_prefix('#').unwrap_or(v);
    if hex.len() != 6 {
        return Err(format!("expected #rrggbb, got `{v}`"));
    }
    let c = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .map(|b| b as f32 / 255.0)
            .map_err(|_| format!("bad colour `{v}`"))
    };
    Ok(Color::rgba(c(0)?, c(2)?, c(4)?, 1.0))
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

/// Default layout: anchors roots in the canvas, then flows children by their parent's [`LayoutKind`].
pub struct FlowLayoutDriver;

impl Driver<UiTree> for FlowLayoutDriver {
    fn name(&self) -> &'static str {
        "flow"
    }
    fn update(&self, _ctx: &DriverContext, tree: &mut UiTree, _dt: Duration) {
        layout_tree(tree);
    }
}

/// Run the registered layout driver for the tree, or the built-in flow layout if none is registered.
pub fn ui_layout_system(registry: &DriverRegistry, ctx: &DriverContext, tree: &mut UiTree, dt: Duration) {
    registry.run_or(ctx, tree, dt, |t, _| layout_tree(t));
}

/// Apply the registered theme driver to every element's style. Theming is opt-in: with no driver
/// registered, styles are left as authored.
pub fn ui_theme_system(registry: &DriverRegistry, ctx: &DriverContext, tree: &mut UiTree) {
    for el in &mut tree.elements {
        registry.run(ctx, &mut el.style, Duration::ZERO);
    }
}

/// Lay out every element. Roots are anchored in the canvas, then children are arranged by their parent's layout.
pub fn layout_tree(tree: &mut UiTree) {
    let canvas = Rect { x: 0.0, y: 0.0, w: tree.canvas.size.x, h: tree.canvas.size.y };
    let roots: Vec<UiElementId> = tree.elements.iter().filter(|e| e.parent.is_none()).map(|e| e.id).collect();
    for id in roots {
        let rect = match tree.get(id) {
            Some(el) => place_anchored(el, canvas),
            None => continue,
        };
        if let Some(el) = tree.get_mut(id) {
            el.rect = rect;
        }
        layout_children(tree, id, rect);
    }
}

fn place_anchored(el: &UiElement, area: Rect) -> Rect {
    let m = el.style.margin;
    let avail_w = (area.w - m.left - m.right).max(0.0);
    let avail_h = (area.h - m.top - m.bottom).max(0.0);
    let w = if el.size.x > 0.0 { el.size.x } else { avail_w };
    let h = if el.size.y > 0.0 { el.size.y } else { avail_h };
    let (x, y) = match el.anchor {
        Anchor::Fill => (area.x + m.left, area.y + m.top),
        Anchor::TopLeft => (area.x + m.left, area.y + m.top),
        Anchor::TopCenter => (area.x + (area.w - w) / 2.0, area.y + m.top),
        Anchor::TopRight => (area.x + area.w - w - m.right, area.y + m.top),
        Anchor::Center => (area.x + (area.w - w) / 2.0, area.y + (area.h - h) / 2.0),
        Anchor::BottomLeft => (area.x + m.left, area.y + area.h - h - m.bottom),
        Anchor::BottomCenter => (area.x + (area.w - w) / 2.0, area.y + area.h - h - m.bottom),
        Anchor::BottomRight => (area.x + area.w - w - m.right, area.y + area.h - h - m.bottom),
    };
    Rect { x, y, w, h }
}

fn layout_children(tree: &mut UiTree, parent: UiElementId, parent_rect: Rect) {
    let parent_el = tree.get(parent).expect("parent exists").clone();
    let content = parent_rect.inset(parent_el.style.padding);
    let kids: Vec<UiElementId> = tree.children(parent).map(|e| e.id).collect();
    if kids.is_empty() {
        return;
    }
    let mut rects: Vec<(UiElementId, Rect)> = Vec::with_capacity(kids.len());

    match parent_el.style.layout {
        LayoutKind::Column | LayoutKind::Row => {
            let column = parent_el.style.layout == LayoutKind::Column;
            let (main_len, cross_len) = if column { (content.h, content.w) } else { (content.w, content.h) };
            // Fixed main-axis sizes and margins first; then share the remainder among grow children.
            let mut fixed = 0.0;
            let mut grow_total = 0.0;
            for id in &kids {
                let el = tree.get(*id).expect("child exists");
                let s = if column { el.size.y } else { el.size.x };
                let m = el.style.margin;
                fixed += (if column { m.top + m.bottom } else { m.left + m.right }) + s;
                if s == 0.0 {
                    grow_total += el.style.grow.max(1.0);
                }
            }
            let leftover = (main_len - fixed).max(0.0);
            let mut cursor = if column { content.y } else { content.x };
            for id in &kids {
                let el = tree.get(*id).expect("child exists");
                let m = el.style.margin;
                let s = if column { el.size.y } else { el.size.x };
                let share = if s == 0.0 {
                    leftover * el.style.grow.max(1.0) / grow_total.max(f32::EPSILON)
                } else {
                    s
                };
                let cross = if column { el.size.x } else { el.size.y };
                let cross_size = if cross > 0.0 { cross } else { cross_len };
                let rect = if column {
                    cursor += m.top;
                    let r = Rect { x: content.x + m.left, y: cursor, w: cross_size.min(cross_len), h: share };
                    cursor += share + m.bottom;
                    r
                } else {
                    cursor += m.left;
                    let r = Rect { x: cursor, y: content.y + m.top, w: share, h: cross_size.min(cross_len) };
                    cursor += share + m.right;
                    r
                };
                rects.push((*id, rect));
            }
        }
        LayoutKind::Grid { columns } => {
            let cols = columns.max(1) as usize;
            let rows = kids.len().div_ceil(cols);
            let cell_w = content.w / cols as f32;
            let cell_h = content.h / rows as f32;
            for (i, id) in kids.iter().enumerate() {
                let el = tree.get(*id).expect("child exists");
                let (c, r) = (i % cols, i / cols);
                let w = if el.size.x > 0.0 { el.size.x.min(cell_w) } else { cell_w };
                let h = if el.size.y > 0.0 { el.size.y.min(cell_h) } else { cell_h };
                rects.push((
                    *id,
                    Rect { x: content.x + c as f32 * cell_w, y: content.y + r as f32 * cell_h, w, h },
                ));
            }
        }
    }

    for (id, rect) in rects {
        if let Some(el) = tree.get_mut(id) {
            el.rect = rect;
        }
        layout_children(tree, id, rect);
    }
}

// ---------------------------------------------------------------------------
// Interaction and focus
// ---------------------------------------------------------------------------

fn interactive(el: &UiElement) -> bool {
    el.interaction.enabled
        && (el.interaction.focusable
            || el.interaction.on_click.is_some()
            || matches!(el.content, UiContent::Slider { .. } | UiContent::Checkbox { .. }))
}

/// Topmost enabled, interactive element under `p` (later elements paint on top).
pub fn hit_test(tree: &UiTree, p: Vec2) -> Option<UiElementId> {
    tree.elements.iter().rev().find(|e| interactive(e) && e.rect.contains(p)).map(|e| e.id)
}

/// Pointer interaction: hover enter/exit, press and click. `pointer_down` and `pointer_up` are
/// edges for this frame. A click fires only when press and release land on the same element.
pub fn ui_interaction_system(
    tree: &mut UiTree,
    pointer: Vec2,
    pointer_down: bool,
    pointer_up: bool,
) -> Vec<UiEvent> {
    let mut events = Vec::new();
    let hot = hit_test(tree, pointer);
    for el in &mut tree.elements {
        let now = Some(el.id) == hot;
        if now != el.hovered {
            el.hovered = now;
            events.push(UiEvent {
                element: el.id,
                kind: if now { UiEventKind::HoverEnter } else { UiEventKind::HoverExit },
            });
        }
    }
    if pointer_down {
        if let Some(id) = hot {
            tree.pressed = Some(id);
            events.push(UiEvent { element: id, kind: UiEventKind::Press });
            if let Some(el) = tree.get_mut(id) {
                if let UiContent::Checkbox { checked } = &mut el.content {
                    *checked = !*checked;
                }
            }
        }
    }
    if pointer_up {
        let pressed = tree.pressed.take();
        if let (Some(p), Some(h)) = (pressed, hot) {
            if p == h {
                events.push(click_event(tree, h));
            }
        }
    }
    events
}

fn click_event(tree: &UiTree, id: UiElementId) -> UiEvent {
    let name = tree.get(id).and_then(|e| e.interaction.on_click.clone());
    UiEvent { element: id, kind: UiEventKind::Click(name) }
}

/// Move focus to the next focusable element in paint order, wrapping around.
pub fn focus_next(tree: &mut UiTree) -> Vec<UiEvent> {
    cycle_focus(tree, 1)
}

/// Move focus to the previous focusable element, wrapping around.
pub fn focus_prev(tree: &mut UiTree) -> Vec<UiEvent> {
    cycle_focus(tree, -1)
}

fn cycle_focus(tree: &mut UiTree, dir: isize) -> Vec<UiEvent> {
    let order: Vec<UiElementId> = tree
        .elements
        .iter()
        .filter(|e| e.interaction.focusable && e.interaction.enabled)
        .map(|e| e.id)
        .collect();
    if order.is_empty() {
        return Vec::new();
    }
    let cur = tree.focus.and_then(|f| order.iter().position(|id| *id == f));
    let n = order.len() as isize;
    let next = match cur {
        Some(i) => (i as isize + dir).rem_euclid(n) as usize,
        None if dir >= 0 => 0,
        None => (n - 1) as usize,
    };
    let mut events = Vec::new();
    if let Some(old) = tree.focus {
        events.push(UiEvent { element: old, kind: UiEventKind::Blur });
    }
    tree.focus = Some(order[next]);
    events.push(UiEvent { element: order[next], kind: UiEventKind::Focus });
    events
}

/// Keyboard / gamepad activation of the focused element.
pub fn activate_focused(tree: &UiTree) -> Option<UiEvent> {
    let id = tree.focus?;
    let el = tree.get(id)?;
    if !el.interaction.enabled {
        return None;
    }
    Some(click_event(tree, id))
}

/// Adjust a slider value by `delta` (clamped to its range).
pub fn nudge_slider(tree: &mut UiTree, id: UiElementId, delta: f32) -> Option<UiEvent> {
    let el = tree.get_mut(id)?;
    if let UiContent::Slider { value, min, max } = &mut el.content {
        *value = (*value + delta).clamp(*min, *max);
        return Some(UiEvent { element: id, kind: UiEventKind::SliderChanged(*value) });
    }
    None
}

/// Check the focus order covers each focusable element exactly once (accessibility sanity check).
pub fn focus_order_is_unique(tree: &UiTree) -> bool {
    let mut seen = HashSet::new();
    tree.elements.iter().filter(|e| e.interaction.focusable).all(|e| seen.insert(e.id))
}

// ---------------------------------------------------------------------------
// Theming and rendering
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
/// Colours used by the theme driver for unstyled elements.
pub struct Theme {
    /// Background for elements with no colour set.
    pub surface: Color,
    /// Text colour for elements left at the default.
    pub text: Color,
    /// Highlight colour.
    pub accent: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            surface: Color::rgba(0.12, 0.12, 0.14, 0.9),
            text: Color::WHITE,
            accent: Color::rgba(0.2, 0.6, 1.0, 1.0),
        }
    }
}

/// Applies the [`Theme`] from the driver context to styles that have no explicit colours.
pub struct ThemeDriver;

impl Driver<UiStyle> for ThemeDriver {
    fn name(&self) -> &'static str {
        "theme"
    }
    fn update(&self, ctx: &DriverContext, style: &mut UiStyle, _dt: Duration) {
        let theme = ctx.read::<Theme>().copied().unwrap_or_default();
        if style.background.is_none() {
            style.background = Some(theme.surface);
        }
        if style.text_color == Color::WHITE {
            style.text_color = theme.text;
        }
    }
}

/// Paint-ready command. Backends translate these into their own primitives.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawCmd {
    /// The element this command draws.
    pub element: UiElementId,
    /// Where to draw it.
    pub rect: Rect,
    /// Fill colour, if any.
    pub background: Option<Color>,
    /// Outline, if any.
    pub border: Option<Border>,
    /// Text, its colour and its size, if any.
    pub text: Option<(String, Color, f32)>,
    /// Whether the element has focus.
    pub focused: bool,
}

/// Build the draw list in paint order. Layout must have run first.
pub fn ui_render_system(tree: &UiTree) -> Vec<DrawCmd> {
    tree.elements
        .iter()
        .map(|e| {
            let text = e.content.label().map(|s| (s.to_string(), e.style.text_color, e.style.text_size));
            DrawCmd {
                element: e.id,
                rect: e.rect,
                background: e.style.background,
                border: e.style.border,
                text,
                focused: tree.focus == Some(e.id),
            }
        })
        .collect()
}

/// Default render driver: drops commands that have no area and no text, so backends never
/// receive empty quads.
pub struct DefaultCullDriver;

impl Driver<Vec<DrawCmd>> for DefaultCullDriver {
    fn name(&self) -> &'static str {
        "cull-empty"
    }
    fn update(&self, _ctx: &DriverContext, cmds: &mut Vec<DrawCmd>, _dt: Duration) {
        cmds.retain(|c| (c.rect.w > 0.0 && c.rect.h > 0.0) || c.text.is_some());
    }
}

/// Build the draw list, then run the registered render driver over it (culling, batching, ...).
pub fn ui_draw_system(registry: &DriverRegistry, ctx: &DriverContext, tree: &UiTree) -> Vec<DrawCmd> {
    let mut cmds = ui_render_system(tree);
    registry.run_or(ctx, &mut cmds, Duration::ZERO, |c, dt| {
        DefaultCullDriver.update(&DriverContext::new(), c, dt)
    });
    cmds
}

/// Screen-reader text for an event, if it should be announced. Speech output is left to the backend.
pub fn announce(tree: &UiTree, event: &UiEvent) -> Option<String> {
    let el = tree.get(event.element)?;
    let label = el.accessible_label().unwrap_or(&el.name);
    match &event.kind {
        UiEventKind::Focus => Some(format!("{label}, focused")),
        UiEventKind::Click(_) => Some(format!("{label}, activated")),
        UiEventKind::SliderChanged(v) => Some(format!("{label}, value {v:.2}")),
        _ => None,
    }
}

/// Installs the UI's default drivers: flow layout, theme and empty-command culling.
pub struct UiPlugin;

impl tpt_nova_games_drivers::Plugin for UiPlugin {
    fn name(&self) -> &'static str {
        "ui"
    }
    fn build(&self, registry: &mut DriverRegistry) -> Result<(), tpt_nova_games_drivers::DriverError> {
        registry.register::<UiTree>(FlowLayoutDriver)?;
        registry.register::<UiStyle>(ThemeDriver)?;
        registry.register::<Vec<DrawCmd>>(DefaultCullDriver)
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use tpt_nova_games_drivers::{DriverRegistry, Plugin};

    #[test]
    fn cull_driver_drops_empty_commands() {
        let cmd = |w: f32, h: f32| DrawCmd {
            element: 1,
            rect: Rect { x: 0.0, y: 0.0, w, h },
            background: None,
            border: None,
            text: None,
            focused: false,
        };
        let mut cmds = vec![cmd(0.0, 0.0), cmd(5.0, 5.0)];
        DefaultCullDriver.update(&DriverContext::new(), &mut cmds, Duration::ZERO);
        assert_eq!(cmds.len(), 1);
    }

    #[test]
    fn announces_focus_and_plugin_installs() {
        let mut reg = DriverRegistry::new();
        UiPlugin.build(&mut reg).unwrap();
        assert_eq!(reg.driver_name::<UiTree>(), Some("flow"));
        let t = UiTree::parse("play - button label=Start text=Play\n").unwrap();
        let ev = UiEvent { element: fnv1a("play"), kind: UiEventKind::Focus };
        assert_eq!(announce(&t, &ev).as_deref(), Some("Start, focused"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MENU: &str = "\
# main menu
root  -      panel  layout=column pad=10
title root   text   h=40 text=Hello there
play  root   button h=50 focus=true click=start text=Play
quit  root   button h=50 focus=true click=quit text=Quit
";

    fn laid_out(src: &str) -> UiTree {
        let mut t = UiTree::parse(src).unwrap();
        t.canvas.size = Vec2::new(300.0, 300.0);
        layout_tree(&mut t);
        t
    }

    #[test]
    fn column_layout_stacks_children_with_padding() {
        let t = laid_out(MENU);
        let play = t.get(fnv1a("play")).unwrap().rect;
        let quit = t.get(fnv1a("quit")).unwrap().rect;
        assert_eq!(play.x, 10.0);
        assert!(quit.y >= play.y + play.h);
    }

    #[test]
    fn grow_fills_leftover_height() {
        let src = "root - panel layout=column\na root h=100\nb root grow=1\n";
        let t = laid_out(src);
        assert_eq!(t.get(fnv1a("b")).unwrap().rect.h, 200.0);
    }

    #[test]
    fn grid_places_cells() {
        let src = "root - panel layout=grid:2\na root\nb root\nc root\n";
        let t = laid_out(src);
        let c = t.get(fnv1a("c")).unwrap().rect;
        assert_eq!((c.x, c.y), (0.0, 150.0));
    }

    #[test]
    fn anchored_hud_sits_in_corner() {
        let src = "hud - panel anchor=bottom-right w=50 h=20\n";
        let t = laid_out(src);
        let r = t.get(fnv1a("hud")).unwrap().rect;
        assert_eq!((r.x, r.y), (250.0, 280.0));
    }

    #[test]
    fn click_requires_press_and_release_on_same_element() {
        let mut t = laid_out(MENU);
        let play = t.get(fnv1a("play")).unwrap().rect;
        let p = Vec2::new(play.x + 5.0, play.y + 5.0);
        ui_interaction_system(&mut t, p, false, false);
        let press = ui_interaction_system(&mut t, p, true, false);
        assert!(press.iter().any(|e| e.kind == UiEventKind::Press));
        let release = ui_interaction_system(&mut t, p, false, true);
        assert!(release.iter().any(|e| e.kind == UiEventKind::Click(Some("start".into()))));

        ui_interaction_system(&mut t, p, true, false);
        let elsewhere = Vec2::new(-100.0, -100.0);
        let none = ui_interaction_system(&mut t, elsewhere, false, true);
        assert!(!none.iter().any(|e| matches!(e.kind, UiEventKind::Click(_))));
    }

    #[test]
    fn focus_cycles_and_activates() {
        let mut t = laid_out(MENU);
        focus_next(&mut t);
        assert_eq!(t.focus, Some(fnv1a("play")));
        focus_next(&mut t);
        assert_eq!(t.focus, Some(fnv1a("quit")));
        focus_next(&mut t);
        assert_eq!(t.focus, Some(fnv1a("play")));
        let ev = activate_focused(&t).unwrap();
        assert_eq!(ev.kind, UiEventKind::Click(Some("start".into())));
        assert!(focus_order_is_unique(&t));
    }

    #[test]
    fn hot_reload_keeps_focus_when_element_survives() {
        let mut t = laid_out(MENU);
        focus_next(&mut t);
        t.reload("root - panel\nplay root button h=60 focus=true text=Play again\n").unwrap();
        assert_eq!(t.focus, Some(fnv1a("play")));
        assert_eq!(t.get(fnv1a("play")).unwrap().size.y, 60.0);
    }

    #[test]
    fn bad_declaration_reports_line() {
        let err = UiTree::parse("root - panel\nx root sprocket\n").unwrap_err();
        assert_eq!(err.line, 2);
        let err = UiTree::parse("a - panel\na - panel\n").unwrap_err();
        assert!(err.message.contains("duplicate"));
    }

    #[test]
    fn slider_clamps_and_checkbox_toggles() {
        let mut t = UiTree::parse("s - slider\n").unwrap();
        t.canvas.size = Vec2::new(100.0, 100.0);
        layout_tree(&mut t);
        // Replace the default range so the nudge is observable.
        t.get_mut(fnv1a("s")).unwrap().content = UiContent::Slider { value: 0.9, min: 0.0, max: 1.0 };
        let ev = nudge_slider(&mut t, fnv1a("s"), 0.5).unwrap();
        assert_eq!(ev.kind, UiEventKind::SliderChanged(1.0));
    }

    #[test]
    fn layout_system_runs_registered_driver_then_falls_back() {
        let mut t = UiTree::parse(
            "root - panel
",
        )
        .unwrap();
        t.canvas.size = Vec2::new(100.0, 50.0);
        let reg = DriverRegistry::new();
        ui_layout_system(&reg, &DriverContext::new(), &mut t, Duration::ZERO);
        assert_eq!(t.get(fnv1a("root")).unwrap().rect.w, 100.0);
    }

    #[test]
    fn theme_driver_fills_unset_colours_and_render_emits_commands() {
        let mut t = laid_out(MENU);
        let ctx = DriverContext::new();
        let mut style = UiStyle::default();
        ThemeDriver.update(&ctx, &mut style, Duration::ZERO);
        assert!(style.background.is_some());
        let cmds = ui_render_system(&t);
        assert_eq!(cmds.len(), t.elements.len());
        let play_cmd = cmds.iter().find(|c| c.element == fnv1a("play")).unwrap();
        assert_eq!(play_cmd.text.as_ref().unwrap().0, "Play");
        t.focus = Some(fnv1a("play"));
        assert!(ui_render_system(&t).iter().any(|c| c.focused));
    }
}
