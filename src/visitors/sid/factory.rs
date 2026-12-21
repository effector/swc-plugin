use effector_plugin_core::Config;
use swc_core::{
    common::{DUMMY_SP, SourceMapper},
    ecma::{ast::*, atoms::Atom, utils::ExprFactory},
    quote,
};

use super::call_identity::{generate, identity};
use crate::utils::{SourceMapperExt, UObject};

pub(super) const WITH_FACTORY: &str = "factory";

pub(super) struct FactoryTransformer<'a> {
    pub mapper: &'a dyn SourceMapper,
    pub config: &'a Config,
    pub name:   &'a Option<Atom>,

    pub id: &'a Ident,
}

impl FactoryTransformer<'_> {
    fn method_expr(node: &CallExpr) -> Expr {
        node.callee
            .as_expr()
            .and_then(|expr| expr.as_ident())
            .map(|id| Str::from(id.sym.clone()))
            .map(Lit::Str)
            .map(Expr::from)
            .unwrap()
    }

    fn wrap(expr: Expr) -> Expr {
        quote!("() => $expr" as Expr, expr: Expr = expr)
    }

    pub fn transform(&self, node: &mut CallExpr) {
        let Some(loc) = self.mapper.try_lookup_pos(node.span.lo) else { return };

        let mut config = generate(&identity(self.name, loc), self.config);

        if self.config.add_names {
            config
                .props
                .push(UObject::prop("method", Self::method_expr(node)));
        };

        config
            .props
            .push(UObject::prop("fn", Self::wrap(node.clone().into())));

        let config: Box<Expr> = config.into();

        node.callee = self.id.clone().as_callee();
        node.args = vec![config.into()];
        node.span = DUMMY_SP;
    }
}
