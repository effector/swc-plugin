//! Hot module replacement, as `swc_core`'s `hmr` visitor does it: units
//! created at the top level are created in a region, which is cleared when
//! the module is replaced.

use std::collections::HashSet;

use effector_plugin_core::{
    HotReplacementMode,
    hmr::{HmrTool, TRACKED_CALLS, TRACKED_METHODS},
};
use swc_next_ecma_ast::{
    Argument, ArrowFunctionExpression, Ast, AstUtf8, CallExpression, Class, DUMMY_SP,
    Expr, ExprData, Function, ImportExpression, LogicalOperator, NodeId, Program,
    PropertyKeyData, Stmt, SwitchStatement, TsEnumDeclaration, TsModuleDeclaration,
    Visit, VisitMut, VisitMutWith, VisitWith,
};

use crate::{
    build::{
        Strings, arrow, call, const_declaration, ident, import_from_effector,
        insert_before_imports, member, object, prop, push_statement, unique_name,
    },
    identifier::Identified,
    matcher::Matcher,
    scope::{Scope, scoped_visits},
};

const REGION: &str = "region";

/// The local names of `withRegion`, `clearNode`, `createNode` and the
/// region.
#[derive(Clone, Copy)]
struct Names {
    tools:  [AstUtf8; 3],
    region: AstUtf8,
}

pub(crate) struct HotModuleReplacer<'v, 'a, 'ast> {
    ast: &'v mut Ast<'ast>,
    mode: &'a HotReplacementMode,
    matcher: Matcher<'a, 'ast>,
    strings: Strings,
    optional_calls: HashSet<NodeId>,
    /// Made when the first call is wrapped.
    names: Option<Names>,
}

impl<'v, 'a, 'ast> HotModuleReplacer<'v, 'a, 'ast> {
    pub fn new(
        ast: &'v mut Ast<'ast>,
        mode: &'a HotReplacementMode,
        identified: Identified<'a, 'ast>,
    ) -> Self {
        Self {
            ast,
            mode,
            matcher: identified.matcher,
            strings: identified.strings,
            optional_calls: identified.optional_calls,
            names: None,
        }
    }

    /// Imports the tools and creates the region before the first import or
    /// export, and disposes of the region at the end, in modules that have
    /// a region: `swc_core` adds nothing to scripts.
    pub fn finish(mut self, program: Program) {
        let Some(names) = self.names else { return };

        if !self.ast.is_module() {
            return;
        }

        let specifiers: Vec<_> = HmrTool::LIST
            .iter()
            .map(|tool| (tool.as_str(), names.tools[*tool as usize]))
            .collect();
        let import = import_from_effector(self.ast, &mut self.strings, &specifiers);

        // `const _effector$region = _effector$createNode({ regional: true })`
        let regional = self.strings.get(self.ast, "regional");
        let yes = self.ast.expr_boolean_literal(DUMMY_SP, true);
        let config = prop(self.ast, regional, yes);
        let config = Argument::Expr(object(self.ast, [config]));
        let create = ident(self.ast, names.tools[HmrTool::CreateNode as usize]);
        let region = Expr::CallExpression(call(self.ast, create, [config]));
        let region = const_declaration(self.ast, names.region, region);

        insert_before_imports(self.ast, program, &[import, region]);

        let dispose = self.dispose(names);
        push_statement(self.ast, program, dispose);
    }

    /// `if (module.hot) module.hot.dispose(() =>
    /// _effector$clearNode(_effector$region))` or the same with
    /// `import.meta.hot || import.meta.webpackHot`.
    fn dispose(&mut self, names: Names) -> Stmt {
        let clear = ident(self.ast, names.tools[HmrTool::ClearNode as usize]);
        let region = ident(self.ast, names.region);
        let handler =
            Expr::CallExpression(call(self.ast, clear, [Argument::Expr(region)]));
        let handler = arrow(self.ast, handler);

        let [hot, dispose] =
            ["hot", "dispose"].map(|key| self.strings.get(self.ast, key));
        let hot = |this: &mut Self| match this.mode {
            HotReplacementMode::Module => {
                let module = this.strings.get(this.ast, "module");
                let module = ident(this.ast, module);

                member(this.ast, module, hot)
            }
            _ => {
                let webpack_hot = this.strings.get(this.ast, "webpackHot");
                let [left, right] = [hot, webpack_hot].map(|property| {
                    let meta = this.import_meta();
                    member(this.ast, meta, property)
                });

                this.ast.expr_logical_expression(
                    DUMMY_SP,
                    left,
                    right,
                    LogicalOperator::Or,
                )
            }
        };

        let test = hot(self);
        let object = hot(self);
        let object = match self.mode {
            HotReplacementMode::Module => object,
            _ => self.ast.expr_parenthesized_expression(DUMMY_SP, object),
        };
        let dispose = member(self.ast, object, dispose);
        let dispose =
            Expr::CallExpression(call(self.ast, dispose, [Argument::Expr(handler)]));
        let dispose = self.ast.stmt_expression_statement(DUMMY_SP, dispose);

        self.ast.stmt_if_statement(DUMMY_SP, test, dispose, None)
    }

    fn import_meta(&mut self) -> Expr {
        let [import, meta] = ["import", "meta"].map(|name| {
            let name = self.strings.get(self.ast, name);
            self.ast.identifier_name(DUMMY_SP, name)
        });

        self.ast.expr_meta_property(DUMMY_SP, import, meta)
    }

    fn names(&mut self) -> Names {
        if let Some(names) = self.names {
            return names;
        }

        let tools = HmrTool::LIST.map(|tool| unique_name(self.ast, tool.as_str()));
        let region = unique_name(self.ast, REGION);

        *self.names.insert(Names { tools, region })
    }

