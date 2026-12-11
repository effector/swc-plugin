# @effector/swc-next-plugin

A JavaScript port of [`@effector/swc-plugin`](../README.md) for the JS plugins of [SWC Next](https://github.com/swc-project/swc-next) (`@swc-next/core`). Its output is the Wasm plugin's output, SIDs included, so code built with either plugin shares SIDs for serialization and SSR.

> [!WARNING]
> Experimental. JS plugins are on SWC Next's `main` branch and not yet released: `@swc-next/core` 0.10.1 rejects `plugins`.

## Usage

SWC Next gives plugins the AST, but not the source text or the file name. Both are needed for SIDs, so the plugin is made per file:

```js
import { transformSync } from "@swc-next/core";
import { createEffectorPlugin } from "@effector/swc-next-plugin";

// Validates the options once.
const effector = createEffectorPlugin({ addLoc: true, hmr: "es" });

const { code } = transformSync(source, {
  filename,
  parser: { sourceType: "module" },
  plugins: [effector({ source, filename })],
});
```

The options are those of the Wasm plugin: `addNames`, `addLoc`, `debugSids`, `forceScope`, `hmr`, `factories` and `transformDomainMethods`, with the same defaults and the same errors. `effector(file)` also takes `cwd`: the directory that absolute file names and relative `factories` are resolved against, `process.cwd()` by default.

`transformProgram(program, file, config)` transforms an ESTree `Program` from `@swc-next/core` in place, for hosts that run passes themselves.

## Parity

The tests compare this plugin with the published Wasm plugin, `@effector/swc-plugin` 2.0.0 run by `@swc/core` 1.16.2, on the same input:

- `test/fixtures.test.js`: every fixture of the Rust test suite.
- `test/cases.test.js`: edge cases. These cover scoping and shadowing, import forms, naming contexts, argument shapes, and positions with tabs, wide characters, emoji, CRLF, CR and BOM. They also cover file names and `cwd`, factories, HMR modes, `forceScope`, TypeScript, decorators and JSX.
- `test/sid.test.js`: SIDs taken from the Wasm plugin.

The two outputs must be the same program: before they are compared, both are re-printed by SWC Next, which only removes the formatting differences between the two printers. The cases that show one of the [known differences](#known-differences) are marked as such, and compared without that difference only.

The hosts must be set up alike, as they would be for the Wasm plugin: the same `sourceType`, and for decorators, the `2023-11` version in both, with `jsc.externalHelpers` in `@swc/core`. The tests do this.

The SIDs in the Rust fixtures' `output.js` are not the ones the published plugin produces. `cargo test` hashes with ahash's 64-bit code path; the Wasm build uses the 32-bit one. This plugin produces the Wasm plugin's SIDs.

### How SWC hosts differ, and what the plugin does about it

- **TypeScript.** `@swc/core` and Rspack's `builtin:swc-loader` strip TypeScript before they run Wasm plugins; SWC Next runs this plugin on the TypeScript AST and strips it afterwards. Where stripping changes what the Wasm plugin outputs, this plugin outputs the same:
  - `as`, `satisfies`, `!` and `<T>` around a callee, an assignment target or an options object: `createStore!(0)` gets a SID, `f! = createStore(0)` gets the name `f` (and the SID that goes with it), and `useStoreMap({ ... } as Config)` gets `forceScope`
  - with HMR, units in enums and namespaces are not wrapped, as stripping turns these into functions
  - enum members do not give their name to units in their initializers
  - imports that stripping removes (used only as types, or not at all) do not count as imports of effector
- **Decorators.** SWC's decorators transform runs before Wasm plugins, and the Wasm plugin sees decorators and computed class keys where the transform moves them: into `_dec` and `_computedKey = _to_property_key(key)` variables, before the statement that holds the class. So a unit created directly in a decorator is named `_dec`, one in a computed class key has no name, and with HMR, both are wrapped where they are moved to: out of class fields and arrow functions, but not out of functions. With SWC's default version (`2021-12`) the transform drops source positions, and the Wasm plugin fails on any unit in a decorator ("cannot derive a Stable ID"). SWC Next does not have that version.
- **Hygiene.** The Wasm plugin's identifiers, such as `_effector$factory`, are named by SWC's hygiene after the plugin runs. If the file has a binding of the same name, the one declared first keeps it and the other gets a suffix; this applies to the file's bindings too, including exported ones, which SWC re-exports under their old names. TypeScript enums and namespaces count as bindings, as stripping turns them into variables.
- **`cwd`.** `@swc/core` gives Wasm plugins the process's working directory, whatever its `cwd` option says. The `cwd` of `effector(file)` defaults to the same.
- **Modules and scripts.** `@swc/core` parses `.js` files as modules unless `isModule` is set; SWC Next detects it. Set `parser.sourceType` to get the same output. In scripts, units are wrapped for HMR and factories, but the imports these need are not added. That matches the Wasm plugin.

### Known differences

The plugin runs before SWC Next strips TypeScript and lowers decorators; the Wasm plugin runs after. In these cases, its output differs. All but the last behave the same.

**Statement order.** Where stripping and lowering remove or add top-level statements, the plugin's import, HMR region and HMR dispose statement can end up in a different order relative to them. Imports and `var`s are hoisted.

- An `import type` or an unused import before other statements: the plugin's import and region go before those statements, not after.
- A TypeScript namespace: its `export var N;` comes after the HMR dispose statement, not before. If the namespace is the file's only export, the plugin's import and region go where the namespace is, not before `export var N;`.
- `export default` of a decorated class: its `export { __default as default };` comes after the HMR dispose statement.

**Computed class keys.** With HMR, the region around a computed key that the decorators transform moves goes inside its `_to_property_key(...)` call, not around it.

**Names that the file shares with the plugin's identifiers.** These only arise in a file that already has names like `_effector$factory`:

- A `declare` declaration with such a name, before the first import: the Wasm plugin does not see it, so its own identifier keeps the name; this plugin's identifier gets a suffix.
- An exported member of a namespace with such a name, in a namespace that uses the plugin's identifier: the Wasm plugin's identifier keeps the name, as SWC tells the two apart by their syntax context. This plugin's identifier gets a suffix, as otherwise stripping would turn it into the namespace's property.
- An exported enum with such a name is renamed, and re-exported under its name: SWC Next lowers it to `E1 || {}`, not `{}`.

**Decorators enabled, in a file without them.** The hosts move computed class keys out of classes in every file once decorators are enabled, but this plugin can only tell that they are from a file that has decorators. In a file without decorators, a unit created in a computed class key is named after its context, as in `const C = class { [createStore()]() {} }`, so its SID differs; and with HMR, it is not wrapped.

## Development

```sh
npm install
SWC_NEXT_CORE=/path/to/swc-next/npm/core/dist/index.js npm test
```

`SWC_NEXT_CORE` points the tests at an SWC Next build that has JS plugins, until one is published. `EFFECTOR_SWC_WASM` points them at another Wasm plugin.

The modules follow the Rust ones:

| JavaScript | Rust |
| --- | --- |
| `src/config.js` | `src/config.rs` |
| `src/passes/analyzer.js` | `src/visitors/analyzer.rs` |
| `src/passes/force-scope.js` | `src/visitors/force_scope/` |
| `src/passes/unit-identifier.js` | `src/visitors/sid/` |
| `src/passes/hmr.js` | `src/visitors/hmr/` |
| `src/sid.js` | `src/sid.rs`, with ahash 0.8 on wasm32 |
| `src/location.js` | `src/utils/sourcemap.rs`, with `swc_common`'s `lookup_char_pos` |
| `src/path.js` | `src/utils/path.rs` |
| `src/matcher.js` | `src/state.rs`, `src/utils/matcher.rs` |
| `src/scope.js` | SWC's `resolver` and `Id`, which tell bindings apart |
| `src/hygiene.js` | SWC's `hygiene` (`swc_ecma_transforms_base`), for the plugin's identifiers |

`src/unicode-width.js` holds the character widths that `swc_common` uses for columns, from `unicode-width` 0.2.2. To regenerate it:

```sh
cargo run --release --manifest-path scripts/unicode-width/Cargo.toml > src/unicode-width.js
```
