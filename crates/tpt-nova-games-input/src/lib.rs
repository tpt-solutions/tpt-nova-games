//! Unified input layer: device state, platform-agnostic events, action mapping,
//! input buffering, deterministic replay, and hot-swappable device drivers.
//!
//! Platform backends (evdev, gilrs, winit, ...) translate their events into [`InputEvent`]
//! and feed them to [`InputState::apply`]. That is the `input_poll_system` boundary.

#![warn(missing_docs)]

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;
use std::time::Duration;

use tpt_nova_games_drivers::{Driver, DriverContext};
use tpt_nova_games_math::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
/// A keyboard key. Letters are stored as lowercase `Char`.
pub enum KeyCode {
    /// A printable character key, such as `a` or `1`.
    Char(char),
    /// Space bar.
    Space,
    /// Enter or return.
    Enter,
    /// Escape.
    Escape,
    /// Tab.
    Tab,
    /// Backspace.
    Backspace,
    /// Either shift key.
    Shift,
    /// Either control key.
    Control,
    /// Either alt key.
    Alt,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
}

impl KeyCode {
    /// Parse a key name from a mapping file. Single characters are case-insensitive.
    pub fn parse(s: &str) -> Option<Self> {
        let key = match s.to_ascii_lowercase().as_str() {
            "space" => Self::Space,
            "enter" => Self::Enter,
            "escape" | "esc" => Self::Escape,
            "tab" => Self::Tab,
            "backspace" => Self::Backspace,
            "shift" => Self::Shift,
            "control" | "ctrl" => Self::Control,
            "alt" => Self::Alt,
            "left" => Self::Left,
            "right" => Self::Right,
            "up" => Self::Up,
            "down" => Self::Down,
            other => {
                let mut chars = other.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => Self::Char(c),
                    _ => return None,
                }
            }
        };
        Some(key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
/// A mouse button.
pub enum MouseButton {
    /// Primary button.
    Left,
    /// Secondary button.
    Right,
    /// Wheel button.
    Middle,
    /// Any other button, by number.
    Other(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
/// A button on a standard gamepad. Names follow the Xbox-style layout.
pub enum GamepadButton {
    /// Bottom face button (A on Xbox layout).
    South,
    /// Right face button (B on Xbox layout).
    East,
    /// Top face button (Y on Xbox layout).
    North,
    /// Left face button (X on Xbox layout).
    West,
    /// Start or menu button.
    Start,
    /// Back or select button.
    Select,
    /// Left shoulder button.
    LeftBumper,
    /// Right shoulder button.
    RightBumper,
    /// D-pad up.
    DPadUp,
    /// D-pad down.
    DPadDown,
    /// D-pad left.
    DPadLeft,
    /// D-pad right.
    DPadRight,
}

/// Identifier of a connected gamepad.
pub type GamepadId = u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Which modifier keys are held.
pub struct ModifierState {
    /// Shift is held.
    pub shift: bool,
    /// Control is held.
    pub control: bool,
    /// Alt is held.
    pub alt: bool,
    /// Meta (Windows or Command) is held.
    pub meta: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
/// Keyboard state for this frame.
pub struct KeyboardState {
    /// Keys currently held down.
    pub keys: HashSet<KeyCode>,
    /// Modifier keys currently held.
    pub modifiers: ModifierState,
    /// Keys whose press edge happened since the last [`InputState::begin_frame`].
    pub just_pressed: HashSet<KeyCode>,
}

#[derive(Clone, Debug, Default, PartialEq)]
/// Mouse state for this frame.
pub struct MouseState {
    /// Cursor position in window pixels.
    pub position: Vec2,
    /// Cursor movement since the last frame.
    pub delta: Vec2,
    /// Mouse buttons currently held.
    pub buttons: HashSet<MouseButton>,
    /// Scroll wheel movement this frame.
    pub scroll: Vec2,
}

/// Indices into `GamepadState::axes`.
pub mod axis {
    /// Left stick, horizontal.
    pub const LEFT_X: usize = 0;
    /// Left stick, vertical.
    pub const LEFT_Y: usize = 1;
    /// Right stick, horizontal.
    pub const RIGHT_X: usize = 2;
    /// Right stick, vertical.
    pub const RIGHT_Y: usize = 3;
}

#[derive(Clone, Debug, PartialEq)]
/// State of one gamepad.
pub struct GamepadState {
    /// Which gamepad this is.
    pub id: GamepadId,
    /// Buttons currently held.
    pub buttons: HashSet<GamepadButton>,
    /// Stick axes in [-1, 1]; see [`axis`].
    pub axes: [f32; 8],
    /// Analog triggers in [0, 1]: left, right.
    pub triggers: [f32; 2],
    /// Rumble motor strengths in [0, 1] (output, set by the game).
    pub rumble: [f32; 2],
}

impl GamepadState {
    /// A pad with nothing pressed and both sticks centred.
    pub fn new(id: GamepadId) -> Self {
        Self { id, buttons: HashSet::new(), axes: [0.0; 8], triggers: [0.0; 2], rumble: [0.0; 2] }
    }
}

/// All connected gamepads, keyed by id. Ordered so iteration is deterministic.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GamepadSet {
    pads: BTreeMap<GamepadId, GamepadState>,
}

impl GamepadSet {
    /// The state of pad `id`, if it is connected.
    pub fn get(&self, id: GamepadId) -> Option<&GamepadState> {
        self.pads.get(&id)
    }
    /// Every connected pad, in id order.
    pub fn iter(&self) -> impl Iterator<Item = &GamepadState> {
        self.pads.values()
    }
    /// Number of connected pads.
    pub fn len(&self) -> usize {
        self.pads.len()
    }
    /// Whether no pads are connected.
    pub fn is_empty(&self) -> bool {
        self.pads.is_empty()
    }
    fn entry(&mut self, id: GamepadId) -> &mut GamepadState {
        self.pads.entry(id).or_insert_with(|| GamepadState::new(id))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// One active touch.
pub struct TouchPoint {
    /// Touch identifier, stable while the finger is down.
    pub id: u64,
    /// Touch position in window pixels.
    pub position: Vec2,
}

#[derive(Clone, Debug, Default, PartialEq)]
/// Active touches for this frame.
pub struct TouchState {
    /// Every touch currently down.
    pub touches: Vec<TouchPoint>,
}

/// Platform-neutral input event. Backends translate their native events into these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    /// A key was pressed.
    KeyDown(KeyCode),
    /// A key was released.
    KeyUp(KeyCode),
    /// The modifier state changed.
    Modifiers(ModifierState),
    /// The cursor moved to this position.
    MouseMove(Vec2),
    /// A mouse button was pressed.
    MouseDown(MouseButton),
    /// A mouse button was released.
    MouseUp(MouseButton),
    /// The scroll wheel moved by this amount.
    Scroll(Vec2),
    /// A gamepad button changed state.
    GamepadButton {
        /// Pad that changed.
        id: GamepadId,
        /// Which button.
        button: GamepadButton,
        /// True when pressed, false when released.
        pressed: bool,
    },
    /// A stick axis changed. `value` is in [-1, 1].
    GamepadAxis {
        /// Pad that changed.
        id: GamepadId,
        /// Index into `axes`.
        axis: usize,
        /// New position in [-1, 1].
        value: f32,
    },
    /// An analogue trigger changed. `value` is in [0, 1].
    GamepadTrigger {
        /// Pad that changed.
        id: GamepadId,
        /// Trigger index: 0 left, 1 right.
        index: usize,
        /// Pull in [0, 1].
        value: f32,
    },
    /// A finger touched the screen.
    TouchStart {
        /// Touch identifier.
        id: u64,
        /// Where the finger landed.
        position: Vec2,
    },
    /// A touch moved.
    TouchMove {
        /// Touch identifier.
        id: u64,
        /// New position.
        position: Vec2,
    },
    /// A touch lifted.
    TouchEnd {
        /// Touch identifier.
        id: u64,
    },
}

/// Everything the game can read about input this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputState {
    /// Keyboard state.
    pub keyboard: KeyboardState,
    /// Mouse state.
    pub mouse: MouseState,
    /// All connected gamepads.
    pub gamepads: GamepadSet,
    /// Touch state.
    pub touches: TouchState,
}

impl InputState {
    /// Clear per-frame data (edges, deltas, scroll). Call once at the start of each frame.
    pub fn begin_frame(&mut self) {
        self.keyboard.just_pressed.clear();
        self.mouse.delta = Vec2::ZERO;
        self.mouse.scroll = Vec2::ZERO;
    }

    /// Apply one platform event to the state.
    pub fn apply(&mut self, event: InputEvent) {
        match event {
            InputEvent::KeyDown(k) => {
                if self.keyboard.keys.insert(k) {
                    self.keyboard.just_pressed.insert(k);
                }
            }
            InputEvent::KeyUp(k) => {
                self.keyboard.keys.remove(&k);
            }
            InputEvent::Modifiers(m) => self.keyboard.modifiers = m,
            InputEvent::MouseMove(p) => {
                self.mouse.delta += p - self.mouse.position;
                self.mouse.position = p;
            }
            InputEvent::MouseDown(b) => {
                self.mouse.buttons.insert(b);
            }
            InputEvent::MouseUp(b) => {
                self.mouse.buttons.remove(&b);
            }
            InputEvent::Scroll(s) => self.mouse.scroll += s,
            InputEvent::GamepadButton { id, button, pressed } => {
                let pad = self.gamepads.entry(id);
                if pressed {
                    pad.buttons.insert(button);
                } else {
                    pad.buttons.remove(&button);
                }
            }
            InputEvent::GamepadAxis { id, axis, value } => {
                if let Some(slot) = self.gamepads.entry(id).axes.get_mut(axis) {
                    *slot = value.clamp(-1.0, 1.0);
                }
            }
            InputEvent::GamepadTrigger { id, index, value } => {
                if let Some(slot) = self.gamepads.entry(id).triggers.get_mut(index) {
                    *slot = value.clamp(0.0, 1.0);
                }
            }
            InputEvent::TouchStart { id, position } | InputEvent::TouchMove { id, position } => {
                match self.touches.touches.iter_mut().find(|t| t.id == id) {
                    Some(t) => t.position = position,
                    None => self.touches.touches.push(TouchPoint { id, position }),
                }
            }
            InputEvent::TouchEnd { id } => self.touches.touches.retain(|t| t.id != id),
        }
    }

    /// Set rumble on a pad. Returns `false` if the pad is not connected.
    pub fn set_rumble(&mut self, id: GamepadId, low: f32, high: f32) -> bool {
        match self.gamepads.pads.get_mut(&id) {
            Some(pad) => {
                pad.rumble = [low.clamp(0.0, 1.0), high.clamp(0.0, 1.0)];
                true
            }
            None => false,
        }
    }
}

// ---------------------------------------------------------------------------
// Action mapping (hot-reloadable)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
/// A physical input that an action can be bound to.
pub enum Binding {
    /// A keyboard key.
    Key(KeyCode),
    /// A mouse button.
    Mouse(MouseButton),
    /// A gamepad button.
    Gamepad(GamepadButton),
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A mapping-file parse error.
pub struct MapError {
    /// 1-based line number of the error.
    pub line: usize,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for MapError {}

/// Maps named game actions to physical bindings.
///
/// File format, one action per line; `#` starts a comment:
/// ```text
/// jump = Space, South
/// fire = Left, Char(f)
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputMap {
    actions: BTreeMap<String, Vec<Binding>>,
}

impl InputMap {
    /// An empty mapping.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse a mapping file. Parse errors leave nothing half-applied.
    pub fn parse(text: &str) -> Result<Self, MapError> {
        let mut actions = BTreeMap::new();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let err = |message: String| MapError { line: i + 1, message };
            let (name, bindings) =
                line.split_once('=').ok_or_else(|| err("expected `action = bindings`".into()))?;
            let name = name.trim();
            if name.is_empty() {
                return Err(err("empty action name".into()));
            }
            let mut list = Vec::new();
            for token in bindings.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                list.push(parse_binding(token).ok_or_else(|| err(format!("unknown binding `{token}`")))?);
            }
            if list.is_empty() {
                return Err(err(format!("action `{name}` has no bindings")));
            }
            actions.insert(name.to_string(), list);
        }
        Ok(Self { actions })
    }

    /// Hot reload: replace the whole mapping if `text` is valid; otherwise keep the old one.
    pub fn reload(&mut self, text: &str) -> Result<(), MapError> {
        *self = Self::parse(text)?;
        Ok(())
    }

    /// Add `binding` to `action`, unless it is already bound.
    pub fn bind(&mut self, action: impl Into<String>, binding: Binding) {
        let list = self.actions.entry(action.into()).or_default();
        if !list.contains(&binding) {
            list.push(binding);
        }
    }

    /// The bindings for `action`, or an empty slice.
    pub fn bindings(&self, action: &str) -> &[Binding] {
        self.actions.get(action).map_or(&[], Vec::as_slice)
    }

    fn binding_active(binding: Binding, state: &InputState) -> bool {
        match binding {
            Binding::Key(k) => state.keyboard.keys.contains(&k),
            Binding::Mouse(b) => state.mouse.buttons.contains(&b),
            Binding::Gamepad(b) => state.gamepads.iter().any(|p| p.buttons.contains(&b)),
        }
    }

    /// Names of all actions with at least one active binding.
    pub fn active_actions(&self, state: &InputState) -> BTreeSet<String> {
        self.actions
            .iter()
            .filter(|(_, bs)| bs.iter().any(|b| Self::binding_active(*b, state)))
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Whether any binding of `action` is held in `state`.
    pub fn is_active(&self, action: &str, state: &InputState) -> bool {
        self.bindings(action).iter().any(|b| Self::binding_active(*b, state))
    }
}

fn parse_binding(token: &str) -> Option<Binding> {
    if let Some(inner) = token.strip_prefix("Char(").and_then(|s| s.strip_suffix(')')) {
        return KeyCode::parse(inner).map(Binding::Key);
    }
    if let Some(inner) = token.strip_prefix("Mouse(").and_then(|s| s.strip_suffix(')')) {
        return match inner.to_ascii_lowercase().as_str() {
            "left" => Some(Binding::Mouse(MouseButton::Left)),
            "right" => Some(Binding::Mouse(MouseButton::Right)),
            "middle" => Some(Binding::Mouse(MouseButton::Middle)),
            other => other.parse::<u8>().ok().map(|n| Binding::Mouse(MouseButton::Other(n))),
        };
    }
    let pad = match token.to_ascii_lowercase().as_str() {
        "south" => GamepadButton::South,
        "east" => GamepadButton::East,
        "north" => GamepadButton::North,
        "west" => GamepadButton::West,
        "start" => GamepadButton::Start,
        "select" => GamepadButton::Select,
        "leftbumper" => GamepadButton::LeftBumper,
        "rightbumper" => GamepadButton::RightBumper,
        "dpadup" => GamepadButton::DPadUp,
        "dpaddown" => GamepadButton::DPadDown,
        "dpadleft" => GamepadButton::DPadLeft,
        "dpadright" => GamepadButton::DPadRight,
        _ => return KeyCode::parse(token).map(Binding::Key),
    };
    Some(Binding::Gamepad(pad))
}

// ---------------------------------------------------------------------------
// Input buffering and replay
// ---------------------------------------------------------------------------

/// Short history of which actions fired on which tick, for frame-perfect buffered inputs.
#[derive(Clone, Debug)]
pub struct InputBuffer {
    capacity: usize,
    frames: VecDeque<(u64, BTreeSet<String>)>,
}

impl InputBuffer {
    /// A buffer that keeps the most recent `capacity` frames.
    pub fn new(capacity: usize) -> Self {
        Self { capacity: capacity.max(1), frames: VecDeque::new() }
    }

    /// Record the actions that fired on `tick`, dropping the oldest frame when full.
    pub fn push(&mut self, tick: u64, actions: BTreeSet<String>) {
        self.frames.push_back((tick, actions));
        while self.frames.len() > self.capacity {
            self.frames.pop_front();
        }
    }

    /// Was `action` pressed in the last `window` ticks (inclusive of `now`)?
    pub fn pressed_within(&self, action: &str, now: u64, window: u64) -> bool {
        self.frames.iter().any(|(t, a)| *t <= now && now - *t < window && a.contains(action))
    }

    /// Like [`Self::pressed_within`] but also removes the buffered press so it fires only once.
    pub fn consume(&mut self, action: &str, now: u64, window: u64) -> bool {
        let hit = self.frames.iter().rposition(|(t, a)| *t <= now && now - *t < window && a.contains(action));
        match hit {
            Some(i) => {
                self.frames[i].1.remove(action);
                true
            }
            None => false,
        }
    }
}

/// Records input per tick so a session can be replayed deterministically in tests.
#[derive(Clone, Debug, Default)]
pub struct InputRecorder {
    frames: Vec<(u64, InputState)>,
}

impl InputRecorder {
    /// Store a copy of `state` for `tick`.
    pub fn record(&mut self, tick: u64, state: &InputState) {
        self.frames.push((tick, state.clone()));
    }
    /// The recorded frames, oldest first.
    pub fn frames(&self) -> &[(u64, InputState)] {
        &self.frames
    }
    /// Turn the recording into a player for replay.
    pub fn into_player(self) -> InputPlayer {
        InputPlayer { frames: self.frames, cursor: 0 }
    }
}

#[derive(Clone, Debug)]
/// Replays a recorded input sequence, one frame at a time.
pub struct InputPlayer {
    frames: Vec<(u64, InputState)>,
    cursor: usize,
}

impl InputPlayer {
    /// Return the recorded state for `tick`, if it is the next frame in the recording.
    pub fn next_for(&mut self, tick: u64) -> Option<&InputState> {
        let (t, state) = self.frames.get(self.cursor)?;
        if *t == tick {
            self.cursor += 1;
            Some(state)
        } else {
            None
        }
    }
    /// Whether every recorded frame has been replayed.
    pub fn finished(&self) -> bool {
        self.cursor >= self.frames.len()
    }
}

// ---------------------------------------------------------------------------
// Device drivers (hot-swappable)
// ---------------------------------------------------------------------------

/// Settings read by the device drivers through [`DriverContext`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MouseSettings {
    /// Multiplier applied to mouse movement.
    pub sensitivity: f32,
    /// Negate horizontal movement.
    pub invert_x: bool,
    /// Negate vertical movement.
    pub invert_y: bool,
    /// Extra sensitivity per unit of mouse speed (pixels/frame). 0 = linear.
    pub acceleration: f32,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self { sensitivity: 1.0, invert_x: false, invert_y: false, acceleration: 0.0 }
    }
}

/// Default mouse driver: applies sensitivity, inversion and speed-based acceleration to the frame delta.
pub struct DefaultMouseDriver;

impl Driver<MouseState> for DefaultMouseDriver {
    fn name(&self) -> &'static str {
        "default-mouse"
    }
    fn update(&self, ctx: &DriverContext, mouse: &mut MouseState, _dt: Duration) {
        let s = ctx.read::<MouseSettings>().copied().unwrap_or_default();
        let speed = mouse.delta.length();
        let gain = s.sensitivity * (1.0 + s.acceleration * speed);
        let mut d = mouse.delta * gain;
        if s.invert_x {
            d.x = -d.x;
        }
        if s.invert_y {
            d.y = -d.y;
        }
        mouse.delta = d;
    }
}

/// Gamepad shaping parameters read through [`DriverContext`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GamepadSettings {
    /// Radial deadzone for sticks, in [0, 1).
    pub deadzone: f32,
    /// Response curve exponent: 1 = linear, >1 = finer control near centre.
    pub curve: f32,
}

impl Default for GamepadSettings {
    fn default() -> Self {
        Self { deadzone: 0.1, curve: 1.0 }
    }
}

/// Default gamepad driver: radial deadzone with rescaling, then a power response curve on each stick.
pub struct DefaultGamepadDriver;

impl DefaultGamepadDriver {
    /// Apply the deadzone and response curve to a stick position.
    pub fn shape_stick(x: f32, y: f32, settings: GamepadSettings) -> (f32, f32) {
        let mag = (x * x + y * y).sqrt();
        if mag <= settings.deadzone || mag == 0.0 {
            return (0.0, 0.0);
        }
        let scaled = ((mag - settings.deadzone) / (1.0 - settings.deadzone)).clamp(0.0, 1.0);
        let shaped = scaled.powf(settings.curve.max(0.01));
        let k = shaped / mag;
        ((x * k).clamp(-1.0, 1.0), (y * k).clamp(-1.0, 1.0))
    }
}

impl Driver<GamepadState> for DefaultGamepadDriver {
    fn name(&self) -> &'static str {
        "default-gamepad"
    }
    fn update(&self, ctx: &DriverContext, pad: &mut GamepadState, _dt: Duration) {
        let s = ctx.read::<GamepadSettings>().copied().unwrap_or_default();
        for (xi, yi) in [(axis::LEFT_X, axis::LEFT_Y), (axis::RIGHT_X, axis::RIGHT_Y)] {
            let (x, y) = Self::shape_stick(pad.axes[xi], pad.axes[yi], s);
            pad.axes[xi] = x;
            pad.axes[yi] = y;
        }
    }
}