    /// `call(...)` -> `_effector$withRegion(_effector$region, () =>
    /// call(...))`.
    fn wrap(&mut self, node: CallExpression) -> CallExpression {
        let names = self.names();
        let with_region = ident(self.ast, names.tools[HmrTool::WithRegion as usize]);
        let region = ident(self.ast, names.region);
        let wrapped = arrow(self.ast, Expr::CallExpression(node));

        call(
            self.ast,
            with_region,
            [Argument::Expr(region), Argument::Expr(wrapped)],
        )
    }
}

impl<'ast> VisitMut<'ast> for HotModuleReplacer<'_, '_, 'ast> {
    const VISIT_TS_TYPES: bool = false;

    // Functions and classes are not looked in, so the only scopes are
    // these.
    scoped_visits!(
        visit_mut_block_statement(BlockStatement) => Block,
        visit_mut_catch_clause(CatchClause) => Catch,
        visit_mut_for_statement(ForStatement) => For,
        visit_mut_for_in_statement(ForInStatement) => ForIn,
        visit_mut_for_of_statement(ForOfStatement) => ForOf,
    );

    fn ast(&mut self) -> &mut Ast<'ast> {
        self.ast
    }

    fn visit_mut_switch_statement(
        &mut self,
        node: SwitchStatement,
    ) -> Option<SwitchStatement> {
        if let Some(discriminant) = node.discriminant(self.ast).visit_mut_with(self) {
            node.set_discriminant(self.ast, discriminant);
        }

        self.matcher.scopes.push(Scope::Switch(node));
        if let Some(cases) = node.cases(self.ast).visit_mut_with(self) {
            node.set_cases(self.ast, cases);
        }
        self.matcher.scopes.pop();

        None
    }

    fn visit_mut_function(&mut self, _: Function) -> Option<Function> {
        None
    }

    fn visit_mut_arrow_function_expression(
        &mut self,
        _: ArrowFunctionExpression,
    ) -> Option<ArrowFunctionExpression> {
        None
    }

    fn visit_mut_class(&mut self, _: Class) -> Option<Class> {
        None
    }

    // SWC hosts lower these to functions before plugins run.
    fn visit_mut_ts_enum_declaration(
        &mut self,
        _: TsEnumDeclaration,
    ) -> Option<TsEnumDeclaration> {
        None
    }

    fn visit_mut_ts_module_declaration(
        &mut self,
        _: TsModuleDeclaration,
    ) -> Option<TsModuleDeclaration> {
        None
    }

    // A call whose callee is not an expression in `swc_core`: not wrapped
    // and not looked in.
    fn visit_mut_import_expression(
        &mut self,
        _: ImportExpression,
    ) -> Option<ImportExpression> {
        None
    }

    /// Wraps the outermost calls that create units. Calls in a call are not
    /// looked at on their own.
    fn visit_mut_call_expression(
        &mut self,
        node: CallExpression,
    ) -> Option<CallExpression> {
        if self.optional_calls.contains(&node.node_id()) {
            return node.visit_mut_children_with(self);
        }

        let mut finder = Finder {
            ast: self.ast,
            matcher: &mut self.matcher,
            optional_calls: &self.optional_calls,
            found: false,
        };
        finder.visit_call_expression(node);

        finder.found.then(|| self.wrap(node))
    }
}

/// Finds a call that creates units in a call, as `swc_core`'s `CallFinder`.
struct Finder<'v, 'a, 'ast> {
    ast: &'v Ast<'ast>,
    matcher: &'v mut Matcher<'a, 'ast>,
    optional_calls: &'v HashSet<NodeId>,
    found: bool,
}

impl<'ast> Finder<'_, '_, 'ast> {
    fn is_call(&mut self, callee: Expr) -> bool {
        self.matcher
            .try_match(self.ast, callee)
            .is_some_and(|method| TRACKED_CALLS.contains(&method))
    }

    /// `unit.map(...)` and the other methods that create units.
    fn is_method(&self, callee: Expr) -> bool {
        let ast = self.ast;
        let ExprData::MemberExpression(member) = ast.expr_data(callee) else {
            return false;
        };

        if member.computed(ast)
            || matches!(ast.expr_data(member.object(ast)), ExprData::Super(_))
        {
            return false;
        }

        let PropertyKeyData::IdentifierName(property) =
            ast.property_key_data(member.property(ast))
        else {
            return false;
        };

        TRACKED_METHODS.contains(&ast.get_utf8(property.name(ast)))
    }
}

impl<'ast> Visit<'ast> for Finder<'_, '_, 'ast> {
    const VISIT_TS_TYPES: bool = false;

    fn ast(&self) -> &Ast<'ast> {
        self.ast
    }

    fn visit_function(&mut self, _: Function) {}

    fn visit_arrow_function_expression(&mut self, _: ArrowFunctionExpression) {}

    fn visit_class(&mut self, _: Class) {}

    fn visit_import_expression(&mut self, _: ImportExpression) {}

    fn visit_call_expression(&mut self, node: CallExpression) {
        if self.found {
            return;
        }

        if self.optional_calls.contains(&node.node_id()) {
            return node.visit_children_with(self);
        }

        let callee = node.callee(self.ast);

        // `super()`, whose callee is not an expression in `swc_core`.
        if matches!(self.ast.expr_data(callee), ExprData::Super(_)) {
            return;
        }

        self.found = self.is_call(callee) || self.is_method(callee);

        if !self.found {
            node.visit_children_with(self);
        }
    }
}
