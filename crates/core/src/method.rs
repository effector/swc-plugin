use crate::constants::EffectorMethod;

pub fn to_method(name: &str) -> Option<EffectorMethod> {
    match name {
        "createStore" => Some(EffectorMethod::Store),
        "createEvent" => Some(EffectorMethod::Event),
        "createEffect" => Some(EffectorMethod::Effect),
        "createDomain" => Some(EffectorMethod::Domain),

        "merge" => Some(EffectorMethod::Merge),
        "restore" => Some(EffectorMethod::Restore),

        "combine" => Some(EffectorMethod::Combine),
        "sample" => Some(EffectorMethod::Sample),
        "forward" => Some(EffectorMethod::Forward),
        "guard" => Some(EffectorMethod::Guard),
        "attach" => Some(EffectorMethod::Attach),
        "split" => Some(EffectorMethod::Split),
        "createApi" => Some(EffectorMethod::CreateApi),
        "perform" => Some(EffectorMethod::Perform),

        "useEvent" => Some(EffectorMethod::UseEvent),
        "useGate" => Some(EffectorMethod::UseGate),
        "useList" => Some(EffectorMethod::UseList),
        "useStore" => Some(EffectorMethod::UseStore),
        "useStoreMap" => Some(EffectorMethod::UseStoreMap),
        "useUnit" => Some(EffectorMethod::UseUnit),

        "createGate" => Some(EffectorMethod::Gate),

        "reflect" => Some(EffectorMethod::Reflect),
        "list" => Some(EffectorMethod::ReflectList),
        "variant" => Some(EffectorMethod::ReflectVariant),

        _ => None,
    }
}

pub fn to_domain_method(name: &str) -> Option<EffectorMethod> {
    match name {
        "store" | "createStore" => Some(EffectorMethod::Store),
        "event" | "createEvent" => Some(EffectorMethod::Event),
        "effect" | "createEffect" => Some(EffectorMethod::Effect),
        "domain" | "createDomain" => Some(EffectorMethod::Domain),

        _ => None,
    }
}

/// Returns the first spread among the arguments up to `index`, where the
/// config goes, given whether each argument is a spread. Such a spread may hold
/// the user's config or move it, so the call is left unchanged and the front
/// end reports [`Diagnostic::SPREAD_HIDES_CONFIG`] at it. A spread after the
/// config is kept.
///
/// [`Diagnostic::SPREAD_HIDES_CONFIG`]: crate::Diagnostic::SPREAD_HIDES_CONFIG
pub fn hiding_spread(
    index: usize,
    spreads: impl IntoIterator<Item = bool>,
) -> Option<usize> {
    spreads
        .into_iter()
        .take(index + 1)
        .position(|spread| spread)
}

/// How a call of an Effector method receives its unit config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidRewrite {
    /// Put the config among the arguments; see [`ConfigArg`].
    Config(ConfigArg),
    /// `f(a)` becomes `f({ and: a, or: config })`. A call without a first
    /// argument is left unchanged.
    AndOrFirst,
    /// `f(a, b)` becomes `f({ and: [a, b], or: config })`. With `named: false`
    /// the config never carries the inferred name.
    AndOrAll { named: bool },
}

/// Where a config argument goes in a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigArg {
    /// The argument the config takes the place of. An argument already there
    /// is kept in the config as `and`.
    pub index: usize,
    min_args:  usize,
}

/// Where [`ConfigArg::slot`] puts the config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// Append it after the existing arguments.
    Push,
    /// Replace the argument at this index.
    Replace(usize),
}

impl ConfigArg {
    /// Returns where the config goes in a call with `args` arguments, or
    /// `None` when the call is malformed and must stay unchanged. A call that
    /// has an argument at [`ConfigArg::index`] always gets
    /// `Replace(index)`, so a front end may take that argument out first.
    pub fn slot(&self, args: usize) -> Option<Slot> {
        if args < self.min_args {
            return None;
        }

        if args <= self.index {
            return Some(Slot::Push);
        }

        Some(Slot::Replace(self.index))
    }
}

