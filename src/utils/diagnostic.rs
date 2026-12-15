use effector_plugin_core::Diagnostic;
use swc_core::plugin::errors::HANDLER;

pub(crate) fn emit(diagnostic: Diagnostic) {
    HANDLER.with(|handler| {
        handler
            .struct_err(diagnostic.message)
            .note(diagnostic.note)
            .emit()
    });
}
