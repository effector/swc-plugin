// Differential testing against the Wasm plugin.
//
// Each case runs twice:
//   - the published Wasm plugin inside @swc/core (the oracle),
//   - this plugin inside @swc-next/core's transformSync.
// Both outputs are re-parsed and printed by swc-next without comments, so
// printer differences between the two hosts do not count.
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { createEffectorPlugin } from "../src/index.js";

const require = createRequire(import.meta.url);
const root = path.dirname(fileURLToPath(import.meta.url));

export const swc = require("@swc/core");

export const wasm = path.resolve(
  process.env.EFFECTOR_SWC_WASM ?? path.join(root, "../node_modules/oracle-plugin/effector_swc_plugin.wasm"),
);

// @swc-next/core with JavaScript plugins is not released yet: point
// SWC_NEXT_CORE at a build of swc-project/swc-next `npm/core/dist/index.js`.
export const next = await import(
  process.env.SWC_NEXT_CORE ? pathToFileURL(path.resolve(process.env.SWC_NEXT_CORE)).href : "@swc-next/core"
);

{
  const probe = { name: "probe", visitor: {} };
  try {
    next.transformSync("", { plugins: [probe] });
  } catch (error) {
    throw new Error(
      `@swc-next/core does not support JavaScript plugins (${error.message}); set SWC_NEXT_CORE to a newer build`,
    );
  }
}

const LANGS = { js: "js", jsx: "jsx", ts: "ts", tsx: "tsx" };

function oracleParser(lang) {
  switch (lang) {
    case "ts":
      return { syntax: "typescript", decorators: true };
    case "tsx":
      return { syntax: "typescript", tsx: true, decorators: true };
    case "jsx":
      return { syntax: "ecmascript", jsx: true };
    default:
      return { syntax: "ecmascript" };
  }
}

function attempt(fn) {
  try {
    return { code: fn() };
  } catch (error) {
    return { error };
  }
}

// `decorators` sets the decorators version of both hosts. @swc/core then
// imports helpers from @swc/helpers, as swc-next does.
export function runOracle({ source, filename, config, lang = "js", module = true, decorators }) {
  return attempt(
    () =>
      swc.transformSync(source, {
        ...(filename === undefined ? {} : { filename }),
        swcrc: false,
        configFile: false,
        isModule: module,
        jsc: {
          target: "esnext",
          parser: oracleParser(lang),
          transform: { react: { runtime: "automatic" }, ...(decorators ? { decoratorVersion: decorators } : {}) },
          ...(decorators ? { externalHelpers: true } : {}),
          experimental: { plugins: [[wasm, config]] },
        },
      }).code,
  );
}

// @swc/core gives Wasm plugins the Node process's working directory as their
// `Cwd` context, whatever its `cwd` option says.
export function runPlugin({ source, filename, config, lang = "js", module = true, decorators }) {
  return attempt(() => {
    const effector = createEffectorPlugin(config);
    return next.transformSync(source, {
      ...(filename === undefined ? {} : { filename }),
      parser: { lang: LANGS[lang], sourceType: module ? "module" : "script" },
      transformer: {
        target: "esnext",
        jsx: lang === "jsx" || lang === "tsx" ? { runtime: "automatic" } : false,
        ...(decorators ? { decorators: { version: decorators } } : {}),
      },
      plugins: [effector({ source, filename, cwd: process.cwd() })],
    }).code;
  });
}

function parse(code, module) {
  const { program, diagnostics } = next.parseSync(code, {
    lang: "js",
    sourceType: module ? "module" : "script",
    comments: "none",
  });
  const errors = diagnostics.filter((item) => item.severity === "error");
  if (errors.length > 0) {
    throw new Error(`cannot re-parse output: ${errors[0].message}\n${code}`);
  }
  // SWC's fixer drops redundant parentheses that swc-next prints.
  next.walk(program, {
    ParenthesizedExpression: {
      leave(node, context) {
        context.replace(node.expression);
      },
    },
  });
  return program;
}

export function normalize(code, module = true) {
  return next.generateSync(parse(code, module)).code;
}

// `withRegion(region, () => _to_property_key(key))` from the Wasm plugin
// becomes `_to_property_key(withRegion(region, () => key))`.
function moveRegionsIntoKeys(program) {
  next.walk(program, {
    CallExpression: {
      leave(node, context) {
        const fn = node.arguments[1];
        const inner = fn?.type === "ArrowFunctionExpression" ? fn.body : undefined;
        if (
          node.callee.type === "Identifier" &&
          node.callee.name.startsWith("_effector$withRegion") &&
          inner?.type === "CallExpression" &&
          inner.callee.type === "Identifier" &&
          inner.callee.name === "_to_property_key"
        ) {
          fn.body = inner.arguments[0];
          inner.arguments[0] = node;
          context.replace(inner);
        }
      },
    },
  });
}

// The known differences of README.md that a case shows, by `differs`:
// - "statement order": the top-level statements are compared in any order.
// - "computed keys": the region around a computed key of a class is moved
//   into `_to_property_key(...)` in the Wasm plugin's output.
// - "generated names": the plugin's identifiers are compared without their
//   numeric suffixes.
function print(code, testCase, fromWasm) {
  const differs = testCase.differs ?? [];
  if (differs.includes("generated names")) code = code.replace(/(_effector\$[A-Za-z]+)\d+\b/g, "$1");
  const program = parse(code, testCase.module ?? true);
  if (fromWasm && differs.includes("computed keys")) moveRegionsIntoKeys(program);
  if (differs.includes("statement order")) {
    return program.body.map((statement) => next.generateSync({ ...program, body: [statement] }).code).sort();
  }
  return next.generateSync(program).code;
}

export function assertParity(assert, testCase) {
  const expected = runOracle(testCase);
  const actual = runPlugin(testCase);

  if (expected.error) {
    assert.ok(actual.error, `the Wasm plugin failed (${expected.error.message}), the JS plugin did not`);
    return;
  }
  if (actual.error) throw actual.error;

  assert.deepEqual(print(actual.code, testCase, false), print(expected.code, testCase, true));
}
