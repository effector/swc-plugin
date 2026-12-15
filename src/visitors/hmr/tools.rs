pub(super) use effector_plugin_core::hmr::HmrTool;
use swc_core::ecma::ast::Id;

use crate::utils::UniqueId;

#[derive(Debug)]
pub(super) struct HmrToolMap {
    pub region: Id,
    pub clear:  Id,
    pub create: Id,
}

impl HmrToolMap {
    pub fn get(&self, tool: &HmrTool) -> &Id {
        match tool {
            HmrTool::WithRegion => &self.region,
            HmrTool::ClearNode => &self.clear,
            HmrTool::CreateNode => &self.create,
        }
    }

    pub fn new() -> Self {
        let ident = |tool: HmrTool| UniqueId::ident(tool.as_str()).to_id();

        Self {
            region: ident(HmrTool::WithRegion),
            clear:  ident(HmrTool::ClearNode),
            create: ident(HmrTool::CreateNode),
        }
    }
}
