use std::rc::Rc;

use effector_plugin_core::{Config, is_factory_import, is_tracked_library, to_method};
use swc_core::ecma::{ast::*, visit::VisitMut};

use crate::{
    utils::Imported,
    visitors::{MutableState, VisitorMeta},
};

struct Analyzer {
    pub config: Rc<Config>,
    pub state:  MutableState,
    pub file:   String,
}

pub(crate) fn analyzer(meta: &VisitorMeta) -> impl VisitMut + use<> {
    Analyzer {
        config: meta.config.clone(),
        state:  meta.state.clone(),
        file:   meta.file.clone(),
    }
}

impl Analyzer {
    fn match_effector(&mut self, specifier: &ImportSpecifier) {
        let mut state = self.state.borrow_mut();

        match specifier {
            ImportSpecifier::Named(import) => {
                if let Some(method) = import.as_known().and_then(to_method) {
                    state.aliases.insert(import.local.to_id(), method);
                }
            }
            ImportSpecifier::Default(def) => state.import.def = Some(def.local.to_id()),
            ImportSpecifier::Namespace(star) => {
                state.import.star = Some(star.local.to_id())
            }
        }
    }

    fn match_factory(&mut self, specifier: &ImportSpecifier) {
        match specifier {
            ImportSpecifier::Named(ImportNamedSpecifier { local, .. })
            | ImportSpecifier::Default(ImportDefaultSpecifier { local, .. }) => {
                self.state.borrow_mut().factories.insert(local.to_id());
            }
            _ => (/* unsupported */),
        }
    }
}

impl VisitMut for Analyzer {
    fn visit_mut_import_decl(&mut self, node: &mut ImportDecl) {
        let import = node.src.value.to_string_lossy();

        if is_tracked_library(&import) {
            node.specifiers
                .iter()
                .for_each(|spec| self.match_effector(spec));
        };

        if is_factory_import(&self.config, &self.file, &import) {
            node.specifiers
                .iter()
                .for_each(|spec| self.match_factory(spec));
        };
    }
}
