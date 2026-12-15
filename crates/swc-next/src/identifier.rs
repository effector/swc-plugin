use std::mem;

use effector_plugin_core::{
    CallIdentity, Config, ConfigArg, EffectorMethod, Locator, SidRewrite, Slot,
    UNIQUE_PREFIX, hiding_spread, to_domain_method, to_method,
};
use swc_next_allocator::wtf8::Wtf8;
use swc_next_ecma_ast::{
    Argument, ArgumentData, ArrowFunctionBody, AssignmentExpression,
    AssignmentTargetData, Ast, AstUtf8, AstWtf8, BindingPatternData, CallExpression,
    ChainExpression, DUMMY_SP, Expr, ExprData, FormalParameterKind, GetSpan,
    ImportOrExportKind, ObjectProperty, ObjectPropertyKind, Program, PropertyKeyData,
    PropertyKind, SimpleAssignmentTargetData, StmtData, SubRange, VariableDeclarator,
    VisitMut, VisitMutWith,
};

use crate::analyzer::Imports;

/// The local name `withFactory` is imported as, before it is made unique.
const WITH_FACTORY: &str = "factory";

/// The name that units in an expression get, from what it is assigned to.
#[derive(Clone, Copy)]
struct Name<'a> {
    text:  &'a str,
    /// The same string in the AST, for `name` in unit configs.
    value: AstWtf8,
}

/// The keys of unit configs, added to the AST once.
#[derive(Clone, Copy)]
struct Keys {
    sid:    AstUtf8,
    name:   AstUtf8,
    loc:    AstUtf8,
    file:   AstUtf8,
    line:   AstUtf8,
    column: AstUtf8,
    and:    AstUtf8,
    or:     AstUtf8,
    method: AstUtf8,
    r#fn:   AstUtf8,
}

/// Gives effector's units and factories configs with SIDs, as
/// `unit_identifier` does for `swc_core`.
pub(crate) struct UnitIdentifier<'a, 'ast> {
    ast:     &'a mut Ast<'ast>,
    config:  &'a Config,
    file:    &'a str,
    imports: &'a Imports<'ast>,

    current: Option<Name<'ast>>,

    // Made when the first unit needs them, so that files without units do
    // not pay for them.
    locator: Option<Locator<'ast>>,
    keys: Option<Keys>,
    file_value: Option<AstWtf8>,
    with_factory: Option<AstUtf8>,
}

impl<'a, 'ast> UnitIdentifier<'a, 'ast> {
    pub fn new(
        ast: &'a mut Ast<'ast>,
        config: &'a Config,
        file: &'a str,
        imports: &'a Imports<'ast>,
    ) -> Self {
        Self {
            ast,
            config,
            file,
            imports,
            current: None,
            locator: None,
            keys: None,
            file_value: None,
            with_factory: None,
        }
    }

