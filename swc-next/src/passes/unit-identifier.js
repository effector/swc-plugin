// Mirrors src/visitors/sid/{mod,method,factory,call_identity}.rs.
import { Method } from "../constants.js";
import { EffectorPluginError } from "../config.js";
import {
  array,
  arrow,
  firstModuleDeclaration,
  identifier,
  importDeclaration,
  isHoistedKey,
  isKeyValue,
  literal,
  object,
  property,
  stripTypeScript,
} from "../ast.js";
import { Matcher } from "../matcher.js";
import { toSid } from "../sid.js";
import { TYPE_KEYS, Visitor } from "../visitor.js";

const INLINE_UNIT = "inlineUnit";
const WITH_FACTORY = "factory";

const isSpread = (node) => node.type === "SpreadElement";

// The name an assignment gives to the units created on its right-hand side:
// `AssignTarget::Simple` with an identifier or a member with an identifier
// property. swc-next drops parentheses around assignment targets, which SWC
// keeps as `SimpleAssignTarget::Paren`; a target that starts after the
// assignment does was parenthesised. SWC's parser drops a non-null assertion
// (`f! = ...`) from an assignment target.
function assignmentName(node) {
  let left = node.left;
  if (left.start !== undefined && node.start !== undefined && left.start !== node.start) {
    return undefined;
  }
  left = stripTypeScript(left);
  if (left.type === "Identifier") return left.name;
  if (
    left.type === "MemberExpression" &&
    left.object.type !== "Super" &&
    !left.computed &&
    left.property.type === "Identifier"
  ) {
    return left.property.name;
  }
  return undefined;
}

// `TryKeyOf for KeyValueProp`
function keyValueName(prop) {
  if (prop.computed) return undefined;
  if (prop.key.type === "Identifier") return prop.key.name;
  if (prop.key.type === "Literal" && typeof prop.key.value === "string") return prop.key.value;
  return undefined;
}

class UnitIdentifier extends Visitor {
  constructor(ctx) {
    super();
    this.ctx = ctx;
    this.matcher = new Matcher(ctx.config, ctx.state, this.scopes);
    this.current = undefined;
    this.factoryName = undefined;
  }

  stacked(name, fn) {
    const previous = this.current;
    this.current = name;
    try {
      return fn();
    } finally {
      this.current = previous;
    }
  }

  // `CallIdentity::new(name, loc).generate(config)` as object entries.
  identity(node, name) {
    if (typeof node.start !== "number") {
      throw new EffectorPluginError(
        "effector: cannot derive a Stable ID as this call has no source code position information",
        "verify plugin usage and ordering, as an earlier transform may have erased source mapping data (commonly, React Compiler)",
      );
    }

    const { config, locate, sidFile } = this.ctx;
    const { line, column } = locate(node.start);
    const sid = toSid({ name: name ?? INLINE_UNIT, file: sidFile, line, column, debug: config.debugSids });

    const entries = [["sid", literal(sid)]];
    if (name !== undefined && config.addNames) entries.push(["name", literal(name)]);
    if (config.addLoc) {
      entries.push([
        "loc",
        object([
          ["file", literal(sidFile)],
          ["line", literal(line)],
          ["column", literal(column)],
        ]),
      ]);
    }
    return entries;
  }

  // `MethodTransformer::prepare_config`
  configWithAnd(node, at) {
    const entries = this.identity(node, this.current);
    const existing = node.arguments[at];
    if (existing !== undefined && !isSpread(existing)) entries.push(["and", existing]);
    return object(entries);
  }

  transformMethod(node, method) {
    const args = node.arguments;
    switch (method) {
      case Method.Store:
      case Method.Merge: {
        const config = this.configWithAnd(node, 1);
        if (args.length === 1) args.push(config);
        else if (args.length > 1) args[1] = config;
        break;
      }
      case Method.Event:
      case Method.Effect:
      case Method.Domain: {
        const config = this.configWithAnd(node, 1);
        if (args.length <= 1) args.push(config);
        else args[1] = config;
        break;
      }
      case Method.Restore: {
        const config = this.configWithAnd(node, 2);
        if (args.length === 2) args.push(config);
        else if (args.length === 3) args[2] = config;
        break;
      }
      case Method.Attach:
      case Method.Forward: {
        const config = object(this.identity(node, this.current));
        const first = args[0];
        if (first !== undefined && !isSpread(first)) {
          node.arguments = [object([["and", first], ["or", config]])];
        }
        break;
      }
      case Method.Combine:
      case Method.Sample:
      case Method.Guard:
      case Method.Split:
      case Method.CreateApi:
      case Method.Gate: {
        const name = method === Method.CreateApi || method === Method.Split ? undefined : this.current;
        const config = object(this.identity(node, name));
        node.arguments = [object([["and", array([...args])], ["or", config]])];
        break;
      }
      default:
        break;
    }
  }

