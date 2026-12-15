use std::path::Path;

use crate::{Config, constants::INTERNAL, path::Resolve};

/// Whether named imports from `import` are Effector methods.
pub fn is_tracked_library(import: &str) -> bool {
    INTERNAL.tracked.contains(&import)
}

/// Whether the bindings that `file` imports from `import` are factories.
pub fn is_factory_import(config: &Config, file: &str, import: &str) -> bool {
    let is_relative = import.starts_with("./") || import.starts_with("../");

    if is_relative {
        let import_path = Path::new(file).parent().unwrap().join(import).resolve();

        // Only custom factories define relative paths
        return config
            .factories
            .iter()
            .filter(|factory| factory.starts_with("./"))
            .map(|factory| Path::new(factory).resolve())
            .any(|factory| *factory == import_path);
    }

    // Lax rules for built-in factories: match by prefix for patronum/*
    if INTERNAL
        .factories
        .iter()
        .filter_map(|&factory| import.strip_prefix(factory))
        .any(|import| import.is_empty() || import.starts_with('/'))
    {
        return true;
    }

    // Strict rules for custom factories
    if config.factories.iter().any(|factory| factory == import) {
        return true;
    };

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(factories: &[&str]) -> Config {
        serde_json::from_value(serde_json::json!({ "factories": factories })).unwrap()
    }

    #[test]
    fn tracks_effector_and_view_libraries() {
        assert!(is_tracked_library("effector"));
        assert!(is_tracked_library("effector-react/scope"));
        assert!(is_tracked_library("@effector/reflect"));
        assert!(!is_tracked_library("effector-react/ssr"));
        assert!(!is_tracked_library("patronum"));
    }

    #[test]
    fn built_in_factories_match_subpaths() {
        let config = config(&[]);
        assert!(is_factory_import(&config, "src/model.js", "patronum"));
        assert!(is_factory_import(
            &config,
            "src/model.js",
            "patronum/debounce"
        ));
        assert!(!is_factory_import(
            &config,
            "src/model.js",
            "patronum-extra"
        ));
    }

    #[test]
    fn custom_factories_match_exactly_or_by_resolved_path() {
        let config = config(&["my-lib", "./src/factories/counter"]);
        assert!(is_factory_import(&config, "src/model.js", "my-lib"));
        assert!(!is_factory_import(&config, "src/model.js", "my-lib/sub"));
        assert!(is_factory_import(
            &config,
            "src/model.js",
            "./factories/counter"
        ));
        assert!(is_factory_import(
            &config,
            "src/a/model.js",
            "../factories/counter"
        ));
        assert!(!is_factory_import(
            &config,
            "src/a/model.js",
            "./factories/counter"
        ));
    }
}
