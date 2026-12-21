# effector-swc-next-plugin (prototype)

The plugin as a [swc-next](https://github.com/swc-project/swc-next) Wasm
plugin, built on `crates/core` like the `swc_core` front end in the
repository root. It ports the whole plugin: units and factories get the same
configs as from the published plugin, with the same SIDs when built as Wasm,
and force-scope and HMR change the same calls.

It is not published. It exists to measure the plugin on swc-next and to find
what swc-next's plugin API lacks for it.

## Building and testing

It has its own lockfile, so it is a workspace of its own, but it uses the
root's toolchain (in `rust-toolchain.toml`). SIDs are hashed with ahash, like
in the root crate, and ahash's output depends on the compiler and the target:
native builds, as in `cargo test`, give the SIDs in the fixtures, and Wasm
builds give the published plugin's. swc-next loads a Wasm plugin as a
position-independent shared module, which needs a std built for that, from
`rust-src`. In this directory:

```sh
cargo test                     # runs the repository's fixtures, see below
cargo rustc -Zbuild-std=std,panic_abort --release --lib --crate-type cdylib \
    --target wasm32-unknown-unknown -- \
    -Clink-arg=--shared -Clink-arg=-Bsymbolic \
    -Clink-arg=--export-if-defined=__wasm_call_ctors
cargo run --release --example bench --features bench -- \
    target/wasm32-unknown-unknown/release/effector_swc_next_plugin.wasm FILE...
```

`tests/fixtures.rs` runs the fixtures in `../../tests/fixtures`, and compares
the result with their `output.js` once swc-next has parsed and printed both.
All 64 match. It skips the one whose config the plugin rejects. In 5 of
them, SWC's hygiene renamed a binding in `output.js`, such as `attach` to
`attach1`, and the test gives it its name back: see "No hygiene" below.

`examples/bench.rs` runs the plugin natively and as Wasm in swc-next's plugin
runtime, checks that both give the same output but for SIDs, and prints the
median time of the plugin's step for each file.

## Performance

The plugin's own time, on an Apple M4 Max: median of 30 runs, with the
default config, so without HMR and force-scope. For swc-next, the time of
`transform`, natively and as Wasm. For `swc_core`, the published plugin in
`@swc/core` 1.16.2: the time `transformSync` takes with it minus the time
without it. This includes copying the AST to the plugin and back.

| File                             | Units | swc-next native | swc-next Wasm | `@swc/core` Wasm |
| -------------------------------- | ----: | --------------: | ------------: | ---------------: |
| 10,000 units (2,000 × 5 methods) | 10000 |          3.2 ms |        5.5 ms |          72.7 ms |
| three.js 0.138.3                 |     0 |          0.6 ms |        1.2 ms |          51.6 ms |
| typescript.js                    |     0 |          4.0 ms |        7.5 ms |         336.0 ms |
| All 18 files[^files]             |       |         11.5 ms |       21.3 ms |         667.7 ms |

[^files]:
    The 10,000-unit file, and `tasks/benchmark/files` and
    `js-plugin/fixtures/hello.js` in swc-next without `kitchen-sink.tsx`,
    which `@swc/core` does not parse.

In swc-next, the Wasm plugin takes 1.7–2× the native time and about 1/30 of
the time the plugin adds in `@swc/core`. Compiling the 162 KB plugin takes
about 320 ms once; swc-next can cache the compiled module.

The times above are from swc-next 702b0397. Timed in turns with that build,
a build at 0f8b1542 takes the same time: the totals differ by under 2%.

The plugin resolves scopes itself (see below), which `@swc/core` does before
plugins run. With that and the rest of the port, it takes 7–8% longer than
the first prototype, which matched names only. Run in turns with it, it
went from 10.7 to 11.5 ms natively and from 19.8 to 21.3 ms as Wasm.

## Differences from the published plugin

- **No config.** swc-next calls a Wasm plugin with the AST only. The Wasm
  entry uses the config's defaults: names on, `loc` off, no `factories`.
  `effector()` takes a config for native use and tests.
- **No file name.** SIDs hash the file name, and relative `factories` are
  resolved against the file's path. The Wasm entry uses `input.js` for both.
- **Scopes are resolved here.** `swc_core` hosts run SWC's resolver before
  plugins, so the plugin matches calls to the bindings of effector's imports.
  swc-next gives plugins no scope information, so `src/scope.rs` finds what
  a name refers to, as the resolver does: parameters, `var`s, block-scoped
  declarations, `catch` parameters and the names of function and class
  expressions shadow imports. Only modules have imports, so sloppy-mode
  rules do not apply.
- **No hygiene.** SWC hosts run hygiene after plugins. The plugin's
  `_effector$factory` and HMR's names are private identifiers there, and if
  the file has the name, hygiene renames the file's binding to
  `_effector$factory1`. Here the plugin's name gets the suffix instead, if
  the source has the name anywhere. Hygiene also renames bindings that
  shadow others, such as a block's `function attach() {}`, which changes
  nothing that runs.
- **No diagnostics.** The published plugin reports a call without a
  position as an error, and so is a call whose config a spread argument
  hides, such as `createStore(0, ...rest)`. A swc-next plugin has no way to
  report them, so these calls are left unchanged.
- **TypeScript.** SWC hosts strip types before plugins run; swc-next plugins
  get them. Where it matters, this crate does what the stripped code would
  give. `import x = require()` and `export =` are not counted as imports
  and exports when placing the plugin's imports. HMR does not look in
  enums and namespaces, which SWC hosts make functions. A factory in
  `export = createQuery()` gets no name, as in `@swc/core` with a CommonJS
  module transform; without one, it is named `exports`.

Calls after the first `?.` of an optional chain are left alone, as in
`swc_core`, where they are `OptCall`s, not `CallExpr`s.

Lines and columns come from the source text (`Locator` in `crates/core`),
as SWC's source map is not there; they match `lookup_char_pos`.

## What swc-next's plugin API lacks

For the plugin to be published for swc-next, plugins would need:

1. A config, per plugin. `wasm_plugin!` takes `fn(&Allocator, &mut AstCtx)`.
2. The file name as given to the host, and the working directory.
3. Scope information, at least which binding an identifier refers to, as
   swc-next's own transforms get from `semantic()`. This crate resolves
   scopes again, which costs time and has to follow SWC's resolver.
4. A way to report diagnostics: there is a `Diagnostic` type, which only the
   parser fills.
5. Private identifiers, or hygiene after plugins.
6. A way for users to load a plugin: `WasmPluginRuntime` in the `swc_next`
   crate is the only one, and the 0.11.0 release predates it.
