// Mirrors src/visitors/analyzer.rs.
import { BUILTIN_FACTORIES, toMethod, TRACKED_MODULES } from "../constants.js";
import { BindingAnalyzer } from "../hygiene.js";
import { join, parent, resolve } from "../path.js";
import { Visitor } from "../visitor.js";

// `ImportNamedSpecifier::as_known`
function importedName(specifier) {
  const imported = specifier.imported;
  if (imported == null) return specifier.local.name;
  if (imported.type === "Identifier") return imported.name;
  if (imported.type === "Literal" && typeof imported.value === "string") return imported.value;
  return undefined;
}

class Analyzer extends Visitor {
  constructor(ctx) {
    super();
    this.ctx = ctx;
  }

  isFactory(source) {
    const { config, file } = this.ctx;

    if (source.startsWith("./") || source.startsWith("../")) {
      const directory = parent(file);
      if (directory === undefined) {
        throw new Error(`effector: cannot resolve relative factory imports from "${file}"`);
      }
      const importPath = resolve(join(directory, source));
      return config.factories
        .filter((factory) => factory.startsWith("./"))
        .some((factory) => resolve(factory) === importPath);
    }

    // Lax rules for built-in factories (prefix match handles `patronum/*`).
    const builtin = BUILTIN_FACTORIES.some((factory) => {
      if (!source.startsWith(factory)) return false;
      const rest = source.slice(factory.length);
      return rest === "" || rest.startsWith("/");
    });
    if (builtin) return true;

    // Strict rules for custom factories.
    return config.factories.includes(source);
  }

  matchEffector(specifier, scope) {
    const { state } = this.ctx;
    switch (specifier.type) {
      case "ImportSpecifier": {
        const name = importedName(specifier);
        const method = name === undefined ? undefined : toMethod(name);
        if (method !== undefined) state.track(scope, specifier.local.name, method);
        break;
      }
      case "ImportDefaultSpecifier":
        state.importDefault = { scope, name: specifier.local.name };
        break;
      case "ImportNamespaceSpecifier":
        state.importStar = { scope, name: specifier.local.name };
        break;
      default:
        break;
    }
  }

  matchFactory(specifier, scope) {
    if (specifier.type === "ImportSpecifier" || specifier.type === "ImportDefaultSpecifier") {
      this.ctx.state.trackFactory(scope, specifier.local.name);
    }
  }

  ImportDeclaration(node) {
    const source = node.source.value;
    const scope = this.scopes.current();
    const specifiers = node.specifiers.filter((specifier) => !this.ctx.elided.has(specifier));

    if (TRACKED_MODULES.has(source)) {
      for (const specifier of specifiers) this.matchEffector(specifier, scope);
    }

    if (this.isFactory(source)) {
      for (const specifier of specifiers) this.matchFactory(specifier, scope);
    }

    return node;
  }
}

// SWC hosts strip TypeScript before they run Wasm plugins, and stripping
// removes imports that are used only as types or not at all. That changes
// which of several default or namespace imports of effector the plugin uses.
// swc-next strips them too, after this plugin runs. Imports parsed as
// TypeScript have an `importKind`.
function elidedSpecifiers(program) {
  const imports = program.body.filter(
    (item) => item.type === "ImportDeclaration" && typeof item.importKind === "string",
  );
  const elided = new Set();
  if (imports.length === 0) return elided;

  const names = new Set(imports.flatMap((item) => item.specifiers.map((specifier) => specifier.local.name)));
  const usage = new BindingAnalyzer({ tracks: (name) => names.has(name) });
  usage.visit(program);

  for (const item of imports) {
    for (const specifier of item.specifiers) {
      const id = usage.binding(program, specifier.local.name);
      if (item.importKind === "type" || specifier.importKind === "type" || !usage.used.has(id)) {
        elided.add(specifier);
      }
    }
  }
  return elided;
}

export function analyze(program, ctx) {
  ctx.elided = elidedSpecifiers(program);
  new Analyzer(ctx).visit(program);
}
