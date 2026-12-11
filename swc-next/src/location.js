// Mirrors `SourceMap::lookup_char_pos` in swc_common, which the Wasm plugin
// calls through the host: a 1-based line and a 0-based *display* column.
//
// - Lines end at "\r\n", a lone "\r" or "\n" (not at U+2028/U+2029).
// - `col_display = col - special_chars + non_narrow`, where `col` counts
//   UTF-16 code units from the start of the line (`calc_utf16_offset`), and
//   every "non-narrow" char is replaced by its width: a tab is 4, other ASCII
//   control chars are 0, and chars >= U+007F whose `unicode-width` width is
//   not 1 count as that width. So an emoji (two units, width 2) counts as 3.
//
// swc-next gives node positions as UTF-16 offsets into the source string.
import { NON_NARROW } from "./unicode-width.js";

function charWidth(codePoint) {
  if (codePoint === 0x09) return 4;
  if (codePoint < 0x20) return 0;
  if (codePoint < 0x7f) return 1;

  let lo = 0;
  let hi = NON_NARROW.length / 3 - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const first = NON_NARROW[mid * 3];
    if (codePoint < first) hi = mid - 1;
    else if (codePoint > first + NON_NARROW[mid * 3 + 1]) lo = mid + 1;
    else return NON_NARROW[mid * 3 + 2];
  }
  return 1;
}

export function createLocator(source) {
  const lineStarts = [0];
  for (let index = 0; index < source.length; index++) {
    const code = source.charCodeAt(index);
    if (code === 0x0d) {
      if (source.charCodeAt(index + 1) === 0x0a) index++;
      lineStarts.push(index + 1);
    } else if (code === 0x0a) {
      lineStarts.push(index + 1);
    }
  }

  // Where the last lookup stopped, so that lookups further along the same
  // line, as in minified code, do not count its columns again.
  let lastLine = -1;
  let lastIndex = 0;
  let lastColumn = 0;

  return function locate(offset) {
    let lo = 0;
    let hi = lineStarts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (lineStarts[mid] <= offset) lo = mid;
      else hi = mid - 1;
    }

    let index = lineStarts[lo];
    let column = 0;
    if (lo === lastLine && lastIndex <= offset) {
      index = lastIndex;
      column = lastColumn;
    }
    while (index < offset) {
      const codePoint = source.codePointAt(index);
      const units = codePoint > 0xffff ? 2 : 1;
      const width = charWidth(codePoint);
      column += width === 1 ? units : units - 1 + width;
      index += units;
    }
    lastLine = lo;
    lastIndex = index;
    lastColumn = column;

    return { line: lo + 1, column };
  };
}
