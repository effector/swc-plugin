use std::{cell::RefCell, rc::Rc};

use effector_plugin_core::Config;
use swc_core::common::{SourceMapper, sync::Lrc};

use crate::state::State;

pub struct VisitorMeta {
    pub state: MutableState,

    pub config: Rc<Config>,
    pub mapper: Lrc<dyn SourceMapper>,

    pub file: String,
}

pub type MutableState = Rc<RefCell<State>>;
