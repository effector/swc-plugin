//! Building and reading the nodes the plugin adds and looks for.

use std::collections::HashSet;

use effector_plugin_core::UNIQUE_PREFIX;
use swc_next_ecma_ast::{
    Argument, ArrowFunctionBody, Ast, AstUtf8, AstWtf8, BindingIdentifier,
    CallExpression, ChainExpression, DUMMY_SP, Expr, ExprData, FormalParameterKind,
    ImportOrExportKind, NodeId, ObjectExpression, ObjectProperty, ObjectPropertyKind,
    ObjectPropertyKindData, Program, PropertyKeyData, PropertyKind, Stmt, StmtData,
    SubRange, VariableKind,
};

/// Strings the plugin adds to the AST, added once per file.
#[derive(Default)]
pub(crate) struct Strings {
    added: Vec<(&'static str, AstUtf8)>,
}

impl Strings {
    pub fn get(&mut self, ast: &mut Ast<'_>, value: &'static str) -> AstUtf8 {
        if let Some(&(_, id)) = self.added.iter().find(|(added, _)| *added == value) {
            return id;
        }

        let id = ast.add_utf8(value);
        self.added.push((value, id));
        id
    }
}

/// `_effector$name`, or with a suffix if the source has that.
///
/// `swc_core` makes these private identifiers, which SWC's hygiene renames
/// if they clash. swc-next has no hygiene for plugins.
pub(crate) fn unique_name(ast: &mut Ast<'_>, name: &str) -> AstUtf8 {
    let source = ast.source();
    let base = format!("{UNIQUE_PREFIX}{name}");
    let mut unique = base.clone();
    let mut suffix = 0;

    while source.contains(&unique) {
        suffix += 1;
        unique = format!("{base}{suffix}");
    }

    ast.add_utf8(&unique)
}

pub(crate) fn prop(ast: &mut Ast<'_>, key: AstUtf8, value: Expr) -> ObjectPropertyKind {
    let key = ast.property_key_identifier_name(DUMMY_SP, key);

    ast.object_property_kind_object_property(
        DUMMY_SP,
        key,
        value,
        PropertyKind::Init,
        false,
        false,
        false,
    )
}

pub(crate) fn string(ast: &mut Ast<'_>, value: AstWtf8) -> Expr {
    ast.expr_string_literal(DUMMY_SP, value, AstUtf8::EMPTY)
}

pub(crate) fn number(ast: &mut Ast<'_>, value: usize) -> Expr {
    ast.expr_numeric_literal(DUMMY_SP, value as f64, None)
}

pub(crate) fn object(
    ast: &mut Ast<'_>,
    props: impl IntoIterator<Item = ObjectPropertyKind>,
) -> Expr {
    let props = ast.add_sub_range(props);

    ast.expr_object_expression(DUMMY_SP, props)
}

pub(crate) fn ident(ast: &mut Ast<'_>, name: AstUtf8) -> Expr {
    ast.expr_identifier_reference(DUMMY_SP, name)
}

pub(crate) fn member(ast: &mut Ast<'_>, object: Expr, property: AstUtf8) -> Expr {
    let property = ast.property_key_identifier_name(DUMMY_SP, property);

    ast.expr_member_expression(DUMMY_SP, object, property, false, false)
}

pub(crate) fn call(
    ast: &mut Ast<'_>,
    callee: Expr,
    args: impl IntoIterator<Item = Argument>,
) -> CallExpression {
    let args = ast.add_sub_range(args);

    ast.call_expression(DUMMY_SP, callee, None, args, false, false)
}

/// `() => body`.
pub(crate) fn arrow(ast: &mut Ast<'_>, body: Expr) -> Expr {
    let params = ast.formal_parameters(
        DUMMY_SP,
        SubRange::empty(),
        None,
        FormalParameterKind::ArrowFormalParameters,
    );

    ast.expr_arrow_function_expression(
        DUMMY_SP,
        true,
        false,
        None,
        params,
        None,
        ArrowFunctionBody::Expr(body),
    )
}

/// `import { imported as local, ... } from "effector"`.
pub(crate) fn import_from_effector(
    ast: &mut Ast<'_>,
    strings: &mut Strings,
    specifiers: &[(&'static str, AstUtf8)],
) -> Stmt {
    let specifiers: Vec<_> = specifiers
        .iter()
        .map(|&(imported, local)| {
            let imported = strings.get(ast, imported);
            let imported = ast.module_export_name_identifier_name(DUMMY_SP, imported);
            let local: BindingIdentifier = ast.binding_identifier(DUMMY_SP, local);

            ast.import_declaration_specifier_import_specifier(
                DUMMY_SP,
                imported,
                local,
                ImportOrExportKind::Value,
            )
        })
        .collect();
    let specifiers = ast.add_sub_range(specifiers);
    let source = strings.get(ast, "effector");
    let source = ast.string_literal(DUMMY_SP, source.into(), AstUtf8::EMPTY);

    ast.stmt_import_declaration(
        DUMMY_SP,
        specifiers,
        source,
        SubRange::empty(),
        None,
        ImportOrExportKind::Value,
    )
}

/// `const name = init`.
pub(crate) fn const_declaration(ast: &mut Ast<'_>, name: AstUtf8, init: Expr) -> Stmt {
    let id = ast.binding_pattern_binding_identifier(DUMMY_SP, name);
    let declarator = ast.variable_declarator(DUMMY_SP, id, None, Some(init), false);
    let declarators = ast.add_sub_range([declarator]);
    let declaration =
        ast.decl_variable_declaration(DUMMY_SP, VariableKind::Const, declarators, false);

    Stmt::Declaration(declaration)
}

/// Puts `statements` in the program's body before its first import or
/// export, or first if it has none: `swc_core` puts its imports before the
/// first `ModuleDecl`. TypeScript's `import x = require()` and `export =`
/// are not counted, as SWC hosts strip TypeScript before running plugins.
pub(crate) fn insert_before_imports(
    ast: &mut Ast<'_>,
    program: Program,
    statements: &[Stmt],
) {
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
            )
        })
        .unwrap_or(0);

