//! Which files rivet may write, when a part of the path comes from the project.
//!
//! Ids, plans, links and names in a project may have been written by somebody
//! else. Every write that uses one asks here first (REQ-447).

use std::path::{Component, Path, PathBuf};

use crate::error::Error;

/// The parent of `AGENTS.md` is an empty path, which is this folder.
fn or_here(path: &Path) -> &Path {
    if path.as_os_str().is_empty() {
        return Path::new(".");
    }
    path
}

fn is_git(part: Component) -> bool {
    part.as_os_str().eq_ignore_ascii_case(".git")
}

/// Refuse a name (such as an id) that would not stay below the folder that it
/// is joined to.
///
/// # Errors
/// If the name is empty, absolute, or has a `..`, `.git` or backslash in it.
pub fn check_name(name: &str) -> Result<(), Error> {
    let mut parts = Path::new(name).components();
    let stays = parts.all(|part| matches!(part, Component::Normal(_)) && !is_git(part));
    if name.is_empty() || !stays || name.contains(['\\', '\0']) {
        return Err(Error::Io(format!(
            "'{name}' cannot be the name of a file. Nothing was written for it"
        )));
    }
    Ok(())
}

/// Refuse a path below `root` that leads out of `root` over a link, or into
/// the folder of git. The path itself need not exist.
///
/// # Errors
/// If the path is refused, or `root` cannot be read.
pub fn check_inside(root: &Path, sub: &Path) -> Result<(), Error> {
    match leads_out(root, sub)? {
        None => Ok(()),
        Some(path) => Err(Error::Io(format!(
            "{} is outside of the project's own files. Nothing was changed",
            path.display()
        ))),
    }
}

/// The part of `sub` that leads out of `root` or into the folder of git.
fn leads_out(root: &Path, sub: &Path) -> Result<Option<PathBuf>, Error> {
    let root = or_here(root);
    let climbs = |part| !matches!(part, Component::Normal(_) | Component::CurDir) || is_git(part);
    if sub.components().any(climbs) {
        return Ok(Some(root.join(sub)));
    }
    if !root.exists() {
        // Nothing is there yet, and so no link either.
        return Ok(None);
    }
    let real_root = root
        .canonicalize()
        .map_err(|e| Error::Io(format!("reading {}: {e}", root.display())))?;
    let mut path = root.to_path_buf();
    for part in sub.components() {
        if part == Component::CurDir {
            continue;
        }
        path.push(part);
        if path.symlink_metadata().is_ok_and(|meta| meta.is_symlink()) {
            // A link to nothing has no real path, and is refused as well.
            let real = path.canonicalize().unwrap_or_default();
            let inside = real.strip_prefix(&real_root);
            if !inside.is_ok_and(|sub| !sub.components().any(is_git)) {
                return Ok(Some(path));
            }
        }
    }
    Ok(None)
}

/// Refuse to edit a file that the project names, such as one of its
/// `sources:`, when the file itself is not in the project.
///
/// # Errors
/// If the file is outside of `root` or in the folder of git.
pub fn check_file(root: &Path, file: &Path) -> Result<(), Error> {
    let root = or_here(root);
    let real = |path: &Path| {
        path.canonicalize()
            .map_err(|e| Error::Io(format!("reading {}: {e}", path.display())))
    };
    // A new file has no real path yet, but its folder has one.
    let found = match (file.parent(), file.file_name()) {
        (Some(folder), Some(name)) if file.symlink_metadata().is_err() => {
            real(or_here(folder))?.join(name)
        }
        _ => real(file)?,
    };
    match found.strip_prefix(real(root)?) {
        Ok(sub) if !sub.components().any(is_git) => Ok(()),
        _ => Err(Error::Io(format!(
            "{} is outside of the project. rivet reads it, but does not write there. Nothing was \
             changed. Run the command in the project that the file belongs to",
            file.display()
        ))),
    }
}

/// Check that `path`, which is below `root`, leads nowhere else, and make the
/// folder that it stands in.
///
/// # Errors
/// If the path is refused, or the folder cannot be made.
pub fn make_way(root: &Path, path: &Path) -> Result<(), Error> {
    if leads_out(root, path.strip_prefix(root).unwrap_or(path))?.is_some() {
        return Err(Error::Io(format!(
            "{} is outside of the folder {}, over a link or by its name. It was not written",
            path.display(),
            or_here(root).display()
        )));
    }
    let folder = or_here(path.parent().unwrap_or(root));
    std::fs::create_dir_all(folder)
        .map_err(|e| Error::Io(format!("creating {}: {e}", folder.display())))
}

/// Make the folder `path` below `root`. See [`make_way`].
///
/// # Errors
/// If the path is refused, or the folder cannot be made.
pub fn make_folder(root: &Path, path: &Path) -> Result<(), Error> {
    make_way(root, &path.join("x"))
}

/// Write the file `path` below `root`. See [`make_way`].
///
/// # Errors
/// If the path is refused, or the file cannot be written.
pub fn write(root: &Path, path: &Path, content: impl AsRef<[u8]>) -> Result<(), Error> {
    make_way(root, path)?;
    std::fs::write(path, content).map_err(|e| Error::Io(format!("writing {}: {e}", path.display())))
}

