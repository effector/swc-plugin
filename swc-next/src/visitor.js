// A mutable visitor over swc-next's ESTree AST, shaped like SWC's `VisitMut`:
// a handler named after a node type replaces the default traversal for that
// node and returns the node to put in its place.
import { isNode } from "./ast.js";
import { isScope, scopeKeyOf, ScopeStack } from "./scope.js";

// Keys that hold TypeScript types, which `noop_visit_mut_type!` skips.
export const TYPE_KEYS = new Set([
  "typeAnnotation",
  "typeParameters",
  "typeArguments",
  "returnType",
  "superTypeArguments",
  "superTypeParameters",
  "implements",
]);

// TypeScript nodes that contain values; every other `TS*` node is a type.
const VALUE_TS_NODES = new Set([
  "TSAsExpression",
  "TSSatisfiesExpression",
  "TSNonNullExpression",
  "TSTypeAssertion",
  "TSInstantiationExpression",
  "TSEnumDeclaration",
  "TSEnumBody",
  "TSEnumMember",
  "TSModuleDeclaration",
  "TSModuleBlock",
  "TSExportAssignment",
  "TSImportEqualsDeclaration",
  "TSExternalModuleReference",
  "TSParameterProperty",
  "TSDeclareFunction",
  "TSEmptyBodyFunctionExpression",
  "TSAbstractMethodDefinition",
  "TSAbstractPropertyDefinition",
  "TSAbstractAccessorProperty",
  "TSNamespaceExportDeclaration",
]);

export function isTypeNode(node) {
  return node.type.startsWith("TS") && !VALUE_TS_NODES.has(node.type);
}

// SWC represents a call after the first `?.` of a chain as `OptCall` inside
// `OptChainExpr`, not as `CallExpr`; ESTree keeps it a `CallExpression`.
const optionalCalls = new WeakSet();

function markChain(chain) {
  const spine = [];
  for (let node = chain.expression; node; ) {
    if (node.type === "CallExpression") {
      spine.push(node);
      node = node.callee;
    } else if (node.type === "MemberExpression") {
      spine.push(node);
      node = node.object;
    } else if (node.type === "TSNonNullExpression") {
      node = node.expression;
    } else {
      break;
    }
  }
  // Walk from the innermost link outwards: everything after an optional link
  // is part of the optional chain.
  let optional = false;
  for (let index = spine.length - 1; index >= 0; index--) {
    const node = spine[index];
    if (node.optional) optional = true;
    if (optional && node.type === "CallExpression") optionalCalls.add(node);
  }
}

// A `CallExpr` in SWC terms: not part of an optional chain.
export function isPlainCall(node) {
  return node.type === "CallExpression" && !optionalCalls.has(node);
}

export class Visitor {
  constructor(scopes = new ScopeStack()) {
    this.scopes = scopes;
  }

  visit(node) {
    if (isTypeNode(node)) return node;
    if (node.type === "ChainExpression") markChain(node);

    const scoped = isScope(node) && scopeKeyOf(node) === undefined;
    if (scoped) this.scopes.push(node);
    try {
      const handler = this.handlerFor(node);
      if (handler) return handler.call(this, node);
      this.visitChildren(node);
      return node;
    } finally {
      if (scoped) this.scopes.pop();
    }
  }

  handlerFor(node) {
    if (node.type === "CallExpression" && optionalCalls.has(node)) return undefined;
    const handler = this[node.type];
    return typeof handler === "function" ? handler : undefined;
  }

  visitChildren(node) {
    const scopeKey = scopeKeyOf(node);
    for (const key of Object.keys(node)) {
      if (TYPE_KEYS.has(key)) continue;
      if (key === scopeKey) {
        this.scopes.push(node);
        try {
          this.visitKey(node, key);
        } finally {
          this.scopes.pop();
        }
      } else {
        this.visitKey(node, key);
      }
    }
  }

  visitKey(node, key) {
    const value = node[key];
    if (Array.isArray(value)) {
      for (let index = 0; index < value.length; index++) {
        const item = value[index];
        if (isNode(item)) value[index] = this.visit(item);
      }
    } else if (isNode(value)) {
      node[key] = this.visit(value);
    }
  }
}
