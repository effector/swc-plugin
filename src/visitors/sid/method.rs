use std::ops::Deref;

use swc_core::{
    common::{DUMMY_SP, SourceMapper},
    ecma::{ast::*, atoms::Atom},
};

use super::call_identity::CallIdentity;
use crate::{
    Config,
    constants::EffectorMethod,
    utils::{SourceMapperExt, UObject},
};

pub(super) struct MethodTransformer<'a> {
    pub mapper: &'a dyn SourceMapper,
    pub config: &'a Config,
    pub name:   &'a Option<Atom>,

    pub method: EffectorMethod,
}

impl MethodTransformer<'_> {
    pub fn transform(&self, node: &mut CallExpr) {
        match self.method {
            EffectorMethod::Store | EffectorMethod::Merge => self.transform_store(node),

            EffectorMethod::Event | EffectorMethod::Effect | EffectorMethod::Domain => {
                self.transform_event(node)
            }

            EffectorMethod::Restore => self.transform_restore(node),

            EffectorMethod::Attach | EffectorMethod::Forward => {
                self.transform_op_single(node)
            }

            EffectorMethod::Combine
            | EffectorMethod::Sample
            | EffectorMethod::Guard
            | EffectorMethod::Split
            | EffectorMethod::CreateApi
            | EffectorMethod::Gate => self.transform_op_list(node),

            _ => {}
        };
    }

    /// The config for the argument at `at`, merged with the one there. `None`
    /// if that argument is a spread: the call is then left as it is, as a
    /// config in its place would drop the arguments the spread passes.
    fn prepare_config(&self, node: &CallExpr, at: usize) -> Option<ExprOrSpread> {
        let existing = match node.args.get(at) {
            Some(ExprOrSpread { spread: Some(_), .. }) => return None,
            Some(ExprOrSpread { expr, spread: None }) => Some(expr),
            None => None,
        };

        let loc = self.mapper.try_lookup_pos(node.span.lo)?;
        let mut config = CallIdentity::new(self.name, loc).generate(self.config);

        if let Some(expr) = existing {
            UObject::insert_and(&mut config, expr.clone());
        };

        Some(Expr::Object(config).into())
    }

    fn transform_store(&self, node: &mut CallExpr) {
        let Some(config) = self.prepare_config(node, 1) else { return };

        match node.args.len() {
            0 => { /* invalid store creation */ }
            1 => node.args.push(config),
            _ => node.args[1] = config,
        };
    }

    fn transform_event(&self, node: &mut CallExpr) {
        let Some(config) = self.prepare_config(node, 1) else { return };

        match node.args.len() {
            0..=1 => node.args.push(config),
            _ => node.args[1] = config,
        };
    }

    fn transform_restore(&self, node: &mut CallExpr) {
        let Some(config) = self.prepare_config(node, 2) else { return };

        match node.args.len() {
            2 => node.args.push(config),
            3 => node.args[2] = config,
            _ => { /* invalid restore: skip */ }
        };
    }

    fn transform_op_single(&self, node: &mut CallExpr) {
        let Some(loc) = self.mapper.try_lookup_pos(node.span.lo) else { return };
        let config = CallIdentity::new(self.name, loc).generate(self.config);

        if let Some(ExprOrSpread { expr, spread: None }) = node.args.first() {
            let config = UObject::and_or(expr.deref().clone(), config.into());

            node.args = vec![config.into()];
        }
    }

    fn transform_op_list(&self, node: &mut CallExpr) {
        let Some(loc) = self.mapper.try_lookup_pos(node.span.lo) else { return };

        let name = match self.method {
            EffectorMethod::CreateApi | EffectorMethod::Split => &None,
            _ => self.name,
        };

        let config = CallIdentity::new(name, loc).generate(self.config);

        let and = ArrayLit {
            span:  DUMMY_SP,
            elems: node.args.iter().map(|arg| Some(arg.clone())).collect(),
        };

        let and = Expr::Array(and);
        let config = UObject::and_or(and, config.into());

        node.args = vec![config.into()];
    }
}
