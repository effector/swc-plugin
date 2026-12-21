use effector_plugin_core::{CallIdentity, Config, Location};
use swc_core::{
    common::Loc,
    ecma::{
        ast::{Expr, ObjectLit},
        atoms::Atom,
    },
};

use crate::utils::UObject;

pub(super) fn identity(name: &Option<Atom>, loc: Loc) -> CallIdentity {
    CallIdentity {
        name:   name.as_ref().map(|value| value.to_string()),
        file:   loc.file.name.to_string(),
        line:   loc.line,
        column: loc.col_display,
    }
}

/// Builds the unit config object that core decides on for `identity`.
pub(super) fn generate(identity: &CallIdentity, config: &Config) -> ObjectLit {
    let unit = identity.unit_config(config);

    let mut props: Vec<(&str, Expr)> = vec![("sid", unit.sid.into())];

    if let Some(name) = unit.name {
        props.push(("name", name.to_owned().into()));
    }

    if let Some(Location { file, line, column }) = unit.loc {
        let loc = UObject::with(vec![
            ("file", file.to_owned().into()),
            ("line", line.into()),
            ("column", column.into()),
        ]);

        props.push(("loc", loc.into()));
    }

    UObject::with(props)
}