  // `FactoryTransformer::transform`
  transformFactory(node) {
    this.factoryName ??= this.ctx.unique(`_effector$${WITH_FACTORY}`);

    const entries = this.identity(node, this.current);
    if (this.ctx.config.addNames) entries.push(["method", literal(stripTypeScript(node.callee).name)]);
    entries.push(["fn", arrow({ ...node })]);

    return {
      type: "CallExpression",
      callee: identifier(this.factoryName),
      arguments: [object(entries)],
      optional: false,
    };
  }

  AssignmentExpression(node) {
    return this.stacked(assignmentName(node), () => {
      this.visitChildren(node);
      return node;
    });
  }

  ObjectExpression(node) {
    const properties = node.properties;
    for (let index = 0; index < properties.length; index++) {
      const prop = properties[index];
      if (isKeyValue(prop)) {
        properties[index] = this.stacked(keyValueName(prop), () => {
          this.visitChildren(prop);
          return prop;
        });
      } else {
        properties[index] = this.visit(prop);
      }
    }
    return node;
  }

  VariableDeclarator(node) {
    if (node.init != null) {
      const name = node.id.type === "Identifier" ? node.id.name : undefined;
      this.stacked(name, () => this.visitKey(node, "init"));
    }
    return node;
  }

  CallExpression(node) {
    // The callee infers `name`, the arguments do not.
    if (node.callee.type !== "Super") this.visitKey(node, "callee");
    this.stacked(undefined, () => this.visitKey(node, "arguments"));

    if (node.callee.type === "Super") return node;

    const method = this.matcher.tryMatch(node.callee);
    if (method !== undefined) this.transformMethod(node, method);

    const callee = stripTypeScript(node.callee);
    if (callee.type === "Identifier" && this.matcher.isFactory(callee)) {
      return this.transformFactory(node);
    }
    return node;
  }

  // SWC's decorators transform, which runs before Wasm plugins, assigns each
  // decorator to a variable named `_dec` (hygiene numbers them later)...
  Decorator(node) {
    this.stacked("_dec", () => this.visitKey(node, "expression"));
    return node;
  }

  // ...and each computed key of a class to `_computedKey = _to_property_key(key)`.
  classMember(node) {
    if (!this.ctx.hasDecorators || !isHoistedKey(node)) {
      this.visitChildren(node);
      return node;
    }
    for (const key of Object.keys(node)) {
      if (TYPE_KEYS.has(key)) continue;
      if (key === "key") this.stacked(undefined, () => this.visitKey(node, key));
      else this.visitKey(node, key);
    }
    return node;
  }

  MethodDefinition(node) {
    return this.classMember(node);
  }

  PropertyDefinition(node) {
    return this.classMember(node);
  }

  AccessorProperty(node) {
    return this.classMember(node);
  }

  // Enums are lowered to `E[E["A"] = init] = "A"`, which has no name.
  TSEnumMember(node) {
    this.stacked(undefined, () => this.visitKey(node, "initializer"));
    return node;
  }

  // `import()` is a `CallExpr` with `Callee::Import` in SWC.
  ImportExpression(node) {
    this.stacked(undefined, () => {
      this.visitKey(node, "source");
      this.visitKey(node, "options");
    });
    return node;
  }

  Program(node) {
    this.visitChildren(node);

    if (this.factoryName !== undefined && node.sourceType === "module") {
      const index = firstModuleDeclaration(node);
      node.body.splice(index, 0, importDeclaration([["withFactory", this.factoryName]], "effector"));
      this.ctx.state.track(node, this.factoryName, Method.Factory);
    }
    return node;
  }
}

export function identifyUnits(program, ctx) {
  new UnitIdentifier(ctx).visit(program);
}
