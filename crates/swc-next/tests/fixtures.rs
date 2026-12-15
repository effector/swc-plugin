//! Runs the `swc_core` plugin's fixtures through this crate and compares the
//! results with their `output.js`, printing both with swc-next. Fixtures for
//! HMR and force-scope, which this crate does not port, are skipped.

use std::{
    fs,
    path::{Path, PathBuf},
};

use effector_plugin_core::Config;
use effector_swc_next_plugin::{File, effector};
use serde::Deserialize;
use swc_next_allocator::Allocator;
use swc_next_ecma_ast::{
    Ast, AstCtx, AstUtf8, Lang, NumericLiteral, Severity, StringLiteral, VisitMut,
    VisitMutWith,
};
use swc_next_ecma_codegen::{Options as GeneratorOptions, generate};
use swc_next_ecma_parser::{NoTokenParserConfig, Options, Parser};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures");

/// Fixtures where a local binding shadows an import from effector. swc-next
/// gives plugins no scope information, so this crate takes the binding for
/// the import, and `swc_core`'s hygiene renames the binding in `output.js`.
const SHADOWED: [&str; 3] = ["operators/attach", "operators/split", "store/reference"];

#[derive(Deserialize)]
struct TestConfig {
    __file: Option<String>,
}

fn parse<'a>(allocator: &'a Allocator, source: &'a str) -> AstCtx<'a> {
    let options = Options { lang: Lang::from_path("input.js"), ..Options::default() };
    let parsed = Parser::init(allocator, source, options, NoTokenParserConfig).parse();

    assert!(
        parsed
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != Severity::Error),
        "{:?}",
        parsed.diagnostics
    );

    parsed.ast
}

fn print(ctx: &mut AstCtx<'_>) -> String {
    // SAFETY: Clearing comments leaves AST handles valid.
    unsafe { ctx.ast_mut() }.clear_attached_comments();

    generate(
        ctx,
        GeneratorOptions { comments: false, ..GeneratorOptions::default() },
    )
    .code
}

/// Drops how literals were written, such as their quotes.
struct Normalize<'a, 'ast> {
    ast: &'a mut Ast<'ast>,
}

impl<'ast> VisitMut<'ast> for Normalize<'_, 'ast> {
    fn ast(&mut self) -> &mut Ast<'ast> {
        self.ast
    }

    fn visit_mut_string_literal(&mut self, node: StringLiteral) -> Option<StringLiteral> {
        node.set_raw(self.ast, AstUtf8::EMPTY);
        None
    }

    fn visit_mut_numeric_literal(
        &mut self,
        node: NumericLiteral,
    ) -> Option<NumericLiteral> {
        node.set_raw(self.ast, None);
        None
    }
}

/// The code as swc-next prints it.
fn normalize(code: &str) -> String {
    let allocator = Allocator::new();
    let mut ctx = parse(&allocator, code);
    let program = ctx.root_program();

    // SAFETY: The visitor only uses handles from this AST.
    program.visit_mut_with(&mut Normalize { ast: unsafe { ctx.ast_mut() } });

    print(&mut ctx)
}

fn transform(input: &str, config: &Config, path: &str) -> String {
    let allocator = Allocator::new();
    let mut ctx = parse(&allocator, input);
    let file = File { name: "input.js", path };

    // SAFETY: The plugin only uses handles from this AST.
    effector(unsafe { ctx.ast_mut() }, config, &file);

    print(&mut ctx)
}

fn find_input(dir: &Path) -> PathBuf {
    dir.ancestors()
        .map(|dir| dir.join("input.js"))
        .find(|path| path.exists())
        .expect("`input.js` should be in the tree")
}

fn configs(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();

        if path.is_dir() {
            configs(&path, found);
        } else if path.file_name().is_some_and(|name| name == "config.json") {
            found.push(path);
        }
    }
}

#[test]
fn fixtures() {
    let mut found = Vec::new();
    configs(Path::new(FIXTURES), &mut found);
    found.sort();

    let mut failed = Vec::new();
    let mut passed = 0;

    for config_path in found {
        let dir = config_path.parent().unwrap();
        let name = dir.strip_prefix(FIXTURES).unwrap().display().to_string();
        let raw = fs::read_to_string(&config_path).unwrap();
        let config: Config = serde_json::from_str(&raw).unwrap();
        let test: TestConfig = serde_json::from_str(&raw).unwrap();

        if config.check().is_err()
            || config.hmr.enabled()
            || config.force_scope.hooks()
            || config.force_scope.reflect()
        {
            continue;
        }

        let input = fs::read_to_string(find_input(dir)).unwrap();
        let expected = fs::read_to_string(dir.join("output.js")).unwrap();
        let path = test.__file.as_deref().unwrap_or("input.js");

        let actual = normalize(&transform(&input, &config, path));
        let expected = normalize(&expected);

        if (actual == expected) != SHADOWED.contains(&name.as_str()) {
            passed += 1;
        } else {
            failed.push((name, expected, actual));
        }
    }

    for (name, expected, actual) in &failed {
        eprintln!("--- {name}");

        if expected == actual {
            eprintln!("matches, but is in `SHADOWED`");
            continue;
        }

        for (line, (expected, actual)) in expected.lines().zip(actual.lines()).enumerate()
        {
            if expected != actual {
                eprintln!(
                    "line {}:\n  expected: {expected}\n  actual:   {actual}",
                    line + 1
                );
                break;
            }
        }

        if expected.lines().count() != actual.lines().count() {
            eprintln!(
                "  {} lines expected, {} printed",
                expected.lines().count(),
                actual.lines().count()
            );
        }
    }

    eprintln!("{passed} as expected, {} not", failed.len());
    assert!(failed.is_empty());
}
