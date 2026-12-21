// SIDs taken from the published Wasm plugin, which hashes with ahash's wasm32
// code path. They differ from the SIDs in the Rust fixtures, which
// `cargo test` produces with the 64-bit code path.
import assert from "node:assert/strict";
import test from "node:test";

import { toSid } from "../src/sid.js";

// The id string, `${name} ${file} [${line}, ${column}]`, is 11, 15, 23, 39
// and 67 bytes long in these, which covers each length branch of the hasher.
const vectors = [
  [{ name: "a", file: "x", line: 2, column: 10 }, "bqdhfhb8"],
  [{ name: "ab", file: "abcd", line: 2, column: 11 }, "3lomer1n"],
  [{ name: "$store", file: "input.js", line: 2, column: 15 }, "6bmsk69r"],
  [{ name: "veryLongUnitNameThatSpansBlocks", file: "src/some/deep/path/model.js", line: 2, column: 40 }, "bng6i6ao"],
  [{ name: "ünïcødé", file: "src/модель.js", line: 2, column: 16 }, "akv1xzoo"],
  [{ name: "$s", file: "😀/ü.js", line: 2, column: 11 }, "vw7tal3"],
];

test("SIDs match the Wasm plugin", () => {
  for (const [unit, sid] of vectors) {
    assert.equal(toSid({ ...unit, debug: false }), sid, JSON.stringify(unit));
  }
});

test("debug SIDs append the file and the name", () => {
  const [unit, sid] = vectors[2];
  assert.equal(toSid({ ...unit, debug: true }), `${sid}:input.js:$store`);
});
