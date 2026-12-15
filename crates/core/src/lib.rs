//! The parts of the Effector plugin that do not depend on a compiler's AST:
//! configuration, recognized imports and methods, where a unit config goes in
//! a call, and how stable IDs are derived. Each compiler front end builds and
//! rewrites its own AST from these decisions, so they stay identical across
//! front ends.

pub use self::{
    config::{Config, ForceScope, HotReplacement, HotReplacementMode},
    constants::EffectorMethod,
    diagnostic::Diagnostic,
    identity::{CallIdentity, Location, UnitConfig},
    imports::{is_factory_import, is_tracked_library},
    location::{Locator, Position},
    method::{ConfigArg, SidRewrite, Slot, hiding_spread, to_domain_method, to_method},
    path::relative_file,
};

pub mod hmr;

mod config;
mod constants;
mod diagnostic;
mod identity;
mod imports;
mod location;
mod method;
mod path;
mod sid;

/// Prefix of identifiers the plugin generates, so they cannot clash with user
/// code.
pub const UNIQUE_PREFIX: &str = "_effector$";
