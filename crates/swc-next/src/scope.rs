//! Which binding a name refers to, as SWC's `resolver` tells `swc_core`
//! plugins. swc-next gives plugins no scope information, so names are
//! resolved lexically here: a name refers to the program's import of it
//! unless a scope around the reference declares it too.

use std::collections::{HashMap, HashSet};

use swc_next_ecma_ast::{
    ArrowFunctionExpression, Ast, AstUtf8, BindingPattern, BindingPatternData,
    BlockStatement, CatchClause, Class, ClassType, Decl, DeclData,
    ExportDefaultDeclarationKindData, ForInStatement, ForOfStatement, ForStatement,
    ForStatementInitData, ForStatementLeftData, FormalParameter, FormalParameterItemData,
    FormalParameterPattern, FormalParameterPatternData, FormalParameters, Function,
    FunctionBody, FunctionType, NodeId, StaticBlock, Stmt, StmtData, SubRange,
    SwitchStatement, TsModuleBlock, TsModuleName, TsModuleNameData,
    TsQualifiedNameLeftData, VariableDeclaration, VariableKind,
};

/// A node that declares names for the code inside it. The program is not
/// one: what it declares is what the names are compared with.
#[derive(Clone, Copy)]
pub(crate) enum Scope {
    /// The parameters, and the name of a function expression. SWC resolves
    /// parameters' default values outside the body.
    Function(Function),
    Arrow(ArrowFunctionExpression),
    /// The `var`s and the block-scoped declarations of a function.
    Body(FunctionBody),
    Block(BlockStatement),
    StaticBlock(StaticBlock),
    TsModuleBlock(TsModuleBlock),
    Catch(CatchClause),
    /// The cases only: SWC resolves the discriminant outside.
    Switch(SwitchStatement),
    For(ForStatement),
    ForIn(ForInStatement),
    ForOf(ForOfStatement),
    /// The name of a class expression.
    Class(Class),
}

impl Scope {
    fn key(self) -> NodeId {
        match self {
            Self::Function(node) => node.node_id(),
            Self::Arrow(node) => node.node_id(),
            Self::Body(node) => node.node_id(),
            Self::Block(node) => node.node_id(),
            Self::StaticBlock(node) => node.node_id(),
            Self::TsModuleBlock(node) => node.node_id(),
            Self::Catch(node) => node.node_id(),
            Self::Switch(node) => node.node_id(),
            Self::For(node) => node.node_id(),
            Self::ForIn(node) => node.node_id(),
            Self::ForOf(node) => node.node_id(),
            Self::Class(node) => node.node_id(),
        }
    }
}

/// Visitor methods that push a scope for the node's children, in a visitor
/// whose `matcher` has the `Scopes`:
/// `scoped_visits!(visit_mut_block_statement(BlockStatement) => Block)`.
macro_rules! scoped_visits {
    ($($method:ident($node:ident) => $scope:ident),+ $(,)?) => {
        $(
            fn $method(
                &mut self,
                node: swc_next_ecma_ast::$node,
            ) -> Option<swc_next_ecma_ast::$node> {
                self.matcher.scopes.push($crate::scope::Scope::$scope(node));
                let result = node.visit_mut_children_with(self);
                self.matcher.scopes.pop();
                result
            }
        )+
    };
}

pub(crate) use scoped_visits;

/// The scopes around the node being visited.
pub(crate) struct Scopes<'ast> {
    stack:    Vec<Scope>,
    /// The names that matter: what the program imports from effector and
    /// factories. Other names are not looked for.
    tracked:  HashSet<&'ast str>,
    /// The tracked names each scope declares, found when first needed.
    declared: HashMap<NodeId, Vec<&'ast str>>,
}

impl<'ast> Scopes<'ast> {
    pub fn new(tracked: HashSet<&'ast str>) -> Self {
        Self { stack: Vec::new(), tracked, declared: HashMap::new() }
    }

