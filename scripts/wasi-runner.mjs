#!/usr/bin/env -S node --no-warnings
// Cargo runner for wasm32-wasip1: runs a test binary under Node's WASI, so
// `cargo test --target wasm32-wasip1` checks 32-bit behavior, such as SIDs.
import { readFile } from "node:fs/promises";
import { argv, env, exit } from "node:process";
import { WASI } from "node:wasi";

const [binary, ...args] = argv.slice(2);
// Panics abort under WASI before libtest prints a failing test's captured
// output, so print it as it happens.
if (!args.includes("--nocapture")) args.push("--nocapture");

const wasi = new WASI({ version: "preview1", args: [binary, ...args], env, returnOnExit: true });
const module = await WebAssembly.compile(await readFile(binary));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());

exit(wasi.start(instance));
