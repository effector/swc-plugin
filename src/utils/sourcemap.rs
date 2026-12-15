use effector_plugin_core::Diagnostic;
use swc_core::common::{BytePos, Loc, SourceMapper};

use crate::utils::emit;

pub(crate) trait SourceMapperExt {
    fn try_lookup_pos(&self, pos: BytePos) -> Option<Loc>;
}

impl<T: SourceMapper + ?Sized> SourceMapperExt for T {
    fn try_lookup_pos(&self, pos: BytePos) -> Option<Loc> {
        if pos.is_dummy() {
            emit(Diagnostic::MISSING_POSITION);

            return None;
        }

        Some(self.lookup_char_pos(pos))
    }
}
