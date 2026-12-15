use unicode_width::UnicodeWidthChar;

/// A line and column as SWC's source map reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// 1-based.
    pub line:   usize,
    /// `col_display`: UTF-16 code units from the start of the line, except
    /// that a tab counts 4, another control character 0, and a character
    /// whose display width is not 1 counts its width.
    pub column: usize,
}

/// Finds the positions that `SourceMap::lookup_char_pos` in `swc_common`
/// reports, for front ends that have the source text but not SWC's source
/// map. Lines end at `\r\n`, `\r` or `\n`.
pub struct Locator<'a> {
    source: &'a str,
    line_starts: Vec<usize>,
    // Where the last lookup stopped, so that lookups further along the same
    // line, as in minified code, do not scan it again.
    last: Option<Cursor>,
}

#[derive(Clone, Copy)]
struct Cursor {
    line:   usize,
    offset: usize,
    column: usize,
}

impl<'a> Locator<'a> {
    pub fn new(source: &'a str) -> Self {
        let bytes = source.as_bytes();
        let mut line_starts = vec![0];
        let mut index = 0;

        while index < bytes.len() {
            match bytes[index] {
                b'\r' => {
                    if bytes.get(index + 1) == Some(&b'\n') {
                        index += 1;
                    }
                    line_starts.push(index + 1);
                }
                b'\n' => line_starts.push(index + 1),
                _ => {}
            }
            index += 1;
        }

        Self { source, line_starts, last: None }
    }

    /// Returns the position of the UTF-8 byte `offset`, which must be on a
    /// character boundary.
    pub fn locate(&mut self, offset: usize) -> Position {
        let line = self.line_starts.partition_point(|&start| start <= offset) - 1;

        let mut cursor = match self.last {
            Some(last) if last.line == line && last.offset <= offset => last,
            _ => Cursor { line, offset: self.line_starts[line], column: 0 },
        };

        for c in self.source[cursor.offset..offset].chars() {
            let units = c.len_utf16();
            let width = char_width(c);

            cursor.column += if width == 1 { units } else { units - 1 + width };
        }

        cursor.offset = offset;
        self.last = Some(cursor);

        Position { line: line + 1, column: cursor.column }
    }
}

// The widths `analyze_source_file` in `swc_common` records. Line breaks are
// not recorded, so they count as 1.
fn char_width(c: char) -> usize {
    match c {
        '\t' => 4,
        '\r' | '\n' => 1,
        '\0'..='\x1f' => 0,
        '\x20'..='\x7e' => 1,
        _ => c.width().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: usize, column: usize) -> Position {
        Position { line, column }
    }

    #[test]
    fn counts_display_width() {
        let source = "a\tb 漢字 😀 x";
        let mut locator = Locator::new(source);

        assert_eq!(locator.locate(source.find('b').unwrap()), at(1, 5));
        assert_eq!(locator.locate(source.find('😀').unwrap()), at(1, 12));
        assert_eq!(locator.locate(source.find('x').unwrap()), at(1, 16));
    }

    #[test]
    fn splits_lines_like_swc() {
        let source = "a\r\nb\rc\nd";
        let mut locator = Locator::new(source);

        assert_eq!(locator.locate(source.find('b').unwrap()), at(2, 0));
        assert_eq!(locator.locate(source.find('c').unwrap()), at(3, 0));
        assert_eq!(locator.locate(source.find('d').unwrap()), at(4, 0));
        assert_eq!(locator.locate(0), at(1, 0));
    }
}
