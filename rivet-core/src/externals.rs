// rivet-core/src/externals.rs

// SAFETY-REVIEW (SCRC Phase 1, DD-058): File-scope blanket allow for
// the v0.4.3 clippy restriction-lint escalation. These lints are
// enabled at workspace scope at `warn` so new violations surface in
// CI; the existing call sites here are grandfathered in via this
// file-level allow until Phase 2 (per-site #[allow(...)] + rewrite).
// Rationale per lint class:
//   * unwrap_used / expect_used: legacy sites — many are on parser
//     post-conditions, BTreeMap lookups by key just inserted, or
//     regex::new on literals. Safe to keep; will migrate to ? with
//     typed errors in Phase 2 where user-facing.
//   * indexing_slicing / arithmetic_side_effects: tight math in
//     CST offsets, layout coordinates, and counted-loop indices that
//     is reviewed but not rewritten to checked_* for readability.
//   * as_conversions / cast_possible_truncation / cast_sign_loss:
//     usize<->u32/u64 in offsets where the value range is bounded by
//     input size (bytes of a loaded YAML file).
//   * wildcard_enum_match_arm / match_wildcard_for_single_variants:
//     tolerant parsers intentionally catch-all on token kinds.
//   * panic: only reached on programmer-error invariants.
//   * print_stdout / print_stderr: rivet-cli binary I/O.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::dbg_macro,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::model::ExternalProject;

/// A parsed artifact reference — either local or cross-repo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactRef {
    /// Local artifact ID (no prefix).
    Local(String),
    /// Cross-repo artifact: (prefix, id).
    External { prefix: String, id: String },
}

/// Parse an artifact reference string.
///
/// - `"REQ-001"` → `ArtifactRef::Local("REQ-001")`
/// - `"rivet:REQ-001"` → `ArtifactRef::External { prefix: "rivet", id: "REQ-001" }`
/// - `"linc-mesh:A-AVTP-STREAM"` → `ArtifactRef::External { prefix: "linc-mesh", id: "A-AVTP-STREAM" }`
pub fn parse_artifact_ref(s: &str) -> ArtifactRef {
    // Split on the first colon. The prefix must be a kebab-case project slug:
    // it starts with a lowercase letter and is otherwise lowercase letters,
    // digits, or hyphens. This matches the external `prefix:` declared in
    // rivet.yaml (e.g. `linc-mesh`, `spar`) and round-trips the stored
    // `<prefix>:<id>` form. Requiring a leading letter keeps an ordinary
    // local ID (which never starts a colon-delimited segment with a letter
    // slug) from being misread as a cross-repo reference.
    if let Some((prefix, id)) = s.split_once(':') {
        let valid_prefix = prefix.starts_with(|c: char| c.is_ascii_lowercase())
            && prefix
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if valid_prefix && !id.is_empty() {
            return ArtifactRef::External {
                prefix: prefix.to_string(),
                id: id.to_string(),
            };
        }
    }
    ArtifactRef::Local(s.to_string())
}

/// Check whether a git ref looks like a commit id (hex string, 7-40 chars, or
/// the 64 of a SHA-256 repository).
fn is_sha(git_ref: &str) -> bool {
    let len = git_ref.len();
    ((7..=40).contains(&len) || len == 64) && git_ref.chars().all(|c| c.is_ascii_hexdigit())
}

/// Sync a single external project into the cache directory.
///
/// For `path` externals: creates a symlink from `.rivet/repos/<prefix>` to the
/// working-tree directory (resolved and canonicalized), so that uncommitted
/// changes are visible immediately.
///
/// For `git` externals: clones or fetches the repo, checks out the specified ref.
///
/// When `local_only` is true and the external has a `path`, the git source is
/// skipped entirely — the symlink points straight at the working tree.
pub fn sync_external(
    ext: &ExternalProject,
    cache_dir: &Path,
    project_dir: &Path,
    local_only: bool,
    force: bool,
) -> Result<PathBuf, crate::error::Error> {
    sync_external_pinned(ext, cache_dir, project_dir, local_only, force, None)
}

/// As [`sync_external`], but checking out an exact commit when `pinned` is set.
///
/// REQ-311 / #853. `rivet lock` writes exact commit pins, but sync always
/// fetched the external's `ref:` head and never read the lockfile — so a
/// consumer's committed lock pinned for provenance while its federated CI
/// validated against whatever the sibling repos' heads happened to be. A
/// sibling force-push, artifact rename or bad commit silently changed what CI
/// saw, and a run could not be reproduced later.
///
/// The checkout machinery already handled SHAs (`is_sha` triggers
/// `--unshallow` so arbitrary commits are reachable); it simply was never
/// given one.
pub fn sync_external_pinned(
    ext: &ExternalProject,
    cache_dir: &Path,
    project_dir: &Path,
    local_only: bool,
    force: bool,
    pinned: Option<&str>,
) -> Result<PathBuf, crate::error::Error> {
    check_prefix(&ext.prefix)?;
    let dest = cache_dir.join(&ext.prefix);
    std::fs::create_dir_all(cache_dir)
        .map_err(|e| crate::error::Error::Io(format!("create cache dir: {e}")))?;

    // When --local is set and we have a path, always use the local path
    // (skip git entirely).
    let use_path = uses_local_path(ext, local_only);

    if use_path {
        let local_path = ext.path.as_ref().unwrap();
        // Resolve relative to project dir
        let resolved = if Path::new(local_path).is_relative() {
            project_dir.join(local_path)
        } else {
            PathBuf::from(local_path)
        };

        // Validate the directory exists before canonicalizing
        if !resolved.exists() {
            log::warn!(
                "external '{}': path '{}' does not exist (resolved to '{}'). \
                 Check that the path in rivet.yaml is correct and the directory is accessible.",
                ext.prefix,
                local_path,
                resolved.display()
            );
            return Err(crate::error::Error::Io(format!(
                "external '{}': path '{}' does not exist (resolved to '{}'). \
                 Ensure the directory exists and is accessible on this platform.",
                ext.prefix,
                local_path,
                resolved.display()
            )));
        }

        // Canonicalize to normalize platform-specific separators and resolve
        // symlinks, "..", etc.
        let resolved = resolved.canonicalize().map_err(|e| {
            crate::error::Error::Io(format!(
                "external '{}': failed to canonicalize path '{}' (resolved to '{}'): {e}. \
                 This may indicate a permissions issue or a broken symlink in the path.",
                ext.prefix,
                local_path,
                resolved.display()
            ))
        })?;

        // The link takes the place of a clone from `git:`.
        if dest.is_symlink() {
            std::fs::remove_file(&dest)
                .map_err(|e| crate::error::Error::Io(format!("{}: {e}", dest.display())))?;
        } else if dest.exists() {
            if dest.canonicalize().is_ok_and(|d| resolved.starts_with(d)) {
                return Err(crate::error::Error::Io(format!(
                    "external '{}': its path '{}' is the clone that sync itself made. \
                     Name a directory outside of it",
                    ext.prefix, local_path
                )));
            }
            clear_clone(ext, cache_dir, &dest)?;
        }

        // Symlink directly to the working tree so uncommitted changes are
        // picked up immediately.
        #[cfg(unix)]
        std::os::unix::fs::symlink(&resolved, &dest)
            .map_err(|e| crate::error::Error::Io(format!("symlink: {e}")))?;

        #[cfg(not(unix))]
        {
            copy_dir_recursive(&resolved, &dest)?;
        }

        return Ok(dest);
    }

    if let Some(ref git_url) = ext.git {
        // A lockfile pin wins over the declared `ref:` — that is what makes a
        // `--locked` sync reproducible.
        let git_ref = pinned.unwrap_or_else(|| ext.git_ref.as_deref().unwrap_or("main"));
        check_address(&ext.prefix, git_url, git_ref)?;
        let git_url = &remote_url(git_url);
        // `sync --local` left a link to the user's own working tree. Nothing
        // below may touch that tree, so a clone replaces the link.
        if let Ok(linked) = std::fs::read_link(&dest) {
            std::fs::remove_file(&dest)
                .map_err(|e| crate::error::Error::Io(format!("{}: {e}", dest.display())))?;
            let synced =
                sync_external_pinned(ext, cache_dir, project_dir, local_only, force, pinned);
            #[cfg(unix)]
            if synced.is_err() && !dest.exists() {
                std::os::unix::fs::symlink(&linked, &dest).ok();
            }
            #[cfg(not(unix))]
            drop(linked);
            return synced;
        }
        let dest_str = dest
            .to_str()
            .ok_or_else(|| crate::error::Error::Io("invalid cache path".into()))?
            .to_string();

        // Disable git hooks for all git operations to prevent code execution
        // from malicious repositories (e.g., post-checkout, post-merge hooks).
        // Use `-c` (not `--config`) for compatibility with git < 2.32.
        let no_hooks = ["-c", "core.hooksPath=/dev/null"];

        if dest.join(".git").symlink_metadata().is_ok() {
            check_clone(&ext.prefix, git_url, &dest)?;
            cache_git_ok(&dest, &["rev-parse", "--git-dir"]).map_err(|e| {
                crate::error::Error::Io(format!(
                    "external '{}': {} is not a usable git clone ({e}). If you worked in it, save \
                     your files first. Then delete that folder and sync again.",
                    ext.prefix,
                    dest.display()
                ))
            })?;
            let untouched = untouched_state(&dest);
            // Guard: refuse to fetch+checkout over an external whose cached
            // working tree has uncommitted, tracked changes. Re-syncing would
            // move HEAD out from under (or fail cryptically on top of) edits a
            // user made while co-developing both repos in `.rivet/repos/`,
            // silently losing their work. The supported way to "work in both"
            // is to commit & push the changes upstream and re-sync, or use a
            // `path:` external (a symlink to the live tree). `--force` opts out.
            if !force && is_working_tree_dirty(&dest) {
                return Err(crate::error::Error::Io(format!(
                    "external '{}' has uncommitted changes in {} — refusing to sync over them.\n\
                     Commit & push them upstream then re-sync, or re-run with `--force` to discard.\n\
                     (To co-develop both repos, clone the other one yourself and name that directory \
                     with `path:` instead of `git:`.)",
                    ext.prefix,
                    dest.display()
                )));
            }
            checkout_ref(ext, git_url, &dest, git_ref, force)?;
            record_again(&dest, untouched);
        } else {
            // Clone fresh — use --depth 1 for performance and -b for
            // branch/tag selection.  Avoid --config which is not supported
            // by all git versions; any post-clone configuration is applied
            // as a separate step.
            if is_sha(git_ref) {
                // Cannot use -b with a commit SHA; do a full clone then checkout.
                let output = git_command()
                    .args(no_hooks)
                    .args(["clone", "--", git_url, &dest_str])
                    .output()
                    .map_err(|e| crate::error::Error::Io(format!("git clone: {e}")))?;
                if !output.status.success() {
                    return Err(crate::error::Error::Io(format!(
                        "git clone failed: {}",
                        String::from_utf8_lossy(&output.stderr)
                    )));
                }
                checkout_ref(ext, git_url, &dest, git_ref, force)?;
            } else {
                // Branch or tag — use shallow clone with -b for efficiency.
                let output = git_command()
                    .args(no_hooks)
                    .args([
                        "clone", "--depth", "1", "-b", git_ref, "--", git_url, &dest_str,
                    ])
                    .output()
                    .map_err(|e| crate::error::Error::Io(format!("git clone: {e}")))?;
                if !output.status.success() {
                    // Fallback: the ref might not be directly cloneable with -b
                    // (e.g. it's a short tag that git doesn't resolve). Try a
                    // plain clone + checkout instead.
                    let output = git_command()
                        .args(no_hooks)
                        .args(["clone", "--depth", "1", "--", git_url, &dest_str])
                        .output()
                        .map_err(|e| crate::error::Error::Io(format!("git clone: {e}")))?;
                    if !output.status.success() {
                        return Err(crate::error::Error::Io(format!(
                            "git clone failed: {}",
                            String::from_utf8_lossy(&output.stderr)
                        )));
                    }
                    checkout_ref(ext, git_url, &dest, git_ref, force)?;
                } else {
                    record_synced(&dest)?;
                }
            }
            // Just cloned, a commit is from the remote also if only a tag
            // reaches it.
            if is_sha(git_ref)
                && commit_of(&dest, SYNCED_REF).is_none()
                && let Some(commit) = commit_of(&dest, git_ref)
            {
                cache_git_ok(&dest, &["update-ref", SYNCED_REF, &commit])?;
            }
            // The user may have saved work while git was at it.
            let own = own_state(&dest).map(|own| OwnState { log: 0, ..own });
            record_again(&dest, own);
        }
        return Ok(dest);
    }

    Err(crate::error::Error::Io(
        "external must have either 'git' or 'path'".into(),
    ))
}

/// Whether `rivet sync` reads this external from its `path:` working tree
/// rather than cloning its `git:` ref. The ONE rule that sync, lock and the
/// lock-drift warning share (#1138): `lock` used to pick `path:` whenever it
/// existed, so with both declared it pinned the developer's local checkout —
/// whatever branch it was on, pushed or not — while `sync` fetched the
/// declared `ref:`. A lock committed from a laptop then sent `sync --locked`
/// in CI to commits the declared ref never named.
pub fn uses_local_path(ext: &ExternalProject, local_only: bool) -> bool {
    ext.path.is_some() && (local_only || ext.git.is_none())
}

/// The git checkout whose HEAD `rivet lock` pins for `ext` — the same source
/// [`sync_external`] populates under the same `local_only` choice.
///
/// For a `git:` external read from git, that is `.rivet/repos/<prefix>`, and
/// it must be a real clone. Two states are refused rather than pinned:
/// - no clone yet: pinning anything else would record a commit sync never
///   fetched, so the error says to run `rivet sync`;
/// - a symlink: that is what `sync --local` leaves behind, pointing at the
///   `path:` working tree, so following it would reintroduce exactly the
///   local pin this function exists to prevent.
pub fn lock_source_dir(
    ext: &ExternalProject,
    cache_dir: &Path,
    project_dir: &Path,
    local_only: bool,
) -> Result<PathBuf, crate::error::Error> {
    if uses_local_path(ext, local_only) {
        return Ok(resolve_external_dir(ext, cache_dir, project_dir));
    }
    let dest = cache_dir.join(&ext.prefix);
    if dest.is_symlink() {
        return Err(crate::error::Error::Io(format!(
            "external '{}': {} is a `rivet sync --local` link to the path: checkout, not a \
             clone of the declared git ref. Run `rivet sync` (without --local) before \
             `rivet lock`, or pin the local checkout deliberately with `rivet lock --local`.",
            ext.prefix,
            dest.display()
        )));
    }
    if !dest.join(".git").exists() {
        return Err(crate::error::Error::Io(format!(
            "external '{}': no synced git checkout at {}. Run `rivet sync` first, or pin \
             the path: checkout with `rivet lock --local`.",
            ext.prefix,
            dest.display()
        )));
    }
    Ok(dest)
}

/// Resolve the directory for an external project.
///
/// For `path` externals: resolves relative to project_dir, canonicalizes.
/// For `git` externals: returns `cache_dir/<prefix>`.
pub fn resolve_external_dir(
    ext: &ExternalProject,
    cache_dir: &Path,
    project_dir: &Path,
) -> PathBuf {
    if let Some(ref local_path) = ext.path {
        let p = if Path::new(local_path).is_relative() {
            project_dir.join(local_path)
        } else {
            PathBuf::from(local_path)
        };
        // #854: a dead `path:` used to take out the whole external, and one
        // nonexistent path was enough to degrade EVERY cross-repo ref —
        // including externals whose repos had synced fine — into a local
        // "target does not exist" error. Where a `git:` is also declared there
        // is a perfectly good second source, so use it.
        //
        // Only when `git:` exists. With no git url the dead path is left as-is
        // so the resulting error still names the path the author actually
        // wrote, rather than a cache directory they never configured.
        if !p.exists() && ext.git.is_some() {
            let cached = cache_dir.join(&ext.prefix);
            // Said out loud, not silently substituted: this issue began with a
            // reader unable to tell which source had been used.
            log::warn!(
                "external '{}': path '{}' does not exist — falling back to the \
                 git cache at {}. Run `rivet sync` if that is empty.",
                ext.prefix,
                p.display(),
                cached.display()
            );
            return cached;
        }
        p.canonicalize().unwrap_or(p)
    } else {
        cache_dir.join(&ext.prefix)
    }
}

/// Sync all externals declared in the project config.
///
/// When `local_only` is true, externals that have a `path` will use it
/// directly (symlink to working tree) and skip any git fetch/clone.
pub fn sync_all(
    externals: &BTreeMap<String, ExternalProject>,
    project_dir: &Path,
    local_only: bool,
    force: bool,
) -> Result<Vec<(String, PathBuf)>, crate::error::Error> {
    let cache_dir = cache_dir_of(project_dir)?;
    let mut results = Vec::new();
    for (name, ext) in externals {
        let path = sync_external(ext, &cache_dir, project_dir, local_only, force)?;
        results.push((name.clone(), path));
    }
    Ok(results)
}

/// Sync every external to the exact commit recorded in `rivet.lock`.
///
/// REQ-311 / #853. Mirrors `cargo --locked`: it does not update the lock and it
/// FAILS rather than floating when a pin is missing, because silently falling
/// back to the branch head is precisely the behaviour that made a committed
/// lock decorative.
///
/// Returns each external's resolved path alongside the commit it was pinned to,
/// so a CI log can record what was actually validated.
pub fn sync_all_locked(
    externals: &BTreeMap<String, ExternalProject>,
    project_dir: &Path,
    lock: &Lockfile,
    force: bool,
) -> Result<Vec<(String, PathBuf, String)>, crate::error::Error> {
    let cache_dir = cache_dir_of(project_dir)?;
    let mut results = Vec::new();
    for (name, ext) in externals {
        let Some(entry) = lock.pins.get(name) else {
            return Err(crate::error::Error::Io(format!(
                "external '{name}' has no pin in rivet.lock — refusing to sync it at its \
                 branch head under `--locked`, which is the float this flag exists to \
                 prevent. Run `rivet lock` to record a pin, or drop `--locked`."
            )));
        };
        let path = sync_external_pinned(
            ext,
            &cache_dir,
            project_dir,
            false,
            force,
            Some(&entry.commit),
        )?;
        let mut commit = entry.commit.clone();
        if uses_local_path(ext, false) {
            // A link is at whatever commit the user's own tree is at.
            commit = git_head_sha(&path).unwrap_or_else(|_| "an unknown commit".into());
            // No `git status` here: a config in that folder can name programs
            // that git runs to compare files.
            log::warn!(
                "external '{name}' is a path, and --locked does not move it: {}. Uncommitted \
                 changes there are not checked",
                if commit == entry.commit {
                    format!("it is at the pinned commit {commit}")
                } else {
                    format!("rivet.lock pins {}, but it is at {commit}", entry.commit)
                }
            );
        }
        results.push((name.clone(), path, commit));
    }
    Ok(results)
}

