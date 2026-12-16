// Mirrors src/sid.rs.
//
// The Wasm plugin hashes with ahash 0.8.12 `RandomState::with_seeds(...)
// .hash_one(String)`. Built for wasm32-wasip1 on a nightly toolchain, that
// selects:
//   - the fallback hasher (no AES on wasm32),
//   - the `folded_multiply` variant without a 128-bit multiply (the build
//     script enables the 128-bit one only on 64-bit targets),
//   - the `specialize` path, which hashes a `String` through `AHasherStr`.
// A native 64-bit build of the same Rust code (for example `cargo test`) uses
// the 128-bit `folded_multiply` and produces different SIDs. This port follows
// the Wasm build, because that is what users run.

const U64 = (value) => BigInt.asUintN(64, value);

const PI2 = [0x4528_21e6_38d0_1377n, 0xbe54_66cf_34e9_0c6cn, 0xc0ac_29b7_c97c_50ddn, 0x3f84_d5b5_b547_0917n];
const SEEDS = [0xd3adb33fn, 0xf00dbaben, 0xcaf3bab3n, 0x8badf00dn];
const [K0, K1, K2, K3] = SEEDS.map((seed, index) => seed ^ PI2[index]);
const MULTIPLE = 6364136223846793005n;
const ROT = 23n;

function bswap32(value) {
  return (
    (((value & 0xff) << 24) | ((value & 0xff00) << 8) | ((value >>> 8) & 0xff00) | (value >>> 24)) >>>
    0
  );
}

function swapBytes(value) {
  const lo = Number(value & 0xffff_ffffn);
  const hi = Number(value >> 32n);
  return (BigInt(bswap32(lo)) << 32n) | BigInt(bswap32(hi));
}

function rotateLeft(value, by) {
  const shift = BigInt(by) & 63n;
  if (shift === 0n) return value;
  return U64((value << shift) | (value >> (64n - shift)));
}

// `folded_multiply` for targets without `cfg(folded_multiply)`.
function foldedMultiply(s, by) {
  const b1 = U64(s * swapBytes(by));
  const b2 = U64(swapBytes(s) * U64(~by));
  return b1 ^ swapBytes(b2);
}

function readLe(bytes, offset, length) {
  let value = 0n;
  for (let index = length - 1; index >= 0; index--) {
    value = (value << 8n) | BigInt(bytes[offset + index]);
  }
  return value;
}

function readSmall(bytes) {
  const length = bytes.length;
  if (length >= 4) return [readLe(bytes, 0, 4), readLe(bytes, length - 4, 4)];
  if (length >= 2) return [readLe(bytes, 0, 2), BigInt(bytes[length - 1])];
  if (length > 0) return [BigInt(bytes[0]), BigInt(bytes[0])];
  return [0n, 0n];
}

const encoder = new TextEncoder();

// `RandomState::hash_one(String)` with the specialised `AHasherStr`.
// `Hash for str` calls `write(bytes)` and then `write_u8(0xff)`, which
// `AHasherStr` ignores.
export function hashString(input) {
  const bytes = encoder.encode(input);
  const length = bytes.length;

  let buffer = K1;
  let pad = K0;
  const extra0 = K2;
  const extra1 = K3;

  const largeUpdate = (lo, hi) => {
    const combined = foldedMultiply(lo ^ extra0, hi ^ extra1);
    buffer = rotateLeft(U64(buffer + pad) ^ combined, ROT);
  };

  if (length > 8) {
    buffer = U64(U64(buffer + BigInt(length)) * MULTIPLE);
    if (length > 16) {
      largeUpdate(readLe(bytes, length - 16, 8), readLe(bytes, length - 8, 8));
      let offset = 0;
      let rest = length;
      while (rest > 16) {
        largeUpdate(readLe(bytes, offset, 8), readLe(bytes, offset + 8, 8));
        offset += 16;
        rest -= 16;
      }
    } else {
      largeUpdate(readLe(bytes, 0, 8), readLe(bytes, length - 8, 8));
    }
  } else {
    const [first, second] = readSmall(bytes);
    buffer = foldedMultiply(first ^ buffer, second ^ extra1);
    pad = U64(pad + BigInt(length));
  }

  const rot = Number(buffer & 63n);
  return rotateLeft(foldedMultiply(buffer, pad), rot);
}

export function toSid({ name, file, line, column, debug }) {
  const id = `${name} ${file} [${line}, ${column}]`;
  const hashed = (hashString(id) >> 24n).toString(36);
  return debug ? `${hashed}:${file}:${name}` : hashed;
}
