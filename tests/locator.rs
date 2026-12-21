//! `Locator` in the core crate must report the positions that SWC's source
//! map reports, as SIDs hash them.

use effector_plugin_core::{Locator, Position};
use swc_core::common::{BytePos, FileName, SourceMap, sync::Lrc};

const SOURCE: &str = "a\tb\r\nемоджи 😀 ✈️ 漢字 \
                      한국어\rc\u{7f}d\u{200b}e\u{301}\n\u{1}f\r\n\r\n\u{feff}g \
                      ｆｕｌｌ 🇺🇳 last";

fn swc_positions() -> Vec<(usize, Position)> {
    let cm: Lrc<SourceMap> = Default::default();
    let file = cm.new_source_file(FileName::Anon.into(), SOURCE.to_owned());

    SOURCE
        .char_indices()
        .map(|(offset, _)| {
            let loc = cm.lookup_char_pos(file.start_pos + BytePos(offset as u32));
            (offset, Position { line: loc.line, column: loc.col_display })
        })
        .collect()
}

#[test]
fn locator_matches_swc_source_map() {
    let expected = swc_positions();

    // In order, which reuses the previous lookup on the same line ...
    let mut locator = Locator::new(SOURCE);
    for &(offset, position) in &expected {
        assert_eq!(locator.locate(offset), position, "offset {offset}");
    }

    // ... and in reverse, which does not.
    let mut locator = Locator::new(SOURCE);
    for &(offset, position) in expected.iter().rev() {
        assert_eq!(locator.locate(offset), position, "offset {offset}");
    }
}
