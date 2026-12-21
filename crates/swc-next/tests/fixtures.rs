//! Runs the `swc_core` plugin's fixtures through this crate and compares the
//! results with their `output.js`, printing both with swc-next.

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

/// Bindings that SWC's hygiene renamed in `output.js`, as `(renamed,
/// original)`. It runs after plugins in SWC hosts; swc-next has none.
const RENAMED: [(&str, &[(&str, &str)]); 5] = [
    ("imports/shadowed", &[("createStore1", "createStore")]),
    ("operators/attach", &[("attach1", "attach")]),
    ("operators/split", &[("split1", "split")]),
    ("store/reference", &[("createStore1", "createStore")]),
    (
        "view/force_scope/use_store_map/push",
        &[("b1", "b"), ("c1", "c")],
    ),
];

#[derive(Deserialize)]
struct TestConfig {
    __file: Option<String>,
}

fn parse<'a>(allocator: &'a Allocator, name: &str, source: &'a str) -> AstCtx<'a> {
    let options = Options { lang: Lang::from_path(name), ..Options::default() };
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
fn normalize(name: &str, code: &str) -> String {
    let allocator = Allocator::new();
    let mut ctx = parse(&allocator, name, code);
    let program = ctx.root_program();

    // SAFETY: The visitor only uses handles from this AST.
    program.visit_mut_with(&mut Normalize { ast: unsafe { ctx.ast_mut() } });

    print(&mut ctx)
}

fn transform(input: &str, config: &Config, file: &File) -> String {
    let allocator = Allocator::new();
    let mut ctx = parse(&allocator, file.name, input);

    // SAFETY: The plugin only uses handles from this AST.
    effector(unsafe { ctx.ast_mut() }, config, file);

    print(&mut ctx)
}

/// Gives renamed identifiers in `code` their names back.
fn unrename(code: &str, renamed: &[(&str, &str)]) -> String {
    let is_identifier = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    let mut result = String::with_capacity(code.len());
    let mut rest = code;

    while let Some(start) = rest.find(is_identifier) {
        result.push_str(&rest[..start]);
        rest = &rest[start..];

        let end = rest.find(|c| !is_identifier(c)).unwrap_or(rest.len());
        let word = &rest[..end];
        let original = renamed.iter().find(|(renamed, _)| *renamed == word);
        result.push_str(original.map_or(word, |(_, original)| original));
        rest = &rest[end..];
    }

    result.push_str(rest);
    result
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

        if config.check().is_err() {
            continue;
        }

        let input = fs::read_to_string(find_input(dir)).unwrap();
        let expected = fs::read_to_string(dir.join("output.js")).unwrap();
        let path = test.__file.as_deref().unwrap_or("input.js");

        let expected = match RENAMED.iter().find(|(fixture, _)| *fixture == name) {
            Some((_, renamed)) => unrename(&expected, renamed),
            None => expected,
        };

        let file = File { name: "input.js", path };
        let actual = normalize(file.name, &transform(&input, &config, &file));
        let expected = normalize(file.name, &expected);

        if actual == expected {
            passed += 1;
        } else {
            failed.push((name, expected, actual));
        }
    }

    for (name, expected, actual) in &failed {
        eprintln!("--- {name}");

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

    eprintln!("{passed} match, {} do not", failed.len());
    assert!(failed.is_empty());
}

/// SWC hosts strip TypeScript before plugins run: by then `export =` is a
/// `module.exports` assignment at the end, and `import x = require()` a
/// variable, so `withFactory` is imported before the first ES import.
/// `@swc/core` 1.16.2 gives this, with those two lines stripped, but with
/// `sid: "6i5taswf"`: ahash hashes SIDs otherwise in Wasm than natively.
#[test]
fn typescript_imports() {
    // Not indented, as the SID hashes the line and column of the call.
    let input = r#"const first = 1;
export = first;
import fs = require("fs");
fs.readFileSync;
import { createQuery } from "@farfetched/core";
createQuery();
"#;
    let expected = r#"
        const first = 1;
        export = first;
        import fs = require("fs");
        fs.readFileSync;
        import { withFactory as _effector$factory } from "effector";
        import { createQuery } from "@farfetched/core";
        _effector$factory({
            sid: "d9lkjqa7",
            method: "createQuery",
            fn: () => createQuery()
        });
    "#;
    let config: Config = serde_json::from_str("{}").unwrap();
    let file = File { name: "input.ts", path: "input.ts" };

    assert_eq!(
        normalize(file.name, &transform(input, &config, &file)),
        normalize(file.name, expected)
    );
}
