# tpt-nova-games-ui

Retained-mode UI for games: an element tree with anchored and flow layout, pointer and keyboard focus
interaction, theming, a declarative text format that can be hot-reloaded, and a render-ready draw list.

The crate has no GPU code. `ui_render_system` and `ui_draw_system` emit `DrawCmd` values, and whatever
renderer the game uses draws them. Accessibility labels are exposed so that a screen-reader backend can
announce focus changes.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

## What it provides

| Area | Items |
|---|---|
| Tree | `UiTree` (`push`, `get`, `get_mut`, `children`), `UiElement`, `UiCanvas`, `UiLayer` |
| Geometry | `Rect` (with `contains`), `EdgeInsets`, `Border`, `Vec2` from the math crate |
| Layout | `Anchor` (`Fill`, `TopLeft`, `TopCenter`, `TopRight`, `Center`, `BottomLeft`, `BottomCenter`, `BottomRight`), `LayoutKind::{Column, Row, Grid}`, `layout_tree`, `ui_layout_system`, `FlowLayoutDriver` |
| Content | `UiContent::{None, Text, Image, Button, Slider, Checkbox, Input}` |
| Interaction | `UiInteraction` (focusable, enabled, activation event name), `hit_test`, `ui_interaction_system`, `UiEvent` and `UiEventKind` |
| Focus | `focus_next`, `focus_prev`, `activate_focused`, `nudge_slider`, `focus_order_is_unique` |
| Theming | `UiStyle`, `Theme`, `ThemeDriver`, `ui_theme_system` |
| Text format | `UiTree::parse` and `UiTree::reload` (hot reload keeps focus where it can), with `UiParseError` |
| Drawing | `DrawCmd`, `ui_render_system`, `ui_draw_system`, `DefaultCullDriver` |
| Accessibility | `announce` turns a `UiEvent` into a string, and `accessible_label` |
| Plugin | `UiPlugin` installs the default drivers |

## Installation

```toml
[dependencies]
tpt-nova-games-ui = { git = "https://github.com/tpt-solutions/tpt-nova-games" }
```

## Declarative layout

Each line describes one element. The line shape is `name parent [kind] key=value ...`. `parent` is `-`
for a root element. `kind` is one of `panel` (the default), `text`, `button`, `slider`, `checkbox`,
`input` or `image`.

```text
# A settings panel with a title and a button.
menu    -      anchor=center w=320 h=240 layout=column pad=12 bg=#202020
title   menu   text size=24 fg=#ffffff text=Settings
start   menu   button w=160 h=40 focus=true click=start_game text=Start
```

| Key | Meaning |
|---|---|
| `anchor` | Where a root element sits: `fill`, `top-left`, `top`, `top-right`, `center`, `bottom-left`, `bottom`, `bottom-right` |
| `w`, `h` | Requested size in pixels. `0` lets layout decide. |
| `layout` | Child arrangement: `column`, `row`, or `grid:N` |
| `grow` | Share of leftover space along the main axis |
| `pad` | Padding on every side |
| `bg`, `fg` | Background and text colour as `#rrggbb` |
| `size` | Text size |
| `focus` | Whether keyboard or gamepad focus can land on it |
| `enabled` | Disabled elements ignore input |
| `click` | Event name emitted on activation |
| `checked` | Initial state for a checkbox |
| `label` | Accessible name for screen readers |
| `text` | Text content. It must be the last key on the line, because it takes the rest of the line. |

Hot reload replaces the layout from new text. The focused element keeps focus if it still exists.

## Example

```rust
use tpt_nova_games_ui::{
    activate_focused, focus_next, layout_tree, ui_draw_system, UiTree,
};

let mut tree = UiTree::parse(&std::fs::read_to_string("menu.ui")?)?;
layout_tree(&mut tree);

// Move focus with the keyboard or gamepad.
focus_next(&mut tree);

// Press the focused element. The event names the element and its `click` action.
if let Some(event) = activate_focused(&tree) {
    // handle `event`
}

// Draw list for the renderer.
let commands = ui_draw_system(&registry, &ctx, &tree);
```

## Design notes

- **Stable ids.** An element's id is an FNV-1a hash of its name, so ids survive hot reloads.
- **Layout is a driver.** `ui_layout_system` runs a registered layout driver if one exists, otherwise
  the built-in `layout_tree`. Theming is opt-in: with no `ThemeDriver` registered, styles stay as authored.
- **No GPU.** The draw list is data. Games choose the renderer, and `DefaultCullDriver` removes
  off-screen commands.
- **Focus order is checked.** `focus_order_is_unique` lets tests catch duplicate focus targets.

## Dependencies

- [`tpt-nova-games-math`](../tpt-nova-games-math), for `Vec2` and `Color`.
- [`tpt-nova-games-drivers`](../tpt-nova-games-drivers), for layout, theme and cull drivers.

## Testing

```sh
cargo test -p tpt-nova-games-ui
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