/// Ensure the external cache (`.rivet/repos/`) is in `.gitignore`. Returns true
/// if added, false if already present.
pub fn ensure_gitignore(project_dir: &Path) -> Result<bool, crate::error::Error> {
    let gitignore = project_dir.join(".gitignore");
    if gitignore.exists() {
        let content = std::fs::read_to_string(&gitignore)
            .map_err(|e| crate::error::Error::Io(format!("read .gitignore: {e}")))?;
        // Already covered if any line ignores the cache — either the narrow
        // `.rivet/repos/` we write, or a broad `.rivet/` a user added.
        if content.lines().any(|l| {
            let t = l.trim();
            t == ".rivet/repos/" || t == ".rivet/repos" || t == ".rivet/" || t == ".rivet"
        }) {
            return Ok(false); // already present
        }
    }
    // Append. Ignore ONLY the external cache (`.rivet/repos/`), never the whole
    // `.rivet/` directory — rivet itself tracks files under it (e.g.
    // `.rivet/agent-context.md`), and a blanket `.rivet/` would silently
    // un-track them on a fresh checkout (#433).
    use std::io::Write;
    crate::own_files::check_inside(project_dir, Path::new(".gitignore"))?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&gitignore)
        .map_err(|e| crate::error::Error::Io(format!("open .gitignore: {e}")))?;
    writeln!(f, "\n# Rivet external project cache\n.rivet/repos/")
        .map_err(|e| crate::error::Error::Io(format!("write .gitignore: {e}")))?;
    Ok(true) // added
}

/// Load artifacts and schema from an external project directory.
///
/// Reads the external project's `rivet.yaml`, discovers its sources,
/// loads all artifacts, and also loads the external's own schema set
/// (so the downstream caller can type-check `<prefix>:`-scoped artifacts
/// against the schemas the external itself was validated under — REQ-007,
/// issue #245).
///
/// The returned schema is `None` when the external's `rivet.yaml`
/// declares no schemas, or its declared schemas fail to load. In that
/// permissive-fallback case the caller is expected to demote any
/// `unknown artifact type` for this external's prefix from ERROR to INFO.
pub fn load_external_project(
    project_dir: &Path,
) -> Result<(Vec<crate::model::Artifact>, Option<crate::schema::Schema>), crate::error::Error> {
    let config_path = project_dir.join("rivet.yaml");
    if !config_path.exists() {
        return Err(crate::error::Error::Io(format!(
            "external project at {} has no rivet.yaml — \
             expected config at {}",
            project_dir.display(),
            config_path.display()
        )));
    }
    let config = crate::load_project_config(&config_path)?;

    if config.sources.is_empty() {
        log::warn!(
            "external project at {} has rivet.yaml but no sources declared",
            project_dir.display()
        );
    }

    // Load the external's own schemas so cross-prefix artifacts can be
    // type-checked against the schemas they were authored under.
    // `schemas-path` is implicit: rivet always falls back to
    // <project>/schemas/, then the binary location, then embedded.
    // `None` here means "permissive-fallback mode" — see doc comment.
    let schema = if config.project.schemas.is_empty() {
        None
    } else {
        let schemas_dir = project_dir.join("schemas");
        match crate::load_schemas(&config.project.schemas, &schemas_dir) {
            Ok(s) => Some(s),
            Err(e) => {
                log::warn!(
                    "external project at {} declares schemas {:?} but they failed to load \
                     ({e}) — type-check errors for prefix '<this external>' will be \
                     demoted to INFO",
                    project_dir.display(),
                    config.project.schemas,
                );
                None
            }
        }
    };

    let mut artifacts = Vec::new();
    for source in &config.sources {
        let source_path = project_dir.join(&source.path);
        if !source_path.exists() {
            log::warn!(
                "external project source '{}' does not exist at {} — \
                 check that the path in rivet.yaml matches the repository layout",
                source.path,
                source_path.display()
            );
            continue;
        }
        // For source-format extraction we still need a schema (e.g. stpa-yaml
        // shorthand expansion keys off it). Use the external's own schema if
        // we have one, else fall through to the empty schema as before.
        let extraction_schema = schema
            .clone()
            .unwrap_or_else(|| crate::schema::Schema::merge(&[]));
        let loaded = crate::load_artifacts(source, project_dir, &extraction_schema)?;
        artifacts.extend(loaded);
    }

    if artifacts.is_empty() {
        log::warn!(
            "external project at {} loaded 0 artifacts — \
             check sources in rivet.yaml or run 'rivet validate' in that directory",
            project_dir.display()
        );
    } else {
        log::info!(
            "external project at {} loaded {} artifacts",
            project_dir.display(),
            artifacts.len()
        );
    }

    Ok((artifacts, schema))
}

/// A resolved external with its loaded artifacts and (optionally) its own schema.
///
/// `schema` is `Some` when the external's `rivet.yaml` declared schemas and
/// they loaded successfully. It is `None` when the external declared no
/// schemas or its schemas failed to load — callers in that case treat the
/// external as opaque and demote unknown-artifact-type ERRORs to INFO for
/// the external's prefix (issue #245).
#[derive(Debug)]
pub struct ResolvedExternal {
    pub prefix: String,
    pub project_dir: PathBuf,
    pub artifacts: Vec<crate::model::Artifact>,
    pub schema: Option<crate::schema::Schema>,
}

/// Load all external projects from cache and return their artifacts + schemas.
pub fn load_all_externals(
    externals: &BTreeMap<String, ExternalProject>,
    project_dir: &Path,
) -> Result<Vec<ResolvedExternal>, crate::error::Error> {
    let cache_dir = project_dir.join(".rivet/repos");
    let mut resolved = Vec::new();
    for ext in externals.values() {
        let ext_dir = resolve_external_dir(ext, &cache_dir, project_dir);
        let (artifacts, schema) = load_external_project(&ext_dir)?;
        resolved.push(ResolvedExternal {
            prefix: ext.prefix.clone(),
            project_dir: ext_dir,
            artifacts,
            schema,
        });
    }
    Ok(resolved)
}

/// A broken cross-repo reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenRef {
    pub reference: String,
    pub reason: BrokenRefReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrokenRefReason {
    UnknownPrefix(String),
    NotFoundInExternal { prefix: String, id: String },
    NotFoundLocally(String),
}

/// Validate a list of artifact reference strings against local and external ID sets.
///
/// Returns a list of broken references. An empty return means all refs resolved.
pub fn validate_refs(
    refs: &[&str],
    local_ids: &std::collections::HashSet<String>,
    external_ids: &BTreeMap<String, std::collections::HashSet<String>>,
) -> Vec<BrokenRef> {
    let mut broken = Vec::new();
    for r in refs {
        match parse_artifact_ref(r) {
            ArtifactRef::Local(id) => {
                if !local_ids.contains(&id) {
                    broken.push(BrokenRef {
                        reference: r.to_string(),
                        reason: BrokenRefReason::NotFoundLocally(id),
                    });
                }
            }
            ArtifactRef::External { prefix, id } => {
                if let Some(ids) = external_ids.get(&prefix) {
                    if !ids.contains(&id) {
                        broken.push(BrokenRef {
                            reference: r.to_string(),
                            reason: BrokenRefReason::NotFoundInExternal { prefix, id },
                        });
                    }
                } else {
                    broken.push(BrokenRef {
                        reference: r.to_string(),
                        reason: BrokenRefReason::UnknownPrefix(prefix),
                    });
                }
            }
        }
    }
    broken
}

/// A lockfile pinning externals to exact commits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lockfile {
    pub pins: BTreeMap<String, LockEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<String>,
    pub commit: String,
    pub prefix: String,
}

/// Whether a git working tree has uncommitted, *tracked* modifications.
///
/// Returns true if `git status --porcelain` reports any staged or unstaged
/// change to a tracked file. Untracked files (`??`) are ignored: a re-sync's
/// `git checkout` preserves them, so they are not "work that sync would
/// destroy". Returns false if the status cannot be determined (e.g. git is
/// unavailable) — the caller's checkout will then surface any real conflict
/// rather than this guard blocking on an indeterminate state.
pub fn is_working_tree_dirty(repo_dir: &Path) -> bool {
    let status = ["status", "--porcelain", "--ignore-submodules=dirty"];
    let output = match git_in(repo_dir).args(status).output() {
        Ok(o) if o.status.success() => o,
        _ => return false,
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| !line.trim_start().is_empty() && !line.starts_with("??"))
}

/// Names the commit that rivet itself checked out last in a cached external.
const SYNCED_REF: &str = "refs/rivet/synced";
/// Names what the last sync fetched. The cache's own branches and tags stay as
/// they are: the user may work there.
const FETCHED_REF: &str = "refs/rivet/fetched";

/// git, without the repository that a hook of the project names in the
/// environment.
fn git_command() -> Command {
    let mut git = Command::new("git");
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
        "GIT_PREFIX",
        "GIT_CONFIG",
        "GIT_SHALLOW_FILE",
        "GIT_GRAFT_FILE",
        "GIT_REPLACE_REF_BASE",
        "GIT_ATTR_SOURCE",
        "GIT_EXTERNAL_DIFF",
    ] {
        git.env_remove(name);
    }
    // Only these ways to a remote, also where a config rewrites the address.
    // What the user allows may be less.
    let allowed = std::env::var("GIT_ALLOW_PROTOCOL").ok();
    let allow = |p: &&str| {
        allowed
            .as_ref()
            .is_none_or(|a| a.split(':').any(|a| a == *p))
    };
    let protocols: Vec<_> = PROTOCOLS.into_iter().filter(allow).collect();
    git.env("GIT_ALLOW_PROTOCOL", protocols.join(":"));
    // An external is read without its submodules.
    git.args(["-c", "submodule.recurse=false"]);
    git.args(["-c", "fetch.recurseSubmodules=false"]);
    git
}

/// The ways to a remote that `git:` may name.
const PROTOCOLS: [&str; 3] = ["https", "ssh", "file"];

/// An external's `prefix:` names one folder in the cache.
fn check_prefix(prefix: &str) -> Result<(), crate::error::Error> {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    if prefix.starts_with(|c: char| c.is_ascii_alphanumeric()) && prefix.chars().all(plain) {
        return Ok(());
    }
    Err(crate::error::Error::Io(format!(
        "external '{prefix}': a prefix starts with a letter or digit and has only letters, \
         digits, `-`, `_` and `.` in it"
    )))
}

/// `git:` is the address of a repository and `ref:` a name in it, not an
/// option of git's.
fn check_address(prefix: &str, git: &str, git_ref: &str) -> Result<(), crate::error::Error> {
    let refuse = |why: String| {
        Err(crate::error::Error::Io(format!(
            "external '{prefix}': {why}"
        )))
    };
    if git_ref.starts_with('-') {
        return refuse(format!("`ref: {git_ref}` starts with `-`"));
    }
    if git.is_empty() || git.starts_with('-') {
        return refuse(format!("`git: {git}` is not the address of a repository"));
    }
    let scheme = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    let (name, rest) = git.split_at(git.find(|c| !scheme(c)).unwrap_or(git.len()));
    let other = !PROTOCOLS.contains(&name.to_ascii_lowercase().as_str());
    if !name.is_empty() && (rest.starts_with("::") || (rest.starts_with("://") && other)) {
        return refuse(format!(
            "`git: {git}` is not reached by https, ssh or a path; rivet uses no other way"
        ));
    }
    Ok(())
}

/// The folder for the clones of a project. It is in the project itself: sync
/// replaces and moves what stands there.
fn cache_dir_of(project_dir: &Path) -> Result<PathBuf, crate::error::Error> {
    let cache_dir = project_dir.join(".rivet/repos");
    for dir in [project_dir.join(".rivet"), cache_dir.clone()] {
        if dir.is_symlink() {
            return Err(crate::error::Error::Io(format!(
                "{} is a link to another folder. Sync changes what is in there, so it works \
                 only in a folder of the project itself: remove the link",
                dir.display()
            )));
        }
    }
    Ok(cache_dir)
}

/// Whether a clone's own config may have this setting. Those that `git clone`
/// writes, and others that name no program and no other file.
fn plain_setting(key: &str) -> bool {
    const PLAIN: [&str; 25] = [
        "core.abbrev",
        "core.autocrlf",
        "core.bare",
        "core.eol",
        "core.filemode",
        "core.ignorecase",
        "core.logallrefupdates",
        "core.longpaths",
        "core.precomposeunicode",
        "core.quotepath",
        "core.repositoryformatversion",
        "core.safecrlf",
        "core.sharedrepository",
        "core.symlinks",
        "extensions.objectformat",
        "extensions.partialclone",
        "extensions.refstorage",
        "lfs.repositoryformatversion",
        "merge.ff",
        "pull.ff",
        "pull.rebase",
        "push.autosetupremote",
        "push.default",
        "user.email",
        "user.name",
    ];
    const REMOTE: [&str; 7] = [
        "url",
        "pushurl",
        "fetch",
        "tagopt",
        "prune",
        "promisor",
        "partialclonefilter",
    ];
    let last = key.rsplit('.').next().unwrap_or_default();
    PLAIN.contains(&key)
        || key.starts_with("branch.")
        || (key.starts_with("remote.") && REMOTE.contains(&last))
        || (key.starts_with("submodule.") && matches!(last, "url" | "active"))
        || (key.starts_with("lfs.") && matches!(last, "access" | "locksverify"))
}

/// Whether the setting is for no remote, or for one whose name git cannot take
/// for `address`, which is what `sync` fetches from.
fn plain_remote(key: &str, address: &str) -> bool {
    let remote = key.strip_prefix("remote.");
    let Some((name, _)) = remote.and_then(|rest| rest.rsplit_once('.')) else {
        return true;
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    name != address && name.chars().all(plain)
}

/// A clone in the cache may have come with the project, and git does what the
/// config in it says. Nothing in the folder can show that rivet made it, so
/// its config has to be a plain one.
fn check_clone(prefix: &str, address: &str, dest: &Path) -> Result<(), crate::error::Error> {
    let refuse = |why: String| {
        Err(crate::error::Error::Io(format!(
            "external '{prefix}': {why}. If you worked in {}, save your files first. Then delete \
             that folder and sync again.",
            dest.display()
        )))
    };
    let git = dest.join(".git");
    if !git.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
        return refuse("its `.git` is not a folder, so rivet did not clone it".into());
    }
    if git.join("commondir").symlink_metadata().is_ok() {
        return refuse("its `.git` belongs to another repository".into());
    }
    // git would write through it.
    if let Some(link) = link_in(&git) {
        return refuse(format!("`{}` is a link", link.display()));
    }
    // git takes the address for the name of a remote if there is one, and goes
    // to the address of that. These are the files of older versions of git.
    let named = |folder: &str| git.join(folder).join(address).symlink_metadata().is_ok();
    if !address.contains('/') && (named("remotes") || named("branches")) {
        return refuse(format!("its `.git` has a remote that is named `{address}`"));
    }
    let config = git.join("config");
    if config.symlink_metadata().is_err() {
        // Without one it is no clone; git says what is wrong with it.
        return Ok(());
    }
    if config.is_symlink() {
        return refuse("its `.git/config` is a link".into());
    }
    let output = git_command()
        .args(["config", "--no-includes", "--null", "--name-only"])
        .args(["--list", "--file"])
        .arg(&config)
        .output()
        .map_err(|e| crate::error::Error::Io(format!("git config: {e}")))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return refuse(format!("git cannot read its config ({})", said.trim()));
    }
    let keys = String::from_utf8_lossy(&output.stdout);
    match keys
        .split('\0')
        .filter(|key| !key.is_empty())
        .find(|key| !plain_setting(key) || !plain_remote(key, address))
    {
        Some(key) => refuse(format!(
            "its `.git/config` sets `{key}`, which rivet does not use in a clone"
        )),
        None => Ok(()),
    }
}

/// A link in the `.git` of a clone, or a folder in it that cannot be read. A
/// template of the user may have links in `hooks`, which rivet does not run.
fn link_in(git: &Path) -> Option<std::path::PathBuf> {
    let hooks = git.join("hooks");
    let mut folders = vec![git.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            return Some(folder);
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            let Ok(meta) = path.symlink_metadata() else {
                continue;
            };
            if meta.is_symlink() && path != hooks {
                return Some(path);
            }
            if meta.is_dir() && path != hooks {
                folders.push(path);
            }
        }
    }
    None
}

/// git in the repository that `dir` belongs to. If `dir` has a `.git`, it is
/// that one: when it is damaged, git would go on to the folders above, and
/// for a clone in the cache that is the user's own project.
fn git_in(dir: &Path) -> Command {
    let mut git = git_command();
    git.current_dir(dir);
    // The folder's own config must not name a file system monitor, nor may a
    // repository stand in it as ordinary files. A config can still name filter
    // programs: compare no files in a folder that rivet did not clone.
    git.args(["-c", "core.fsmonitor=false"]);
    git.args(["-c", "core.hooksPath=/dev/null"]);
    git.args(["-c", "safe.bareRepository=explicit"]);
    if dir.join(".git").symlink_metadata().is_ok()
        && let Some(above) = dir.canonicalize().ok().as_deref().and_then(Path::parent)
    {
        git.env("GIT_CEILING_DIRECTORIES", above);
    }
    git
}

/// Run git in a cached external, with the repository's hooks disabled.
fn cache_git(dest: &Path, args: &[&str]) -> Result<std::process::Output, crate::error::Error> {
    git_in(dest)
        // Nothing may change the clone after its files are recorded.
        .args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"])
        .args(args)
        .output()
        .map_err(|e| crate::error::Error::Io(format!("git {}: {e}", args[0])))
}

/// As [`cache_git`], but a failure of the command is an error too.
fn cache_git_ok(dest: &Path, args: &[&str]) -> Result<String, crate::error::Error> {
    let output = cache_git(dest, args)?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(crate::error::Error::Io(format!(
        "git {} failed: {}",
        args[0],
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

/// `git:` as every git command can use it. `git clone ../up` reads the path
/// from the current directory; inside the cache it names another place.
fn remote_url(git: &str) -> String {
    let path = Path::new(git);
    let local = path.is_relative() && (!git.contains(':') || path.exists());
    match std::path::absolute(path) {
        Ok(absolute) if local => absolute.to_string_lossy().into_owned(),
        _ => git.to_string(),
    }
}

/// Remember what `git clone` checked out as rivet's own checkout, see
/// [`has_local_commits`]. HEAD may be a commit of the user by now.
fn record_synced(dest: &Path) -> Result<(), crate::error::Error> {
    let commit = cloned_commit(dest).unwrap_or_else(|| "HEAD".into());
    cache_git_ok(dest, &["update-ref", SYNCED_REF, &commit]).map(drop)
}

/// The commit that the clone started at, as git's log of HEAD has it.
fn cloned_commit(dest: &Path) -> Option<String> {
    let log = std::fs::read_to_string(dest.join(".git/logs/HEAD")).ok()?;
    let first = log.lines().next().filter(|l| l.contains("\tclone:"))?;
    first.split(' ').nth(1).map(String::from)
}

/// Whether git repository `dest` holds commits below `revs` that never came
/// from a remote. The remote may have rewritten its branch since, so git's log
/// of what the remote-tracking branches were counts too, and the commit the
/// cache was cloned at.
fn has_local_commits(dest: &Path, revs: &[&str]) -> bool {
    fn log_files(dir: &Path, files: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                log_files(&path, files);
            } else {
                files.push(path);
            }
        }
    }
    let logs = dest.join(".git/logs");
    let mut files = Vec::new();
    log_files(&logs.join("refs/remotes"), &mut files);
    let mut known = std::collections::BTreeSet::new();
    // A line is `<old id> <new id> <who and when>\t<what>`.
    for file in files {
        for line in std::fs::read_to_string(file).unwrap_or_default().lines() {
            known.extend(line.split(' ').take(2).map(String::from));
        }
    }
    known.extend(cloned_commit(dest));
    let mut args = vec!["rev-list", "-n1", "--ignore-missing"];
    args.extend(revs);
    args.extend(["--not", "--remotes", "--glob=refs/rivet/*"]);
    args.extend(known.iter().map(String::as_str).filter(|id| is_sha(id)));
    // An unborn HEAD has no commits.
    cache_git_ok(dest, &args).is_ok_and(|out| !out.trim().is_empty())
}

/// Below the cache, where [`clear_clone`] moves what it does not delete.
const KEPT_DIR: &str = ".kept";
/// In a clone's `.git`: its files as rivet's last sync left them.
const FILES_RECORD: &str = "rivet-files";

/// One line for each file below `dest`, with what changes when it is written.
fn list_files(dest: &Path) -> std::io::Result<std::collections::BTreeSet<String>> {
    fn walk(
        root: &Path,
        dir: &Path,
        lines: &mut std::collections::BTreeSet<String>,
    ) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            let name = path.strip_prefix(root).unwrap_or(&path);
            // `git status` writes the index. What is only staged is an object.
            if name == Path::new(".git/index") || name == Path::new(".git").join(FILES_RECORD) {
                continue;
            }
            let meta = path.symlink_metadata()?;
            if meta.is_dir() {
                lines.insert(format!("{name:?} dir"));
                walk(root, &path, lines)?;
                continue;
            }
            let mut line = format!("{name:?} {}", meta.len());
            // An object's name is its content. A clone on the same disk shares
            // the file, which changes its times.
            if !name.starts_with(".git/objects") {
                line += &format!(" {:?}", meta.modified()?);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    line += &format!(" {}.{} {}", meta.ctime(), meta.ctime_nsec(), meta.ino());
                }
            }
            lines.insert(line);
        }
        Ok(())
    }
    let mut lines = std::collections::BTreeSet::new();
    walk(dest, dest, &mut lines)?;
    Ok(lines)
}

