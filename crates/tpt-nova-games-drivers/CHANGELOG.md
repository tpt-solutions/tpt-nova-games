# Changelog

All notable changes to `tpt-nova-games-drivers` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `Driver<C>` trait with `name` and `update`.
- `DriverContext` for typed, read-only shared resources.
- `DriverRegistry` with `register`, `swap` (returns the replaced driver's name), `unregister`,
  `driver_name`, `run` and `run_or` (run-or-fallback).
- `DriverError` for duplicate registration and operations on unregistered types.
- `Plugin` trait for installing a bundle of default drivers.
