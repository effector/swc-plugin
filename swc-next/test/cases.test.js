// Edge cases beyond the Rust fixtures, each compared with the Wasm plugin.
import assert from "node:assert/strict";
import test from "node:test";

import { assertParity } from "./harness.js";

const ALL = { addNames: true, addLoc: true, debugSids: true };

export const defaults = { filename: "src/input.js" };

export const cases = {
  "scope: shadowed imports": {
    config: ALL,
    source: `
import { createStore, createEvent } from "effector";
function a(createStore) { return createStore(0); }
function b() { if (x) { var createStore = y; } return createStore(1); }
function c() { { let createEvent = z; createEvent(); } return createEvent(); }
try {} catch (createStore) { createStore(2); }
const d = class createStore { m() { return createStore(3); } };
function e() { { function createStore() {} createStore(4); } createStore(5); }
for (let createEvent of xs) createEvent();
for (const createEvent in xs) createEvent();
for (let createEvent = 0; ; ) createEvent();
const f = function createEvent() { return createEvent(); };
const g = ({ createStore }) => createStore(6);
const h = ([createEvent = 1], ...[createStore]) => createEvent() + createStore();
switch (k) { case 1: let createStore = 1; createStore(7); }
class K { static { var createStore = 1; createStore(8); } m(createEvent) { createEvent(); } }
function hoisted() { createStore(9); var createStore; }
function late() { createStore(10); { var createStore; } }
const $ok = createStore(11);
const ev = createEvent();
`,
  },

  "scope: parameter defaults, switch discriminants and superclasses": {
    config: ALL,
    source: `
import { createStore } from "effector";
function f1(x = createStore(1)) { var createStore; }
const f2 = (x = createStore(2)) => { var createStore; };
const o = { m(x = createStore(3)) { var createStore; } };
class K { m(x = createStore(4)) { var createStore; } }
const f5 = function createStore(x = createStore(5)) {};
function f6({ [createStore(6)]: y }) { var createStore; }
function f7(createStore, x = createStore(7)) {}
function f8(x = createStore(8)) { { var createStore; } }
function f9() { { var createStore; } return createStore(9); }
switch (createStore(10)) { default: let createStore; }
switch (createStore(11)) { case createStore(12): let createStore; }
for (let createStore of [createStore(13)]) {}
{ class createStore extends createStore(14) {} }
const C = class createStore extends createStore(15) {};
const D = class createStore { m() { return createStore(16); } };
`,
  },

  "scope: effector namespace and default imports": {
    config: ALL,
    source: `
import * as effector from "effector";
import fx from "effector/compat";
const $a = effector.createStore(0);
const b = fx.createEvent();
function f(effector) { return effector.createStore(1) + effector.sample(x); }
const c = (effector).createStore(2);
const d = effector["createStore"](3);
const e = effector?.createStore(4);
const g = effector.fork();
const h = effector.useUnit($a);
`,
  },

  "scope: the last default import wins": {
    config: ALL,
    source: `
import e from "effector";
import r from "effector-react";
const a = e.combine(x, y);
const b = r.combine(x, y);
const c = e.createStore(0);
`,
  },

  "imports: string names, aliases and type-only": {
    config: ALL,
    source: `
import { "createStore" as cs, createEvent as ev, sample as s, foo } from "effector";
import { useUnit } from "effector-react/scope";
import { reflect } from "@effector/reflect";
export { createStore } from "effector";
const $a = cs(0);
const b = ev();
s({ clock: b, target: $a });
foo(1);
`,
  },

  "domain methods: enabled": {
    config: ALL,
    source: `
const $a = domain.store(0);
const b = this.domain.createEvent();
const c = api.event();
const d = x.domain();
const e = foo.effect(fn);
const f = foo.createDomain("f");
const g = foo["createStore"](0);
const h = foo.createStore?.(0);
const i = (foo).createStore(0);
const j = super_.createStore(0);
`,
  },

  "domain methods: disabled": {
    config: { ...ALL, transformLegacyDomainMethods: false },
    source: `
import * as effector from "effector";
const $a = domain.store(0);
const b = domain.createEvent();
const c = effector.createEvent();
`,
  },

  "domain methods: the non-legacy option name": {
    config: { ...ALL, transformDomainMethods: false },
    source: `const $a = domain.store(0);`,
  },

  "names: where units take their names from": {
    config: ALL,
    source: `
import { createStore, createEvent, createEffect } from "effector";
const obj = {
  a: createStore(0),
  "b-c": createEvent(),
  [k]: createStore(1),
  ["s"]: createStore(1.5),
  2: createStore(2),
  d() { return createStore(3); },
  get e() { return createEvent(); },
  set e(v) { createEvent(); },
  f: () => createStore(4),
  g,
  ...spread(createStore(4.5)),
};
class S {
  store = createStore(5);
  static ev = createEvent();
  #p = createStore(6);
  m() { this.x = createStore(7); super.y = createStore(8); this.#p = createStore(8.5); }
}
let z;
z = createStore(9);
obj.k = createEvent();
obj[k] = createEvent();
(z) = createStore(10);
((obj.w)) = createStore(10.5);
z ||= createStore(10.75);
const { p = createStore(11) } = obj;
({ q = createStore(12), r: { s = createStore(12.5) } } = obj);
[z = createStore(12.75)] = [];
const n = new Foo(createStore(13));
const t = tag\`\${createStore(14)}\`;
const w = foo(createStore(15));
const v = foo?.(createStore(16));
const u = foo().bar?.baz(createStore(16.5)).qux(createStore(16.75));
const aw = await createEffect(17);
export default createStore(18);
const nested = { outer: { inner: createStore(19) } };
const arr = [createStore(20)];
const cond = x ? createStore(21) : createEvent();
const seq = (0, createStore)(22);
const paren = (createStore)(23);
const logical = x && createStore(24);
const fnName = function () { return createStore(25); };
const chained = createStore(26).on(ev, (s) => s).map(createEvent());
label: { const inLabel = createStore(27); }
const cls = class { static s = createStore(28); };
const tpl = \`\${createStore(29)}\`;
const viaCallee = createStore(30)(createStore(31));
`,
  },

  "arguments: shapes of unit creators and operators": {
    config: ALL,
    source: `
import { createStore, createEvent, createEffect, createDomain, restore, attach, forward,
  sample, combine, split, createApi, merge, guard } from "effector";
import { createGate } from "effector-react";
createStore();
createStore(0, ...rest);
createStore(0, cfg, extra);
createStore(0, ...[cfg]);
createEvent(...args);
createEvent("n", cfg);
createEvent(cfg1, cfg2, cfg3);
createEvent({ name: "x" });
createEffect(async () => 1, { name: "fx" });
createDomain("d");
restore(fx);
restore(fx, 0);
restore(fx, 0, cfg);
restore(fx, 0, cfg, x);
attach();
attach(...cfgs);
attach(cfg, extra);
forward({ from, to });
forward(...x);
sample(...args);
combine($a, $b, (a, b) => a + b);
combine({ a: $a });
split({ source, match, cases });
split(source, match);
createApi($s, {});
createGate();
createGate("name", { a: 1 });
merge([a, b]);
merge([a, b], cfg);
guard({ source, filter, target });
import("./x").then((m) => createStore(32));
class A extends B { constructor() { super(createStore(33)); } }
`,
  },

  "positions: tabs, wide and zero-width chars, line breaks": {
    config: ALL,
    source:
      "\uFEFFimport { createStore } from 'effector';\r\n" +
      "\tconst $a = createStore(0);\r" +
      "const /*漢字😀*/ $b = createStore(1);\n" +
      " const s = 'é\u0301\u200d👩‍👩‍👧', $c = createStore(2);\n" +
      "\f\vconst $d = createStore(3);\n" +
      "const s2 = 'a\u2028b'; const $e = createStore(4);\n" +
      "/* \u2029 */ const $f = createStore(5);\n" +
      "const ｗｉｄｅ = 'ｆｕｌｌ', $g = createStore(6);\n" +
      "\u00a0\u3000const $h = createStore(7);\n" +
      "const t = '\u0000\u007f\u0085\u00ad\u1160\ud7b0', $i = createStore(8);\n",
  },

  "files: absolute filename": {
    config: ALL,
    filename: "/project/src/model.js",
    source: `import { createStore } from "effector"; const $a = createStore(0);`,
  },

  "files: Windows filename": {
    config: ALL,
    filename: "C:\\project\\src\\model.js",
    source: `import { createStore } from "effector"; const $a = createStore(0);`,
  },

  "files: no filename": {
    config: ALL,
    filename: undefined,
    source: `import { createStore } from "effector"; const $a = createStore(0);`,
  },

  "files: non-ASCII filename": {
    config: ALL,
    filename: "src/модель 🙂.js",
    source: `import { createStore } from "effector"; const $a = createStore(0);`,
  },

  "files: long names hash every block": {
    config: { addNames: true },
    filename: "src/a/very/long/path/to/some/deeply/nested/feature/model.js",
    source: `import { createStore } from "effector"; const $aVeryLongStoreNameThatSpansSeveralHashBlocks = createStore(0);`,
  },

  "factories: built-in modules": {
    config: { addNames: true, addLoc: true },
    source: `
import { debounce } from "patronum";
import { delay } from "patronum/delay";
import { not } from "patronumx";
import { chainRoute } from "atomic-router";
import { createQuery } from "@farfetched/core/extra";
import action from "effector-action";
import * as ns from "@withease/factories";
const a = debounce(x, 1);
const b = delay(x, 1);
const c = not(x);
const d = chainRoute({ route });
const e = createQuery({});
const f = action(x);
const g = ns.invoke(x);
`,
  },

  "factories: custom modules": {
    config: { factories: ["c/d", "@/f", "./src/factory", "./lib/../shared/factory"], addNames: false },
    filename: "src/model.js",
    source: `
import { a } from "c/d";
import { b } from "c/d/e";
import c from "@/f";
import { d } from "./factory";
import { e } from "../src/factory";
import { f } from "./factory.js";
import { g } from "../shared/factory";
import { h } from "./src/factory";
a(); b(); c(); d(); e(); f(); g(); h();
`,
  },

  "factories: relative imports with an absolute filename inside cwd": {
    config: { factories: ["./src/factory"] },
    filename: `${process.cwd()}/src/model.js`,
    source: `import { d } from "./factory"; const x = d();`,
  },

  "factories: relative imports with an absolute filename outside cwd": {
    config: { factories: ["./src/factory"] },
    filename: "/elsewhere/src/model.js",
    source: `import { d } from "./factory"; const x = d();`,
  },

  "factories: Windows paths": {
    config: { factories: ["./src/factory"] },
    filename: "C:\\project\\src\\model.js",
    source: `import { d } from "./factory"; const x = d();`,
  },

  "factories: shadowing, nesting and generated-name collisions": {
    config: { addNames: true },
    source: `
import { invoke } from "@withease/factories";
import { createStore } from "effector";
const _effector$factory = 1;
const a = invoke(() => invoke(other));
function f(invoke) { return invoke(x); }
const b = invoke(createStore(0));
`,
  },

  "factories: script without imports in the output": {
    config: { addNames: true },
    module: false,
    source: `const x = require("patronum"); x.debounce(1);`,
  },

  "hmr: es mode": {
    config: { hmr: "es", addNames: false },
    source: `
import { createStore, createEvent, sample } from "effector";
import { invoke } from "@withease/factories";
export const $a = createStore(0);
export default sample({ clock: createEvent() });
const obj = {
  get g() { return createStore(1); },
  set s(v = createStore(2)) { createEvent(); },
  m() { return createStore(3); },
  k: createStore(4),
};
class C { s = createStore(5); }
const fn = () => createStore(6);
function decl() { return createStore(7); }
const mapped = list.map((x) => x);
const deep = outer(inner(createStore(8)));
const optional = foo?.(createStore(9));
const optMap = $a?.map((x) => x);
import("./x").then(() => createStore(10));
const viaFactory = invoke(() => createStore(11));
if (x) { const inBlock = createStore(12); }
const _effector$region = "taken";
`,
  },

  "hmr: cjs mode with directives and no imports": {
    config: { hmr: "cjs" },
    source: `"use client";\n"use strict";\nconst a = list.map((x) => x);\nconst b = domain.createStore(0);`,
  },

  "hmr: script": {
    config: { hmr: "es" },
    module: false,
    source: `var a = list.filter(Boolean);`,
  },

  "hmr: detection is rejected": {
    config: { hmr: true },
    source: `import { createStore } from "effector"; createStore(0);`,
  },

  "force scope: hooks": {
    config: { forceScope: true },
    source: `
import { useUnit, useStore, useEvent, useList, useGate, useStoreMap } from "effector-react";
const a = useUnit($a);
const b = useUnit($a, { forceScope: false });
const c = useList($list, (x) => x);
const d = useList($list, { fn });
const e = useGate(Gate);
const f = useGate(Gate, props);
const g = useStoreMap($s, (s) => s.x);
const h = useStoreMap({ store: $s, keys: [], fn });
const i = useStoreMap({ "forceScope": false, store: $s });
const j = useStoreMap({ forceScope, store: $s });
const k = useStoreMap({ ["forceScope"]: false, store: $s });
const l = useStoreMap(({ store: $s }));
const m = useStoreMap(...args);
const n = useStoreMap($s, ...rest);
const o = memo(() => useUnit($a));
const p = (() => useUnit($b))();
function Component() { const q = useUnit($c); return wrap(useUnit($d)); }
const r = useStore?.($a);
const s = (useUnit)($a);
`,
  },

  "force scope: reflect": {
    config: { forceScope: { hooks: false, reflect: true } },
    source: `
import { reflect, list, variant } from "@effector/reflect";
const A = reflect({ view: Button, bind: {} });
const B = reflect({ view: Button, useUnitConfig: {} });
const C = reflect({ view: Button, "useUnitConfig": {} });
const D = list({ view: Item, source: $items });
const E = variant({ source: $kind, cases: {} });
const F = wrap(reflect({ view: Button }));
const G = reflect(config);
const H = reflect(({ view: Button }));
`,
  },

  "force scope: object options": {
    config: { forceScope: { hooks: true } },
    source: `
import { reflect } from "@effector/reflect";
import { useUnit } from "effector-react";
const A = reflect({ view: Button });
const b = useUnit($a);
`,
  },

  "typescript: syntax around units": {
    config: ALL,
    lang: "ts",
    source: `
import { createStore, createEvent, type Store } from "effector";
import type { Event } from "effector";
export const $a = createStore<number>(0);
export const b = createEvent<string>() as Event<string>;
export const c = createStore(0) satisfies Store<number>;
export const d = createStore(0)!;
export const e = <Store<number>>createStore(0);
export let f: Store<number>;
f = createStore(1);
(f as any) = createStore(2);
f! = createStore(3);
function g(createStore: () => void) { createStore(); }
class H { constructor(private createEvent: () => void) { createEvent(); } }
export namespace N { export const inNs = createStore(4); }
export enum E { A = 1 }
export abstract class J { abstract m(): void; s = createStore(7); }
export function over(a: string): void;
export function over(a: unknown) { return createStore(a); }
`,
  },

  "typescript: casts, non-null assertions and instantiations around callees": {
    config: { ...ALL, hmr: "es", forceScope: true },
    lang: "ts",
    source: `
import * as fx from "effector";
import { createStore, sample, type createEvent } from "effector";
import { useStoreMap, useUnit } from "effector-react";
import { reflect } from "@effector/reflect";
import { custom } from "./factory";
const $a = createStore!(0);
const $b = (createStore as typeof createStore)(1);
const $c = fx!.createStore(2);
const $d = (fx as any).createStore(3);
const m = custom!();
sample({ clock: $a, target: $b } satisfies object);
$a.watch!(console.log);
($a.watch as any)(console.log);
$a?.map!((x) => x);
let f: any, obj: any;
obj.y! = createStore(5);
export const App = () => {
  useUnit!($a);
  useStoreMap({ store: $a, keys: [], fn: (x) => x } as any);
  return reflect({ view: Button, bind: {} } satisfies object);
};
`,
  },

  "typescript: declarations that are erased or lowered": {
    differs: ["statement order"],
    config: { ...ALL, hmr: "cjs" },
    lang: "ts",
    filename: "src/model.ts",
    source: `
import type { Store } from "effector";
import { createStore, type createEvent } from "effector";
declare const ambient: number;
declare function declared(): void;
declare module "lib" { const s: Store<number>; }
declare global { var g: number; }
export type { Event } from "effector";
export declare const exported: number;
interface I { s: Store<number> }
type T = typeof createStore;
export namespace N { export const inNs = createStore(1); export namespace M { export let deep = createStore(2); } }
export namespace OnlyTypes { export type X = number; }
export enum E { A = foo(createStore(3)), B = 2 }
const E2 = () => { enum Inner { A = createStore(4) } };
class P {
  constructor(private x = createStore(5), public y?: number) {}
  declare d: number;
  abstract?: never;
  [key: string]: unknown;
  over(): void;
  over(a?: number) { return createStore(6); }
  q = createStore(7);
}
abstract class Q { abstract m(): void; abstract p: number; r = createStore(8); }
import r = require("r");
export import s = N.M;
export const top = createStore(9);
`,
  },

  // SWC's default decorators transform drops source positions, which makes the
  // Wasm plugin fail; the 2023-11 transform, which swc-next has too, keeps them.
  "decorators: units in decorators": {
    config: { ...ALL, hmr: "es" },
    lang: "ts",
    decorators: "2023-11",
    source: `
import { createStore, createEvent } from "effector";
@decorate(createStore(5)) class I { @prop(createEvent()) p = createStore(6); @m(createStore(7)) method() {} }
export const K = @wrap(createStore(8)) class {};
function f() { @inner(createStore(9)) class J {} }
`,
  },

  "decorators: units as decorators": {
    config: { ...ALL, hmr: "es" },
    lang: "ts",
    decorators: "2023-11",
    source: `
import { createStore, createEvent } from "effector";
let _dec = 1;
@createEvent() class A { @createEvent() m() {} @(flag ? createEvent() : other) p = 1; }
const B = @createEvent() class {};
`,
  },

  "decorators: classes in calls and functions": {
    differs: ["statement order"],
    config: { ...ALL, hmr: "es" },
    lang: "ts",
    decorators: "2023-11",
    source: `
import { createStore, createEvent } from "effector";
register(@decorate(createStore(1)) class {});
const make = () => @decorate(createStore(2)) class {};
export default @decorate(createStore(3)) class {}
`,
  },

  "hygiene: generated names declared after a binding of the file": {
    config: { factories: ["./src/f"], hmr: "es" },
    source: `
const _effector$factory = 1;
let _effector$region = 2, _effector$withRegion1 = 3;
import { f } from "./f";
import { createStore } from "effector";
export const a = f(), $s = createStore(_effector$factory);
`,
  },

  "hygiene: suffixes, nested scopes and globals": {
    config: { factories: ["./src/f"], hmr: "es" },
    source: `
import { f } from "./f";
import { createStore } from "effector";
const _effector$factory = 1, _effector$factory1 = 2, _effector$factory11 = 3;
function usesFactory(_effector$factory) { return f(_effector$factory); }
function noFactory(_effector$factory) { { var _effector$factory2; } return _effector$factory; }
const arrow = (_effector$factory = f()) => _effector$factory;
try {} catch (_effector$factory) { f(); }
for (const _effector$factory of []) f();
console.log(_effector$createNode, typeof _effector$region1);
export const $s = createStore(0);
`,
  },

  "hygiene: exports, shorthands and patterns": {
    config: { factories: ["./src/f"] },
    source: `
import { f } from "./f";
export const _effector$factory = 1, other = 2;
const o = { _effector$factory, nested: { _effector$factory } };
const { _effector$factory: renamed, ...rest } = o;
let x;
({ x = _effector$factory } = o);
export { _effector$factory as alias, o };
export const m = f();
`,
  },

  "hygiene: exported function and class": {
    config: { factories: ["./src/f"] },
    source: `
import { f } from "./f";
export function _effector$factory() {}
export class _effector$region {}
export default function named() { return f(); }
`,
  },

  "hygiene: scripts reference generated names without declaring them": {
    config: { factories: ["./src/f"], hmr: "es" },
    module: false,
    source: `
var _effector$region = 1, _effector$factory = 2;
var $s = domain.createStore(0);
`,
  },

  "placement: statements before the first import": {
    config: { factories: ["./src/f"], hmr: "cjs" },
    source: `
"use client";
const before = 1;
import { f } from "./f";
const a = f();
`,
  },

  "placement: no imports": {
    config: { hmr: "es" },
    lang: "jsx",
    source: `
const s = domain.createStore(0);
export const A = () => <div />;
`,
  },

  "placement: JSX runtime import and statements before the first import": {
    config: { hmr: "es" },
    lang: "jsx",
    source: `
const x = 1;
import { createStore } from "effector";
const $s = createStore(0);
export const A = () => <div>{x}</div>;
`,
  },

  "placement: TypeScript imports and exports that are erased": {
    differs: ["statement order"],
    config: { factories: ["./src/f"], hmr: "es" },
    lang: "ts",
    source: `
import type { T } from "t";
import { unused } from "u";
export type { U } from "u";
const before: T = 1;
import { f } from "./f";
const a = f();
`,
  },

  "placement: TypeScript namespaces and enums": {
    differs: ["statement order"],
    config: { hmr: "cjs" },
    lang: "ts",
    source: `
const before = 1;
export namespace N { export const n = 1; }
export enum E { A }
import { createStore } from "effector";
const $s = createStore(0);
`,
  },

  "placement: TypeScript namespace as the only export": {
    differs: ["statement order"],
    config: { hmr: "es" },
    lang: "ts",
    source: `
const $s = domain.createStore(0);
export namespace N { export const n = 1; }
`,
  },

  "typescript: imports that stripping removes do not count": {
    config: { addNames: false },
    lang: "ts",
    source: `
import fx from "effector";
import unused from "effector";
import * as star from "effector";
import * as onlyType from "effector";
import shadowed from "effector";
type T = typeof unused & typeof onlyType;
enum Members { unused = 1 }
const obj = { unused: 1, shadowed: 2 };
function local(shadowed: unknown) { return shadowed; }
const e = fx.createEvent();
fx.sample({ clock: e });
star.sample({ clock: e });
`,
  },

  "typescript: imports used by exports and JSX are kept": {
    config: { addNames: false },
    lang: "tsx",
    source: `
import fx from "effector";
import exported from "effector";
import * as jsx from "effector";
import * as last from "effector";
const e = fx.createEvent();
fx.sample({ clock: e });
jsx.sample({ clock: e });
export { exported };
export const A = () => <last.Gate />;
`,
  },

  "decorators: where SWC moves them": {
    config: { ...ALL, hmr: "es" },
    lang: "ts",
    decorators: "2023-11",
    source: `
import { createStore, createEvent } from "effector";
function fn() { return @decorate(createStore(3)) class {}; }
const obj = { m() { return @decorate(createStore(4)) class {}; } };
class Outer { static inner = @decorate(createStore(5)) class {}; field = @decorate(createEvent()) class {}; }
if (x) { var inBlock = @decorate(createStore(7)) class {}; }
switch (y) { case 1: const s = @decorate(createStore(8)) class {}; }
`,
  },

  "typescript: type-only exports and intrinsic JSX elements do not keep imports": {
    config: ALL,
    lang: "tsx",
    source: `
import * as a from "effector";
import * as b from "effector";
import * as c from "effector";
import * as div from "effector";
export type { b };
export { type c };
const el = <div />;
const s = a.sample({ clock: x });
`,
  },

  "typescript: intrinsic JSX elements and member tags": {
    config: ALL,
    lang: "tsx",
    source: `
import * as a from "effector";
import * as div from "effector";
const el = <div.x />;
const s = a.sample({ clock: x });
`,
  },

  "hygiene: enums and namespaces take part": {
    config: { ...ALL, factories: ["patronum"], hmr: "es" },
    lang: "ts",
    differs: ["statement order"],
    source: `
import { debounce } from "patronum";
import { createStore } from "effector";
enum _effector$factory { A = 1, B = A }
namespace _effector$region { export const a = 1; }
namespace _effector$region { export const b = 2; }
namespace _effector$createNode.Inner { export const c = 3; }
const enum _effector$withRegion { C }
declare enum _effector$withRegion1 { D }
declare function _effector$clearNode(): void;
namespace _effector$clearNode1 { type T = 1; }
const x = debounce({});
const $s = createStore(_effector$factory.A);
function g() { enum _effector$factory { A } return _effector$factory.A + debounce({}); }
`,
  },

  "hygiene: TypeScript declarations before the first import": {
    config: { ...ALL, factories: ["patronum"] },
    lang: "ts",
    source: `
enum _effector$factory { A }
namespace _effector$factory1 { type T = 1; }
import { debounce } from "patronum";
const x = debounce({});
`,
  },

  "hygiene: erased TypeScript declarations before the first import": {
    config: { ...ALL, factories: ["patronum"] },
    lang: "ts",
    // These are bindings for the JS plugin, which runs before stripping.
    differs: ["generated names"],
    source: `
declare const _effector$factory: any;
import { debounce } from "patronum";
const x = debounce({});
`,
  },

  "hygiene: exported TypeScript declarations that are erased": {
    config: { ...ALL, factories: ["patronum"] },
    lang: "ts",
    source: `
import { debounce } from "patronum";
export declare function _effector$factory(): void;
export declare const _effector$factory1: 1;
export declare class _effector$factory2 {}
export declare namespace _effector$factory3 { const a: 1; }
const x = debounce({});
`,
  },

  "hygiene: namespaces and their members": {
    config: { ...ALL, factories: ["patronum"] },
    lang: "ts",
    source: `
import { debounce } from "patronum";
namespace N { enum _effector$factory { A } export const s = debounce({}); }
namespace M { export namespace _effector$factory { export const a = 1; } }
const x = debounce({});
`,
  },

  "hygiene: namespace members that would capture generated names": {
    config: { ...ALL, factories: ["patronum"] },
    lang: "ts",
    // The Wasm plugin keeps \`_effector$factory\`: its identifier is not the
    // namespace's. The JS plugin renames its own, which the namespace would
    // capture.
    differs: ["generated names"],
    source: `
import { debounce } from "patronum";
namespace N { export const _effector$factory = 1; export const s = debounce({}); }
namespace O { export const { _effector$factory } = o; namespace P { export const s = debounce({}); } }
`,
  },

  "decorators: computed keys of classes": {
    config: { ...ALL, hmr: "es" },
    lang: "ts",
    decorators: "2023-11",
    // SWC moves computed keys out of classes when decorators are enabled,
    // and the region goes around SWC's `_to_property_key(key)` or inside it.
    differs: ["computed keys"],
    source: `
import { createStore, createEvent } from "effector";
const A = class { @dec [createStore(1)]() {} };
class D { [createStore(2)]() {} [k]() {} ["lit"]() {} }
class E { @dec accessor [createStore(3)] = 1; static [createEvent()] = 1; [k = createStore(4)]() {} }
function f() { return class { @dec [createStore(5)]() {} }; }
const g = () => class { @dec [createStore(6)]() {} };
class O { static inner = class { [createStore(7)]() {} }; }
const o = { [createStore(8)]: 1 };
`,
  },

  "jsx: units in props": {
    config: ALL,
    lang: "jsx",
    source: `
import { createStore } from "effector";
export const App = () => <Comp store={createStore(0)} {...{ s: createStore(1) }}>{createStore(2)}</Comp>;
`,
  },
};

for (const [name, testCase] of Object.entries(cases)) {
  if (process.env.EFFECTOR_CASES_NO_RUN) break;
  test(name, () =>
    assertParity(assert, {
      ...defaults,
      ...testCase,
    }),
  );
}
