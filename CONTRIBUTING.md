# Contributing to @effector/swc-plugin

## Development

This plugin supports `swc_core@80.0.0+` and `@swc/core@1.16.0+` with stable Plugin ABI (v2) and targets the _latest_ version available. Breaking changes in Plugin ABI by SWC require a major version bump.

### Layout

The repository is a Cargo workspace:

- `crates/core` (`effector-plugin-core`) holds everything that does not touch an AST: configuration, recognized imports and methods, where a unit config goes in each call, and SID hashing. It has no SWC dependency, so other compiler front ends can share it.
- The root crate is the `swc_core` front end: it matches and rewrites SWC's AST using the decisions from `crates/core`.
- `crates/swc-next` is a prototype front end for swc-next's Wasm plugins, which needs its own lockfile and so is a workspace of its own. Its README has the details.

### Making Changes

Changelog is managed with `@changesets/cli`. When making changes to the plugin code document them briefly using `pnpm changeset` before committing.

### Testing

#### Fixtures

Plugin Transform is run against a set of JS code samples (located at `tests/fixtures`) directly. Run manually with `cargo test`, which also runs the unit tests in `crates/core`.

The published plugin is 32-bit Wasm, where ahash produces other SIDs than in `cargo test`. To check those, run the core crate's tests as Wasm under Node's WASI: `cargo test -p effector-plugin-core --target wasm32-wasip1`.

#### Continuous Integration

GitHub Actions runs the checks in `.github/workflows/ci.yml` on every pull request and push to `master`. Run them before pushing to catch failures early.

#### Integration

Pre-built `wasm` file with the plugin is loaded into different _host runtimes_ (usually Next.js), and several Playwright-based end-to-end tests are run. These tests are managed manually and should be run after packing to ensure the plugin is compatible with supported host runtimes.

## Releasing

### 1. Version Bump

1. Run `pnpm changeset version`
2. Update `CHANGELOG.md` with notable changes
3. Sync version from `package.json` -> to `Cargo.toml`
4. Run fixture tests with `cargo test`
5. Commit as `release: v{version}` and git tag with `v{version}`

### 2. Build

Build a tarball `cargo make bundle` -> `target/bundle/effector-swc-plugin-{version}.tgz`

### 3. Publish

Run `npm publish target/bundle/effector-swc-plugin-{version}.tgz`