/// Default keyboard driver: pass-through. Exists so keyboard handling can be swapped (e.g. for
/// key-repeat suppression or layout remapping) with the same registry as the other devices.
pub struct DefaultKeyboardDriver;

impl Driver<KeyboardState> for DefaultKeyboardDriver {
    fn name(&self) -> &'static str {
        "default-keyboard"
    }
    fn update(&self, _ctx: &DriverContext, _kb: &mut KeyboardState, _dt: Duration) {}
}

/// Per-device sensitivities keyed by device, handy when building a [`DriverContext`].
pub type DeviceSettings = HashMap<&'static str, f32>;

impl GamepadSet {
    /// Mutable access to every connected pad, in id order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut GamepadState> {
        self.pads.values_mut()
    }
}

/// Run the registered device drivers over the current state: mouse, keyboard and every gamepad.
pub fn input_device_system(
    registry: &tpt_nova_games_drivers::DriverRegistry,
    ctx: &DriverContext,
    state: &mut InputState,
    dt: Duration,
) {
    registry.run(ctx, &mut state.mouse, dt);
    registry.run(ctx, &mut state.keyboard, dt);
    for pad in state.gamepads.iter_mut() {
        registry.run(ctx, pad, dt);
        decay_rumble(pad, dt);
    }
}

