use effector_plugin_core::{Diagnostic, hiding_spread};
use swc_core::{
    common::util::take::Take,
    ecma::ast::{CallExpr, Expr},
};

use crate::utils::emit_at;

#[must_use = "config is taken out of the call and must be written back"]
pub(super) enum UserConfig {
    Present(Box<Expr>),
    Absent,
    Hidden,
}

pub(super) trait CallExprExt {
    fn take_config_arg_at(&mut self, at: usize) -> UserConfig;
}

impl CallExprExt for CallExpr {
    fn take_config_arg_at(&mut self, at: usize) -> UserConfig {
        let spreads = self.args.iter().map(|arg| arg.spread.is_some());

        if let Some(index) = hiding_spread(at, spreads) {
            emit_at(
                self.args[index].spread.unwrap_or(self.span),
                Diagnostic::SPREAD_HIDES_CONFIG,
            );

            return UserConfig::Hidden;
        }

        match self.args.get_mut(at) {
            Some(arg) => UserConfig::Present(arg.expr.take()),
            None => UserConfig::Absent,
        }
    }
}