    /// Adds `import { withFactory as _effector$factory } from "effector"`
    /// if a factory call needs it, before the first import or export.
    pub fn insert_factory_import(&mut self, program: Program) {
        let Some(local) = self.with_factory else { return };

        // `swc_core` adds it to modules only.
        if !self.ast.is_module() {
            return;
        }

        let ast = &mut *self.ast;
        let imported = ast.add_utf8("withFactory");
        let imported = ast.module_export_name_identifier_name(DUMMY_SP, imported);
        let local = ast.binding_identifier(DUMMY_SP, local);
        let specifier = ast.import_declaration_specifier_import_specifier(
            DUMMY_SP,
            imported,
            local,
            ImportOrExportKind::Value,
        );
        let specifiers = ast.add_sub_range([specifier]);
        let source = ast.add_wtf8(Wtf8::from_str("effector"));
        let source = ast.string_literal(DUMMY_SP, source, AstUtf8::EMPTY);
        let import = ast.stmt_import_declaration(
            DUMMY_SP,
            specifiers,
            source,
            SubRange::empty(),
            None,
            ImportOrExportKind::Value,
        );

        let body: Vec<_> = program
            .body(ast)
            .iter()
            .map(|id| ast.get_node_in_sub_range(id))
            .collect();
        let at = body
            .iter()
            .position(|&statement| {
                matches!(
                    ast.stmt_data(statement),
                    StmtData::ImportDeclaration(_)
                        | StmtData::ExportNamedDeclaration(_)
                        | StmtData::ExportDefaultDeclaration(_)
                        | StmtData::ExportAllDeclaration(_)
                        | StmtData::TsExportAssignment(_)
                        | StmtData::TsNamespaceExportDeclaration(_)
                )
            })
            .unwrap_or(0);

        let (before, after) = body.split_at(at);
        let body = ast.add_sub_range(
            before
                .iter()
                .copied()
                .chain([import])
                .chain(after.iter().copied()),
        );
        program.set_body(ast, body);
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

    fn match_method(&self, callee: Expr) -> Option<EffectorMethod> {
        let ast = &*self.ast;

        match ast.expr_data(callee) {
            ExprData::IdentifierReference(id) => self
                .imports
                .methods
                .get(ast.get_utf8(id.name(ast)))
                .copied(),
            ExprData::MemberExpression(member) => {
                let ExprData::IdentifierReference(object) =
                    ast.expr_data(member.object(ast))
                else {
                    return None;
                };

                if member.computed(ast) || member.optional(ast) {
                    return None;
                }

                let PropertyKeyData::IdentifierName(property) =
                    ast.property_key_data(member.property(ast))
                else {
                    return None;
                };
                let property = ast.get_utf8(property.name(ast));

                if self.imports.is_effector(ast.get_utf8(object.name(ast))) {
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

    fn transform_method(&mut self, node: CallExpression) {
        let Some(method) = self.match_method(node.callee(self.ast)) else { return };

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

        if let Some(existing) = args.get_node(self.ast, arg.index)
            && let ArgumentData::Expr(existing) = self.ast.argument_data(existing)
        {
            let and = self.keys().and;
            props.push(self.prop(and, existing));
        }

        let config = Argument::Expr(self.object(props));

        match slot {
            Slot::Push => {
                let args: Vec<_> = args
                    .iter()
                    .map(|id| self.ast.get_node_in_sub_range(id))
                    .chain([config])
                    .collect();
                let args = self.ast.add_sub_range(args);
                node.set_arguments(self.ast, args);
            }
            Slot::Replace(index) => {
                let at = args.get(index).expect("the slot is in the arguments");
                args.replace_slot(self.ast, at, config);
            }
        }
    }

    /// `attach(config)` -> `attach({ and: config, or: { sid } })`.
    fn transform_and_or_first(&mut self, node: CallExpression) {
        let Some(props) = self.unit_config(node, self.current) else { return };

        let args = node.arguments(self.ast);
        let Some(first) = args.get_node(self.ast, 0) else { return };
        let ArgumentData::Expr(first) = self.ast.argument_data(first) else { return };

        let config = self.object(props);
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

        let config = self.object(props);
        let config = self.and_or(and, config);
        let args = self.ast.add_sub_range([config]);
        node.set_arguments(self.ast, args);
    }

    /// `createQuery(...)` ->
    /// `_effector$factory({ sid, method: "createQuery", fn: () =>
    /// createQuery(...) })`.
    fn transform_factory(&mut self, node: CallExpression) -> Option<CallExpression> {
        let ExprData::IdentifierReference(callee) =
            self.ast.expr_data(node.callee(self.ast))
        else {
            return None;
        };
        let callee = callee.name(self.ast);

        if !self.imports.factories.contains(self.ast.get_utf8(callee)) {
            return None;
        }

        let with_factory = self.with_factory();
        let mut props = self.unit_config(node, self.current)?;
        let keys = self.keys();

        if self.config.add_names {
            let method = self.string(callee.into());
            props.push(self.prop(keys.method, method));
        }

        let ast = &mut *self.ast;
        let params = ast.formal_parameters(
            DUMMY_SP,
            SubRange::empty(),
            None,
            FormalParameterKind::ArrowFormalParameters,
        );
        let wrapped = ast.expr_arrow_function_expression(
            DUMMY_SP,
            true,
            false,
            None,
            params,
            None,
            ArrowFunctionBody::Expr(Expr::CallExpression(node)),
        );
        props.push(self.prop(keys.r#fn, wrapped));

        let config = Argument::Expr(self.object(props));
        let ast = &mut *self.ast;
        let callee = ast.expr_identifier_reference(DUMMY_SP, with_factory);
        let args = ast.add_sub_range([config]);

        Some(ast.call_expression(DUMMY_SP, callee, None, args, false, false))
    }

    /// `_effector$factory`, or with a suffix if the file has that name.
    ///
    /// `swc_core` makes it a private identifier, which SWC's hygiene renames
    /// if it clashes. swc-next has no hygiene for plugins, so this picks a
    /// name the source does not have.
    fn with_factory(&mut self) -> AstUtf8 {
        if let Some(name) = self.with_factory {
            return name;
        }

        let source = self.ast.source();
        let base = format!("{UNIQUE_PREFIX}{WITH_FACTORY}");
        let mut name = base.clone();
        let mut suffix = 0;

        while source.contains(&name) {
            suffix += 1;
            name = format!("{base}{suffix}");
        }

        let name = self.ast.add_utf8(&name);
        self.with_factory = Some(name);
        name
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

        if span.start == 0 && span.end == 0 {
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
        let keys = self.keys();
        let mut props = Vec::with_capacity(5);

        let sid = self.ast.add_wtf8(Wtf8::from_str(&unit.sid));
        let sid = self.string(sid);
        props.push(self.prop(keys.sid, sid));

        if let (Some(_), Some(name)) = (unit.name, name) {
            let name = self.string(name.value);
            props.push(self.prop(keys.name, name));
        }

        if let Some(loc) = unit.loc {
            let file = match self.file_value {
                Some(file) => file,
                None => *self
                    .file_value
                    .insert(self.ast.add_wtf8(Wtf8::from_str(self.file))),
            };
            let file = self.string(file);
            let line = self
                .ast
                .expr_numeric_literal(DUMMY_SP, loc.line as f64, None);
            let column = self
                .ast
                .expr_numeric_literal(DUMMY_SP, loc.column as f64, None);
            let loc = [
                self.prop(keys.file, file),
                self.prop(keys.line, line),
                self.prop(keys.column, column),
            ];
            let loc = self.object(loc);
            props.push(self.prop(keys.loc, loc));
        }

        Some(props)
    }

    fn keys(&mut self) -> Keys {
        if let Some(keys) = self.keys {
            return keys;
        }

        let ast = &mut *self.ast;
        let keys = Keys {
            sid:    ast.add_utf8("sid"),
            name:   ast.add_utf8("name"),
            loc:    ast.add_utf8("loc"),
            file:   ast.add_utf8("file"),
            line:   ast.add_utf8("line"),
            column: ast.add_utf8("column"),
            and:    ast.add_utf8("and"),
            or:     ast.add_utf8("or"),
            method: ast.add_utf8("method"),
            r#fn:   ast.add_utf8("fn"),
        };

        *self.keys.insert(keys)
    }

    fn prop(&mut self, key: AstUtf8, value: Expr) -> ObjectPropertyKind {
        let key = self.ast.property_key_identifier_name(DUMMY_SP, key);

        self.ast.object_property_kind_object_property(
            DUMMY_SP,
            key,
            value,
            PropertyKind::Init,
            false,
            false,
            false,
        )
    }

    fn string(&mut self, value: AstWtf8) -> Expr {
        self.ast
            .expr_string_literal(DUMMY_SP, value, AstUtf8::EMPTY)
    }

    fn object(&mut self, props: impl IntoIterator<Item = ObjectPropertyKind>) -> Expr {
        let props = self.ast.add_sub_range(props);

        self.ast.expr_object_expression(DUMMY_SP, props)
    }

    fn and_or(&mut self, and: Expr, or: Expr) -> Argument {
        let keys = self.keys();
        let props = [self.prop(keys.and, and), self.prop(keys.or, or)];

        Argument::Expr(self.object(props))
    }
}

impl<'ast> VisitMut<'ast> for UnitIdentifier<'_, 'ast> {
    const VISIT_TS_TYPES: bool = false;

    fn ast(&mut self) -> &mut Ast<'ast> {
        self.ast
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

    // Only the initializer is visited, and only with the binding's name.
    fn visit_mut_variable_declarator(
        &mut self,
        node: VariableDeclarator,
    ) -> Option<VariableDeclarator> {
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

    fn visit_mut_call_expression(
        &mut self,
        node: CallExpression,
    ) -> Option<CallExpression> {
        // The callee keeps the name: `const $a = createStore(0).on(...)`.
        let callee = node.callee(self.ast);
        if let Some(callee) = callee.visit_mut_with(self) {
            node.set_callee(self.ast, callee);
        }

        // Arguments do not.
        let args = node.arguments(self.ast);
        if let Some(args) = self.stacked(None, |this| args.visit_mut_with(this)) {
            node.set_arguments(self.ast, args);
        }

        self.transform_method(node);
        self.transform_factory(node)
    }

    // `swc_core` parses a call in an optional chain, such as `a?.b()`, as
    // an `OptCall`, which is never a unit and whose arguments keep the name.
    // Only the outermost call of a chain is handled that way here.
    fn visit_mut_chain_expression(
        &mut self,
        node: ChainExpression,
    ) -> Option<ChainExpression> {
        if let ExprData::CallExpression(call) =
            self.ast.expr_data(node.expression(self.ast))
        {
            call.visit_mut_children_with(self);
            return None;
        }

        node.visit_mut_children_with(self)
    }
}
