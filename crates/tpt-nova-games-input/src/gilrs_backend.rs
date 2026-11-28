//! Gamepad backend on [gilrs](https://crates.io/crates/gilrs), used under its MIT option.
//!
//! Enabled with the `gilrs` feature. It translates gilrs events into platform-neutral
//! [`InputEvent`]s, which [`crate::input_poll_system`] applies. The mapping functions take plain
//! integer ids, because gilrs' own `GamepadId` cannot be constructed outside gilrs.

use gilrs::{Axis, Button, EventType, Gilrs};

use crate::{axis, GamepadButton, InputEvent};

/// Map a gilrs button to a [`GamepadButton`]. Returns `None` for buttons the crate does not model.
pub fn map_button(button: Button) -> Option<GamepadButton> {
    Some(match button {
        Button::South => GamepadButton::South,
        Button::East => GamepadButton::East,
        Button::North => GamepadButton::North,
        Button::West => GamepadButton::West,
        Button::Start => GamepadButton::Start,
        Button::Select => GamepadButton::Select,
        Button::LeftTrigger => GamepadButton::LeftBumper,
        Button::RightTrigger => GamepadButton::RightBumper,
        Button::DPadUp => GamepadButton::DPadUp,
        Button::DPadDown => GamepadButton::DPadDown,
        Button::DPadLeft => GamepadButton::DPadLeft,
        Button::DPadRight => GamepadButton::DPadRight,
        _ => return None,
    })
}

/// Map a gilrs stick axis to an index in [`axis`]. Returns `None` for axes the crate does not model.
pub fn map_axis(a: Axis) -> Option<usize> {
    Some(match a {
        Axis::LeftStickX => axis::LEFT_X,
        Axis::LeftStickY => axis::LEFT_Y,
        Axis::RightStickX => axis::RIGHT_X,
        Axis::RightStickY => axis::RIGHT_Y,
        _ => return None,
    })
}

fn button_event(id: u32, button: Button, pressed: bool) -> Option<InputEvent> {
    map_button(button).map(|button| InputEvent::GamepadButton { id, button, pressed })
}

fn axis_event(id: u32, a: Axis, value: f32) -> Option<InputEvent> {
    map_axis(a).map(|axis| InputEvent::GamepadAxis { id, axis, value })
}

/// Translate one gilrs event for the pad `id` into zero or more crate events.
pub fn translate(id: u32, event: EventType) -> Vec<InputEvent> {
    match event {
        EventType::ButtonPressed(b, _) => button_event(id, b, true).into_iter().collect(),
        EventType::ButtonReleased(b, _) => button_event(id, b, false).into_iter().collect(),
        EventType::ButtonChanged(Button::LeftTrigger2, v, _) => {
            vec![InputEvent::GamepadTrigger { id, index: 0, value: v }]
        }
        EventType::ButtonChanged(Button::RightTrigger2, v, _) => {
            vec![InputEvent::GamepadTrigger { id, index: 1, value: v }]
        }
        EventType::AxisChanged(a, v, _) => axis_event(id, a, v).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// A live gilrs context. Call [`GilrsBackend::poll`] once per frame.
pub struct GilrsBackend {
    gilrs: Gilrs,
}

impl GilrsBackend {
    /// Open the platform gamepad service. Fails if the OS service is unavailable.
    pub fn new() -> Result<Self, Box<gilrs::Error>> {
        Ok(Self { gilrs: Gilrs::new().map_err(Box::new)? })
    }

    /// Drain every pending gamepad event as crate events.
    pub fn poll(&mut self) -> Vec<InputEvent> {
        let mut out = Vec::new();
        while let Some(ev) = self.gilrs.next_event() {
            let id = usize::from(ev.id) as u32;
            out.extend(translate(id, ev.event));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_map_and_unknown_buttons_are_dropped() {
        assert_eq!(map_button(Button::South), Some(GamepadButton::South));
        assert_eq!(map_button(Button::LeftTrigger), Some(GamepadButton::LeftBumper));
        assert_eq!(map_button(Button::C), None);
    }

    #[test]
    fn sticks_map_to_axis_slots() {
        assert_eq!(map_axis(Axis::LeftStickX), Some(axis::LEFT_X));
        assert_eq!(map_axis(Axis::RightStickY), Some(axis::RIGHT_Y));
        assert_eq!(map_axis(Axis::DPadX), None);
    }

    #[test]
    fn button_and_axis_events_carry_the_pad_id() {
        assert_eq!(
            button_event(3, Button::Start, true),
            Some(InputEvent::GamepadButton { id: 3, button: GamepadButton::Start, pressed: true })
        );
        assert_eq!(
            axis_event(3, Axis::LeftStickX, 0.5),
            Some(InputEvent::GamepadAxis { id: 3, axis: axis::LEFT_X, value: 0.5 })
        );
    }
}