    pub fn push(&mut self, scope: Scope) {
        self.stack.push(scope);
    }

    pub fn pop(&mut self) {
        self.stack.pop();
    }

    /// Whether a scope around the current node declares `name`, so that it
    /// does not refer to the program's binding of it.
    pub fn shadows(&mut self, ast: &Ast<'ast>, name: &str) -> bool {
        if !self.tracked.contains(name) {
            return false;
        }

        let Self { stack, tracked, declared } = self;

        stack.iter().rev().any(|&scope| {
            declared
                .entry(scope.key())
                .or_insert_with(|| {
                    let mut names = Names { ast, tracked, found: Vec::new() };
                    names.scope(scope);
                    names.found
                })
                .contains(&name)
        })
    }
}

/// Collects the tracked names that a scope declares.
struct Names<'a, 'ast> {
    ast:     &'a Ast<'ast>,
    tracked: &'a HashSet<&'ast str>,
    found:   Vec<&'ast str>,
}

impl<'ast> Names<'_, 'ast> {
    fn add(&mut self, name: AstUtf8) {
        let name = self.ast.get_utf8(name);

        if self.tracked.contains(name) {
            self.found.push(name);
        }
    }

    fn scope(&mut self, scope: Scope) {
        let ast = self.ast;

        match scope {
            Scope::Function(node) => {
                self.params(node.params(ast));

                if node.function_type(ast) == FunctionType::FunctionExpression
                    && let Some(id) = node.id(ast)
                {
                    self.add(id.name(ast));
                }
            }
            Scope::Arrow(node) => self.params(node.params(ast)),
            Scope::Body(node) => self.statements(node.body(ast), true),
            Scope::Block(node) => self.statements(node.body(ast), false),
            Scope::StaticBlock(node) => self.statements(node.body(ast), true),
            Scope::TsModuleBlock(node) => self.statements(node.body(ast), true),
            Scope::Catch(node) => {
                if let Some(param) = node.param(ast) {
                    self.pattern(param);
                }
            }
            Scope::Switch(node) => {
                for id in node.cases(ast).iter() {
                    let case = ast.get_node_in_sub_range(id);
                    self.statements(case.consequent(ast), false);
                }
            }
            Scope::For(node) => {
                if let Some(init) = node.init(ast)
                    && let ForStatementInitData::VariableDeclaration(declaration) =
                        ast.for_statement_init_data(init)
                {
                    self.lexical_variables(declaration);
                }
            }
            Scope::ForIn(node) => {
                if let ForStatementLeftData::VariableDeclaration(declaration) =
                    ast.for_statement_left_data(node.left(ast))
                {
                    self.lexical_variables(declaration);
                }
            }
            Scope::ForOf(node) => {
                if let ForStatementLeftData::VariableDeclaration(declaration) =
                    ast.for_statement_left_data(node.left(ast))
                {
                    self.lexical_variables(declaration);
                }
            }
            Scope::Class(node) => {
                if node.class_type(ast) == ClassType::ClassExpression
                    && let Some(id) = node.id(ast)
                {
                    self.add(id.name(ast));
                }
            }
        }
    }

    /// The block-scoped declarations of `statements`, and their `var`s
    /// anywhere but in nested functions if `vars`.
    fn statements(&mut self, statements: SubRange<Stmt>, vars: bool) {
        for id in statements.iter() {
            let statement = self.ast.get_node_in_sub_range(id);
            self.lexical(statement);

            if vars {
                self.vars(statement);
            }
        }
    }

    fn lexical(&mut self, statement: Stmt) {
        let ast = self.ast;

        match ast.stmt_data(statement) {
            StmtData::Declaration(declaration) => self.declaration(declaration),
            StmtData::ExportNamedDeclaration(export) => {
                if let Some(declaration) = export.declaration(ast) {
                    self.declaration(declaration);
                }
            }
            StmtData::ExportDefaultDeclaration(export) => {
                let id = match ast
                    .export_default_declaration_kind_data(export.declaration(ast))
                {
                    ExportDefaultDeclarationKindData::Function(node) => node.id(ast),
                    ExportDefaultDeclarationKindData::Class(node) => node.id(ast),
                    ExportDefaultDeclarationKindData::TsFunction(node) => node.id(ast),
                    _ => None,
                };

                if let Some(id) = id {
                    self.add(id.name(ast));
                }
            }
            _ => {}
        }
    }

    fn declaration(&mut self, declaration: Decl) {
        let ast = self.ast;

        let id = match ast.decl_data(declaration) {
            DeclData::VariableDeclaration(declaration) => {
                self.lexical_variables(declaration);
                None
            }
            DeclData::Function(node) => node.id(ast),
            DeclData::Class(node) => node.id(ast),
            DeclData::TsFunction(node) => node.id(ast),
            DeclData::TsEnumDeclaration(node) => Some(node.id(ast)),
            DeclData::TsImportEqualsDeclaration(node) => Some(node.id(ast)),
            DeclData::TsModuleDeclaration(node) => {
                // `namespace A.B {}` declares `A`.
                let mut name = node.id(ast);

                loop {
                    match ast.ts_module_name_data(name) {
                        TsModuleNameData::BindingIdentifier(id) => break Some(id),
                        TsModuleNameData::TsQualifiedName(qualified) => {
                            match ast.ts_qualified_name_left_data(qualified.left(ast)) {
                                TsQualifiedNameLeftData::IdentifierReference(id) => {
                                    self.add(id.name(ast));
                                    break None;
                                }
                                TsQualifiedNameLeftData::TsQualifiedName(left) => {
                                    name = TsModuleName::TsQualifiedName(left);
                                }
                                _ => break None,
                            }
                        }
                        TsModuleNameData::StringLiteral(_) => break None,
                    }
                }
            }
            _ => None,
        };

        if let Some(id) = id {
            self.add(id.name(ast));
        }
    }

    fn lexical_variables(&mut self, declaration: VariableDeclaration) {
        if declaration.kind(self.ast) != VariableKind::Var {
            self.declarators(declaration);
        }
    }

    fn declarators(&mut self, declaration: VariableDeclaration) {
        let ast = self.ast;

        for id in declaration.declarators(ast).iter() {
            self.pattern(ast.get_node_in_sub_range(id).id(ast));
        }
    }

    /// `var`s in `statement`, but in nested functions, classes and
    /// namespaces.
    fn vars(&mut self, statement: Stmt) {
        let ast = self.ast;

        match ast.stmt_data(statement) {
            StmtData::Declaration(declaration) => self.var_declaration(declaration),
            StmtData::ExportNamedDeclaration(export) => {
                if let Some(declaration) = export.declaration(ast) {
                    self.var_declaration(declaration);
                }
            }
            StmtData::BlockStatement(block) => self.var_statements(block.body(ast)),
            StmtData::IfStatement(node) => {
                self.vars(node.consequent(ast));

                if let Some(alternate) = node.alternate(ast) {
                    self.vars(alternate);
                }
            }
            StmtData::ForStatement(node) => {
                if let Some(init) = node.init(ast)
                    && let ForStatementInitData::VariableDeclaration(declaration) =
                        ast.for_statement_init_data(init)
                {
                    self.var_variables(declaration);
                }

                self.vars(node.body(ast));
            }
            StmtData::ForInStatement(node) => {
                if let ForStatementLeftData::VariableDeclaration(declaration) =
                    ast.for_statement_left_data(node.left(ast))
                {
                    self.var_variables(declaration);
                }

                self.vars(node.body(ast));
            }
            StmtData::ForOfStatement(node) => {
                if let ForStatementLeftData::VariableDeclaration(declaration) =
                    ast.for_statement_left_data(node.left(ast))
                {
                    self.var_variables(declaration);
                }

                self.vars(node.body(ast));
            }
            StmtData::WhileStatement(node) => self.vars(node.body(ast)),
            StmtData::DoWhileStatement(node) => self.vars(node.body(ast)),
            StmtData::LabeledStatement(node) => self.vars(node.body(ast)),
            StmtData::WithStatement(node) => self.vars(node.body(ast)),
            StmtData::TryStatement(node) => {
                self.var_statements(node.block(ast).body(ast));

                if let Some(handler) = node.handler(ast) {
                    self.var_statements(handler.body(ast).body(ast));
                }

                if let Some(finalizer) = node.finalizer(ast) {
                    self.var_statements(finalizer.body(ast));
                }
            }
            StmtData::SwitchStatement(node) => {
                for id in node.cases(ast).iter() {
                    let case = ast.get_node_in_sub_range(id);
                    self.var_statements(case.consequent(ast));
                }
            }
            _ => {}
        }
    }

    fn var_statements(&mut self, statements: SubRange<Stmt>) {
        for id in statements.iter() {
            self.vars(self.ast.get_node_in_sub_range(id));
        }
    }

    fn var_declaration(&mut self, declaration: Decl) {
        if let DeclData::VariableDeclaration(declaration) =
            self.ast.decl_data(declaration)
        {
            self.var_variables(declaration);
        }
    }

    fn var_variables(&mut self, declaration: VariableDeclaration) {
        if declaration.kind(self.ast) == VariableKind::Var {
            self.declarators(declaration);
        }
    }

    fn params(&mut self, params: FormalParameters) {
        let ast = self.ast;

        for id in params.items(ast).iter() {
            let parameter =
                match ast.formal_parameter_item_data(ast.get_node_in_sub_range(id)) {
                    FormalParameterItemData::FormalParameter(parameter) => parameter,
                    FormalParameterItemData::TsParameterProperty(property) => {
                        property.parameter(ast)
                    }
                };

            self.parameter(parameter);
        }

        if let Some(rest) = params.rest(ast) {
            self.parameter_pattern(rest.argument(ast));
        }
    }

    fn parameter(&mut self, parameter: FormalParameter) {
        self.parameter_pattern(parameter.pattern(self.ast));
    }

    fn parameter_pattern(&mut self, pattern: FormalParameterPattern) {
        let ast = self.ast;

        match ast.formal_parameter_pattern_data(pattern) {
            FormalParameterPatternData::BindingIdentifier(id) => self.add(id.name(ast)),
            FormalParameterPatternData::ArrayPattern(node) => {
                self.pattern(BindingPattern::ArrayPattern(node))
            }
            FormalParameterPatternData::ObjectPattern(node) => {
                self.pattern(BindingPattern::ObjectPattern(node))
            }
        }
    }

    fn pattern(&mut self, pattern: BindingPattern) {
        let ast = self.ast;

        match ast.binding_pattern_data(pattern) {
            BindingPatternData::BindingIdentifier(id) => self.add(id.name(ast)),
            BindingPatternData::AssignmentPattern(node) => self.pattern(node.left(ast)),
            BindingPatternData::BindingRestElement(node) => {
                self.pattern(node.argument(ast))
            }
            BindingPatternData::ArrayPattern(node) => {
                for id in node.elements(ast).iter() {
                    if let Some(element) = ast.get_node_in_sub_range(id) {
                        self.pattern(element);
                    }
                }

                if let Some(rest) = node.rest(ast) {
                    self.pattern(rest.argument(ast));
                }
            }
            BindingPatternData::ObjectPattern(node) => {
                for id in node.properties(ast).iter() {
                    self.pattern(ast.get_node_in_sub_range(id).value(ast));
                }

                if let Some(rest) = node.rest(ast) {
                    self.pattern(rest.argument(ast));
                }
            }
            BindingPatternData::SimpleAssignmentTarget(_) => {}
        }
    }
}