/// Apply this frame's platform events. Backends call this once per poll.
pub fn input_poll_system(state: &mut InputState, events: impl IntoIterator<Item = InputEvent>) {
    for event in events {
        state.apply(event);
    }
}

/// Installs the default device drivers: mouse, gamepad and keyboard.
pub struct InputPlugin;

impl tpt_nova_games_drivers::Plugin for InputPlugin {
    fn name(&self) -> &'static str {
        "input"
    }
    fn build(
        &self,
        registry: &mut tpt_nova_games_drivers::DriverRegistry,
    ) -> Result<(), tpt_nova_games_drivers::DriverError> {
        registry.register::<MouseState>(DefaultMouseDriver)?;
        registry.register::<GamepadState>(DefaultGamepadDriver)?;
        registry.register::<KeyboardState>(DefaultKeyboardDriver)
    }
}

/// Recognises taps: a touch that lifts quickly and without drifting far from where it started.
#[derive(Clone, Debug)]
pub struct TapDetector {
    starts: BTreeMap<u64, (Vec2, Duration)>,
    /// Maximum drift from the start point, in the same units as touch positions.
    pub max_move: f32,
    /// Maximum press duration.
    pub max_time: Duration,
}

impl TapDetector {
    /// A detector for taps that stay within `max_move` of the start and last no longer than `max_time`.
    pub fn new(max_move: f32, max_time: Duration) -> Self {
        Self { starts: BTreeMap::new(), max_move, max_time }
    }

