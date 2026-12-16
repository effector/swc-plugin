// The Wasm plugin runs after SWC's `resolver` and compares identifiers by
// `Id` (name + syntax context): two identifiers have the same `Id` when they
// resolve to the same binding. swc-next's JavaScript AST carries no scope
// information, so this module resolves names lexically. A binding is the
// pair (scope node that declares the name, name).

const FUNCTION_TYPES = new Set([
  "FunctionDeclaration",
  "FunctionExpression",
  "ArrowFunctionExpression",
  "TSDeclareFunction",
  "TSEmptyBodyFunctionExpression",
]);

const SCOPE_TYPES = new Set([
  ...FUNCTION_TYPES,
  "Program",
  "BlockStatement",
  "StaticBlock",
  "CatchClause",
  "SwitchStatement",
  "TSModuleBlock",
  "ForStatement",
  "ForInStatement",
  "ForOfStatement",
  "ClassExpression",
]);

export function isFunction(node) {
  return FUNCTION_TYPES.has(node.type);
}

export function isScope(node) {
  return SCOPE_TYPES.has(node.type);
}

// For scopes that cover only one key of their node, that key: SWC resolves a
// switch's discriminant outside the scope of its cases, and the superclass of
// a class expression outside the scope of its name.
export function scopeKeyOf(node) {
  if (node.type === "SwitchStatement") return "cases";
  if (node.type === "ClassExpression") return "body";
  return undefined;
}

// The body of a function declares its `var`s: SWC resolves the default values
// of parameters in a scope of their own, outside the body.
const functionBodies = new WeakSet();

function patternNames(pattern, out) {
  if (pattern == null) return;
  switch (pattern.type) {
    case "Identifier":
      out.add(pattern.name);
      break;
    case "ObjectPattern":
      for (const property of pattern.properties) {
        patternNames(property.type === "RestElement" ? property : property.value, out);
      }
      break;
    case "ArrayPattern":
      for (const element of pattern.elements) patternNames(element, out);
      break;
    case "AssignmentPattern":
      patternNames(pattern.left, out);
      break;
    case "RestElement":
      patternNames(pattern.argument, out);
      break;
    case "TSParameterProperty":
      patternNames(pattern.parameter, out);
      break;
    default:
      break;
  }
}

function declaratorNames(declaration, out) {
  for (const declarator of declaration.declarations) patternNames(declarator.id, out);
}

// Block-scoped declarations made directly by one statement.
function lexicalNames(statement, out) {
  if (statement == null) return;
  switch (statement.type) {
    case "VariableDeclaration":
      if (statement.kind !== "var") declaratorNames(statement, out);
      break;
    case "FunctionDeclaration":
    case "TSDeclareFunction":
    case "ClassDeclaration":
    case "TSEnumDeclaration":
    case "TSModuleDeclaration":
    case "TSImportEqualsDeclaration": {
      // `namespace A.B {}` declares `A`.
      let id = statement.id;
      while (id?.type === "TSQualifiedName") id = id.left;
      if (id?.type === "Identifier") out.add(id.name);
      break;
    }
    case "ImportDeclaration":
      for (const specifier of statement.specifiers) out.add(specifier.local.name);
      break;
    case "ExportNamedDeclaration":
    case "ExportDefaultDeclaration":
      lexicalNames(statement.declaration, out);
      break;
    default:
      break;
  }
}

// `var` declarations anywhere below `node`, without entering nested
// functions, classes or namespaces.
function varNames(node, out) {
  if (node == null) return;
  switch (node.type) {
    case "VariableDeclaration":
      if (node.kind === "var") declaratorNames(node, out);
      break;
    case "Program":
    case "BlockStatement":
    case "StaticBlock":
    case "TSModuleBlock":
      for (const statement of node.body) varNames(statement, out);
      break;
    case "IfStatement":
      varNames(node.consequent, out);
      varNames(node.alternate, out);
      break;
    case "ForStatement":
      varNames(node.init, out);
      varNames(node.body, out);
      break;
    case "ForInStatement":
    case "ForOfStatement":
      varNames(node.left, out);
      varNames(node.body, out);
      break;
    case "WhileStatement":
    case "DoWhileStatement":
    case "LabeledStatement":
    case "WithStatement":
      varNames(node.body, out);
      break;
    case "TryStatement":
      varNames(node.block, out);
      varNames(node.handler?.body, out);
      varNames(node.finalizer, out);
      break;
    case "SwitchStatement":
      for (const switchCase of node.cases) {
        for (const statement of switchCase.consequent) varNames(statement, out);
      }
      break;
    case "ExportNamedDeclaration":
      varNames(node.declaration, out);
      break;
    default:
      break;
  }
}

function computeNames(node) {
  const names = new Set();
  switch (node.type) {
    case "Program":
    case "TSModuleBlock":
    case "StaticBlock":
      varNames(node, names);
      for (const statement of node.body) lexicalNames(statement, names);
      break;
    case "BlockStatement":
      if (functionBodies.has(node)) varNames(node, names);
      for (const statement of node.body) lexicalNames(statement, names);
      break;
    case "CatchClause":
      patternNames(node.param, names);
      break;
    case "SwitchStatement":
      for (const switchCase of node.cases) {
        for (const statement of switchCase.consequent) lexicalNames(statement, names);
      }
      break;
    case "ForStatement":
      if (node.init?.type === "VariableDeclaration") lexicalNames(node.init, names);
      break;
    case "ForInStatement":
    case "ForOfStatement":
      if (node.left?.type === "VariableDeclaration") lexicalNames(node.left, names);
      break;
    case "ClassExpression":
      if (node.id) names.add(node.id.name);
      break;
    default:
      // Functions: parameters and the name of a function expression. The
      // body's BlockStatement declares the rest.
      for (const param of node.params ?? []) patternNames(param, names);
      if (node.type === "FunctionExpression" && node.id) names.add(node.id.name);
      break;
  }
  return names;
}

// Inner scopes never gain declarations from the passes, so they are cached
// for the whole transform. The Program scope is cached per ScopeStack (one
// per pass), because passes insert top-level imports.
const cache = new WeakMap();

export class ScopeStack {
  #stack = [];
  #programNames = undefined;

  push(node) {
    const parent = this.#stack.at(-1);
    if (node.type === "BlockStatement" && parent !== undefined && parent.body === node && isFunction(parent)) {
      functionBodies.add(node);
    }
    this.#stack.push(node);
  }

  pop() {
    this.#stack.pop();
  }

  current() {
    return this.#stack.at(-1);
  }

  #names(node) {
    if (node.type === "Program") {
      this.#programNames ??= computeNames(node);
      return this.#programNames;
    }
    let names = cache.get(node);
    if (names === undefined) {
      names = computeNames(node);
      cache.set(node, names);
    }
    return names;
  }

  // The scope node that declares `name` at the current position, or `null`
  // for an unresolved (global) name.
  resolve(name) {
    for (let index = this.#stack.length - 1; index >= 0; index--) {
      const scope = this.#stack[index];
      if (this.#names(scope).has(name)) return scope;
    }
    return null;
  }
}
