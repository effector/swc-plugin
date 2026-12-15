/// An error the host reports for the file being compiled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: &'static str,
    pub note:    &'static str,
}

impl Diagnostic {
    pub const HMR_DETECTION: Self = Self {
        message: "effector: hmr detection is not supported by swc plugin",
        note:    "consider specifying the mode explicitly",
    };

    /// See <https://github.com/effector/swc-plugin/issues/39>.
    pub const MISSING_POSITION: Self = Self {
        message: "effector: cannot derive a Stable ID as this call has no source code \
                  position information",
        note:    "verify plugin usage and ordering, as an earlier transform may have \
                  erased source mapping data (commonly, React Compiler)",
    };
}
