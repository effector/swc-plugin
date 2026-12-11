// SWC's `hygiene` pass (`rename` in normal mode, swc_ecma_transforms_base),
// which SWC hosts run after Wasm plugins. The Wasm plugin names its
// identifiers with `private_ident!`, and hygiene decides their final names,
// renaming the file's own bindings when they share a name:
//
// - In each scope, bindings are named in the order they are declared: the
//   first one keeps its name and the others get the lowest free suffix
//   (`_effector$factory1`).
// - A name is not free if the scope uses another binding with it, or if the
//   file uses it as a global.
//
// Suffixes only lengthen names, so only names that start with `_effector$`
// can be involved, and other identifiers are not tracked.
import { exportNamed, isNode } from "./ast.js";
import { isScope, ScopeStack } from "./scope.js";
import { TYPE_KEYS, isTypeNode } from "./visitor.js";

const PREFIX = "_effector$";

class Scope {
  constructor(kind, parent) {
    this.kind = kind; // "fn" or "block"
    this.parent = parent;
    this.queue = []; // declared bindings, in order
    this.declared = new Set();
    this.all = new Set(); // bindings this scope or a child declares or uses
    this.children = [];
    this.hoisted = []; // `var`s and functions declared in a block
    this.exprName = false; // holds only the name of a function or class expression
  }

  addDecl(id) {
    this.all.add(id);
    if (!this.declared.has(id)) {
      this.declared.add(id);
      this.queue.push(id);
    }
  }

  declares(id) {
    return this.declared.has(id) || this.children.some((child) => child.declares(id));
  }
}

// A namespace with runtime code, as TypeScript defines it.
function isInstantiated(namespace) {
  const body = namespace.body;
  if (body == null) return false;
  if (body.type === "TSModuleDeclaration") return isInstantiated(body);
  return body.body.some(function instantiates(statement) {
    switch (statement.type) {
      case "TSInterfaceDeclaration":
      case "TSTypeAliasDeclaration":
        return false;
      case "TSModuleDeclaration":
        return isInstantiated(statement);
      case "ExportNamedDeclaration":
        return statement.declaration == null || instantiates(statement.declaration);
      default:
        return true;
    }
  });
}

// Exported declarations that TypeScript stripping removes. It keeps exported
// `const enum`s.
const isErased = (node) =>
  node.declare === true ||
  node.type === "TSDeclareFunction" ||
  (node.type === "TSModuleDeclaration" && !isInstantiated(node));

// `exporting` for the exported declarations of a namespace, which stripping
// turns into properties of the namespace. They are not bindings, but
// stripping also turns the identifiers of the namespace that have their names
// into these properties, so the plugin's identifiers that the namespace uses
// must not take them.
const PROPERTY = { push() {} };

const hasDefaultOrRest = (fn) =>
  fn.params.some((param) => param.type === "RestElement" || param.type === "AssignmentPattern");

// Walks a program the way SWC's hygiene analyzer does, telling references
// from declarations, for the identifiers that `tracks` selects.
export class BindingAnalyzer {
  constructor({ generated = new Map(), tracks = (name) => name.startsWith(PREFIX) } = {}) {
    this.generated = generated; // name in the AST -> intended name
    this.tracks = tracks;
    this.used = new Set(); // ids with a reference
    this.lexical = new ScopeStack();
    this.root = new Scope("fn", null);
    this.scope = this.root;

    this.bindings = new Map(); // lexical scope node -> name -> id
    this.generatedIds = new Map();
    this.globals = new Map();
    this.declaredGenerated = new Set();

    this.occurrences = []; // [id, rename(name)]
    this.exports = []; // exported declarations: { item, bindings: [[identifier, name]] }
    this.exporting = null;
    this.namespaces = []; // namespace bodies: { properties, usesGenerated }
  }

  // `Id`: generated identifiers are one binding per name; the file's
  // identifiers resolve lexically, and those that do not resolve are globals.
  idFor(name) {
    const intended = this.generated.get(name);
    if (intended !== undefined) {
      let id = this.generatedIds.get(name);
      if (id === undefined) this.generatedIds.set(name, (id = { name: intended, generated: true }));
      return id;
    }
    if (!this.tracks(name)) return undefined;

    const scope = this.lexical.resolve(name);
    if (scope === null) {
      let id = this.globals.get(name);
      if (id === undefined) this.globals.set(name, (id = { name, global: true }));
      return id;
    }
    let names = this.bindings.get(scope);
    if (names === undefined) this.bindings.set(scope, (names = new Map()));
    let id = names.get(name);
    if (id === undefined) names.set(name, (id = { name }));
    return id;
  }

