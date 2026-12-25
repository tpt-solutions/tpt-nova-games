//! # tpt-nova-games
//!
//! Game domain extension for `tpt-nova`. A library of game-specific components, systems and
//! hot-swappable drivers. It is not an engine: rendering, physics and asset import live elsewhere.
//!
//! Each subsystem is its own `tpt-nova-games-*` crate and is re-exported here as a module.
//! Import the [`prelude`] for the common types.
//!
//! ```no_run
//! use tpt_nova_games::prelude::*;
//!
//! let mut game_loop = GameLoop::new(LoopMode::Fixed { timestep: std::time::Duration::from_secs_f64(1.0 / 60.0) });
//! let report = game_loop.advance(std::time::Duration::from_millis(16));
//! assert!(report.fixed_steps <= 1);
//! ```

// The README's code samples run as doctests, so they cannot drift from the API.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

pub use tpt_nova_games_animation as animation;
pub use tpt_nova_games_audio as audio;
pub use tpt_nova_games_camera as camera;
pub use tpt_nova_games_character as character;
pub use tpt_nova_games_drivers as drivers;
pub use tpt_nova_games_input as input;
pub use tpt_nova_games_loop as game_loop;
pub use tpt_nova_games_math as math;
pub use tpt_nova_games_multiplayer as multiplayer;
pub use tpt_nova_games_ui as ui;

/// Bridge to tpt-nova's ECS, enabled with the `nova` feature.
#[cfg(feature = "nova")]
pub mod nova;

/// Keyboard and mouse bridge from tpt-nova-input, enabled with the `nova-input` feature.
#[cfg(feature = "nova-input")]
pub mod nova_input;

/// Compositing UI onto rendered frames, enabled with the `render` feature.
#[cfg(feature = "render")]
pub mod render_ui;

/// Vectis importers for the asset pipeline, enabled with the `vectis` feature.
#[cfg(feature = "vectis")]
pub mod vectis;

/// Common imports for game code.
pub mod prelude {
    pub use crate::animation::AnimationPlugin;
    pub use crate::animation::{AnimationClip, AnimationController, BlendMode, Skeleton};
    pub use crate::audio::AudioPlugin;
    pub use crate::audio::{AudioClip, AudioListener, AudioSource};
    pub use crate::camera::CameraPlugin;
    pub use crate::camera::{Camera, CameraController, CameraMode, Projection, ScreenShake};
    pub use crate::character::CharacterPlugin;
    pub use crate::character::{CharacterController, CharacterShape, Damage, Health, Inventory, MoveInput};
    pub use crate::drivers::Plugin;
    pub use crate::drivers::{Driver, DriverContext, DriverRegistry};
    pub use crate::game_loop::LoopPlugin;
    pub use crate::game_loop::{FrameReport, GameLoop, LoopMode, Time};
    pub use crate::input::InputPlugin;
    pub use crate::input::{InputEvent, InputMap, InputState, KeyCode};
    pub use crate::math::{Color, Quat, Transform, Vec2, Vec3};
    pub use crate::multiplayer::MultiplayerPlugin;
    pub use crate::multiplayer::{NetworkEntity, NetworkState, ReplicationMode};
    pub use crate::ui::UiPlugin;
    pub use crate::ui::{UiElement, UiTree};
    pub use crate::App;
}

/// Game application host. Installs plugins and tracks which ones are installed.
#[derive(Default)]
pub struct App {
    registry: drivers::DriverRegistry,
    plugins: Vec<&'static str>,
}

impl App {
    pub fn new() -> Self {
        Self::default()
    }

    /// Install a plugin, registering its default drivers. Fails if one of them is already registered.
    pub fn add_plugin(&mut self, plugin: impl drivers::Plugin) -> Result<&mut Self, drivers::DriverError> {
        plugin.build(&mut self.registry)?;
        self.plugins.push(plugin.name());
        Ok(self)
    }

    pub fn registry(&self) -> &drivers::DriverRegistry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut drivers::DriverRegistry {
        &mut self.registry
    }

    /// Names of the installed plugins, in install order.
    pub fn plugins(&self) -> &[&'static str] {
        &self.plugins
    }
}

#[cfg(test)]
mod tests {
    use super::prelude::*;

    #[test]
    fn app_installs_every_plugin_once() {
        let mut app = App::new();
        app.add_plugin(LoopPlugin)
            .unwrap()
            .add_plugin(InputPlugin)
            .unwrap()
            .add_plugin(CameraPlugin)
            .unwrap()
            .add_plugin(CharacterPlugin)
            .unwrap()
            .add_plugin(AudioPlugin)
            .unwrap()
            .add_plugin(AnimationPlugin)
            .unwrap()
            .add_plugin(UiPlugin)
            .unwrap()
            .add_plugin(MultiplayerPlugin)
            .unwrap();
        assert_eq!(app.plugins().len(), 8);
        assert!(app.add_plugin(CameraPlugin).is_err());
    }
}
