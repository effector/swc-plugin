// Mirrors src/state.rs and src/utils/matcher.rs. `Id`s become bindings:
// (declaring scope node, name), resolved through the visitor's ScopeStack.
import { stripTypeScript } from "./ast.js";
import { toDomainMethod, toMethod } from "./constants.js";

export class State {
  // scope node -> name -> Method
  aliases = new Map();
  // scope node -> Set of names
  factories = new Map();
  // `EffectorImport { def, star }`: { scope, name } or null
  importDefault = null;
  importStar = null;

  track(scope, name, method) {
    let names = this.aliases.get(scope);
    if (names === undefined) this.aliases.set(scope, (names = new Map()));
    names.set(name, method);
  }

  trackFactory(scope, name) {
    let names = this.factories.get(scope);
    if (names === undefined) this.factories.set(scope, (names = new Set()));
    names.add(name);
  }
}

export class Matcher {
  constructor(config, state, scopes) {
    this.config = config;
    this.state = state;
    this.scopes = scopes;
  }

  // `aliases.get(&ident.to_id())`
  alias(identifier) {
    const scope = this.scopes.resolve(identifier.name);
    return this.state.aliases.get(scope)?.get(identifier.name);
  }

  isFactory(identifier) {
    const scope = this.scopes.resolve(identifier.name);
    return this.state.factories.get(scope)?.has(identifier.name) ?? false;
  }

  isEffector(identifier) {
    const scope = this.scopes.resolve(identifier.name);
    const same = (binding) => binding !== null && binding.scope === scope && binding.name === identifier.name;
    return same(this.state.importStar) || same(this.state.importDefault);
  }

  // `EffectorMatcher::try_match` for a callee expression.
  tryMatch(callee) {
    const expression = stripTypeScript(callee);
    if (expression.type === "Identifier") return this.alias(expression);
    if (expression.type !== "MemberExpression") return undefined;

    const object = stripTypeScript(expression.object);
    const property = expression.property;
    if (object.type !== "Identifier") return undefined;
    if (expression.computed || property.type !== "Identifier") return undefined;

    if (this.isEffector(object)) return toMethod(property.name);
    if (this.config.transformDomainMethods) return toDomainMethod(property.name);
    return undefined;
  }
}
