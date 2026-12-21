// Mirrors src/utils/path.rs with Rust `std::path` semantics on wasm32-wasip1:
// "/" is the only separator, so Windows paths are handled after "\" -> "/".

const ROOT = Symbol("root");
const CUR = Symbol("cur");
const PARENT = Symbol("parent");

// `Path::components`: repeated separators and interior "." are dropped; a
// leading "." is kept as `CurDir`.
function components(path) {
  const result = [];
  let rest = path;
  if (rest.startsWith("/")) {
    result.push(ROOT);
    rest = rest.replace(/^\/+/, "");
  }
  const parts = rest.split("/");
  for (let index = 0; index < parts.length; index++) {
    const part = parts[index];
    if (part === "") continue;
    if (part === ".") {
      if (index === 0 && result.length === 0) result.push(CUR);
      continue;
    }
    result.push(part === ".." ? PARENT : part);
  }
  return result;
}

function render(parts) {
  if (parts[0] === ROOT) return `/${parts.slice(1).join("/")}`;
  return parts.join("/");
}

// `Resolve::resolve`: lexical normalisation, ".." pops a normal component.
export function resolve(path) {
  const normalized = [];
  for (const part of components(path)) {
    if (part === ROOT) normalized.push(ROOT);
    else if (part === CUR) continue;
    else if (part === PARENT) {
      if (normalized.length > 0 && normalized.at(-1) !== ROOT) normalized.pop();
    } else normalized.push(part);
  }
  return render(normalized);
}

// `Path::parent`: `None` for "" and "/"; the remaining path otherwise.
export function parent(path) {
  const parts = components(path);
  if (parts.length === 0) return undefined;
  if (parts.length === 1 && parts[0] === ROOT) return undefined;
  return render(parts.slice(0, -1).map((part) => (part === CUR ? "." : part === PARENT ? ".." : part)));
}

// `Path::join`: an absolute `other` replaces `base`.
export function join(base, other) {
  if (other.startsWith("/")) return other;
  if (base === "" || base.endsWith("/")) return base + other;
  return `${base}/${other}`;
}

// `Path::strip_prefix` compares components; `undefined` when `prefix` is not
// a prefix of `path`.
export function stripPrefix(path, prefix) {
  const pathParts = components(path);
  const prefixParts = components(prefix);
  if (prefixParts.length > pathParts.length) return undefined;
  for (let index = 0; index < prefixParts.length; index++) {
    if (pathParts[index] !== prefixParts[index]) return undefined;
  }
  return render(
    pathParts
      .slice(prefixParts.length)
      .map((part) => (part === CUR ? "." : part === PARENT ? ".." : part)),
  );
}

// `filename_from_meta`: the host filename with "\" -> "/", relative to cwd
// when it is inside cwd.
export function analyzerFile(filename, cwd) {
  if (filename === undefined) return "unknown.js";
  const file = filename.replaceAll("\\", "/");
  if (cwd === undefined) return file;
  return stripPrefix(file, cwd.replaceAll("\\", "/")) ?? file;
}
