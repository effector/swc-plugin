//! The parts of the Effector plugin that do not depend on a compiler's AST:
//! configuration, recognized imports and methods, where a unit config goes in
//! a call, and how stable IDs are derived. Each compiler front end builds and
//! rewrites its own AST from these decisions, so they stay identical across
//! front ends.

pub use self::{
    config::{Config, ForceScope, HotReplacement, HotReplacementMode},
    diagnostic::Diagnostic,
};

mod config;
mod diagnostic;