  addDecl(id, belongsToFunction) {
    if (belongsToFunction && this.scope.kind === "block") this.scope.hoisted.push(id);
    else this.scope.addDecl(id);
    if (id.generated) this.declaredGenerated.add(id);
  }

  addUsage(id) {
    this.scope.all.add(id);
    this.used.add(id);
    if (id.generated) for (const namespace of this.namespaces) namespace.usesGenerated = true;
  }

  // The id of a binding declared in `scope`, if it was seen.
  binding(scope, name) {
    return this.bindings.get(scope)?.get(name);
  }

  enter(kind) {
    this.scope = new Scope(kind, this.scope);
  }

  exit() {
    const child = this.scope;
    const parent = child.parent;
    this.scope = parent;
    if (child.hoisted.length > 0) {
      // A fake usage keeps the block from reusing the name.
      for (const id of child.hoisted) child.all.add(id);
      if (parent.kind === "fn") for (const id of child.hoisted) parent.addDecl(id);
      else parent.hoisted.push(...child.hoisted);
    }
    parent.children.push(child);
  }

  lex(node, fn) {
    const scoped = isScope(node);
    if (scoped) this.lexical.push(node);
    try {
      fn();
    } finally {
      if (scoped) this.lexical.pop();
    }
  }

  record(id, rename) {
    this.occurrences.push([id, rename]);
  }

  // An identifier in an expression.
  reference(node, rename = (name) => (node.name = name)) {
    const id = this.idFor(node.name);
    if (id === undefined) return;
    this.addUsage(id);
    this.record(id, rename);
  }

  // A binding identifier.
  declare(node, belongsToFunction, exporting) {
    if (exporting === PROPERTY) return this.namespaces.at(-1).properties.push(node.name);
    const id = this.idFor(node.name);
    if (id === undefined) return;
    this.addDecl(id, belongsToFunction);
    this.record(id, (name) => (node.name = name));
    exporting?.push([node, node.name]);
  }

  takeExporting() {
    const exporting = this.exporting;
    this.exporting = null;
    return exporting;
  }

  visit(node) {
    if (!isNode(node) || isTypeNode(node)) return;
    const handler = this[node.type];
    if (typeof handler === "function") handler.call(this, node);
    else this.visitChildren(node);
  }

  visitChildren(node) {
    for (const key of Object.keys(node)) {
      if (TYPE_KEYS.has(key)) continue;
      const value = node[key];
      if (Array.isArray(value)) for (const item of value) this.visit(item);
      else if (isNode(value)) this.visit(value);
    }
  }

  visitAll(nodes) {
    for (const node of nodes) this.visit(node);
  }

  // `decl` is true for declarations and false for assignment targets.
  pattern(node, decl, belongsToFunction, exporting) {
    if (!isNode(node)) return;
    switch (node.type) {
      case "Identifier":
        if (decl) this.declare(node, belongsToFunction, exporting);
        else this.reference(node);
        break;
      case "ObjectPattern":
        for (const prop of node.properties) {
          if (prop.type === "RestElement") {
            this.pattern(prop.argument, decl, belongsToFunction, exporting);
          } else if (prop.shorthand) {
            this.shorthandPattern(prop, decl, belongsToFunction, exporting);
          } else {
            if (prop.computed) this.visit(prop.key);
            this.pattern(prop.value, decl, belongsToFunction, exporting);
          }
        }
        break;
      case "ArrayPattern":
        for (const element of node.elements) this.pattern(element, decl, belongsToFunction, exporting);
        break;
      case "AssignmentPattern":
        this.pattern(node.left, decl, belongsToFunction, exporting);
        this.visit(node.right);
        break;
      case "RestElement":
        this.pattern(node.argument, decl, belongsToFunction, exporting);
        break;
      default:
        this.visit(node);
    }
  }

  // `{ a }` and `{ a = 1 }` become `{ a: a1 }` and `{ a: a1 = 1 }`.
  shorthandPattern(prop, decl, belongsToFunction, exporting) {
    const value = prop.value.type === "AssignmentPattern" ? prop.value.left : prop.value;
    if (exporting === PROPERTY) this.namespaces.at(-1).properties.push(value.name);
    const id = exporting === PROPERTY ? undefined : this.idFor(value.name);
    if (id !== undefined) {
      if (decl) this.addDecl(id, belongsToFunction);
      else this.addUsage(id);
      this.record(id, (name) => {
        expandShorthand(prop, value);
        value.name = name;
      });
      exporting?.push([value, value.name]);
    }
    if (prop.value.type === "AssignmentPattern") this.visit(prop.value.right);
  }

