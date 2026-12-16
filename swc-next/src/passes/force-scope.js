// Mirrors src/visitors/force_scope/{reflect,hooks}.rs.
import { Method } from "../constants.js";
import { array, literal, object, propertyKey, property, stripTypeScript } from "../ast.js";
import { Matcher } from "../matcher.js";
import { Visitor } from "../visitor.js";

const isSpread = (node) => node.type === "SpreadElement";

function hasKey(objectExpression, key) {
  return objectExpression.properties.some((prop) => propertyKey(prop) === key);
}

// `callee.as_expr().and_then(as_ident).and_then(|id| aliases.get(id))`
function calleeAlias(visitor, node) {
  const callee = stripTypeScript(node.callee);
  return callee.type === "Identifier" ? visitor.matcher.alias(callee) : undefined;
}

// `as_object()` after TypeScript stripping.
function asObject(argument) {
  const expression = stripTypeScript(argument);
  return expression?.type === "ObjectExpression" ? expression : undefined;
}

class ForceReflectScope extends Visitor {
  constructor(ctx) {
    super();
    this.matcher = new Matcher(ctx.config, ctx.state, this.scopes);
  }

  CallExpression(node) {
    this.visitChildren(node);

    const method = calleeAlias(this, node);
    if (method === Method.Reflect || method === Method.ReflectList || method === Method.ReflectVariant) {
      const config = asObject(node.arguments[0]);
      if (config !== undefined && !hasKey(config, "useUnitConfig")) {
        config.properties.push(property("useUnitConfig", object([["forceScope", literal(true)]])));
      }
    }
    return node;
  }
}

class ForceHooksScope extends Visitor {
  constructor(ctx) {
    super();
    this.matcher = new Matcher(ctx.config, ctx.state, this.scopes);
  }

  injectUseUnit(node, after) {
    if (node.arguments.length === after) {
      node.arguments.push(object([["forceScope", literal(true)]]));
    }
  }

  injectUseStoreMap(node) {
    const args = node.arguments;
    if (args.length === 2 && !isSpread(args[0]) && !isSpread(args[1])) {
      node.arguments = [
        object([
          ["store", args[0]],
          ["fn", args[1]],
          ["keys", array([])],
          ["forceScope", literal(true)],
        ]),
      ];
    } else if (args.length === 1 && !isSpread(args[0])) {
      const config = asObject(args[0]);
      if (config !== undefined && !hasKey(config, "forceScope")) {
        config.properties.unshift(property("forceScope", literal(true)));
      }
    }
  }

  // Like the Rust visitor, this does not visit the children of any call.
  CallExpression(node) {
    const method = calleeAlias(this, node);
    switch (method) {
      case Method.UseUnit:
      case Method.UseEvent:
      case Method.UseStore:
        this.injectUseUnit(node, 1);
        break;
      case Method.UseList:
        this.injectUseUnit(node, 2);
        break;
      case Method.UseGate:
        if (node.arguments.length === 1) node.arguments.push(object([]));
        this.injectUseUnit(node, 2);
        break;
      case Method.UseStoreMap:
        this.injectUseStoreMap(node);
        break;
      default:
        break;
    }
    return node;
  }

  // `import()` is a `CallExpr` in SWC, so it is not visited either.
  ImportExpression(node) {
    return node;
  }
}

export function forceReflectScope(program, ctx) {
  new ForceReflectScope(ctx).visit(program);
}

export function forceHooksScope(program, ctx) {
  new ForceHooksScope(ctx).visit(program);
}
