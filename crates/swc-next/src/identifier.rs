use std::{collections::HashSet, mem};

use effector_plugin_core::{
    CallIdentity, Config, ConfigArg, EffectorMethod, Locator, SidRewrite, Slot,
    hiding_spread,
};
use swc_next_allocator::wtf8::Wtf8;
use swc_next_ecma_ast::{
    Argument, ArgumentData, AssignmentExpression, AssignmentTargetData, Ast, AstUtf8,
    AstWtf8, BindingPatternData, CallExpression, ChainExpression, Class, ClassType,
    DUMMY_SP, Expr, ExprData, GetSpan, ImportExpression, NodeId, ObjectExpression,
    ObjectProperty, ObjectPropertyKind, Program, PropertyKeyData, PropertyKind,
    SimpleAssignmentTargetData, SwitchStatement, VariableDeclarator, VisitMut,
    VisitMutWith,
};

use crate::{
    analyzer::Imports,
    build::{
        Strings, argument, arrow, as_object, call, has_key, ident, import_from_effector,
        insert_before_imports, mark_optional_calls, number, object, prop, push_argument,
        string, unique_name,
    },
    matcher::Matcher,
    scope::{Scope, Scopes, scoped_visits},
};

/// The local name `withFactory` is imported as, before it is made unique.
const WITH_FACTORY: &str = "factory";

/// The name that units in an expression get, from what it is assigned to.
#[derive(Clone, Copy)]
struct Name<'a> {
    text:  &'a str,
    /// The same string in the AST, for `name` in unit configs.
    value: AstWtf8,
}

/// Gives effector's units and factories configs with SIDs, as
/// `unit_identifier` does for `swc_core`, and forces scope in hooks and
/// `reflect`, as the `force_scope` visitors do before it.
pub(crate) struct UnitIdentifier<'v, 'a, 'ast> {
    ast:     &'v mut Ast<'ast>,
    config:  &'a Config,
    file:    &'a str,
    matcher: Matcher<'a, 'ast>,
    strings: Strings,

    /// Calls after the first `?.` of their chain.
    optional_calls: HashSet<NodeId>,
    current: Option<Name<'ast>>,
    /// Off in variables' binding patterns, which `swc_core`'s unit
    /// identifier does not visit but its force-scope visitors do.
    units: bool,

    // Made when the first unit needs them, so that files without units do
    // not pay for them.
    locator: Option<Locator<'ast>>,
    file_value: Option<AstWtf8>,
    with_factory: Option<AstUtf8>,
}

/// What the unit identifier leaves for the HMR visitor.
pub(crate) struct Identified<'a, 'ast> {
    pub matcher: Matcher<'a, 'ast>,
    pub strings: Strings,
    pub optional_calls: HashSet<NodeId>,
}

impl<'v, 'a, 'ast> UnitIdentifier<'v, 'a, 'ast> {
    pub fn new(
        ast: &'v mut Ast<'ast>,
        config: &'a Config,
        file: &'a str,
        imports: &'a Imports<'ast>,
    ) -> Self {
        Self {
            ast,
            config,
            file,
            matcher: Matcher {
                imports,
                config,
                scopes: Scopes::new(imports.names()),
                with_factory: None,
            },
            strings: Strings::default(),
            optional_calls: HashSet::new(),
            current: None,
            units: true,
            locator: None,
            file_value: None,
            with_factory: None,
        }
    }

    /// Adds `import { withFactory as _effector$factory } from "effector"`
    /// if a factory call needs it, and tracks it as a factory for HMR. Like
    /// `swc_core`, in modules only.
    pub fn finish(mut self, program: Program) -> Identified<'a, 'ast> {
        if let Some(local) = self.with_factory
            && self.ast.is_module()
        {
            let specifiers = [("withFactory", local)];
            let import = import_from_effector(self.ast, &mut self.strings, &specifiers);
            insert_before_imports(self.ast, program, &[import]);

            self.matcher.with_factory = Some(self.ast.get_utf8(local));
        }

        Identified {
            matcher: self.matcher,
            strings: self.strings,
            optional_calls: self.optional_calls,
        }
    }

    fn stacked<R>(
        &mut self,
        name: Option<Name<'ast>>,
        visit: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let previous = mem::replace(&mut self.current, name);
        let result = visit(self);
        self.current = previous;
        result
    }