/// Remember the files of a clone that holds nothing but what rivet put there.
/// Without the record the clone is kept, so a failure loses nothing.
fn record_files(dest: &Path) {
    let record = dest.join(".git").join(FILES_RECORD);
    std::fs::remove_file(&record).ok();
    if let Ok(lines) = list_files(dest) {
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        std::fs::write(record, text).ok();
    }
}

/// What in a clone's `.git` only the user changes.
struct OwnState {
    refs: String,
    /// The number of lines in git's log of HEAD.
    log: usize,
    /// Such as the config, hooks and worktrees, as [`list_files`] has them.
    files: std::collections::BTreeSet<String>,
}

/// The clone's own state, if nobody changed the clone since rivet's last sync.
fn untouched_state(dest: &Path) -> Option<OwnState> {
    let untouched = foreign_changes(dest).is_some_and(|files| files.is_empty());
    untouched.then(|| own_state(dest)).flatten()
}

fn head_log(dest: &Path) -> Vec<String> {
    let log = std::fs::read_to_string(dest.join(".git/logs/HEAD")).unwrap_or_default();
    log.lines().map(String::from).collect()
}

fn own_state(dest: &Path) -> Option<OwnState> {
    // What a sync changes. The refs are compared by name.
    const SYNC: [&str; 9] = [
        "HEAD",
        "ORIG_HEAD",
        "FETCH_HEAD",
        "shallow",
        "packed-refs",
        "objects",
        "refs",
        "logs",
        "index",
    ];
    let refs = cache_git_ok(dest, &["for-each-ref"]).ok()?;
    let own = refs.lines().filter(|line| !line.contains("\trefs/rivet/"));
    let mut files = list_files(dest).ok()?;
    files.retain(|line| {
        let name = line.trim_start_matches('"').strip_prefix(".git/");
        let first = name.and_then(|name| name.split(['/', '"']).next());
        first.is_some_and(|first| !SYNC.contains(&first))
    });
    Some(OwnState {
        refs: own.collect::<Vec<_>>().join("\n"),
        log: head_log(dest).len(),
        files,
    })
}

/// Record the files again after a sync of a clone that was as `before`. What
/// the user saved in the meantime must not get into the record, so git has to
/// show no changed, new or ignored file, no commit that is not from the remote
/// and the same state otherwise. The files are listed first: what is saved
/// after that differs from the record.
fn record_again(dest: &Path, before: Option<OwnState>) {
    let status = [
        "status",
        "--porcelain",
        "--ignored",
        "--untracked-files=all",
        // A submodule's own config is not looked at.
        "--ignore-submodules=dirty",
    ];
    let Some(before) = before else {
        return;
    };
    // The user filled a submodule: git does not say what is changed in there.
    let nested = |line: &String| !line.starts_with("\".git") && line.contains("/.git\"");
    if list_files(dest).map_or(true, |files| files.iter().any(nested)) {
        return;
    }
    record_files(dest);
    let clean = cache_git_ok(dest, &status).is_ok_and(|files| files.is_empty());
    // A commit on a detached HEAD is in no ref, and after a step back only in
    // git's log of HEAD.
    let at_sync = commit_of(dest, "HEAD") == commit_of(dest, SYNCED_REF);
    let log = head_log(dest);
    let new = log.iter().skip(before.log);
    let mut revs: Vec<&str> = new.filter_map(|line| line.split(' ').nth(1)).collect();
    revs.extend(["--branches", "--glob=refs/stash*"]);
    let own_commits = has_local_commits(dest, &revs);
    let same =
        own_state(dest).is_some_and(|now| now.refs == before.refs && now.files == before.files);
    if !clean || !at_sync || own_commits || !same {
        std::fs::remove_file(dest.join(".git").join(FILES_RECORD)).ok();
    }
}

/// The files that are not as rivet's last sync left them, `None` if rivet
/// cannot tell.
fn foreign_changes(dest: &Path) -> Option<std::collections::BTreeSet<String>> {
    let record = std::fs::read_to_string(dest.join(".git").join(FILES_RECORD)).ok()?;
    let before = record.lines().map(String::from).collect();
    let now = list_files(dest).ok()?;
    let name = |line: &String| {
        let quoted = line.rsplit_once('"').map_or("", |(name, _)| name);
        quoted.trim_start_matches('"').to_string()
    };
    Some(now.symmetric_difference(&before).map(name).collect())
}

/// Make room at `dest`. A clone is deleted only if all its files are as rivet's
/// last sync left them. Any other one is moved, also with `--force`: a commit,
/// a stash or a file in it may exist nowhere else.
fn clear_clone(
    ext: &ExternalProject,
    cache_dir: &Path,
    dest: &Path,
) -> Result<(), crate::error::Error> {
    let io = |e: std::io::Error| crate::error::Error::Io(format!("{}: {e}", dest.display()));
    let worktrees = dest.join(".git/worktrees").exists();
    let kept = cache_dir.join(KEPT_DIR);
    crate::own_files::make_folder(cache_dir, &kept)?;
    let kept = (1..)
        .map(|n| kept.join(format!("{}-{n}", ext.prefix.replace(['/', '\\'], "-"))))
        .find(|path| path.symlink_metadata().is_err())
        .expect("a free number");
    // Moved before it is deleted: a run that is stopped halfway must not leave
    // half a clone where the next sync looks for a whole one.
    std::fs::rename(dest, &kept).map_err(io)?;
    let changes = foreign_changes(&kept);
    // Where rivet cannot link it copies, and a copy has no record.
    let copy = cfg!(not(unix)) && !kept.join(".git").exists();
    if copy || changes.as_ref().is_some_and(|files| files.is_empty()) {
        return std::fs::remove_dir_all(&kept).map_err(io);
    }
    let why = match changes {
        None => "rivet cannot tell whether it holds work of yours: an older version made it, \
                 rivet did not make it, or it changed while a sync ran"
            .to_string(),
        Some(changes) => {
            let (git, files): (Vec<_>, Vec<_>) =
                changes.into_iter().partition(|f| f.starts_with(".git/"));
            let more = files.len() > 5;
            let mut names: Vec<String> = files.into_iter().take(5).collect();
            if more {
                names.push("more files".into());
            }
            if !git.is_empty() {
                names.push("git data such as commits, branches or stashes".into());
            }
            let names = names.join(", ");
            format!("it changed after rivet's last sync: {names}")
        }
    };
    log::warn!(
        "external '{}' now comes from a path. Its clone is not deleted but moved to {}, because \
         {why}. Delete it when you no longer need it.{}",
        ext.prefix,
        kept.display(),
        if worktrees {
            " It holds the commits of its linked worktrees: run `git worktree repair` with their \
             paths there first."
        } else {
            ""
        }
    );
    Ok(())
}

/// Bring every branch and tag of the remote, whole, into `refs/rivet/remote`.
fn fetch_all(dest: &Path, url: &str) -> Result<(), crate::error::Error> {
    let mut args = vec!["fetch", "--no-tags", "--prune"];
    if is_shallow(dest) {
        args.push("--unshallow");
    }
    args.extend(["--", url]);
    args.push("+refs/heads/*:refs/rivet/remote/heads/*");
    args.push("+refs/tags/*:refs/rivet/remote/tags/*");
    cache_git_ok(dest, &args).map(drop)
}

fn is_shallow(dest: &Path) -> bool {
    cache_git_ok(dest, &["rev-parse", "--is-shallow-repository"]).is_ok_and(|s| s.trim() == "true")
}

/// The commit a revision names in the cache.
fn commit_of(dest: &Path, rev: &str) -> Option<String> {
    let rev = format!("{rev}^{{commit}}");
    cache_git_ok(dest, &["rev-parse", "--verify", "--quiet", &rev])
        .ok()
        .map(|id| id.trim().to_string())
}

/// Bring `git_ref` from the remote and return the revision to check out.
///
/// The remote is asked what the name is on every sync. The cache answered
/// before, and it knows only the branch it was cloned for, or a name as it was
/// when it was first fetched. Only a whole commit id needs no answer: it names
/// one content wherever it is found, also if a branch has that name.
fn fetch_ref(
    ext: &ExternalProject,
    url: &str,
    dest: &Path,
    git_ref: &str,
) -> Result<String, crate::error::Error> {
    let missing = || {
        crate::error::Error::Io(format!(
            "external '{}': the remote has no branch, tag or commit '{git_ref}'; the cache in {} \
             stays where it was",
            ext.prefix,
            dest.display()
        ))
    };
    // `git describe` writes an id behind `-g`.
    let id = git_ref.rsplit_once("-g").map_or(git_ref, |(_, id)| id);
    let id = Some(id).filter(|id| id.len() >= 4 && id.chars().all(|c| c.is_ascii_hexdigit()));
    // A branch of the cache may have the same name as an id.
    let cached = |id: &str| commit_of(dest, id).filter(|c| c.starts_with(&id.to_ascii_lowercase()));
    let whole = is_sha(git_ref) && git_ref.len() >= 40;
    if whole {
        if cached(git_ref).is_none() {
            // Not every server gives out a commit by its id.
            // The remote gave it, so it is not the user's own, also when none
            // of the remote's branches reaches it.
            if cache_git(dest, &["fetch", "--no-tags", "--", url, git_ref])?
                .status
                .success()
                && let Some(commit) = cached(git_ref)
            {
                let pin = format!("refs/rivet/pins/{commit}");
                cache_git_ok(dest, &["update-ref", &pin, &commit])?;
            }
        }
        if let Some(commit) = cached(git_ref) {
            return Ok(commit);
        }
    } else {
        // `main~1` or `v1^{}`
        let (name, steps) = git_ref.split_at(git_ref.find(['~', '^']).unwrap_or(git_ref.len()));
        // In the order `git clone -b` uses, then the longer spellings.
        let mut names = vec![
            format!("refs/heads/{name}"),
            format!("refs/tags/{name}"),
            format!("refs/{name}"),
            name.to_string(),
        ];
        let tracking = name.strip_prefix("refs/").unwrap_or(name);
        let tracking = tracking.strip_prefix("remotes/").unwrap_or(tracking);
        names.extend(
            tracking
                .strip_prefix("origin/")
                .map(|b| format!("refs/heads/{b}")),
        );
        // The default branch, also for `main` and `master` in a repository that
        // names it differently.
        if matches!(tracking, "main" | "master" | "origin/HEAD") {
            names.push("HEAD".into());
        }
        let mut args = vec!["ls-remote", "--", url];
        args.extend(names.iter().map(String::as_str));
        let listed = cache_git_ok(dest, &args)?;
        let has = |name: &str| listed.lines().any(|l| l.split('\t').nth(1) == Some(name));
        if let Some(name) = names.iter().find(|name| has(name)) {
            let refspec = format!("+{name}:{FETCHED_REF}");
            let target = format!("{FETCHED_REF}{steps}");
            // An older answer must not stand in for one that did not come.
            cache_git(dest, &["update-ref", "-d", FETCHED_REF])?;
            let fetch = ["fetch", "--no-tags", "--update-shallow"];
            cache_git_ok(dest, &[&fetch[..], &["--", url, &refspec]].concat())?;
            if commit_of(dest, &target).is_none() && is_shallow(dest) {
                let fetch = ["fetch", "--no-tags", "--unshallow", "--", url, &refspec];
                cache_git_ok(dest, &fetch)?;
            }
            return commit_of(dest, &target).ok_or_else(missing);
        }
        if let Some(commit) = id.and_then(cached) {
            return Ok(commit);
        }
    }
    let id = id.ok_or_else(missing)?;
    fetch_all(dest, url)?;
    cached(id).ok_or_else(missing)
}

/// Check out `git_ref` as the remote has it.
///
/// HEAD is detached there. `git checkout main` moved to the local branch, which
/// stays where the first clone left it, and sync reported success (#1147).
fn checkout_ref(
    ext: &ExternalProject,
    url: &str,
    dest: &Path,
    git_ref: &str,
    force: bool,
) -> Result<(), crate::error::Error> {
    let target = fetch_ref(ext, url, dest, git_ref)?;
    // A commit that only the cache has would be left without a name. One on a
    // branch that the user made keeps that name.
    let branch = cache_git_ok(dest, &["symbolic-ref", "--short", "-q", "HEAD"]);
    let own_branch = branch.is_ok_and(|b| b.trim() != git_ref);
    let not_target = format!("^{target}");
    let left = || !own_branch && has_local_commits(dest, &["HEAD", &not_target]);
    // They may have been pushed to a branch that the cache does not follow.
    if left() && (fetch_all(dest, url).is_err() || left()) {
        if !force {
            return Err(crate::error::Error::Io(format!(
                "external '{}' has commits in {} that are not on its remote — refusing to \
                 sync over them.\n\
                 Push them upstream then re-sync, or re-run with `--force` to leave them.",
                ext.prefix,
                dest.display()
            )));
        }
        let head = commit_of(dest, "HEAD").unwrap_or_default();
        log::warn!(
            "external '{}': --force leaves commit {head}, which is not on the remote. To get it \
             back: git -C {} branch <name> {head}",
            ext.prefix,
            dest.display()
        );
    }
    let mut args = vec!["checkout", "--quiet", "--detach"];
    if force {
        let lost = overwritten(dest, &target)?;
        if !lost.is_empty() {
            log::warn!(
                "external '{}': --force discards the changes in {}: {}",
                ext.prefix,
                dest.display(),
                lost.join(", ")
            );
        }
        args.push("--force");
    } else {
        args.push("--no-overwrite-ignore");
    }
    args.push(&target);
    cache_git_ok(dest, &args).map_err(|e| {
        crate::error::Error::Io(format!(
            "external '{}': cannot check out '{git_ref}', the cache in {} stays where it was: {e}",
            ext.prefix,
            dest.display(),
        ))
    })?;
    // `rivet lock` pins HEAD, which may be the user's own commit. Recorded as
    // rivet's checkout, it would count as one that the remote has.
    if has_local_commits(dest, &[&target]) {
        return Ok(());
    }
    cache_git_ok(dest, &["update-ref", SYNCED_REF, &target]).map(drop)
}

/// The files that `git checkout --force` to `target` throws away: changed
/// ones, and those git does not follow in a place where `target` has a file.
fn overwritten(dest: &Path, target: &str) -> Result<Vec<String>, crate::error::Error> {
    // On a branch without a commit, all files are new.
    const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    let head = commit_of(dest, "HEAD").unwrap_or_else(|| EMPTY_TREE.into());
    let names = |more: &[&str]| -> Result<Vec<String>, crate::error::Error> {
        let args = [
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=dirty",
        ];
        let out = cache_git_ok(dest, &[&args[..], more].concat())?;
        Ok(out.split('\0').map(String::from).collect())
    };
    let mut lost = names(&[&head])?;
    // What is staged may differ from the file.
    lost.extend(names(&["--cached", &head])?);
    // A file `x` is also in the way of `x/y`, which may be new or lost.
    let new = names(&["--diff-filter=A", &head, target])?;
    let in_way: Vec<String> = new
        .iter()
        .chain(&lost)
        .filter_map(|name| {
            let mut above = Path::new(name).ancestors().filter(|p| *p != Path::new(""));
            let in_way = above.find(|p| match dest.join(p).symlink_metadata() {
                Ok(meta) => *p == Path::new(name) || !meta.is_dir(),
                Err(_) => false,
            })?;
            Some(in_way.to_string_lossy().into_owned())
        })
        .collect();
    lost.extend(in_way);
    lost.retain(|name| !name.is_empty());
    lost.sort();
    lost.dedup();
    Ok(lost)
}

