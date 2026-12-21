// Mirrors src/visitors/hmr/{mod,finder,tools}.rs.
import { Method } from "../constants.js";
import {
  arrow,
  call,
  isNode,
  constDeclaration,
  firstModuleDeclaration,
  identifier,
  ifStatement,
  importDeclaration,
  importMeta,
  isHoistedKey,
  isLoweredToFunction,
  literal,
  logicalOr,
  member,
  object,
  parenthesized,
  stripTypeScript,
} from "../ast.js";
import { Matcher } from "../matcher.js";
import { isFunction } from "../scope.js";
import { TYPE_KEYS, Visitor } from "../visitor.js";

const CALLS = new Set([
  Method.Store,
  Method.Event,
  Method.Effect,
  Method.Merge,
  Method.Restore,
  Method.Combine,
  Method.Sample,
  Method.Forward,
  Method.Guard,
  Method.Attach,
  Method.Split,
  Method.CreateApi,
  Method.Gate,
  Method.Factory,
]);

const METHODS = new Set(["map", "filter", "filterMap", "subscribe", "on", "watch", "reset", "prepend"]);

const isClass = (node) => node.type === "ClassDeclaration" || node.type === "ClassExpression";

// SWC skips `Function`, `ArrowExpr` and `Class`. Object methods, getters and
// setters are backed by a `Function` too, so their bodies are skipped as well,
// and so are enums and namespaces, which are functions once TypeScript is
// stripped.
function isSkipped(node) {
  return isFunction(node) || isClass(node) || isLoweredToFunction(node);
}

function decoratorsOf(node) {
  const decorators = [...(node.decorators ?? [])];
  for (const member of node.body.body) decorators.push(...(member.decorators ?? []));
  return decorators;
}

const hoistedKeysOf = (node) => node.body.body.filter(isHoistedKey);

// Statement lists, by the key that holds them.
const STATEMENT_LISTS = { Program: "body", BlockStatement: "body", SwitchCase: "consequent" };

// SWC's decorators transform runs before Wasm plugins. It evaluates the
// decorators and computed keys of a class in statements it adds before the
// statement that holds the class, in the nearest statement list: out of arrow
// functions with an expression body and out of class fields, but not out of
// function bodies.
function classesHoistedFrom(node, classes) {
  if (!isNode(node)) return classes;
  switch (node.type) {
    case "BlockStatement":
    case "StaticBlock":
    case "FunctionDeclaration":
    case "FunctionExpression":
      return classes;
    case "ArrowFunctionExpression":
      return node.body.type === "BlockStatement" ? classes : classesHoistedFrom(node.body, classes);
    default:
      if (isClass(node)) classes.push(node);
  }
  for (const key of Object.keys(node)) {
    if (TYPE_KEYS.has(key)) continue;
    const value = node[key];
    if (Array.isArray(value)) for (const item of value) classesHoistedFrom(item, classes);
    else classesHoistedFrom(value, classes);
  }
  return classes;
}

class CallFinder extends Visitor {
  constructor(matcher, scopes) {
    super(scopes);
    this.matcher = matcher;
    this.found = false;
  }

  isMethod(expression) {
    const callee = stripTypeScript(expression);
    return (
      callee.type === "MemberExpression" &&
      callee.object.type !== "Super" &&
      !callee.computed &&
      callee.property.type === "Identifier" &&
      METHODS.has(callee.property.name)
    );
  }

  isCall(callee) {
    const method = this.matcher.tryMatch(callee);
    return method !== undefined && CALLS.has(method);
  }

  handlerFor(node) {
    if (isSkipped(node)) return () => node;
    return super.handlerFor(node);
  }

  CallExpression(node) {
    if (this.found) return node;
    if (node.callee.type === "Super") return node;

    this.found = this.isCall(node.callee) || this.isMethod(node.callee);
    if (!this.found) this.visitChildren(node);
    return node;
  }

  ImportExpression(node) {
    return node;
  }
}

class HotModuleReplacer extends Visitor {
  constructor(ctx) {
    super();
    this.ctx = ctx;
    this.matcher = new Matcher(ctx.config, ctx.state, this.scopes);
    this.tools = {
      withRegion: ctx.unique("_effector$withRegion"),
      clearNode: ctx.unique("_effector$clearNode"),
      createNode: ctx.unique("_effector$createNode"),
    };
    this.region = undefined;
  }

  handlerFor(node) {
    if (isSkipped(node)) return () => node;
    return super.handlerFor(node);
  }

  // The statement lists this visitor reaches are not in functions or
  // classes, so the decorators and keys SWC moves into them are wrapped. SWC
  // wraps a key in `_to_property_key(key)`, and the region wraps that call.
  visitKey(node, key) {
    if (this.ctx.hasDecorators && STATEMENT_LISTS[node.type] === key) {
      for (const statement of node[key]) {
        for (const owner of classesHoistedFrom(statement, [])) {
          for (const decorator of decoratorsOf(owner)) this.visitKey(decorator, "expression");
          for (const member of hoistedKeysOf(owner)) {
            const finder = new CallFinder(this.matcher, this.scopes);
            finder.visit(member.key);
            if (finder.found) member.key = this.wrap(member.key);
          }
        }
      }
    }
    super.visitKey(node, key);
  }

  wrap(original) {
    this.region ??= this.ctx.unique("_effector$region");
    return call(identifier(this.tools.withRegion), [identifier(this.region), arrow(original)]);
  }

  // Like the Rust visitor, this does not visit the children of any call.
  CallExpression(node) {
    const finder = new CallFinder(this.matcher, this.scopes);
    finder.visit(node);
    return finder.found ? this.wrap(node) : node;
  }

  ImportExpression(node) {
    return node;
  }

  createImport() {
    const { withRegion, clearNode, createNode } = this.tools;
    return importDeclaration(
      [
        ["withRegion", withRegion],
        ["clearNode", clearNode],
        ["createNode", createNode],
      ],
      "effector",
    );
  }

  createRegion() {
    return constDeclaration(
      this.region,
      call(identifier(this.tools.createNode), [object([["regional", literal(true)]])]),
    );
  }

  createDispose() {
    const handler = arrow(call(identifier(this.tools.clearNode), [identifier(this.region)]));

    if (this.ctx.config.hmr === "cjs") {
      const hot = () => member(identifier("module"), "hot");
      return ifStatement(hot(), call(member(hot(), "dispose"), [handler]));
    }

    const hot = () =>
      logicalOr(member(importMeta(), "hot"), member(importMeta(), "webpackHot"));
    return ifStatement(hot(), call(member(parenthesized(hot()), "dispose"), [handler]));
  }

  Program(node) {
    this.visitChildren(node);

    if (this.region === undefined || node.sourceType !== "module") return node;

    const index = firstModuleDeclaration(node);
    node.body.splice(index, 0, this.createImport(), this.createRegion());
    node.body.push(this.createDispose());
    return node;
  }
}

export function replaceHotModules(program, ctx) {
  new HotModuleReplacer(ctx).visit(program);
}
