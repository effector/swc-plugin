use effector_plugin_core::{Config, EffectorMethod, to_domain_method, to_method};
use swc_next_ecma_ast::{Ast, Expr, ExprData, PropertyKeyData};

use crate::{analyzer::Imports, scope::Scopes};

/// Tells which of effector's methods a call is to, as `EffectorMatcher`
/// does for `swc_core`, with names resolved by `Scopes`.
pub(crate) struct Matcher<'a, 'ast> {
    pub imports: &'a Imports<'ast>,
    pub config: &'a Config,
    pub scopes: Scopes<'ast>,
    /// The local name of `withFactory` once the unit identifier imported it,
    /// which HMR tracks as a factory.
    pub with_factory: Option<&'ast str>,
}

impl<'ast> Matcher<'_, 'ast> {
    /// The method that `name` was imported as, if it refers to the import.
    pub fn alias(&mut self, ast: &Ast<'ast>, name: &str) -> Option<EffectorMethod> {
        if self.with_factory == Some(name) {
            return Some(EffectorMethod::Factory);
        }

        let method = self.imports.methods.get(name).copied()?;

        (!self.scopes.shadows(ast, name)).then_some(method)
    }

    /// The method of `callee` if it is an imported name.
    pub fn callee_alias(
        &mut self,
        ast: &Ast<'ast>,
        callee: Expr,
    ) -> Option<EffectorMethod> {
        let ExprData::IdentifierReference(id) = ast.expr_data(callee) else {
            return None;
        };

        self.alias(ast, ast.get_utf8(id.name(ast)))
    }

    /// Whether `name` refers to an imported factory.
    pub fn is_factory(&mut self, ast: &Ast<'ast>, name: &str) -> bool {
        self.imports.factories.contains(name) && !self.scopes.shadows(ast, name)
    }

    /// The method of `callee`: an imported name, a method of effector's
    /// default or namespace import, or a domain's method.
    pub fn try_match(&mut self, ast: &Ast<'ast>, callee: Expr) -> Option<EffectorMethod> {
        match ast.expr_data(callee) {
            ExprData::IdentifierReference(id) => {
                self.alias(ast, ast.get_utf8(id.name(ast)))
            }
            ExprData::MemberExpression(member) => {
                let ExprData::IdentifierReference(object) =
                    ast.expr_data(member.object(ast))
                else {
                    return None;
                };

                if member.computed(ast) {
                    return None;
                }

                let PropertyKeyData::IdentifierName(property) =
                    ast.property_key_data(member.property(ast))
                else {
                    return None;
                };
                let property = ast.get_utf8(property.name(ast));
                let object = ast.get_utf8(object.name(ast));

                if self.imports.is_effector(object) && !self.scopes.shadows(ast, object) {
                    to_method(property)
                } else if self.config.transform_domain_methods {
                    to_domain_method(property)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