/// Read the current commit SHA of a git repository.
///
/// A failed `rev-parse` (not a repository, no commits) is an error. It used to
/// return the empty stdout as `Ok("")`, which `rivet lock` wrote out as a pin.
pub fn git_head_sha(repo_dir: &Path) -> Result<String, crate::error::Error> {
    let output = git_in(repo_dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .map_err(|e| crate::error::Error::Io(format!("git rev-parse: {e}")))?;
    let sha = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || sha.is_empty() {
        return Err(crate::error::Error::Io(format!(
            "git rev-parse HEAD failed in {}: {}",
            repo_dir.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(sha)
}

/// Generate a lockfile from current external state: each pin is the HEAD of
/// the checkout a plain `rivet sync` produces (see [`generate_lockfile_with`]).
pub fn generate_lockfile(
    externals: &BTreeMap<String, ExternalProject>,
    project_dir: &Path,
) -> Result<Lockfile, crate::error::Error> {
    generate_lockfile_with(externals, project_dir, false)
}

/// As [`generate_lockfile`], choosing the source the way `rivet sync` does
/// for the same `local_only` (`--local`). Each pin is the HEAD of
/// [`lock_source_dir`], so `lock` and `sync` agree (#1138).
pub fn generate_lockfile_with(
    externals: &BTreeMap<String, ExternalProject>,
    project_dir: &Path,
    local_only: bool,
) -> Result<Lockfile, crate::error::Error> {
    let cache_dir = project_dir.join(".rivet/repos");
    let mut pins = BTreeMap::new();
    for (name, ext) in externals {
        let ext_dir = lock_source_dir(ext, &cache_dir, project_dir, local_only)?;
        let commit = git_head_sha(&ext_dir)?;
        pins.insert(
            name.clone(),
            LockEntry {
                git: ext.git.clone(),
                commit,
                prefix: ext.prefix.clone(),
            },
        );
    }
    Ok(Lockfile { pins })
}

/// Write lockfile to `rivet.lock`.
pub fn write_lockfile(lock: &Lockfile, project_dir: &Path) -> Result<(), crate::error::Error> {
    let path = project_dir.join("rivet.lock");
    crate::own_files::check_inside(project_dir, Path::new("rivet.lock"))?;
    let yaml = rivet_yaml::to_string(lock)
        .map_err(|e| crate::error::Error::Schema(format!("serialize lockfile: {e}")))?;
    std::fs::write(&path, yaml)
        .map_err(|e| crate::error::Error::Io(format!("write rivet.lock: {e}")))?;
    Ok(())
}

/// Read lockfile from `rivet.lock`.
pub fn read_lockfile(project_dir: &Path) -> Result<Option<Lockfile>, crate::error::Error> {
    let path = project_dir.join("rivet.lock");
    if !path.exists() {
        return Ok(None);
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|e| crate::error::Error::Io(format!("read rivet.lock: {e}")))?;
    let lock: Lockfile = rivet_yaml::from_str(&content)
        .map_err(|e| crate::error::Error::Schema(format!("parse rivet.lock: {e}")))?;
    Ok(Some(lock))
}

/// A detected version conflict: same repo referenced at different versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionConflict {
    /// The git URL or path that conflicts.
    pub repo_identifier: String,
    /// The different refs/versions found, with their source chain.
    pub versions: Vec<ConflictEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictEntry {
    /// The prefix that declares this dependency.
    pub declared_by: String,
    /// The git ref or "local path" for path externals.
    pub version: String,
}

/// Check for version conflicts across all externals (direct + transitive).
///
/// Groups externals by their git URL. If the same URL appears with different
/// refs, reports a conflict. Direct dependencies take priority over transitive.
pub fn detect_version_conflicts(
    externals: &BTreeMap<String, ExternalProject>,
    project_name: &str,
    project_dir: &Path,
) -> Vec<VersionConflict> {
    // Build a map: git_url -> Vec<(declared_by, ref)>
    let mut by_url: BTreeMap<String, Vec<ConflictEntry>> = BTreeMap::new();

    // Add direct dependencies
    for (name, ext) in externals {
        let repo_id = ext
            .git
            .clone()
            .unwrap_or_else(|| ext.path.clone().unwrap_or_else(|| name.clone()));
        let version = ext.git_ref.clone().unwrap_or_else(|| "HEAD".into());
        by_url.entry(repo_id).or_default().push(ConflictEntry {
            declared_by: project_name.to_string(),
            version,
        });
    }

    // Add transitive dependencies (from each external's own rivet.yaml)
    let cache_dir = project_dir.join(".rivet/repos");
    for ext in externals.values() {
        let ext_dir = resolve_external_dir(ext, &cache_dir, project_dir);
        let config_path = ext_dir.join("rivet.yaml");
        if let Ok(ext_config) = crate::load_project_config(&config_path) {
            if let Some(ref ext_externals) = ext_config.externals {
                for (ext_name, ext_ext) in ext_externals {
                    let repo_id = ext_ext.git.clone().unwrap_or_else(|| {
                        ext_ext.path.clone().unwrap_or_else(|| ext_name.clone())
                    });
                    let version = ext_ext.git_ref.clone().unwrap_or_else(|| "HEAD".into());
                    by_url.entry(repo_id).or_default().push(ConflictEntry {
                        declared_by: ext.prefix.clone(),
                        version,
                    });
                }
            }
        }
    }

    // Find conflicts: same repo with different versions
    let mut conflicts = Vec::new();
    for (repo_id, entries) in &by_url {
        if entries.len() < 2 {
            continue;
        }
        // Check if versions actually differ
        let first_version = &entries[0].version;
        let has_conflict = entries.iter().any(|e| &e.version != first_version);
        if has_conflict {
            conflicts.push(VersionConflict {
                repo_identifier: repo_id.clone(),
                versions: entries.clone(),
            });
        }
    }

    conflicts
}

/// Status of a baseline tag in a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaselineStatus {
    Present { commit: String },
    Missing,
}

impl BaselineStatus {
    pub fn is_present(&self) -> bool {
        matches!(self, BaselineStatus::Present { .. })
    }
}

/// Check if a git repo has a specific baseline tag.
pub fn check_baseline_tag(
    repo_dir: &Path,
    baseline_name: &str,
) -> Result<BaselineStatus, crate::error::Error> {
    let tag = format!("baseline/{baseline_name}");
    let output = git_in(repo_dir)
        .args(["rev-parse", "--verify", &format!("refs/tags/{tag}")])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .map_err(|e| crate::error::Error::Io(format!("git rev-parse: {e}")))?;

    if output.status.success() {
        let commit = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(BaselineStatus::Present { commit })
    } else {
        Ok(BaselineStatus::Missing)
    }
}

/// List all baseline tags found in a repository.
pub fn list_baseline_tags(repo_dir: &Path) -> Result<Vec<String>, crate::error::Error> {
    let output = git_in(repo_dir)
        .args(["tag", "--list", "baseline/*"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .map_err(|e| crate::error::Error::Io(format!("git tag list: {e}")))?;

    let tags = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| l.trim_start_matches("baseline/").to_string())
        .collect();
    Ok(tags)
}

/// Result of verifying a baseline across repos.
#[derive(Debug)]
pub struct BaselineVerification {
    pub baseline_name: String,
    pub local_status: BaselineStatus,
    pub external_statuses: Vec<(String, BaselineStatus)>,
}

/// Verify a baseline across the local repo and all externals.
///
/// Checks each repo for the `baseline/<name>` tag.
/// Optionally syncs externals at their baseline tag for cross-link validation.
pub fn verify_baseline(
    baseline_name: &str,
    externals: &BTreeMap<String, ExternalProject>,
    project_dir: &Path,
) -> Result<BaselineVerification, crate::error::Error> {
    let cache_dir = project_dir.join(".rivet/repos");

    // Check local repo
    let local_status = check_baseline_tag(project_dir, baseline_name)?;

    // Check each external
    let mut external_statuses = Vec::new();
    for ext in externals.values() {
        let ext_dir = resolve_external_dir(ext, &cache_dir, project_dir);

        let status = if ext_dir.exists() {
            check_baseline_tag(&ext_dir, baseline_name)?
        } else {
            BaselineStatus::Missing
        };
        external_statuses.push((ext.prefix.clone(), status));
    }

    Ok(BaselineVerification {
        baseline_name: baseline_name.to_string(),
        local_status,
        external_statuses,
    })
}

/// Recursively copy a directory (used on non-unix platforms instead of symlinks).
#[cfg(not(unix))]
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), crate::error::Error> {
    std::fs::create_dir_all(dst)
        .map_err(|e| crate::error::Error::Io(format!("create dir: {e}")))?;
    for entry in
        std::fs::read_dir(src).map_err(|e| crate::error::Error::Io(format!("read dir: {e}")))?
    {
        let entry = entry.map_err(|e| crate::error::Error::Io(format!("read dir entry: {e}")))?;
        let ty = entry
            .file_type()
            .map_err(|e| crate::error::Error::Io(format!("file type: {e}")))?;
        let dest_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else {
            std::fs::copy(entry.path(), &dest_path)
                .map_err(|e| crate::error::Error::Io(format!("copy file: {e}")))?;
        }
    }
    Ok(())
}

/// A backlink from an external artifact to a local (or other external) artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossRepoBacklink {
    /// The external project prefix where the link originates.
    pub source_prefix: String,
    /// The artifact ID in the external project that contains the link.
    pub source_id: String,
    /// The target reference (may be local ID or another prefix:ID).
    pub target: String,
}

/// Compute backlinks: scan external artifacts' links for PREFIXED references
/// (`prefix:ID`) — the only form in which one project can name another's
/// artifact.
///
/// REQ-395 / #1015: an UNPREFIXED target in an external artifact names that
/// external's OWN artifact. It used to be matched against this project's IDs,
/// so every ID the two projects happened to share read as a cross-repo
/// backlink — ordeal reported 183, all collisions such as synth's own `TR-003`
/// counted against ordeal's `TR-003`. `local_ids` is kept for API
/// compatibility and no longer consulted: an unprefixed ID never crosses a
/// project boundary.
pub fn compute_backlinks(
    resolved: &[ResolvedExternal],
    _local_ids: &std::collections::HashSet<String>,
) -> Vec<CrossRepoBacklink> {
    let mut backlinks = Vec::new();
    for ext in resolved {
        for artifact in &ext.artifacts {
            for link in &artifact.links {
                // A prefixed reference is the one form that crosses a
                // project boundary.
                if let ArtifactRef::External { .. } = parse_artifact_ref(&link.target) {
                    backlinks.push(CrossRepoBacklink {
                        source_prefix: ext.prefix.clone(),
                        source_id: artifact.id.clone(),
                        target: link.target.clone(),
                    });
                }
            }
        }
    }
    backlinks
}

/// A detected circular dependency chain between repos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircularDependency {
    /// The chain of prefixes forming the cycle (e.g., ["a", "b", "c", "a"]).
    pub chain: Vec<String>,
}

/// Prefixes of externals whose own `rivet.yaml` could not be loaded from the
/// cache (`.rivet/repos/<prefix>`) — i.e. not yet synced, or present but
/// unparseable.
///
/// The cross-repo cycle graph ([`detect_circular_deps`]) is built by reading
/// each external's *declared* externals. Any prefix returned here is a HOLE in
/// that graph: a cycle or broken reference routed through it is invisible, so a
/// clean "no cycle detected" result cannot be trusted until `rivet sync` has
/// populated the cache. Surfacing this list lets callers warn instead of
/// silently reporting a false negative (F2: loud-fail over silent-success).
///
/// Returned prefixes are sorted for deterministic reporting.
pub fn unresolved_externals(
    externals: &BTreeMap<String, ExternalProject>,
    project_dir: &Path,
) -> Vec<String> {
    let cache_dir = project_dir.join(".rivet/repos");
    let mut missing = Vec::new();
    for ext in externals.values() {
        let ext_dir = resolve_external_dir(ext, &cache_dir, project_dir);
        let config_path = ext_dir.join("rivet.yaml");
        if crate::load_project_config(&config_path).is_err() {
            missing.push(ext.prefix.clone());
        }
    }
    missing.sort();
    missing
}

/// Detect circular dependencies in the externals graph.
///
/// Reads each external's own `rivet.yaml` to discover their declared externals,
/// then checks for cycles using DFS. Circular deps are warnings (valid in mesh
/// topology) but should be reported so users are aware.
///
/// NOTE: externals absent from the cache are silently skipped while building
/// the graph, so an empty result only means "no cycle *among synced repos*".
/// Pair this with [`unresolved_externals`] to tell the user when the graph —
/// and therefore the acyclicity guarantee — is incomplete.
pub fn detect_circular_deps(
    externals: &BTreeMap<String, ExternalProject>,
    project_name: &str,
    project_dir: &Path,
) -> Vec<CircularDependency> {
    let cache_dir = project_dir.join(".rivet/repos");
    let mut graph: BTreeMap<String, Vec<String>> = BTreeMap::new();

    // Add edges from current project
    let deps: Vec<String> = externals.keys().cloned().collect();
    graph.insert(project_name.to_string(), deps);

    // Add edges from each external's own externals
    for ext in externals.values() {
        let ext_dir = resolve_external_dir(ext, &cache_dir, project_dir);
        let config_path = ext_dir.join("rivet.yaml");
        if let Ok(ext_config) = crate::load_project_config(&config_path) {
            if let Some(ref ext_externals) = ext_config.externals {
                let ext_deps: Vec<String> = ext_externals.keys().cloned().collect();
                graph.insert(ext.prefix.clone(), ext_deps);
            }
        }
    }

    // DFS cycle detection
    let mut cycles = Vec::new();
    let mut visited = std::collections::HashSet::new();
    let mut path = Vec::new();

    fn dfs(
        node: &str,
        graph: &BTreeMap<String, Vec<String>>,
        visited: &mut std::collections::HashSet<String>,
        path: &mut Vec<String>,
        cycles: &mut Vec<CircularDependency>,
    ) {
        if let Some(pos) = path.iter().position(|n| n == node) {
            let mut chain: Vec<String> = path[pos..].to_vec();
            chain.push(node.to_string());
            cycles.push(CircularDependency { chain });
            return;
        }
        if visited.contains(node) {
            return;
        }
        path.push(node.to_string());
        if let Some(neighbors) = graph.get(node) {
            for neighbor in neighbors {
                dfs(neighbor, graph, visited, path, cycles);
            }
        }
        path.pop();
        visited.insert(node.to_string());
    }

    for node in graph.keys() {
        dfs(node, &graph, &mut visited, &mut path, &mut cycles);
    }

    cycles
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project folder and a repository `up` with one commit beside it.
    #[cfg(unix)]
    fn project_and_remote() -> (tempfile::TempDir, PathBuf, ExternalProject) {
        let dir = tempfile::tempdir().unwrap();
        let up = dir.path().join("up");
        let project = dir.path().join("project");
        std::fs::create_dir_all(&up).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(up.join("a.txt"), "one\n").unwrap();
        std::fs::write(up.join(".gitattributes"), "*.txt filter=x\n").unwrap();
        run_git(&up, &["init", "-q", "-b", "main"]);
        commit_all(&up);
        let ext = ExternalProject {
            git: Some(up.to_str().unwrap().into()),
            path: None,
            git_ref: Some("main".into()),
            prefix: "up".into(),
        };
        (dir, project, ext)
    }

    #[cfg(unix)]
    fn run_git(dir: &Path, args: &[&str]) {
        let out = git_in(dir).args(args).output().unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[cfg(unix)]
    fn commit_all(dir: &Path) {
        run_git(dir, &["add", "."]);
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
        let commit = ["-c", "commit.gpgsign=false", "commit", "-q", "-m", "c"];
        run_git(dir, &[&who[..], &commit].concat());
    }

    /// A script that leaves `ran` behind.
    #[cfg(unix)]
    fn script(path: &Path, ran: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\ntouch '{}'\ncat\n", ran.display())).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    fn sync_up(ext: &ExternalProject, project: &Path) -> Result<PathBuf, String> {
        let all = BTreeMap::from([("up".to_string(), ext.clone())]);
        sync_all(&all, project, false, false)
            .map(|done| done[0].1.clone())
            .map_err(|e| e.to_string())
    }

    /// rivet: verifies REQ-444
    #[test]
    fn git_names_a_repository_and_no_option_or_other_transport() {
        for git in [
            "https://github.com/o/r.git",
            "ssh://git@host/r",
            "git@host:o/r.git",
            "host:r",
            "file:///r",
            "/abs/r",
            "../r",
            "r",
            "C:\\r",
            "[::1]:r",
        ] {
            check_address("up", git, "main").unwrap_or_else(|e| panic!("{git}: {e}"));
        }
        for git in [
            "",
            "-r",
            "--template=x",
            "ext::sh x",
            "x::y",
            "git://h/r",
            "http://h/r",
        ] {
            assert!(check_address("up", git, "main").is_err(), "{git}");
        }
        assert!(check_address("up", "/r", "-x").is_err());
        assert!(check_address("up", "/r", "a-x").is_ok());
    }

    /// rivet: verifies REQ-444
    #[test]
    #[cfg(unix)]
    fn an_option_in_place_of_an_address_starts_nothing() {
        let (dir, project, mut ext) = project_and_remote();
        let ran = dir.path().join("ran");
        let program = dir.path().join("program:");
        script(&program, &ran);
        // One that ends at once: git would wait for the other.
        let text = format!("#!/bin/sh\ntouch '{}'\nexit 1\n", ran.display());
        std::fs::write(&program, text).unwrap();
        // Where git looks when the address is taken for an option.
        run_git(
            dir.path(),
            &["clone", "-q", "--bare", "up", "project/.rivet/repos/up"],
        );
        ext.git = Some(format!("--upload-pack={}", program.display()));
        let said = sync_up(&ext, &project).unwrap_err();
        assert!(!ran.exists(), "{said}");
        assert!(said.contains("not the address"), "{said}");
        // git itself has the same list, for an address that a config rewrites.
        let address = format!("ext::{}", program.display());
        let out = git_command()
            .args(["ls-remote", &address])
            .output()
            .unwrap();
        assert!(!out.status.success() && !ran.exists());
    }

    /// rivet: verifies REQ-444
    #[test]
    #[cfg(unix)]
    fn a_prefix_is_one_folder_in_the_project_s_own_cache() {
        let (dir, project, mut ext) = project_and_remote();
        for prefix in ["../../docs", "a/b", "..", ".kept", "-x", "", "/x", "a\\b"] {
            ext.prefix = prefix.into();
            assert!(sync_up(&ext, &project).is_err(), "{prefix}");
        }
        assert!(!project.join(".rivet/repos").exists());
        for prefix in ["up", "Up_2", "linc-mesh", "a.b"] {
            ext.prefix = prefix.into();
            sync_up(&ext, &project).unwrap();
        }
        // The cache is a link to a folder of the user's.
        let mine = dir.path().join("mine");
        let other = dir.path().join("other");
        std::fs::create_dir_all(other.join(".rivet")).unwrap();
        std::fs::rename(project.join(".rivet/repos"), &mine).unwrap();
        std::os::unix::fs::symlink(&mine, other.join(".rivet/repos")).unwrap();
        ext.prefix = "up".into();
        let said = sync_up(&ext, &other).unwrap_err();
        assert!(said.contains("is a link"), "{said}");
    }

    /// rivet: verifies REQ-444
    #[test]
    #[cfg(unix)]
    fn a_clone_with_a_config_of_its_own_is_not_used() {
        let (dir, project, ext) = project_and_remote();
        let clone = sync_up(&ext, &project).unwrap();
        let ran = dir.path().join("ran");
        let program = dir.path().join("program");
        script(&program, &ran);
        let config = clone.join(".git/config");
        let plain = std::fs::read_to_string(&config).unwrap();
        // The next sync has something to check out and files to compare.
        std::fs::write(dir.path().join("up/a.txt"), "two\n").unwrap();
        commit_all(&dir.path().join("up"));
        let p = program.display();
        for more in [
            format!("[filter \"x\"]\n\tclean = {p}\n\tsmudge = {p}\n"),
            format!("[core]\n\tsshCommand = {p}\n"),
            format!("[core]\n\tfsmonitor = {p}\n"),
            format!("[remote \"origin\"]\n\tuploadpack = {p}\n"),
            format!("[credential]\n\thelper = {p}\n"),
            "[include]\n\tpath = other\n".to_string(),
            "[extensions]\n\tworktreeConfig = true\n".to_string(),
            format!("[core]\n\talternateRefsCommand = {p}\n"),
            "[broken\n".to_string(),
            // `fetch <address>` would go to another repository.
            format!(
                "[remote \"{}\"]\n\turl = {p}\n",
                ext.git.as_deref().unwrap()
            ),
        ] {
            std::fs::write(&config, format!("{plain}{more}")).unwrap();
            std::fs::write(clone.join("a.txt"), "one\n").unwrap();
            let said = sync_up(&ext, &project).unwrap_err();
            assert!(said.contains("config"), "{more}: {said}");
            assert!(!ran.exists(), "{more}");
        }
        // What the user sets to work there is fine, and a hook does not run.
        // Settings beside the config are not read, and borrowing objects from
        // another repository starts nothing there.
        let up = dir.path().join("up/.git");
        let hostile = format!("[core]\n\tfsmonitor = {p}\n[filter \"x\"]\n\tsmudge = {p}\n");
        std::fs::write(clone.join(".git/config.worktree"), &hostile).unwrap();
        let info = clone.join(".git/objects/info");
        std::fs::create_dir_all(&info).unwrap();
        std::fs::write(
            info.join("alternates"),
            format!("{}\n", up.join("objects").display()),
        )
        .unwrap();
        let theirs = std::fs::read_to_string(up.join("config")).unwrap();
        std::fs::write(up.join("config"), format!("{theirs}{hostile}")).unwrap();
        let more = "[user]\n\tname = t\n[branch \"mine\"]\n\tremote = origin\n";
        std::fs::write(&config, format!("{plain}{more}")).unwrap();
        for hook in [
            "post-checkout",
            "post-index-change",
            "reference-transaction",
        ] {
            script(&clone.join(".git/hooks").join(hook), &ran);
        }
        sync_up(&ext, &project).unwrap();
        assert_eq!(
            std::fs::read_to_string(clone.join("a.txt")).unwrap(),
            "two\n"
        );
        assert!(!ran.exists());
        // Another repository's data in place of the clone's own.
        std::fs::write(clone.join(".git/commondir"), "../../up/.git\n").unwrap();
        let said = sync_up(&ext, &project).unwrap_err();
        assert!(said.contains("belongs to another"), "{said}");
        std::fs::remove_file(clone.join(".git/commondir")).unwrap();
        sync_up(&ext, &project).unwrap();
        // git would write to the place that a link leads to.
        #[cfg(unix)]
        for name in ["logs", "refs/heads/x", "FETCH_HEAD"] {
            let link = clone.join(".git").join(name);
            let aside = dir.path().join("aside");
            let there = std::fs::rename(&link, &aside).is_ok();
            std::os::unix::fs::symlink(dir.path().join("theirs"), &link).unwrap();
            let said = sync_up(&ext, &project).unwrap_err();
            assert!(said.contains("is a link"), "{name}: {said}");
            std::fs::remove_file(&link).unwrap();
            if there {
                std::fs::rename(&aside, &link).unwrap();
            }
        }
        sync_up(&ext, &project).unwrap();
        std::fs::rename(clone.join(".git"), dir.path().join("real")).unwrap();
        std::fs::write(clone.join(".git"), "gitdir: ../../../../real\n").unwrap();
        let said = sync_up(&ext, &project).unwrap_err();
        assert!(said.contains("is not a folder"), "{said}");
    }

    /// The repository that `git:` names can be one that came with the project.
    /// rivet: verifies REQ-444
    #[test]
    #[cfg(unix)]
    fn a_repository_inside_the_project_starts_nothing() {
        let (dir, project, mut ext) = project_and_remote();
        let ran = dir.path().join("ran");
        let program = dir.path().join("program");
        script(&program, &ran);
        let inside = project.join("vendor/up");
        std::fs::create_dir_all(project.join("vendor")).unwrap();
        std::fs::rename(dir.path().join("up"), &inside).unwrap();
        let p = program.display();
        let config = inside.join(".git/config");
        let plain = std::fs::read_to_string(&config).unwrap();
        let hostile = format!(
            "[uploadpack]\n\tpackObjectsHook = {p}\n[core]\n\tfsmonitor = {p}\n\t\
             alternateRefsCommand = {p}\n[remote \"origin\"]\n\tuploadpack = {p}\n\
             [filter \"x\"]\n\tclean = {p}\n\tsmudge = {p}\n"
        );
        std::fs::write(&config, format!("{plain}{hostile}")).unwrap();
        for hook in ["post-checkout", "reference-transaction"] {
            script(&inside.join(".git/hooks").join(hook), &ran);
        }
        for git in [
            inside.display().to_string(),
            format!("file://{}", inside.display()),
        ] {
            ext.git = Some(git);
            for _ in 0..2 {
                let clone = sync_up(&ext, &project).unwrap();
                assert!(clone.join("a.txt").exists() && !ran.exists());
            }
            std::fs::remove_dir_all(project.join(".rivet")).unwrap();
        }
    }

    /// A dead `path:` must fall back to the git cache when `git:` is declared
    /// (#854, REQ-331).
    ///
    /// One nonexistent path was enough to stop every external loading, so every
    /// cross-repo ref — including ones whose repos synced fine — degraded into a
    /// local "target does not exist" error. The reporter's case was a `path:`
    /// pointing at a volume that no longer existed.
    ///
    /// rivet: verifies REQ-331
    #[test]
    fn dead_path_falls_back_to_the_git_cache() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let project = tmp.path();
        let cache = project.join(".rivet/repos");
        std::fs::create_dir_all(cache.join("dead")).expect("cache dir");

        let ext = ExternalProject {
            git: Some("https://example.invalid/x.git".into()),
            path: Some("/definitely/not/here".into()),
            git_ref: None,
            prefix: "dead".into(),
        };
        let resolved = resolve_external_dir(&ext, &cache, project);
        assert_eq!(
            resolved,
            cache.join("dead"),
            "a dead path with a git url must resolve to the git cache"
        );
    }

    /// A LIVE path still wins — the fallback must not steal precedence.
    ///
    /// rivet: verifies REQ-331
    #[test]
    fn live_path_still_wins_over_the_git_cache() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let project = tmp.path();
        let cache = project.join(".rivet/repos");
        std::fs::create_dir_all(cache.join("live")).expect("cache dir");
        let real = project.join("sibling");
        std::fs::create_dir_all(&real).expect("sibling");

        let ext = ExternalProject {
            git: Some("https://example.invalid/x.git".into()),
            path: Some("sibling".into()),
            git_ref: None,
            prefix: "live".into(),
        };
        let resolved = resolve_external_dir(&ext, &cache, project);
        assert_eq!(
            resolved,
            real.canonicalize().unwrap_or(real),
            "a working path must still be preferred"
        );
    }

    /// A dead path with NO git url must stay as-is, so the error still names
    /// the path the author actually wrote rather than a cache dir they never
    /// configured.
    ///
    /// rivet: verifies REQ-331
    #[test]
    fn dead_path_without_git_is_left_alone() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let project = tmp.path();
        let cache = project.join(".rivet/repos");
        let ext = ExternalProject {
            git: None,
            path: Some("/definitely/not/here".into()),
            git_ref: None,
            prefix: "nogit".into(),
        };
        let resolved = resolve_external_dir(&ext, &cache, project);
        assert_eq!(resolved, PathBuf::from("/definitely/not/here"));
    }
    use serial_test::serial;

    // rivet: verifies REQ-020
    #[test]
    fn is_sha_detects_hex_strings() {
        // Full 40-char SHA
        assert!(is_sha("abc1234567890def1234567890abcdef12345678"));
        // Short 7-char SHA
        assert!(is_sha("abc1234"));
        // Too short (6 chars)
        assert!(!is_sha("abc123"));
        // Branch name
        assert!(!is_sha("main"));
        // Tag
        assert!(!is_sha("v1.0.0"));
        // Contains non-hex chars
        assert!(!is_sha("abc123g"));
        // 41 chars (too long)
        assert!(!is_sha("abc1234567890def1234567890abcdef123456789"));
    }

    // rivet: verifies REQ-020
    #[test]
    fn local_id_no_colon() {
        assert_eq!(
            parse_artifact_ref("REQ-001"),
            ArtifactRef::Local("REQ-001".into())
        );
    }

    // rivet: verifies REQ-020
    #[test]
    fn external_id_with_prefix() {
        assert_eq!(
            parse_artifact_ref("rivet:REQ-001"),
            ArtifactRef::External {
                prefix: "rivet".into(),
                id: "REQ-001".into(),
            }
        );
    }

    // rivet: verifies REQ-020
    #[test]
    fn local_id_with_hyphen_numbers() {
        // IDs like "H-1.2" should not be confused with prefix:id
        assert_eq!(
            parse_artifact_ref("H-1.2"),
            ArtifactRef::Local("H-1.2".into())
        );
    }

    // rivet: verifies REQ-020
    #[test]
    fn external_with_complex_id() {
        assert_eq!(
            parse_artifact_ref("meld:UCA-C-1"),
            ArtifactRef::External {
                prefix: "meld".into(),
                id: "UCA-C-1".into(),
            }
        );
    }

    // A kebab-case external prefix (a hyphen in the project slug) must
    // round-trip. Regression for the serve/document 404 where
    // `linc-mesh:A-AVTP-STREAM` was misread as a local id because the prefix
    // check rejected the hyphen. (REQ-143)
    // rivet: verifies REQ-020
    // rivet: verifies REQ-143
    #[test]
    fn external_prefix_with_hyphen() {
        assert_eq!(
            parse_artifact_ref("linc-mesh:A-AVTP-STREAM"),
            ArtifactRef::External {
                prefix: "linc-mesh".into(),
                id: "A-AVTP-STREAM".into(),
            }
        );
        // A digit in the slug is fine too (e.g. `linc2`).
        assert_eq!(
            parse_artifact_ref("linc2:REQ-1"),
            ArtifactRef::External {
                prefix: "linc2".into(),
                id: "REQ-1".into(),
            }
        );
    }

    // A prefix that does not start with a lowercase letter is NOT a project
    // slug, so the ref stays local (guards an uppercase-led id with a colon
    // from being misread as cross-repo). (REQ-143)
    // rivet: verifies REQ-020
    // rivet: verifies REQ-143
    #[test]
    fn non_slug_prefix_stays_local() {
        assert_eq!(
            parse_artifact_ref("H-1:2"),
            ArtifactRef::Local("H-1:2".into())
        );
        assert_eq!(
            parse_artifact_ref("-bad:REQ-1"),
            ArtifactRef::Local("-bad:REQ-1".into())
        );
    }

    // rivet: verifies REQ-020
    #[test]
    #[serial]
    fn sync_local_path_external() {
        let dir = tempfile::tempdir().unwrap();
        // Create a fake external project with rivet.yaml and an artifact
        let ext_dir = dir.path().join("ext-project");
        std::fs::create_dir_all(&ext_dir).unwrap();
        std::fs::write(
            ext_dir.join("rivet.yaml"),
            "project:\n  name: ext\n  version: '0.1.0'\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
        )
        .unwrap();
        let art_dir = ext_dir.join("artifacts");
        std::fs::create_dir_all(&art_dir).unwrap();
        std::fs::write(
            art_dir.join("reqs.yaml"),
            "artifacts:\n  - id: EXT-001\n    type: requirement\n    title: External req\n",
        )
        .unwrap();

        let ext = crate::model::ExternalProject {
            git: None,
            path: Some(ext_dir.to_str().unwrap().into()),
            git_ref: None,
            prefix: "ext".into(),
        };

        let cache_dir = dir.path().join(".rivet/repos");
        let result = sync_external(&ext, &cache_dir, dir.path(), false, false);
        assert!(result.is_ok());

        // For path externals, the cache should contain a symlink or copy
        let cached = cache_dir.join("ext");
        assert!(cached.exists());
    }

    // rivet: verifies REQ-020
    #[test]
    fn sync_external_requires_git_or_path() {
        let dir = tempfile::tempdir().unwrap();
        let ext = crate::model::ExternalProject {
            git: None,
            path: None,
            git_ref: None,
            prefix: "bad".into(),
        };
        let cache_dir = dir.path().join(".rivet/repos");
        let result = sync_external(&ext, &cache_dir, dir.path(), false, false);
        assert!(result.is_err());
    }

    // rivet: verifies REQ-169
    #[test]
    fn is_working_tree_dirty_detects_tracked_edits_not_untracked() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(repo)
                .output()
                .unwrap()
        };
        git(&["init", "-q"]);
        git(&["config", "user.email", "t@t"]);
        git(&["config", "user.name", "t"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "init"]);

        // Pristine checkout → clean.
        assert!(!is_working_tree_dirty(repo));
        // An untracked-only file is preserved by checkout → still clean.
        std::fs::write(repo.join("scratch.tmp"), "x").unwrap();
        assert!(!is_working_tree_dirty(repo));
        // A modification to a tracked file → dirty (sync must refuse).
        std::fs::write(repo.join("a.txt"), "two\n").unwrap();
        assert!(is_working_tree_dirty(repo));
    }

    /// #1147: the second sync of a branch fetched, checked out the old local
    /// branch and reported success.
    // rivet: verifies REQ-020
    #[test]
    fn sync_moves_a_branch_to_the_remotes_commit() {
        let dir = tempfile::tempdir().unwrap();
        let up = dir.path().join("up");
        std::fs::create_dir(&up).unwrap();
        let git = |repo: &Path, args: &[&str]| {
            let out = std::process::Command::new("git")
                .args(["-c", "user.email=t@t", "-c", "user.name=t"])
                .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
                .args(args)
                .current_dir(repo)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        let commit = |repo: &Path, text: &str| {
            std::fs::write(repo.join("a.txt"), text).unwrap();
            git(repo, &["add", "."]);
            git(repo, &["commit", "-qm", text]);
        };
        git(&up, &["init", "-q", "-b", "trunk"]);
        commit(&up, "one");
        git(&up, &["tag", "v1"]);
        let cache = dir.path().join("cache");
        let sync_in = |cache: &Path, git_ref: Option<&str>, force: bool| {
            let ext = ExternalProject {
                git: Some(format!("file://{}", up.display())),
                path: None,
                git_ref: git_ref.map(String::from),
                prefix: "up".into(),
            };
            sync_external(&ext, cache, dir.path(), false, force)
                .map(|dest| std::fs::read_to_string(dest.join("a.txt")).unwrap())
                .map_err(|e| e.to_string())
        };
        let sync = |git_ref, force| sync_in(&cache, git_ref, force);
        let no_ref = dir.path().join("no-ref");
        assert_eq!(sync(Some("trunk"), false).unwrap(), "one");
        assert_eq!(sync_in(&no_ref, None, false).unwrap(), "one");
        commit(&up, "two");
        assert_eq!(sync(Some("trunk"), false).unwrap(), "two");
        assert_eq!(sync_in(&no_ref, None, false).unwrap(), "two");
        // Another branch than the one cloned, a tag, and the default branch of
        // a repository without `main`.
        git(&up, &["checkout", "-q", "-b", "side"]);
        commit(&up, "side");
        git(&up, &["checkout", "-q", "trunk"]);
        assert_eq!(sync(Some("side"), false).unwrap(), "side");
        assert_eq!(sync(Some("v1"), false).unwrap(), "one");
        let missing = sync(Some("nope"), false).unwrap_err();
        assert!(
            missing.contains("no branch, tag or commit 'nope'"),
            "{missing}"
        );
        // A commit made in the cache is not left behind without `--force`.
        assert_eq!(sync(Some("trunk"), false).unwrap(), "two");
        commit(&cache.join("up"), "local");
        let refused = sync(Some("trunk"), false).unwrap_err();
        assert!(refused.contains("not on its remote"), "{refused}");
        assert_eq!(sync(Some("trunk"), true).unwrap(), "two");
    }

    /// A commit that rivet checked out is not the user's own, also when the
    /// remote no longer has it: `sync --locked` refused its second run.
    // rivet: verifies REQ-020
    #[test]
    fn sync_goes_on_after_the_remote_rewrote_its_branch() {
        let dir = tempfile::tempdir().unwrap();
        let up = dir.path().join("up");
        std::fs::create_dir(&up).unwrap();
        let git = |repo: &Path, args: &[&str]| {
            let out = std::process::Command::new("git")
                .args(["-c", "user.email=t@t", "-c", "user.name=t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(repo)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        git(&up, &["init", "-q", "-b", "main"]);
        std::fs::write(up.join("a.txt"), "one").unwrap();
        git(&up, &["add", "."]);
        git(&up, &["commit", "-qm", "one"]);
        let one = git(&up, &["rev-parse", "HEAD"]);
        let ext = ExternalProject {
            git: Some(format!("file://{}", up.display())),
            path: None,
            git_ref: Some("main".into()),
            prefix: "up".into(),
        };
        let sync = |cache: &str, pin: Option<&str>| {
            let cache = dir.path().join(cache);
            sync_external_pinned(&ext, &cache, dir.path(), false, false, pin)
                .map(|dest| std::fs::read_to_string(dest.join("a.txt")).unwrap())
                .map_err(|e| e.to_string())
        };
        assert_eq!(sync("pinned", Some(&one)).unwrap(), "one");
        assert_eq!(sync("branch", None).unwrap(), "one");
        std::fs::write(up.join("a.txt"), "two").unwrap();
        git(&up, &["commit", "-qa", "--amend", "-m", "two"]);
        // The remote's new commit is already fetched, as an older rivet left it.
        git(&dir.path().join("branch/up"), &["fetch", "-q", "origin"]);
        for _ in 0..3 {
            assert_eq!(sync("pinned", Some(&one)).unwrap(), "one");
        }
        assert_eq!(sync("branch", None).unwrap(), "two");
        // A commit made on top is still the user's own.
        let cache = dir.path().join("pinned/up");
        std::fs::write(cache.join("a.txt"), "mine").unwrap();
        git(&cache, &["commit", "-qam", "mine"]);
        assert!(
            sync("pinned", Some(&one))
                .unwrap_err()
                .contains("not on its remote")
        );
    }

    /// `git clone` reads a relative `git:` from the current directory.
    // rivet: verifies REQ-020
    #[test]
    fn a_relative_git_path_does_not_depend_on_the_cache() {
        let here = std::env::current_dir().unwrap();
        assert_eq!(Path::new(&remote_url("../up")), here.join("../up"));
        for url in ["https://x.org/a/b", "git@x.org:a/b", "file:///a", "/a/b"] {
            assert_eq!(remote_url(url), url);
        }
    }

    /// After `sync --local` the cache is a link to the user's working tree. A
    /// sync from `git:` replaces the link and leaves that tree alone. A cache
    /// of an older rivet follows a remote that was rewritten.
    // rivet: verifies REQ-020
    #[test]
    fn sync_leaves_the_linked_tree_alone_and_follows_a_rewritten_remote() {
        let dir = tempfile::tempdir().unwrap();
        let git = |repo: &Path, args: &[&str]| {
            let out = std::process::Command::new("git")
                .args(["-c", "user.email=t@t", "-c", "user.name=t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(repo)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        let commit = |repo: &Path, text: &str| {
            std::fs::write(repo.join("a.txt"), text).unwrap();
            git(repo, &["add", "."]);
            git(repo, &["commit", "-qm", text]);
        };
        let up = dir.path().join("up");
        std::fs::create_dir(&up).unwrap();
        git(&up, &["init", "-q", "-b", "main"]);
        commit(&up, "one");
        commit(&up, "two");
        git(dir.path(), &["clone", "-q", "up", "work"]);
        let work = dir.path().join("work");
        git(
            &work,
            &["remote", "set-url", "origin", "https://fork.invalid/x"],
        );
        let ext = ExternalProject {
            git: Some(format!("file://{}", up.display())),
            path: Some(work.display().to_string()),
            git_ref: Some("main".into()),
            prefix: "up".into(),
        };
        let cache = dir.path().join("cache");
        let sync = |local| sync_external(&ext, &cache, dir.path(), local, false);
        let dest = sync(true).unwrap();
        let before = [
            git(&work, &["status", "-sb"]),
            git(&work, &["for-each-ref"]),
        ];
        sync(false).unwrap();
        assert!(!dest.is_symlink());
        assert_eq!(
            [
                git(&work, &["status", "-sb"]),
                git(&work, &["for-each-ref"])
            ],
            before
        );
        assert_eq!(
            git(&work, &["remote", "get-url", "origin"]),
            "https://fork.invalid/x"
        );

        // As v0.44.1 left it: a full clone at an older pin, nothing recorded.
        std::fs::remove_dir_all(&dest).unwrap();
        git(&cache, &["clone", "-q", up.to_str().unwrap(), "up"]);
        git(&dest, &["checkout", "-q", "HEAD~1"]);
        git(&up, &["checkout", "-q", "--orphan", "new"]);
        commit(&up, "three");
        git(&up, &["branch", "-M", "new", "main"]);
        git(&dest, &["fetch", "-q", "origin"]);
        sync(false).unwrap();
        assert_eq!(
            std::fs::read_to_string(dest.join("a.txt")).unwrap(),
            "three"
        );
    }

    /// What the declared `git:` and `ref:` name is looked up at the remote on
    /// every sync. The cache answered, and sync reported success on an old
    /// commit.
    // rivet: verifies REQ-020
    #[test]
    fn sync_asks_the_remote_what_a_ref_is() {
        let dir = tempfile::tempdir().unwrap();
        let git = |repo: &Path, args: &[&str]| {
            let out = std::process::Command::new("git")
                .args(["-c", "user.email=t@t", "-c", "user.name=t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(repo)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        let commit = |repo: &Path, text: &str| {
            std::fs::write(repo.join("a.txt"), text).unwrap();
            git(repo, &["add", "."]);
            git(repo, &["commit", "-qm", text]);
        };
        let up = dir.path().join("up");
        let other = dir.path().join("other");
        for (repo, text) in [(&up, "one"), (&other, "other")] {
            std::fs::create_dir(repo).unwrap();
            git(repo, &["init", "-q", "-b", "trunk"]);
            commit(repo, text);
        }
        let sync_from = |repo: &Path, git_ref: &str| {
            let ext = ExternalProject {
                git: Some(format!("file://{}", repo.display())),
                path: None,
                git_ref: Some(git_ref.into()),
                prefix: "up".into(),
            };
            sync_external(&ext, &dir.path().join("cache"), dir.path(), false, false)
                .map(|dest| std::fs::read_to_string(dest.join("a.txt")).unwrap())
                .map_err(|e| e.to_string())
        };
        let sync = |git_ref: &str| sync_from(&up, git_ref);
        assert_eq!(sync("trunk").unwrap(), "one");
        // Another branch than the one the cache was cloned for, and its next
        // commit. `cafe123` could also be the start of a commit id.
        for branch in ["side", "cafe123"] {
            git(&up, &["checkout", "-qb", branch]);
            commit(&up, "two");
            assert_eq!(sync(branch).unwrap(), "two", "{branch}");
            commit(&up, "three");
            assert_eq!(sync(branch).unwrap(), "three", "{branch}");
        }
        // The first branch is gone: only a sync that names it fails.
        git(&up, &["branch", "-qD", "trunk"]);
        assert_eq!(sync("side").unwrap(), "three");
        assert!(
            sync("trunk")
                .unwrap_err()
                .contains("no branch, tag or commit")
        );
        // A tag that moved.
        git(&up, &["tag", "v1", "side~1"]);
        assert_eq!(sync("v1").unwrap(), "two");
        git(&up, &["tag", "-f", "v1", "side"]);
        assert_eq!(sync("v1").unwrap(), "three");
        // A commit, whole and shortened, also one that no ref starts at.
        let id = git(&up, &["rev-parse", "side~1"]);
        assert_eq!(sync(&id).unwrap(), "two");
        assert_eq!(sync(&id[..9]).unwrap(), "two");
        // Longer spellings follow the remote as well.
        for name in ["refs/heads/long", "heads/long", "origin/long", "long"] {
            git(&up, &["checkout", "-qB", "long", "side"]);
            assert_eq!(sync(name).unwrap(), "three", "{name}");
            commit(&up, "four");
            assert_eq!(sync(name).unwrap(), "four", "{name}");
            git(&up, &["checkout", "-q", "side"]);
            git(&up, &["branch", "-qD", "long"]);
            assert!(sync(name).is_err(), "{name}");
        }
        // A tag that is gone, and a branch whose name became a folder.
        git(&up, &["tag", "-d", "v1"]);
        assert!(sync("v1").unwrap_err().contains("no branch, tag or commit"));
        git(&up, &["branch", "rel", "side"]);
        assert_eq!(sync("rel").unwrap(), "three");
        git(&up, &["branch", "-qD", "rel"]);
        git(&up, &["branch", "rel/1", "side~1"]);
        assert_eq!(sync("rel/1").unwrap(), "two");
        // Another repository, and a tag that only the former one has.
        git(&up, &["tag", "v2", "side"]);
        assert_eq!(sync("v2").unwrap(), "three");
        assert!(sync_from(&other, "v2").is_err());
        assert_eq!(sync_from(&other, "trunk").unwrap(), "other");
        // `main` stands for a default branch of another name.
        for name in ["main", "HEAD", "origin/HEAD"] {
            assert_eq!(sync("side").unwrap(), "three");
            assert_eq!(sync_from(&other, name).unwrap(), "other", "{name}");
        }

        // A whole commit id is that commit, whatever the remote calls so. Steps
        // from a name, and what `git describe` prints.
        let pin = git(&up, &["rev-parse", "side~1"]);
        git(&up, &["branch", &pin, "side"]);
        assert_eq!(sync(&pin).unwrap(), "two");
        assert_eq!(sync("side~1").unwrap(), "two");
        assert_eq!(sync("side^{}").unwrap(), "three");
        assert_eq!(sync(&format!("v0-1-g{}", &pin[..9])).unwrap(), "two");

        // A commit made in the cache stops the sync until the remote has it.
        let cache = dir.path().join("cache/up");
        assert_eq!(sync("side").unwrap(), "three");
        commit(&cache, "pushed");
        assert!(sync("side").unwrap_err().contains("not on its remote"));
        git(
            &cache,
            &["push", "-q", up.to_str().unwrap(), "HEAD:refs/heads/new"],
        );
        assert_eq!(sync("side").unwrap(), "three");
        assert_eq!(sync("new").unwrap(), "pushed");
        // On a branch that the user made it keeps its name.
        git(&cache, &["checkout", "-qb", "work"]);
        commit(&cache, "kept");
        assert_eq!(sync("side").unwrap(), "three");
        assert_eq!(git(&cache, &["log", "-1", "--format=%s", "work"]), "kept");
        // The same commit would be lost with the clone.
        let by_path = |path: &Path, force| {
            let ext = ExternalProject {
                git: None,
                path: Some(path.display().to_string()),
                git_ref: None,
                prefix: "up".into(),
            };
            sync_external(&ext, &dir.path().join("cache"), dir.path(), false, force)
        };
        let itself = by_path(&cache, true).unwrap_err().to_string();
        assert!(itself.contains("sync itself made"), "{itself}");
        assert_eq!(git(&cache, &["log", "-1", "--format=%s", "work"]), "kept");
        by_path(&other, false).unwrap();
        assert!(cache.is_symlink());
        let kept = dir.path().join("cache/.kept/up-1");
        assert_eq!(git(&kept, &["log", "-1", "--format=%s", "work"]), "kept");
        // The link stays if the clone that should replace it fails.
        assert!(sync_from(&dir.path().join("gone"), "side").is_err());
        assert!(cache.is_symlink());
        assert_eq!(sync("side").unwrap(), "three");

        // Commits that only the cache has stay, however they came to HEAD.
        let cache = dir.path().join("cache/up");
        let mine = dir.path().join("mine");
        git(
            dir.path(),
            &["clone", "-q", cache.to_str().unwrap(), "mine"],
        );
        commit(&mine, "mine");
        git(&cache, &["fetch", "-q", mine.to_str().unwrap(), "HEAD"]);
        git(&cache, &["checkout", "-q", "FETCH_HEAD"]);
        assert!(
            sync_from(&other, "trunk")
                .unwrap_err()
                .contains("not on its remote")
        );
        assert_eq!(
            std::fs::read_to_string(cache.join("a.txt")).unwrap(),
            "mine"
        );
    }

    // rivet: verifies REQ-020
    #[test]
    fn ensure_gitignore_adds_entry() {
        let dir = tempfile::tempdir().unwrap();
        // First call should add the entry
        let added = ensure_gitignore(dir.path()).unwrap();
        assert!(added);

        // Second call should detect it already exists
        let added_again = ensure_gitignore(dir.path()).unwrap();
        assert!(!added_again);

        // Verify contents: ignore the narrow cache, NOT the whole .rivet/ dir
        // (rivet tracks files like .rivet/agent-context.md). #433.
        let content = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert!(content.contains(".rivet/repos/"));
        assert!(
            !content
                .lines()
                .any(|l| l.trim() == ".rivet/" || l.trim() == ".rivet"),
            "must not blanket-ignore the whole .rivet/ directory"
        );
    }

    // rivet: verifies REQ-173
    #[test]
    fn ensure_gitignore_respects_existing_cache_ignore() {
        // A pre-existing narrow `.rivet/repos/` entry is treated as present —
        // no duplicate, and no broad `.rivet/` is appended on top.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), "target/\n.rivet/repos/\n").unwrap();
        let added = ensure_gitignore(dir.path()).unwrap();
        assert!(!added, "existing .rivet/repos/ should count as present");
        let content = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert_eq!(content, "target/\n.rivet/repos/\n", "unchanged");
    }

    // rivet: verifies REQ-020
    #[test]
    #[serial]
    fn sync_all_multiple_externals() {
        let dir = tempfile::tempdir().unwrap();

        // Create two external projects
        for name in &["alpha", "beta"] {
            let ext_dir = dir.path().join(name);
            std::fs::create_dir_all(&ext_dir).unwrap();
            std::fs::write(
                ext_dir.join("rivet.yaml"),
                format!(
                    "project:\n  name: {name}\n  version: '0.1.0'\n  schemas: [common]\nsources: []\n"
                ),
            )
            .unwrap();
        }

        let mut externals = std::collections::BTreeMap::new();
        externals.insert(
            "alpha".into(),
            crate::model::ExternalProject {
                git: None,
                path: Some(dir.path().join("alpha").to_str().unwrap().into()),
                git_ref: None,
                prefix: "alpha".into(),
            },
        );
        externals.insert(
            "beta".into(),
            crate::model::ExternalProject {
                git: None,
                path: Some(dir.path().join("beta").to_str().unwrap().into()),
                git_ref: None,
                prefix: "beta".into(),
            },
        );

        let results = sync_all(&externals, dir.path(), false, false).unwrap();
        assert_eq!(results.len(), 2);
        assert!(dir.path().join(".rivet/repos/alpha").exists());
        assert!(dir.path().join(".rivet/repos/beta").exists());
    }

    // rivet: verifies REQ-020
    #[test]
    fn validate_cross_repo_links() {
        use std::collections::{BTreeMap, HashSet};

        // Local artifacts
        let local_ids: HashSet<String> = ["REQ-001", "FEAT-001"]
            .iter()
            .map(|s| s.to_string())
            .collect();

        // External artifacts keyed by prefix
        let mut external_ids: BTreeMap<String, HashSet<String>> = BTreeMap::new();
        external_ids.insert(
            "meld".into(),
            ["UCA-C-1", "H-1"].iter().map(|s| s.to_string()).collect(),
        );

        // Valid references
        let refs = vec!["REQ-001", "meld:UCA-C-1", "meld:H-1", "FEAT-001"];
        let broken = validate_refs(&refs, &local_ids, &external_ids);
        assert!(broken.is_empty());

        // Broken references
        let refs2 = vec!["meld:NOPE-999", "unknown:REQ-001", "MISSING-001"];
        let broken2 = validate_refs(&refs2, &local_ids, &external_ids);
        assert_eq!(broken2.len(), 3);

        // Verify specific reasons
        assert_eq!(
            broken2[0].reason,
            BrokenRefReason::NotFoundInExternal {
                prefix: "meld".into(),
                id: "NOPE-999".into(),
            }
        );
        assert_eq!(
            broken2[1].reason,
            BrokenRefReason::UnknownPrefix("unknown".into())
        );
        assert_eq!(
            broken2[2].reason,
            BrokenRefReason::NotFoundLocally("MISSING-001".into())
        );
    }

    // rivet: verifies REQ-020
    #[test]
    fn lockfile_roundtrip() {
        let mut pins = BTreeMap::new();
        pins.insert(
            "rivet".into(),
            LockEntry {
                git: Some("https://github.com/pulseengine/rivet".into()),
                commit: "abc123def456".into(),
                prefix: "rivet".into(),
            },
        );
        pins.insert(
            "meld".into(),
            LockEntry {
                git: None,
                commit: "789abc012def".into(),
                prefix: "meld".into(),
            },
        );

        let lock = Lockfile { pins };
        let yaml = rivet_yaml::to_string(&lock).unwrap();
        let parsed: Lockfile = rivet_yaml::from_str(&yaml).unwrap();
        assert_eq!(parsed.pins.len(), 2);
        assert_eq!(parsed.pins["rivet"].commit, "abc123def456");
        assert!(parsed.pins["rivet"].git.is_some());
        assert!(parsed.pins["meld"].git.is_none());
    }

    // rivet: verifies REQ-020
    #[test]
    fn lockfile_write_and_read() {
        let dir = tempfile::tempdir().unwrap();
        let mut pins = BTreeMap::new();
        pins.insert(
            "ext".into(),
            LockEntry {
                git: Some("https://example.com/ext.git".into()),
                commit: "deadbeef".into(),
                prefix: "ext".into(),
            },
        );
        let lock = Lockfile { pins };
        write_lockfile(&lock, dir.path()).unwrap();

        let read_back = read_lockfile(dir.path()).unwrap();
        assert!(read_back.is_some());
        let read_back = read_back.unwrap();
        assert_eq!(read_back.pins.len(), 1);
        assert_eq!(read_back.pins["ext"].commit, "deadbeef");
    }

    // rivet: verifies REQ-020
    #[test]
    fn read_lockfile_missing() {
        let dir = tempfile::tempdir().unwrap();
        let result = read_lockfile(dir.path()).unwrap();
        assert!(result.is_none());
    }

    // rivet: verifies REQ-020
    #[test]
    #[serial]
    fn load_external_artifacts() {
        let dir = tempfile::tempdir().unwrap();
        let ext_dir = dir.path().join("ext");
        std::fs::create_dir_all(ext_dir.join("artifacts")).unwrap();
        std::fs::write(
            ext_dir.join("rivet.yaml"),
            "project:\n  name: ext\n  version: '0.1.0'\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
        ).unwrap();
        std::fs::write(
            ext_dir.join("artifacts/reqs.yaml"),
            "artifacts:\n  - id: EXT-001\n    type: requirement\n    title: External req\n  - id: EXT-002\n    type: feature\n    title: External feat\n",
        ).unwrap();

        let (artifacts, schema) = load_external_project(&ext_dir).unwrap();
        assert_eq!(artifacts.len(), 2);
        assert!(artifacts.iter().any(|a| a.id == "EXT-001"));
        assert!(artifacts.iter().any(|a| a.id == "EXT-002"));
        // External declares schemas: [common, dev]; both are embedded so
        // load_external_project must surface a Schema (issue #245).
        let schema = schema.expect("external declared schemas; loader should surface them");
        assert!(
            schema.artifact_type("requirement").is_some(),
            "common.yaml's 'requirement' should be in the external schema"
        );
        assert!(
            schema.artifact_type("feature").is_some(),
            "common.yaml's 'feature' should be in the external schema"
        );
    }

    // rivet: verifies REQ-020
    // rivet: verifies REQ-395
    /// #1015: an external's UNPREFIXED link target is that external's own
    /// artifact, even when this project happens to have an artifact with the
    /// same ID. Only a prefixed reference crosses a project boundary.
    #[test]
    fn compute_backlinks_ignores_unprefixed_id_collisions() {
        use crate::model::{Artifact, Link};

        let mut local_ids = std::collections::HashSet::new();
        local_ids.insert("REQ-001".to_string());
        local_ids.insert("FEAT-001".to_string());

        let ext_artifact = Artifact {
            id: "EXT-UCA-1".to_string(),
            artifact_type: "uca".to_string(),
            title: "External UCA".to_string(),
            description: None,
            status: None,
            release: None,
            tags: vec![],
            links: vec![
                Link {
                    // meld's OWN REQ-001; we also have a REQ-001 (#1015).
                    link_type: "traces-to".to_string(),
                    target: "REQ-001".to_string(),
                    external: None,
                },
                Link {
                    // A prefixed reference — the one form that crosses repos.
                    link_type: "traces-to".to_string(),
                    target: "rivet:FEAT-001".to_string(),
                    external: None,
                },
                Link {
                    link_type: "mitigates".to_string(),
                    target: "EXT-OTHER".to_string(), // links to something in their own project,
                    external: None,
                },
            ],
            fields: std::collections::BTreeMap::new(),
            fields_per_variant: Default::default(),
            provenance: None,
            source_file: None,
        };

        let resolved = vec![ResolvedExternal {
            prefix: "meld".to_string(),
            project_dir: std::path::PathBuf::from("/tmp/meld"),
            artifacts: vec![ext_artifact],
            schema: None,
        }];

        let backlinks = compute_backlinks(&resolved, &local_ids);
        assert_eq!(
            backlinks,
            vec![CrossRepoBacklink {
                source_prefix: "meld".to_string(),
                source_id: "EXT-UCA-1".to_string(),
                target: "rivet:FEAT-001".to_string(),
            }],
            "REQ-001 collides with a local ID but names meld's own artifact"
        );
    }

    // rivet: verifies REQ-020
    #[test]
    fn compute_backlinks_finds_cross_external_refs() {
        use crate::model::{Artifact, Link};

        let local_ids = std::collections::HashSet::new(); // empty — no local matches

        let ext_artifact = Artifact {
            id: "EXT-UCA-1".to_string(),
            artifact_type: "uca".to_string(),
            title: "External UCA".to_string(),
            description: None,
            status: None,
            release: None,
            tags: vec![],
            links: vec![Link {
                link_type: "traces-to".to_string(),
                target: "other:REQ-001".to_string(), // cross-external ref,
                external: None,
            }],
            fields: std::collections::BTreeMap::new(),
            fields_per_variant: Default::default(),
            provenance: None,
            source_file: None,
        };

        let resolved = vec![ResolvedExternal {
            prefix: "meld".to_string(),
            project_dir: std::path::PathBuf::from("/tmp/meld"),
            artifacts: vec![ext_artifact],
            schema: None,
        }];

        let backlinks = compute_backlinks(&resolved, &local_ids);
        assert_eq!(backlinks.len(), 1);
        assert_eq!(backlinks[0].source_prefix, "meld");
        assert_eq!(backlinks[0].target, "other:REQ-001");
    }

    // rivet: verifies REQ-020
    #[test]
    fn compute_backlinks_empty_when_no_matches() {
        use crate::model::Artifact;

        let mut local_ids = std::collections::HashSet::new();
        local_ids.insert("REQ-001".to_string());

        let ext_artifact = Artifact {
            id: "EXT-001".to_string(),
            artifact_type: "requirement".to_string(),
            title: "External req".to_string(),
            description: None,
            status: None,
            release: None,
            tags: vec![],
            links: vec![], // no links at all
            fields: std::collections::BTreeMap::new(),
            fields_per_variant: Default::default(),
            provenance: None,
            source_file: None,
        };

        let resolved = vec![ResolvedExternal {
            prefix: "meld".to_string(),
            project_dir: std::path::PathBuf::from("/tmp/meld"),
            artifacts: vec![ext_artifact],
            schema: None,
        }];

        let backlinks = compute_backlinks(&resolved, &local_ids);
        assert!(backlinks.is_empty());
    }

    // rivet: verifies REQ-020
    #[test]
    fn detect_circular_deps_finds_cycle() {
        // Test with actual temp dirs containing rivet.yaml files that reference each other
        let dir = tempfile::tempdir().unwrap();

        // Create project A (current project) that depends on B
        // Create project B that depends on A (cycle: A -> B -> A)
        let b_dir = dir.path().join("b");
        std::fs::create_dir_all(&b_dir).unwrap();
        std::fs::write(
            b_dir.join("rivet.yaml"),
            "project:\n  name: b\n  version: '0.1.0'\n  schemas: [common]\nsources: []\nexternals:\n  a:\n    path: ../\n    prefix: a\n",
        )
        .unwrap();

        let mut externals = BTreeMap::new();
        externals.insert(
            "b".into(),
            crate::model::ExternalProject {
                git: None,
                path: Some(b_dir.to_str().unwrap().into()),
                git_ref: None,
                prefix: "b".into(),
            },
        );

        let cycles = detect_circular_deps(&externals, "a", dir.path());
        assert!(!cycles.is_empty(), "should detect A->B->A cycle");
        // The cycle should contain both "a" and "b"
        let chain = &cycles[0].chain;
        assert!(chain.contains(&"a".to_string()));
        assert!(chain.contains(&"b".to_string()));
        assert_eq!(
            chain.first(),
            chain.last(),
            "cycle must start and end with same node"
        );
    }

    // rivet: verifies REQ-020
    #[test]
    fn detect_circular_deps_no_cycle() {
        // Project A depends on B, B has no externals => no cycle
        let dir = tempfile::tempdir().unwrap();

        let b_dir = dir.path().join("b");
        std::fs::create_dir_all(&b_dir).unwrap();
        std::fs::write(
            b_dir.join("rivet.yaml"),
            "project:\n  name: b\n  version: '0.1.0'\n  schemas: [common]\nsources: []\n",
        )
        .unwrap();

        let mut externals = BTreeMap::new();
        externals.insert(
            "b".into(),
            crate::model::ExternalProject {
                git: None,
                path: Some(b_dir.to_str().unwrap().into()),
                git_ref: None,
                prefix: "b".into(),
            },
        );

        let cycles = detect_circular_deps(&externals, "a", dir.path());
        assert!(cycles.is_empty(), "no cycle expected");
    }

    // rivet: verifies REQ-170
    #[test]
    fn unresolved_externals_lists_only_unsynced_repos() {
        let dir = tempfile::tempdir().unwrap();
        // A "synced" path external: target dir exists with a loadable rivet.yaml.
        let synced = dir.path().join("synced-src");
        std::fs::create_dir_all(&synced).unwrap();
        std::fs::write(
            synced.join("rivet.yaml"),
            "project:\n  name: synced\n  version: '0.1.0'\n  schemas: [common]\nsources: []\n",
        )
        .unwrap();

        let mut externals = BTreeMap::new();
        externals.insert(
            "synced".into(),
            crate::model::ExternalProject {
                git: None,
                path: Some(synced.to_str().unwrap().into()),
                git_ref: None,
                prefix: "synced".into(),
            },
        );
        // A git external that was never synced => no .rivet/repos/notsynced.
        externals.insert(
            "notsynced".into(),
            crate::model::ExternalProject {
                git: Some("https://example.invalid/x.git".into()),
                path: None,
                git_ref: Some("main".into()),
                prefix: "notsynced".into(),
            },
        );

        let missing = unresolved_externals(&externals, dir.path());
        assert_eq!(
            missing,
            vec!["notsynced".to_string()],
            "only the un-synced git external is a graph hole; the synced path one is not"
        );
    }

    // rivet: verifies REQ-020
    #[test]
    fn circular_dependency_struct() {
        let cycle = CircularDependency {
            chain: vec!["a".into(), "b".into(), "c".into(), "a".into()],
        };
        assert_eq!(cycle.chain.len(), 4);
        assert_eq!(cycle.chain.first(), cycle.chain.last());
    }

    // rivet: verifies REQ-020
    #[test]
    fn detect_version_conflict_same_url_different_ref() {
        let dir = tempfile::tempdir().unwrap();

        // Create an external project that also depends on "shared" at a different ref
        let ext_dir = dir.path().join("ext-a");
        std::fs::create_dir_all(&ext_dir).unwrap();
        std::fs::write(
            ext_dir.join("rivet.yaml"),
            r#"project:
  name: ext-a
  version: "0.1.0"
  schemas: [common]
sources: []
externals:
  shared:
    git: https://github.com/org/shared
    ref: v2.0
    prefix: shared
"#,
        )
        .unwrap();

        // Direct externals: shared@v1.0 and ext-a (which depends on shared@v2.0)
        let mut externals = BTreeMap::new();
        externals.insert(
            "shared".into(),
            crate::model::ExternalProject {
                git: Some("https://github.com/org/shared".into()),
                path: None,
                git_ref: Some("v1.0".into()),
                prefix: "shared".into(),
            },
        );
        externals.insert(
            "ext-a".into(),
            crate::model::ExternalProject {
                git: None,
                path: Some(ext_dir.to_str().unwrap().into()),
                git_ref: None,
                prefix: "ext-a".into(),
            },
        );

        let conflicts = detect_version_conflicts(&externals, "myproject", dir.path());
        assert_eq!(conflicts.len(), 1);
        assert_eq!(
            conflicts[0].repo_identifier,
            "https://github.com/org/shared"
        );
        assert_eq!(conflicts[0].versions.len(), 2);
    }

    // rivet: verifies REQ-021
    #[test]
    fn baseline_status_is_present() {
        let present = BaselineStatus::Present {
            commit: "abc123".into(),
        };
        let missing = BaselineStatus::Missing;
        assert!(present.is_present());
        assert!(!missing.is_present());
    }

    // rivet: verifies REQ-021
    #[test]
    #[serial]
    fn check_baseline_tag_in_git_repo() {
        let dir = tempfile::tempdir().unwrap();

        // Helper: run git in the temp repo, clearing GIT_DIR / GIT_WORK_TREE
        // so the command targets the freshly-init'd repo rather than an
        // enclosing worktree that may share tags.
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_COMMON_DIR")
                .output()
                .unwrap()
        };

        // Init a git repo with a baseline tag
        git(&["init"]);
        git(&["config", "user.email", "test@test.com"]);
        git(&["config", "user.name", "Test"]);
        git(&["config", "tag.forceSignAnnotated", "false"]);
        git(&["config", "tag.gpgSign", "false"]);
        git(&["config", "commit.gpgSign", "false"]);
        std::fs::write(dir.path().join("file.txt"), "hello").unwrap();
        git(&["add", "."]);
        git(&["commit", "-m", "init"]);
        git(&["tag", "baseline/v1.0"]);

        let status = check_baseline_tag(dir.path(), "v1.0").unwrap();
        assert!(status.is_present());

        let missing = check_baseline_tag(dir.path(), "v2.0").unwrap();
        assert!(!missing.is_present());
    }

    // rivet: verifies REQ-021
    #[test]
    #[serial]
    fn list_baseline_tags_finds_tags() {
        let dir = tempfile::tempdir().unwrap();

        // Helper: run git in the temp repo, clearing inherited env vars.
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_COMMON_DIR")
                .output()
                .unwrap()
        };

        git(&["init"]);
        git(&["config", "user.email", "test@test.com"]);
        git(&["config", "user.name", "Test"]);
        git(&["config", "tag.forceSignAnnotated", "false"]);
        git(&["config", "tag.gpgSign", "false"]);
        git(&["config", "commit.gpgSign", "false"]);
        std::fs::write(dir.path().join("file.txt"), "hello").unwrap();
        git(&["add", "."]);
        git(&["commit", "-m", "init"]);
        git(&["tag", "baseline/v1.0"]);
        git(&["tag", "baseline/v2.0"]);

        let tags = list_baseline_tags(dir.path()).unwrap();
        assert!(tags.contains(&"v1.0".to_string()));
        assert!(tags.contains(&"v2.0".to_string()));
    }

    // rivet: verifies REQ-020
    #[test]
    fn no_conflict_when_same_version() {
        let dir = tempfile::tempdir().unwrap();

        let ext_dir = dir.path().join("ext-a");
        std::fs::create_dir_all(&ext_dir).unwrap();
        std::fs::write(
            ext_dir.join("rivet.yaml"),
            r#"project:
  name: ext-a
  version: "0.1.0"
  schemas: [common]
sources: []
externals:
  shared:
    git: https://github.com/org/shared
    ref: v1.0
    prefix: shared
"#,
        )
        .unwrap();

        let mut externals = BTreeMap::new();
        externals.insert(
            "shared".into(),
            crate::model::ExternalProject {
                git: Some("https://github.com/org/shared".into()),
                path: None,
                git_ref: Some("v1.0".into()),
                prefix: "shared".into(),
            },
        );
        externals.insert(
            "ext-a".into(),
            crate::model::ExternalProject {
                git: None,
                path: Some(ext_dir.to_str().unwrap().into()),
                git_ref: None,
                prefix: "ext-a".into(),
            },
        );

        let conflicts = detect_version_conflicts(&externals, "myproject", dir.path());
        assert!(conflicts.is_empty());
    }

    /// Verify that `sync_external` disables git hooks to prevent code
    /// execution from malicious repositories.  We check the source code
    /// to ensure the `core.hooksPath=/dev/null` config flag is present
    /// for all git commands inside the function.
    // rivet: verifies REQ-020
    #[test]
    fn git_clone_disables_hooks() {
        let source = include_str!("externals.rs");

        // The git commands live in `sync_external_pinned`; `sync_external` is a
        // thin delegate to it (REQ-311 added the pinned variant so a `--locked`
        // sync can check out an exact commit). Scan the function that actually
        // runs git — and assert the delegation below, so the hooks property
        // cannot be bypassed by calling the public wrapper.
        assert!(
            source.contains(
                "sync_external_pinned(ext, cache_dir, project_dir, local_only, force, None)"
            ),
            "sync_external must delegate to sync_external_pinned, or this check \
             is scanning a function that no longer runs git"
        );
        let fn_start = source
            .find("fn sync_external_pinned(")
            .expect("sync_external_pinned function must exist");
        let fn_body = &source[fn_start..];
        // Approximate end: next top-level `pub fn` or `fn ` at column 0
        let fn_end = fn_body[1..]
            .find("\npub fn ")
            .or_else(|| fn_body[1..].find("\nfn "))
            .unwrap_or(fn_body.len());
        let fn_body = &fn_body[..fn_end];

        // Count git Command invocations (excluding test code)
        let git_commands: Vec<_> = fn_body.match_indices("git_command()").collect();

        assert!(
            !git_commands.is_empty(),
            "sync_external_pinned must contain git Command invocations"
        );

        // The no_hooks config must be defined and used
        assert!(
            fn_body.contains("core.hooksPath=/dev/null"),
            "sync_external_pinned must disable git hooks via core.hooksPath=/dev/null"
        );

        assert!(
            fn_body.contains("no_hooks"),
            "sync_external must use the no_hooks config for all git commands"
        );
    }

    /// REQ-311: `sync_all_locked` must REFUSE when it cannot honour the lock,
    /// rather than falling back to the branch head — that fallback is exactly
    /// what made a committed lock decorative.
    ///
    /// Exercised directly rather than through a spawned `rivet sync --locked`:
    /// a subprocess test proves the behaviour end to end but leaves the
    /// function unattributed by llvm-cov, and codecov/patch flagged it. A unit
    /// test is both the better test (no git, no process) and the honest way to
    /// answer the coverage signal.
    ///
    /// rivet: verifies REQ-311
    #[test]
    fn sync_all_locked_refuses_an_external_with_no_pin() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let mut externals = BTreeMap::new();
        externals.insert(
            "up".to_string(),
            ExternalProject {
                git: Some("https://example.invalid/x.git".into()),
                git_ref: Some("main".into()),
                path: None,
                prefix: "up".into(),
            },
        );

        // The lock is NOT empty — it pins a DIFFERENT external. That matters:
        // with an empty lock, a buggy "grab any pin" fallback is
        // indistinguishable from a correct refusal, so the test would pass
        // against both. A decoy pin makes the wrong behaviour observable.
        let mut pins = BTreeMap::new();
        pins.insert(
            "somethingelse".to_string(),
            LockEntry {
                git: Some("https://example.invalid/other.git".into()),
                commit: "0000000000000000000000000000000000000000".into(),
                prefix: "somethingelse".into(),
            },
        );
        let lock = Lockfile { pins };
        let err = sync_all_locked(&externals, tmp.path(), &lock, false)
            .expect_err("must refuse rather than float to the branch head");
        let msg = err.to_string();
        assert!(
            msg.contains("has no pin"),
            "the error must name the missing pin, not fail obscurely: {msg}"
        );
        assert!(msg.contains("up"), "and it must name WHICH external: {msg}");
        // It must not have attempted a network fetch to reach that conclusion.
        assert!(
            !tmp.path().join(".rivet/repos/up/.git").exists(),
            "refusal must happen before any clone"
        );
    }

    /// An empty externals map with an empty lock is a no-op success, not an
    /// error — `--locked` in a project with no externals has nothing to pin and
    /// must not fail the run.
    ///
    /// rivet: verifies REQ-311
    #[test]
    fn sync_all_locked_with_no_externals_is_a_no_op() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let externals: BTreeMap<String, ExternalProject> = BTreeMap::new();
        let lock = Lockfile {
            pins: BTreeMap::new(),
        };
        let got = sync_all_locked(&externals, tmp.path(), &lock, false)
            .expect("no externals means nothing to pin");
        assert!(got.is_empty());
    }

    /// Run git in `dir` with a fixed identity, unsigned, and the enclosing
    /// worktree's GIT_* variables cleared so it targets `dir` itself.
    fn lock_git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args([
                "-c",
                "user.email=t@t",
                "-c",
                "user.name=t",
                "-c",
                "commit.gpgSign=false",
            ])
            .args(args)
            .current_dir(dir)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_COMMON_DIR")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// The #1138 layout: an upstream repo at commit A, `.rivet/repos/loom`
    /// cloned from it (what `rivet sync` makes), and a `path:` checkout that
    /// moved on to an unpushed commit B on a local branch.
    /// Returns (project dir guard, external, A, B).
    fn diverged_git_and_path() -> (tempfile::TempDir, ExternalProject, String, String) {
        let root = tempfile::tempdir().unwrap();
        let upstream = root.path().join("upstream");
        std::fs::create_dir_all(&upstream).unwrap();
        lock_git(&upstream, &["init", "-q", "-b", "main"]);
        std::fs::write(upstream.join("a.txt"), "a").unwrap();
        lock_git(&upstream, &["add", "."]);
        lock_git(&upstream, &["commit", "-qm", "A"]);
        let a = lock_git(&upstream, &["rev-parse", "HEAD"]);

        let project = root.path().join("project");
        let cache = project.join(".rivet/repos");
        std::fs::create_dir_all(&cache).unwrap();
        lock_git(&cache, &["clone", "-q", upstream.to_str().unwrap(), "loom"]);

        let local = root.path().join("loom-local");
        lock_git(
            root.path(),
            &["clone", "-q", upstream.to_str().unwrap(), "loom-local"],
        );
        lock_git(&local, &["switch", "-q", "-c", "fix/local-only"]);
        std::fs::write(local.join("b.txt"), "b").unwrap();
        lock_git(&local, &["add", "."]);
        lock_git(&local, &["commit", "-qm", "B"]);
        let b = lock_git(&local, &["rev-parse", "HEAD"]);
        assert_ne!(a, b);

        let ext = ExternalProject {
            git: Some(upstream.to_str().unwrap().to_string()),
            path: Some(local.to_str().unwrap().to_string()),
            git_ref: Some("main".into()),
            prefix: "loom".into(),
        };
        (root, ext, a, b)
    }

    // rivet: verifies REQ-410
    #[test]
    #[serial]
    fn lock_pins_the_synced_git_checkout_not_the_local_path_checkout() {
        let (root, ext, a, b) = diverged_git_and_path();
        let project = root.path().join("project");
        let externals = BTreeMap::from([("loom".to_string(), ext)]);

        let lock = generate_lockfile(&externals, &project).unwrap();
        assert_eq!(
            lock.pins["loom"].commit, a,
            "default lock must pin what sync fetched"
        );

        let local = generate_lockfile_with(&externals, &project, true).unwrap();
        assert_eq!(
            local.pins["loom"].commit, b,
            "--local pins the path: checkout"
        );
    }

    // rivet: verifies REQ-410
    #[test]
    #[serial]
    fn lock_refuses_a_git_external_that_was_never_synced() {
        let (root, ext, _, _) = diverged_git_and_path();
        let project = root.path().join("project");
        std::fs::remove_dir_all(project.join(".rivet/repos/loom")).unwrap();
        let externals = BTreeMap::from([("loom".to_string(), ext)]);

        let err = generate_lockfile(&externals, &project)
            .unwrap_err()
            .to_string();
        assert!(err.contains("no synced git checkout"), "{err}");
        assert!(err.contains("rivet sync"), "{err}");
    }

    // rivet: verifies REQ-410
    #[cfg(unix)]
    #[test]
    #[serial]
    fn lock_refuses_the_link_sync_local_leaves_behind() {
        let (root, ext, _, _) = diverged_git_and_path();
        let project = root.path().join("project");
        let cached = project.join(".rivet/repos/loom");
        std::fs::remove_dir_all(&cached).unwrap();
        std::os::unix::fs::symlink(ext.path.as_ref().unwrap(), &cached).unwrap();
        let externals = BTreeMap::from([("loom".to_string(), ext)]);

        let err = generate_lockfile(&externals, &project)
            .unwrap_err()
            .to_string();
        assert!(err.contains("`rivet sync --local` link"), "{err}");
    }

    // rivet: verifies REQ-410
    #[test]
    #[serial]
    fn lock_pins_a_path_only_external_at_its_working_tree() {
        let (root, mut ext, _, b) = diverged_git_and_path();
        let project = root.path().join("project");
        ext.git = None;
        let externals = BTreeMap::from([("loom".to_string(), ext)]);

        let lock = generate_lockfile(&externals, &project).unwrap();
        assert_eq!(lock.pins["loom"].commit, b);
    }

    // rivet: verifies REQ-410
    #[test]
    fn git_head_sha_is_an_error_outside_a_repository_not_an_empty_pin() {
        let dir = tempfile::tempdir().unwrap();
        let err = git_head_sha(dir.path()).unwrap_err().to_string();
        assert!(err.contains("git rev-parse HEAD failed"), "{err}");
    }

    /// In a repository with no commits, `git rev-parse HEAD` exits non-zero
    /// but prints the literal `HEAD` on stdout. Checking only for empty
    /// output would pin the string "HEAD"; the exit status is what says it
    /// failed.
    // rivet: verifies REQ-410
    #[test]
    #[serial]
    fn git_head_sha_is_an_error_in_a_repository_with_no_commits() {
        let dir = tempfile::tempdir().unwrap();
        lock_git(dir.path(), &["init", "-q"]);
        let err = git_head_sha(dir.path()).unwrap_err().to_string();
        assert!(err.contains("git rev-parse HEAD failed"), "{err}");
    }

    /// `sync --local`, or `path:` in place of `git:`, makes room for the link.
    /// Work that only the clone holds must still be somewhere afterwards,
    /// whatever rivet commands ran before, with and without `--force`.
    // rivet: verifies REQ-444, CC-L-12
    #[test]
    fn a_replaced_clone_keeps_what_only_it_holds() {
        let git = |repo: &Path, args: &[&str]| lock_git(repo, args);
        let dir = tempfile::tempdir().unwrap();
        let up = dir.path().join("up");
        std::fs::create_dir(&up).unwrap();
        git(&up, &["init", "-q", "-b", "main"]);
        std::fs::write(up.join("a.txt"), "one").unwrap();
        std::fs::write(up.join(".gitignore"), "ignored\n").unwrap();
        git(&up, &["add", "."]);
        git(&up, &["commit", "-qm", "one"]);
        // A tag on no branch: a full clone has a commit there that no
        // remote-tracking branch reaches.
        git(&up, &["checkout", "-q", "--detach"]);
        git(&up, &["commit", "-q", "--allow-empty", "-m", "released"]);
        git(&up, &["tag", "v1"]);
        git(&up, &["checkout", "-q", "main"]);
        let first = git(&up, &["rev-parse", "HEAD"]);
        git(dir.path(), &["clone", "-q", "up", "work"]);

        type Work = fn(&Path, &dyn Fn(&Path, &[&str]) -> String);
        fn commit(c: &Path, git: &dyn Fn(&Path, &[&str]) -> String) {
            std::fs::write(c.join("mine.txt"), "mine").unwrap();
            git(c, &["add", "mine.txt"]);
            git(c, &["commit", "-qm", "mine"]);
        }
        let kinds: [(&str, Work); 12] = [
            ("nothing", |_, _| {}),
            ("looked at", |c, git| {
                git(c, &["status"]);
                git(c, &["log", "-1"]);
            }),
            ("edit", |c, _| {
                std::fs::write(c.join("a.txt"), "mine").unwrap()
            }),
            ("new file", |c, _| {
                std::fs::write(c.join("mine.txt"), "mine").unwrap()
            }),
            ("ignored file", |c, _| {
                std::fs::write(c.join("ignored"), "mine").unwrap()
            }),
            ("hidden new file", |c, git| {
                git(c, &["config", "status.showUntrackedFiles", "no"]);
                std::fs::write(c.join("mine.txt"), "mine").unwrap();
            }),
            ("hidden edit", |c, git| {
                git(c, &["update-index", "--assume-unchanged", "a.txt"]);
                std::fs::write(c.join("a.txt"), "mine").unwrap();
            }),
            ("stash", |c, git| {
                std::fs::write(c.join("a.txt"), "mine").unwrap();
                git(c, &["stash", "-q"]);
            }),
            ("commit", |c, git| commit(c, git)),
            ("detached commit", |c, git| {
                git(c, &["checkout", "-q", "--detach"]);
                commit(c, git);
            }),
            ("commit left behind", |c, git| {
                let at = git(c, &["rev-parse", "HEAD"]);
                git(c, &["checkout", "-q", "--detach"]);
                commit(c, git);
                git(c, &["checkout", "-q", "--detach", &at]);
            }),
            ("tag", |c, git| {
                let at = git(c, &["rev-parse", "HEAD"]);
                git(c, &["checkout", "-q", "--detach"]);
                commit(c, git);
                git(c, &["tag", "mine"]);
                git(c, &["checkout", "-q", &at]);
            }),
        ];
        let ext = ExternalProject {
            git: Some(format!("file://{}", up.display())),
            path: Some(dir.path().join("work").display().to_string()),
            git_ref: Some("main".into()),
            prefix: "up".into(),
        };
        let by_path = ExternalProject {
            git: None,
            ..ext.clone()
        };
        let run = |k: usize, kind: &str, work: Work| {
            let mut wrong = Vec::new();
            let mut n = 0;
            let pin = Some(first.as_str());
            for (first_pin, between) in [
                (None, ""),
                (pin, ""),
                (None, "locked"),
                (pin, "locked twice"),
                (None, "force"),
            ] {
                n += 1;
                let local = n % 2 == 1;
                let force = n == 2;
                let case = format!("{kind}/{first_pin:?}/{between}/{local}/{force}");
                let cache = dir.path().join(format!("p{k}-{n}/repos"));
                let sync = |ext, local, force, pin| {
                    sync_external_pinned(ext, &cache, dir.path(), local, force, pin)
                };
                let clone = sync(&ext, false, false, first_pin).unwrap();
                work(&clone, &git);
                // `rivet lock` pins HEAD, `sync --locked` checks it out.
                let head = git(&clone, &["rev-parse", "HEAD"]);
                for _ in 0..between.split(' ').count() {
                    match between {
                        "" => {}
                        "force" => drop(sync(&ext, false, true, None)),
                        _ => drop(sync(&ext, false, false, Some(&head))),
                    }
                }
                // `--force` throws an edit away, and says so.
                if between == "force" && kind.ends_with("edit") {
                    continue;
                }
                let by = if local { &ext } else { &by_path };
                if let Err(e) = sync(by, local, force, None) {
                    wrong.push(format!("{case}: refused: {e}"));
                    continue;
                }
                let kept = cache.join(".kept/up-1");
                let clean = matches!(kind, "nothing" | "looked at");
                if kept.exists() == clean {
                    wrong.push(format!("{case}: kept is {}", kept.exists()));
                }
                if clean || !kept.exists() {
                    continue;
                }
                let in_files = ["a.txt", "mine.txt", "ignored"]
                    .iter()
                    .any(|f| std::fs::read_to_string(kept.join(f)).is_ok_and(|t| t == "mine"));
                let all = git(&kept, &["log", "-g", "--format=%s", "HEAD"])
                    + &git(&kept, &["log", "--all", "--format=%s"]);
                if !in_files && !all.contains("mine") && !all.contains("WIP on") {
                    wrong.push(format!("{case}: the work is not in the kept clone"));
                }
            }
            assert_eq!(n, 5);
            wrong
        };
        let wrong: Vec<String> = std::thread::scope(|scope| {
            let run = &run;
            let threads: Vec<_> = (kinds.into_iter().enumerate())
                .map(|(k, (kind, work))| scope.spawn(move || run(k, kind, work)))
                .collect();
            threads
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .collect()
        });
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// `rivet lock` pins HEAD, also a commit of the user's own. The next sync
    /// took it for rivet's checkout and left it without a name.
    // rivet: verifies REQ-444, CC-L-12
    #[test]
    fn a_pinned_commit_of_the_user_stays_the_users() {
        let dir = tempfile::tempdir().unwrap();
        let up = dir.path().join("up");
        std::fs::create_dir(&up).unwrap();
        lock_git(&up, &["init", "-q", "-b", "main"]);
        std::fs::write(up.join("a.txt"), "one").unwrap();
        lock_git(&up, &["add", "."]);
        lock_git(&up, &["commit", "-qm", "one"]);
        // A commit that no branch reaches, as of a pull request.
        lock_git(&up, &["checkout", "-q", "--detach"]);
        lock_git(&up, &["commit", "-q", "--allow-empty", "-m", "loose"]);
        let loose = lock_git(&up, &["rev-parse", "HEAD"]);
        lock_git(&up, &["checkout", "-q", "main"]);
        lock_git(&up, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
        let ext = ExternalProject {
            git: Some(format!("file://{}", up.display())),
            path: None,
            git_ref: Some("main".into()),
            prefix: "up".into(),
        };
        let cache = dir.path().join("cache");
        let sync = |force, pin| {
            sync_external_pinned(&ext, &cache, dir.path(), false, force, pin)
                .map_err(|e| e.to_string())
        };
        let clone = sync(false, None).unwrap();
        for _ in 0..2 {
            sync(false, Some(&loose)).unwrap();
            sync(false, None).unwrap();
        }
        std::fs::write(clone.join("a.txt"), "mine").unwrap();
        lock_git(&clone, &["commit", "-qam", "mine"]);
        let mine = lock_git(&clone, &["rev-parse", "HEAD"]);
        for _ in 0..2 {
            sync(false, Some(&mine)).unwrap();
        }
        assert!(sync(false, None).unwrap_err().contains("not on its remote"));
        assert_eq!(lock_git(&clone, &["rev-parse", "HEAD"]), mine);
        sync(true, None).unwrap();

        // What `--force` throws away has a name, and only `--force` does it.
        std::fs::write(up.join("b.txt"), "theirs").unwrap();
        std::fs::write(up.join("c.txt"), "theirs").unwrap();
        lock_git(&up, &["add", "."]);
        lock_git(&up, &["commit", "-qm", "two"]);
        std::fs::write(clone.join(".git/info/exclude"), "b.txt\n").unwrap();
        std::fs::write(clone.join("b.txt"), "mine").unwrap();
        assert!(sync(false, None).unwrap_err().contains("b.txt"));
        assert_eq!(
            std::fs::read_to_string(clone.join("b.txt")).unwrap(),
            "mine"
        );
        std::fs::write(clone.join("a.txt"), "edit").unwrap();
        std::fs::write(clone.join("other"), "stays").unwrap();
        let target = lock_git(&up, &["rev-parse", "HEAD"]);
        lock_git(&clone, &["fetch", "-q", "origin", "main"]);
        assert_eq!(overwritten(&clone, &target).unwrap(), ["a.txt", "b.txt"]);
        std::fs::create_dir(up.join("sub")).unwrap();
        std::fs::write(up.join("sub/file"), "theirs").unwrap();
        lock_git(&up, &["add", "."]);
        lock_git(&up, &["commit", "-qm", "three"]);
        lock_git(&clone, &["fetch", "-q", "origin", "main"]);
        std::fs::write(clone.join("sub"), "mine").unwrap();
        let target = lock_git(&up, &["rev-parse", "HEAD"]);
        assert_eq!(
            overwritten(&clone, &target).unwrap(),
            ["a.txt", "b.txt", "sub"]
        );
        // Staged and deleted in the folder: only the index has it.
        std::fs::write(clone.join("staged"), "mine").unwrap();
        lock_git(&clone, &["add", "staged"]);
        std::fs::remove_file(clone.join("staged")).unwrap();
        let lost = ["a.txt", "b.txt", "staged", "sub"];
        assert_eq!(overwritten(&clone, &target).unwrap(), lost);
        sync(true, None).unwrap();
        // On a branch without a commit, all of it is the user's.
        lock_git(&clone, &["checkout", "-q", "--orphan", "mine"]);
        std::fs::write(clone.join("new"), "mine").unwrap();
        lock_git(&clone, &["add", "new"]);
        let lost = overwritten(&clone, &target).unwrap();
        assert!(lost.contains(&"new".to_string()), "{lost:?}");
        lock_git(&clone, &["checkout", "-q", "--force", "--detach", &target]);
        // A file in the place of a folder.
        std::fs::remove_dir_all(clone.join("sub")).unwrap();
        std::fs::write(clone.join("sub"), "mine").unwrap();
        assert_eq!(overwritten(&clone, &target).unwrap(), ["sub", "sub/file"]);
        std::fs::remove_file(clone.join("sub")).unwrap();
        sync(true, None).unwrap();
        assert!(clone.join("other").exists());
    }

    /// The names in the message come from the record.
    // rivet: verifies REQ-444
    #[test]
    fn foreign_changes_names_the_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        std::fs::write(dir.path().join("a"), "one").unwrap();
        assert_eq!(foreign_changes(dir.path()), None);
        record_files(dir.path());
        assert!(foreign_changes(dir.path()).unwrap().is_empty());
        std::fs::write(dir.path().join(".git/index"), "x").unwrap();
        assert!(foreign_changes(dir.path()).unwrap().is_empty());
        std::fs::write(dir.path().join(".DS_Store"), "x").unwrap();
        std::fs::remove_file(dir.path().join("a")).unwrap();
        let names: Vec<_> = foreign_changes(dir.path()).unwrap().into_iter().collect();
        assert_eq!(names, [".DS_Store", "a"]);
        // A record cut short proves nothing, and must not stop the sync.
        std::fs::write(dir.path().join(".git").join(FILES_RECORD), "\"\nx\n").unwrap();
        assert!(!foreign_changes(dir.path()).unwrap().is_empty());
    }

    /// With a damaged clone git looks for a repository further up, and that is
    /// the user's own project. A git hook names one in `GIT_DIR`.
    // rivet: verifies REQ-444, CC-L-13
    #[cfg(unix)]
    #[test]
    fn a_damaged_clone_does_not_lead_git_to_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let [up, project] = ["up", "project"].map(|name| {
            let repo = dir.path().join(name);
            std::fs::create_dir(&repo).unwrap();
            lock_git(&repo, &["init", "-q", "-b", "main"]);
            std::fs::write(repo.join("a.txt"), name).unwrap();
            lock_git(&repo, &["add", "."]);
            lock_git(&repo, &["commit", "-qm", name]);
            repo
        });
        let ext = ExternalProject {
            git: Some(format!("file://{}", up.display())),
            path: None,
            git_ref: Some("main".into()),
            prefix: "up".into(),
        };
        let cache = project.join(".rivet/repos");
        let clone = sync_external(&ext, &cache, &project, false, false).unwrap();
        let head = lock_git(&project, &["rev-parse", "HEAD"]);
        std::fs::write(project.join("a.txt"), "work").unwrap();
        std::fs::remove_file(clone.join(".git/HEAD")).unwrap();
        for force in [false, true] {
            let e = sync_external(&ext, &cache, &project, false, force).unwrap_err();
            assert!(e.to_string().contains("not a usable git clone"), "{e}");
            assert!(git_head_sha(&clone).is_err());
            assert!(!is_working_tree_dirty(&clone));
        }
        assert_eq!(lock_git(&project, &["rev-parse", "HEAD"]), head);
        assert_eq!(lock_git(&project, &["branch", "--show-current"]), "main");
        let text = std::fs::read_to_string(project.join("a.txt")).unwrap();
        assert_eq!(text, "work");
        // Every git command gets its repository from the folder alone.
        let git = git_in(&clone);
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            let name = std::ffi::OsStr::new(name);
            assert!(git.get_envs().any(|(n, v)| n == name && v.is_none()));
        }
        // The config of a folder does not run a program.
        let ran = dir.path().join("ran");
        let program = format!("touch '{}'; false", ran.display());
        lock_git(&project, &["config", "core.fsmonitor", &program]);
        assert!(is_working_tree_dirty(&project));
        assert!(!ran.exists());
        lock_git(&project, &["config", "--unset", "core.fsmonitor"]);
        // A folder inside a repository still belongs to it.
        std::fs::create_dir(project.join("part")).unwrap();
        assert_eq!(git_head_sha(&project.join("part")).unwrap(), head);
    }

    /// Work saved while a sync ran was recorded as rivet's own.
    // rivet: verifies REQ-444, CC-L-12
    #[test]
    fn work_saved_during_a_sync_is_not_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let up = dir.path().join("up");
        std::fs::create_dir(&up).unwrap();
        lock_git(&up, &["init", "-q", "-b", "main"]);
        std::fs::write(up.join("a.txt"), "one").unwrap();
        std::fs::write(up.join(".gitignore"), "ignored\n").unwrap();
        lock_git(&up, &["add", "."]);
        lock_git(&up, &["commit", "-qm", "one"]);
        type Work = fn(&Path);
        let kinds: [(Work, bool); 11] = [
            (|_| {}, true),
            (
                |c| {
                    lock_git(c, &["commit", "-q", "--allow-empty", "-m", "mine"]);
                    lock_git(c, &["update-ref", "refs/rivet/x", "HEAD"]);
                    lock_git(c, &["update-ref", "-d", "refs/rivet/x"]);
                    lock_git(c, &["reset", "-q", "--hard", "HEAD~1"]);
                },
                false,
            ),
            (
                |c| {
                    lock_git(c, &["checkout", "-q", "-b", "mine"]);
                    lock_git(c, &["commit", "-q", "--allow-empty", "-m", "mine"]);
                    lock_git(c, &["checkout", "-q", "main"]);
                },
                false,
            ),
            (|c| drop(lock_git(c, &["config", "x.y", "mine"])), false),
            (
                |c| std::fs::write(c.join(".git/hooks/mine"), "mine").unwrap(),
                false,
            ),
            (|c| std::fs::write(c.join("a.txt"), "mine").unwrap(), false),
            (|c| std::fs::write(c.join("new"), "mine").unwrap(), false),
            (
                |c| std::fs::write(c.join("ignored"), "mine").unwrap(),
                false,
            ),
            (|c| drop(lock_git(c, &["branch", "mine"])), false),
            (
                |c| {
                    drop(lock_git(
                        c,
                        &["commit", "-q", "--allow-empty", "-m", "mine"],
                    ))
                },
                false,
            ),
            (
                |c| {
                    std::fs::write(c.join("a.txt"), "mine").unwrap();
                    lock_git(c, &["stash", "-q"]);
                },
                false,
            ),
        ];
        for (n, (work, clean)) in kinds.into_iter().enumerate() {
            let clone = dir.path().join(format!("c{n}"));
            lock_git(dir.path(), &["clone", "-q", "up", &format!("c{n}")]);
            record_synced(&clone).unwrap();
            record_files(&clone);
            let before = untouched_state(&clone);
            assert!(before.is_some());
            work(&clone);
            record_again(&clone, before);
            let changes = foreign_changes(&clone);
            assert_eq!(changes, clean.then(Default::default), "{n}");
        }
    }

    /// `--locked` printed the pin for an external that is a link to a tree at
    /// another commit.
    // rivet: verifies REQ-311
    #[cfg(unix)]
    #[test]
    fn sync_all_locked_reports_the_commit_a_path_is_at() {
        let dir = tempfile::tempdir().unwrap();
        let up = dir.path().join("up");
        std::fs::create_dir(&up).unwrap();
        lock_git(&up, &["init", "-q", "-b", "main"]);
        lock_git(&up, &["commit", "-q", "--allow-empty", "-m", "one"]);
        let ext = ExternalProject {
            git: None,
            path: Some("up".into()),
            git_ref: None,
            prefix: "up".into(),
        };
        let externals = BTreeMap::from([("up".to_string(), ext)]);
        sync_all(&externals, dir.path(), false, false).unwrap();
        let lock = generate_lockfile(&externals, dir.path()).unwrap();
        lock_git(&up, &["commit", "-q", "--allow-empty", "-m", "two"]);
        let got = sync_all_locked(&externals, dir.path(), &lock, false).unwrap();
        assert_eq!(got[0].2, lock_git(&up, &["rev-parse", "HEAD"]));
        assert_ne!(got[0].2, lock.pins["up"].commit);
        // The config of that folder names a program: it must not run.
        let ran = dir.path().join("ran");
        let program = format!("touch '{}'; cat", ran.display());
        std::fs::write(up.join("a.txt"), "one").unwrap();
        std::fs::write(up.join(".gitattributes"), "a.txt filter=x\n").unwrap();
        lock_git(&up, &["add", "."]);
        lock_git(&up, &["commit", "-qm", "three"]);
        lock_git(&up, &["config", "filter.x.clean", &program]);
        std::fs::write(up.join("a.txt"), "two").unwrap();
        sync_all_locked(&externals, dir.path(), &lock, false).unwrap();
        assert!(!ran.exists());
        // The trap itself works.
        lock_git(&up, &["status"]);
        assert!(ran.exists());
    }
}
