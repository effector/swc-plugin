/**
 * The options of `@effector/swc-plugin`, with the same names, defaults and
 * validation.
 */
export interface EffectorPluginConfig {
  /** Add `name` to units and factory calls. Default: `true`. */
  addNames?: boolean;
  /** Add `loc` (`{ file, line, column }`) to units. Default: `false`. */
  addLoc?: boolean;
  /** Make SIDs readable: `hash:file:name`. Default: `false`. */
  debugSids?: boolean;
  /**
   * Inject `forceScope` into `effector-react` hooks and `@effector/reflect`.
   * `true` enables both. Default: `false`.
   */
  forceScope?: boolean | { hooks?: boolean; reflect?: boolean };
  /**
   * Wrap module-level units in a region that is cleared on hot reload.
   * `true` asks for detection, which the plugin rejects as the Wasm plugin
   * does: set the mode explicitly. Default: `"none"`.
   */
  hmr?: boolean | "es" | "cjs" | "none";
  /** Modules whose exports are factories, such as `"./src/factory"`. */
  factories?: string[];
  /** Treat `domain.createStore()` and similar calls as units. Default: `true`. */
  transformDomainMethods?: boolean;
  /** @deprecated An alias of `transformDomainMethods`. */
  transformLegacyDomainMethods?: boolean;
}

/** The file a plugin instance transforms. */
export interface EffectorFile {
  /**
   * The source text given to swc-next. Plugins do not receive it, and SIDs and
   * `loc` are computed from line and column positions in it.
   */
  source: string;
  /**
   * The file name, as an SWC host would pass it. It is put in SIDs and `loc`
   * as given, or `<anon>` without one.
   */
  filename?: string;
  /**
   * The directory relative factory imports and absolute file names are
   * resolved against. Default: `process.cwd()`, as in `@swc/core`.
   */
  cwd?: string;
}

/** A plugin for `transformSync(source, { plugins })` of `@swc-next/core`. */
export interface EffectorSwcNextPlugin {
  name: "effector";
  stage: "afterParse";
  visitor: { Program(program: unknown): void };
}

/**
 * Validate the config once and return a function that makes the plugin for
 * one file.
 *
 * @example
 * const effector = createEffectorPlugin({ addLoc: true });
 * transformSync(source, { filename, plugins: [effector({ source, filename })] });
 */
export function createEffectorPlugin(config?: EffectorPluginConfig): (file: EffectorFile) => EffectorSwcNextPlugin;

/** Transform an ESTree `Program` from `@swc-next/core` in place. */
export function transformProgram<Program>(program: Program, file: EffectorFile, config?: EffectorPluginConfig): Program;

/** Thrown for errors the Wasm plugin reports as diagnostics. */
export class EffectorPluginError extends Error {
  name: "EffectorPluginError";
}