    fn utf8_name(&self, value: AstUtf8) -> Name<'ast> {
        Name { text: self.ast.get_utf8(value), value: value.into() }
    }

    // `swc_core` takes names that are well-formed UTF-8 only.
    fn wtf8_name(&self, value: AstWtf8) -> Option<Name<'ast>> {
        Some(Name { text: self.ast.get_wtf8(value).as_str()?, value })
    }

    /// `a = ...` and `a.b = ...` name units in `...`.
    fn assignment_name(&self, node: AssignmentExpression) -> Option<Name<'ast>> {
        let ast = &*self.ast;

        let AssignmentTargetData::SimpleAssignmentTarget(target) =
            ast.assignment_target_data(node.left(ast))
        else {
            return None;
        };

        match ast.simple_assignment_target_data(target) {
            SimpleAssignmentTargetData::IdentifierReference(id) => {
                Some(self.utf8_name(id.name(ast)))
            }
            SimpleAssignmentTargetData::MemberExpression(member)
                if !member.computed(ast) =>
            {
                match ast.property_key_data(member.property(ast)) {
                    PropertyKeyData::IdentifierName(id) => {
                        Some(self.utf8_name(id.name(ast)))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// `{ a: ... }` and `{ "a": ... }` name units in `...`.
    fn property_name(&self, node: ObjectProperty) -> Option<Name<'ast>> {
        let ast = &*self.ast;

        if node.computed(ast) {
            return None;
        }

        match ast.property_key_data(node.key(ast)) {
            PropertyKeyData::IdentifierName(id) => Some(self.utf8_name(id.name(ast))),
            PropertyKeyData::Expr(key) => match ast.expr_data(key) {
                ExprData::StringLiteral(key) => self.wtf8_name(key.value(ast)),
                _ => None,
            },
        }
    }

    // --- force-scope ---

    /// Adds `forceScope` to hooks and `reflect`, as `swc_core`'s
    /// force-scope visitors do: they match imported names only.
    fn force_scope(&mut self, node: CallExpression) {
        let reflect = self.config.force_scope.reflect();
        let hooks = self.config.force_scope.hooks();

        if !reflect && !hooks {
            return;
        }

        let Some(method) = self.matcher.callee_alias(self.ast, node.callee(self.ast))
        else {
            return;
        };

        match method {
            EffectorMethod::Reflect
            | EffectorMethod::ReflectList
            | EffectorMethod::ReflectVariant
                if reflect =>
            {
                self.force_reflect(node)
            }
            EffectorMethod::UseUnit
            | EffectorMethod::UseEvent
            | EffectorMethod::UseStore
                if hooks =>
            {
                self.force_hook(node, 1)
            }
            EffectorMethod::UseList if hooks => self.force_hook(node, 2),
            EffectorMethod::UseGate if hooks => {
                if node.arguments(self.ast).len() == 1 {
                    let props = object(self.ast, []);
                    push_argument(self.ast, node, Argument::Expr(props));
                }

                self.force_hook(node, 2);
            }
            EffectorMethod::UseStoreMap if hooks => self.force_store_map(node),
            _ => {}
        }
    }

    fn force_scope_true(&mut self) -> ObjectPropertyKind {
        let key = self.strings.get(self.ast, "forceScope");
        let value = self.ast.expr_boolean_literal(DUMMY_SP, true);

        prop(self.ast, key, value)
    }

    /// `reflect({ ... })` ->
    /// `reflect({ ..., useUnitConfig: { forceScope: true } })`.
    fn force_reflect(&mut self, node: CallExpression) {
        let Some(config) = self.object_argument(node) else { return };

        if has_key(self.ast, config, "useUnitConfig") {
            return;
        }

        let force_scope = self.force_scope_true();
        let use_unit_config = object(self.ast, [force_scope]);
        let key = self.strings.get(self.ast, "useUnitConfig");
        let use_unit_config = prop(self.ast, key, use_unit_config);

        let props: Vec<_> = config
            .properties(self.ast)
            .iter()
            .map(|id| self.ast.get_node_in_sub_range(id))
            .chain([use_unit_config])
            .collect();
        let props = self.ast.add_sub_range(props);
        config.set_properties(self.ast, props);
    }

    /// `useUnit(unit)` -> `useUnit(unit, { forceScope: true })`.
    fn force_hook(&mut self, node: CallExpression, args: usize) {
        if node.arguments(self.ast).len() == args {
            let force_scope = self.force_scope_true();
            let config = object(self.ast, [force_scope]);
            push_argument(self.ast, node, Argument::Expr(config));
        }
    }

    /// `useStoreMap(store, fn)` ->
    /// `useStoreMap({ store, fn, keys: [], forceScope: true })`, and
    /// `useStoreMap({ ... })` -> `useStoreMap({ forceScope: true, ... })`.
    fn force_store_map(&mut self, node: CallExpression) {
        match node.arguments(self.ast).len() {
            2 => {
                let (Some(store), Some(function)) =
                    (argument(self.ast, node, 0), argument(self.ast, node, 1))
                else {
                    return;
                };

                let [store_key, fn_key, keys_key] =
                    ["store", "fn", "keys"].map(|key| self.strings.get(self.ast, key));
                let keys = self.ast.add_sub_range([] as [Option<Argument>; 0]);
                let keys = self.ast.expr_array_expression(DUMMY_SP, keys);
                let props = [
                    prop(self.ast, store_key, store),
                    prop(self.ast, fn_key, function),
                    prop(self.ast, keys_key, keys),
                    self.force_scope_true(),
                ];
                let config = Argument::Expr(object(self.ast, props));
                let args = self.ast.add_sub_range([config]);
                node.set_arguments(self.ast, args);
            }
            1 => {
                let Some(config) = self.object_argument(node) else { return };

                if has_key(self.ast, config, "forceScope") {
                    return;
                }

                let force_scope = self.force_scope_true();
                let props: Vec<_> = [force_scope]
                    .into_iter()
                    .chain(
                        config
                            .properties(self.ast)
                            .iter()
                            .map(|id| self.ast.get_node_in_sub_range(id)),
                    )
                    .collect();
                let props = self.ast.add_sub_range(props);
                config.set_properties(self.ast, props);
            }
            _ => {}
        }
    }

    /// The first argument, if it is an object literal.
    fn object_argument(&self, node: CallExpression) -> Option<ObjectExpression> {
        as_object(self.ast, argument(self.ast, node, 0)?)
    }

    // --- SIDs ---

    fn transform_method(&mut self, node: CallExpression) {
        let Some(method) = self.matcher.try_match(self.ast, node.callee(self.ast)) else {
            return;
        };

        match method.sid_rewrite() {
            Some(SidRewrite::Config(arg)) => self.transform_config(node, arg),
            Some(SidRewrite::AndOrFirst) => self.transform_and_or_first(node),
            Some(SidRewrite::AndOrAll { named }) => {
                self.transform_and_or_all(node, named)
            }
            None => {}
        }
    }

    /// `createStore(0)` -> `createStore(0, { sid })`, and
    /// `createStore(0, config)` -> `createStore(0, { sid, and: config })`.
    fn transform_config(&mut self, node: CallExpression, arg: ConfigArg) {
        let args = node.arguments(self.ast);

        // `swc_core` reports a spread that hides the config as an error, which
        // swc-next gives plugins no way to do: leave the call as it is.
        let spreads = args.iter().map(|id| {
            let arg = self.ast.get_node_in_sub_range(id);
            matches!(self.ast.argument_data(arg), ArgumentData::SpreadElement(_))
        });
        if hiding_spread(arg.index, spreads).is_some() {
            return;
        }

        let Some(slot) = arg.slot(args.len()) else { return };
        let Some(mut props) = self.unit_config(node, self.current) else { return };

        if let Some(existing) = argument(self.ast, node, arg.index) {
            let and = self.strings.get(self.ast, "and");
            props.push(prop(self.ast, and, existing));
        }

        let config = Argument::Expr(object(self.ast, props));

        match slot {
            Slot::Push => push_argument(self.ast, node, config),
            Slot::Replace(index) => {
                let at = args.get(index).expect("the slot is in the arguments");
                args.replace_slot(self.ast, at, config);
            }
        }
    }

    /// `attach(config)` -> `attach({ and: config, or: { sid } })`.
    fn transform_and_or_first(&mut self, node: CallExpression) {
        let Some(props) = self.unit_config(node, self.current) else { return };
        let Some(first) = node.arguments(self.ast).get_node(self.ast, 0) else {
            return;
        };
        let ArgumentData::Expr(first) = self.ast.argument_data(first) else { return };

        let config = object(self.ast, props);
        let config = self.and_or(first, config);
        let args = self.ast.add_sub_range([config]);
        node.set_arguments(self.ast, args);
    }

    /// `sample(a, b)` -> `sample({ and: [a, b], or: { sid } })`.
    fn transform_and_or_all(&mut self, node: CallExpression, named: bool) {
        let name = if named { self.current } else { None };
        let Some(props) = self.unit_config(node, name) else { return };

        let args: Vec<_> = node
            .arguments(self.ast)
            .iter()
            .map(|id| Some(self.ast.get_node_in_sub_range(id)))
            .collect();
        let args = self.ast.add_sub_range(args);
        let and = self.ast.expr_array_expression(DUMMY_SP, args);

        let config = object(self.ast, props);
        let config = self.and_or(and, config);
        let args = self.ast.add_sub_range([config]);
        node.set_arguments(self.ast, args);
    }

    fn and_or(&mut self, and: Expr, or: Expr) -> Argument {
        let [and_key, or_key] = ["and", "or"].map(|key| self.strings.get(self.ast, key));
        let props = [prop(self.ast, and_key, and), prop(self.ast, or_key, or)];

        Argument::Expr(object(self.ast, props))
    }

    /// `createQuery(...)` -> `_effector$factory({ sid, method:
    /// "createQuery", fn: () => createQuery(...) })`.
    fn transform_factory(&mut self, node: CallExpression) -> Option<CallExpression> {
        let ExprData::IdentifierReference(callee) =
            self.ast.expr_data(node.callee(self.ast))
        else {
            return None;
        };
        let callee = callee.name(self.ast);

        if !self.matcher.is_factory(self.ast, self.ast.get_utf8(callee)) {
            return None;
        }

        let with_factory = match self.with_factory {
            Some(name) => name,
            None => *self
                .with_factory
                .insert(unique_name(self.ast, WITH_FACTORY)),
        };
        let mut props = self.unit_config(node, self.current)?;

        if self.config.add_names {
            let key = self.strings.get(self.ast, "method");
            let method = string(self.ast, callee.into());
            props.push(prop(self.ast, key, method));
        }

        let key = self.strings.get(self.ast, "fn");
        let wrapped = arrow(self.ast, Expr::CallExpression(node));
        props.push(prop(self.ast, key, wrapped));

        let config = Argument::Expr(object(self.ast, props));
        let callee = ident(self.ast, with_factory);

        Some(call(self.ast, callee, [config]))
    }

    /// The `sid`, `name` and `loc` properties of the call's unit config.
    /// `None` if the call has no position, which `swc_core` reports as an
    /// error: swc-next gives plugins no way to report one.
    fn unit_config(
        &mut self,
        node: CallExpression,
        name: Option<Name<'ast>>,
    ) -> Option<Vec<ObjectPropertyKind>> {
        let span = node.span(self.ast);

        if span == DUMMY_SP {
            return None;
        }

        let source = self.ast.source();
        let position = self
            .locator
            .get_or_insert_with(|| Locator::new(source))
            .locate(span.start as usize);

        let identity = CallIdentity {
            name:   name.map(|name| name.text.to_owned()),
            file:   self.file.to_owned(),
            line:   position.line,
            column: position.column,
        };
        let unit = identity.unit_config(self.config);
        let mut props = Vec::with_capacity(5);

        let key = self.strings.get(self.ast, "sid");
        let sid = self.ast.add_wtf8(Wtf8::from_str(&unit.sid));
        let sid = string(self.ast, sid);
        props.push(prop(self.ast, key, sid));

        if let (Some(_), Some(name)) = (unit.name, name) {
            let key = self.strings.get(self.ast, "name");
            let name = string(self.ast, name.value);
            props.push(prop(self.ast, key, name));
        }

        if let Some(loc) = unit.loc {
            let file = match self.file_value {
                Some(file) => file,
                None => *self
                    .file_value
                    .insert(self.ast.add_wtf8(Wtf8::from_str(self.file))),
            };
            let [file_key, line_key, column_key, loc_key] =
                ["file", "line", "column", "loc"]
                    .map(|key| self.strings.get(self.ast, key));
            let values = [
                (file_key, string(self.ast, file)),
                (line_key, number(self.ast, loc.line)),
                (column_key, number(self.ast, loc.column)),
            ];
            let loc = values.map(|(key, value)| prop(self.ast, key, value));
            let loc = object(self.ast, loc);
            props.push(prop(self.ast, loc_key, loc));
        }

        Some(props)
    }
}

impl<'ast> VisitMut<'ast> for UnitIdentifier<'_, '_, 'ast> {
    const VISIT_TS_TYPES: bool = false;

    scoped_visits!(
        visit_mut_function(Function) => Function,
        visit_mut_arrow_function_expression(ArrowFunctionExpression) => Arrow,
        visit_mut_function_body(FunctionBody) => Body,
        visit_mut_block_statement(BlockStatement) => Block,
        visit_mut_static_block(StaticBlock) => StaticBlock,
        visit_mut_ts_module_block(TsModuleBlock) => TsModuleBlock,
        visit_mut_catch_clause(CatchClause) => Catch,
        visit_mut_for_statement(ForStatement) => For,
        visit_mut_for_in_statement(ForInStatement) => ForIn,
        visit_mut_for_of_statement(ForOfStatement) => ForOf,
    );

    fn ast(&mut self) -> &mut Ast<'ast> {
        self.ast
    }

    // The discriminant is outside the cases' scope.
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

    fn visit_mut_class(&mut self, node: Class) -> Option<Class> {
        let named_expression = node.class_type(self.ast) == ClassType::ClassExpression
            && node.id(self.ast).is_some();

        if !named_expression {
            return node.visit_mut_children_with(self);
        }

        self.matcher.scopes.push(Scope::Class(node));
        let result = node.visit_mut_children_with(self);
        self.matcher.scopes.pop();
        result
    }

    fn visit_mut_assignment_expression(
        &mut self,
        node: AssignmentExpression,
    ) -> Option<AssignmentExpression> {
        let name = self.assignment_name(node);

        self.stacked(name, |this| node.visit_mut_children_with(this))
    }

    fn visit_mut_object_property(
        &mut self,
        node: ObjectProperty,
    ) -> Option<ObjectProperty> {
        let ast = &*self.ast;

        // Methods, accessors and shorthands keep the outer name, as in
        // `swc_core`, where they are not `KeyValueProp`s.
        if node.kind(ast) != PropertyKind::Init || node.method(ast) || node.shorthand(ast)
        {
            return node.visit_mut_children_with(self);
        }

        let name = self.property_name(node);

        self.stacked(name, |this| node.visit_mut_children_with(this))
    }

    // `swc_core`'s unit identifier visits only the initializer, with the
    // binding's name. Its force-scope visitors visit the binding too.
    fn visit_mut_variable_declarator(
        &mut self,
        node: VariableDeclarator,
    ) -> Option<VariableDeclarator> {
        if self.config.force_scope.hooks() || self.config.force_scope.reflect() {
            let units = mem::replace(&mut self.units, false);
            if let Some(id) = node.id(self.ast).visit_mut_with(self) {
                node.set_id(self.ast, id);
            }
            self.units = units;
        }

        let init = node.init(self.ast)?;
        let name = match self.ast.binding_pattern_data(node.id(self.ast)) {
            BindingPatternData::BindingIdentifier(id) => {
                Some(self.utf8_name(id.name(self.ast)))
            }
            _ => None,
        };

        if let Some(init) = self.stacked(name, |this| init.visit_mut_with(this)) {
            node.set_init(self.ast, Some(init));
        }

        None
    }

    fn visit_mut_chain_expression(
        &mut self,
        node: ChainExpression,
    ) -> Option<ChainExpression> {
        mark_optional_calls(self.ast, node, &mut self.optional_calls);

        node.visit_mut_children_with(self)
    }

    fn visit_mut_call_expression(
        &mut self,
        node: CallExpression,
    ) -> Option<CallExpression> {
        // An `OptCall` in `swc_core`: never a unit, and its callee and
        // arguments keep the name.
        if self.optional_calls.contains(&node.node_id()) {
            return node.visit_mut_children_with(self);
        }

        // Before the children: `swc_core` forces scope in a pass before
        // this one, and `useStoreMap(createStore(0), fn)` names the store.
        self.force_scope(node);

        // The callee keeps the name: `const $a = createStore(0).on(...)`.
        if let Some(callee) = node.callee(self.ast).visit_mut_with(self) {
            node.set_callee(self.ast, callee);
        }

        // Arguments do not.
        let args = node.arguments(self.ast);
        if let Some(args) = self.stacked(None, |this| args.visit_mut_with(this)) {
            node.set_arguments(self.ast, args);
        }

        if !self.units {
            return None;
        }

        self.transform_method(node);
        self.transform_factory(node)
    }

    // `import()` is a call in `swc_core`, whose arguments are not named.
    fn visit_mut_import_expression(
        &mut self,
        node: ImportExpression,
    ) -> Option<ImportExpression> {
        self.stacked(None, |this| node.visit_mut_children_with(this))
    }
}
