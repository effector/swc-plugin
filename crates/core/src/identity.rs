use crate::{Config, sid::StableIdentifer};

const INLINE_UNIT: &str = "inlineUnit";

/// The name inferred for a unit-creating call and its source position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallIdentity {
    pub name:   Option<String>,
    pub file:   String,
    pub line:   usize,
    pub column: usize,
}

/// The fields of the config object attached to a unit, in output order:
/// `{ sid, name?, loc?: { file, line, column } }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitConfig<'a> {
    pub sid:  String,
    pub name: Option<&'a str>,
    pub loc:  Option<Location<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location<'a> {
    pub file:   &'a str,
    pub line:   usize,
    pub column: usize,
}

impl CallIdentity {
    pub fn sid(&self, config: &Config) -> String {
        StableIdentifer {
            name: self.name.as_deref().unwrap_or(INLINE_UNIT),

            file:   &self.file,
            line:   self.line,
            column: self.column,

            debug: config.debug_sids,
        }
        .to_sid()
    }

    pub fn unit_config(&self, config: &Config) -> UnitConfig<'_> {
        UnitConfig {
            sid:  self.sid(config),
            name: self.name.as_deref().filter(|_| config.add_names),
            loc:  config.add_loc.then_some(Location {
                file:   &self.file,
                line:   self.line,
                column: self.column,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(name: Option<&str>) -> CallIdentity {
        CallIdentity {
            name:   name.map(str::to_owned),
            file:   "src/model.js".into(),
            line:   3,
            column: 15,
        }
    }

    fn config(options: serde_json::Value) -> Config {
        serde_json::from_value(options).unwrap()
    }

    fn sid(
        name: Option<&str>,
        file: &str,
        line: usize,
        column: usize,
        debug: bool,
    ) -> String {
        let identity = CallIdentity {
            name: name.map(str::to_owned),
            file: file.into(),
            line,
            column,
        };

        identity.sid(&config(serde_json::json!({ "debugSids": debug })))
    }

    // SIDs of the `operators/merge` fixture. Changing a SID changes the
    // unit's identity, which breaks state that an older build serialized.
    // ahash hashes differently on 32- and 64-bit targets, so there are two
    // sets: the 64-bit one is what `cargo test` produces and the fixtures
    // hold, the 32-bit one is what the published Wasm plugin produces.
    #[cfg(target_pointer_width = "64")]
    const MERGE_SIDS: [&str; 2] = ["2x595b6k", "3g0kdzwe"];
    #[cfg(target_pointer_width = "32")]
    const MERGE_SIDS: [&str; 2] = ["6bmsk69r", "dctcq6t5"];

    #[test]
    fn sids_match_released_output() {
        let [store, event] = MERGE_SIDS;

        assert_eq!(sid(Some("$store"), "input.js", 2, 15, false), store);
        assert_eq!(sid(Some("event"), "input.js", 3, 14, false), event);
        assert_eq!(
            sid(Some("$store"), "input.js", 2, 15, true),
            format!("{store}:input.js:$store")
        );
    }

    #[test]
    fn unnamed_calls_hash_as_inline_units() {
        assert_eq!(
            sid(None, "input.js", 2, 15, false),
            sid(Some("inlineUnit"), "input.js", 2, 15, false)
        );
        assert!(sid(None, "input.js", 2, 15, true).ends_with(":input.js:inlineUnit"));
    }

    #[test]
    fn unit_config_follows_name_and_loc_options() {
        let call = identity(Some("$count"));

        let default = call.unit_config(&config(serde_json::json!({})));
        assert_eq!(default.name, Some("$count"));
        assert_eq!(default.loc, None);

        let full = call.unit_config(&config(
            serde_json::json!({ "addNames": false, "addLoc": true }),
        ));
        assert_eq!(full.name, None);
        assert_eq!(
            full.loc,
            Some(Location { file: "src/model.js", line: 3, column: 15 })
        );

        let inline = identity(None);
        assert_eq!(
            inline.unit_config(&config(serde_json::json!({}))).name,
            None
        );
    }
}
