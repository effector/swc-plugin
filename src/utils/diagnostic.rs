use effector_plugin_core::Diagnostic;
use swc_core::{common::Span, plugin::errors::HANDLER};

pub(crate) fn emit(diagnostic: Diagnostic) {
    HANDLER.with(|handler| {
        handler
            .struct_err(diagnostic.message)
            .note(diagnostic.note)
            .emit()
    });
}

pub(crate) fn emit_at(span: Span, diagnostic: Diagnostic) {
    HANDLER.with(|handler| {
        handler
            .struct_span_err(span, diagnostic.message)
            .note(diagnostic.note)
            .emit()
    });
}
