//! A prototype of the plugin for swc-next's Wasm plugin API: the same
//! transforms as for `swc_core`, on swc-next's AST.
//!
//! swc-next gives a plugin neither a config nor the file's name, so the Wasm
//! entry uses fixed ones. See README.md for this and the other differences.

use effector_plugin_core::{Config, ForceScope, HotReplacement};
use swc_next_allocator::Allocator;
use swc_next_ecma_ast::{Ast, AstCtx, VisitMutWith};

use crate::{analyzer::analyze, hmr::HotModuleReplacer, identifier::UnitIdentifier};

mod analyzer;
mod build;
mod hmr;
mod identifier;
mod matcher;
mod scope;

/// What a `swc_core` host tells the plugin about the file.
pub struct File<'a> {
    /// The file name SWC's source map has, which SIDs and `loc` use.
    pub name: &'a str,
    /// The file relative to the working directory, which relative
    /// `factories` are resolved against.
    pub path: &'a str,
}

/// Runs the plugin on the program in `ast`.
pub fn effector(ast: &mut Ast<'_>, config: &Config, file: &File) {
    let program = ast.root_program();
    let imports = analyze(ast, program, config, file.path);

    let mut identifier = UnitIdentifier::new(ast, config, file.name, &imports);
    program.visit_mut_with(&mut identifier);
    let identified = identifier.finish(program);

    if config.hmr.enabled() {
        let mut replacer = HotModuleReplacer::new(ast, config.hmr.mode(), identified);
        program.visit_mut_with(&mut replacer);
        replacer.finish(program);
    }
}

#[cfg(target_arch = "wasm32")]
swc_next_ecma_ast::wasm_plugin!(transform);

/// The Wasm entry, with the config's defaults and a fixed file name.
pub fn transform<'a>(_allocator: &'a Allocator, ctx: &mut AstCtx<'a>) {
    let config = Config {
        add_names: true,
        add_loc: false,
        force_scope: ForceScope::Simple(false),
        debug_sids: false,
        hmr: HotReplacement::default(),
        factories: Vec::new(),
        transform_domain_methods: true,
    };
    let file = File { name: "input.js", path: "input.js" };

    // SAFETY: The plugin only uses handles from this AST.
    effector(unsafe { ctx.ast_mut() }, &config, &file);
}
