// Effector plugin for SWC Next: a port of the Rust/Wasm plugin in ../src to a
// JavaScript plugin for `@swc-next/core`'s `transformSync`.
import { checkConfig, EffectorPluginError, normalizeConfig } from "./config.js";
import { createLocator } from "./location.js";
import { State } from "./matcher.js";
import { analyze } from "./passes/analyzer.js";
import { forceHooksScope, forceReflectScope } from "./passes/force-scope.js";
import { replaceHotModules } from "./passes/hmr.js";
import { identifyUnits } from "./passes/unit-identifier.js";
import { applyHygiene } from "./hygiene.js";
import { analyzerFile } from "./path.js";

export { EffectorPluginError };

const defaultCwd = () => (typeof process === "object" && typeof process.cwd === "function" ? process.cwd() : undefined);

// The names of the file's identifiers, and whether it has decorators.
function scan(node, found) {
  if (Array.isArray(node)) {
    for (const item of node) scan(item, found);
    return found;
  }
  if (node === null || typeof node !== "object") return found;
  if ((node.type === "Identifier" || node.type === "JSXIdentifier") && typeof node.name === "string") {
    found.names.add(node.name);
  } else if (node.type === "Decorator") {
    found.hasDecorators = true;
  }
  for (const key in node) {
    const value = node[key];
    if (value !== null && typeof value === "object") scan(value, found);
  }
  return found;
}

function validateFile(file) {
  if (file === null || typeof file !== "object") {
    throw new TypeError("effector: the file must be an object with `source` and `filename`");
  }
  if (typeof file.source !== "string") {
    throw new TypeError("effector: `source` must be the source text passed to swc-next");
  }
  if (file.filename !== undefined && typeof file.filename !== "string") {
    throw new TypeError("effector: `filename` must be a string");
  }
  if (file.cwd !== undefined && typeof file.cwd !== "string") {
    throw new TypeError("effector: `cwd` must be a string");
  }
}

function run(program, file, config) {
  const filename = file.filename;
  const { names, hasDecorators } = scan(program.body, { names: new Set(), hasDecorators: false });
  // Generated name -> the name the Wasm plugin gives it.
  const generated = new Map();

  const ctx = {
    config,
    state: new State(),
    locate: createLocator(file.source),
    // `loc.file.name`: the host's file name as given, `<anon>` without one.
    sidFile: filename ?? "<anon>",
    // SWC's decorators transform runs before Wasm plugins and moves code out
    // of classes. The hosts run it on every file once decorators are enabled
    // (with the 2022-03 or 2023-11 version), which a file that has decorators
    // shows.
    hasDecorators,
    // `filename_from_meta`: used to resolve relative factory imports.
    file: analyzerFile(filename, file.cwd ?? defaultCwd()),
    // Generated identifiers get names that no identifier in the file has,
    // as SWC's `private_ident!` makes them distinct. Hygiene then gives them
    // the names SWC's hygiene gives them.
    unique(base) {
      let name = base;
      for (let suffix = 1; names.has(name); suffix++) name = `${base}${suffix}`;
      names.add(name);
      generated.set(name, base);
      return name;
    },
  };
  // Hygiene renames something only if the file has a name like the generated
  // ones.
  const needsHygiene = [...names].some((name) => name.startsWith("_effector$"));

  analyze(program, ctx);
  if (config.forceScope.reflect) forceReflectScope(program, ctx);
  if (config.forceScope.hooks) forceHooksScope(program, ctx);
  identifyUnits(program, ctx);
  if (config.hmr === "es" || config.hmr === "cjs") replaceHotModules(program, ctx);
  // SWC hosts run hygiene after Wasm plugins.
  if (needsHygiene) applyHygiene(program, generated);
  return program;
}

/**
 * Transform an ESTree `Program` from `@swc-next/core` in place.
 */
export function transformProgram(program, file, config) {
  validateFile(file);
  const normalized = normalizeConfig(config);
  checkConfig(normalized);
  return run(program, file, normalized);
}

/**
 * Validate a plugin config once and return a factory of per-file swc-next
 * plugins.
 */
export function createEffectorPlugin(config) {
  const normalized = normalizeConfig(config);
  checkConfig(normalized);

  return function effector(file) {
    validateFile(file);
    return {
      name: "effector",
      stage: "afterParse",
      visitor: {
        Program(program) {
          run(program, file, normalized);
        },
      },
    };
  };
}
