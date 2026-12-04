# Changelog

All notable changes to `tpt-nova-games-ui` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `UiTree` and `UiElement` with stable, name-derived ids.
- Anchored and flow layout (`column`, `row`, `grid:N`), through `layout_tree` and `FlowLayoutDriver`.
- Element content: text, image, button, slider, checkbox and text input.
- Pointer hit testing, keyboard and gamepad focus traversal, and activation events.
- Slider nudging and focus-order uniqueness checks.
- Theming through `Theme` and `ThemeDriver`.
- Declarative text format with `UiTree::parse`, and hot reload with `UiTree::reload` that keeps focus.
- `DrawCmd` draw list, with `ui_render_system`, `ui_draw_system` and off-screen culling.
- `announce` and accessible labels for screen-reader output.
- `UiPlugin` for the default drivers.
