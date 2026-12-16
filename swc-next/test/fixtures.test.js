// Every fixture of the Rust test suite, compared with the Wasm plugin.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

import { assertParity } from "./harness.js";

const fixtures = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../tests/fixtures");

function* configs(dir) {
  for (const entry of readdirSync(dir).sort()) {
    const full = path.join(dir, entry);
    if (statSync(full).isDirectory()) yield* configs(full);
    else if (entry === "config.json") yield full;
  }
}

function findInput(dir) {
  for (let current = dir; current.startsWith(fixtures); current = path.dirname(current)) {
    const candidate = path.join(current, "input.js");
    if (existsSync(candidate)) return candidate;
  }
  throw new Error(`no input.js above ${dir}`);
}

for (const configPath of configs(fixtures)) {
  const dir = path.dirname(configPath);
  const raw = JSON.parse(readFileSync(configPath, "utf8"));
  const config = Object.fromEntries(Object.entries(raw).filter(([key]) => !key.startsWith("__")));

  const testCase = {
    source: readFileSync(findInput(dir), "utf8"),
    filename: raw.__file ?? "input.js",
    config,
  };

  test(path.relative(fixtures, dir), () => assertParity(assert, testCase));
}