    /// Record the start of touch `id`.
    pub fn touch_down(&mut self, id: u64, position: Vec2, now: Duration) {
        self.starts.insert(id, (position, now));
    }

    /// Returns the lift position if this touch counts as a tap.
    pub fn touch_up(&mut self, id: u64, position: Vec2, now: Duration) -> Option<Vec2> {
        let (start, began) = self.starts.remove(&id)?;
        let quick = now.saturating_sub(began) <= self.max_time;
        let steady = (position - start).length() <= self.max_move;
        (quick && steady).then_some(position)
    }
}

/// Rumble motors lose this much strength per second unless the game refreshes them.
pub const RUMBLE_DECAY_PER_SECOND: f32 = 2.0;

/// Fade both rumble motors toward zero. Games set rumble each frame they want it, so it stops by itself.
pub fn decay_rumble(pad: &mut GamepadState, dt: Duration) {
    let fade = RUMBLE_DECAY_PER_SECOND * dt.as_secs_f32();
    for motor in pad.rumble.iter_mut() {
        *motor = (*motor - fade).max(0.0);
    }
}

/// Tracks each touch's last position and reports how far it moved since the previous sample.
#[derive(Clone, Debug, Default)]
pub struct DragTracker {
    last: BTreeMap<u64, Vec2>,
}

