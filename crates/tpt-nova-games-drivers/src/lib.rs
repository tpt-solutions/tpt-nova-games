//! Hot-swappable driver shim for `tpt-nova-games`.
//!
//! A [`Driver`] supplies the behaviour for one component type. The [`DriverRegistry`] holds at
//! most one driver per component type and can swap it at runtime. Systems call
//! [`DriverRegistry::run_or`] so they fall back to built-in logic when no driver is registered.
//!
//! This is a local stand-in for `tpt-nova-drivers` (the locked decision in TODO.md). Its surface
//! matches the spec's `register_driver` / `swap_driver` so it can be replaced later.

#![warn(missing_docs)]

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

/// Behaviour for component type `C`.
pub trait Driver<C: 'static>: Send + Sync {
    /// Human-readable name, used in errors and diagnostics.
    fn name(&self) -> &'static str;
    /// Mutate `component` for one update step of length `dt`.
    fn update(&self, ctx: &DriverContext, component: &mut C, dt: Duration);
}

/// Read-only shared resources made available to drivers (settings, input snapshots, gravity...).
#[derive(Default)]
pub struct DriverContext {
    resources: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
}

impl DriverContext {
    /// An empty registry with no resources.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace a resource of type `T`.
    pub fn insert<T: Send + Sync + 'static>(&mut self, value: T) {
        self.resources.insert(TypeId::of::<T>(), Box::new(value));
    }

    /// Borrow the resource of type `T`, if one was inserted.
    pub fn read<T: 'static>(&self) -> Option<&T> {
        self.resources.get(&TypeId::of::<T>())?.downcast_ref::<T>()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Errors from registering or swapping drivers.
pub enum DriverError {
    /// A driver is already registered for this component; use `swap` to replace it.
    AlreadyRegistered(&'static str),
    /// No driver is registered for this component; use `register` first.
    NotRegistered,
}

impl fmt::Display for DriverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRegistered(name) => {
                write!(f, "a driver ({name}) is already registered for this component")
            }
            Self::NotRegistered => write!(f, "no driver is registered for this component"),
        }
    }
}

impl std::error::Error for DriverError {}

type Slot = Box<dyn Any + Send + Sync>;

/// One driver per component type, swappable at runtime.
#[derive(Default)]
pub struct DriverRegistry {
    slots: HashMap<TypeId, (&'static str, Slot)>,
}

impl DriverRegistry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register the first driver for `C`. Fails if one is already present (use [`Self::swap`]).
    pub fn register<C: 'static>(&mut self, driver: impl Driver<C> + 'static) -> Result<(), DriverError> {
        let key = TypeId::of::<C>();
        if let Some((name, _)) = self.slots.get(&key) {
            return Err(DriverError::AlreadyRegistered(name));
        }
        self.insert_slot::<C>(driver);
        Ok(())
    }

    /// Replace the driver for `C`, returning the name of the one it replaced.
    pub fn swap<C: 'static>(
        &mut self,
        driver: impl Driver<C> + 'static,
    ) -> Result<&'static str, DriverError> {
        let key = TypeId::of::<C>();
        let old = self.slots.get(&key).map(|(name, _)| *name).ok_or(DriverError::NotRegistered)?;
        self.insert_slot::<C>(driver);
        Ok(old)
    }

    /// Remove the driver for `C`, if any.
    pub fn unregister<C: 'static>(&mut self) -> Option<&'static str> {
        self.slots.remove(&TypeId::of::<C>()).map(|(name, _)| name)
    }

    /// Name of the driver registered for `C`, if any.
    pub fn driver_name<C: 'static>(&self) -> Option<&'static str> {
        self.slots.get(&TypeId::of::<C>()).map(|(name, _)| *name)
    }

    fn insert_slot<C: 'static>(&mut self, driver: impl Driver<C> + 'static) {
        let boxed: Box<dyn Driver<C>> = Box::new(driver);
        let name = boxed.name();
        self.slots.insert(TypeId::of::<C>(), (name, Box::new(boxed)));
    }

    /// Run the registered driver for `C`. Returns `false` if none is registered.
    pub fn run<C: 'static>(&self, ctx: &DriverContext, component: &mut C, dt: Duration) -> bool {
        match self.slots.get(&TypeId::of::<C>()).and_then(|(_, s)| s.downcast_ref::<Box<dyn Driver<C>>>()) {
            Some(driver) => {
                driver.update(ctx, component, dt);
                true
            }
            None => false,
        }
    }

    /// Run the registered driver if present, otherwise call `fallback` (the built-in behaviour).
    pub fn run_or<C: 'static>(
        &self,
        ctx: &DriverContext,
        component: &mut C,
        dt: Duration,
        fallback: impl FnOnce(&mut C, Duration),
    ) {
        if !self.run(ctx, component, dt) {
            fallback(component, dt);
        }
    }
}

/// A unit of game functionality. Installing it registers its default drivers.
pub trait Plugin {
    /// Short name, used in diagnostics.
    fn name(&self) -> &'static str;
    /// Register default drivers into `registry`. Fails if one of them is already registered.
    fn build(&self, registry: &mut DriverRegistry) -> Result<(), DriverError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Counter(i32);
    struct Add(i32);
    struct Mul(i32);

    impl Driver<Counter> for Add {
        fn name(&self) -> &'static str {
            "add"
        }
        fn update(&self, _: &DriverContext, c: &mut Counter, _: Duration) {
            c.0 += self.0;
        }
    }
    impl Driver<Counter> for Mul {
        fn name(&self) -> &'static str {
            "mul"
        }
        fn update(&self, _: &DriverContext, c: &mut Counter, _: Duration) {
            c.0 *= self.0;
        }
    }

    #[test]
    fn register_then_swap_changes_behaviour() {
        let mut reg = DriverRegistry::new();
        let ctx = DriverContext::new();
        let mut c = Counter(1);
        reg.register::<Counter>(Add(2)).unwrap();
        reg.run(&ctx, &mut c, Duration::ZERO);
        assert_eq!(c.0, 3);
        assert_eq!(reg.swap::<Counter>(Mul(10)).unwrap(), "add");
        reg.run(&ctx, &mut c, Duration::ZERO);
        assert_eq!(c.0, 30);
    }

    #[test]
    fn double_register_is_rejected_and_swap_needs_existing() {
        let mut reg = DriverRegistry::new();
        assert_eq!(reg.swap::<Counter>(Add(1)), Err(DriverError::NotRegistered));
        reg.register::<Counter>(Add(1)).unwrap();
        assert_eq!(reg.register::<Counter>(Mul(2)), Err(DriverError::AlreadyRegistered("add")));
    }

    #[test]
    fn run_or_falls_back_when_unregistered() {
        let reg = DriverRegistry::new();
        let mut c = Counter(5);
        reg.run_or(&DriverContext::new(), &mut c, Duration::ZERO, |c, _| c.0 = -1);
        assert_eq!(c.0, -1);
    }

    #[test]
    fn context_resources_round_trip() {
        let mut ctx = DriverContext::new();
        ctx.insert(7u32);
        assert_eq!(ctx.read::<u32>(), Some(&7));
        assert_eq!(ctx.read::<i64>(), None);
    }
}
