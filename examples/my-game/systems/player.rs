//! Player input: turns held actions into this frame's move intent.

use tpt_nova_games::character::MoveInput;
use tpt_nova_games::drivers::DriverContext;
use tpt_nova_games::input::{InputMap, InputState, KeyCode};

/// Translate held actions into [`MoveInput`] in the driver context.
pub fn player_input_system(map: &InputMap, input: &InputState, ctx: &mut DriverContext) {
    let held = map.active_actions(input);
    let horizontal = match (held.contains("right"), held.contains("left")) {
        (true, false) => 1.0,
        (false, true) => -1.0,
        _ => 0.0,
    };
    ctx.insert(MoveInput {
        horizontal,
        vertical: 0.0,
        jump_pressed: input.keyboard.just_pressed.contains(&KeyCode::Space),
    });
}