/// Put `content` in place of the file `path` in one step, over a new file next
/// to it with a name that nobody can know before: `<file>.<16 digits>.rivet-tmp`.
/// Such a file stays only if rivet is stopped between the two steps.
///
/// # Errors
/// If the new file cannot be made, written or renamed. `path` is unchanged then.
pub(crate) fn replace(path: &Path, content: &str) -> Result<(), Error> {
    use std::hash::{BuildHasher, RandomState};
    use std::io::Write;

    let number = RandomState::new().hash_one(std::time::SystemTime::now());
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{number:016x}.rivet-tmp"));
    let new = path.with_file_name(name);
    let io = |e: std::io::Error| Error::Io(format!("{}: {e}", new.display()));
    // This fails if there is anything at that name, also a link.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&new)
        .map_err(io)?;
    let done = file
        .write_all(content.as_bytes())
        .and_then(|()| keep_mode(path, &file))
        .and_then(|()| std::fs::rename(&new, path));
    done.map_err(|e| {
        let _ = std::fs::remove_file(&new);
        io(e)
    })
}

/// Give `file` the mode of `path`, without the right to run it.
#[cfg(unix)]
fn keep_mode(path: &Path, file: &std::fs::File) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => {
            let mode = meta.permissions().mode();
            file.set_permissions(std::fs::Permissions::from_mode(mode & 0o666))
                .or_else(|e| {
                    // A drive without modes, such as FAT, may refuse. The new
                    // file is right as it is, if it allows no more than the old.
                    let new = file.metadata()?.permissions().mode();
                    if allows_more(new, mode) {
                        Err(e)
                    } else {
                        Ok(())
                    }
                })
        }
        _ => Ok(()),
    }
}

/// Whether a file with the mode `new` allows anybody what `old` does not.
#[cfg(unix)]
fn allows_more(new: u32, old: u32) -> bool {
    new & !old & 0o7777 != 0
}

#[cfg(not(unix))]
fn keep_mode(_: &Path, _: &std::fs::File) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_stays_below_its_folder() {
        for name in ["REQ-1", "ext:REQ-1", "a.b", "a/b", "..a", "git"] {
            assert!(check_name(name).is_ok(), "{name}");
        }
        for name in [
            "",
            ".",
            "..",
            "../a",
            "a/../../b",
            "/a",
            "a\\b",
            "a\0",
            ".GIT/x",
            "a/.git",
        ] {
            assert!(check_name(name).is_err(), "{name}");
        }
    }

    #[test]
    fn a_path_stays_inside() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("p");
        // A folder that is not there yet has no links.
        assert!(check_inside(&root, Path::new("a")).is_ok());
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::create_dir_all(root.join(".git/hooks")).unwrap();
        for sub in ["a", "a/new/b.yaml", "./a", "new"] {
            assert!(check_inside(&root, Path::new(sub)).is_ok(), "{sub}");
        }
        for sub in ["..", "a/../../b", "/etc", ".git", "a/.Git/x"] {
            assert!(check_inside(&root, Path::new(sub)).is_err(), "{sub}");
        }
        #[cfg(unix)]
        {
            let link = |to: &str, at: &str| std::os::unix::fs::symlink(to, root.join(at)).unwrap();
            link("a", "in");
            link("..", "out");
            link(".git/hooks", "hooks");
            link("nowhere", "dead");
            assert!(check_inside(&root, Path::new("in/b.yaml")).is_ok());
            for sub in ["out/b.yaml", "hooks/pre-commit", "dead"] {
                assert!(check_inside(&root, Path::new(sub)).is_err(), "{sub}");
            }
            std::fs::write(tmp.path().join("other.yaml"), "").unwrap();
            assert!(check_file(&root, &root.join("a/new.yaml")).is_ok());
            assert!(check_file(&root, &root.join("in/new.yaml")).is_ok());
            for file in [
                "../other.yaml",
                "../new.yaml",
                "out/other.yaml",
                "dead",
                ".git/x",
            ] {
                assert!(check_file(&root, &root.join(file)).is_err(), "{file}");
            }
            for path in [
                "out/b.yaml",
                "dead",
                "dead/b.yaml",
                "hooks/x",
                "../other.yaml",
            ] {
                assert!(write(&root, &root.join(path), "x").is_err(), "{path}");
            }
            assert!(make_folder(&root, &root.join("out/new")).is_err());
            write(&root, &root.join("in/new/b.yaml"), "x").unwrap();
            assert!(root.join("a/new/b.yaml").is_file());
            assert!(!tmp.path().join("new").exists());
            assert_eq!(
                std::fs::read_to_string(tmp.path().join("other.yaml")).unwrap(),
                ""
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_mode_that_cannot_be_set_is_never_wider() {
        for (new, old, more) in [
            (0o755, 0o755, false),
            (0o600, 0o644, false),
            (0o644, 0o600, true),
            (0o755, 0o644, true),
            (0o4644, 0o644, true),
        ] {
            assert_eq!(allows_more(new, old), more, "{new:o} {old:o}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_replaced_without_the_right_to_run_it() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a.yaml");
        let mode = |to| std::fs::set_permissions(&file, PermissionsExt::from_mode(to)).unwrap();
        std::fs::write(&file, "old").unwrap();
        mode(0o750);
        replace(&file, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
        // A folder cannot be replaced, and nothing is left over.
        let folder = tmp.path().join("b");
        std::fs::create_dir_all(folder.join("c")).unwrap();
        assert!(replace(&folder, "new").is_err());
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 2);
    }
}
