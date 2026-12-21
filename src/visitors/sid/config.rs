use swc_core::{
    common::util::take::Take,
    ecma::ast::{CallExpr, Expr},
    plugin::errors::HANDLER,
};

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
        let spread = self.args.iter().take(at + 1).find_map(|arg| arg.spread);

        if let Some(spread) = spread {
            HANDLER.with(|handler| {
                handler
                    .struct_span_err(
                        spread,
                        "effector: cannot derive a Stable ID as a spread argument hides \
                         the config",
                    )
                    .note("list the arguments explicitly instead of spreading them")
                    .emit()
            });

            return UserConfig::Hidden;
        }

        match self.args.get_mut(at) {
            Some(arg) => UserConfig::Present(arg.expr.take()),
            None => UserConfig::Absent,
        }
    }
}
