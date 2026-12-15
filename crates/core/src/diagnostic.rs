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
}