impl DragTracker {
    /// Record the start of touch `id` at `position`.
    pub fn touch_down(&mut self, id: u64, position: Vec2) {
        self.last.insert(id, position);
    }

    /// Movement since the last sample, or `None` if this touch was never started.
    pub fn touch_move(&mut self, id: u64, position: Vec2) -> Option<Vec2> {
        let prev = self.last.insert(id, position)?;
        Some(position - prev)
    }

    /// Forget touch `id` when it lifts.
    pub fn touch_up(&mut self, id: u64) {
        self.last.remove(&id);
    }
}

/// Recent input states, keyed by tick, so a late input can be corrected and the affected ticks re-simulated.
#[derive(Clone, Debug)]
pub struct InputHistory {
    capacity: usize,
    frames: VecDeque<(u64, InputState)>,
}

impl InputHistory {
    /// A history that keeps the most recent `capacity` ticks.
    pub fn new(capacity: usize) -> Self {
        Self { capacity: capacity.max(1), frames: VecDeque::new() }
    }

    /// Store the input state for `tick`, dropping the oldest tick when full.
    pub fn record(&mut self, tick: u64, state: InputState) {
        self.frames.push_back((tick, state));
        while self.frames.len() > self.capacity {
            self.frames.pop_front();
        }
    }

    /// The input state recorded for `tick`, if it is still in the history.
    pub fn at(&self, tick: u64) -> Option<&InputState> {
        self.frames.iter().find(|(t, _)| *t == tick).map(|(_, s)| s)
    }

