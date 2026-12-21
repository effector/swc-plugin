use effector_plugin_core::relative_file;
use swc_core::plugin::metadata::{
    TransformPluginMetadataContextKind, TransformPluginProgramMetadata,
};

pub(crate) fn filename_from_meta(
    meta: &TransformPluginProgramMetadata,
) -> Option<String> {
    let file = meta.get_context(&TransformPluginMetadataContextKind::Filename)?;
    let cwd = meta.get_context(&TransformPluginMetadataContextKind::Cwd)?;

    Some(relative_file(&file, &cwd))
}
