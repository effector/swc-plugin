use std::collections::{HashMap, HashSet};

use effector_plugin_core::{
    Config, EffectorMethod, is_factory_import, is_tracked_library, to_method,
};
use swc_next_ecma_ast::{
    Ast, ImportDeclarationSpecifierData, ModuleExportNameData, Program, StmtData,
};

/// The local names that effector's methods and factories are imported as.
/// swc-next gives a plugin no scope information: `Scopes` tells whether a
/// name refers to one of these.
#[derive(Default)]
pub(crate) struct Imports<'a> {
    pub methods:   HashMap<&'a str, EffectorMethod>,
    pub factories: HashSet<&'a str>,
    /// `import effector from "effector"`.
    pub default:   Option<&'a str>,
    /// `import * as effector from "effector"`.
    pub namespace: Option<&'a str>,
}

impl<'a> Imports<'a> {
    pub fn is_effector(&self, name: &str) -> bool {
        self.default == Some(name) || self.namespace == Some(name)
    }

    /// Every local name of the imports.
    pub fn names(&self) -> HashSet<&'a str> {
        self.methods
            .keys()
            .chain(&self.factories)
            .chain(&self.default)
            .chain(&self.namespace)
            .copied()
            .collect()
    }
}

pub(crate) fn analyze<'a>(
    ast: &Ast<'a>,
    program: Program,
    config: &Config,
    file: &str,
) -> Imports<'a> {
    let mut imports = Imports::default();

    for id in program.body(ast).iter() {
        let StmtData::ImportDeclaration(import) =
            ast.stmt_data(ast.get_node_in_sub_range(id))
        else {
            continue;
        };

        // `swc_core` reads it lossily; a lone surrogate names no library.
        let Some(source) = ast.get_wtf8(import.source(ast).value(ast)).as_str() else {
            continue;
        };

        let effector = is_tracked_library(source);
        let factory = is_factory_import(config, file, source);

        if !effector && !factory {
            continue;
        }

        for id in import.specifiers(ast).iter() {
            let specifier = ast.get_node_in_sub_range(id);

            match ast.import_declaration_specifier_data(specifier) {
                ImportDeclarationSpecifierData::ImportSpecifier(named) => {
                    let local = ast.get_utf8(named.local(ast).name(ast));

                    if effector {
                        let imported =
                            match ast.module_export_name_data(named.imported(ast)) {
                                ModuleExportNameData::IdentifierName(name) => {
                                    Some(ast.get_utf8(name.name(ast)))
                                }
                                ModuleExportNameData::StringLiteral(name) => {
                                    ast.get_wtf8(name.value(ast)).as_str()
                                }
                            };

                        if let Some(method) = imported.and_then(to_method) {
                            imports.methods.insert(local, method);
                        }
                    }

                    if factory {
                        imports.factories.insert(local);
                    }
                }
                ImportDeclarationSpecifierData::ImportDefaultSpecifier(default) => {
                    let local = ast.get_utf8(default.local(ast).name(ast));

                    if effector {
                        imports.default = Some(local);
                    }

                    if factory {
                        imports.factories.insert(local);
                    }
                }
                ImportDeclarationSpecifierData::ImportNamespaceSpecifier(namespace) => {
                    if effector {
                        imports.namespace =
                            Some(ast.get_utf8(namespace.local(ast).name(ast)));
                    }
                }
            }
        }
    }

    imports
}
