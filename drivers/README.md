# drivers/

Driver definitions for Vectis to build and register, as named in `vectis-domain.toml`.

A driver is a `Driver<C>` implementation (see `tpt-nova-games-drivers`) that supplies behaviour
for one component type. Built-in drivers live in their owning crates, for example
`PlatformerDriver` in `tpt-nova-games-character`. Put game-specific drivers here so tooling can
discover them. Drivers are hot-swappable at runtime through `DriverRegistry::swap`.

See [docs/DRIVERS.md](../docs/DRIVERS.md) for the authoring guide.