    /// Overwrite the input recorded for `tick` (a late or corrected input). Returns every tick from
    /// `tick` to the newest recorded one, which must be re-simulated. `None` if `tick` has already left the history.
    pub fn correct(&mut self, tick: u64, state: InputState) -> Option<Vec<u64>> {
        let slot = self.frames.iter_mut().find(|(t, _)| *t == tick)?;
        slot.1 = state;
        Some(self.frames.iter().map(|(t, _)| *t).filter(|t| *t >= tick).collect())
    }
}

#[cfg(feature = "gilrs")]
pub mod gilrs_backend;

#[cfg(test)]
mod rollback_tests {
    use super::*;

    #[test]
    fn rumble_fades_without_refresh() {
        let mut pad = GamepadState::new(0);
        pad.rumble = [1.0, 0.25];
        decay_rumble(&mut pad, Duration::from_millis(250));
        assert!((pad.rumble[0] - 0.5).abs() < 1e-5);
        assert_eq!(pad.rumble[1], 0.0);
    }

    #[test]
    fn drag_reports_deltas_and_ignores_unknown_touches() {
        let mut drag = DragTracker::default();
        drag.touch_down(1, Vec2::new(0.0, 0.0));
        assert_eq!(drag.touch_move(1, Vec2::new(3.0, -1.0)), Some(Vec2::new(3.0, -1.0)));
        assert_eq!(drag.touch_move(1, Vec2::new(4.0, -1.0)), Some(Vec2::new(1.0, 0.0)));
        drag.touch_up(1);
        assert_eq!(drag.touch_move(1, Vec2::ZERO), None);
    }

