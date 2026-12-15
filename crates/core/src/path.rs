use std::path::{Component, Path, PathBuf};

pub(crate) trait Resolve {
    fn resolve(&self) -> PathBuf;
}

impl Resolve for Path {
    // https://github.com/rust-lang/cargo/blob/fede83ccf973457de319ba6fa0e36ead454d2e20/src/cargo/util/paths.rs#L61
    fn resolve(&self) -> PathBuf {
        let mut components = self.components().peekable();

        let mut normalized =
            if let Some(c @ Component::Prefix(..)) = components.peek().cloned() {
                components.next();
                PathBuf::from(c.as_os_str())
            } else {
                PathBuf::new()
            };

        for component in components {
            match component {
                Component::Prefix(..) => unreachable!("no prefix should exist"),
                Component::RootDir => {
                    normalized.push(component.as_os_str());
                }
                Component::CurDir => {}
                Component::ParentDir => {
                    normalized.pop();
                }
                Component::Normal(c) => {
                    normalized.push(c);
                }
            }
        }

        normalized
    }
}

/// Returns `file` relative to `cwd` with `/` separators, or the whole of `file`
/// when it is outside `cwd`.
pub fn relative_file(file: &str, cwd: &str) -> String {
    let file = file.replace(r"\", r"/");
    let cwd = cwd.replace(r"\", r"/");

    Path::new(&file)
        .strip_prefix(cwd)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_cwd_and_normalizes_separators() {
        assert_eq!(relative_file("/app/src/model.js", "/app"), "src/model.js");
        assert_eq!(
            relative_file(r"C:\app\src\model.js", r"C:\app"),
            "src/model.js"
        );
        assert_eq!(relative_file("/lib/model.js", "/app"), "/lib/model.js");
    }

    #[test]
    fn resolves_dot_segments() {
        assert_eq!(
            Path::new("src/a/../b/./c.js").resolve(),
            Path::new("src/b/c.js")
        );
    }
}