  params(fn) {
    for (const param of fn.params) {
      if (param.type === "TSParameterProperty") {
        this.visitAll(param.decorators ?? []);
        this.pattern(param.parameter, true, true);
      } else {
        this.visitAll(param.decorators ?? []);
        this.pattern(param, true, true);
      }
    }
  }

  // `visit_function`: parameters and the body share a function scope, and
  // the body block gets a block scope inside it.
  functionScope(fn, decorators = []) {
    this.lex(fn, () => {
      this.enter("fn");
      this.visitAll(decorators);
      this.params(fn);
      this.visit(fn.body);
      this.exit();
    });
  }

  // Statements of a loop or catch body, without a scope of their own.
  bodyStatements(body) {
    if (body.type === "BlockStatement") this.lex(body, () => this.visitAll(body.body));
    else this.visit(body);
  }

  Program(node) {
    this.lex(node, () => this.visitAll(node.body));
  }

  Identifier(node) {
    this.reference(node);
  }

  ImportDeclaration(node) {
    for (const specifier of node.specifiers) {
      const local = specifier.local;
      const id = this.idFor(local.name);
      if (id === undefined) continue;
      this.addDecl(id, true);
      this.record(id, (name) => {
        if (specifier.imported === local) specifier.imported = { ...local };
        local.name = name;
      });
    }
  }

  ExportNamedDeclaration(node) {
    if (node.declaration != null) {
      // Only declarations that stripping keeps are re-exported when renamed.
      const bindings = [];
      if (this.lexical.current()?.type === "TSModuleBlock") this.exporting = PROPERTY;
      else if (!isErased(node.declaration)) this.exporting = bindings;
      this.visit(node.declaration);
      this.exporting = null;
      if (bindings.length > 0) this.exports.push({ item: node, bindings });
      return;
    }
    if (node.source != null || node.exportKind === "type") return;
    for (const specifier of node.specifiers) {
      const local = specifier.local;
      if (local.type !== "Identifier" || specifier.exportKind === "type") continue;
      this.reference(local, (name) => {
        if (specifier.exported === local) specifier.exported = { ...local };
        local.name = name;
      });
    }
  }

  ExportAllDeclaration() {}

  ExportDefaultDeclaration(node) {
    const declaration = node.declaration;
    if (declaration.type === "FunctionDeclaration") {
      if (declaration.id != null) this.declare(declaration.id, true);
      this.FunctionExpression(declaration);
    } else if (declaration.type === "ClassDeclaration") {
      if (declaration.id != null) this.declare(declaration.id, false);
      this.enter("fn");
      this.classParts(declaration);
      this.exit();
    } else {
      this.visit(declaration);
    }
  }

  VariableDeclaration(node) {
    const exporting = this.takeExporting();
    const belongsToFunction = node.kind === "var";
    for (const declarator of node.declarations) {
      this.pattern(declarator.id, true, belongsToFunction, exporting);
      this.visit(declarator.init);
    }
  }

  FunctionDeclaration(node) {
    const exporting = this.takeExporting();
    const hasRest = hasDefaultOrRest(node);
    let id;
    if (node.id != null) {
      id = this.idFor(node.id.name);
      if (id !== undefined) {
        this.declare(node.id, true, exporting);
        if (hasRest) this.addUsage(id);
      }
    }
    this.lex(node, () => {
      this.enter("fn");
      if (hasRest && id !== undefined) this.addUsage(id);
      this.params(node);
      this.visit(node.body);
      this.exit();
    });
  }

  FunctionExpression(node) {
    if (node.id == null) {
      this.functionScope(node);
      return;
    }
    this.lex(node, () => {
      this.enter("fn");
      this.scope.exprName = true;
      const id = this.idFor(node.id.name);
      if (id !== undefined) this.declare(node.id, true);
      this.enter("fn");
      if (id !== undefined && hasDefaultOrRest(node)) this.addUsage(id);
      this.params(node);
      this.visit(node.body);
      this.exit();
      this.exit();
    });
  }