    #[test]
    fn late_input_correction_lists_ticks_to_resimulate() {
        let mut h = InputHistory::new(4);
        for t in 0..5u64 {
            h.record(t, InputState::default());
        }
        // Capacity 4: tick 0 has been dropped.
        assert!(h.at(0).is_none());
        let mut corrected = InputState::default();
        corrected.apply(InputEvent::KeyDown(KeyCode::Space));
        assert_eq!(h.correct(2, corrected).unwrap(), vec![2, 3, 4]);
        assert!(h.at(2).unwrap().keyboard.keys.contains(&KeyCode::Space));
        assert!(h.correct(0, InputState::default()).is_none(), "too old to correct");
    }
}

#[cfg(test)]
mod gesture_tests {
    use super::*;

    #[test]
    fn quick_steady_touch_is_a_tap_and_a_drag_is_not() {
        let mut taps = TapDetector::new(10.0, Duration::from_millis(300));
        taps.touch_down(1, Vec2::new(100.0, 100.0), Duration::from_millis(0));
        assert_eq!(
            taps.touch_up(1, Vec2::new(102.0, 99.0), Duration::from_millis(120)),
            Some(Vec2::new(102.0, 99.0))
        );
        taps.touch_down(2, Vec2::new(0.0, 0.0), Duration::from_millis(0));
        assert_eq!(taps.touch_up(2, Vec2::new(50.0, 0.0), Duration::from_millis(100)), None, "moved too far");
        taps.touch_down(3, Vec2::new(0.0, 0.0), Duration::from_millis(0));
        assert_eq!(taps.touch_up(3, Vec2::new(0.0, 0.0), Duration::from_millis(900)), None, "held too long");
        assert_eq!(taps.touch_up(9, Vec2::ZERO, Duration::ZERO), None, "unknown touch");
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use tpt_nova_games_drivers::{DriverRegistry, Plugin};

    #[test]
    fn plugin_installs_device_drivers_and_system_runs_them() {
        let mut reg = DriverRegistry::new();
        InputPlugin.build(&mut reg).unwrap();
        assert!(reg.driver_name::<MouseState>().is_some());
        assert!(InputPlugin.build(&mut reg).is_err(), "second install is rejected");
        let mut ctx = DriverContext::new();
        ctx.insert(MouseSettings { sensitivity: 3.0, ..Default::default() });
        let mut s = InputState::default();
        input_poll_system(&mut s, [InputEvent::MouseMove(Vec2::new(1.0, 0.0))]);
        input_device_system(&reg, &ctx, &mut s, Duration::ZERO);
        assert_eq!(s.mouse.delta, Vec2::new(3.0, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_nova_games_drivers::DriverRegistry;

    #[test]
    fn edges_and_deltas_reset_each_frame() {
        let mut s = InputState::default();
        s.apply(InputEvent::KeyDown(KeyCode::Space));
        assert!(s.keyboard.just_pressed.contains(&KeyCode::Space));
        s.begin_frame();
        assert!(!s.keyboard.just_pressed.contains(&KeyCode::Space));
        assert!(s.keyboard.keys.contains(&KeyCode::Space));
    }

    #[test]
    fn mapping_parses_and_is_action_based() {
        let map = InputMap::parse("# comment\njump = Space, South\nfire = Mouse(Left), Char(f)\n").unwrap();
        let mut s = InputState::default();
        s.apply(InputEvent::GamepadButton { id: 0, button: GamepadButton::South, pressed: true });
        assert!(map.is_active("jump", &s));
        assert!(!map.is_active("fire", &s));
        assert_eq!(map.active_actions(&s).into_iter().collect::<Vec<_>>(), vec!["jump".to_string()]);
    }

    #[test]
    fn bad_mapping_reports_line_and_keeps_old_on_reload() {
        let mut map = InputMap::parse("jump = Space").unwrap();
        let err = map.reload("jump = Space\nbad = Nonsense???").unwrap_err();
        assert_eq!(err.line, 2);
        assert!(map.is_active("jump", &{
            let mut s = InputState::default();
            s.apply(InputEvent::KeyDown(KeyCode::Space));
            s
        }));
    }

    #[test]
    fn buffer_consume_fires_once_within_window() {
        let mut buf = InputBuffer::new(8);
        buf.push(10, ["jump".to_string()].into_iter().collect());
        assert!(buf.pressed_within("jump", 11, 3));
        assert!(buf.consume("jump", 11, 3));
        assert!(!buf.consume("jump", 11, 3));
        assert!(!buf.pressed_within("jump", 20, 3));
    }

    #[test]
    fn replay_reproduces_recorded_ticks() {
        let mut rec = InputRecorder::default();
        let mut s = InputState::default();
        for tick in 0..3u64 {
            s.begin_frame();
            if tick == 1 {
                s.apply(InputEvent::KeyDown(KeyCode::Left));
            }
            rec.record(tick, &s);
        }
        let mut player = rec.into_player();
        assert_eq!(player.next_for(0).unwrap().keyboard.keys.len(), 0);
        assert!(player.next_for(1).unwrap().keyboard.keys.contains(&KeyCode::Left));
        assert!(player.next_for(5).is_none());
        assert!(player.next_for(2).is_some());
        assert!(player.finished());
    }

    #[test]
    fn mouse_driver_is_hot_swappable_with_settings() {
        let mut reg = DriverRegistry::new();
        reg.register::<MouseState>(DefaultMouseDriver).unwrap();
        let mut ctx = DriverContext::new();
        ctx.insert(MouseSettings { sensitivity: 2.0, invert_y: true, ..Default::default() });
        let mut m = MouseState { delta: Vec2::new(1.0, 1.0), ..Default::default() };
        reg.run(&ctx, &mut m, Duration::ZERO);
        assert_eq!(m.delta, Vec2::new(2.0, -2.0));
    }

    #[test]
    fn gamepad_deadzone_zeroes_small_input_and_rescales_large() {
        let s = GamepadSettings { deadzone: 0.2, curve: 1.0 };
        assert_eq!(DefaultGamepadDriver::shape_stick(0.1, 0.0, s), (0.0, 0.0));
        let (x, _) = DefaultGamepadDriver::shape_stick(1.0, 0.0, s);
        assert!((x - 1.0).abs() < 1e-5);
    }

    #[test]
    fn multiple_gamepads_are_tracked_independently() {
        let mut s = InputState::default();
        s.apply(InputEvent::GamepadAxis { id: 1, axis: axis::LEFT_X, value: 0.5 });
        s.apply(InputEvent::GamepadAxis { id: 2, axis: axis::LEFT_X, value: -0.5 });
        assert_eq!(s.gamepads.get(1).unwrap().axes[0], 0.5);
        assert_eq!(s.gamepads.get(2).unwrap().axes[0], -0.5);
        assert!(s.set_rumble(2, 0.3, 2.0));
        assert_eq!(s.gamepads.get(2).unwrap().rumble, [0.3, 1.0]);
        assert!(!s.set_rumble(9, 1.0, 1.0));
    }

    #[test]
    fn touch_tracks_and_releases_points() {
        let mut s = InputState::default();
        s.apply(InputEvent::TouchStart { id: 5, position: Vec2::new(1.0, 1.0) });
        s.apply(InputEvent::TouchMove { id: 5, position: Vec2::new(2.0, 2.0) });
        assert_eq!(s.touches.touches.len(), 1);
        s.apply(InputEvent::TouchEnd { id: 5 });
        assert!(s.touches.touches.is_empty());
    }
}
