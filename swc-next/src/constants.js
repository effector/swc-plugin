// Mirrors src/constants.rs and src/utils/method.rs.

export const Method = Object.freeze({
  Store: "Store",
  Event: "Event",
  Effect: "Effect",
  Domain: "Domain",

  Merge: "Merge",
  Restore: "Restore",

  Combine: "Combine",
  Sample: "Sample",
  Forward: "Forward",
  Guard: "Guard",
  Attach: "Attach",
  Split: "Split",
  CreateApi: "CreateApi",

  Factory: "Factory",

  UseEvent: "UseEvent",
  UseGate: "UseGate",
  UseList: "UseList",
  UseStore: "UseStore",
  UseStoreMap: "UseStoreMap",
  UseUnit: "UseUnit",
  Gate: "Gate",

  Reflect: "Reflect",
  ReflectList: "ReflectList",
  ReflectVariant: "ReflectVariant",
});

export const TRACKED_MODULES = new Set([
  "effector",
  "effector/compat",
  "effector-root",
  "effector-root/compat",
  "effector-react",
  "effector-react/compat",
  "effector-react/scope",
  "effector-solid",
  "effector-solid/scope",
  "@effector/reflect",
]);

export const BUILTIN_FACTORIES = [
  "patronum",
  "atomic-router",
  "effector-action",
  "@farfetched/core",
  "@withease/factories",
];

const METHODS = new Map([
  ["createStore", Method.Store],
  ["createEvent", Method.Event],
  ["createEffect", Method.Effect],
  ["createDomain", Method.Domain],

  ["merge", Method.Merge],
  ["restore", Method.Restore],

  ["combine", Method.Combine],
  ["sample", Method.Sample],
  ["forward", Method.Forward],
  ["guard", Method.Guard],
  ["attach", Method.Attach],
  ["split", Method.Split],
  ["createApi", Method.CreateApi],

  ["useEvent", Method.UseEvent],
  ["useGate", Method.UseGate],
  ["useList", Method.UseList],
  ["useStore", Method.UseStore],
  ["useStoreMap", Method.UseStoreMap],
  ["useUnit", Method.UseUnit],

  ["createGate", Method.Gate],

  ["reflect", Method.Reflect],
  ["list", Method.ReflectList],
  ["variant", Method.ReflectVariant],
]);

const DOMAIN_METHODS = new Map([
  ["store", Method.Store],
  ["createStore", Method.Store],
  ["event", Method.Event],
  ["createEvent", Method.Event],
  ["effect", Method.Effect],
  ["createEffect", Method.Effect],
  ["domain", Method.Domain],
  ["createDomain", Method.Domain],
]);

export function toMethod(name) {
  return METHODS.get(name);
}

export function toDomainMethod(name) {
  return DOMAIN_METHODS.get(name);
}
