//! Bridge from tpt-nova-input's keyboard and mouse state to this crate's [`crate::input::InputState`].
//! Enabled with the `nova-input` feature.
//!
//! tpt-nova-input reads tpt-window events. This copies its per-frame state into the input layer used by
//! action maps, input buffers and the device drivers, so a game can read one input model whichever window
//! backend feeds it. Keys with no counterpart in this crate's [`crate::input::KeyCode`] are dropped.

use crate::input::{InputState, KeyCode, MouseButton};
use crate::math::Vec2;
use tpt_nova_input::{InputState as NovaInput, KeyCode as NovaKey, MouseButton as NovaButton};

/// The game key for an engine key, if this crate models it.
pub fn map_key(key: NovaKey) -> Option<KeyCode> {
    Some(match key {
        NovaKey::ArrowLeft => KeyCode::Left,
        NovaKey::ArrowRight => KeyCode::Right,
        NovaKey::ArrowUp => KeyCode::Up,
        NovaKey::ArrowDown => KeyCode::Down,
        NovaKey::Space => KeyCode::Space,
        NovaKey::Enter => KeyCode::Enter,
        NovaKey::Escape => KeyCode::Escape,
        NovaKey::Tab => KeyCode::Tab,
        NovaKey::Backspace => KeyCode::Backspace,
        NovaKey::ShiftLeft | NovaKey::ShiftRight => KeyCode::Shift,
        NovaKey::ControlLeft | NovaKey::ControlRight => KeyCode::Control,
        NovaKey::AltLeft | NovaKey::AltRight => KeyCode::Alt,
        other => return map_character(other),
    })
}

/// Letters map to lowercase `Char`, digits to `Char` of the digit.
fn map_character(key: NovaKey) -> Option<KeyCode> {
    let c = match key {
        NovaKey::A => 'a',
        NovaKey::B => 'b',
        NovaKey::C => 'c',
        NovaKey::D => 'd',
        NovaKey::E => 'e',
        NovaKey::F => 'f',
        NovaKey::G => 'g',
        NovaKey::H => 'h',
        NovaKey::I => 'i',
        NovaKey::J => 'j',
        NovaKey::K => 'k',
        NovaKey::L => 'l',
        NovaKey::M => 'm',
        NovaKey::N => 'n',
        NovaKey::O => 'o',
        NovaKey::P => 'p',
        NovaKey::Q => 'q',
        NovaKey::R => 'r',
        NovaKey::S => 's',
        NovaKey::T => 't',
        NovaKey::U => 'u',
        NovaKey::V => 'v',
        NovaKey::W => 'w',
        NovaKey::X => 'x',
        NovaKey::Y => 'y',
        NovaKey::Z => 'z',
        NovaKey::Digit0 => '0',
        NovaKey::Digit1 => '1',
        NovaKey::Digit2 => '2',
        NovaKey::Digit3 => '3',
        NovaKey::Digit4 => '4',
        NovaKey::Digit5 => '5',
        NovaKey::Digit6 => '6',
        NovaKey::Digit7 => '7',
        NovaKey::Digit8 => '8',
        NovaKey::Digit9 => '9',
        _ => return None,
    };
    Some(KeyCode::Char(c))
}

fn map_button(button: NovaButton) -> MouseButton {
    match button {
        NovaButton::Left => MouseButton::Left,
        NovaButton::Right => MouseButton::Right,
        NovaButton::Middle => MouseButton::Middle,
        NovaButton::Back => MouseButton::Other(4),
        NovaButton::Forward => MouseButton::Other(5),
        NovaButton::Other(n) => MouseButton::Other(n.min(u16::from(u8::MAX)) as u8),
    }
}

/// Copy the engine's input state into this crate's input state.
pub fn from_nova_input(nova: &NovaInput) -> InputState {
    let mut state = InputState::default();
    state.keyboard.keys = nova.keys.iter().filter_map(|k| map_key(*k)).collect();
    state.keyboard.just_pressed = nova.pressed_this_frame.iter().filter_map(|k| map_key(*k)).collect();
    state.mouse.position = Vec2::new(nova.mouse_pos.0, nova.mouse_pos.1);
    state.mouse.delta = Vec2::new(nova.mouse_delta.0, nova.mouse_delta.1);
    state.mouse.buttons = nova.buttons.iter().map(|b| map_button(*b)).collect();
    state.mouse.scroll = Vec2::new(0.0, nova.scroll);
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::InputMap;

    #[test]
    fn arrows_modifiers_letters_and_digits_map() {
        assert_eq!(map_key(NovaKey::ArrowLeft), Some(KeyCode::Left));
        assert_eq!(map_key(NovaKey::ShiftRight), Some(KeyCode::Shift));
        assert_eq!(map_key(NovaKey::W), Some(KeyCode::Char('w')));
        assert_eq!(map_key(NovaKey::Digit7), Some(KeyCode::Char('7')));
        assert_eq!(map_key(NovaKey::F5), None, "function keys are not modelled");
    }

    #[test]
    fn engine_state_drives_this_crates_action_map() {
        let mut nova = NovaInput::default();
        nova.keys.insert(NovaKey::ArrowRight);
        nova.pressed_this_frame.insert(NovaKey::Space);
        nova.keys.insert(NovaKey::Space);
        nova.mouse_pos = (120.0, 40.0);
        nova.buttons.insert(NovaButton::Back);

        let state = from_nova_input(&nova);
        assert_eq!(state.mouse.position, Vec2::new(120.0, 40.0));
        assert!(state.mouse.buttons.contains(&MouseButton::Other(4)));
        assert!(state.keyboard.just_pressed.contains(&KeyCode::Space));

        let map = InputMap::parse("right = Right\njump = Space\n").unwrap();
        let active = map.active_actions(&state);
        assert!(active.contains("right") && active.contains("jump"));
    }
}