  ArrowFunctionExpression(node) {
    this.lex(node, () => {
      this.enter("fn");
      for (const param of node.params) this.pattern(param, true, false);
      this.visit(node.body);
      this.exit();
    });
  }

  classParts(node) {
    this.visitAll(node.decorators ?? []);
    this.visit(node.body);
    this.visit(node.superClass);
  }

  ClassDeclaration(node) {
    const exporting = this.takeExporting();
    if (node.id != null) this.declare(node.id, false, exporting);
    this.classParts(node);
  }

  // The name of a class expression is in scope in its body only (`scopeKeyOf`).
  ClassExpression(node) {
    this.enter("block");
    if (node.id != null) {
      this.scope.exprName = true;
      this.lex(node, () => this.declare(node.id, false));
    }
    this.visitAll(node.decorators ?? []);
    this.lex(node, () => this.visit(node.body));
    this.visit(node.superClass);
    this.exit();
  }

  MethodDefinition(node) {
    if (node.computed) this.visit(node.key);
    this.functionScope(node.value, node.kind === "constructor" ? [] : (node.decorators ?? []));
  }

  PropertyDefinition(node) {
    if (node.computed) this.visit(node.key);
    this.visit(node.value);
    this.visitAll(node.decorators ?? []);
  }

  AccessorProperty(node) {
    this.PropertyDefinition(node);
  }

  StaticBlock(node) {
    this.lex(node, () => {
      this.enter("fn");
      this.visitAll(node.body);
      this.exit();
    });
  }

  Property(node) {
    if (node.shorthand && node.value.type === "Identifier") {
      const value = node.value;
      this.reference(value, (name) => {
        expandShorthand(node, value);
        value.name = name;
      });
      return;
    }
    if (node.computed) this.visit(node.key);
    this.visit(node.value);
  }

  BlockStatement(node) {
    this.lex(node, () => {
      this.enter("block");
      this.visitAll(node.body);
      this.exit();
    });
  }

  CatchClause(node) {
    this.lex(node, () => {
      this.enter("block");
      this.bodyStatements(node.body);
      this.pattern(node.param, true, false);
      this.exit();
    });
  }

  ForStatement(node) {
    this.lex(node, () => {
      this.enter("block");
      this.visit(node.init);
      this.visit(node.test);
      this.visit(node.update);
      this.enter("block");
      this.bodyStatements(node.body);
      this.exit();
      this.exit();
    });
  }

  ForInStatement(node) {
    this.lex(node, () => {
      this.enter("block");
      if (node.left.type === "VariableDeclaration") this.visit(node.left);
      else this.pattern(node.left, false);
      this.visit(node.right);
      this.enter("block");
      this.bodyStatements(node.body);
      this.exit();
      this.exit();
    });
  }

  ForOfStatement(node) {
    this.ForInStatement(node);
  }

  SwitchStatement(node) {
    this.visit(node.discriminant);
    this.lex(node, () => this.visitAll(node.cases));
  }

  AssignmentExpression(node) {
    this.pattern(node.left, false);
    this.visit(node.right);
  }

  MemberExpression(node) {
    this.visit(node.object);
    if (node.computed) this.visit(node.property);
  }

  MetaProperty() {}

  LabeledStatement(node) {
    this.visit(node.body);
  }

  BreakStatement() {}

  ContinueStatement() {}

  JSXOpeningElement(node) {
    this.jsxName(node.name);
    this.visitAll(node.attributes);
  }

  JSXClosingElement(node) {
    this.jsxName(node.name);
  }

  // `<div>` is a string, `<div.x>` is not.
  jsxName(name) {
    if (name.type === "JSXIdentifier" && /^[a-z]/.test(name.name)) return;
    let object = name;
    while (object.type === "JSXMemberExpression") object = object.object;
    if (object.type === "JSXIdentifier") this.reference(object);
  }

  JSXAttribute(node) {
    this.visit(node.value);
  }

  // TypeScript. Enums and namespaces with runtime code are lowered to `var`s,
  // and a namespace's body to a function. Enums, namespaces with values and
  // declared functions are values to swc-next even when it erases them
  // (`const enum`, `declare`), so they clash with an import of the same name:
  // they take part in hygiene too.
  TSEnumDeclaration(node) {
    this.declare(node.id, true, this.takeExporting());
    this.visitChildren(node);
  }

  TSEnumMember(node) {
    this.visit(node.initializer);
  }

