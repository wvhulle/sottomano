use std::path::{Path, PathBuf};

const HOME_MARK: &str = "~";

pub fn repository_root(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|dir| dir.join(".git").exists() || dir.join(".jj").exists())
        .map(Path::to_path_buf)
}

#[must_use]
pub fn home_abbreviated_path(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => HOME_MARK.to_owned(),
        Ok(rest) => format!("{HOME_MARK}/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

#[must_use]
pub fn project_relative_directory(path: &Path, home: &Path) -> String {
    let Some(root) = repository_root(path) else {
        return home_abbreviated_path(path, home);
    };
    let Some(name) = root.file_name() else {
        return home_abbreviated_path(path, home);
    };
    let inside = path
        .strip_prefix(&root)
        .expect("the repository root is one of the path's ancestors");
    if inside.as_os_str().is_empty() {
        Path::new(name).display().to_string()
    } else {
        Path::new(name).join(inside).display().to_string()
    }
}
