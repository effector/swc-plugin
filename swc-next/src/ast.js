// Builders for the ESTree nodes the plugin generates, in the shapes swc-next's
// parser produces. Generated nodes carry no source positions, which swc-next
// encodes as a dummy span, like `DUMMY_SP` in the Wasm plugin.

export const identifier = (name) => ({ type: "Identifier", name });

export const literal = (value) =>
  typeof value === "string" ? { type: "Literal", value } : { type: "Literal", value, raw: String(value) };

export const property = (key, value) => ({
  type: "Property",
  key: identifier(key),
  value,
  kind: "init",
  method: false,
  shorthand: false,
  computed: false,
});

export const object = (entries) => ({
  type: "ObjectExpression",
  properties: entries.map(([key, value]) => property(key, value)),
});

export const array = (elements) => ({ type: "ArrayExpression", elements });

export const call = (callee, args) => ({
  type: "CallExpression",
  callee,
  arguments: args,
  optional: false,
});

export const arrow = (body) => ({
  type: "ArrowFunctionExpression",
  id: null,
  generator: false,
  async: false,
  params: [],
  body,
  expression: true,
});

export const member = (object, name) => ({
  type: "MemberExpression",
  object,
  property: identifier(name),
  computed: false,
  optional: false,
});

export const importMeta = () => ({
  type: "MetaProperty",
  meta: identifier("import"),
  property: identifier("meta"),
});

export const logicalOr = (left, right) => ({ type: "LogicalExpression", left, right, operator: "||" });

export const parenthesized = (expression) => ({ type: "ParenthesizedExpression", expression });

export const importDeclaration = (specifiers, source) => ({
  type: "ImportDeclaration",
  specifiers: specifiers.map(([imported, local]) => ({
    type: "ImportSpecifier",
    imported: identifier(imported),
    local: identifier(local),
  })),
  source: literal(source),
  attributes: [],
  phase: null,
});

// `export { local as exported, ... };`
export const exportNamed = (entries) => ({
  type: "ExportNamedDeclaration",
  declaration: null,
  specifiers: entries.map(([local, exported]) => ({
    type: "ExportSpecifier",
    local: identifier(local),
    exported: identifier(exported),
    exportKind: "value",
  })),
  source: null,
  exportKind: "value",
  attributes: [],
});

export const constDeclaration = (name, init) => ({
  type: "VariableDeclaration",
  kind: "const",
  declarations: [{ type: "VariableDeclarator", id: identifier(name), init }],
});

export const ifStatement = (test, expression) => ({
  type: "IfStatement",
  test,
  consequent: { type: "ExpressionStatement", expression },
  alternate: null,
});

// `ModuleItem::ModuleDecl` in SWC.
const CLASS_MEMBERS = new Set(["MethodDefinition", "PropertyDefinition", "AccessorProperty"]);

// A computed key of a class member that SWC's decorators transform moves out
// of the class: all but bare identifiers.
export function isHoistedKey(member) {
  return CLASS_MEMBERS.has(member.type) && member.computed && member.key.type !== "Identifier";
}

const MODULE_DECLARATIONS = new Set([
  "ImportDeclaration",
  "ExportNamedDeclaration",
  "ExportDefaultDeclaration",
  "ExportAllDeclaration",
]);

// `position(|item| matches!(item, ModuleItem::ModuleDecl(..))).unwrap_or(0)`
export function firstModuleDeclaration(program) {
  const index = program.body.findIndex((item) => MODULE_DECLARATIONS.has(item.type));
  return index === -1 ? 0 : index;
}

// `PropName` keys that `TryKeyOf` understands: identifiers and strings.
export function propertyKey(prop) {
  if (prop.type !== "Property") return undefined;
  if (prop.method || prop.kind !== "init") return undefined;
  if (prop.shorthand) return prop.key.name;
  if (prop.computed) return undefined;
  if (prop.key.type === "Identifier") return prop.key.name;
  if (prop.key.type === "Literal" && typeof prop.key.value === "string") return prop.key.value;
  return undefined;
}

// `KeyValueProp` in an object literal (not a method, getter, setter or
// shorthand).
export function isKeyValue(prop) {
  return prop.type === "Property" && prop.kind === "init" && !prop.method && !prop.shorthand;
}

export function isNode(value) {
  return value !== null && typeof value === "object" && typeof value.type === "string";
}

// SWC hosts (@swc/core, Rspack's builtin:swc-loader) strip TypeScript before
// they run Wasm plugins, while swc-next runs `afterParse` plugins on the
// TypeScript AST. Where TypeScript syntax would change the output, the passes
// use these helpers to transform what the Wasm plugin transforms.

const TS_EXPRESSIONS = new Set([
  "TSAsExpression",
  "TSSatisfiesExpression",
  "TSNonNullExpression",
  "TSTypeAssertion",
  "TSInstantiationExpression",
]);

// `x as T`, `x satisfies T`, `x!`, `<T>x` and `x<T>` become `x`.
export function stripTypeScript(node) {
  while (node != null && TS_EXPRESSIONS.has(node.type)) node = node.expression;
  return node;
}

// Enums and namespaces are lowered to functions.
export function isLoweredToFunction(node) {
  return node.type === "TSEnumDeclaration" || node.type === "TSModuleDeclaration";
}
