use effector_plugin_core::{Config, ConfigArg, EffectorMethod, SidRewrite, Slot};
use swc_core::{
    common::{DUMMY_SP, SourceMapper},
    ecma::{ast::*, atoms::Atom},
};

use super::{
    call_identity::{generate, identity},
    config::{CallExprExt, UserConfig},
};
use crate::utils::{SourceMapperExt, UObject};

pub(super) struct MethodTransformer<'a> {
    pub mapper: &'a dyn SourceMapper,
    pub config: &'a Config,
    pub name:   &'a Option<Atom>,

    pub method: EffectorMethod,
}

impl MethodTransformer<'_> {
    pub fn transform(&self, node: &mut CallExpr) {
        match self.method.sid_rewrite() {
            Some(SidRewrite::Config(arg)) => self.transform_config(node, arg),
            Some(SidRewrite::AndOrFirst) => self.transform_op_single(node),
            Some(SidRewrite::AndOrAll { named }) => self.transform_op_list(node, named),
            None => {}
        };
    }

    fn prepare_config(&self, node: &mut CallExpr, at: usize) -> Option<ExprOrSpread> {
        let loc = self.mapper.try_lookup_pos(node.span.lo)?;
        let config = generate(&identity(self.name, loc), self.config);

        let config = match node.take_config_arg_at(at) {
            UserConfig::Present(user) => UObject::insert_and(config, user),
            UserConfig::Absent => config,
            UserConfig::Hidden => return None,
        };

        Some(Expr::Object(config).into())
    }

    fn transform_config(&self, node: &mut CallExpr, arg: ConfigArg) {
        let Some(config) = self.prepare_config(node, arg.index) else { return };

        // A user config taken out above always gets `Slot::Replace`.
        match arg.slot(node.args.len()) {
            Some(Slot::Push) => node.args.push(config),
            Some(Slot::Replace(index)) => node.args[index] = config,
            None => { /* malformed call: skip */ }
        };
    }

    fn transform_op_single(&self, node: &mut CallExpr) {
        let Some(loc) = self.mapper.try_lookup_pos(node.span.lo) else { return };
        let UserConfig::Present(user) = node.take_config_arg_at(0) else { return };

        let config = generate(&identity(self.name, loc), self.config);
        let config = UObject::and_or(*user, config.into());

        node.args = vec![config.into()];
    }

    fn transform_op_list(&self, node: &mut CallExpr, named: bool) {
        let Some(loc) = self.mapper.try_lookup_pos(node.span.lo) else { return };

        let name = if named { self.name } else { &None };

        let config = generate(&identity(name, loc), self.config);

        let and = ArrayLit {
            span:  DUMMY_SP,
            elems: node.args.iter().map(|arg| Some(arg.clone())).collect(),
        };

        let and = Expr::Array(and);
        let config = UObject::and_or(and, config.into());

        node.args = vec![config.into()];
    }
}
