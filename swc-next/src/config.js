// Mirrors src/config.rs: the same option names, defaults and validation as
// the serde config of the Wasm plugin. Unknown keys are ignored, as serde
// does by default.

export class EffectorPluginError extends Error {
  constructor(message, note) {
    super(note ? `${message}\n  note: ${note}` : message);
    this.name = "EffectorPluginError";
  }
}

function invalid(key, expected) {
  return new TypeError(`effector-plugin config should be valid: \`${key}\` must be ${expected}`);
}

function bool(raw, key, fallback) {
  const value = raw[key];
  if (value === undefined) return fallback;
  if (typeof value !== "boolean") throw invalid(key, "a boolean");
  return value;
}

function forceScope(value) {
  if (value === undefined) return { hooks: false, reflect: false };
  if (typeof value === "boolean") return { hooks: value, reflect: value };
  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    return {
      hooks: bool(value, "hooks", true),
      reflect: bool(value, "reflect", true),
    };
  }
  throw invalid("forceScope", "a boolean or { hooks?: boolean, reflect?: boolean }");
}

// `true` means "detect", which the plugin rejects in `check`.
function hmr(value) {
  if (value === undefined || value === false || value === "none") return "none";
  if (value === true) return "detect";
  if (value === "es" || value === "cjs") return value;
  throw invalid("hmr", 'a boolean or one of "es", "cjs", "none"');
}

function factories(value) {
  if (value === undefined) return [];
  if (!Array.isArray(value) || value.some((item) => typeof item !== "string")) {
    throw invalid("factories", "an array of strings");
  }
  return [...value];
}

// serde accepts `transformLegacyDomainMethods` as an alias, and rejects a
// config that sets both spellings.
function domainMethods(raw) {
  if (raw.transformDomainMethods !== undefined && raw.transformLegacyDomainMethods !== undefined) {
    throw new TypeError(
      "effector-plugin config should be valid: duplicate field `transformDomainMethods`",
    );
  }
  if (raw.transformLegacyDomainMethods !== undefined) {
    return bool(raw, "transformLegacyDomainMethods", true);
  }
  return bool(raw, "transformDomainMethods", true);
}

export function normalizeConfig(raw = {}) {
  if (raw === null || typeof raw !== "object" || Array.isArray(raw)) {
    throw new TypeError("effector-plugin config should be an object");
  }

  return {
    addNames: bool(raw, "addNames", true),
    addLoc: bool(raw, "addLoc", false),
    debugSids: bool(raw, "debugSids", false),
    forceScope: forceScope(raw.forceScope),
    hmr: hmr(raw.hmr),
    factories: factories(raw.factories),
    transformDomainMethods: domainMethods(raw),
  };
}

export function checkConfig(config) {
  if (config.hmr === "detect") {
    throw new EffectorPluginError(
      "effector: hmr detection is not supported by swc plugin",
      "consider specifying the mode explicitly",
    );
  }
}
