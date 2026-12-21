use effector_plugin_core::UNIQUE_PREFIX;
use swc_core::ecma::{ast::Ident, utils::private_ident};

pub(crate) struct UniqueId;

impl UniqueId {
    pub fn ident(name: &str) -> Ident {
        let id = UNIQUE_PREFIX.to_owned();
        private_ident!(id + name)
    }
}