    let (before, after) = body.split_at(at);
    let body = ast.add_sub_range(
        before
            .iter()
            .chain(statements)
            .chain(after)
            .copied()
            .collect::<Vec<_>>(),
    );
    program.set_body(ast, body);
}

pub(crate) fn push_statement(ast: &mut Ast<'_>, program: Program, statement: Stmt) {
    let body: Vec<_> = program
        .body(ast)
        .iter()
        .map(|id| ast.get_node_in_sub_range(id))
        .chain([statement])
        .collect();
    let body = ast.add_sub_range(body);
    program.set_body(ast, body);
}

pub(crate) fn push_argument(ast: &mut Ast<'_>, node: CallExpression, arg: Argument) {
    let args: Vec<_> = node
        .arguments(ast)
        .iter()
        .map(|id| ast.get_node_in_sub_range(id))
        .chain([arg])
        .collect();
    let args = ast.add_sub_range(args);
    node.set_arguments(ast, args);
}

/// The argument at `index`, if there is one and it is not spread.
pub(crate) fn argument(
    ast: &Ast<'_>,
    node: CallExpression,
    index: usize,
) -> Option<Expr> {
    let arg = node.arguments(ast).get_node(ast, index)?;

    match ast.argument_data(arg) {
        swc_next_ecma_ast::ArgumentData::Expr(expr) => Some(expr),
        swc_next_ecma_ast::ArgumentData::SpreadElement(_) => None,
    }
}

pub(crate) fn as_object(ast: &Ast<'_>, expr: Expr) -> Option<ObjectExpression> {
    match ast.expr_data(expr) {
        ExprData::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

/// `TryKeyOf` for `Prop`: the key of `a: ...`, `"a": ...` and `a`.
pub(crate) fn property_key<'ast>(
    ast: &Ast<'ast>,
    property: ObjectProperty,
) -> Option<&'ast str> {
    if property.kind(ast) != PropertyKind::Init
        || property.method(ast)
        || property.computed(ast)
    {
        return None;
    }

    match ast.property_key_data(property.key(ast)) {
        PropertyKeyData::IdentifierName(key) => Some(ast.get_utf8(key.name(ast))),
        PropertyKeyData::Expr(key) => match ast.expr_data(key) {
            ExprData::StringLiteral(key) => ast.get_wtf8(key.value(ast)).as_str(),
            _ => None,
        },
    }
}

pub(crate) fn has_key(ast: &Ast<'_>, object: ObjectExpression, key: &str) -> bool {
    object.properties(ast).iter().any(|id| {
        match ast.object_property_kind_data(ast.get_node_in_sub_range(id)) {
            ObjectPropertyKindData::ObjectProperty(property) => {
                property_key(ast, property) == Some(key)
            }
            ObjectPropertyKindData::SpreadElement(_) => false,
        }
    })
}

/// Marks the calls of an optional chain that come after its first `?.`.
/// `swc_core` parses these as `OptCall`s, not `CallExpr`s, so its visitors
/// treat them differently.
pub(crate) fn mark_optional_calls(
    ast: &Ast<'_>,
    chain: ChainExpression,
    optional_calls: &mut HashSet<NodeId>,
) {
    let mut links = Vec::new();
    let mut node = chain.expression(ast);

    loop {
        match ast.expr_data(node) {
            ExprData::CallExpression(call) => {
                links.push((Some(call), call.optional(ast)));
                node = call.callee(ast);
            }
            ExprData::MemberExpression(member) => {
                links.push((None, member.optional(ast)));
                node = member.object(ast);
            }
            ExprData::TsNonNullExpression(non_null) => node = non_null.expression(ast),
            _ => break,
        }
    }

    // From the innermost link out: all after an optional one are optional.
    let mut optional = false;

    for (call, link_optional) in links.into_iter().rev() {
        optional |= link_optional;

        if optional && let Some(call) = call {
            optional_calls.insert(call.node_id());
        }
    }
}