  TSModuleDeclaration(node) {
    const exporting = this.takeExporting();
    // `namespace A.B {}` declares `A`.
    let id = node.id;
    while (id.type === "TSQualifiedName") id = id.left;
    if (id.type === "Identifier" && node.kind !== "global" && isInstantiated(node)) {
      this.declare(id, true, exporting);
    }
    if (node.body == null) return;
    this.enter("fn");
    this.visit(node.body);
    this.exit();
  }

  TSModuleBlock(node) {
    const namespace = { properties: [], usesGenerated: false };
    this.namespaces.push(namespace);
    this.lex(node, () => this.visitAll(node.body));
    this.namespaces.pop();
    if (!namespace.usesGenerated) return;
    // Hygiene gives these names to no binding, as it does to globals.
    for (const name of namespace.properties) {
      if (this.tracks(name) && !this.globals.has(name)) this.globals.set(name, { name, global: true });
    }
  }

  TSDeclareFunction(node) {
    const exporting = this.takeExporting();
    if (node.id != null) this.declare(node.id, true, exporting);
  }

  TSImportEqualsDeclaration(node) {
    let reference = node.moduleReference;
    while (reference.type === "TSQualifiedName") reference = reference.left;
    if (reference.type === "Identifier") this.reference(reference);
  }

  // The names hygiene gives to the tracked bindings.
  rename() {
    for (const id of this.generatedIds.values()) {
      if (!this.declaredGenerated.has(id)) this.globals.set(id.name, id);
    }
    const preserved = new Set(this.globals.keys());

    prepare(this.root);
    const to = new Map();
    renameScope(this.root, to, new Map(), preserved);
    return (id) => to.get(id) ?? id.name;
  }
}

// `prepare_renaming`: a scope uses what its children declare or use.
function prepare(scope) {
  for (const child of scope.children) {
    prepare(child);
    for (const id of child.all) scope.all.add(id);
  }
}

// `rename_in_normal_mode` with `HygieneRenamer`.
function renameScope(scope, to, reverse, preserved) {
  const latest = new Map();
  for (const id of scope.queue) {
    if (to.has(id)) continue;
    let n = latest.get(id.name) ?? 0;
    for (;;) {
      const symbol = n === 0 ? id.name : `${id.name}${n}`;
      n++;
      if (preserved.has(symbol) && (!scope.exprName || capturesKeptName(scope, symbol, id))) continue;
      if (canRename(scope, id, symbol, reverse)) {
        latest.set(id.name, n);
        let ids = reverse.get(symbol);
        if (ids === undefined) reverse.set(symbol, (ids = []));
        ids.push(id);
        to.set(id, symbol);
        break;
      }
    }
  }
  for (const child of scope.children) renameScope(child, to, reverse, preserved);
}

function canRename(scope, id, symbol, reverse) {
  for (const other of reverse.get(symbol) ?? []) {
    if (other !== id && scope.all.has(other)) return false;
  }
  return true;
}

function capturesKeptName(scope, symbol, except) {
  for (const used of scope.all) {
    if (used.name === symbol && used !== except && !scope.children.some((child) => child.declares(used))) {
      return true;
    }
  }
  return false;
}

function expandShorthand(prop, value) {
  if (prop.key === value) prop.key = { ...value };
  prop.shorthand = false;
}

/**
 * Give the plugin's generated identifiers, and the file's bindings that share
 * their names, the names SWC's hygiene gives them. `generated` maps each
 * generated name in the AST to the name the Wasm plugin gives it.
 */
export function applyHygiene(program, generated) {
  const analyzer = new BindingAnalyzer({ generated });
  analyzer.visit(program);
  const nameOf = analyzer.rename();

  for (const [id, rename] of analyzer.occurrences) rename(nameOf(id));

  // `export const a = 1` with `a` renamed becomes `const a1 = 1;` and
  // `export { a1 as a };`, which lists only the renamed bindings.
  for (const { item, bindings } of analyzer.exports) {
    const renamed = bindings.filter(([identifier, name]) => identifier.name !== name);
    if (renamed.length === 0) continue;
    const index = program.body.indexOf(item);
    if (index === -1) continue;
    // A `const enum` that is not exported is removed.
    if (item.declaration.type === "TSEnumDeclaration") item.declaration.const = false;
    program.body.splice(
      index,
      1,
      item.declaration,
      exportNamed(renamed.map(([identifier, name]) => [identifier.name, name])),
    );
  }
}
