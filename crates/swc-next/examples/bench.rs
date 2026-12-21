//! Times the plugin in swc-next, natively and as Wasm in swc-next's plugin
//! runtime, and checks that both give the same output but for SIDs, which
//! ahash hashes otherwise on 64-bit targets than in Wasm.
//!
//! ```sh
//! cargo rustc -Zbuild-std=std,panic_abort --release --lib --crate-type cdylib \
//!     --target wasm32-unknown-unknown -- \
//!     -Clink-arg=--shared -Clink-arg=-Bsymbolic \
//!     -Clink-arg=--export-if-defined=__wasm_call_ctors
//! cargo run --release --example bench --features bench -- \
//!     target/wasm32-unknown-unknown/release/effector_swc_next_plugin.wasm FILE...
//! ```
//!
//! Prints, for each file, the median time of the plugin's step: the time to
//! parse and print is the same with either and is left out.

use std::{env, fs, hint::black_box, path::Path, time::Instant};

use anyhow::{Context, Result, ensure};
use serde_json::json;
use swc_next::js::wasm_plugin::WasmPluginRuntime;
use swc_next_allocator::Allocator;
use swc_next_ecma_ast::{AstCtx, Lang, Severity};
use swc_next_ecma_codegen::{Options as GeneratorOptions, generate};
use swc_next_ecma_parser::{NoTokenParserConfig, Options, Parser};

const WARMUP: usize = 5;
const SAMPLES: usize = 30;

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let wasm = fs::read(args.next().context("expected the plugin's Wasm")?)?;
    let files: Vec<String> = args.collect();
    ensure!(!files.is_empty(), "expected files to transform");

    let runtime = WasmPluginRuntime::new(None)?;
    let start = Instant::now();
    // SAFETY: The caller passes a build of this crate.
    let module = unsafe { runtime.compile(&wasm) }?;
    let compile = start.elapsed();
    let start = Instant::now();
    let mut worker = module.instantiate()?;
    let instantiate = start.elapsed();

    let mut results = Vec::new();

    for path in &files {
        let source = fs::read_to_string(path)?;
        let name = Path::new(path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let options = Options { lang: Lang::from_path(&name), ..Options::default() };

        let (native, native_output) = time(&source, options, |ctx| {
            let allocator = ctx.with(|ast| ast.allocator());
            effector_swc_next_plugin::transform(allocator, ctx);
            Ok(())
        })?;
        let (wasm, wasm_output) = time(&source, options, |ctx| worker.transform(ctx))?;

        ensure!(
            without_sids(&native_output) == without_sids(&wasm_output),
            "{name}: native and Wasm output differ"
        );

        let units = native_output.matches("sid:").count();
        results.push(
            json!({ "file": name, "units": units, "nativeMs": native, "wasmMs": wasm }),
        );
    }

    println!(
        "{}",
        json!({
            "compileMs": compile.as_secs_f64() * 1e3,
            "instantiateMs": instantiate.as_secs_f64() * 1e3,
            "files": results,
        })
    );

    Ok(())
}

/// `code` with the value of each SID left out.
fn without_sids(code: &str) -> String {
    const SID: &str = "sid: \"";

    let mut kept = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(start) = rest.find(SID) {
        let value = start + SID.len();
        kept.push_str(&rest[..value]);
        rest = &rest[value..];
        rest = &rest[rest.find('"').unwrap_or(rest.len())..];
    }
    kept.push_str(rest);
    kept
}

/// The median time `transform` takes on the parsed file, and its output.
fn time(
    source: &str,
    options: Options,
    mut transform: impl FnMut(&mut AstCtx<'_>) -> Result<()>,
) -> Result<(f64, String)> {
    let mut output = String::new();
    let mut samples = Vec::with_capacity(SAMPLES);

    for round in 0..WARMUP + SAMPLES {
        let allocator = Allocator::new();
        let parsed =
            Parser::init(&allocator, source, options, NoTokenParserConfig).parse();
        ensure!(
            parsed
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != Severity::Error),
            "parser diagnostics: {:?}",
            parsed.diagnostics
        );

        let mut ctx = parsed.ast;
        let start = Instant::now();
        transform(&mut ctx)?;
        let elapsed = start.elapsed();

        if round >= WARMUP {
            samples.push(elapsed.as_secs_f64() * 1e3);
        }

        // SAFETY: Clearing comments leaves AST handles valid.
        unsafe { ctx.ast_mut() }.clear_attached_comments();
        output = generate(
            &ctx,
            GeneratorOptions { comments: false, ..GeneratorOptions::default() },
        )
        .code;
        black_box(output.len());
    }

    samples.sort_by(f64::total_cmp);
    Ok((samples[SAMPLES / 2], output))
}