impl EffectorMethod {
    /// Returns how a call of this method receives its unit config, or `None`
    /// when it gets no stable ID.
    pub fn sid_rewrite(self) -> Option<SidRewrite> {
        use EffectorMethod::*;

        let config = |index, min_args| SidRewrite::Config(ConfigArg { index, min_args });

        Some(match self {
            Store | Merge => config(1, 1),
            Event | Effect | Domain => config(1, 0),
            Restore => config(2, 2),

            Attach | Forward | Perform => SidRewrite::AndOrFirst,

            Combine | Sample | Guard | Gate => SidRewrite::AndOrAll { named: true },
            Split | CreateApi => SidRewrite::AndOrAll { named: false },

            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(method: EffectorMethod) -> Vec<Option<Slot>> {
        let Some(SidRewrite::Config(arg)) = method.sid_rewrite() else {
            panic!("{method:?} takes no config argument")
        };

        (0..5).map(|args| arg.slot(args)).collect()
    }

    #[test]
    fn store_needs_a_default_state() {
        use Slot::*;

        let expected = [
            None,
            Some(Push),
            Some(Replace(1)),
            Some(Replace(1)),
            Some(Replace(1)),
        ];
        assert_eq!(slots(EffectorMethod::Store), expected);
        assert_eq!(slots(EffectorMethod::Merge), expected);
    }

    #[test]
    fn events_take_a_config_after_the_name() {
        use Slot::*;

        let expected = [
            Some(Push),
            Some(Push),
            Some(Replace(1)),
            Some(Replace(1)),
            Some(Replace(1)),
        ];
        assert_eq!(slots(EffectorMethod::Event), expected);
        assert_eq!(slots(EffectorMethod::Effect), expected);
        assert_eq!(slots(EffectorMethod::Domain), expected);
    }

    #[test]
    fn restore_takes_a_config_after_the_default() {
        use Slot::*;

        assert_eq!(
            slots(EffectorMethod::Restore),
            [None, None, Some(Push), Some(Replace(2)), Some(Replace(2))]
        );
    }

    #[test]
    fn the_argument_at_the_config_index_is_always_replaced() {
        for method in [
            EffectorMethod::Store,
            EffectorMethod::Merge,
            EffectorMethod::Event,
            EffectorMethod::Effect,
            EffectorMethod::Domain,
            EffectorMethod::Restore,
        ] {
            let Some(SidRewrite::Config(arg)) = method.sid_rewrite() else {
                panic!("{method:?} takes no config argument")
            };

            for args in arg.index + 1..arg.index + 4 {
                assert_eq!(arg.slot(args), Some(Slot::Replace(arg.index)), "{method:?}");
            }
        }
    }

    #[test]
    fn spreads_up_to_the_config_hide_it() {
        assert_eq!(hiding_spread(1, [false, false]), None);
        assert_eq!(hiding_spread(1, [false, false, true]), None);
        assert_eq!(hiding_spread(1, [true]), Some(0));
        assert_eq!(hiding_spread(1, [false, true, true]), Some(1));
        assert_eq!(hiding_spread(0, [true, false]), Some(0));
        assert_eq!(hiding_spread(0, [false, true]), None);
        assert_eq!(hiding_spread(2, []), None);
    }

    #[test]
    fn operators_wrap_their_arguments() {
        assert_eq!(
            EffectorMethod::Attach.sid_rewrite(),
            Some(SidRewrite::AndOrFirst)
        );
        assert_eq!(
            EffectorMethod::Forward.sid_rewrite(),
            Some(SidRewrite::AndOrFirst)
        );
        assert_eq!(
            EffectorMethod::Perform.sid_rewrite(),
            Some(SidRewrite::AndOrFirst)
        );
        assert_eq!(
            EffectorMethod::Sample.sid_rewrite(),
            Some(SidRewrite::AndOrAll { named: true })
        );
        assert_eq!(
            EffectorMethod::Split.sid_rewrite(),
            Some(SidRewrite::AndOrAll { named: false })
        );
        assert_eq!(EffectorMethod::UseUnit.sid_rewrite(), None);
        assert_eq!(EffectorMethod::Factory.sid_rewrite(), None);
    }
}
