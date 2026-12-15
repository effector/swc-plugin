//! What the hot module replacement transform looks for and imports.

use crate::EffectorMethod;

/// Calls that create units, so a top-level expression containing one is
/// wrapped in a region.
pub const TRACKED_CALLS: [EffectorMethod; 15] = [
    EffectorMethod::Store,
    EffectorMethod::Event,
    EffectorMethod::Effect,
    EffectorMethod::Merge,
    EffectorMethod::Restore,
    EffectorMethod::Combine,
    EffectorMethod::Sample,
    EffectorMethod::Forward,
    EffectorMethod::Guard,
    EffectorMethod::Attach,
    EffectorMethod::Split,
    EffectorMethod::CreateApi,
    EffectorMethod::Perform,
    EffectorMethod::Gate,
    EffectorMethod::Factory,
];

/// Unit methods that create derived units or subscriptions.
pub const TRACKED_METHODS: [&str; 8] = [
    "map",
    "filter",
    "filterMap",
    "subscribe",
    "on",
    "watch",
    "reset",
    "prepend",
];

/// Helpers imported from `effector` by the transform.
#[derive(Debug, Eq, PartialEq, Copy, Clone, Hash)]
pub enum HmrTool {
    WithRegion,
    ClearNode,
    CreateNode,
}

impl HmrTool {
    const SPECIFIERS: [&'static str; 3] = ["withRegion", "clearNode", "createNode"];

    pub const LIST: [HmrTool; 3] =
        [HmrTool::WithRegion, HmrTool::ClearNode, HmrTool::CreateNode];

    pub fn as_str(&self) -> &'static str {
        Self::SPECIFIERS[*self as usize]
    }
}
