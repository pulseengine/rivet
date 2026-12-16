//! Pre-registered experiments: `experiment-card` and `experiment-verdict`
//! (#1385, REQ-430, DD-086).
//!
//! A card is frozen by [`freeze_card_in_file`]: its digest and the judging
//! script's digest are written into the card's `frozen` block together with a
//! git tag the user creates next. From then on [`validate_experiments`] checks
//! that the tag exists, that the card at the tag and in the working tree both
//! still match the digest (so a frozen card is never edited or re-frozen),
//! that the judge script matches, and that every verdict judges a frozen card
//! from runs made at that tag, with its evidence files intact.
//!
//! rivet stores and checks; it does not run experiments or the judge, and it
//! cannot prove a verdict field was copied from the judge output rather than
//! typed. A project that needs that re-runs the judge in its own CI.

// SAFETY-REVIEW (SCRC Phase 1, DD-058): file-scope allow, see sibling modules.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use std::collections::BTreeMap;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::cited_source::sha256_hex;
use crate::error::Error;
use crate::model::Artifact;
use crate::schema::Severity;
use crate::validate::Diagnostic;

/// Artifact type of a pre-registered experiment.
pub const CARD_TYPE: &str = "experiment-card";
/// Artifact type of a judged result.
pub const VERDICT_TYPE: &str = "experiment-verdict";
/// The card field `rivet experiment freeze` writes.
pub const FROZEN_FIELD: &str = "frozen";

const RULE_CARD: &str = "experiment-card";
const RULE_FROZEN: &str = "experiment-frozen";
const RULE_VERDICT: &str = "experiment-verdict";

/// The `frozen` block of a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frozen {
    pub tag: String,
    pub card_sha256: String,
    pub judge_sha256: String,
}

/// sha256 of the card's canonical JSON form, leaving out the `frozen` field
/// (written after the digest is taken) and `provenance` (authorship
/// metadata). Everything else, status and links included, is covered.
#[must_use]
pub fn card_digest(card: &Artifact) -> String {
    let mut c = card.clone();
    c.fields.remove(FROZEN_FIELD);
    c.provenance = None;
    c.source_file = None;
    // The YAML values go through a typed encoding that cannot fail or
    // collide: serde_json refuses a null map key and writes `.inf`, `-.inf`
    // and `.nan` alike as `null`, so it would hash different cards alike.
    let fields = std::mem::take(&mut c.fields);
    let per_variant = std::mem::take(&mut c.fields_per_variant);
    // What is left is text and lists of text, which serde_json encodes.
    let mut doc = serde_json::to_value(&c)
        .unwrap_or_else(|e| serde_json::json!({ "unencodable": e.to_string() }));
    if let serde_json::Value::Object(o) = &mut doc {
        o.insert(
            "fields".to_string(),
            serde_json::Value::Array(
                fields
                    .iter()
                    .map(|(k, v)| serde_json::json!([k, canonical(v)]))
                    .collect(),
            ),
        );
        o.insert(
            "fields-per-variant".to_string(),
            serde_json::Value::Array(
                per_variant
                    .iter()
                    .map(|(variant, fs)| {
                        let fs: Vec<serde_json::Value> = fs
                            .iter()
                            .map(|(k, v)| serde_json::json!([k, canonical(v)]))
                            .collect();
                        serde_json::json!([variant, fs])
                    })
                    .collect(),
            ),
        );
    }
    sha256_hex(doc.to_string().as_bytes())
}

/// A YAML value as JSON that keeps every distinction YAML makes: each
/// scalar carries its type, a float its bit pattern, and a map its keys as
/// encoded values, in order.
fn canonical(v: &rivet_yaml::Value) -> serde_json::Value {
    use rivet_yaml::Value as Y;
    use serde_json::json;
    match v {
        Y::Null => json!(["null"]),
        Y::Bool(b) => json!(["bool", b]),
        Y::Number(n) => {
            if let Some(u) = n.as_u64() {
                json!(["int", u.to_string()])
            } else if let Some(i) = n.as_i64() {
                json!(["int", i.to_string()])
            } else {
                let bits = n.as_f64().map_or(0, f64::to_bits);
                json!(["float", format!("{bits:016x}")])
            }
        }
        Y::String(s) => json!(["str", s]),
        Y::Sequence(items) => json!(["seq", items.iter().map(canonical).collect::<Vec<_>>()]),
        Y::Mapping(m) => json!([
            "map",
            m.iter()
                .map(|(k, v)| json!([canonical(k), canonical(v)]))
                .collect::<Vec<_>>()
        ]),
        Y::Tagged(t) => json!(["tagged", t.tag.to_string(), canonical(&t.value)]),
    }
}

/// Read a card's `frozen` block. `Ok(None)` when absent; `Err` when present
/// but not a mapping of exactly the three strings (an added key would be an
/// edit the digests do not cover).
pub fn frozen_of(card: &Artifact) -> Result<Option<Frozen>, String> {
    match card.fields.get(FROZEN_FIELD) {
        None => Ok(None),
        Some(v) => frozen_from_value(v).map(Some),
    }
}

/// Digest text of a recorded freeze whose block is malformed: never a
/// sha256, so no card matches it.
const MALFORMED: &str = "malformed frozen block";

/// The freeze a `frozen` block records: the block itself, or, when it is
/// malformed but names a tag, that tag with digests no card matches (so a
/// malformed freeze at a tag still counts as one).
fn recorded_freeze(block: &rivet_yaml::Value) -> Option<Frozen> {
    match frozen_from_value(block) {
        Ok(f) => Some(f),
        Err(_) => block
            .get("tag")
            .and_then(|t| t.as_str())
            .filter(|t| !t.trim().is_empty())
            .map(|t| Frozen {
                tag: t.to_string(),
                card_sha256: MALFORMED.to_string(),
                judge_sha256: MALFORMED.to_string(),
            }),
    }
}

/// A `frozen` block's value as a [`Frozen`], or why it is not one.
fn frozen_from_value(v: &rivet_yaml::Value) -> Result<Frozen, String> {
    match v {
        rivet_yaml::Value::Mapping(m) => {
            for (k, _) in m {
                let known = matches!(k.as_str(), Some("tag" | "card-sha256" | "judge-sha256"));
                if !known {
                    return Err(format!(
                        "`frozen` holds `{}`; it holds only tag, card-sha256 and judge-sha256",
                        scalar_text(k)
                    ));
                }
            }
        }
        _ => return Err("`frozen` is not a mapping".to_string()),
    }
    let s = |k: &str| -> Result<String, String> {
        v.get(k)
            .and_then(|x| x.as_str())
            .filter(|x| !x.trim().is_empty())
            .map(str::to_string)
            .ok_or_else(|| format!("`frozen.{k}` is missing or not a string"))
    };
    Ok(Frozen {
        tag: s("tag")?,
        card_sha256: s("card-sha256")?,
        judge_sha256: s("judge-sha256")?,
    })
}

fn text_field<'a>(a: &'a Artifact, name: &str) -> Option<&'a str> {
    a.fields
        .get(name)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn path_in(a: &Artifact, field: &str) -> Option<String> {
    a.fields
        .get(field)
        .and_then(|v| v.get("path"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// What a card is missing before it can be frozen or judged: a non-empty
/// prediction and kill rule, at least two arms, at least one integer seed,
/// and a judge path.
#[must_use]
pub fn card_problems(card: &Artifact) -> Vec<String> {
    let mut p = Vec::new();
    // The judge and held-out data are checked by digest from the default
    // fields only; a variant may not set its own.
    for (variant, fields) in &card.fields_per_variant {
        for key in ["judge", "held-out"] {
            if fields.contains_key(key) {
                p.push(format!(
                    "`fields-per-variant.{variant}` sets `{key}`; a card's {key} does not vary by variant"
                ));
            }
        }
    }
    if let Some(held) = card.fields.get("held-out") {
        let has = |k: &str| {
            held.get(k)
                .and_then(|v| v.as_str())
                .is_some_and(|v| !v.trim().is_empty())
        };
        if !has("path") || !has("sha256") {
            p.push(
                "`held-out` needs a `path` and its `sha256`, so the data is fixed by the card"
                    .to_string(),
            );
        }
    }
    for f in [
        "question",
        "prediction",
        "kill-rule",
        "acceptance-rule",
        "metric",
    ] {
        if text_field(card, f).is_none() {
            p.push(format!("`{f}` is missing or empty"));
        }
    }
    let arms = card
        .fields
        .get("arms")
        .and_then(|v| v.as_sequence())
        .map_or(0, Vec::len);
    if arms < 2 {
        p.push(format!(
            "`arms` lists {arms} configuration(s); at least 2 are compared"
        ));
    }
    let seeds = card.fields.get("seeds").and_then(|v| v.as_sequence());
    match seeds {
        // An integer, or its text (the stpa-yaml loader reads `-1` as text).
        Some(s)
            if !s.is_empty()
                && s.iter().all(|x| {
                    x.as_i64().is_some() || x.as_str().is_some_and(|t| t.parse::<i64>().is_ok())
                }) => {}
        _ => p.push("`seeds` must list at least one integer seed".to_string()),
    }
    if path_in(card, "judge").is_none() {
        p.push("`judge.path` is missing".to_string());
    }
    p
}

/// The graft file git reads: the null device, so it reads none.
const NO_GRAFTS: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    // Colour and path quoting change git's output; force both off so a
    // user's config cannot make a path or a sha unreadable here.
    // `--no-replace-objects`: a `refs/replace/` entry would make a tag's
    // commit show another tree.
    let out = Command::new("git")
        .arg("--no-replace-objects")
        .arg("-C")
        .arg(root)
        .args(["-c", "color.ui=never", "-c", "core.quotePath=false"])
        // The graft file below makes git print a deprecation hint on
        // stderr, which would read as a failure.
        .args(["-c", "advice.graftFileDeprecated=false"])
        // Untranslated messages: `outside_any_repository` reads git's text.
        .env("LC_ALL", "C")
        // A partial clone fetches no missing object: the check reads the
        // repository as it is, and fails closed on what it lacks.
        .env("GIT_NO_LAZY_FETCH", "1")
        // `.git/info/grafts` would give a commit other parents, so a later
        // tag would not descend from the freeze; no graft file is read.
        .env("GIT_GRAFT_FILE", NO_GRAFTS)
        .env("LANGUAGE", "C")
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// A directory removed when dropped.
struct TempTree(PathBuf);

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A new, empty directory under the system temp directory.
fn temp_tree() -> Result<TempTree, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "rivet-experiment-{}-{nanos}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    // create_dir fails if the path exists, so the directory is ours alone.
    std::fs::create_dir(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    // The copy holds the tag's whole tree: readable by its owner only.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("cannot restrict {}: {e}", dir.display()))?;
    }
    Ok(TempTree(dir))
}

/// Every entry for card `id` the project in `dir` (a checkout under `tree`
/// of the repository at `top`) loads: its rivet.yaml,
/// its schemas and every source, through the loaders `rivet validate`
/// uses, before the store keeps one entry per id. `Ok(None)` when the
/// config there does not parse as a ProjectConfig (an older shape, read
/// only by the plain-YAML scan).
fn project_entries(
    dir: &Path,
    id: &str,
    top: &Path,
    tree: &Path,
    schemas_dir: Option<&Path>,
) -> Result<Option<Vec<Artifact>>, String> {
    let Ok(mut config) = crate::load_project_config(&dir.join("rivet.yaml")) else {
        return Ok(None);
    };
    // An absolute source path names the machine that committed it: under
    // the repository it is the same path in the checkout; elsewhere it
    // cannot be read from the tag.
    for source in &mut config.sources {
        let p = Path::new(&source.path);
        if p.is_absolute() {
            let rel = resolved(p)
                .strip_prefix(top)
                .map(Path::to_path_buf)
                .map_err(|_| {
                    format!(
                        "source `{}` is an absolute path outside the repository",
                        source.path
                    )
                })?;
            source.path = tree.join(rel).to_string_lossy().to_string();
        }
    }
    // This run's schemas first; a schema since removed from the project is
    // read from the copy committed with the tag.
    let here = crate::resolve_schemas_dir_for(dir);
    let schemas_dir = schemas_dir.map_or_else(|| here.clone(), Path::to_path_buf);
    let schema = match crate::load_schemas(&config.project.schemas, &schemas_dir) {
        Ok(s) => s,
        Err(e) => crate::load_schemas(&config.project.schemas, &here)
            .map_err(|_| format!("its schemas do not load: {e}"))?,
    };
    let mut out = Vec::new();
    for source in &config.sources {
        // A source that does not exist there (git keeps no empty
        // directory) loaded nothing.
        if !dir.join(&source.path).exists() {
            continue;
        }
        let arts = crate::load_artifacts_quiet(source, dir, &schema)
            .map_err(|e| format!("source `{}` does not load: {e}", source.path))?;
        out.extend(arts.into_iter().filter(|a| a.id == id));
    }
    Ok(Some(out))
}

/// The commit a revision (tag, branch, sha) names, or `Err` when it names none.
pub fn commit_of(root: &Path, rev: &str) -> Result<String, String> {
    if rev.starts_with('-') {
        return Err(format!("`{rev}` is not a revision"));
    }
    let spec = format!("{rev}^{{commit}}");
    let out = git(root, &["rev-parse", "--verify", "--quiet", &spec])
        .map_err(|_| format!("`{rev}` names no commit in this repository"))?;
    let sha = String::from_utf8_lossy(&out).trim().to_string();
    if sha.is_empty() {
        return Err(format!("`{rev}` names no commit in this repository"));
    }
    Ok(sha)
}

/// A file's bytes as committed at `commit`, path relative to `root`.
fn file_at(root: &Path, commit: &str, rel: &Path) -> Result<Vec<u8>, String> {
    let spec = format!("{commit}:./{}", rel.to_string_lossy());
    git(root, &["show", &spec])
}

/// A file's bytes at `commit`, following symbolic links in that tree as
/// the filesystem follows them in a checkout (at most 16 hops).
fn file_through_links(root: &Path, commit: &str, rel: &str) -> Result<Vec<u8>, String> {
    // Resolve a link in any component (a linked directory too), left to
    // right, as the filesystem would; at most 16 links.
    let mut rest: Vec<String> = join_path("", rel).split('/').map(str::to_string).collect();
    let mut done = String::new();
    let mut hops = 0;
    while !rest.is_empty() {
        let part = rest.remove(0);
        let here = if done.is_empty() {
            part
        } else {
            format!("{done}/{part}")
        };
        let listing = git(root, &["ls-tree", commit, "--", &here])?;
        if String::from_utf8_lossy(&listing).starts_with("120000 ") {
            hops += 1;
            if hops > 16 {
                return Err(format!("`{rel}` passes more than 16 links"));
            }
            let target = file_at(root, commit, Path::new(&here))?;
            let dir = here.rsplit_once('/').map_or("", |(d, _)| d).to_string();
            let resolved = join_path(&dir, &String::from_utf8_lossy(&target));
            let mut again: Vec<String> = resolved.split('/').map(str::to_string).collect();
            again.extend(rest);
            rest = again;
            done = String::new();
            continue;
        }
        done = here;
    }
    file_at(root, commit, Path::new(&done))
}

/// The artifacts of a committed file, as the generic loader reads them. An
/// stpa-yaml file may hold other sections beside its `artifacts:` list;
/// only that list is read, as the stpa-yaml loader reads it.
fn artifacts_in(text: &str) -> Result<Vec<Artifact>, String> {
    let strict = crate::formats::generic::parse_generic_yaml(text, None);
    let Err(e) = strict else {
        return strict.map_err(|e| e.to_string());
    };
    let v: rivet_yaml::Value = rivet_yaml::from_str(text).map_err(|_| e.to_string())?;
    let Some(list) = v.get("artifacts") else {
        return Err(e.to_string());
    };
    let only: BTreeMap<&str, &rivet_yaml::Value> = BTreeMap::from([("artifacts", list)]);
    let text = rivet_yaml::to_string(&only).map_err(|_| e.to_string())?;
    crate::formats::generic::parse_generic_yaml(&text, None).map_err(|_| e.to_string())
}

/// Where the freeze scan looks for cards at each tag: the project's name
/// and its card sources (generic-yaml and stpa-yaml, the loaders that read
/// an `artifacts:` list), relative to the project root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExperimentScope {
    pub project_name: String,
    pub sources: Vec<String>,
}

impl ExperimentScope {
    /// A scope of project `p` over `sources` (tests).
    #[cfg(test)]
    fn of(sources: &[&str]) -> Self {
        ExperimentScope {
            project_name: "p".to_string(),
            sources: sources.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// The scope of a loaded project: its name and card sources.
    pub fn of_config(config: &crate::model::ProjectConfig) -> Self {
        ExperimentScope {
            project_name: config.project.name.clone(),
            sources: card_sources(&config.sources),
        }
    }

    /// Whether `file` is loaded from one of the scope's sources: under a
    /// source as written (the loader keeps a link's own path), or once
    /// both paths are resolved.
    pub fn holds(&self, root: &Path, file: &Path) -> bool {
        let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let lexical = |p: &Path| {
            let mut out = PathBuf::new();
            for c in p.components() {
                match c {
                    std::path::Component::CurDir => {}
                    std::path::Component::ParentDir => {
                        out.pop();
                    }
                    c => out.push(c),
                }
            }
            out
        };
        // A loaded file's path already starts with a relative root.
        let file = if file.starts_with(root) {
            file.to_path_buf()
        } else {
            root.join(file)
        };
        self.sources.iter().any(|s| {
            let source = root.join(s);
            lexical(&file).starts_with(lexical(&source)) || canon(&file).starts_with(canon(&source))
        })
    }
}

/// One `git cat-file --batch` process serving every blob a scan reads,
/// instead of one process per blob.
struct BlobReader {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    stdout: std::io::BufReader<std::process::ChildStdout>,
}

impl BlobReader {
    fn start(root: &Path) -> Result<Self, String> {
        let mut child = Command::new("git")
            .arg("--no-replace-objects")
            .arg("-C")
            .arg(root)
            .args(["cat-file", "--batch"])
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_GRAFT_FILE", NO_GRAFTS)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run git: {e}"))?;
        let stdin = child.stdin.take().ok_or("git cat-file has no stdin")?;
        let stdout = child.stdout.take().ok_or("git cat-file has no stdout")?;
        Ok(BlobReader {
            child,
            stdin,
            stdout: std::io::BufReader::new(stdout),
        })
    }

    /// The bytes of blob `oid`.
    fn read(&mut self, oid: &str) -> Result<Vec<u8>, String> {
        let io = |e: std::io::Error| format!("git cat-file: {e}");
        writeln!(self.stdin, "{oid}").map_err(io)?;
        self.stdin.flush().map_err(io)?;
        let mut header = String::new();
        self.stdout.read_line(&mut header).map_err(io)?;
        let fields: Vec<&str> = header.trim_end().split(' ').collect();
        let [_, "blob", size] = fields[..] else {
            return Err(format!("git cat-file: `{}`", header.trim_end()));
        };
        let size: usize = size
            .parse()
            .map_err(|_| format!("git cat-file: `{}`", header.trim_end()))?;
        let mut buf = vec![0; size + 1]; // the blob and its trailing newline
        self.stdout.read_exact(&mut buf).map_err(io)?;
        buf.truncate(size);
        Ok(buf)
    }
}

impl Drop for BlobReader {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The repository's tags and the freezes they record, read once per run.
struct TagScan<'r> {
    root: &'r Path,
    scope: ExperimentScope,
    /// The reading of each of today's card sources, by path. A source
    /// missing here is read both ways.
    readings: BTreeMap<String, Readings>,
    /// (repository top, project path within it), `None` outside a
    /// repository, or why git could not say.
    repo: Option<Result<Option<(PathBuf, String)>, String>>,
    /// (tag, commit or tree it peels to), or why the tags could not be read.
    tags: Option<Result<Vec<(String, String)>, String>>,
    /// Frozen artifacts per blob, or why the blob does not parse.
    blobs: BTreeMap<String, Result<Vec<(String, Frozen)>, String>>,
    /// (project name, card sources with their readings) of a `rivet.yaml`
    /// blob.
    configs: BTreeMap<String, (String, Vec<(String, Readings)>)>,
    /// Target path of a symbolic-link blob.
    links: BTreeMap<String, String>,
    /// The blob reader, started on first use.
    reader: Option<Result<BlobReader, String>>,
    /// Tree listing per tagged or parent object.
    listings: BTreeMap<String, Result<Vec<Entry>, String>>,
    /// (blob, path, readings) of every file the last `freezes_in` read as
    /// the loader would load it.
    loaded: Vec<(String, String, Readings)>,
    /// One written copy per commit, shared by every card frozen there and
    /// removed when the scan drops.
    trees: BTreeMap<String, TempTree>,
    /// The schemas directory this run uses, for loading a tag's project.
    schemas_dir: Option<PathBuf>,
}

/// The files a tag's project loaded: (tag, object, [(blob, path, readings)]).
type HeldFiles = (String, String, Vec<(String, String, Readings)>);

/// A freeze a tag records: the card `id` as committed at tag `tag` carries
/// a `frozen` block naming that same tag.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Recorded {
    id: String,
    frozen: Frozen,
}

/// What a tree holds: every (id, frozen block) found, and (key, message)
/// for what could not be read.
type TreeFreezes = (Vec<(String, Frozen)>, Vec<(String, String)>);

/// One blob of a tree listing: (blob id, path from the repository top,
/// whether it is a symbolic link, whose blob is the link's target path).
type Entry = (String, String, bool);

impl<'r> TagScan<'r> {
    fn new(root: &'r Path, scope: &ExperimentScope) -> Self {
        TagScan {
            root,
            scope: scope.clone(),
            readings: BTreeMap::new(),
            repo: None,
            tags: None,
            blobs: BTreeMap::new(),
            configs: BTreeMap::new(),
            links: BTreeMap::new(),
            reader: None,
            listings: BTreeMap::new(),
            loaded: Vec::new(),
            trees: BTreeMap::new(),
            schemas_dir: None,
        }
    }

    fn repo(&mut self) -> Result<Option<(PathBuf, String)>, String> {
        let root = self.root;
        self.repo
            .get_or_insert_with(|| {
                match git(root, &["rev-parse", "--show-toplevel", "--show-prefix"]) {
                    Ok(out) => {
                        let out = String::from_utf8_lossy(&out).to_string();
                        let mut l = out.lines();
                        let top = PathBuf::from(l.next().unwrap_or_default());
                        let prefix = l.next().unwrap_or_default().trim_end_matches('/');
                        Ok(Some((top, prefix.to_string())))
                    }
                    // Outside a repository there are no tags, so nothing is
                    // recorded. Any other failure (git missing, a refused
                    // repository) is reported: the scan cannot vouch for it.
                    Err(e) if outside_any_repository(&e) => Ok(None),
                    Err(e) => Err(e),
                }
            })
            .clone()
    }

    /// (tag name, commit or tree it peels to) for every tag, exactly as git
    /// stores the ref name. A symbolic ref under `refs/tags/` is not a tag,
    /// and a tag of a blob holds no files; both are skipped.
    fn tags(&mut self) -> Result<Vec<(String, String)>, String> {
        let root = self.root;
        self.tags
            .get_or_insert_with(|| {
                let fmt = "--format=%(refname)%00%(symref)%00%(objectname)%00%(objecttype)%00%(*objectname)%00%(*objecttype)";
                let out = git(root, &["for-each-ref", fmt, "refs/tags"])?;
                Ok(String::from_utf8_lossy(&out)
                    .lines()
                    .filter_map(|l| {
                        let f: Vec<&str> = l.split('\0').collect();
                        let [name, symref, object, kind, peeled, peeled_kind] = f[..] else {
                            return None;
                        };
                        let tag = name.strip_prefix("refs/tags/")?;
                        if !symref.is_empty() {
                            return None; // symbolic ref
                        }
                        let (object, kind) = if peeled.is_empty() {
                            (object, kind)
                        } else {
                            (peeled, peeled_kind)
                        };
                        matches!(kind, "commit" | "tree")
                            .then(|| (tag.to_string(), object.to_string()))
                    })
                    .collect())
            })
            .clone()
    }

    /// The commit tag `tag` names. Only a tag whose stored ref name is
    /// exactly `refs/tags/<tag>` counts, with no fallback through git's
    /// name lookup and no case folding: a branch of that name, a ref spelled
    /// `refs/tags/<tag>`, a tag differing only in case, or a symbolic ref is
    /// not the tag, so it cannot anchor a freeze.
    fn commit(&mut self, tag: &str) -> Result<String, String> {
        let not_a_tag = || format!("`{tag}` is not a tag in this repository");
        if !valid_tag(tag) {
            return Err(format!("`{tag}` is not an accepted tag name"));
        }
        let root = self.root;
        let object = self
            .tags()
            .map_err(|_| not_a_tag())?
            .into_iter()
            .find(|(t, _)| t == tag)
            .map(|(_, o)| o)
            .ok_or_else(not_a_tag)?;
        commit_of(root, &object).map_err(|_| not_a_tag())
    }

    /// The bytes of blob `oid`, through the one batch reader.
    fn blob(&mut self, oid: &str) -> Result<Vec<u8>, String> {
        let root = self.root;
        match self.reader.get_or_insert_with(|| BlobReader::start(root)) {
            Ok(r) => r.read(oid),
            Err(e) => Err(e.clone()),
        }
    }

    /// The target path a symbolic-link blob holds.
    fn link_target(&mut self, oid: &str) -> String {
        if let Some(t) = self.links.get(oid) {
            return t.clone();
        }
        let t = self
            .blob(oid)
            .map(|b| {
                String::from_utf8_lossy(&b)
                    .trim_end_matches('\n')
                    .to_string()
            })
            .unwrap_or_default();
        self.links.insert(oid.to_string(), t.clone());
        t
    }

    /// (project name, card sources) of the `rivet.yaml` in blob
    /// `oid`, read as plain YAML so an older config shape still yields them.
    fn config(&mut self, oid: &str) -> (String, Vec<(String, Readings)>) {
        if let Some(c) = self.configs.get(oid) {
            return c.clone();
        }
        let bytes = self.blob(oid).ok();
        let text = bytes.map(|b| String::from_utf8_lossy(&b).to_string());
        let c = (|| {
            let Some(text) = text else {
                return (String::new(), Vec::new());
            };
            // As the loader reads it, then as plain YAML for an older shape.
            if let Ok(cfg) = rivet_yaml::from_str::<crate::model::ProjectConfig>(&text) {
                let sources = cfg
                    .sources
                    .iter()
                    .filter(|s| is_card_format(&s.format))
                    .map(|s| (trim_source(&s.path), Readings::of_format(&s.format)))
                    .collect();
                return (cfg.project.name, sources);
            }
            let Ok(v) = rivet_yaml::from_str::<rivet_yaml::Value>(&text) else {
                return (String::new(), Vec::new());
            };
            // Any scalar's text, as a String field reads it (`name: 2024`).
            let name = v
                .get("project")
                .and_then(|p| p.get("name"))
                .map(scalar_text)
                .unwrap_or_default();
            let sources = match v.get("sources") {
                Some(rivet_yaml::Value::Sequence(list)) => list
                    .iter()
                    .filter_map(|s| {
                        let format = s.get("format").and_then(|f| f.as_str())?;
                        if !is_card_format(format) {
                            return None;
                        }
                        // Any scalar's text, as the loader reads `path: 2026`.
                        let path = s.get("path").map(scalar_text)?;
                        (!path.is_empty())
                            .then(|| (trim_source(&path), Readings::of_format(format)))
                    })
                    .collect(),
                _ => Vec::new(),
            };
            (name, sources)
        })();
        self.configs.insert(oid.to_string(), c.clone());
        c
    }

    /// Every freeze any tag records, whatever the card's type or state now,
    /// and wherever the project sat in the repository then. At each tag the
    /// whole tree is listed once; the project's sources there are today's
    /// sources, plus those of every `rivet.yaml` at the project's current
    /// path or naming this project; every file the loader would load from
    /// them is parsed (each blob once), and each artifact whose `frozen`
    /// block names that tag is a recorded freeze. Anything that cannot be
    /// read is returned as an error rather than skipped, so the check fails
    /// closed.
    fn recorded(&mut self) -> (Vec<Recorded>, Vec<String>) {
        let mut out: Vec<Recorded> = Vec::new();
        let mut errors: Vec<String> = Vec::new();
        let (top, prefix) = match self.repo() {
            Ok(Some(r)) => r,
            Ok(None) => return (out, errors),
            Err(e) => {
                errors.push(format!(
                    "cannot read the git repository, so recorded freezes cannot be checked: {e}"
                ));
                return (out, errors);
            }
        };
        let tags = match self.tags() {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!(
                    "cannot list the repository's tags, so recorded freezes cannot be checked: {e}"
                ));
                return (out, errors);
            }
        };
        // The config must be committed: older tags are read through the
        // rivet.yaml committed with them.
        // With no tags there is nothing recorded to find through it.
        let config = self.root.join("rivet.yaml");
        if !tags.is_empty() && config.exists() && !config_committed(self.root, &top) {
            errors.push(
                "`rivet.yaml` (or the file it links to) is not committed in this repository, so the \
                 sources it names cannot be found at earlier tags and recorded freezes cannot be \
                 checked; commit it"
                    .to_string(),
            );
        }
        let mut seen_errors: Vec<String> = Vec::new();
        // Copies of a frozen card held at a tag other than the one its
        // block names: (tag, blob, path, id, block, digests).
        let mut copies: Vec<(String, String, String, String, Frozen, Vec<String>)> = Vec::new();
        let tag_names: Vec<String> = tags.iter().map(|(t, _)| t.clone()).collect();
        let tag_objects = tags.clone();
        // The files each tag's project loaded: (tag, object, [(blob, path)]).
        let mut held: Vec<HeldFiles> = Vec::new();
        for (tag, object) in tags {
            let (found, errs) = self.freezes_in(&top, &prefix, &object, &tag, true);
            held.push((tag.clone(), object.clone(), self.loaded.clone()));
            for (oid, path, with) in self.loaded.clone() {
                let Ok(bytes) = self.blob(&oid) else {
                    continue;
                };
                let Ok(text) = String::from_utf8(bytes) else {
                    continue;
                };
                if !text.contains(FROZEN_FIELD) && !text.contains('\\') {
                    continue;
                }
                for (id, block, digests) in freeze_copies(&text, with) {
                    if block.tag != tag {
                        copies.push((tag.clone(), oid.clone(), path.clone(), id, block, digests));
                    }
                }
            }
            for (key, e) in errs {
                if !seen_errors.contains(&key) {
                    seen_errors.push(key);
                    errors.push(e);
                }
            }
            for (id, f) in found {
                let r = Recorded { id, frozen: f };
                if r.frozen.tag == tag && !out.contains(&r) {
                    out.push(r);
                }
            }
        }
        // A copy at another tag of a card frozen at the tag its block names
        // must be that freeze: the same block and the recorded digest.
        // A block naming an existing tag that recorded no such freeze is a
        // freeze that never was; one naming a tag not yet made waits for it.
        for (tag, oid, path, id, block, digests) in copies {
            let key = (id.as_str(), block.tag.as_str());
            let recorded = out
                .iter()
                .find(|r| (r.id.as_str(), r.frozen.tag.as_str()) == key);
            let changed = match recorded {
                Some(r) => block != r.frozen || !digests.contains(&r.frozen.card_sha256),
                None => tag_names.contains(&block.tag),
            };
            if changed {
                let key = format!("copy {oid} {id}");
                if !seen_errors.contains(&key) {
                    seen_errors.push(key);
                    errors.push(format!(
                        "`{path}` at tag `{tag}` holds {id}, frozen at tag `{}`, changed since its freeze; \
                         a frozen card is never edited",
                        block.tag
                    ));
                }
            }
        }
        // A tag after a freeze holds that card in its card sources only as
        // the freeze: one entry in all, with its block (none removed or
        // renamed) and the recorded digest. A tag comes after a freeze when
        // its commit descends from the freeze's tag, or when its own history
        // holds the freeze in a file that held it at the freeze's tag (the
        // freeze reached it by a squash or a rebase, which makes a commit
        // that does not descend from the tag). Any other tag may hold the
        // draft from before the freeze. A tag git cannot place (one naming
        // a tree) is reported only when it holds a copy that is not the
        // freeze.
        enum Place {
            After,
            Unrelated,
            Unplaced(String),
        }
        type Placed = Result<bool, String>;
        // The files that held each freeze at its own tag.
        let mut freeze_paths: Vec<Vec<String>> = Vec::new();
        for r in &out {
            let mut paths: Vec<String> = Vec::new();
            for (t, _, files) in &held {
                if *t != r.frozen.tag {
                    continue;
                }
                // Only the block is compared here, so any reading will do.
                for (oid, path, _) in files {
                    let holds = self
                        .blob(oid)
                        .ok()
                        .and_then(|b| String::from_utf8(b).ok())
                        .is_some_and(|text| {
                            freeze_copies(&text, Readings::BOTH)
                                .iter()
                                .any(|(id, block, _)| (id, block) == (&r.id, &r.frozen))
                        });
                    if holds && !paths.contains(path) {
                        paths.push(path.clone());
                    }
                }
            }
            freeze_paths.push(paths);
        }
        let root = self.root;
        // Whether the freeze of `r` reached `object` other than by descent:
        // a commit in its history holds the card with the recorded block in
        // a file that held the freeze (a squash or a rebase keeps the path),
        // and the freeze's tag does not descend from `object` (a tag the
        // freeze's tag descends from comes before it, whatever its history
        // holds). A digest quoted elsewhere (a report, another artifact,
        // another project) is no freeze.
        let reached = |object: &str, r: &Recorded, paths: &[String]| -> Placed {
            let before = tag_objects
                .iter()
                .find(|(t, _)| *t == r.frozen.tag)
                .is_some_and(|(_, at)| {
                    git(root, &["merge-base", "--is-ancestor", object, at]).is_ok()
                });
            if before {
                return Ok(false);
            }
            // No file held the freeze at its tag: nothing to search.
            if paths.is_empty() {
                return Ok(false);
            }
            let mut args: Vec<String> = vec![
                "log".to_string(),
                "--format=%H".to_string(),
                format!("-S{}", r.frozen.card_sha256),
                object.to_string(),
                "--".to_string(),
            ];
            args.extend(paths.iter().map(|p| format!(":(top,literal){p}")));
            let argv: Vec<&str> = args.iter().map(String::as_str).collect();
            let commits = git(root, &argv)?;
            Ok(String::from_utf8_lossy(&commits).lines().any(|c| {
                paths.iter().any(|p| {
                    git(root, &["show", &format!("{c}:{p}")])
                        .ok()
                        .and_then(|b| String::from_utf8(b).ok())
                        .is_some_and(|t| {
                            freeze_copies(&t, Readings::BOTH)
                                .iter()
                                .any(|(id, block, _)| (id, block) == (&r.id, &r.frozen))
                        })
                })
            }))
        };
        let mut reached_cache: Vec<((String, String, String), Placed)> = Vec::new();
        let mut descends: Vec<((String, String), Placed)> = Vec::new();
        for (tag, object, loaded) in &held {
            let after: Vec<(usize, &Recorded, Place)> = out
                .iter()
                .enumerate()
                .filter(|(_, r)| r.frozen.tag != *tag)
                .filter_map(|(i, r)| {
                    let (_, at) = tag_objects.iter().find(|(t, _)| *t == r.frozen.tag)?;
                    let pair = (at.clone(), object.clone());
                    let placed = match descends.iter().find(|(p, _)| *p == pair) {
                        Some((_, d)) => d.clone(),
                        None => {
                            let d = match git(
                                self.root,
                                &["merge-base", "--is-ancestor", at, object],
                            ) {
                                Ok(_) => Ok(true),
                                Err(e) if e.is_empty() => Ok(false),
                                Err(e) => Err(e),
                            };
                            descends.push((pair, d.clone()));
                            d
                        }
                    };
                    Some(match placed {
                        Ok(true) => (i, r, Place::After),
                        Ok(false) => (i, r, Place::Unrelated),
                        Err(e) => (i, r, Place::Unplaced(e)),
                    })
                })
                .collect();
            if after.is_empty() {
                continue;
            }
            // Each frozen card's entries at this tag, file by file:
            // (blob, path, entries, intact).
            let mut copies_at: Vec<Vec<(&str, &str, usize, bool)>> = vec![Vec::new(); after.len()];
            for (oid, path, with) in loaded {
                let Ok(bytes) = self.blob(oid) else {
                    continue;
                };
                let Ok(text) = String::from_utf8(bytes) else {
                    continue;
                };
                // An id is written as its text, or escaped inside a
                // double-quoted scalar, which needs a backslash.
                if !text.contains('\\')
                    && !after.iter().any(|(_, r, _)| text.contains(r.id.as_str()))
                {
                    continue;
                }
                let readings = card_readings(&text, *with);
                for (k, (_, r, _)) in after.iter().enumerate() {
                    let mine: Vec<&Artifact> = readings.iter().filter(|a| a.id == r.id).collect();
                    if mine.is_empty() {
                        continue;
                    }
                    // A card is one entry: a second one beside the freeze is
                    // an edited copy the loader may keep. The entry is read
                    // as the tag's project loads it; a file two sources
                    // load in different formats is read both ways, and
                    // either reading that is the freeze will do.
                    let entries = entries_for(&text, &r.id);
                    let intact = entries <= 1
                        && mine.iter().any(|a| {
                            a.fields
                                .get(FROZEN_FIELD)
                                .and_then(recorded_freeze)
                                .as_ref()
                                == Some(&r.frozen)
                                && card_digest(a) == r.frozen.card_sha256
                        });
                    copies_at[k].push((oid.as_str(), path.as_str(), entries, intact));
                }
            }
            for (k, (i, r, place)) in after.iter().enumerate() {
                let copies = &copies_at[k];
                let changed: Vec<&(&str, &str, usize, bool)> =
                    copies.iter().filter(|c| !c.3).collect();
                let total: usize = copies.iter().map(|c| c.2).sum();
                // Gone from the card sources, or kept intact in more than
                // one file.
                let absent = copies.is_empty();
                let spread = changed.is_empty() && total > 1;
                if changed.is_empty() && !absent && !spread {
                    continue;
                }
                let comes_after = match place {
                    Place::After => Ok(true),
                    Place::Unrelated => {
                        let key = (object.clone(), r.id.clone(), r.frozen.tag.clone());
                        match reached_cache.iter().find(|(k, _)| *k == key) {
                            Some((_, f)) => f.clone(),
                            None => {
                                let f = reached(object, r, &freeze_paths[*i]);
                                reached_cache.push((key, f.clone()));
                                f
                            }
                        }
                    }
                    Place::Unplaced(e) => {
                        for (oid, path, _, _) in &changed {
                            let key = format!("copy {oid} {}", r.id);
                            if seen_errors.contains(&key) {
                                continue;
                            }
                            seen_errors.push(key);
                            errors.push(format!(
                                "cannot tell whether tag `{tag}` comes after tag `{}`, so its copy of {} in `{path}`, \
                                 which is not the freeze, cannot be checked: {e}",
                                r.frozen.tag, r.id
                            ));
                        }
                        continue;
                    }
                };
                match comes_after {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(e) => {
                        let key = format!("history {object} {}", r.id);
                        if !seen_errors.contains(&key) {
                            seen_errors.push(key);
                            errors.push(format!(
                                "cannot read the history of tag `{tag}`, so whether it comes after tag `{}`, \
                                 where {} was frozen, cannot be checked: {e}",
                                r.frozen.tag, r.id
                            ));
                        }
                        continue;
                    }
                }
                for (oid, path, entries, _) in &changed {
                    let key = format!("copy {oid} {}", r.id);
                    if seen_errors.contains(&key) {
                        continue;
                    }
                    seen_errors.push(key);
                    errors.push(if *entries > 1 {
                        format!(
                            "`{path}` at tag `{tag}` holds {entries} entries for {}, frozen at tag `{}`; \
                             a card is one entry, and a frozen card is never edited",
                            r.id, r.frozen.tag
                        )
                    } else {
                        format!(
                            "`{path}` at tag `{tag}` holds {}, frozen at tag `{}`, changed since its freeze; \
                             a frozen card is never edited",
                            r.id, r.frozen.tag
                        )
                    });
                }
                // A frozen card stays, and one moved to another kind of
                // source is out of this scan's sight.
                if absent {
                    let key = format!("absent {object} {}", r.id);
                    if !seen_errors.contains(&key) {
                        seen_errors.push(key);
                        errors.push(format!(
                            "tag `{tag}` comes after tag `{}`, where {} was frozen, and its card sources do not \
                             hold {}; a frozen card stays where freezes are checked",
                            r.frozen.tag, r.id, r.id
                        ));
                    }
                }
                if spread {
                    let key = format!("spread {object} {}", r.id);
                    if !seen_errors.contains(&key) {
                        seen_errors.push(key);
                        let paths: Vec<String> =
                            copies.iter().map(|c| format!("`{}`", c.1)).collect();
                        errors.push(format!(
                            "tag `{tag}` holds {total} entries for {} in its card sources ({}), frozen at tag `{}`; \
                             a card is one entry, and a frozen card is never edited",
                            r.id,
                            paths.join(", "),
                            r.frozen.tag
                        ));
                    }
                }
            }
        }
        (out, errors)
    }
}

impl TagScan<'_> {
    /// Whether the freeze of card `id` is found in the tree of `commit`
    /// (its tag's) through the config committed there alone, without
    /// today's sources: only then does the record survive a later move of
    /// the sources. `None` when the repository cannot be read (reported
    /// elsewhere).
    fn found_through_tag_config(
        &mut self,
        commit: &str,
        tag: &str,
        id: &str,
        frozen: &Frozen,
    ) -> Option<bool> {
        let Ok(Some((top, prefix))) = self.repo() else {
            return None;
        };
        let (found, _) = self.freezes_in(&top, &prefix, commit, tag, false);
        Some(found.iter().any(|(i, f)| i == id && f == frozen))
    }

    /// Whether card `id` already carried a `frozen` block in any parent of
    /// `commit` (every parent, so a merge cannot bring a freeze in from a
    /// side branch), in whatever file of the project's sources it sat
    /// there: then the tag was moved past the freeze commit (or re-frozen).
    fn frozen_before(&mut self, commit: &str, id: &str) -> Result<bool, String> {
        let Ok(Some((top, prefix))) = self.repo() else {
            return Ok(false);
        };
        let spec = format!("{commit}^@");
        let Ok(out) = git(self.root, &["rev-parse", &spec]) else {
            return Ok(false); // root commit
        };
        let parents: Vec<String> = String::from_utf8_lossy(&out)
            .lines()
            .map(|l| l.trim().to_string())
            .collect();
        for p in &parents {
            let (found, errors) = self.freezes_in(&top, &prefix, p, p, true);
            if found.iter().any(|(i, _)| i == id) {
                return Ok(true);
            }
            // A parent whose files cannot be read could hold the freeze.
            if let Some((_, e)) = errors.first() {
                return Err(e.clone());
            }
        }
        Ok(false)
    }

    /// Every (id, frozen block) in the files the loader would load for this
    /// project from the tree of `object` (a tagged commit, or a parent),
    /// and what could not be read there. The project's sources there are
    /// today's, plus those of every `rivet.yaml` at the project's current
    /// path or naming this project; with no such config in the tree, the
    /// whole tree is read, and a file outside today's sources that does not
    /// parse is skipped (the loader read no config there to load it from).
    fn freezes_in(
        &mut self,
        top: &Path,
        prefix: &str,
        object: &str,
        label: &str,
        with_today: bool,
    ) -> TreeFreezes {
        let tag = label;
        let mut found: Vec<(String, Frozen)> = Vec::new();
        // (key, message): a file that does not parse is keyed by its blob,
        // so each version is reported once however many tags reach it.
        let mut errors: Vec<(String, String)> = Vec::new();
        let today: Vec<String> = if with_today {
            self.scope
                .sources
                .iter()
                .map(|s| join_path(prefix, &source_in_repo(self.root, s)))
                .collect()
        } else {
            Vec::new()
        };
        // Each source's reading: (path, readings, named by a config at this
        // tag). A config at the tag decides how the files it names are read.
        let mut formats: Vec<(String, Readings, bool)> = if with_today {
            self.scope
                .sources
                .iter()
                .map(|s| {
                    let r = self.readings.get(s).copied();
                    let path = join_path(prefix, &source_in_repo(self.root, s));
                    (path, r.unwrap_or(Readings::BOTH), false)
                })
                .collect()
        } else {
            Vec::new()
        };
        let top_canon = top.canonicalize().unwrap_or_else(|_| top.to_path_buf());
        let listing = self
            .listings
            .entry(object.to_string())
            .or_insert_with(|| list_tree(top, object))
            .clone();
        let entries = match listing {
            Ok(e) => e,
            Err(e) => {
                let m = format!(
                    "cannot list the tree at tag `{tag}`, so its freezes cannot be checked: {e}"
                );
                errors.push((m.clone(), m));
                return (found, errors);
            }
        };
        // A link target in the tree: relative to the link's directory, or
        // absolute under the repository top; `None` outside the repository.
        let in_tree = |dir: &str, target: &str| -> Option<String> {
            if Path::new(target).is_absolute() {
                resolved(Path::new(target))
                    .strip_prefix(&top_canon)
                    .ok()
                    .map(|rel| join_path("", &rel.to_string_lossy()))
            } else {
                Some(join_path(dir, target))
            }
        };
        let mut sources = today.clone();
        let mut configured = false;
        let any_config = entries.iter().any(|(_, p, _)| {
            p.rsplit('/')
                .next()
                .is_some_and(|f| f.eq_ignore_ascii_case("rivet.yaml"))
        });
        let by_path: BTreeMap<&str, (&str, bool)> = entries
            .iter()
            .map(|(oid, path, link)| (path.as_str(), (oid.as_str(), *link)))
            .collect();
        for (oid, path, link) in &entries {
            // The config file's name in any case, as a case-insensitive
            // filesystem opens `Rivet.yaml` for `rivet.yaml`.
            let (dir, file) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
            if !file.eq_ignore_ascii_case("rivet.yaml") {
                continue;
            }
            // A linked rivet.yaml is read through its target; its
            // sources are still relative to the link's directory, where
            // the project is loaded from.
            let mut blob = oid.clone();
            let mut at = path.clone();
            let mut is_link = *link;
            for _ in 0..16 {
                if !is_link {
                    break;
                }
                let here = at.rsplit_once('/').map_or("", |(d, _)| d).to_string();
                let Some(target) = in_tree(&here, &self.link_target(&blob)) else {
                    break;
                };
                match by_path.get(target.as_str()) {
                    Some((o, l)) => {
                        blob = o.to_string();
                        is_link = *l;
                        at = target;
                    }
                    None => break,
                }
            }
            if is_link {
                // A link out of the tree, dangling, or a cycle. At the
                // project's own path that hides the sources it named.
                if dir == prefix {
                    let m = format!(
                        "`{path}` at tag `{tag}` is a link that cannot be followed within the repository, \
                         so the sources it names cannot be read; link it by a relative path to a committed file"
                    );
                    errors.push((m.clone(), m));
                }
                continue;
            }
            let (name, srcs) = self.config(&blob);
            let ours = dir == prefix
                || (!self.scope.project_name.is_empty() && name == self.scope.project_name);
            if ours {
                configured = true;
                for (s, reading) in srcs {
                    // An absolute path names a place on the machine
                    // that committed it: under the repository it is
                    // read from there; elsewhere it cannot be read.
                    let full = if Path::new(&s).is_absolute() {
                        match in_tree("", &s) {
                            Some(rel) => rel,
                            None => {
                                let m = format!(
                                    "source `{s}` in `{path}` at tag `{tag}` is an absolute path outside the repository, \
                                     so the freezes in it cannot be checked"
                                );
                                errors.push((m.clone(), m));
                                continue;
                            }
                        }
                    } else {
                        join_path(dir, &s)
                    };
                    formats.push((full.clone(), reading, true));
                    if !sources.contains(&full) {
                        sources.push(full);
                    }
                }
            }
        }
        // No rivet.yaml at all in the tree (a config that was not
        // committed, or a tag from before the repository used rivet): read
        // it whole. With another project's config there, its freezes are
        // not this project's, so only the sources above are read.
        let configured = configured || any_config;
        if !configured && !sources.iter().any(|s| s == ".") {
            sources.push(".".to_string());
            // Read whole for want of a config, which names no format: a
            // file a known source also loads keeps that source's reading.
            formats.push((".".to_string(), Readings::NONE, false));
        }
        // A non-ASCII source matching nothing in the tree may differ
        // from git's path only in Unicode normalization (é as one code
        // point or as e and a combining mark), which a filesystem can
        // ignore. Tree paths that agree with it outside their non-ASCII
        // letters are read as well: reading more files than the loader
        // did only adds files to check.
        for source in sources.clone() {
            if source.is_ascii()
                || entries
                    .iter()
                    .any(|(_, p, _)| under(std::slice::from_ref(&source), p))
            {
                continue;
            }
            let depth = source.split('/').count();
            let want = ascii_skeleton(&source);
            for (_, p, _) in &entries {
                let prefix: Vec<&str> = p.split('/').take(depth).collect();
                if prefix.len() < depth {
                    continue;
                }
                let prefix = prefix.join("/");
                if !prefix.is_ascii()
                    && ascii_skeleton(&prefix) == want
                    && !sources.contains(&prefix)
                {
                    let (r, by_config) = readings_under(&formats, &source);
                    formats.push((prefix.clone(), r, by_config));
                    sources.push(prefix);
                }
            }
        }
        // The loader follows symbolic links; the tree stores a link as
        // its target path. A link under the sources adds its target, a
        // file or a directory, until nothing new is reached.
        for _ in 0..16 {
            let mut grew = false;
            for (oid, path, link) in &entries {
                if !*link || !under(&sources, path) {
                    continue;
                }
                let target = self.link_target(oid);
                let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
                let Some(full) = in_tree(dir, &target) else {
                    // A link out of the repository to a file the loader does
                    // not read (not .yaml or .yml) hides nothing.
                    let local = if Path::new(&target).is_absolute() {
                        PathBuf::from(&target)
                    } else {
                        top.join(dir).join(&target)
                    };
                    let yaml = |p: &Path| p.extension().is_some_and(|e| e == "yaml" || e == "yml");
                    if local.is_file() && !yaml(&local) && !yaml(Path::new(path.as_str())) {
                        continue;
                    }
                    let m = format!(
                        "`{path}` at tag `{tag}` links to `{target}`, outside the repository, \
                         so the freezes behind it cannot be checked"
                    );
                    errors.push((m.clone(), m));
                    continue;
                };
                if !sources.contains(&full) {
                    let (r, by_config) = readings_under(&formats, path);
                    formats.push((full.clone(), r, by_config));
                    sources.push(full);
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let mut loaded = Vec::new();
        for (oid, path, link) in &entries {
            if *link || !loaded_from(&sources, path) {
                continue;
            }
            loaded.push((oid.clone(), path.clone(), readings_loading(&formats, path)));
            if !self.blobs.contains_key(oid) {
                let parsed = self.blob(oid).and_then(|b| frozen_in_bytes(&b));
                self.blobs.insert(oid.clone(), parsed);
            }
            match self.blobs.get(oid) {
                Some(Ok(f)) => found.extend(f.iter().cloned()),
                Some(Err(e)) if configured || loaded_from(&today, path) => errors.push((
                    oid.clone(),
                    format!(
                        "`{path}` at tag `{tag}` does not parse, so the freezes in it cannot be checked: {e}"
                    ),
                )),
                _ => {}
            }
        }
        self.loaded = loaded;
        (found, errors)
    }

    /// Every entry for card `id` the project loads at `commit`, as `rivet
    /// validate` would load that tree: checked out, its config, schemas and
    /// sources read by the real loaders, from where the project sits today.
    /// `Ok(None)` outside a repository.
    fn project_entries_at(
        &mut self,
        commit: &str,
        id: &str,
    ) -> Result<Option<Vec<Artifact>>, String> {
        let Ok(Some((top, prefix))) = self.repo() else {
            return Ok(None);
        };
        let listing = self
            .listings
            .entry(commit.to_string())
            .or_insert_with(|| list_tree(&top, commit))
            .clone()?;
        // The project sits where it sits today: a frozen card is read at
        // its tag from its current path, so a project that moved since
        // already fails that read.
        let here = listing.iter().any(|(_, path, _)| {
            let (d, file) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
            d == prefix && file.eq_ignore_ascii_case("rivet.yaml")
        });
        if !here {
            return Err("its tree holds no rivet.yaml where the project is today".to_string());
        }
        let dir = prefix.clone();
        if !self.trees.contains_key(commit) {
            let tmp = temp_tree()?;
            self.write_tree(&listing, &top, &tmp.0.join("tree"))?;
            self.trees.insert(commit.to_string(), tmp);
        }
        let tree = self
            .trees
            .get(commit)
            .map(|t| t.0.join("tree"))
            .ok_or_else(|| "the tag's copy went missing".to_string())?;
        let project = if dir.is_empty() {
            tree.clone()
        } else {
            tree.join(&dir)
        };
        let top_canon = top.canonicalize().unwrap_or_else(|_| top.clone());
        let schemas_dir = self.schemas_dir.clone();
        project_entries(&project, id, &top_canon, &tree, schemas_dir.as_deref())?
            .map(Some)
            .ok_or_else(|| "its rivet.yaml does not load as a project config".to_string())
    }

    /// The tree `listing` describes, written under `tree` from git's raw
    /// blobs: no filter (LFS, ident, eol) runs, nothing is fetched, and the
    /// repository is not touched. A symbolic link stays inside the
    /// checkout: an absolute target under the repository points to the
    /// same path in the checkout, and a link out of it is not written (the
    /// loader reads nothing through it; the tag scan reports it).
    fn write_tree(&mut self, listing: &[Entry], top: &Path, tree: &Path) -> Result<(), String> {
        let top_canon = top.canonicalize().unwrap_or_else(|_| top.to_path_buf());
        std::fs::create_dir_all(tree)
            .map_err(|e| format!("cannot write {}: {e}", tree.display()))?;
        let tree_canon = tree
            .canonicalize()
            .map_err(|e| format!("cannot read {}: {e}", tree.display()))?;
        for (oid, path, link) in listing {
            // A crafted tree object can name `..`, `.git` or an absolute
            // path, which git's own checkout refuses: so does this.
            if !safe_tree_path(path) {
                return Err(format!("the tree holds an unsafe path `{path}`"));
            }
            let dest = tree.join(path);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("cannot write {}: {e}", parent.display()))?;
                // Never write through a link written earlier.
                let inside = parent
                    .canonicalize()
                    .is_ok_and(|p| p.starts_with(&tree_canon));
                if !inside {
                    return Err(format!("`{path}` at the tag lies outside the tree"));
                }
            }
            let bytes = self.blob(oid)?;
            if !*link {
                // create_new: an existing entry (a link) is never followed.
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&dest)
                    .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
                f.write_all(&bytes)
                    .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
                continue;
            }
            let target = String::from_utf8_lossy(&bytes).to_string();
            let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
            let inside = if Path::new(&target).is_absolute() {
                resolved(Path::new(&target))
                    .strip_prefix(&top_canon)
                    .ok()
                    .map(|rel| join_path("", &rel.to_string_lossy()))
            } else {
                Some(join_path(dir, &target))
            };
            // Out of the checkout: not written.
            let Some(inside) = inside.filter(|p| !p.split('/').any(|c| c == "..")) else {
                continue;
            };
            #[cfg(unix)]
            std::os::unix::fs::symlink(tree.join(&inside), &dest)
                .map_err(|e| format!("cannot write {}: {e}", dest.display()))?;
            #[cfg(not(unix))]
            let _ = inside;
        }
        Ok(())
    }
}

/// Whether a tree entry's path is a plain relative path: no empty, `.`,
/// `..` or `.git` component (in any case), no backslash, no NUL.
fn safe_tree_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && p.split('/').all(|c| {
            !c.is_empty()
                && c != "."
                && c != ".."
                && !c.eq_ignore_ascii_case(".git")
                && !c.contains('\\')
                && !c.contains('\0')
        })
}

/// Whether the project's rivet.yaml is committed: tracked itself, and,
/// when it is a link, its target is a tracked file in the repository.
fn config_committed(root: &Path, top: &Path) -> bool {
    let tracked = |dir: &Path, rel: &str| {
        let spec = format!(":(icase){rel}");
        git(dir, &["ls-files", "--error-unmatch", "--", &spec]).is_ok()
    };
    if !tracked(root, "rivet.yaml") {
        return false;
    }
    let config = root.join("rivet.yaml");
    let is_link = std::fs::symlink_metadata(&config).is_ok_and(|m| m.file_type().is_symlink());
    if !is_link {
        return true;
    }
    let top = top.canonicalize().unwrap_or_else(|_| top.to_path_buf());
    match config.canonicalize().ok().and_then(|t| {
        t.strip_prefix(&top)
            .ok()
            .map(|r| r.to_string_lossy().to_string())
    }) {
        Some(rel) => tracked(&top, &rel),
        None => false,
    }
}

/// Whether the project's rivet.yaml is committed and unchanged since the
/// last commit (its link target too). No rivet.yaml on disk: nothing to
/// check.
fn config_clean(root: &Path, top: &Path) -> bool {
    let config = root.join("rivet.yaml");
    if !config.exists() {
        return true;
    }
    if !config_committed(root, top) {
        return false;
    }
    let mut paths = vec![config.clone()];
    if let Ok(t) = config.canonicalize() {
        paths.push(t);
    }
    paths.iter().all(|p| {
        let Some(p) = p.to_str() else {
            return false;
        };
        git(root, &["status", "--porcelain", "--", p]).is_ok_and(|out| out.is_empty())
    })
}

/// `path` with its longest existing ancestor resolved (`/var` is
/// `/private/var` on macOS), the rest kept as written: a path that no
/// longer exists still compares with the repository's resolved top.
fn resolved(path: &Path) -> PathBuf {
    for base in path.ancestors() {
        if let Ok(c) = base.canonicalize() {
            let rest = path.strip_prefix(base).unwrap_or(Path::new(""));
            return c.join(rest);
        }
    }
    path.to_path_buf()
}

/// `Err` when the repository is a shallow clone: its history stops early,
/// so a freeze in a commit it lacks cannot be seen.
fn full_history(root: &Path) -> Result<(), String> {
    let out = git(root, &["rev-parse", "--is-shallow-repository"])?;
    if String::from_utf8_lossy(&out).trim() == "false" {
        Ok(())
    } else {
        Err(
            "the repository is a shallow clone, so its history is incomplete; \
             fetch the full history (for actions/checkout, fetch-depth: 0)"
                .to_string(),
        )
    }
}

/// Whether git's error says the directory is in no repository at all, as
/// opposed to a repository git cannot read.
fn outside_any_repository(git_error: &str) -> bool {
    git_error.contains("not a git repository (or any of the parent directories)")
}

/// Every blob in the tree of `object`, with its path from the repository
/// top, NUL-separated so no path is quoted.
fn list_tree(top: &Path, object: &str) -> Result<Vec<Entry>, String> {
    let out = git(top, &["ls-tree", "-r", "-z", "--full-tree", object])?;
    Ok(out
        .split(|b| *b == 0)
        .filter(|e| !e.is_empty())
        .filter_map(|e| {
            let e = String::from_utf8_lossy(e);
            let (meta, path) = e.split_once('\t')?;
            let mut m = meta.split(' ');
            let (mode, kind, oid) = (m.next()?, m.next()?, m.next()?);
            (kind == "blob").then(|| (oid.to_string(), path.to_string(), mode == "120000"))
        })
        .collect())
}

/// Whether the loader would read `path` from one of `sources` (paths from
/// the repository top): a file source whatever its extension, or a
/// `.yaml`/`.yml` file anywhere under a directory source.
/// Paths are compared case-folded: on a filesystem that ignores case, a
/// source spelled `Artifacts` loads the tree's `artifacts/`. Reading more
/// files than the loader did only adds files to check.
fn loaded_from(sources: &[String], path: &str) -> bool {
    let path = path.to_lowercase();
    let yaml = path.ends_with(".yaml") || path.ends_with(".yml");
    sources.iter().any(|s| {
        let s = s.to_lowercase();
        path == s || (yaml && (s == "." || path.starts_with(&format!("{s}/"))))
    })
}

/// Whether `path` is one of `sources` or lies under one, whatever its
/// extension (case-folded, as `loaded_from`).
fn under(sources: &[String], path: &str) -> bool {
    let path = path.to_lowercase();
    sources.iter().any(|s| {
        let s = s.to_lowercase();
        path == s || s == "." || path.starts_with(&format!("{s}/"))
    })
}

/// The readings of the sources `path` lies under, and whether a config at
/// the tag named any of them: what a link target or a respelled source
/// reached from there is read with.
fn readings_under(formats: &[(String, Readings, bool)], path: &str) -> (Readings, bool) {
    formats
        .iter()
        .filter(|(s, _, _)| under(std::slice::from_ref(s), path))
        .fold((Readings::NONE, false), |(r, c), (_, fr, fc)| {
            (r.or(*fr), c || *fc)
        })
}

/// How the project at a tag reads a loaded file: through the sources a
/// config at the tag names for it, else through the others that load it,
/// else both ways.
fn readings_loading(formats: &[(String, Readings, bool)], path: &str) -> Readings {
    let by = |configured: bool| {
        formats
            .iter()
            .filter(|(s, _, c)| *c == configured && loaded_from(std::slice::from_ref(s), path))
            .fold(Readings::NONE, |r, (_, fr, _)| r.or(*fr))
    };
    let named = by(true);
    if named != Readings::NONE {
        return named;
    }
    by(false).or_both()
}

/// A path's ASCII letters, case-folded, with every non-ASCII character and
/// any letter a combining mark follows left out: the same for a name in
/// either Unicode normalization (NFC `é`, NFD `e` + U+0301).
fn ascii_skeleton(path: &str) -> String {
    let combining = |c: char| matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F);
    let chars: Vec<char> = path.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        let marked = chars.get(i + 1).is_some_and(|n| combining(*n));
        if c.is_ascii() && !marked {
            out.push(c.to_ascii_lowercase());
        }
    }
    out
}

/// `dir/path` from the repository top, with `.` and `..` resolved
/// lexically (`proj/../shared` is `shared`); `.` is the top.
fn join_path(dir: &str, path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in dir.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|p| *p != "..") {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            p => parts.push(p),
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// A YAML scalar's text, as a `String` field reads it; empty for a
/// mapping, a sequence or null.
fn scalar_text(v: &rivet_yaml::Value) -> String {
    match v {
        rivet_yaml::Value::String(s) => s.clone(),
        rivet_yaml::Value::Null
        | rivet_yaml::Value::Mapping(_)
        | rivet_yaml::Value::Sequence(_) => String::new(),
        other => rivet_yaml::to_string(other)
            .map(|t| t.trim_end().to_string())
            .unwrap_or_default(),
    }
}

/// Every artifact with a `frozen` block in a file's bytes, or why it does
/// not parse.
fn frozen_in_bytes(bytes: &[u8]) -> Result<Vec<(String, Frozen)>, String> {
    let text = String::from_utf8_lossy(bytes);
    // A `frozen` key is spelled `frozen` in the text, or escaped inside a
    // double-quoted key, which needs a backslash; an alias needs its anchor,
    // which holds the text too. A file with neither holds no freeze, so it
    // is not parsed, and cannot fail.
    if !text.contains(FROZEN_FIELD) && !text.contains('\\') {
        return Ok(Vec::new());
    }
    // Both card loaders' readings: the generic loader lets `fields:` win
    // over a top-level key, the stpa-yaml loader the later key; a freeze
    // either one loads is recorded.
    let mut found = generic_freezes(&text)?;
    if let Some(schema) = card_schema() {
        for a in crate::yaml_hir::extract_schema_driven(&text, schema, None)
            .artifacts
            .into_iter()
            .map(|sa| sa.artifact)
            .filter(|a| a.artifact_type == CARD_TYPE)
        {
            if let Some(f) = a.fields.get(FROZEN_FIELD).and_then(recorded_freeze) {
                let entry = (a.id, f);
                if !found.contains(&entry) {
                    found.push(entry);
                }
            }
        }
    }
    Ok(found)
}

/// The artifacts of a file as the loaders in `with` read it: the generic
/// loader, and the schema-driven (stpa-yaml) reading.
fn card_readings(text: &str, with: Readings) -> Vec<Artifact> {
    let mut readings: Vec<Artifact> = Vec::new();
    if with.generic {
        readings
            .extend(crate::formats::generic::parse_generic_yaml(text, None).unwrap_or_default());
    }
    if let Some(schema) = card_schema().filter(|_| with.stpa) {
        readings.extend(
            crate::yaml_hir::extract_schema_driven(text, schema, None)
                .artifacts
                .into_iter()
                .map(|sa| sa.artifact),
        );
    }
    readings
}

/// Every card in a file that carries a `frozen` block naming a tag (a
/// malformed block included), with the digests the readings in `with` give:
/// (id, block, digests).
fn freeze_copies(text: &str, with: Readings) -> Vec<(String, Frozen, Vec<String>)> {
    let readings = card_readings(text, with);
    let mut out: Vec<(String, Frozen, Vec<String>)> = Vec::new();
    for a in readings.iter().filter(|a| a.artifact_type == CARD_TYPE) {
        let Some(f) = a.fields.get(FROZEN_FIELD).and_then(recorded_freeze) else {
            continue;
        };
        let d = card_digest(a);
        match out.iter_mut().find(|(i, g, _)| *i == a.id && *g == f) {
            Some(entry) => entry.2.push(d),
            None => out.push((a.id.clone(), f, vec![d])),
        }
    }
    out
}

/// The freezes in a file as the generic loader reads it, or as plain YAML.
fn generic_freezes(text: &str) -> Result<Vec<(String, Frozen)>, String> {
    // As the generic loader reads it first: ids keep their text (`0x1F`),
    // and a repeated key in a map field is accepted, as there.
    if let Ok(arts) = crate::formats::generic::parse_generic_yaml(text, None) {
        return Ok(arts
            .into_iter()
            .filter(|a| a.artifact_type == CARD_TYPE)
            .filter_map(|a| {
                let f = a.fields.get(FROZEN_FIELD).and_then(recorded_freeze)?;
                Some((a.id, f))
            })
            .collect());
    }
    // Otherwise as plain YAML: the stpa-yaml loader also takes the items of
    // a top-level `artifacts:` list, beside other sections. YAML without
    // that list (bindings.yaml, feature-model.yaml, a near-miss
    // `requirements:` key) holds no card, as the loaders skip it. A file
    // that is not YAML at all could still have held a freeze: an error.
    let v: rivet_yaml::Value = rivet_yaml::from_str(text).map_err(|e| e.to_string())?;
    let Some(rivet_yaml::Value::Sequence(items)) = v.get("artifacts") else {
        return Ok(Vec::new());
    };
    // A card's `frozen` is under `fields:`, or a top-level key of the item
    // (the loaders merge it into fields; `fields:` wins).
    Ok(items
        .iter()
        .filter(|item| item.get("type").map(scalar_text).as_deref() == Some(CARD_TYPE))
        .filter_map(|item| {
            let id = item.get("id").map(scalar_text)?;
            let block = item
                .get("fields")
                .and_then(|f| f.get(FROZEN_FIELD))
                .or_else(|| item.get(FROZEN_FIELD))?;
            recorded_freeze(block).map(|f| (id, f))
        })
        .collect())
}

/// A source path as the repository names it, relative to `root`: `./` and
/// trailing slashes dropped, and a symlinked directory resolved to its
/// target, since git stores the link, not the files behind it.
fn source_in_repo(root: &Path, source: &str) -> String {
    if let (Ok(r), Ok(p)) = (root.canonicalize(), root.join(source).canonicalize()) {
        if let Ok(rel) = p.strip_prefix(&r) {
            let s = rel.to_string_lossy().to_string();
            return if s.is_empty() { ".".to_string() } else { s };
        }
    }
    trim_source(source)
}

/// `./` and trailing slashes dropped; the empty path is `.`.
fn trim_source(source: &str) -> String {
    let t = source.trim_start_matches("./").trim_end_matches('/');
    if t.is_empty() {
        ".".to_string()
    } else {
        t.to_string()
    }
}

/// Which card loaders read a file: the generic one, the stpa-yaml one
/// (which keeps a scalar such as `-1` as its text), or both when the format
/// is not known. A card is compared through the loader its source uses, not
/// whichever reading happens to match (REQ-430 round-34 finding 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Readings {
    pub generic: bool,
    pub stpa: bool,
}

impl Readings {
    pub const BOTH: Readings = Readings {
        generic: true,
        stpa: true,
    };
    const NONE: Readings = Readings {
        generic: false,
        stpa: false,
    };

    /// The reading of a card source declared with `format`.
    fn of_format(format: &str) -> Readings {
        Readings {
            generic: format != "stpa-yaml",
            stpa: format == "stpa-yaml",
        }
    }

    fn or(self, other: Readings) -> Readings {
        Readings {
            generic: self.generic || other.generic,
            stpa: self.stpa || other.stpa,
        }
    }

    /// `self`, or both readings when nothing named the file's format.
    fn or_both(self) -> Readings {
        if self == Readings::NONE {
            Readings::BOTH
        } else {
            self
        }
    }
}

/// The source formats whose loaders read an `artifacts:` list, so an
/// experiment card can live there.
fn is_card_format(format: &str) -> bool {
    matches!(format, "generic" | "generic-yaml" | "stpa-yaml")
}

/// The paths of a project's card sources (generic-yaml and stpa-yaml),
/// where experiment cards live: the scope of the freeze scan at each tag.
/// A card loaded from any other source is an error.
pub fn card_sources(sources: &[crate::model::SourceConfig]) -> Vec<String> {
    sources
        .iter()
        .filter(|s| is_card_format(&s.format))
        .map(|s| s.path.clone())
        .collect()
}

/// The reading of each card source path, merged when a path is declared
/// with more than one format.
fn card_source_readings(sources: &[crate::model::SourceConfig]) -> BTreeMap<String, Readings> {
    let mut out: BTreeMap<String, Readings> = BTreeMap::new();
    for s in sources.iter().filter(|s| is_card_format(&s.format)) {
        let r = Readings::of_format(&s.format);
        let e = out.entry(s.path.clone()).or_insert(Readings::NONE);
        *e = e.or(r);
    }
    out
}

/// `path` relative to `root` (for `git show <rev>:./<rel>`).
fn relative_to(root: &Path, path: &Path) -> PathBuf {
    // Canonical first: a card reached through a symlinked source directory
    // is committed under the link's target.
    if let (Ok(cr), Ok(cp)) = (root.canonicalize(), path.canonicalize()) {
        if let Ok(r) = cp.strip_prefix(&cr) {
            return r.to_path_buf();
        }
    }
    if let Ok(r) = path.strip_prefix(root) {
        return r.to_path_buf();
    }
    path.to_path_buf()
}

/// The judge script's digest, line endings normalized (CRLF read as LF):
/// git's `core.autocrlf` checks a script out with either, and a freeze
/// must hold on every checkout.
pub fn judge_digest(bytes: &[u8]) -> String {
    let mut lf = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            i += 1;
            continue;
        }
        lf.push(bytes[i]);
        i += 1;
    }
    sha256_hex(&lf)
}

fn judge_of_file(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read(root.join(rel))
        .map(|b| judge_digest(&b))
        .map_err(|e| format!("cannot read `{rel}`: {e}"))
}

/// A file's sha256 as it is, and with CRLF read as LF: a checkout with
/// `core.autocrlf` changes the line endings of a committed text file, and
/// either digest names the same file.
fn digests_of_file(root: &Path, rel: &str) -> Result<[String; 2], String> {
    std::fs::read(root.join(rel))
        .map(|b| [sha256_hex(&b), judge_digest(&b)])
        .map_err(|e| format!("cannot read `{rel}`: {e}"))
}

fn diag(sev: Severity, id: &str, rule: &str, msg: String) -> Diagnostic {
    Diagnostic::new(sev, Some(id.to_string()), rule, msg)
}

/// Check every experiment card and verdict. `project_root` is where judge,
/// held-out and evidence paths resolve and where git runs.
///
/// `scope` is `Some` when the project loads the `experiment` schema and the
/// store holds the whole project (not a baseline or variant view). Only
/// then are the repository's tags read for recorded freezes (one tree
/// listing per tagged commit, each changed file parsed once), so a project
/// without experiments pays nothing.
pub fn validate_experiments<'a>(
    artifacts: impl IntoIterator<Item = &'a Artifact>,
    project_root: &Path,
    scope: Option<&ExperimentScope>,
) -> Vec<Diagnostic> {
    validate_experiments_with_schemas(artifacts, project_root, scope, None)
}

/// [`validate_experiments`], loading a frozen card's tag with the schemas
/// directory this run uses (`--schemas`, else the project's or the
/// binary's), so the tag load and the working-tree run read the same
/// schemas. `None` resolves it from the tag's own tree.
pub fn validate_experiments_with_schemas<'a>(
    artifacts: impl IntoIterator<Item = &'a Artifact>,
    project_root: &Path,
    scope: Option<&ExperimentScope>,
    schemas_dir: Option<&Path>,
) -> Vec<Diagnostic> {
    check_experiments(artifacts, project_root, scope, schemas_dir, BTreeMap::new())
}

/// [`validate_experiments_with_schemas`], reading a card at another tag the
/// way the loader of its source's declared format reads it. `sources` are
/// the project's sources as loaded today; a tag's own `rivet.yaml` decides
/// for the files it names. Without them (the functions above), a card is
/// accepted under either card loader's reading.
pub fn validate_experiments_by_source_format<'a>(
    artifacts: impl IntoIterator<Item = &'a Artifact>,
    project_root: &Path,
    scope: Option<&ExperimentScope>,
    schemas_dir: Option<&Path>,
    sources: &[crate::model::SourceConfig],
) -> Vec<Diagnostic> {
    check_experiments(
        artifacts,
        project_root,
        scope,
        schemas_dir,
        card_source_readings(sources),
    )
}

fn check_experiments<'a>(
    artifacts: impl IntoIterator<Item = &'a Artifact>,
    project_root: &Path,
    scope: Option<&ExperimentScope>,
    schemas_dir: Option<&Path>,
    readings: BTreeMap<String, Readings>,
) -> Vec<Diagnostic> {
    let all: Vec<&Artifact> = artifacts.into_iter().collect();
    let cards: BTreeMap<&str, &Artifact> = all
        .iter()
        .filter(|a| a.artifact_type == CARD_TYPE)
        .map(|a| (a.id.as_str(), *a))
        .collect();
    let mut out = Vec::new();
    // Card id -> its frozen tag's commit, computed once per card.
    let mut tag_commits: BTreeMap<&str, Result<String, String>> = BTreeMap::new();
    let mut scan = TagScan::new(project_root, scope.unwrap_or(&ExperimentScope::default()));
    scan.schemas_dir = schemas_dir.map(Path::to_path_buf);
    scan.readings = readings;
    if scope.is_some_and(|s| s.project_name.trim().is_empty()) {
        out.push(Diagnostic::new(
            Severity::Error,
            None,
            RULE_CARD,
            "`project.name` is empty: a project that loads the experiment schema is found at \
             earlier tags by its path or its name, so it needs a name"
                .to_string(),
        ));
    }

    for a in all
        .iter()
        .filter(|a| a.artifact_type == CARD_TYPE || a.artifact_type == VERDICT_TYPE)
    {
        if a.id.contains(':') {
            out.push(Diagnostic::new(
                Severity::Error,
                None,
                RULE_CARD,
                format!(
                    "{}: an experiment card or verdict id cannot contain `:`, which marks an external artifact",
                    a.id
                ),
            ));
        }
    }
    for (id, card) in &cards {
        if let Some(scope) = scope {
            // A card with no source file (a reqif source sets none) is not
            // in a card source either.
            let held = card
                .source_file
                .as_deref()
                .is_some_and(|src| scope.holds(project_root, src));
            if !held {
                out.push(diag(
                    Severity::Error,
                    id,
                    RULE_CARD,
                    format!(
                        "experiment card in `{}`, which is not in a generic-yaml or stpa-yaml source; \
                         cards live there, where recorded freezes are checked",
                        card.source_file
                            .as_deref()
                            .map_or("a source with no file".into(), |src| relative_to(project_root, src)
                                .display()
                                .to_string())
                    ),
                ));
            }
        }
        for p in card_problems(card) {
            out.push(diag(
                Severity::Error,
                id,
                RULE_CARD,
                format!("experiment card: {p}"),
            ));
        }
        // One entry per card in its file: overlapping sources keep one of
        // two and report no duplicate id, so an edited copy beside a frozen
        // card would pass unseen.
        if let Some(src) = card.source_file.as_deref() {
            if let Ok(text) = std::fs::read_to_string(src) {
                let n = entries_for(&text, id);
                if n > 1 {
                    out.push(diag(
                        Severity::Error,
                        id,
                        RULE_FROZEN,
                        format!(
                            "{id} has {n} entries in `{}`; a card is one entry",
                            relative_to(project_root, src).display()
                        ),
                    ));
                }
            }
        }
        let frozen = match frozen_of(card) {
            Ok(Some(f)) => f,
            Ok(None) => continue,
            Err(e) => {
                out.push(diag(
                    Severity::Error,
                    id,
                    RULE_FROZEN,
                    format!("frozen card: {e}"),
                ));
                continue;
            }
        };
        let commit = scan.commit(&frozen.tag);
        tag_commits.insert(id, commit.clone());
        if let (Some(_), Ok(c)) = (scope, &commit) {
            if scan.found_through_tag_config(c, &frozen.tag, id, &frozen) == Some(false) {
                out.push(diag(
                    Severity::Error,
                    id,
                    RULE_FROZEN,
                    format!(
                        "the freeze is not where the rivet.yaml committed at tag `{}` loads cards from, \
                         so it would be lost once the sources move; commit rivet.yaml with the freeze",
                        frozen.tag
                    ),
                ));
            }
        }
        out.extend(check_frozen(card, &frozen, commit, project_root, &mut scan));
    }

    // Every freeze a tag records must still be there, unchanged, on an
    // experiment-card of that id: a removed `frozen` block, a second freeze
    // under another tag, a changed type and a removed card are all seen.
    if scope.is_some() {
        let by_id: BTreeMap<&str, &Artifact> = all.iter().map(|a| (a.id.as_str(), *a)).collect();
        let (recorded, unreadable) = scan.recorded();
        for m in unreadable {
            out.push(Diagnostic::new(Severity::Error, None, RULE_FROZEN, m));
        }
        for r in recorded {
            let id = r.id.as_str();
            let tag = &r.frozen.tag;
            let problem = match by_id.get(id) {
                None => Some(format!(
                    "{id} was frozen at tag `{tag}` and is no longer in the project; \
                     a frozen card stays, and a follow-up is a new card that supersedes it"
                )),
                Some(a) if a.artifact_type != CARD_TYPE => Some(format!(
                    "{id} was frozen at tag `{tag}` as an {CARD_TYPE} and is now a {}; \
                     a frozen card is never edited",
                    a.artifact_type
                )),
                Some(a) if frozen_of(a).ok().flatten().as_ref() != Some(&r.frozen) => {
                    Some(format!(
                        "{id} was frozen at tag `{tag}`, and the card no longer carries that freeze; \
                     a frozen card is never edited or re-frozen: write a new card that supersedes it"
                    ))
                }
                Some(_) => None,
            };
            if let Some(m) = problem {
                out.push(diag(Severity::Error, id, RULE_FROZEN, m));
            }
        }
    }

    for (id, card) in &cards {
        for target in card.links_of_type("supersedes") {
            match cards.get(target.as_str()) {
                Some(old) if matches!(frozen_of(old), Ok(Some(_))) => {}
                Some(_) => out.push(diag(
                    Severity::Error,
                    id,
                    RULE_CARD,
                    format!(
                        "supersedes {target}, which is not frozen; only a frozen card is superseded"
                    ),
                )),
                // A missing target is also a broken link; any other (an
                // external's card) is not frozen here. A partial view may
                // leave the card out.
                None if scope.is_none() => {}
                None => out.push(diag(
                    Severity::Error,
                    id,
                    RULE_CARD,
                    format!(
                        "supersedes {target}, which is not an experiment card of this project; \
                         only a card frozen here is superseded"
                    ),
                )),
            }
        }
    }

    for v in all.iter().filter(|a| a.artifact_type == VERDICT_TYPE) {
        out.extend(check_verdict(
            v,
            &cards,
            &tag_commits,
            project_root,
            scope.is_some(),
        ));
    }
    // Validate drops a diagnostic keyed to an id with `:` as an external
    // artifact's; the artifacts here are this project's (the caller leaves
    // out declared externals), so their diagnostics are kept unkeyed.
    for d in &mut out {
        if let Some(id) = d.artifact_id.take_if(|id| id.contains(':')) {
            d.message = format!("{id}: {}", d.message);
        }
    }
    out
}

fn check_frozen(
    card: &Artifact,
    frozen: &Frozen,
    commit: Result<String, String>,
    root: &Path,
    scan: &mut TagScan<'_>,
) -> Vec<Diagnostic> {
    let id = card.id.as_str();
    let mut out = Vec::new();
    let mut err = |m: String| out.push(diag(Severity::Error, id, RULE_FROZEN, m));

    if card_digest(card) != frozen.card_sha256 {
        err(format!(
            "frozen card was changed after `rivet experiment freeze` (digest {} != frozen {}); \
             a frozen card is never edited: write a new card that supersedes it",
            card_digest(card),
            frozen.card_sha256
        ));
    }
    let commit = match commit {
        Ok(c) => c,
        Err(e) => {
            // A freeze not committed yet has no tag yet: the commit rivet
            // prints comes first, then the tag.
            let committed = card.source_file.as_deref().is_some_and(|src| {
                file_at(root, "HEAD", &relative_to(root, src)).is_ok_and(|b| {
                    readings_of(&String::from_utf8_lossy(&b), id, Readings::BOTH)
                        .iter()
                        .any(|a| frozen_of(a).ok().flatten().as_ref() == Some(frozen))
                })
            });
            if committed {
                out.push(diag(
                    Severity::Error,
                    id,
                    RULE_FROZEN,
                    format!("frozen tag `{}`: {e}", frozen.tag),
                ));
            } else {
                out.push(diag(
                    Severity::Warning,
                    id,
                    RULE_FROZEN,
                    format!(
                        "frozen for tag `{}`, which does not exist yet: commit the freeze, then tag that commit",
                        frozen.tag
                    ),
                ));
            }
            return out;
        }
    };
    match card.source_file.as_deref() {
        None => err("frozen card has no source file to compare at the tag".to_string()),
        Some(src) => {
            let rel = relative_to(root, src);
            let at_tag = file_at(root, &commit, &rel)
                .map_err(|e| {
                    format!(
                        "cannot read `{}` at tag `{}`: {e}",
                        rel.display(),
                        frozen.tag
                    )
                })
                .and_then(|b| {
                    let text = String::from_utf8_lossy(&b).to_string();
                    // Only whether the card is there: the comparison below
                    // loads the project at the tag through its own loaders.
                    let readings = readings_of(&text, &card.id, Readings::BOTH);
                    if !readings.is_empty() {
                        return Ok(readings);
                    }
                    Err(match artifacts_in(&text) {
                        Err(e) => format!(
                            "`{}` at tag `{}` does not parse: {e}",
                            rel.display(),
                            frozen.tag
                        ),
                        Ok(_) => format!(
                            "the card is not in `{}` at tag `{}`; a frozen card stays in the file it was frozen in",
                            rel.display(),
                            frozen.tag
                        ),
                    })
                });
            match at_tag {
                Err(e) => err(e),
                Ok(_) => {
                    // The card as the project loads it at the tag, through the
                    // real loaders and every source: exactly one entry, and it
                    // is the frozen card.
                    match scan.project_entries_at(&commit, &card.id) {
                        Err(e) => err(format!(
                            "the project at tag `{}` cannot be loaded, so the card there cannot be checked: {e}",
                            frozen.tag
                        )),
                        Ok(Some(entries)) => {
                            if entries.len() > 1 {
                                err(format!(
                                    "{} has {} entries in the files loaded at tag `{}`; a card is one entry",
                                    card.id,
                                    entries.len(),
                                    frozen.tag
                                ));
                            }
                            // The store keeps the last entry it loads.
                            match entries.last() {
                                None => err(format!(
                                    "the card is not in the project as loaded at tag `{}`; the tag was made from another version of the card",
                                    frozen.tag
                                )),
                                Some(t) => {
                                    if card_digest(t) != frozen.card_sha256 {
                                        err(format!(
                                            "the card at tag `{}` does not match the frozen digest; the tag was made from another version of the card",
                                            frozen.tag
                                        ));
                                    }
                                    if frozen_of(t).ok().flatten().as_ref() != Some(frozen) {
                                        err(format!(
                                            "the frozen block differs from the one at tag `{}`; a card is frozen once",
                                            frozen.tag
                                        ));
                                    }
                                }
                            }
                        }
                        // Outside a repository: no tag holds anything.
                        Ok(None) => {}
                    }
                    if let Err(e) = full_history(root) {
                        err(format!(
                            "whether the card was frozen before tag `{}` cannot be checked: {e}",
                            frozen.tag
                        ));
                    } else {
                        match scan.frozen_before(&commit, &card.id) {
                            Ok(false) => {}
                            Ok(true) => err(format!(
                                "tag `{}` is not on the commit that froze the card (the card was already frozen in its parent); \
                                 a card is frozen once, and the tag goes on the freeze commit",
                                frozen.tag
                            )),
                            Err(e) => err(format!(
                                "whether the card was frozen before tag `{}` cannot be checked: {e}",
                                frozen.tag
                            )),
                        }
                    }
                }
            }
        }
    }
    if let Some(judge) = path_in(card, "judge") {
        match file_through_links(root, &commit, &judge) {
            Ok(b) if judge_digest(&b) == frozen.judge_sha256 => {}
            Ok(_) => err(format!(
                "judge `{judge}` at tag `{}` does not match judge-sha256",
                frozen.tag
            )),
            Err(e) => err(format!(
                "cannot read judge `{judge}` at tag `{}`: {e}",
                frozen.tag
            )),
        }
        match judge_of_file(root, &judge) {
            Ok(h) if h == frozen.judge_sha256 => {}
            Ok(_) => err(format!("judge `{judge}` was changed after freezing")),
            Err(e) => err(e),
        }
    }
    if let Some(held) = card.fields.get("held-out") {
        if let (Some(p), Some(want)) = (
            held.get("path").and_then(|v| v.as_str()),
            held.get("sha256").and_then(|v| v.as_str()),
        ) {
            match digests_of_file(root, p) {
                Ok(h) if h.contains(&want.to_string()) => {}
                Ok(_) => err(format!("held-out `{p}` does not match its sha256")),
                Err(e) => err(e),
            }
        }
    }
    out
}

fn check_verdict(
    v: &Artifact,
    cards: &BTreeMap<&str, &Artifact>,
    tag_commits: &BTreeMap<&str, Result<String, String>>,
    root: &Path,
    whole: bool,
) -> Vec<Diagnostic> {
    let id = v.id.as_str();
    let mut out = Vec::new();
    let mut err = |m: String| out.push(diag(Severity::Error, id, RULE_VERDICT, m));

    // The checked fields do not vary by variant: an overlay would carry a
    // value these checks never read.
    for (variant, fields) in &v.fields_per_variant {
        for key in ["verdict", "run-commit", "judge-output", "evidence"] {
            if fields.contains_key(key) {
                err(format!(
                    "`fields-per-variant.{variant}` sets `{key}`; a verdict's {key} does not vary by variant"
                ));
            }
        }
    }
    // The value as written: `keep ` with a trailing space is not `keep`.
    match v.fields.get("verdict").and_then(|x| x.as_str()) {
        Some("keep" | "tie" | "inconclusive" | "invalid") => {}
        other => err(format!(
            "`verdict` is {}; it is one of keep, tie, inconclusive, invalid",
            other.map_or("missing".to_string(), |o| format!("`{o}`"))
        )),
    }
    for (field, entry) in files_of(v) {
        match entry {
            Err(e) => err(format!("`{field}`: {e}")),
            Ok((p, want)) => match digests_of_file(root, &p) {
                Ok(h) if h.contains(&want) => {}
                Ok(_) => err(format!("`{field}` file `{p}` does not match its sha256")),
                Err(e) => err(format!("`{field}`: {e}")),
            },
        }
    }

    let targets = v.links_of_type("judges");
    // A schema on disk may relax the cardinality either way; a verdict still
    // judges one card, the one whose tag its runs came from.
    let Some(card_id) = targets.first() else {
        err("judges no card; a verdict judges exactly one".to_string());
        return out;
    };
    if targets.len() > 1 {
        err(format!(
            "judges {} cards; a verdict judges exactly one",
            targets.len()
        ));
        return out;
    }
    let Some(card) = cards.get(card_id.as_str()) else {
        // A partial view (a baseline) may leave the card out: not checked.
        if !whole {
            return out;
        }
        // A missing target is a broken link; any other (an external's card,
        // or not a card) cannot be checked against this repository's tags.
        err(format!(
            "judges {card_id}, which is not an experiment card of this project; \
             a verdict judges a card frozen here"
        ));
        return out;
    };
    let frozen = match frozen_of(card) {
        Ok(Some(f)) => f,
        _ => {
            err(format!(
                "judges {card_id}, which is not frozen; a verdict needs a card frozen with `rivet experiment freeze`"
            ));
            return out;
        }
    };
    let Some(run) = text_field(v, "run-commit") else {
        err("`run-commit` is missing".to_string());
        return out;
    };
    let Some(Ok(tagged)) = tag_commits.get(card_id.as_str()) else {
        err(format!(
            "the tag `{}` of {card_id} names no commit",
            frozen.tag
        ));
        return out;
    };
    if !is_full_sha(run) {
        err(format!(
            "run-commit `{run}` is not a full commit sha; name the commit the runs were made from, not a ref or a short sha"
        ));
        return out;
    }
    match commit_of(root, run) {
        Ok(c) if c != run => err(format!(
            "run-commit `{run}` is not a commit (it peels to {c}); name the commit itself"
        )),
        Ok(c) if &c == tagged => {}
        Ok(c) => err(format!(
            "run-commit {c} is not the commit of {card_id}'s frozen tag `{}` ({tagged}); only runs from the tag count",
            frozen.tag
        )),
        Err(e) => err(format!("run-commit: {e}")),
    }
    out
}

/// A full SHA-1 (40) or SHA-256 (64) commit id in lowercase hex.
fn is_full_sha(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

type FileEntry = Result<(String, String), String>;

/// The `{path, sha256}` entries a verdict names: judge-output, then evidence.
fn files_of(v: &Artifact) -> Vec<(&'static str, FileEntry)> {
    let pair = |m: &rivet_yaml::Value| -> FileEntry {
        let p = m.get("path").and_then(|x| x.as_str());
        let s = m.get("sha256").and_then(|x| x.as_str());
        match (p, s) {
            (Some(p), Some(s)) => Ok((p.to_string(), s.to_string())),
            _ => Err("each entry needs a `path` and a `sha256` string".to_string()),
        }
    };
    let mut out = Vec::new();
    // Reported here, not left to the schema: a schema on disk may make it
    // optional, and a verdict without the judge's output proves nothing.
    match v.fields.get("judge-output") {
        Some(j) => out.push(("judge-output", pair(j))),
        None => out.push(("judge-output", Err("is missing".to_string()))),
    }
    match v.fields.get("evidence").and_then(|e| e.as_sequence()) {
        Some(seq) if !seq.is_empty() => {
            for e in seq {
                out.push(("evidence", pair(e)));
            }
        }
        _ => out.push(("evidence", Err("lists no run evidence".to_string()))),
    }
    out
}

/// Whether `written` holds card `id` with exactly the digest and frozen block
/// a freeze meant to write.
fn round_trips(written: &str, id: &str, frozen: &Frozen) -> bool {
    readings_of(written, id, Readings::BOTH).iter().any(|a| {
        card_digest(a) == frozen.card_sha256 && frozen_of(a).ok().flatten().as_ref() == Some(frozen)
    })
}

/// The embedded common and experiment schemas, for reading a file as the
/// stpa-yaml loader does.
fn card_schema() -> Option<&'static crate::schema::Schema> {
    static SCHEMA: std::sync::OnceLock<Option<crate::schema::Schema>> = std::sync::OnceLock::new();
    SCHEMA
        .get_or_init(|| {
            let common = crate::embedded::load_embedded_schema("common").ok()?;
            let experiment = crate::embedded::load_embedded_schema("experiment").ok()?;
            Some(crate::schema::Schema::merge(&[common, experiment]))
        })
        .as_ref()
}

/// How many entries for `id` a file holds, by either loader's reading.
fn entries_for(text: &str, id: &str) -> usize {
    let generic = artifacts_in(text)
        .map(|a| a.iter().filter(|a| a.id == id).count())
        .unwrap_or(0);
    let cst = card_schema().map_or(0, |schema| {
        crate::yaml_hir::extract_schema_driven(text, schema, None)
            .artifacts
            .iter()
            .filter(|sa| sa.artifact.id == id)
            .count()
    });
    generic.max(cst)
}

/// Card `id` in a file's text as the card loaders in `with` read it: the
/// generic loader, and the stpa-yaml loader, which keeps a scalar such as
/// `-1` or `0x1F` as its text. Where the card is compared with its freeze,
/// `with` is the reading of the source that loads the file, so an edit
/// only the other loader would read as the freeze is still an edit.
fn readings_of(text: &str, id: &str, with: Readings) -> Vec<Artifact> {
    let [generic, stpa] = readings_by_loader(text, id);
    [generic.filter(|_| with.generic), stpa.filter(|_| with.stpa)]
        .into_iter()
        .flatten()
        .collect()
}

/// Card `id` as [the generic loader, the stpa-yaml loader] read it.
fn readings_by_loader(text: &str, id: &str) -> [Option<Artifact>; 2] {
    // Exactly as the generic loader reads a file: the whole file, strictly
    // (an unknown top-level key fails it), not just its `artifacts:` list.
    let generic = crate::formats::generic::parse_generic_yaml(text, None)
        .ok()
        .and_then(|arts| arts.into_iter().find(|a| a.id == id));
    let stpa = card_schema().and_then(|schema| {
        crate::yaml_hir::extract_schema_driven(text, schema, None)
            .artifacts
            .into_iter()
            .map(|sa| sa.artifact)
            .find(|a| a.id == id)
    });
    [generic, stpa]
}

/// The result of a freeze: what was written into the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeOutcome {
    pub frozen: Frozen,
}

/// A git tag name we accept: no leading `-` or `refs/`, no whitespace or
/// ref-special characters.
fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && !tag.starts_with('-')
        && !tag.starts_with("refs/")
        && !tag.contains("..")
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
}

/// Freeze `id` in `file`: refuse a card that is already frozen, incomplete or
/// whose tag already exists, or that a tag records as frozen before (read
/// within `scope`); set status `approved`, write the `frozen` block,
/// then re-read the file and confirm the digest matches. On a mismatch the
/// file is restored and an error returned. Creating the tag is left to the
/// user.
pub fn freeze_card_in_file(
    id: &str,
    tag: &str,
    file: &Path,
    store: &crate::store::Store,
    schema: &crate::schema::Schema,
    project_root: &Path,
    scope: &ExperimentScope,
) -> Result<FreezeOutcome, Error> {
    let fail = |m: String| Error::Validation(m);
    let card = store
        .get(id)
        .ok_or_else(|| fail(format!("no artifact `{id}`")))?;
    if card.artifact_type != CARD_TYPE {
        return Err(fail(format!(
            "`{id}` is a {}, not an {CARD_TYPE}",
            card.artifact_type
        )));
    }
    if id.contains(':') {
        return Err(fail(format!(
            "`{id}` cannot be frozen: a card id cannot contain `:`, which marks an external artifact"
        )));
    }
    if card.fields.contains_key(FROZEN_FIELD) {
        return Err(fail(format!(
            "`{id}` is already frozen; a frozen card is never re-frozen: write a new card that supersedes it"
        )));
    }
    if !scope.holds(project_root, file) {
        return Err(fail(format!(
            "`{id}` is in {}, which is not in a generic-yaml or stpa-yaml source; \
             a card is frozen only where recorded freezes are checked",
            file.display()
        )));
    }
    if scope.project_name.trim().is_empty() {
        return Err(fail(format!(
            "`{id}` cannot be frozen while `project.name` is empty: the project is found at \
             earlier tags by its path or its name"
        )));
    }
    let mut scan = TagScan::new(project_root, scope);
    if let Ok(Some((top, _))) = scan.repo() {
        if !config_clean(project_root, &top) {
            return Err(fail(format!(
                "`{id}` cannot be frozen while `rivet.yaml` (or the file it links to) is not committed \
                 as it is: a freeze is found later through the config committed with its tag; commit it first"
            )));
        }
    }
    let (recorded, unreadable) = scan.recorded();
    if !unreadable.is_empty() {
        return Err(fail(format!(
            "`{id}` cannot be frozen while an earlier freeze could be hidden: {}",
            unreadable.join("; ")
        )));
    }
    if let Some(earlier) = recorded.into_iter().find(|r| r.id == id) {
        return Err(fail(format!(
            "`{id}` was frozen at tag `{}`; a frozen card is never re-frozen: write a new card that supersedes it",
            earlier.frozen.tag
        )));
    }
    let problems = card_problems(card);
    if !problems.is_empty() {
        return Err(fail(format!(
            "`{id}` cannot be frozen: {}",
            problems.join("; ")
        )));
    }
    // freeze sets the card approved, and an approved artifact without a
    // description warns; adding one later would edit the frozen card.
    if card
        .description
        .as_deref()
        .is_none_or(|d| d.trim().is_empty())
    {
        return Err(fail(format!(
            "`{id}` cannot be frozen without a description: freeze sets it approved, \
             and a description added later would edit the frozen card"
        )));
    }
    if !valid_tag(tag) {
        return Err(fail(format!("`{tag}` is not an accepted tag name")));
    }
    if card.links_of_type("informs").is_empty() {
        return Err(fail(format!(
            "`{id}` cannot be frozen without an `informs` link: the schema requires one, \
             and adding it later would edit the frozen card"
        )));
    }
    // A name git itself refuses (`x.lock`, `a//b`) could never be tagged.
    let tag_ref = format!("refs/tags/{tag}");
    if git(project_root, &["check-ref-format", &tag_ref]).is_err() {
        return Err(fail(format!("`{tag}` is not a tag name git accepts")));
    }
    // A tag named like a directory of an existing tag (`exp/1` beside
    // `exp`), or an existing tag below this name, cannot be created.
    let mut prefix = String::new();
    for part in tag.split('/') {
        if !prefix.is_empty() {
            let r = format!("refs/tags/{prefix}");
            if git(project_root, &["rev-parse", "--verify", "--quiet", &r]).is_ok() {
                return Err(fail(format!(
                    "tag `{tag}` cannot be created beside the existing tag `{prefix}`"
                )));
            }
            prefix.push('/');
        }
        prefix.push_str(part);
    }
    let below = format!("refs/tags/{tag}/");
    if git(project_root, &["for-each-ref", "--count=1", &below]).is_ok_and(|o| !o.is_empty()) {
        return Err(fail(format!(
            "tag `{tag}` cannot be created: tags already exist below `{tag}/`"
        )));
    }
    // Only a tag counts (a branch of that name is no tag, as in validate).
    if git(
        project_root,
        &["rev-parse", "--verify", "--quiet", &tag_ref],
    )
    .is_ok()
    {
        return Err(fail(format!(
            "tag `{tag}` already exists; freeze names a new tag, created after the freeze is committed"
        )));
    }
    let judge = path_in(card, "judge").unwrap_or_default();
    let judge_sha256 = judge_of_file(project_root, &judge).map_err(fail)?;
    // What the freeze commit will hold: the judge at HEAD, read through
    // links as validate reads it at the tag. An untracked, modified or
    // staged judge, or one linked to a file git does not hold, differs.
    let at_head = file_through_links(project_root, "HEAD", &judge)
        .is_ok_and(|b| judge_digest(&b) == judge_sha256);
    if !at_head {
        return Err(fail(format!(
            "`{id}` cannot be frozen while judge `{judge}` is not committed as it is: \
             the tag must hold the judge the freeze hashes; commit it first"
        )));
    }

    let mut approved = card.clone();
    approved.status = Some("approved".to_string());
    let frozen = Frozen {
        tag: tag.to_string(),
        card_sha256: card_digest(&approved),
        judge_sha256,
    };

    let original = std::fs::read_to_string(file)
        .map_err(|e| fail(format!("cannot read {}: {e}", file.display())))?;
    if readings_of(&original, id, Readings::BOTH).is_empty() {
        return Err(fail(format!(
            "`{id}` cannot be frozen: the experiment checks read cards from an `artifacts:` list, \
             and {} holds it elsewhere (a custom section)",
            file.display()
        )));
    }
    let params = crate::mutate::ModifyParams {
        set_status: Some("approved".to_string()),
        set_fields: vec![(
            FROZEN_FIELD.to_string(),
            format!(
                "{{tag: \"{}\", card-sha256: \"{}\", judge-sha256: \"{}\"}}",
                frozen.tag, frozen.card_sha256, frozen.judge_sha256
            ),
        )],
        ..Default::default()
    };
    crate::mutate::modify_artifact_in_file(id, &params, file, store, schema)?;

    // Re-read what was written: the digest must survive the round trip.
    let written = std::fs::read_to_string(file)
        .map_err(|e| fail(format!("cannot re-read {}: {e}", file.display())))?;
    if !round_trips(&written, id, &frozen) {
        let _ = std::fs::write(file, original);
        return Err(fail(format!(
            "freezing `{id}` did not round-trip (the written card does not match its digest); the file was restored"
        )));
    }
    Ok(FreezeOutcome { frozen })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: &str = r#"artifacts:
  - id: EXP-1
    type: experiment-card
    title: Does the cache help
    description: Measures validate time with and without the cache.
    status: draft
    fields:
      question: Does caching cut validate time?
      prediction: The cached arm is at least 20% faster on every seed.
      arms:
        - {id: base, description: no cache, config: base.toml}
        - {id: cache, description: cache on, config: cache.toml}
      seeds: [1, 2]
      metric: wall-ms
      acceptance-rule: cache arm at least 20% faster on all seeds
      kill-rule: stop if either arm crashes twice
      judge: {path: judge.sh}
    links:
      - type: informs
        target: REQ-1
"#;

    struct Repo {
        dir: tempfile::TempDir,
    }

    impl Repo {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let r = Repo { dir };
            r.git(&["init", "-q"]);
            r.git(&["config", "user.email", "t@t"]);
            r.git(&["config", "user.name", "t"]);
            r.git(&["config", "commit.gpgsign", "false"]);
            r.git(&["config", "tag.gpgsign", "false"]);
            r.write("judge.sh", "#!/bin/sh\necho keep\n");
            r.write("cards.yaml", CARD);
            // A committed config naming the cards' source, as a project's
            // does: a tree with no rivet.yaml at all is read whole, which
            // would mask what a test checks, and a freeze must be found
            // through the config committed with its tag.
            r.write(
                "rivet.yaml",
                "project:\n  name: p\nsources:\n  - path: .\n    format: generic-yaml\n",
            );
            r
        }
        fn root(&self) -> &Path {
            self.dir.path()
        }
        fn git(&self, args: &[&str]) -> String {
            let o = Command::new("git")
                .args(args)
                .current_dir(self.root())
                .output()
                .unwrap();
            assert!(
                o.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&o.stderr)
            );
            String::from_utf8_lossy(&o.stdout).trim().to_string()
        }
        fn write(&self, p: &str, s: &str) {
            std::fs::write(self.root().join(p), s).unwrap();
        }
        fn commit(&self, msg: &str) -> String {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-qm", msg]);
            self.git(&["rev-parse", "HEAD"])
        }
        fn load(&self) -> Vec<Artifact> {
            let mut out = Vec::new();
            for f in ["cards.yaml", "verdicts.yaml"] {
                let p = self.root().join(f);
                if let Ok(s) = std::fs::read_to_string(&p) {
                    out.extend(crate::formats::generic::parse_generic_yaml(&s, Some(&p)).unwrap());
                }
            }
            out
        }
        fn store(&self) -> crate::store::Store {
            let mut s = crate::store::Store::new();
            for a in self.load() {
                s.insert(a).unwrap();
            }
            s
        }
        fn validate(&self) -> Vec<Diagnostic> {
            let arts = self.load();
            validate_experiments(arts.iter(), self.root(), Some(&ExperimentScope::of(&["."])))
        }
        /// Freeze EXP-1 at `tag`, commit and tag; return the tag's commit.
        fn freeze(&self, tag: &str) -> String {
            let schema = crate::schema::Schema::merge(&[
                crate::embedded::load_embedded_schema("common").unwrap(),
                crate::embedded::load_embedded_schema("experiment").unwrap(),
            ]);
            freeze_card_in_file(
                "EXP-1",
                tag,
                &self.root().join("cards.yaml"),
                &self.store(),
                &schema,
                self.root(),
                &ExperimentScope::of(&["."]),
            )
            .unwrap();
            let c = self.commit("freeze");
            self.git(&["tag", tag]);
            c
        }
        fn verdict(&self, run_commit: &str) {
            self.write("out.txt", "keep\n");
            self.write("run-1.json", "{}\n");
            let s = format!(
                "artifacts:\n  - id: VERD-1\n    type: experiment-verdict\n    title: v\n    fields:\n      verdict: keep\n      run-commit: \"{run_commit}\"\n      judge-output: {{path: out.txt, sha256: \"{}\"}}\n      evidence:\n        - {{path: run-1.json, sha256: \"{}\"}}\n    links:\n      - type: judges\n        target: EXP-1\n",
                sha256_hex(b"keep\n"),
                sha256_hex(b"{}\n"),
            );
            self.write("verdicts.yaml", &s);
        }
    }

    fn errors(d: &[Diagnostic], rule: &str) -> Vec<String> {
        d.iter()
            .filter(|x| x.rule == rule && x.severity == Severity::Error)
            .map(|x| x.message.clone())
            .collect()
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_complete_unfrozen_card_validates_clean() {
        let r = Repo::new();
        r.commit("init");
        assert!(r.validate().is_empty(), "{:?}", r.validate());
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_needs_prediction_kill_rule_two_arms_and_a_seed() {
        let r = Repo::new();
        r.write(
            "cards.yaml",
            &CARD
                .replace(
                    "      prediction: The cached arm is at least 20% faster on every seed.\n",
                    "      prediction: \"  \"\n",
                )
                .replace("      kill-rule: stop if either arm crashes twice\n", "")
                .replace(
                    "        - {id: cache, description: cache on, config: cache.toml}\n",
                    "",
                )
                .replace("seeds: [1, 2]", "seeds: [one]"),
        );
        let e = errors(&r.validate(), RULE_CARD);
        assert_eq!(e.len(), 4, "{e:?}");
        assert!(e[0].contains("`prediction` is missing or empty"), "{e:?}");
        assert!(e[1].contains("`kill-rule` is missing or empty"), "{e:?}");
        assert!(e[2].contains("lists 1 configuration(s)"), "{e:?}");
        assert!(e[3].contains("at least one integer seed"), "{e:?}");
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_frozen_card_with_a_verdict_from_its_tag_validates_clean() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        let card = r.load().into_iter().find(|a| a.id == "EXP-1").unwrap();
        assert_eq!(card.status.as_deref(), Some("approved"));
        let f = frozen_of(&card).unwrap().unwrap();
        assert_eq!(f.tag, "exp-1");
        assert_eq!(f.card_sha256, card_digest(&card));
        assert_eq!(f.judge_sha256, sha256_hex(b"#!/bin/sh\necho keep\n"));
        r.verdict(&tagged);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
    }

    // Negative control 1 (owner, #1385): an edited frozen card fails validate.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_edited_frozen_card_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let s = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write(
            "cards.yaml",
            &s.replace("at least 20% faster on every seed", "at least 10% faster"),
        );
        let e = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].contains("frozen card was changed after `rivet experiment freeze`"),
            "{e:?}"
        );
    }

    /// Review counterexample (P9): drop the `frozen` block and edit the card
    /// in one commit, then freeze it again under a new tag in the next. The
    /// first tag still records the freeze, so validate fails at each step and
    /// freeze refuses the second freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn unfreezing_then_refreezing_under_a_new_tag_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let s = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let unfrozen: String = s
            .lines()
            .filter(|l| !l.trim_start().starts_with("frozen:"))
            .map(|l| format!("{l}\n"))
            .collect::<String>()
            .replace("status: approved", "status: draft")
            .replace("at least 20% faster on every seed", "at least 5% faster");
        assert!(!unfrozen.contains("frozen:"), "{unfrozen}");
        r.write("cards.yaml", &unfrozen);
        r.commit("unfreeze and edit");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "EXP-1 was frozen at tag `exp-1`, and the card no longer carries that freeze; \
                 a frozen card is never edited or re-frozen: write a new card that supersedes it"
                    .to_string()
            ]
        );

        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-2",
            &r.root().join("cards.yaml"),
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("`EXP-1` was frozen at tag `exp-1`"), "{err}");
        assert_eq!(
            std::fs::read_to_string(r.root().join("cards.yaml")).unwrap(),
            unfrozen,
            "a refused freeze writes nothing"
        );
    }

    /// Re-review counterexample (V): a branch named like the tag is not a
    /// tag. With the freeze anchored on `git branch exp-1`, validate reports
    /// that the tag does not exist, so the unfreeze-and-refreeze route
    /// through a branch is closed too.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_branch_named_like_the_tag_does_not_anchor_a_freeze() {
        let r = Repo::new();
        r.commit("init");
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let c = r.commit("freeze");
        r.git(&["branch", "exp-1"]);
        r.verdict(&c);
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec!["frozen tag `exp-1`: `exp-1` is not a tag in this repository".to_string()]
        );
        assert_eq!(
            errors(&r.validate(), RULE_VERDICT),
            vec!["the tag `exp-1` of EXP-1 names no commit".to_string()]
        );
        // The same commit tagged validates clean.
        r.git(&["tag", "exp-1"]);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
    }

    /// Third-review counterexamples (V2, T): a branch or a tag spelled
    /// `refs/tags/exp-1` is not the tag `exp-1`. Only the exact ref
    /// `refs/tags/exp-1` anchors the freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_ref_spelled_like_the_tag_does_not_anchor_a_freeze() {
        for kind in ["branch", "tag"] {
            let r = Repo::new();
            r.commit("init");
            let schema = crate::schema::Schema::merge(&[
                crate::embedded::load_embedded_schema("common").unwrap(),
                crate::embedded::load_embedded_schema("experiment").unwrap(),
            ]);
            freeze_card_in_file(
                "EXP-1",
                "exp-1",
                &r.root().join("cards.yaml"),
                &r.store(),
                &schema,
                r.root(),
                &ExperimentScope::of(&["."]),
            )
            .unwrap();
            r.commit("freeze");
            r.git(&[kind, "refs/tags/exp-1"]);
            assert_eq!(
                errors(&r.validate(), RULE_FROZEN),
                vec!["frozen tag `exp-1`: `exp-1` is not a tag in this repository".to_string()],
                "{kind}"
            );
        }
        assert!(!valid_tag("refs/tags/exp-1"));
    }

    /// Third-review counterexample (M): freeze on a side branch, change
    /// the main line, merge, and tag the merge. The card was frozen in the
    /// merge's second parent, so the tag is not on the freeze commit.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn tagging_a_merge_of_the_freeze_commit_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        let main = r.git(&["rev-parse", "--abbrev-ref", "HEAD"]);
        r.git(&["checkout", "-q", "-b", "side"]);
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        r.commit("freeze on side");
        r.git(&["checkout", "-q", &main]);
        r.write("base.toml", "cache = false\n");
        r.commit("change an arm config");
        r.git(&["merge", "-q", "--no-edit", "side"]);
        r.git(&["tag", "exp-1"]);
        let e = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].contains("tag `exp-1` is not on the commit that froze the card"),
            "{e:?}"
        );
    }

    /// An annotated tag anchors a freeze like a lightweight one, and the
    /// verdict's run-commit is the commit it points at, not the tag object.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_annotated_tag_is_peeled_to_its_commit() {
        let r = Repo::new();
        r.commit("init");
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let c = r.commit("freeze");
        r.git(&["tag", "-a", "exp-1", "-m", "experiment"]);
        r.verdict(&c);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
        // The tag object's own sha peels to the commit but is not one.
        let object = r.git(&["rev-parse", "refs/tags/exp-1"]);
        assert_ne!(object, c);
        r.verdict(&object);
        assert_eq!(
            errors(&r.validate(), RULE_VERDICT),
            vec![format!(
                "run-commit `{object}` is not a commit (it peels to {c}); name the commit itself"
            )]
        );
        r.verdict(&c);
        // And the freeze recorded by the annotated tag is seen.
        let s = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let unfrozen: String = s
            .lines()
            .filter(|l| !l.trim_start().starts_with("frozen:"))
            .map(|l| format!("{l}\n"))
            .collect();
        r.write("cards.yaml", &unfrozen);
        r.commit("unfreeze");
        assert!(
            errors(&r.validate(), RULE_FROZEN)
                .iter()
                .any(|m| m.contains("EXP-1 was frozen at tag `exp-1`")),
            "{:?}",
            r.validate()
        );
    }

    /// Fourth-review counterexample: changing a frozen card's type hid it
    /// from every check. A freeze a tag records is checked whatever the
    /// artifact's type is now, and a removed card is reported too.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_retyped_or_removed_frozen_card_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let s = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write(
            "cards.yaml",
            &s.replace("type: experiment-card", "type: requirement")
                .replace("at least 20% faster on every seed", "at least 10% faster"),
        );
        r.commit("retype");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "EXP-1 was frozen at tag `exp-1` as an experiment-card and is now a requirement; \
                 a frozen card is never edited"
                    .to_string()
            ]
        );
        r.write("cards.yaml", "artifacts: []\n");
        r.commit("remove");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "EXP-1 was frozen at tag `exp-1` and is no longer in the project; \
                 a frozen card stays, and a follow-up is a new card that supersedes it"
                    .to_string()
            ]
        );
        // Without the experiment schema the tag scan does not run.
        let arts = r.load();
        assert!(validate_experiments(arts.iter(), r.root(), None).is_empty());
    }

    /// Fourth-review counterexamples: a tag differing only in case (one ref
    /// file on a case-insensitive file system) and a symbolic ref under
    /// `refs/tags/` are not the tag.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_case_variant_or_symbolic_tag_does_not_anchor_a_freeze() {
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        for how in ["case", "symref"] {
            let r = Repo::new();
            r.commit("init");
            freeze_card_in_file(
                "EXP-1",
                "exp-1",
                &r.root().join("cards.yaml"),
                &r.store(),
                &schema,
                r.root(),
                &ExperimentScope::of(&["."]),
            )
            .unwrap();
            r.commit("freeze");
            if how == "case" {
                r.git(&["tag", "EXP-1"]);
            } else {
                r.git(&["branch", "frz"]);
                r.git(&["symbolic-ref", "refs/tags/exp-1", "refs/heads/frz"]);
            }
            assert_eq!(
                errors(&r.validate(), RULE_FROZEN),
                vec!["frozen tag `exp-1`: `exp-1` is not a tag in this repository".to_string()],
                "{how}"
            );
        }
    }

    /// A `frozen` block that no tag of its name records is not a recorded
    /// freeze: written and committed under another tag, then removed, it
    /// leaves nothing to check, and the card can still be frozen.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_frozen_block_under_another_tag_is_not_a_recorded_freeze() {
        let r = Repo::new();
        r.commit("init");
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        let freeze = |tag: &str| {
            freeze_card_in_file(
                "EXP-1",
                tag,
                &r.root().join("cards.yaml"),
                &r.store(),
                &schema,
                r.root(),
                &ExperimentScope::of(&["."]),
            )
        };
        let draft = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        freeze("exp-1").unwrap();
        r.commit("freeze, never tagged exp-1");
        r.git(&["tag", "other"]);
        r.write("cards.yaml", &draft);
        r.commit("back to the draft");
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        freeze("exp-2").unwrap();
    }

    /// Freeze EXP-1 from `dir/file` at tag `exp-1`, then put the draft back
    /// in a new commit; return what validate says about the project in `dir`
    /// with `sources` as its card sources.
    fn unfreeze_in(r: &Repo, dir: &str, file: &str, sources: &[&str]) -> Vec<String> {
        let project = r.root().join(dir);
        std::fs::create_dir_all(&project).unwrap();
        r.write("cards.yaml", "artifacts: []\n");
        std::fs::write(project.join("judge.sh"), "#!/bin/sh\necho keep\n").unwrap();
        let path = project.join(file);
        std::fs::write(&path, CARD).unwrap();
        r.commit("init");
        let load = || {
            crate::formats::generic::parse_generic_yaml(
                &std::fs::read_to_string(&path).unwrap(),
                Some(&path),
            )
            .unwrap()
        };
        let mut store = crate::store::Store::new();
        for a in load() {
            store.insert(a).unwrap();
        }
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        let sources = ExperimentScope::of(sources);
        freeze_card_in_file("EXP-1", "exp-1", &path, &store, &schema, &project, &sources).unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        std::fs::write(&path, CARD).unwrap();
        r.commit("back to the draft");
        let arts = load();
        errors(
            &validate_experiments(arts.iter(), &project, Some(&sources)),
            RULE_FROZEN,
        )
    }

    const UNFROZEN: &str = "EXP-1 was frozen at tag `exp-1`, and the card no longer carries that freeze; \
                            a frozen card is never edited or re-frozen: write a new card that supersedes it";

    /// Fifth-review counterexamples: the freeze scan parsed `git grep`
    /// text, so a non-ASCII file name (C-quoted), colour codes and
    /// `grep.fullName` with the project in a subdirectory each hid the
    /// recorded freeze. The scan now lists files NUL-separated and parses
    /// every one.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn file_names_and_git_config_do_not_hide_a_recorded_freeze() {
        let r = Repo::new();
        assert_eq!(
            unfreeze_in(&r, ".", "expériences.yaml", &["."]),
            vec![UNFROZEN]
        );

        let r = Repo::new();
        r.git(&["config", "color.ui", "always"]);
        r.git(&["config", "color.grep", "always"]);
        assert_eq!(unfreeze_in(&r, ".", "cards2.yaml", &["."]), vec![UNFROZEN]);

        let r = Repo::new();
        r.git(&["config", "grep.fullName", "true"]);
        assert_eq!(
            unfreeze_in(&r, "proj/x", "cards2.yaml", &["."]),
            vec![UNFROZEN]
        );
    }

    /// Fifth-review counterexample: a frozen block written with an escaped
    /// key (`"card\x2dsha256"`) parses to the same card but escaped a
    /// literal search. Every file is parsed now, so it is a recorded freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_escaped_frozen_key_is_still_a_recorded_freeze() {
        let r = Repo::new();
        r.commit("init");
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let s = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        assert!(s.contains("card-sha256:"), "{s}");
        // Same parsed card, but no literal `card-sha256` in the file.
        r.write(
            "cards.yaml",
            &s.replace("card-sha256:", "\"card\\x2dsha256\":"),
        );
        r.commit("freeze, key escaped");
        r.git(&["tag", "exp-1"]);
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        r.write("cards.yaml", CARD);
        r.commit("back to the draft");
        assert_eq!(errors(&r.validate(), RULE_FROZEN), vec![UNFROZEN]);
    }

    /// Fifth-review false error: a frozen card in another project of the
    /// same repository is outside this project's sources and is not read;
    /// a file under the sources that does not parse at a tag is an error,
    /// not a skip, and freeze refuses until it is resolved.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn the_scan_reads_only_the_sources_and_fails_closed_on_a_broken_file() {
        let r = Repo::new();
        // A sibling project's frozen card, recorded at its own tag; the
        // sibling has its own config, and this project none at that tag
        // (another project's config there means the tree is not read
        // whole).
        std::fs::remove_file(r.root().join("rivet.yaml")).unwrap();
        std::fs::create_dir_all(r.root().join("sub")).unwrap();
        r.write(
            "sub/rivet.yaml",
            "project:\n  name: sub\nsources:\n  - path: .\n    format: generic-yaml\n",
        );
        assert_eq!(unfreeze_in(&r, "sub", "cards.yaml", &["."]), vec![UNFROZEN]);
        let arts = r.load();
        assert!(
            errors(
                &validate_experiments(
                    arts.iter(),
                    r.root(),
                    Some(&ExperimentScope::of(&["cards.yaml"]))
                ),
                RULE_FROZEN
            )
            .is_empty()
        );

        let r = Repo::new();
        r.commit("init");
        // A malformed file that could hold a freeze (it has the text) is an
        // error; one that could not is skipped.
        r.write("broken.yaml", "artifacts: [\n  {frozen: \n");
        r.write("harmless.yaml", "artifacts: [\n");
        r.commit("a broken file");
        r.git(&["tag", "old"]);
        r.git(&["tag", "older"]);
        // One error per broken file version, however many tags reach it.
        let e = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].starts_with(
                "`broken.yaml` at tag `old` does not parse, so the freezes in it cannot be checked"
            ),
            "{e:?}"
        );
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("cannot be frozen while an earlier freeze could be hidden"),
            "{err}"
        );
    }

    /// Card sources are the generic-yaml and stpa-yaml ones: both loaders
    /// read an `artifacts:` list, so a card can live in either.
    // rivet: verifies REQ-430
    #[test]
    fn the_scan_covers_the_card_sources_only() {
        let src = |path: &str, format: &str| crate::model::SourceConfig {
            path: path.to_string(),
            format: format.to_string(),
            adapter: None,
            layout: Default::default(),
            config: Default::default(),
        };
        assert_eq!(
            card_sources(&[
                src("artifacts", "generic-yaml"),
                src("stpa", "stpa-yaml"),
                src("legacy", "generic"),
                src("reqs.reqif", "reqif"),
                src("needs.json", "needs-json"),
            ]),
            vec![
                "artifacts".to_string(),
                "stpa".to_string(),
                "legacy".to_string()
            ]
        );
        assert!(card_sources(&[]).is_empty());
    }

    fn experiment_schema() -> crate::schema::Schema {
        crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ])
    }

    fn load_file(path: &Path) -> Vec<Artifact> {
        crate::formats::generic::parse_generic_yaml(
            &std::fs::read_to_string(path).unwrap(),
            Some(path),
        )
        .unwrap()
    }

    fn store_of(arts: Vec<Artifact>) -> crate::store::Store {
        let mut store = crate::store::Store::new();
        for a in arts {
            store.insert(a).unwrap();
        }
        store
    }

    /// Sixth-review false error: YAML that is not an artifact file
    /// (bindings.yaml) under a source path at a tag is skipped, as the
    /// loader skips it, instead of failing validate.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn non_artifact_yaml_at_a_tag_is_not_an_error() {
        let r = Repo::new();
        r.write(
            "bindings.yaml",
            "bindings:\n  - feature: frozen\n    artifacts: [REQ-1]\n",
        );
        // Not a .yaml file and not a file source: the loader never reads it.
        r.write("notes.txt", "artifacts: [\n  frozen\n");
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        r.freeze("exp-1");
        assert!(r.validate().is_empty(), "{:?}", r.validate());
    }

    /// Sixth-review counterexample: a single-file source loads whatever its
    /// extension, so the scan reads it too.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_single_file_source_with_any_extension_is_scanned() {
        let r = Repo::new();
        assert_eq!(
            unfreeze_in(&r, ".", "cards.txt", &["cards.txt"]),
            vec![UNFROZEN]
        );
    }

    /// Sixth-review counterexample: moving the cards to a new source path
    /// after the freeze. The tag's own rivet.yaml still names the old path,
    /// so the freeze recorded there is found.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn moving_the_sources_does_not_hide_a_recorded_freeze() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        let config = |dir: &str| {
            format!(
                "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: {dir}\n    format: generic-yaml\n"
            )
        };
        r.write("rivet.yaml", &config("artifacts"));
        std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
        let old = r.root().join("artifacts/cards.yaml");
        std::fs::write(&old, CARD).unwrap();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &old,
            &store_of(load_file(&old)),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["artifacts"]),
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        r.git(&["mv", "artifacts", "exps"]);
        r.write("rivet.yaml", &config("exps"));
        let new = r.root().join("exps/cards.yaml");
        std::fs::write(&new, CARD).unwrap();
        r.commit("move and unfreeze");
        let arts = load_file(&new);
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), r.root(), Some(&ExperimentScope::of(&["exps"]))),
                RULE_FROZEN
            ),
            vec![UNFROZEN]
        );
    }

    /// Sixth-review counterexample: `git replace` makes a tag's commit show
    /// another tree. Git runs with --no-replace-objects, so the tag's own
    /// tree is read.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_replace_ref_does_not_change_what_a_tag_records() {
        let r = Repo::new();
        r.commit("init");
        let frozen_at = r.freeze("exp-1");
        r.write("cards.yaml", CARD);
        let draft = r.commit("back to the draft");
        r.git(&["replace", &frozen_at, &draft]);
        assert_eq!(errors(&r.validate(), RULE_FROZEN), vec![UNFROZEN]);
    }

    /// Sixth-review false error: a source reached through a symlinked
    /// directory is committed under the link's target, and is read there.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_symlinked_source_directory_is_read_through_its_target() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        r.write(
            "rivet.yaml",
            "project:\n  name: p\nsources:\n  - path: link\n    format: generic-yaml\n",
        );
        std::fs::create_dir_all(r.root().join("real")).unwrap();
        std::os::unix::fs::symlink("real", r.root().join("link")).unwrap();
        let via_link = r.root().join("link/cards.yaml");
        std::fs::write(&via_link, CARD).unwrap();
        r.commit("init");
        let sources = ExperimentScope::of(&["link"]);
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &via_link,
            &store_of(load_file(&via_link)),
            &experiment_schema(),
            r.root(),
            &sources,
        )
        .unwrap();
        let c = r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        r.verdict(&c);
        let mut arts = load_file(&via_link);
        arts.extend(load_file(&r.root().join("verdicts.yaml")));
        let d = validate_experiments(arts.iter(), r.root(), Some(&sources));
        assert!(d.is_empty(), "{d:?}");
        std::fs::write(&via_link, CARD).unwrap();
        r.commit("back to the draft");
        let arts = load_file(&via_link);
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), r.root(), Some(&sources)),
                RULE_FROZEN
            ),
            vec![UNFROZEN]
        );
    }

    /// Seventh-review counterexample: moving the whole project into a
    /// subdirectory. The scan lists each tag's tree from the repository top
    /// and reads the rivet.yaml that named this project there, so the old
    /// location's freeze is found.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn moving_the_project_within_the_repository_does_not_hide_a_recorded_freeze() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        let config = "project:\n  name: cache-study\n  schemas: [common, experiment]\nsources:\n  - path: artifacts\n    format: generic-yaml\n";
        r.write("rivet.yaml", config);
        std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
        let card = r.root().join("artifacts/cards.yaml");
        std::fs::write(&card, CARD).unwrap();
        r.commit("init");
        let scope = ExperimentScope {
            project_name: "cache-study".to_string(),
            sources: vec!["artifacts".to_string()],
        };
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &card,
            &store_of(load_file(&card)),
            &experiment_schema(),
            r.root(),
            &scope,
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        std::fs::create_dir_all(r.root().join("proj")).unwrap();
        r.git(&["mv", "rivet.yaml", "artifacts", "judge.sh", "proj/"]);
        let moved = r.root().join("proj/artifacts/cards.yaml");
        std::fs::write(&moved, CARD).unwrap();
        r.commit("move the project and unfreeze");
        let arts = load_file(&moved);
        let project = r.root().join("proj");
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), &project, Some(&scope)),
                RULE_FROZEN
            ),
            vec![UNFROZEN]
        );
    }

    /// The reverse move: at the tag the project sat in `proj/` (its
    /// rivet.yaml in a subdirectory of the repository); now it is at the
    /// top. The subdirectory rivet.yaml is read at the tag.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn moving_the_project_up_to_the_top_does_not_hide_a_recorded_freeze() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        let config = "project:\n  name: cache-study\nsources:\n  - path: artifacts\n    format: generic-yaml\n";
        std::fs::create_dir_all(r.root().join("proj/artifacts")).unwrap();
        std::fs::write(r.root().join("proj/rivet.yaml"), config).unwrap();
        std::fs::write(r.root().join("proj/judge.sh"), "#!/bin/sh\necho keep\n").unwrap();
        let card = r.root().join("proj/artifacts/cards.yaml");
        std::fs::write(&card, CARD).unwrap();
        r.commit("init");
        let scope = ExperimentScope {
            project_name: "cache-study".to_string(),
            sources: vec!["artifacts".to_string()],
        };
        let project = r.root().join("proj");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &card,
            &store_of(load_file(&card)),
            &experiment_schema(),
            &project,
            &scope,
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        r.git(&["rm", "-q", "cards.yaml"]);
        r.git(&["rm", "-q", "rivet.yaml"]);
        r.git(&["mv", "proj/rivet.yaml", "proj/artifacts", "."]);
        let moved = r.root().join("artifacts/cards.yaml");
        std::fs::write(&moved, CARD).unwrap();
        r.commit("move the project up and unfreeze");
        let arts = load_file(&moved);
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), r.root(), Some(&scope)),
                RULE_FROZEN
            ),
            vec![UNFROZEN]
        );
    }

    /// Only this project's rivet.yaml files count: a sibling project's, or
    /// a root YAML file that is not named rivet.yaml, does not add sources
    /// (here, sources holding a malformed file that would be an error).
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn other_projects_configs_are_not_read() {
        let r = Repo::new();
        r.write(
            "rivet.yaml",
            "project:\n  name: cache-study\nsources:\n  - path: cards.yaml\n    format: generic-yaml\n",
        );
        let config = |name: &str, dir: &str| {
            format!(
                "project:\n  name: {name}\nsources:\n  - path: {dir}\n    format: generic-yaml\n"
            )
        };
        // A sibling project with a malformed artifact file in its sources.
        std::fs::create_dir_all(r.root().join("sub/broken")).unwrap();
        std::fs::write(r.root().join("sub/rivet.yaml"), config("sibling", "broken")).unwrap();
        std::fs::write(
            r.root().join("sub/broken/a.yaml"),
            "artifacts: [\n  frozen\n",
        )
        .unwrap();
        // A root YAML that is not rivet.yaml but names this project.
        r.write("decoy.yml", &config("cache-study", "elsewhere"));
        std::fs::create_dir_all(r.root().join("elsewhere")).unwrap();
        std::fs::write(
            r.root().join("elsewhere/a.yaml"),
            "artifacts: [\n  frozen\n",
        )
        .unwrap();
        // A link outside the sources, to a directory holding a malformed
        // file: not followed, since the loader never reaches it.
        #[cfg(unix)]
        {
            std::fs::create_dir_all(r.root().join("outside")).unwrap();
            std::fs::write(r.root().join("outside/a.yaml"), "artifacts: [\n  frozen\n").unwrap();
            std::os::unix::fs::symlink("outside", r.root().join("away")).unwrap();
        }
        r.commit("init");
        r.git(&["tag", "v1"]);
        let scope = ExperimentScope {
            project_name: "cache-study".to_string(),
            sources: vec!["cards.yaml".to_string()],
        };
        let arts = r.load();
        let d = validate_experiments(arts.iter(), r.root(), Some(&scope));
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
    }

    /// The scope of a loaded project is its name and its card sources.
    // rivet: verifies REQ-430
    #[test]
    fn the_scope_of_a_project_is_its_name_and_card_sources() {
        let config: crate::model::ProjectConfig = rivet_yaml::from_str(
            "project:\n  name: cache-study\nsources:\n  - path: artifacts\n    format: generic-yaml\n  - path: stpa\n    format: stpa-yaml\n",
        )
        .unwrap();
        assert_eq!(
            ExperimentScope::of_config(&config),
            ExperimentScope {
                project_name: "cache-study".to_string(),
                sources: vec!["artifacts".to_string(), "stpa".to_string()],
            }
        );
    }

    /// Freeze EXP-1 from `card` (a project at `project`, scope `scope`), tag
    /// `exp-1`, write the draft back and commit; return validate's
    /// frozen-rule errors for the project.
    fn unfreeze_at(r: &Repo, project: &Path, card: &Path, scope: &ExperimentScope) -> Vec<String> {
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            card,
            &store_of(load_file(card)),
            &experiment_schema(),
            project,
            scope,
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        std::fs::write(card, CARD).unwrap();
        r.commit("back to the draft");
        let arts = load_file(card);
        errors(
            &validate_experiments(arts.iter(), project, Some(scope)),
            RULE_FROZEN,
        )
    }

    /// Eighth-review counterexamples (A, C): a card file, or a directory,
    /// reached through a symbolic link under the sources. Git stores the
    /// link as its target path; the scan follows it to the target.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_symlinked_card_file_or_subdirectory_is_followed_at_a_tag() {
        for how in ["file", "dir", "chain"] {
            let r = Repo::new();
            r.write("cards.yaml", "artifacts: []\n");
            std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
            std::fs::create_dir_all(r.root().join("store")).unwrap();
            std::fs::write(r.root().join("store/cards.yaml"), CARD).unwrap();
            let card = if how == "file" {
                std::os::unix::fs::symlink(
                    "../store/cards.yaml",
                    r.root().join("artifacts/cards.yaml"),
                )
                .unwrap();
                r.root().join("artifacts/cards.yaml")
            } else if how == "dir" {
                std::os::unix::fs::symlink("../store", r.root().join("artifacts/exp")).unwrap();
                r.root().join("artifacts/exp/cards.yaml")
            } else {
                // A link to a directory that holds another link. `aa-hop`
                // sorts before `artifacts`, so the inner link is listed
                // before the outer one has added its directory: following
                // it takes a second pass.
                std::fs::create_dir_all(r.root().join("aa-hop")).unwrap();
                std::os::unix::fs::symlink("../aa-hop", r.root().join("artifacts/exp")).unwrap();
                std::os::unix::fs::symlink("../store", r.root().join("aa-hop/more")).unwrap();
                r.root().join("artifacts/exp/more/cards.yaml")
            };
            assert_eq!(
                unfreeze_at(&r, r.root(), &card, &ExperimentScope::of(&["artifacts"])),
                vec![UNFROZEN],
                "{how}"
            );
        }
    }

    /// Eighth-review counterexample (B): a source outside the project
    /// (`../shared`) is resolved lexically to its path in the repository.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_source_outside_the_project_directory_is_scanned() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        std::fs::create_dir_all(r.root().join("proj")).unwrap();
        std::fs::create_dir_all(r.root().join("shared")).unwrap();
        std::fs::write(r.root().join("proj/judge.sh"), "#!/bin/sh\necho keep\n").unwrap();
        let card = r.root().join("shared/cards.yaml");
        std::fs::write(&card, CARD).unwrap();
        assert_eq!(
            unfreeze_at(
                &r,
                &r.root().join("proj"),
                &card,
                &ExperimentScope::of(&["../shared"])
            ),
            vec![UNFROZEN]
        );
        assert_eq!(join_path("proj", "../shared"), "shared");
        assert_eq!(join_path("", "./a/./b/"), "a/b");
        assert_eq!(join_path("a", "../.."), "..");
        assert_eq!(join_path("", "."), ".");
    }

    /// Eighth-review counterexample (E): a project name YAML reads as a
    /// number is compared as its text, as a String field reads it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_numeric_project_name_is_matched_as_text() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        r.write(
            "rivet.yaml",
            "project:\n  name: 2024\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
        );
        std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
        let card = r.root().join("artifacts/cards.yaml");
        std::fs::write(&card, CARD).unwrap();
        r.commit("init");
        let scope = ExperimentScope {
            project_name: "2024".to_string(),
            sources: vec!["artifacts".to_string()],
        };
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &card,
            &store_of(load_file(&card)),
            &experiment_schema(),
            r.root(),
            &scope,
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        std::fs::create_dir_all(r.root().join("proj")).unwrap();
        r.git(&["mv", "rivet.yaml", "artifacts", "judge.sh", "proj/"]);
        let moved = r.root().join("proj/artifacts/cards.yaml");
        std::fs::write(&moved, CARD).unwrap();
        r.commit("move and unfreeze");
        let arts = load_file(&moved);
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), &r.root().join("proj"), Some(&scope)),
                RULE_FROZEN
            ),
            vec![UNFROZEN]
        );
        assert_eq!(scalar_text(&rivet_yaml::from_str("2024").unwrap()), "2024");
        assert_eq!(scalar_text(&rivet_yaml::from_str("name").unwrap()), "name");
        assert_eq!(scalar_text(&rivet_yaml::from_str("~").unwrap()), "");
        assert_eq!(scalar_text(&rivet_yaml::from_str("[a]").unwrap()), "");
    }

    /// The text prefilter: a file with neither `frozen` nor a backslash
    /// cannot hold a freeze and is not parsed; one with an escaped key is.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn only_files_that_could_hold_a_freeze_are_parsed() {
        assert_eq!(frozen_in_bytes(b"artifacts: [\n"), Ok(Vec::new()));
        assert!(frozen_in_bytes(b"artifacts: [\n frozen\n").is_err());
        assert!(frozen_in_bytes(b"artifacts: [\n \"\\x41\"\n").is_err());
    }

    /// `under`: a path is a source, or lies below one; `.` is everything.
    // rivet: verifies REQ-430
    #[test]
    fn under_matches_a_source_and_what_lies_below_it() {
        let src = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(under(&src(&["a"]), "a"));
        assert!(under(&src(&["a"]), "a/b/c"));
        assert!(!under(&src(&["a"]), "ab"));
        assert!(!under(&src(&["a"]), "b/a"));
        assert!(under(&src(&["b", "a"]), "a/x"));
        assert!(under(&src(&["."]), "anything/at/all"));
        assert!(!under(&src(&[]), "a"));
    }

    /// The batch reader's process is reaped when the reader is dropped, so a
    /// long-running server that validates often does not collect zombies.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn dropping_the_blob_reader_reaps_its_git_process() {
        let r = Repo::new();
        r.commit("init");
        let reader = BlobReader::start(r.root()).unwrap();
        let pid = reader.child.id().to_string();
        let alive = || {
            Command::new("kill")
                .args(["-0", &pid])
                .status()
                .unwrap()
                .success()
        };
        assert!(alive());
        drop(reader);
        // A killed but unreaped child is still a zombie, which `kill -0`
        // still finds.
        assert!(!alive());
    }

    /// Eighth-review false error (F): a file whose top key misses
    /// `artifacts:` (`requirements:`) is only warned about by the loader, so
    /// at a tag it holds no freeze and is not an error.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_near_miss_key_at_a_tag_is_not_an_error() {
        let r = Repo::new();
        // `frozen` in the text, so the file is parsed and classified.
        r.write(
            "reqs.yaml",
            "requirements:\n  - id: REQ-1\n    title: frozen\n",
        );
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
    }

    /// Seventh-review counterexample: when git cannot read the repository
    /// the scan reported nothing. Only a directory outside any repository
    /// has no tags; any other git failure is an error. A tag of a blob
    /// holds no files and is skipped.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_broken_repository_fails_closed_and_a_blob_tag_is_skipped() {
        let r = Repo::new();
        r.commit("init");
        let blob = r.git(&["hash-object", "-w", "judge.sh"]);
        r.git(&["tag", "a-blob", &blob]);
        assert!(r.validate().is_empty(), "{:?}", r.validate());

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".git"), "gitdir: /nonexistent/repo.git\n").unwrap();
        let e = errors(
            &validate_experiments(
                Vec::<Artifact>::new().iter(),
                dir.path(),
                Some(&ExperimentScope::of(&["."])),
            ),
            RULE_FROZEN,
        );
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].starts_with(
                "cannot read the git repository, so recorded freezes cannot be checked"
            ),
            "{e:?}"
        );

        // Outside any repository: no tags, nothing recorded, no error. A
        // temporary directory can sit inside a checkout (CI runners), so this
        // is checked only where git itself says there is no repository.
        let plain = tempfile::tempdir().unwrap();
        let probe = Command::new("git")
            .arg("-C")
            .arg(plain.path())
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .unwrap();
        if outside_any_repository(&String::from_utf8_lossy(&probe.stderr)) {
            assert!(
                validate_experiments(
                    Vec::<Artifact>::new().iter(),
                    plain.path(),
                    Some(&ExperimentScope::of(&["."]))
                )
                .is_empty()
            );
        }
        assert!(outside_any_repository(
            "fatal: not a git repository (or any of the parent directories): .git"
        ));
        assert!(!outside_any_repository(
            "fatal: not a git repository: /nonexistent/repo.git"
        ));
    }

    /// `run-commit` must be a full sha: `HEAD` or a short sha resolves today
    /// but names a different commit once history moves (#1385 review).
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_run_commit_must_be_a_full_sha() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        for run in ["HEAD", "exp-1", &tagged[..7], &tagged.to_uppercase()] {
            r.verdict(run);
            let e = errors(&r.validate(), RULE_VERDICT);
            assert_eq!(
                e,
                vec![format!(
                    "run-commit `{run}` is not a full commit sha; name the commit the runs were made from, not a ref or a short sha"
                )],
                "{run}"
            );
        }
        r.verdict(&tagged);
        assert!(errors(&r.validate(), RULE_VERDICT).is_empty());
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn re_freezing_or_moving_the_tag_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        // A draft tag before the freeze, listed first: it holds no freeze,
        // and the first freeze's tag is still read as before the second.
        r.git(&["tag", "aaa"]);
        r.freeze("exp-1");
        // Point the frozen block at a later tag, digest unchanged: the runs
        // would then come from newer code than the card was frozen with.
        let s = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let moved = s.replace("exp-1", "exp-2");
        assert_ne!(moved, s, "the frozen block names the tag");
        r.write("cards.yaml", &moved);
        r.commit("retag");
        r.git(&["tag", "exp-2"]);
        let e = errors(&r.validate(), RULE_FROZEN);
        // The moved card at exp-2 (which comes after exp-1) is also an
        // edited copy of the exp-1 freeze.
        assert_eq!(e.len(), 3, "{e:?}");
        assert!(
            e.contains(
                &"`cards.yaml` at tag `exp-2` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
                  a frozen card is never edited"
                    .to_string()
            ),
            "{e:?}"
        );
        assert!(
            e[0].contains("tag `exp-2` is not on the commit that froze the card"),
            "{e:?}"
        );
        assert!(
            e[2].contains(
                "EXP-1 was frozen at tag `exp-1`, and the card no longer carries that freeze"
            ),
            "{e:?}"
        );
        // Editing the frozen block without committing it differs from the tag.
        r.write(
            "cards.yaml",
            &moved.replace("card-sha256: \"", "card-sha256: \"0"),
        );
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(
            e.iter()
                .any(|m| m.contains("the frozen block differs from the one at tag `exp-2`")),
            "{e:?}"
        );
        // And freeze itself refuses an already-frozen card.
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-3",
            &r.root().join("cards.yaml"),
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("already frozen"), "{err}");
    }

    // Negative control 2 (owner, #1385): a verdict from another commit fails.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_whose_run_commit_is_not_the_tag_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.write("later.txt", "x\n");
        let later = r.commit("later");
        r.verdict(&later);
        let e = errors(&r.validate(), RULE_VERDICT);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].contains(&format!(
                "run-commit {later} is not the commit of EXP-1's frozen tag `exp-1` ({tagged})"
            )),
            "{e:?}"
        );
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_on_an_unfrozen_card_or_with_changed_evidence_fails() {
        let r = Repo::new();
        let head = r.commit("init");
        r.verdict(&head);
        let e = errors(&r.validate(), RULE_VERDICT);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(e[0].contains("judges EXP-1, which is not frozen"), "{e:?}");
        r.write("run-1.json", "{\"tampered\": 1}\n");
        let e = errors(&r.validate(), RULE_VERDICT);
        assert_eq!(e.len(), 2, "{e:?}");
        assert!(
            e[0].contains("`evidence` file `run-1.json` does not match its sha256"),
            "{e:?}"
        );
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_changed_judge_or_missing_tag_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        r.write("judge.sh", "#!/bin/sh\necho tie\n");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(
            e,
            vec!["judge `judge.sh` was changed after freezing".to_string()]
        );
        r.write("judge.sh", "#!/bin/sh\necho keep\n");
        r.git(&["tag", "-d", "exp-1"]);
        let e = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(e.len(), 1, "{e:?}");
        assert_eq!(
            e[0], "frozen tag `exp-1`: `exp-1` is not a tag in this repository",
            "{e:?}"
        );
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn freeze_refuses_an_incomplete_card_an_existing_tag_and_a_bad_tag_name() {
        let r = Repo::new();
        r.commit("init");
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        let file = r.root().join("cards.yaml");
        r.git(&["tag", "taken"]);
        let e = freeze_card_in_file(
            "EXP-1",
            "taken",
            &file,
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err();
        assert!(e.to_string().contains("tag `taken` already exists"), "{e}");
        let e = freeze_card_in_file(
            "EXP-1",
            "-x",
            &file,
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err();
        assert!(e.to_string().contains("not an accepted tag name"), "{e}");
        r.write(
            "cards.yaml",
            &CARD.replace("      kill-rule: stop if either arm crashes twice\n", ""),
        );
        let e = freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &file,
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err();
        assert!(
            e.to_string().contains("`kill-rule` is missing or empty"),
            "{e}"
        );
        assert!(!std::fs::read_to_string(&file).unwrap().contains("frozen"));
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn supersedes_must_name_a_frozen_card() {
        let r = Repo::new();
        let second = CARD
            .replace("artifacts:\n", "")
            .replace("EXP-1", "EXP-2")
            .replace(
                "        target: REQ-1\n",
                "        target: REQ-1\n      - type: supersedes\n        target: EXP-1\n",
            );
        r.write("cards.yaml", &format!("{CARD}{second}"));
        r.commit("init");
        let e = errors(&r.validate(), RULE_CARD);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].contains("supersedes EXP-1, which is not frozen"),
            "{e:?}"
        );
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_changed_held_out_file_or_a_malformed_frozen_block_fails_validate() {
        let r = Repo::new();
        r.write("held.csv", "a,b\n");
        let held = format!(
            "      judge: {{path: judge.sh}}\n      held-out: {{path: held.csv, sha256: \"{}\", open-after: after-verdict}}\n",
            sha256_hex(b"a,b\n")
        );
        r.write(
            "cards.yaml",
            &CARD.replace("      judge: {path: judge.sh}\n", &held),
        );
        r.commit("init");
        r.freeze("exp-1");
        assert!(r.validate().is_empty(), "{:?}", r.validate());
        r.write("held.csv", "a,b,c\n");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(
            e,
            vec!["held-out `held.csv` does not match its sha256".to_string()]
        );

        let s = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let start = s.find("frozen:").unwrap();
        let end = start + s[start..].find('\n').unwrap();
        r.write(
            "cards.yaml",
            &format!("{}frozen: {{tag: \"exp-1\"}}{}", &s[..start], &s[end..]),
        );
        let e = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(
            e,
            vec![
                "frozen card: `frozen.card-sha256` is missing or not a string".to_string(),
                "EXP-1 was frozen at tag `exp-1`, and the card no longer carries that freeze; \
                 a frozen card is never edited or re-frozen: write a new card that supersedes it"
                    .to_string()
            ]
        );
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_entry_without_path_and_sha256_or_without_evidence_fails() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.verdict(&tagged);
        let p = r.root().join("verdicts.yaml");
        let s = std::fs::read_to_string(&p).unwrap();
        let start = s.find("      evidence:").unwrap();
        let end = s.find("    links:").unwrap();
        let mangled = s.replace("{path: out.txt, sha256:", "{file: out.txt, sha256:");
        r.write(
            "verdicts.yaml",
            &format!("{}{}", &mangled[..start], &mangled[end..]),
        );
        let e = errors(&r.validate(), RULE_VERDICT);
        assert_eq!(
            e,
            vec![
                "`judge-output`: each entry needs a `path` and a `sha256` string".to_string(),
                "`evidence`: lists no run evidence".to_string(),
            ]
        );
        // A full sha that names nothing is refused, not skipped.
        let absent = "0".repeat(40);
        r.verdict(&absent);
        let e = errors(&r.validate(), RULE_VERDICT);
        assert_eq!(
            e,
            vec![format!(
                "run-commit: `{absent}` names no commit in this repository"
            )]
        );
    }

    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn tag_names_and_revisions_are_checked_before_git_sees_them() {
        for ok in ["exp-1", "exp/v1.2", "a_b"] {
            assert!(valid_tag(ok), "{ok}");
        }
        for bad in ["", "-x", "a..b", "a b", "a~1", "a:b"] {
            assert!(!valid_tag(bad), "{bad}");
        }
        let r = Repo::new();
        let head = r.commit("init");
        assert_eq!(commit_of(r.root(), "HEAD").unwrap(), head);
        assert!(
            commit_of(r.root(), "--all")
                .unwrap_err()
                .contains("is not a revision")
        );
        assert!(commit_of(r.root(), "nope").is_err());
        assert_eq!(
            relative_to(r.root(), &r.root().join("cards.yaml")),
            PathBuf::from("cards.yaml")
        );
        let canon = r.root().canonicalize().unwrap().join("cards.yaml");
        assert_eq!(relative_to(r.root(), &canon), PathBuf::from("cards.yaml"));
        assert_eq!(
            relative_to(r.root(), Path::new("x/y.yaml")),
            PathBuf::from("x/y.yaml")
        );
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn freeze_refuses_a_non_card_and_an_unknown_id() {
        let r = Repo::new();
        r.commit("init");
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        let file = r.root().join("cards.yaml");
        let e = freeze_card_in_file(
            "EXP-9",
            "t",
            &file,
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err();
        assert!(e.to_string().contains("no artifact `EXP-9`"), "{e}");
        r.write(
            "cards.yaml",
            &CARD.replace("type: experiment-card", "type: requirement"),
        );
        let e = freeze_card_in_file(
            "EXP-1",
            "t",
            &file,
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err();
        assert!(
            e.to_string()
                .contains("is a requirement, not an experiment-card"),
            "{e}"
        );
    }

    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn round_trip_needs_both_the_digest_and_the_frozen_block() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let written = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let card = r.load().into_iter().find(|a| a.id == "EXP-1").unwrap();
        let f = frozen_of(&card).unwrap().unwrap();
        assert!(round_trips(&written, "EXP-1", &f));
        let other_tag = Frozen {
            tag: "exp-2".into(),
            ..f.clone()
        };
        assert!(
            !round_trips(&written, "EXP-1", &other_tag),
            "digest matches, block does not"
        );
        let other_digest = Frozen {
            card_sha256: "0".repeat(64),
            ..f.clone()
        };
        assert!(
            !round_trips(&written, "EXP-1", &other_digest),
            "block written, digest differs"
        );
        assert!(!round_trips(&written, "EXP-9", &f));
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_that_supersedes_a_frozen_card_validates_clean() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let second = CARD
            .replace("artifacts:\n", "")
            .replace("EXP-1", "EXP-2")
            .replace("seeds: [1, 2]", "seeds: [1, 2, 3]")
            .replace(
                "        target: REQ-1\n",
                "        target: REQ-1\n      - type: supersedes\n        target: EXP-1\n",
            );
        r.write("cards.yaml", &format!("{frozen}{second}"));
        assert!(r.validate().is_empty(), "{:?}", r.validate());
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_judge_that_differs_at_the_tag_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        let freeze = || {
            freeze_card_in_file(
                "EXP-1",
                "exp-1",
                &r.root().join("cards.yaml"),
                &r.store(),
                &schema,
                r.root(),
                &ExperimentScope::of(&["."]),
            )
        };
        // An uncommitted judge edit: freeze refuses, since the tag would
        // hold another judge than the one it hashes.
        r.write("judge.sh", "#!/bin/sh\necho tie\n");
        let err = freeze().unwrap_err().to_string();
        assert!(
            err.contains("judge `judge.sh` is not committed as it is"),
            "{err}"
        );
        // Frozen with the committed judge, then a changed judge committed
        // with the freeze, and the frozen one back in the working tree: the
        // tag holds another judge.
        r.write("judge.sh", "#!/bin/sh\necho keep\n");
        freeze().unwrap();
        r.write("judge.sh", "#!/bin/sh\necho tie\n");
        r.commit("freeze, with a changed judge");
        r.git(&["tag", "exp-1"]);
        r.write("judge.sh", "#!/bin/sh\necho keep\n");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(
            e,
            vec!["judge `judge.sh` at tag `exp-1` does not match judge-sha256".to_string()]
        );
    }

    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_empty_evidence_list_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.verdict(&tagged);
        let p = r.root().join("verdicts.yaml");
        let s = std::fs::read_to_string(&p).unwrap();
        let start = s.find("      evidence:").unwrap();
        let end = s.find("    links:").unwrap();
        r.write(
            "verdicts.yaml",
            &format!("{}      evidence: []\n{}", &s[..start], &s[end..]),
        );
        let e = errors(&r.validate(), RULE_VERDICT);
        assert_eq!(e, vec!["`evidence`: lists no run evidence".to_string()]);
    }

    #[test]
    fn card_digest_ignores_frozen_and_provenance_only() {
        let a = crate::formats::generic::parse_generic_yaml(CARD, None)
            .unwrap()
            .remove(0);
        let mut b = a.clone();
        b.fields
            .insert(FROZEN_FIELD.into(), rivet_yaml::Value::String("x".into()));
        b.provenance = Some(crate::model::Provenance {
            created_by: "ai-assisted".into(),
            model: None,
            session_id: None,
            timestamp: None,
            reviewed_by: None,
            federation: None,
        });
        assert_eq!(card_digest(&a), card_digest(&b));
        b.status = Some("approved".into());
        assert_ne!(card_digest(&a), card_digest(&b));
    }

    /// Ninth-review counterexample (P2): a card in an stpa-yaml source.
    /// That loader also reads an `artifacts:` list, so the scan covers it:
    /// unfreezing there is caught, and re-freezing is refused.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_in_an_stpa_yaml_source_is_scanned() {
        let r = Repo::new();
        std::fs::create_dir_all(r.root().join("stpa")).unwrap();
        r.write("cards.yaml", "artifacts: []\n");
        let card = r.root().join("stpa/cards.yaml");
        std::fs::write(&card, CARD).unwrap();
        let config: crate::model::ProjectConfig = rivet_yaml::from_str(
            "project:\n  name: p\nsources:\n  - path: stpa\n    format: stpa-yaml\n",
        )
        .unwrap();
        let scope = ExperimentScope::of_config(&config);
        assert_eq!(unfreeze_at(&r, r.root(), &card, &scope), vec![UNFROZEN]);
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-2",
            &card,
            &store_of(load_file(&card)),
            &experiment_schema(),
            r.root(),
            &scope,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("was frozen at tag `exp-1`"), "{err}");
    }

    /// A card loaded from a source the scan does not cover (here, a file
    /// outside the scope's sources) is an error, and is never frozen.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_outside_the_card_sources_is_refused() {
        let r = Repo::new();
        r.commit("init");
        let scope = ExperimentScope::of(&["artifacts"]);
        let arts = r.load();
        let d = validate_experiments(arts.iter(), r.root(), Some(&scope));
        assert_eq!(
            errors(&d, RULE_CARD),
            vec![
                "experiment card in `cards.yaml`, which is not in a generic-yaml or stpa-yaml source; \
                 cards live there, where recorded freezes are checked"
                    .to_string()
            ]
        );
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &scope,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("which is not in a generic-yaml or stpa-yaml source"),
            "{err}"
        );
        // In scope, the same card is clean and freezes.
        let scope = ExperimentScope::of(&["cards.yaml"]);
        let d = validate_experiments(arts.iter(), r.root(), Some(&scope));
        assert!(errors(&d, RULE_CARD).is_empty(), "{d:?}");
        r.freeze("exp-1");
    }

    /// Ninth-review counterexample (P18): a key added to the frozen block
    /// is an edit the digests do not cover, so it is an error.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_extra_key_in_the_frozen_block_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let text = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let edited = text.replacen("tag: ", "note: later, tag: ", 1);
        assert_ne!(edited, text);
        r.write("cards.yaml", &edited);
        r.commit("add a key to the frozen block");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "frozen card: `frozen` holds `note`; it holds only tag, card-sha256 and judge-sha256"
                    .to_string(),
                UNFROZEN.to_string()
            ]
        );
    }

    /// Ninth-review counterexample (P9): in a shallow clone the parents of
    /// the tag's commit are missing, so checking a frozen card fails closed
    /// instead of reading "not frozen before".
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_shallow_clone_fails_closed() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let clone = tempfile::tempdir().unwrap();
        let url = format!("file://{}", r.root().display());
        let o = Command::new("git")
            .args(["clone", "-q", "--depth", "1", &url])
            .arg(clone.path().join("c"))
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let root = clone.path().join("c");
        let o = Command::new("git")
            .args(["fetch", "-q", "--depth", "1", "origin", "tag", "exp-1"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let p = root.join("cards.yaml");
        let arts = crate::formats::generic::parse_generic_yaml(
            &std::fs::read_to_string(&p).unwrap(),
            Some(&p),
        )
        .unwrap();
        let shallow = "the repository is a shallow clone, so its history is incomplete; \
                       fetch the full history (for actions/checkout, fetch-depth: 0)";
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), &root, Some(&ExperimentScope::of(&["."]))),
                RULE_FROZEN
            ),
            vec![format!(
                "whether the card was frozen before tag `exp-1` cannot be checked: {shallow}"
            )]
        );
        // Only a frozen card needs the history. The tags' trees are there,
        // so unfreezing in the shallow clone is still caught, with no
        // shallow-clone error.
        std::fs::write(&p, CARD).unwrap();
        let arts = crate::formats::generic::parse_generic_yaml(CARD, Some(&p)).unwrap();
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), &root, Some(&ExperimentScope::of(&["."]))),
                RULE_FROZEN
            ),
            vec![UNFROZEN]
        );
        // The full repository has no such error.
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
    }

    /// Freeze EXP-1 in `git_dir/cards.yaml` under a rivet.yaml whose source
    /// path is spelled `config_path` (through a linked rivet.yaml when
    /// `linked`), tag `exp-1`, then move the sources to `exps`, put the
    /// draft back and commit; return validate's frozen-rule errors.
    fn move_then_unfreeze(config_path: &str, git_dir: &str, linked: bool) -> Vec<String> {
        move_then_unfreeze_with("rivet.yaml", config_path, "", git_dir, linked)
    }

    /// As `move_then_unfreeze`, with the config at the tag named
    /// `config_name`, `{root}` in `config_path` replaced by the repository
    /// path, and `extra` lines added to its source entry.
    fn move_then_unfreeze_with(
        config_name: &str,
        config_path: &str,
        extra: &str,
        git_dir: &str,
        linked: bool,
    ) -> Vec<String> {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        let config = |dir: &str, extra: &str| {
            format!(
                "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: {dir}\n    format: generic-yaml\n{extra}"
            )
        };
        let at_tag = config(
            &config_path.replace("{root}", &r.root().to_string_lossy()),
            extra,
        );
        // `config_name` "abs-link": rivet.yaml links to its config by an
        // absolute path.
        let absolute = config_name == "abs-link";
        let config_name = if absolute { "rivet.yaml" } else { config_name };
        if linked || absolute {
            std::fs::create_dir_all(r.root().join("conf")).unwrap();
            r.write("conf/rivet.yaml", &at_tag);
            let target = if absolute {
                r.root().join("conf/rivet.yaml")
            } else {
                PathBuf::from("conf/rivet.yaml")
            };
            let _ = std::fs::remove_file(r.root().join("rivet.yaml"));
            #[cfg(unix)]
            std::os::unix::fs::symlink(target, r.root().join("rivet.yaml")).unwrap();
        } else {
            r.write(config_name, &at_tag);
        }
        std::fs::create_dir_all(r.root().join(git_dir)).unwrap();
        let old = r.root().join(git_dir).join("cards.yaml");
        std::fs::write(&old, CARD).unwrap();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &old,
            &store_of(load_file(&old)),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&[git_dir]),
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        r.git(&["mv", git_dir, "exps"]);
        let _ = std::fs::remove_file(r.root().join(config_name));
        let _ = std::fs::remove_file(r.root().join("rivet.yaml"));
        r.write("rivet.yaml", &config("exps", ""));
        let new = r.root().join("exps/cards.yaml");
        std::fs::write(&new, CARD).unwrap();
        r.commit("move and unfreeze");
        let arts = load_file(&new);
        errors(
            &validate_experiments(arts.iter(), r.root(), Some(&ExperimentScope::of(&["exps"]))),
            RULE_FROZEN,
        )
    }

    /// Tenth-review counterexample (CE1): a numeric source path at a tag
    /// (`path: 2026`) is read as its text, as the loader reads it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_numeric_source_path_at_a_tag_is_read_as_text() {
        assert_eq!(move_then_unfreeze("2026", "2026", false), vec![UNFROZEN]);
    }

    /// Tenth-review counterexample (CE2): a source spelled in another case
    /// than git stores it is matched case-folded; a non-ASCII source that
    /// is matched in another Unicode normalization as well.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_source_path_in_another_case_or_normalization_is_not_a_hiding_place() {
        assert_eq!(
            move_then_unfreeze("Artifacts", "artifacts", false),
            vec![UNFROZEN]
        );
        assert_eq!(
            move_then_unfreeze("expe\u{301}", "exp\u{e9}", false),
            vec![UNFROZEN]
        );
        assert_eq!(
            move_then_unfreeze("exp\u{e9}", "expe\u{301}", false),
            vec![UNFROZEN]
        );
        assert_eq!(
            ascii_skeleton("Expe\u{301}/x"),
            ascii_skeleton("exp\u{e9}/x")
        );
        assert_ne!(ascii_skeleton("expa/x"), ascii_skeleton("exp\u{e9}/x"));
    }

    /// A source that matches nothing at a tag named no files there (an
    /// empty or not yet created directory, which git does not store): no
    /// error, whether its name is ASCII or not.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_source_missing_at_a_tag_is_not_an_error() {
        for name in ["not-yet", "f\u{e4}lle"] {
            let r = Repo::new();
            r.write(
                "rivet.yaml",
                &format!(
                    "project:\n  name: p\nsources:\n  - path: {name}\n    format: generic-yaml\n"
                ),
            );
            r.commit("init");
            r.git(&["tag", "v0.1.0"]);
            assert!(
                errors(&r.validate(), RULE_FROZEN).is_empty(),
                "{name}: {:?}",
                r.validate()
            );
        }
    }

    /// Tenth-review counterexample (CE3): a linked rivet.yaml is read
    /// through its target, its sources relative to the link's directory.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_linked_rivet_yaml_at_a_tag_is_read_through_its_target() {
        assert_eq!(
            move_then_unfreeze("artifacts", "artifacts", true),
            vec![UNFROZEN]
        );
    }

    /// Tenth-review false error (FE1): an stpa-yaml file holding other
    /// sections beside its `artifacts:` list is not malformed. Without a
    /// card it is no error at a tag; a card in it freezes, validates clean,
    /// and unfreezing it is caught.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_stpa_yaml_file_with_other_sections_is_read_at_a_tag() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        std::fs::create_dir_all(r.root().join("stpa")).unwrap();
        let sections = "losses:\n  - id: L-1\n    title: a frozen sensor value\n";
        r.write("stpa/losses.yaml", &format!("{sections}artifacts: []\n"));
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: stpa\n    format: stpa-yaml\n",
        );
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        let scope = ExperimentScope::of(&["stpa"]);
        let none: Vec<Artifact> = Vec::new();
        assert!(
            errors(
                &validate_experiments(none.iter(), r.root(), Some(&scope)),
                RULE_FROZEN
            )
            .is_empty()
        );
        let card = r.root().join("stpa/cards.yaml");
        let mixed = format!("{sections}{CARD}");
        std::fs::write(&card, &mixed).unwrap();
        r.commit("a card beside a section");
        let load = || {
            artifacts_in(&std::fs::read_to_string(&card).unwrap())
                .unwrap()
                .into_iter()
                .map(|mut a| {
                    a.source_file = Some(card.clone());
                    a
                })
                .collect::<Vec<_>>()
        };
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &card,
            &store_of(load()),
            &experiment_schema(),
            r.root(),
            &scope,
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        let arts = load();
        let d = validate_experiments(arts.iter(), r.root(), Some(&scope));
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
        // A non-card with a `frozen` field in this file (which the generic
        // loader refuses) records no freeze.
        let frozen = std::fs::read_to_string(&card).unwrap();
        std::fs::write(
            &card,
            format!(
                "{frozen}  - id: REL-1\n    type: requirement\n    title: r\n    status: draft\n    fields:\n      frozen: {{tag: rel-1}}\n"
            ),
        )
        .unwrap();
        r.commit("a release record");
        r.git(&["tag", "rel-1"]);
        let arts = load();
        let d = validate_experiments(arts.iter(), r.root(), Some(&scope));
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
        std::fs::write(&card, &mixed).unwrap();
        r.commit("back to the draft");
        let arts = load();
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), r.root(), Some(&scope)),
                RULE_FROZEN
            ),
            vec![UNFROZEN]
        );
    }

    /// Tenth-review false error (FE2): with a relative project root the
    /// loaded file's path already starts with the root; it is not joined
    /// twice.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_relative_project_root_holds_its_own_cards() {
        let scope = ExperimentScope::of(&["artifacts"]);
        let root = Path::new("proj");
        assert!(scope.holds(root, Path::new("proj/artifacts/cards.yaml")));
        assert!(scope.holds(root, Path::new("artifacts/cards.yaml")));
        assert!(!scope.holds(root, Path::new("proj/other/cards.yaml")));
    }

    /// Eleventh-review counterexample 1: validate drops diagnostics keyed
    /// to an id with `:` (an external's). A local card or verdict id with
    /// `:` is an error, and its diagnostics are kept unkeyed; freeze
    /// refuses such a card.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_id_with_a_colon_is_refused_and_its_errors_are_kept() {
        let r = Repo::new();
        let card = CARD.replace("EXP-1", "EXP:1").replace(
            "      judge: {path: judge.sh}\n",
            "      judge: {path: judge.sh}\n      frozen: {tag: exp-9, card-sha256: x, judge-sha256: y}\n",
        );
        r.write("cards.yaml", &card);
        r.write(
            "verdicts.yaml",
            "artifacts:\n  - id: VERD:1\n    type: experiment-verdict\n    title: v\n",
        );
        r.commit("init");
        let d = r.validate();
        assert!(d.iter().all(|d| d.artifact_id.is_none()), "{d:?}");
        assert_eq!(
            errors(&d, RULE_CARD),
            vec![
                "EXP:1: an experiment card or verdict id cannot contain `:`, which marks an external artifact"
                    .to_string(),
                "VERD:1: an experiment card or verdict id cannot contain `:`, which marks an external artifact"
                    .to_string()
            ]
        );
        r.write("verdicts.yaml", "artifacts: []\n");
        assert!(
            errors(&d, RULE_FROZEN)
                .iter()
                .any(|m| m.starts_with("EXP:1: frozen card was changed")),
            "{d:?}"
        );
        r.write("cards.yaml", &CARD.replace("EXP-1", "EXP:1"));
        let err = freeze_card_in_file(
            "EXP:1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("a card id cannot contain `:`"), "{err}");
    }

    /// Eleventh-review counterexample 2: an absolute source path at a tag
    /// is read under the repository; outside it, it is an error.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_absolute_source_path_at_a_tag_is_read_under_the_repository() {
        assert_eq!(
            move_then_unfreeze_with("rivet.yaml", "{root}/artifacts", "", "artifacts", false),
            vec![UNFROZEN]
        );
        let e = move_then_unfreeze_with("rivet.yaml", "/elsewhere/cards", "", "artifacts", false);
        assert_eq!(
            e,
            vec![
                "source `/elsewhere/cards` in `rivet.yaml` at tag `exp-1` is an absolute path outside the repository, \
                 so the freezes in it cannot be checked"
                    .to_string()
            ]
        );
    }

    /// Eleventh-review counterexample 3: a rivet.yaml the loader reads but
    /// plain YAML refuses (a repeated key in a source's config map) is read
    /// as the loader reads it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_config_the_loader_reads_is_read_at_a_tag() {
        let extra = "    config: {note: first, note: second}\n";
        assert!(rivet_yaml::from_str::<rivet_yaml::Value>(&format!("a:\n{extra}")).is_err());
        assert_eq!(
            move_then_unfreeze_with("rivet.yaml", "artifacts", extra, "artifacts", false),
            vec![UNFROZEN]
        );
    }

    /// Eleventh-review counterexample 4: the config file's name is matched
    /// in any case, as a case-insensitive filesystem opens it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_config_named_in_another_case_is_read_at_a_tag() {
        assert_eq!(
            move_then_unfreeze_with("Rivet.yaml", "artifacts", "", "artifacts", false),
            vec![UNFROZEN]
        );
    }

    /// Eleventh-review false error: a judge checked out with CRLF line
    /// endings (`core.autocrlf`) has the digest of the committed script.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_judge_checked_out_with_crlf_line_endings_still_matches() {
        assert_eq!(judge_digest(b"a\r\nb\n"), judge_digest(b"a\nb\n"));
        assert_ne!(judge_digest(b"a\rb\n"), judge_digest(b"ab\n"));
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        r.write("judge.sh", "#!/bin/sh\r\necho keep\r\n");
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        r.write("judge.sh", "#!/bin/sh\necho change\n");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec!["judge `judge.sh` was changed after freezing".to_string()]
        );
    }

    /// Eleventh-review false error: an artifact file the loader reads but
    /// plain YAML refuses (a repeated key in `fields`) is no error at a tag.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_file_the_loader_reads_is_no_error_at_a_tag() {
        let r = Repo::new();
        let file = "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: a \\ b\n    fields: {note: first, note: second}\n";
        assert!(rivet_yaml::from_str::<rivet_yaml::Value>(file).is_err());
        assert!(crate::formats::generic::parse_generic_yaml(file, None).is_ok());
        r.write("reqs.yaml", file);
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );

        // A freeze in such a file is still recorded: unfreezing is caught.
        let req = file.trim_start_matches("artifacts:\n");
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let frozen = format!("{frozen}{req}");
        assert!(rivet_yaml::from_str::<rivet_yaml::Value>(&frozen).is_err());
        r.write("cards.yaml", &frozen);
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        r.write("cards.yaml", &format!("{CARD}{req}"));
        r.commit("back to the draft");
        assert_eq!(errors(&r.validate(), RULE_FROZEN), vec![UNFROZEN]);
    }

    /// Twelfth-review counterexample 3: `supersedes` naming a card that is
    /// not this project's (an external's) is an error.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn supersedes_must_name_a_card_of_this_project() {
        let r = Repo::new();
        r.write(
            "cards.yaml",
            &CARD.replace(
                "      - type: informs\n        target: REQ-1\n",
                "      - type: informs\n        target: REQ-1\n      - type: supersedes\n        target: lab:EXP-9\n",
            ),
        );
        r.commit("init");
        assert_eq!(
            errors(&r.validate(), RULE_CARD),
            vec![
                "supersedes lab:EXP-9, which is not an experiment card of this project; \
                 only a card frozen here is superseded"
                    .to_string()
            ]
        );
    }

    /// Twelfth-review false error: a judge reached through a symbolic link
    /// is read through the link at the tag, as in the checkout.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_linked_judge_is_read_through_its_link_at_the_tag() {
        let r = Repo::new();
        std::fs::create_dir_all(r.root().join("tools")).unwrap();
        r.write("tools/judge-impl.sh", "#!/bin/sh\necho keep\n");
        std::fs::remove_file(r.root().join("judge.sh")).unwrap();
        std::os::unix::fs::symlink("tools/judge-impl.sh", r.root().join("judge.sh")).unwrap();
        r.commit("init");
        r.freeze("exp-1");
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        r.write("tools/judge-impl.sh", "#!/bin/sh\necho change\n");
        r.commit("change the judge");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec!["judge `judge.sh` was changed after freezing".to_string()]
        );
    }

    /// Twelfth-review false error: a card id written like a number (`0x1F`)
    /// is read at a tag with its text, as the loader reads it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_id_written_like_a_number_keeps_its_text_at_a_tag() {
        let r = Repo::new();
        r.write("cards.yaml", &CARD.replace("id: EXP-1", "id: 0x1F"));
        r.commit("init");
        freeze_card_in_file(
            "0x1F",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
    }

    /// Twelfth-review false error: the stpa-yaml loader reads `-1` in a list
    /// as text; an integer seed written that way still counts.
    // rivet: verifies REQ-430
    #[test]
    fn an_integer_seed_read_as_text_counts() {
        let mut card = parse_generic_yaml_card(CARD);
        card.fields.insert(
            "seeds".to_string(),
            rivet_yaml::Value::Sequence(vec![rivet_yaml::Value::String("-1".to_string())]),
        );
        assert!(
            card_problems(&card).is_empty(),
            "{:?}",
            card_problems(&card)
        );
        card.fields.insert(
            "seeds".to_string(),
            rivet_yaml::Value::Sequence(vec![rivet_yaml::Value::String("one".to_string())]),
        );
        assert_eq!(
            card_problems(&card),
            vec!["`seeds` must list at least one integer seed".to_string()]
        );
    }

    fn parse_generic_yaml_card(text: &str) -> Artifact {
        crate::formats::generic::parse_generic_yaml(text, None)
            .unwrap()
            .remove(0)
    }

    /// Matching a source across Unicode normalization reads only the paths
    /// that agree with it: a malformed file in an unrelated directory (an
    /// ASCII one, another non-ASCII one, or one that only extends a missing
    /// ASCII source) is not read.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn normalization_matching_reads_only_the_agreeing_paths() {
        let r = Repo::new();
        r.write(
            "rivet.yaml",
            "project:\n  name: p\nsources:\n  - path: fe\u{301}\n    format: generic-yaml\n  - path: data\n    format: generic-yaml\n",
        );
        // Each decoy distinct, so each would be its own error if read.
        let broken = |n: &str| format!("artifacts: [\n  frozen-{n}\n");
        for dir in ["other", "z\u{f6}", "data\u{e9}"] {
            std::fs::create_dir_all(r.root().join(dir)).unwrap();
            r.write(&format!("{dir}/broken.yaml"), &broken(dir));
        }
        std::fs::create_dir_all(r.root().join("f\u{e9}")).unwrap();
        r.write("f\u{e9}/cards.yaml", "artifacts: []\n");
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        let scope = ExperimentScope::of(&["cards.yaml"]);
        let none: Vec<Artifact> = Vec::new();
        let check = || {
            errors(
                &validate_experiments(none.iter(), r.root(), Some(&scope)),
                RULE_FROZEN,
            )
        };
        assert!(check().is_empty(), "{:?}", check());
        // The agreeing directory is read: a malformed file there is an error.
        r.write("f\u{e9}/cards.yaml", &broken("match"));
        r.commit("break the matched source");
        r.git(&["tag", "v0.2.0"]);
        let e = check();
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].starts_with("`f\u{e9}/cards.yaml` at tag `v0.2.0` does not parse"),
            "{e:?}"
        );
    }

    /// Thirteenth-review counterexamples 1 and 2: a link with an absolute
    /// target (the card file, or rivet.yaml) is read under the repository;
    /// a link out of the repository under the sources is an error.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_absolute_link_is_read_under_the_repository() {
        // The card file.
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
        std::fs::create_dir_all(r.root().join("real")).unwrap();
        std::fs::write(r.root().join("real/cards.yaml"), CARD).unwrap();
        std::os::unix::fs::symlink(
            r.root().join("real/cards.yaml"),
            r.root().join("artifacts/cards.yaml"),
        )
        .unwrap();
        let card = r.root().join("artifacts/cards.yaml");
        assert_eq!(
            unfreeze_at(&r, r.root(), &card, &ExperimentScope::of(&["artifacts"])),
            vec![UNFROZEN]
        );
        // rivet.yaml.
        assert_eq!(
            move_then_unfreeze_with("abs-link", "artifacts", "", "artifacts", false),
            vec![UNFROZEN]
        );
        // A link out of the repository.
        let r = Repo::new();
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
        std::os::unix::fs::symlink(outside.path(), r.root().join("artifacts/shared")).unwrap();
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        let none: Vec<Artifact> = Vec::new();
        let e = errors(
            &validate_experiments(
                none.iter(),
                r.root(),
                Some(&ExperimentScope::of(&["artifacts"])),
            ),
            RULE_FROZEN,
        );
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(
            e[0].starts_with("`artifacts/shared` at tag `v0.1.0` links to")
                && e[0].ends_with(
                    "outside the repository, so the freezes behind it cannot be checked"
                ),
            "{e:?}"
        );
    }

    /// Thirteenth-review counterexample 3: a rivet.yaml that is not
    /// committed is an error; a tag whose tree holds no rivet.yaml at all
    /// is read whole, so moving the sources does not hide its freezes.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_uncommitted_config_is_an_error_and_a_tag_without_one_is_read_whole() {
        let r = Repo::new();
        r.write(".gitignore", "rivet.yaml\n");
        r.write("rivet.yaml", "project:\n  name: p\n");
        r.write("cards.yaml", "artifacts: []\n");
        // Read whole, a file outside today's sources that does not parse is
        // skipped: no config named it as a source.
        std::fs::create_dir_all(r.root().join("notes")).unwrap();
        r.write("notes/broken.yaml", "artifacts: [\n  frozen-notes\n");
        // With no tag nothing is recorded, so an untracked config is no
        // error yet; once a tag exists it is.
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
        let old = r.root().join("artifacts/cards.yaml");
        std::fs::write(&old, CARD).unwrap();
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &old,
            &store_of(load_file(&old)),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["artifacts"]),
        )
        .unwrap_err();
        // With the config committed later, the tag still holds none.
        std::fs::remove_file(r.root().join("rivet.yaml")).unwrap();
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &old,
            &store_of(load_file(&old)),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["artifacts"]),
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        r.git(&["mv", "artifacts", "exps"]);
        let new = r.root().join("exps/cards.yaml");
        std::fs::write(&new, CARD).unwrap();
        r.commit("move and unfreeze");
        let arts = load_file(&new);
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), r.root(), Some(&ExperimentScope::of(&["exps"]))),
                RULE_FROZEN
            ),
            vec![UNFROZEN]
        );
        r.write("rivet.yaml", "project:\n  name: p\n");
        let e = errors(
            &validate_experiments(arts.iter(), r.root(), Some(&ExperimentScope::of(&["exps"]))),
            RULE_FROZEN,
        );
        assert!(
            e.iter()
                .any(|m| m.starts_with("`rivet.yaml` (or the file it links to) is not committed")),
            "{e:?}"
        );
    }

    /// Thirteenth-review counterexample 4: a card frozen in a parent of the
    /// tag commit under another file name still counts as frozen before.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_freeze_in_a_parent_under_another_file_name_counts() {
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        r.commit("freeze, not tagged");
        r.git(&["mv", "cards.yaml", "experiments.yaml"]);
        r.commit("rename");
        r.git(&["tag", "exp-1"]);
        let arts = load_file(&r.root().join("experiments.yaml"));
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), r.root(), Some(&ExperimentScope::of(&["."]))),
                RULE_FROZEN
            ),
            vec![
                "tag `exp-1` is not on the commit that froze the card (the card was already frozen in its parent); \
                 a card is frozen once, and the tag goes on the freeze commit"
                    .to_string()
            ]
        );
    }

    /// Thirteenth-review false error: a branch named like the tag does not
    /// block freezing; only a tag does.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_branch_named_like_the_tag_does_not_block_freeze() {
        let r = Repo::new();
        r.commit("init");
        r.git(&["branch", "exp-1"]);
        r.freeze("exp-1");
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
    }

    /// Thirteenth-review false error: a held-out file checked out with CRLF
    /// line endings matches the sha256 of its LF text (and its own).
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_held_out_file_with_crlf_line_endings_still_matches() {
        let r = Repo::new();
        let lf = "a,b\n1,2\n";
        r.write("held.csv", lf);
        r.write(
            "cards.yaml",
            &CARD.replace(
                "      judge: {path: judge.sh}\n",
                &format!(
                    "      judge: {{path: judge.sh}}\n      held-out: {{path: held.csv, sha256: \"{}\"}}\n",
                    sha256_hex(lf.as_bytes())
                ),
            ),
        );
        r.commit("init");
        r.freeze("exp-1");
        r.write("held.csv", "a,b\r\n1,2\r\n");
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        r.write("held.csv", "a,b\n1,3\n");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec!["held-out `held.csv` does not match its sha256".to_string()]
        );
    }

    /// Thirteenth-review false error: a card the stpa-yaml loader reads
    /// (`-1` kept as text) freezes and validates clean at its tag.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_read_by_the_stpa_yaml_loader_freezes_and_checks_clean() {
        let r = Repo::new();
        let text = CARD.replace("seeds: [1, 2]", "seeds: [-1, 2]");
        r.write("cards.yaml", &text);
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: cards.yaml\n    format: stpa-yaml\n",
        );
        r.commit("init");
        let path = r.root().join("cards.yaml");
        let load = || -> Vec<Artifact> {
            crate::yaml_hir::extract_schema_driven(
                &std::fs::read_to_string(&path).unwrap(),
                &experiment_schema(),
                Some(&path),
            )
            .artifacts
            .into_iter()
            .map(|sa| {
                let mut a = sa.artifact;
                a.source_file = Some(path.clone());
                a
            })
            .collect()
        };
        let generic = load_file(&path);
        assert_ne!(card_digest(&load()[0]), card_digest(&generic[0]));
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &path,
            &store_of(load()),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        let arts = load();
        let d = validate_experiments(arts.iter(), r.root(), Some(&ExperimentScope::of(&["."])));
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
    }

    /// Fourteenth-review counterexamples: a rivet.yaml link that cannot be
    /// followed within the repository at a tag (out of it, or absolute to
    /// a path another checkout does not have) is an error, and a link to
    /// an untracked file outside the repository is not a committed config.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_config_link_that_cannot_be_followed_is_an_error() {
        let link_error = "`rivet.yaml` at tag `exp-1` is a link that cannot be followed within the repository, \
                          so the sources it names cannot be read; link it by a relative path to a committed file";
        // Out of the repository.
        let r = Repo::new();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("rivet.yaml"), "project:\n  name: p\n").unwrap();
        std::fs::remove_file(r.root().join("rivet.yaml")).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("rivet.yaml"),
            r.root().join("rivet.yaml"),
        )
        .unwrap();
        r.commit("init");
        r.git(&["tag", "exp-1"]);
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(e.contains(&link_error.to_string()), "{e:?}");
        assert!(
            e.iter()
                .any(|m| m.starts_with("`rivet.yaml` (or the file it links to) is not committed")),
            "{e:?}"
        );

        // Absolute into the repository: followed here, not in a clone
        // elsewhere.
        let r = Repo::new();
        std::fs::create_dir_all(r.root().join("conf")).unwrap();
        r.write("conf/rivet.yaml", "project:\n  name: p\n");
        std::fs::remove_file(r.root().join("rivet.yaml")).unwrap();
        std::os::unix::fs::symlink(
            r.root().join("conf/rivet.yaml"),
            r.root().join("rivet.yaml"),
        )
        .unwrap();
        r.commit("init");
        r.git(&["tag", "exp-1"]);
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        let clone = tempfile::tempdir().unwrap();
        let o = Command::new("git")
            .args(["clone", "-q"])
            .arg(r.root())
            .arg(clone.path().join("c"))
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let none: Vec<Artifact> = Vec::new();
        let e = errors(
            &validate_experiments(
                none.iter(),
                &clone.path().join("c"),
                Some(&ExperimentScope::of(&["."])),
            ),
            RULE_FROZEN,
        );
        assert!(e.contains(&link_error.to_string()), "{e:?}");
    }

    /// Fourteenth-review counterexample: an on-disk schema may relax
    /// `judges` to many targets; a verdict still judges exactly one card.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_judging_two_cards_fails_validate() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.verdict(&tagged);
        let v = std::fs::read_to_string(r.root().join("verdicts.yaml")).unwrap();
        r.write(
            "verdicts.yaml",
            &v.replace(
                "target: EXP-1",
                "target: EXP-1\n      - type: judges\n        target: EXP-2",
            ),
        );
        assert_eq!(
            errors(&r.validate(), RULE_VERDICT),
            vec!["judges 2 cards; a verdict judges exactly one".to_string()]
        );
    }

    /// Thirty-first-review finding 1: an artifact that is not a card, with
    /// a `frozen` field naming a tag, records no freeze and is no copy.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_non_card_with_a_frozen_field_is_no_freeze() {
        for tag in ["v1.0", "exp-1"] {
            let r = Repo::new();
            r.commit("init");
            r.freeze("exp-1");
            let cards = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
            r.write(
                "cards.yaml",
                &format!(
                    "{cards}  - id: REL-1\n    type: requirement\n    title: release record\n    status: draft\n    fields:\n      frozen: {{tag: {tag}, date: \"2026-12-01\"}}\n"
                ),
            );
            r.commit("a release record");
            r.git(&["tag", "v1.0"]);
            let d = r.validate();
            assert!(errors(&d, RULE_FROZEN).is_empty(), "{tag}: {d:?}");
        }
    }

    /// Thirty-first-review finding 2: a freeze squash-merged into main
    /// makes a commit that does not descend from the freeze's tag; a later
    /// tag on main still holds the card only as frozen, while a tag from
    /// before the freeze may hold the draft.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_tag_after_a_squash_merged_freeze_holds_the_card_only_as_frozen() {
        let r = Repo::new();
        r.commit("init");
        r.git(&["tag", "draft"]);
        r.git(&["checkout", "-q", "-b", "feat"]);
        r.freeze("exp-1");
        r.git(&["checkout", "-q", "-"]);
        r.git(&["merge", "-q", "--squash", "feat"]);
        r.commit("squash the freeze");
        r.git(&["branch", "-q", "-D", "feat"]);
        r.git(&["tag", "v1.0"]);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let edited = frozen
            .replace("at least 20%", "at least 5%")
            .lines()
            .filter(|l| !l.trim_start().starts_with("frozen:"))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        r.write("cards.yaml", &edited);
        r.commit("an edited copy");
        r.git(&["tag", "v1.1"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "`cards.yaml` at tag `v1.1` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
                 a frozen card is never edited"
                    .to_string()
            ]
        );
    }

    /// Thirty-second-review finding: the digest quoted in a file the project
    /// does not load (a report cherry-picked onto a release branch forked
    /// before the freeze) does not make that branch's draft a changed copy.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn the_digest_quoted_outside_the_card_sources_is_no_freeze() {
        let r = Repo::new();
        r.commit("init");
        r.git(&["branch", "rel2"]);
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        // The 64 hex characters after the `card-sha256` key.
        let rest = &frozen[frozen.find("card-sha256").unwrap() + "card-sha256".len()..];
        let start = rest.find(|c: char| c.is_ascii_hexdigit()).unwrap();
        let digest = rest[start..start + 64].to_string();
        assert!(digest.chars().all(|c| c.is_ascii_hexdigit()), "{digest}");
        std::fs::create_dir_all(r.root().join("docs")).unwrap();
        r.write("docs/report.txt", &format!("frozen card digest {digest}\n"));
        let report = r.commit("a report quoting the digest");
        r.git(&["checkout", "-q", "rel2"]);
        r.git(&["cherry-pick", &report]);
        r.git(&["tag", "rel-2.1"]);
        r.git(&["checkout", "-q", "-"]);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
    }

    /// Thirty-third-review finding 1: a later tag whose card file holds an
    /// edited second entry beside the intact freeze fails, though one entry
    /// is the freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_with_an_edited_second_entry_beside_the_freeze_fails() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let start = frozen.find("  - id: EXP-1").unwrap();
        let second: String = frozen[start..]
            .replace("at least 20%", "at least 5%")
            .lines()
            .filter(|l| !l.trim_start().starts_with("frozen:"))
            .map(|l| format!("{l}\n"))
            .collect();
        r.write("cards.yaml", &format!("{frozen}{second}"));
        r.commit("a second, edited entry");
        r.git(&["tag", "v2"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "`cards.yaml` at tag `v2` holds 2 entries for EXP-1, frozen at tag `exp-1`; \
                 a card is one entry, and a frozen card is never edited"
                    .to_string()
            ]
        );
    }

    /// Thirty-third-review finding 2: a later tag whose card sources do not
    /// hold the frozen card (removed, or moved to another kind of source)
    /// fails, though the card is back at HEAD.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_without_the_frozen_card_fails() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let start = frozen.find("  - id: EXP-1").unwrap();
        r.write("cards.yaml", &frozen[..start]);
        r.commit("the card is gone");
        r.git(&["tag", "v2"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "tag `v2` comes after tag `exp-1`, where EXP-1 was frozen, and its card sources do not \
                 hold EXP-1; a frozen card stays where freezes are checked"
                    .to_string()
            ]
        );
    }

    /// Thirty-fourth-review finding 1: a tag the freeze reached by a squash
    /// merge comes after it, so one whose card sources dropped the card
    /// fails, as a tag descending from the freeze does.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_tag_after_a_squash_merged_freeze_without_the_card_fails() {
        let r = Repo::new();
        r.commit("init");
        r.git(&["checkout", "-q", "-b", "feat"]);
        r.freeze("exp-1");
        r.git(&["checkout", "-q", "-"]);
        r.git(&["merge", "-q", "--squash", "feat"]);
        r.commit("squash the freeze");
        r.git(&["branch", "-q", "-D", "feat"]);
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        std::fs::remove_file(r.root().join("cards.yaml")).unwrap();
        r.commit("the card is gone");
        r.git(&["tag", "v2"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "tag `v2` comes after tag `exp-1`, where EXP-1 was frozen, and its card sources do not \
                 hold EXP-1; a frozen card stays where freezes are checked"
                    .to_string()
            ]
        );
    }

    /// Thirty-fourth-review finding 2: after a squash-merged freeze, a tag
    /// that moved the card to another file and edited it fails: the
    /// history searched is that of the file that held the freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_squash_merged_freeze_moved_and_edited_at_a_later_tag_fails() {
        let r = Repo::new();
        r.commit("init");
        r.git(&["checkout", "-q", "-b", "feat"]);
        r.freeze("exp-1");
        r.git(&["checkout", "-q", "-"]);
        r.git(&["merge", "-q", "--squash", "feat"]);
        r.commit("squash the freeze");
        r.git(&["branch", "-q", "-D", "feat"]);
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let edited = frozen
            .replace("at least 20%", "at least 5%")
            .lines()
            .filter(|l| !l.trim_start().starts_with("frozen:"))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        r.write("other.yaml", &edited);
        std::fs::remove_file(r.root().join("cards.yaml")).unwrap();
        r.commit("moved and edited");
        r.git(&["tag", "v2"]);
        std::fs::remove_file(r.root().join("other.yaml")).unwrap();
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "`other.yaml` at tag `v2` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
                 a frozen card is never edited"
                    .to_string()
            ]
        );
    }

    /// A tag the freeze's tag descends from comes before it, even when its
    /// history holds the freeze (the block was committed before the tag was
    /// set) and the card is gone at that tag: nothing is checked there.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_tag_before_the_freezes_tag_is_not_checked_though_its_history_holds_the_freeze() {
        let r = Repo::new();
        r.commit("init");
        // Sorted first among the tags, and placed before everything else.
        r.git(&["tag", "a0"]);
        let schema = crate::schema::Schema::merge(&[
            crate::embedded::load_embedded_schema("common").unwrap(),
            crate::embedded::load_embedded_schema("experiment").unwrap(),
        ]);
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let freeze = r.commit("freeze, tagged later");
        std::fs::remove_file(r.root().join("cards.yaml")).unwrap();
        r.commit("card set aside");
        r.git(&["tag", "mid"]);
        r.git(&["checkout", "-q", &freeze, "--", "cards.yaml"]);
        r.commit("card back as frozen");
        r.git(&["tag", "exp-1"]);
        assert_eq!(errors(&r.validate(), RULE_FROZEN), Vec::<String>::new());
    }

    /// Two tags placed by their history are told apart: a tag from before
    /// a squash-merged freeze holds the draft, and a later one holding an
    /// edited draft (no frozen block left in it) fails.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn tags_placed_by_their_history_are_placed_one_by_one() {
        let r = Repo::new();
        r.commit("init");
        // Sorted before `v2`, so its placement is found first.
        r.git(&["tag", "draft"]);
        r.git(&["checkout", "-q", "-b", "feat"]);
        r.freeze("exp-1");
        r.git(&["checkout", "-q", "-"]);
        r.git(&["merge", "-q", "--squash", "feat"]);
        r.commit("squash the freeze");
        r.git(&["branch", "-q", "-D", "feat"]);
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write("cards.yaml", &CARD.replace("at least 20%", "at least 5%"));
        r.commit("the draft, edited, over the freeze");
        r.git(&["tag", "v2"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "`cards.yaml` at tag `v2` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
                 a frozen card is never edited"
                    .to_string()
            ]
        );
    }

    /// Only a file that held the freeze at its own tag is searched: a copy
    /// of the frozen card once committed in another file, on a branch the
    /// freeze's tag does not reach, does not place that branch's tags
    /// after the freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_frozen_copy_in_a_file_that_did_not_hold_the_freeze_does_not_place_a_tag() {
        let r = Repo::new();
        r.write("other.yaml", "artifacts: []\n");
        r.commit("init");
        r.git(&["branch", "rel"]);
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.git(&["checkout", "-q", "rel"]);
        r.write("other.yaml", &frozen);
        std::fs::remove_file(r.root().join("cards.yaml")).unwrap();
        r.commit("a copy of the freeze in another file");
        r.write("other.yaml", "artifacts: []\n");
        r.write("cards.yaml", &CARD.replace("at least 20%", "at least 5%"));
        r.commit("the copy gone, the draft edited");
        r.git(&["tag", "rel-1"]);
        r.git(&["checkout", "-q", "-"]);
        assert_eq!(errors(&r.validate(), RULE_FROZEN), Vec::<String>::new());
    }

    /// A tag whose history git cannot read (an object missing) cannot be
    /// placed after a squash-merged freeze, and says so.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_tag_whose_history_cannot_be_read_is_reported() {
        let r = Repo::new();
        r.commit("init");
        r.git(&["checkout", "-q", "-b", "feat"]);
        r.freeze("exp-1");
        r.git(&["checkout", "-q", "-"]);
        r.git(&["merge", "-q", "--squash", "feat"]);
        r.commit("squash the freeze");
        r.git(&["branch", "-q", "-D", "feat"]);
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write("cards.yaml", "artifacts: []\n# between\n");
        r.commit("a file no tag holds");
        let between = r.git(&["rev-parse", "HEAD:cards.yaml"]);
        r.write("cards.yaml", &CARD.replace("at least 20%", "at least 5%"));
        r.commit("the draft, edited, over the freeze");
        r.git(&["tag", "v2"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        // The history search reads that blob; placing the tags does not.
        std::fs::remove_file(
            r.root()
                .join(".git/objects")
                .join(&between[..2])
                .join(&between[2..]),
        )
        .unwrap();
        let errs = errors(&r.validate(), RULE_FROZEN);
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert!(
            errs[0].starts_with(
                "cannot read the history of tag `v2`, so whether it comes after tag `exp-1`, \
                 where EXP-1 was frozen, cannot be checked: "
            ),
            "{errs:?}"
        );
    }

    /// Thirty-fourth-review finding 3: a later tag with no card source
    /// file at all does not hold the frozen card either.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_with_no_card_source_files_fails() {
        let r = Repo::new();
        r.write(
            "rivet.yaml",
            "project:\n  name: p\nsources:\n  - path: cards.yaml\n    format: generic-yaml\n",
        );
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        std::fs::remove_file(r.root().join("cards.yaml")).unwrap();
        r.commit("no card sources");
        r.git(&["tag", "v2"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        let arts = r.load();
        let d = validate_experiments(
            arts.iter(),
            r.root(),
            Some(&ExperimentScope::of(&["cards.yaml"])),
        );
        assert_eq!(
            errors(&d, RULE_FROZEN),
            vec![
                "tag `v2` comes after tag `exp-1`, where EXP-1 was frozen, and its card sources do not \
                 hold EXP-1; a frozen card stays where freezes are checked"
                    .to_string()
            ]
        );
    }

    /// Thirty-fourth-review finding 4: an identical second entry in
    /// another file of a later tag's card sources is a second entry too.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_with_the_frozen_card_in_two_files_fails() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write("copy.yaml", &frozen);
        r.commit("a second file");
        r.git(&["tag", "v2"]);
        std::fs::remove_file(r.root().join("copy.yaml")).unwrap();
        r.commit("restore");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "tag `v2` holds 2 entries for EXP-1 in its card sources (`cards.yaml`, `copy.yaml`), \
                 frozen at tag `exp-1`; a card is one entry, and a frozen card is never edited"
                    .to_string()
            ]
        );
    }

    /// Thirty-fourth-review finding 6: `.git/info/grafts` does not cut a
    /// later tag off from the freeze; git reads no graft file.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_graft_does_not_hide_a_later_tag() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let edited = frozen
            .replace("at least 20%", "at least 5%")
            .lines()
            .filter(|l| !l.trim_start().starts_with("frozen:"))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        r.write("cards.yaml", &edited);
        let v2 = r.commit("an edited copy");
        r.git(&["tag", "v2"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        let want = vec![
            "`cards.yaml` at tag `v2` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
             a frozen card is never edited"
                .to_string(),
        ];
        assert_eq!(errors(&r.validate(), RULE_FROZEN), want);
        r.git(&["config", "advice.graftFileDeprecated", "false"]);
        std::fs::write(r.root().join(".git/info/grafts"), format!("{v2}\n")).unwrap();
        assert_eq!(errors(&r.validate(), RULE_FROZEN), want);
    }

    /// Thirty-third-review finding 3: the digest quoted by another artifact
    /// in the card's own file, on a branch forked before the freeze, does
    /// not make that branch's draft a changed copy.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn the_digest_quoted_beside_the_draft_is_no_freeze() {
        let r = Repo::new();
        r.commit("init");
        r.git(&["branch", "rel"]);
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let rest = &frozen[frozen.find("card-sha256").unwrap() + "card-sha256".len()..];
        let start = rest.find(|c: char| c.is_ascii_hexdigit()).unwrap();
        let digest = rest[start..start + 64].to_string();
        r.git(&["checkout", "-q", "rel"]);
        let draft = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write(
            "cards.yaml",
            &format!(
                "{draft}  - id: DD-1\n    type: requirement\n    title: d\n    status: draft\n    description: card-sha256 {digest}\n"
            ),
        );
        r.commit("a note quoting the digest");
        r.git(&["tag", "rel-1.1"]);
        r.git(&["checkout", "-q", "-"]);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
    }

    /// Twenty-eighth-review counterexample: an on-disk schema may make
    /// `judges` and `judge-output` optional; a verdict with no card, or with
    /// no judge output, still fails, whatever the schema says.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_without_a_card_or_judge_output_fails_whatever_the_schema() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.verdict(&tagged);
        let v = std::fs::read_to_string(r.root().join("verdicts.yaml")).unwrap();
        r.write(
            "verdicts.yaml",
            &v.replace(
                "    links:\n      - type: judges\n        target: EXP-1\n",
                "",
            )
            .replace(&tagged, "0000000000000000000000000000000000000000"),
        );
        assert_eq!(
            errors(&r.validate(), RULE_VERDICT),
            vec!["judges no card; a verdict judges exactly one".to_string()]
        );
        r.write(
            "verdicts.yaml",
            &v.lines()
                .filter(|l| !l.contains("judge-output"))
                .map(|l| format!("{l}\n"))
                .collect::<String>(),
        );
        assert_eq!(
            errors(&r.validate(), RULE_VERDICT),
            vec!["`judge-output`: is missing".to_string()]
        );
    }

    /// Fifteenth-review counterexample: a freeze committed with a rivet.yaml
    /// that does not name the card's source would be lost once the sources
    /// move. freeze refuses a config that is not committed as it is, and a
    /// freeze not found through its tag's config fails validate at once.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_freeze_must_be_found_through_the_config_committed_with_its_tag() {
        let config = |srcs: &str| format!("project:\n  name: p\nsources:\n{srcs}");
        let both = "  - path: artifacts\n    format: generic-yaml\n  - path: experiments\n    format: generic-yaml\n";
        let old = "  - path: artifacts\n    format: generic-yaml\n";
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        r.write("rivet.yaml", &config(old));
        std::fs::create_dir_all(r.root().join("experiments")).unwrap();
        let card = r.root().join("experiments/exp.yaml");
        std::fs::write(&card, CARD).unwrap();
        r.commit("init");
        let scope = ExperimentScope::of(&["artifacts", "experiments"]);
        let freeze = || {
            freeze_card_in_file(
                "EXP-1",
                "exp-1",
                &card,
                &store_of(load_file(&card)),
                &experiment_schema(),
                r.root(),
                &scope,
            )
        };
        // The config naming the new source is not committed: refused.
        r.write("rivet.yaml", &config(both));
        let err = freeze().unwrap_err().to_string();
        assert!(err.contains("is not committed as it is"), "{err}");
        // Committed, the freeze goes ahead; the freeze commit then carries
        // the old config (as a commit of only the card would).
        r.commit("name the experiments source");
        freeze().unwrap();
        // Another card with the same frozen block, where the old config
        // does load from: a match is on id and block together.
        let frozen = std::fs::read_to_string(&card).unwrap();
        std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
        r.write("artifacts/other.yaml", &frozen.replace("EXP-1", "EXP-9"));
        r.write("rivet.yaml", &config(old));
        r.commit("freeze, with the config that does not name the source");
        r.git(&["tag", "exp-1"]);
        r.write("rivet.yaml", &config(both));
        r.commit("name it again");
        let arts = load_file(&card);
        let e = errors(
            &validate_experiments(arts.iter(), r.root(), Some(&scope)),
            RULE_FROZEN,
        );
        let lost = "the freeze is not where the rivet.yaml committed at tag `exp-1` loads cards from, \
                    so it would be lost once the sources move; commit rivet.yaml with the freeze";
        assert!(e.contains(&lost.to_string()), "{e:?}");
    }

    /// Fifteenth-review weak spots: held-out data needs its sha256, and a
    /// verdict value is one of the four.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn held_out_needs_a_sha256_and_a_verdict_one_of_four_values() {
        let mut card = parse_generic_yaml_card(CARD);
        card.fields.insert(
            "held-out".to_string(),
            rivet_yaml::from_str::<rivet_yaml::Value>("{path: held.csv}").unwrap(),
        );
        assert_eq!(
            card_problems(&card),
            vec![
                "`held-out` needs a `path` and its `sha256`, so the data is fixed by the card"
                    .to_string()
            ]
        );
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.verdict(&tagged);
        assert!(
            errors(&r.validate(), RULE_VERDICT).is_empty(),
            "{:?}",
            r.validate()
        );
        let v = std::fs::read_to_string(r.root().join("verdicts.yaml")).unwrap();
        r.write(
            "verdicts.yaml",
            &v.replace("verdict: keep", "verdict: passed"),
        );
        assert_eq!(
            errors(&r.validate(), RULE_VERDICT),
            vec![
                "`verdict` is `passed`; it is one of keep, tie, inconclusive, invalid".to_string()
            ]
        );
    }

    /// Sixteenth-review counterexample: a second `frozen` key that only the
    /// stpa-yaml loader reads (a later top-level key, with `fields:` holding
    /// a non-block) is still a recorded freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_freeze_either_loader_reads_is_recorded() {
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let text = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let line = text
            .lines()
            .find(|l| l.trim_start().starts_with("frozen:"))
            .unwrap()
            .to_string();
        let shadowed = format!(
            "{}    {}\n",
            text.replace(&line, "      frozen: pending"),
            line.trim_start()
        );
        // The generic loader sees no freeze here; the stpa-yaml loader does.
        assert!(generic_freezes(&shadowed).unwrap().is_empty());
        assert_eq!(frozen_in_bytes(shadowed.as_bytes()).unwrap().len(), 1);
        r.write("cards.yaml", &shadowed);
        r.commit("freeze, shadowed");
        r.git(&["tag", "exp-1"]);
        r.write("cards.yaml", "artifacts: []\n");
        r.commit("remove the card");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "EXP-1 was frozen at tag `exp-1` and is no longer in the project; \
                 a frozen card stays, and a follow-up is a new card that supersedes it"
                    .to_string()
            ]
        );
    }

    /// Sixteenth-review weak spot: a second entry for a frozen card in its
    /// file (which overlapping sources would not report as a duplicate id)
    /// is an error.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_frozen_card_is_one_entry_in_its_file() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let text = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        // Other entries in the file are not the card's.
        let others = "  - id: REQ-7\n    type: requirement\n    title: a\n  - id: REQ-8\n    type: requirement\n    title: b\n";
        r.write("cards.yaml", &format!("{text}{others}"));
        assert!(
            !errors(&r.validate(), RULE_FROZEN)
                .iter()
                .any(|m| m.contains("entries in")),
            "{:?}",
            r.validate()
        );
        let edited = CARD
            .trim_start_matches("artifacts:\n")
            .replace("at least 20%", "at least 5%");
        r.write("cards.yaml", &format!("{text}{edited}"));
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(
            e.contains(&"EXP-1 has 2 entries in `cards.yaml`; a card is one entry".to_string()),
            "{e:?}"
        );
    }

    /// Sixteenth-review false error: rivet's pre-commit hook runs validate
    /// before the freeze commit, when the tag cannot exist yet. A freeze not
    /// committed yet warns; once committed, a missing tag is an error.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_freeze_not_committed_yet_only_warns_that_its_tag_is_missing() {
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let d = r.validate();
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
        assert!(
            d.iter().any(|d| d.severity == Severity::Warning
                && d.message
                    == "frozen for tag `exp-1`, which does not exist yet: commit the freeze, then tag that commit"),
            "{d:?}"
        );
        r.commit("freeze");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec!["frozen tag `exp-1`: `exp-1` is not a tag in this repository".to_string()]
        );
    }

    /// Seventeenth-review counterexample: with an empty `project.name` a
    /// project is found at a tag only by its path, so moving it hid its
    /// freezes. An empty name is an error, and freeze refuses it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_empty_project_name_is_refused() {
        let r = Repo::new();
        r.commit("init");
        let unnamed = ExperimentScope {
            project_name: " ".to_string(),
            sources: vec![".".to_string()],
        };
        let arts = r.load();
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), r.root(), Some(&unnamed)),
                RULE_CARD
            ),
            vec![
                "`project.name` is empty: a project that loads the experiment schema is found at \
                 earlier tags by its path or its name, so it needs a name"
                    .to_string()
            ]
        );
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &unnamed,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("while `project.name` is empty"), "{err}");
    }

    /// Seventeenth-review counterexample: a card with no source file (a
    /// reqif source sets none) is not in a card source.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_with_no_source_file_is_not_in_a_card_source() {
        let r = Repo::new();
        r.commit("init");
        let mut arts = r.load();
        arts[0].source_file = None;
        assert_eq!(
            errors(
                &validate_experiments(arts.iter(), r.root(), Some(&ExperimentScope::of(&["."]))),
                RULE_CARD
            ),
            vec![
                "experiment card in `a source with no file`, which is not in a generic-yaml or stpa-yaml source; \
                 cards live there, where recorded freezes are checked"
                    .to_string()
            ]
        );
    }

    /// Seventeenth-review false error: a tag name git refuses would freeze
    /// a card that can never be tagged; freeze refuses it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn freeze_refuses_a_tag_name_git_refuses() {
        let r = Repo::new();
        r.commit("init");
        for bad in ["exp-1.lock", "exp.", "a//b", ".exp", "x/"] {
            let err = freeze_card_in_file(
                "EXP-1",
                bad,
                &r.root().join("cards.yaml"),
                &r.store(),
                &experiment_schema(),
                r.root(),
                &ExperimentScope::of(&["."]),
            )
            .unwrap_err()
            .to_string();
            assert!(
                err.contains("not a tag name git accepts")
                    || err.contains("not an accepted tag name"),
                "{bad}: {err}"
            );
        }
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-1.lock",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("`exp-1.lock` is not a tag name git accepts"),
            "{err}"
        );
    }

    /// Eighteenth-review counterexamples C1 and C2: the card digest cannot
    /// fail or collide. A null map key once made every version of a card
    /// hash as empty input, and `.inf`, `-.inf`, `.nan` and `~` hashed
    /// alike.
    // rivet: verifies REQ-430
    #[test]
    fn the_card_digest_neither_fails_nor_collides() {
        let empty = sha256_hex(b"");
        let with = |extra: &str, prediction: &str| {
            let text = CARD
                .replace(
                    "config: base.toml}",
                    &format!("config: base.toml, {extra}}}"),
                )
                .replace(
                    "The cached arm is at least 20% faster on every seed.",
                    prediction,
                );
            parse_generic_yaml_card(&text)
        };
        let a = with("opts: {null: on}", "one");
        let b = with("opts: {null: on}", "two");
        assert_ne!(card_digest(&a), empty);
        assert_ne!(card_digest(&a), card_digest(&b));
        let digests: Vec<String> = [".inf", "-.inf", ".nan", "~", "1.0", "1", "'1'"]
            .iter()
            .map(|v| card_digest(&with(&format!("bound: {v}"), "one")))
            .collect();
        for (i, d) in digests.iter().enumerate() {
            for e in &digests[i + 1..] {
                assert_ne!(d, e, "{digests:?}");
            }
        }
    }

    /// Eighteenth-review counterexample C3: a frozen block with an extra
    /// key at a tag is still a recorded freeze, so removing it is caught
    /// and the card is not frozen again.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_malformed_frozen_block_at_a_tag_is_recorded() {
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let text = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write(
            "cards.yaml",
            &text.replacen("tag: ", "note: pilot, tag: ", 1),
        );
        r.commit("freeze, with a note in the block");
        r.git(&["tag", "exp-1"]);
        r.write("cards.yaml", CARD);
        r.commit("back to the draft");
        assert_eq!(errors(&r.validate(), RULE_FROZEN), vec![UNFROZEN]);
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-2",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("was frozen at tag `exp-1`"), "{err}");
    }

    /// Eighteenth-review counterexample C4: when a parent of the tag commit
    /// holds a file that does not parse, whether the card was frozen there
    /// cannot be known; that is an error, not a pass.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_unreadable_parent_fails_the_frozen_before_check() {
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write("cards.yaml", &format!("{frozen}oops: [\n"));
        r.commit("freeze, with a typo in the file");
        r.write("cards.yaml", &frozen);
        r.commit("fix the typo");
        r.git(&["tag", "exp-1"]);
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(
            e.iter().any(|m| m.starts_with(
                "whether the card was frozen before tag `exp-1` cannot be checked: `cards.yaml` at tag"
            )),
            "{e:?}"
        );
    }

    /// Eighteenth-review false errors: freeze refuses a judge that the tag
    /// could not hold (a link out of the repository), and a link out of the
    /// repository to a file the loader does not read is no error.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn freeze_needs_the_judge_at_head_and_a_non_yaml_link_out_is_no_error() {
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("judge.sh"), "#!/bin/sh\necho keep\n").unwrap();
        std::fs::write(outside.path().join("hosts"), "127.0.0.1 localhost\n").unwrap();
        let r = Repo::new();
        std::fs::remove_file(r.root().join("judge.sh")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("judge.sh"), r.root().join("judge.sh"))
            .unwrap();
        std::os::unix::fs::symlink(outside.path().join("hosts"), r.root().join("hosts.txt"))
            .unwrap();
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("judge `judge.sh` is not committed as it is"),
            "{err}"
        );
        // A link out to a .yml file is read by the loader: an error.
        let r = Repo::new();
        std::fs::write(outside.path().join("more.yml"), "artifacts: []\n").unwrap();
        std::os::unix::fs::symlink(outside.path().join("more.yml"), r.root().join("more.yml"))
            .unwrap();
        r.commit("init");
        r.git(&["tag", "v0.1.0"]);
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(
            e.iter()
                .any(|m| m.starts_with("`more.yml` at tag `v0.1.0` links to")),
            "{e:?}"
        );
    }

    /// Nineteenth-review counterexample: at the tag the card is read by the
    /// loader that loads it. A prediction written both under `fields:` (B)
    /// and later at the item's top level (A) reads as B to the generic
    /// loader and A to the stpa-yaml one; a generic-yaml project's tag that
    /// pre-registers B does not pass for a card frozen with A.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn the_card_at_the_tag_is_read_by_its_own_loader() {
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let a = "The cached arm is at least 20% faster on every seed.";
        let shadowed = format!(
            "{}    prediction: {a}\n",
            frozen.replace(a, "The cached arm is slower.")
        );
        // The two loaders now disagree on the prediction.
        let [generic, stpa] = readings_by_loader(&shadowed, "EXP-1");
        assert_ne!(card_digest(&generic.unwrap()), card_digest(&stpa.unwrap()));
        r.write("cards.yaml", &shadowed);
        r.commit("freeze, the tag holds prediction B for the generic loader");
        r.git(&["tag", "exp-1"]);
        r.write("cards.yaml", &frozen);
        r.commit("the frozen text back");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(
            e.contains(
                &"the card at tag `exp-1` does not match the frozen digest; the tag was made from another version of the card"
                    .to_string()
            ),
            "{e:?}"
        );
    }

    /// A card the loader that loads it cannot read at the tag fails, even
    /// when the other loader finds it unchanged there: an untitled entry
    /// beside it makes the generic loader reject the file, not the
    /// stpa-yaml one.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_its_own_loader_cannot_read_at_the_tag_fails() {
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let broken = format!("{frozen}  - id: REQ-9\n    type: requirement\n");
        let [generic, stpa] = readings_by_loader(&broken, "EXP-1");
        assert!(generic.is_none());
        assert!(stpa.is_some());
        r.write("cards.yaml", &broken);
        r.commit("freeze, beside an untitled entry");
        r.git(&["tag", "exp-1"]);
        r.write("cards.yaml", &frozen);
        r.commit("the entry removed");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(e.contains(&"the card is not in the project as loaded at tag `exp-1`; the tag was made from another version of the card".to_string()), "{e:?}");
    }

    /// Twentieth-review false error: freeze sets a card approved, and an
    /// approved card without a description warns for good (adding one
    /// would edit the frozen card), so freeze refuses it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn freeze_refuses_a_card_without_a_description() {
        let r = Repo::new();
        r.write(
            "cards.yaml",
            &CARD.replace(
                "    description: Measures validate time with and without the cache.\n",
                "",
            ),
        );
        r.commit("init");
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("cannot be frozen without a description"),
            "{err}"
        );
    }

    /// Twenty-first-review counterexample: at the tag the generic reading is
    /// exactly the generic loader's. A file it refuses (an unknown top-level
    /// key, bytes that are not UTF-8) holds no card it loads there, however
    /// the rest of the file reads.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_tag_file_the_generic_loader_refuses_holds_no_card() {
        for extra in [b"version: 1\n".to_vec(), b"# r\xe9sum\xe9\n".to_vec()] {
            let r = Repo::new();
            r.commit("init");
            freeze_card_in_file(
                "EXP-1",
                "exp-1",
                &r.root().join("cards.yaml"),
                &r.store(),
                &experiment_schema(),
                r.root(),
                &ExperimentScope::of(&["."]),
            )
            .unwrap();
            let frozen = std::fs::read(r.root().join("cards.yaml")).unwrap();
            let mut tagged = frozen.clone();
            tagged.extend_from_slice(&extra);
            std::fs::write(r.root().join("cards.yaml"), &tagged).unwrap();
            r.commit("freeze, with a file the loader refuses");
            r.git(&["tag", "exp-1"]);
            std::fs::write(r.root().join("cards.yaml"), &frozen).unwrap();
            r.commit("the frozen file back");
            let e = errors(&r.validate(), RULE_FROZEN);
            assert!(
                e.contains(&"the card is not in the project as loaded at tag `exp-1`; the tag was made from another version of the card".to_string()),
                "{}: {e:?}",
                String::from_utf8_lossy(&extra)
            );
        }
    }

    /// Twenty-first-review weak spot: the verdict value is matched as
    /// written; `keep ` with a trailing space is not `keep`.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_value_is_matched_as_written() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.verdict(&tagged);
        let v = std::fs::read_to_string(r.root().join("verdicts.yaml")).unwrap();
        r.write(
            "verdicts.yaml",
            &v.replace("verdict: keep", "verdict: \"keep \""),
        );
        assert_eq!(
            errors(&r.validate(), RULE_VERDICT),
            vec!["`verdict` is `keep `; it is one of keep, tie, inconclusive, invalid".to_string()]
        );
    }

    /// The generic loader refuses a file over 10 MiB, so at the tag such a
    /// file holds no card it loads; one of exactly 10 MiB is read.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn the_generic_size_limit_applies_at_the_tag() {
        const LIMIT: usize = 10 * 1024 * 1024; // the generic loader's, as a literal
        for (size, refused) in [(LIMIT, false), (LIMIT + 1, true)] {
            let r = Repo::new();
            r.commit("init");
            freeze_card_in_file(
                "EXP-1",
                "exp-1",
                &r.root().join("cards.yaml"),
                &r.store(),
                &experiment_schema(),
                r.root(),
                &ExperimentScope::of(&["."]),
            )
            .unwrap();
            let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
            let pad = size - frozen.len() - 2;
            let padded = format!("{frozen}#{}\n", "x".repeat(pad));
            assert_eq!(padded.len(), size);
            r.write("cards.yaml", &padded);
            r.commit("freeze, in a padded file");
            r.git(&["tag", "exp-1"]);
            r.write("cards.yaml", &frozen);
            r.commit("the frozen file back");
            let e = errors(&r.validate(), RULE_FROZEN);
            let mismatch = e.iter().any(|m| {
                m.starts_with("the card at tag `exp-1` does not match")
                    || m.starts_with("the card is not in the project as loaded at tag `exp-1`")
            });
            assert_eq!(mismatch, refused, "{size}: {e:?}");
        }
    }

    /// Twenty-second-review counterexample: a tag that holds a second, edited
    /// entry for the card (in its file or another the loader reads) holds a
    /// card the store could load instead of the frozen one: an error, even
    /// once the working tree has one entry again.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_second_entry_for_the_card_at_the_tag_fails() {
        for other_file in [false, true] {
            let r = Repo::new();
            r.commit("init");
            freeze_card_in_file(
                "EXP-1",
                "exp-1",
                &r.root().join("cards.yaml"),
                &r.store(),
                &experiment_schema(),
                r.root(),
                &ExperimentScope::of(&["."]),
            )
            .unwrap();
            let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
            let edited = CARD.replace("at least 20%", "at least 5%");
            if other_file {
                r.write("aa.yaml", &edited);
            } else {
                r.write(
                    "cards.yaml",
                    &format!("{frozen}{}", edited.trim_start_matches("artifacts:\n")),
                );
            }
            r.commit("freeze, with a second entry");
            r.git(&["tag", "exp-1"]);
            r.write("cards.yaml", &frozen);
            let _ = std::fs::remove_file(r.root().join("aa.yaml"));
            r.commit("one entry again");
            let e = errors(&r.validate(), RULE_FROZEN);
            assert!(
                e.contains(
                    &"EXP-1 has 2 entries in the files loaded at tag `exp-1`; a card is one entry"
                        .to_string()
                ),
                "other_file={other_file}: {e:?}"
            );
        }
    }

    /// Twenty-second-review false error: a card the experiment checks cannot
    /// read (under a custom section rather than an `artifacts:` list) is
    /// refused by freeze with that reason, not a failed round trip.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn freeze_refuses_a_card_outside_an_artifacts_list_with_that_reason() {
        let r = Repo::new();
        r.commit("init");
        let store = r.store();
        r.write(
            "cards.yaml",
            &CARD.replace("artifacts:\n", "experiments:\n"),
        );
        let err = freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &store,
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("read cards from an `artifacts:` list"),
            "{err}"
        );
    }

    /// A rivet.yaml at a tag that the typed parse refuses (an older shape)
    /// is read as plain YAML: its sources are still found, so moving them
    /// does not hide the freeze (#1387's PR-diff mutation job found this
    /// fallback untested).
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_config_only_plain_yaml_reads_is_still_read_at_a_tag() {
        let extra = "    config: 5\n";
        let config = format!(
            "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: artifacts\n    format: generic-yaml\n{extra}"
        );
        assert!(rivet_yaml::from_str::<crate::model::ProjectConfig>(&config).is_err());
        assert!(rivet_yaml::from_str::<rivet_yaml::Value>(&config).is_ok());
        assert_eq!(
            move_then_unfreeze_with("rivet.yaml", "artifacts", extra, "artifacts", false),
            vec![UNFROZEN]
        );
    }

    /// The project's artifacts as `rivet validate` loads them.
    fn loaded(r: &Repo) -> Vec<Artifact> {
        crate::load_project_full(r.root())
            .unwrap()
            .store
            .iter()
            .cloned()
            .collect()
    }

    fn freeze_loaded(r: &Repo, file: &str) {
        let project = crate::load_project_full(r.root()).unwrap();
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join(file),
            &project.store,
            &project.schema,
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
    }

    /// Twenty-third-review counterexample D: a second, edited EXP-1 in a
    /// reqif source at the tag (read after the card's file, so the store
    /// keeps it) is a second entry in the project the tag loads.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_second_entry_in_another_source_format_at_the_tag_fails() {
        use crate::adapter::Adapter;
        let reqif = |arts: &[Artifact]| {
            crate::reqif::ReqIfAdapter::new()
                .export(arts, &crate::adapter::AdapterConfig::default())
                .unwrap()
        };
        let r = Repo::new();
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, dev, experiment]\nsources:\n  - path: cards.yaml\n    format: generic-yaml\n  - path: local.reqif\n    format: reqif\n",
        );
        let empty = reqif(&[]);
        std::fs::write(r.root().join("local.reqif"), &empty).unwrap();
        r.commit("init");
        freeze_loaded(&r, "cards.yaml");
        let mut edited = parse_generic_yaml_card(&CARD.replace("at least 20%", "at least 5%"));
        // Without its link: reqif import refuses a link to an artifact the
        // file does not hold.
        edited.links.clear();
        std::fs::write(r.root().join("local.reqif"), reqif(&[edited])).unwrap();
        r.commit("freeze, with an edited copy in the reqif source");
        r.git(&["tag", "exp-1"]);
        std::fs::write(r.root().join("local.reqif"), &empty).unwrap();
        r.commit("the copy removed");
        let arts = loaded(&r);
        let e = errors(
            &validate_experiments(
                arts.iter(),
                r.root(),
                Some(&ExperimentScope::of(&["cards.yaml"])),
            ),
            RULE_FROZEN,
        );
        assert!(
            e.contains(
                &"EXP-1 has 2 entries in the files loaded at tag `exp-1`; a card is one entry"
                    .to_string()
            ),
            "{e:?}"
        );
    }

    /// Twenty-third-review counterexample F2: an stpa-yaml section entry
    /// renamed to the card's id at the tag (the project's own schema maps
    /// `losses:`) is a second entry the tag loads.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_second_entry_in_a_schema_section_at_the_tag_fails() {
        let r = Repo::new();
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, stpa, experiment]\nsources:\n  - path: cards.yaml\n    format: stpa-yaml\n",
        );
        let losses = "losses:\n  - id: L-1\n    title: a loss\n";
        r.write("cards.yaml", &format!("{CARD}{losses}"));
        r.commit("init");
        freeze_loaded(&r, "cards.yaml");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write("cards.yaml", &frozen.replace("id: L-1", "id: EXP-1"));
        r.commit("freeze, with the loss renamed to the card's id");
        r.git(&["tag", "exp-1"]);
        r.write("cards.yaml", &frozen);
        r.commit("renamed back");
        let arts = loaded(&r);
        let e = errors(
            &validate_experiments(
                arts.iter(),
                r.root(),
                Some(&ExperimentScope::of(&["cards.yaml"])),
            ),
            RULE_FROZEN,
        );
        assert!(
            e.contains(
                &"EXP-1 has 2 entries in the files loaded at tag `exp-1`; a card is one entry"
                    .to_string()
            ),
            "{e:?}"
        );
    }

    /// Twenty-third-review counterexample A: a later tag that holds the
    /// frozen card edited (its frozen block kept) is an error, though the
    /// working tree has the frozen card again.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_holding_the_card_edited_fails() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write("cards.yaml", &frozen.replace("at least 20%", "at least 5%"));
        r.commit("edit the frozen card");
        r.git(&["tag", "v1.0"]);
        r.write("cards.yaml", &frozen);
        r.commit("revert");
        assert_eq!(
            errors(&r.validate(), RULE_FROZEN),
            vec![
                "`cards.yaml` at tag `v1.0` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
                 a frozen card is never edited"
                    .to_string()
            ]
        );
    }

    /// Twenty-third-review false error J: the stpa-yaml directory loader
    /// does not descend into subdirectories, so a draft copy of the card in
    /// one is not a second entry.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_copy_the_loader_does_not_read_is_no_second_entry() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: artifacts\n    format: stpa-yaml\n",
        );
        std::fs::create_dir_all(r.root().join("artifacts/archive")).unwrap();
        r.write("artifacts/cards.yaml", CARD);
        r.write(
            "artifacts/archive/draft.yaml",
            &CARD.replace("at least 20%", "at least 5%"),
        );
        r.commit("init");
        freeze_loaded(&r, "artifacts/cards.yaml");
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        let arts = loaded(&r);
        let d = validate_experiments(
            arts.iter(),
            r.root(),
            Some(&ExperimentScope::of(&["artifacts"])),
        );
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
    }

    /// Twenty-third-review false error G: in a partial view (a baseline) a
    /// verdict's card may be outside the view; that is not "another
    /// project's card".
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_in_a_partial_view_is_not_charged_with_a_foreign_card() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.verdict(&tagged);
        let verdict_only = load_file(&r.root().join("verdicts.yaml"));
        let foreign = |d: &[Diagnostic]| {
            errors(d, RULE_VERDICT)
                .iter()
                .any(|m| m.contains("which is not an experiment card of this project"))
        };
        assert!(!foreign(&validate_experiments(
            verdict_only.iter(),
            r.root(),
            None
        )));
        assert!(foreign(&validate_experiments(
            verdict_only.iter(),
            r.root(),
            Some(&ExperimentScope::of(&["."]))
        )));
    }

    /// The checkout directory is removed when the guard drops.
    #[test]
    fn a_temp_tree_is_removed_when_dropped() {
        let t = temp_tree().unwrap();
        let path = t.0.clone();
        std::fs::write(path.join("x"), "y").unwrap();
        assert!(path.exists());
        drop(t);
        assert!(!path.exists());
    }

    /// At the tag the project is the one at its current path; a sibling
    /// project's rivet.yaml, which sorts first, is not it.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn the_project_at_the_tag_is_the_one_at_its_path() {
        let sibling =
            "project:\n  name: q\nsources:\n  - path: notes.yaml\n    format: generic-yaml\n";
        // By path, beside a sibling that sorts first.
        let r = Repo::new();
        std::fs::create_dir_all(r.root().join("a")).unwrap();
        r.write("a/rivet.yaml", sibling);
        r.write("a/notes.yaml", "artifacts: []\n");
        r.commit("init");
        r.freeze("exp-1");
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
    }

    /// A frozen card the two loaders read differently (`-1` as an integer
    /// to the generic loader, as text to the stpa-yaml one) is not "changed
    /// since its freeze" at a later tag: one reading matches.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_card_two_loaders_read_differently_is_not_stale_at_a_later_tag() {
        let r = Repo::new();
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: cards.yaml\n    format: stpa-yaml\n",
        );
        r.write(
            "cards.yaml",
            &CARD.replace("seeds: [1, 2]", "seeds: [-1, 2]"),
        );
        r.commit("init");
        freeze_loaded(&r, "cards.yaml");
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        r.write("notes.txt", "later\n");
        r.commit("later");
        r.git(&["tag", "v1.0"]);
        let arts = loaded(&r);
        let d = validate_experiments(
            arts.iter(),
            r.root(),
            Some(&ExperimentScope::of(&["cards.yaml"])),
        );
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
    }

    /// Round-34 finding 5: a later tag is read the way its source's format
    /// loads it. In a generic-yaml source, `seeds: [-1, 2]` at `v2` is a
    /// changed copy of a card frozen with `["-1", 2]` (the generic loader
    /// reads the integer -1), even though the stpa-yaml reading keeps `-1`
    /// as the text `"-1"`. With an stpa-yaml source the same history is
    /// clean, since that loader reads both forms as `"-1"`.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_is_read_the_way_its_source_format_loads_it() {
        let history = |format: &str| -> Vec<Diagnostic> {
            let r = Repo::new();
            r.write(
                "rivet.yaml",
                &format!(
                    "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: cards.yaml\n    format: {format}\n"
                ),
            );
            r.write(
                "cards.yaml",
                &CARD.replace("seeds: [1, 2]", "seeds: [\"-1\", 2]"),
            );
            r.commit("init");
            freeze_loaded(&r, "cards.yaml");
            r.commit("freeze");
            r.git(&["tag", "exp-1"]);
            let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
            assert!(frozen.contains("seeds: [\"-1\", 2]"), "{frozen}");
            r.write(
                "cards.yaml",
                &frozen.replace("seeds: [\"-1\", 2]", "seeds: [-1, 2]"),
            );
            r.commit("edit");
            r.git(&["tag", "v2"]);
            r.write("cards.yaml", &frozen);
            r.commit("restore");
            let arts = loaded(&r);
            validate_experiments(
                arts.iter(),
                r.root(),
                Some(&ExperimentScope::of(&["cards.yaml"])),
            )
        };
        let generic = history("generic-yaml");
        assert!(
            errors(&generic, RULE_FROZEN)
                .iter()
                .any(|m| m.contains("at tag `v2` holds EXP-1")),
            "{generic:?}"
        );
        let stpa = history("stpa-yaml");
        assert!(errors(&stpa, RULE_FROZEN).is_empty(), "{stpa:?}");
    }

    /// Round-35 finding 1: a later tag with no rivet.yaml is read whole,
    /// and a file today's generic-yaml source loads is still read as that
    /// loader reads it, not both ways.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_without_a_config_keeps_todays_reading() {
        let config = "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: cards.yaml\n    format: generic-yaml\n";
        let r = Repo::new();
        r.write("rivet.yaml", config);
        r.write(
            "cards.yaml",
            &CARD.replace("seeds: [1, 2]", "seeds: [\"-1\", 2]"),
        );
        r.commit("init");
        freeze_loaded(&r, "cards.yaml");
        r.commit("freeze");
        r.git(&["tag", "exp-1"]);
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        r.write(
            "cards.yaml",
            &frozen.replace("seeds: [\"-1\", 2]", "seeds: [-1, 2]"),
        );
        r.git(&["rm", "-q", "rivet.yaml"]);
        r.commit("edit without a config");
        r.git(&["tag", "v2"]);
        r.write("rivet.yaml", config);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        let cfg: crate::model::ProjectConfig = rivet_yaml::from_str(config).unwrap();
        let arts = loaded(&r);
        let d = validate_experiments_by_source_format(
            arts.iter(),
            r.root(),
            Some(&ExperimentScope::of_config(&cfg)),
            None,
            &cfg.sources,
        );
        assert!(
            errors(&d, RULE_FROZEN)
                .iter()
                .any(|m| m.contains("at tag `v2` holds EXP-1")),
            "{d:?}"
        );
    }

    /// The freeze tag is compared through the project's own loaders: in a
    /// generic-yaml source, a freeze commit whose card says `[-1, 2]` is not
    /// the card frozen with `["-1", 2]`; with stpa-yaml it is.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn the_freeze_tag_is_read_the_way_its_source_format_loads_it() {
        let tagged = |format: &str| -> Vec<Diagnostic> {
            let r = Repo::new();
            r.write(
                "rivet.yaml",
                &format!(
                    "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: cards.yaml\n    format: {format}\n"
                ),
            );
            r.write(
                "cards.yaml",
                &CARD.replace("seeds: [1, 2]", "seeds: [\"-1\", 2]"),
            );
            r.commit("init");
            freeze_loaded(&r, "cards.yaml");
            // The freeze commit itself holds the edited text.
            let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
            r.write(
                "cards.yaml",
                &frozen.replace("seeds: [\"-1\", 2]", "seeds: [-1, 2]"),
            );
            r.commit("freeze");
            r.git(&["tag", "exp-1"]);
            r.write("cards.yaml", &frozen);
            r.commit("restore");
            let arts = loaded(&r);
            let config: crate::model::ProjectConfig = rivet_yaml::from_str(
                &std::fs::read_to_string(r.root().join("rivet.yaml")).unwrap(),
            )
            .unwrap();
            validate_experiments_by_source_format(
                arts.iter(),
                r.root(),
                Some(&ExperimentScope::of_config(&config)),
                None,
                &config.sources,
            )
        };
        let generic = tagged("generic-yaml");
        assert!(
            errors(&generic, RULE_FROZEN)
                .iter()
                .any(|m| m.contains("the card at tag `exp-1` does not match the frozen digest")),
            "{generic:?}"
        );
        let stpa = tagged("stpa-yaml");
        assert!(errors(&stpa, RULE_FROZEN).is_empty(), "{stpa:?}");
    }

    /// The reading helpers: a format names one loader, `or` merges, an
    /// empty set means both, and a config at the tag decides over today's
    /// sources.
    // rivet: verifies REQ-430
    #[test]
    fn readings_follow_the_declared_format() {
        const G: Readings = Readings {
            generic: true,
            stpa: false,
        };
        const S: Readings = Readings {
            generic: false,
            stpa: true,
        };
        assert_eq!(Readings::of_format("stpa-yaml"), S);
        assert_eq!(Readings::of_format("generic-yaml"), G);
        assert_eq!(Readings::of_format("generic"), G);
        assert_eq!(G.or(S), Readings::BOTH);
        assert_eq!(G.or(G), G);
        assert_eq!(S.or(Readings::NONE), S);
        assert_eq!(Readings::NONE.or_both(), Readings::BOTH);
        assert_eq!(S.or_both(), S);

        let config: crate::model::ProjectConfig = rivet_yaml::from_str(
            "project:\n  name: p\nsources:\n  - path: a\n    format: generic-yaml\n  - path: a\n    format: stpa-yaml\n  - path: b\n    format: stpa-yaml\n  - path: c\n    format: reqif\n",
        )
        .unwrap();
        assert_eq!(
            card_source_readings(&config.sources),
            BTreeMap::from([("a".to_string(), Readings::BOTH), ("b".to_string(), S)])
        );

        let formats = vec![
            ("today".to_string(), G, false),
            ("cards".to_string(), S, true),
            ("cards/old".to_string(), G, false),
        ];
        // A config at the tag decides; today's source is the fallback.
        assert_eq!(readings_loading(&formats, "cards/old/x.yaml"), S);
        assert_eq!(readings_loading(&formats, "today/x.yaml"), G);
        assert_eq!(
            readings_loading(&formats, "elsewhere/x.yaml"),
            Readings::BOTH
        );
        // A tree read whole for want of a config adds no reading of its own.
        let mut whole = formats.clone();
        whole.push((".".to_string(), Readings::NONE, false));
        assert_eq!(readings_loading(&whole, "today/x.yaml"), G);
        assert_eq!(readings_loading(&whole, "elsewhere/x.yaml"), Readings::BOTH);
        // A link or respelled path takes the readings of what holds it.
        assert_eq!(
            readings_under(&formats, "cards/old/link"),
            (Readings::BOTH, true)
        );
        assert_eq!(readings_under(&formats, "today/link"), (G, false));
        assert_eq!(readings_under(&formats, "nowhere"), (Readings::NONE, false));
    }

    /// In a partial view a superseded card may be outside the view; that is
    /// not "another project's card" either.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn supersedes_in_a_partial_view_is_not_charged_with_a_foreign_card() {
        let r = Repo::new();
        let follow_up = CARD.replace("id: EXP-1", "id: EXP-2").replace(
            "      - type: informs\n        target: REQ-1\n",
            "      - type: informs\n        target: REQ-1\n      - type: supersedes\n        target: EXP-1\n",
        );
        r.write("cards.yaml", &follow_up);
        r.commit("init");
        let arts = r.load();
        let foreign = |d: &[Diagnostic]| {
            errors(d, RULE_CARD)
                .iter()
                .any(|m| m.contains("which is not an experiment card of this project"))
        };
        assert!(!foreign(&validate_experiments(arts.iter(), r.root(), None)));
        assert!(foreign(&validate_experiments(
            arts.iter(),
            r.root(),
            Some(&ExperimentScope::of(&["."]))
        )));
    }

    /// A freeze commit that left rivet.yaml out of its tree (the config
    /// removed from the index) holds no project where the project is: an
    /// error saying so.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_tag_without_the_projects_config_fails() {
        let r = Repo::new();
        r.commit("init");
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &r.root().join("cards.yaml"),
            &r.store(),
            &experiment_schema(),
            r.root(),
            &ExperimentScope::of(&["."]),
        )
        .unwrap();
        r.git(&["rm", "-q", "--cached", "rivet.yaml"]);
        r.git(&["commit", "-qam", "freeze, rivet.yaml left out"]);
        r.git(&["tag", "exp-1"]);
        r.commit("rivet.yaml back");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(
            e.contains(
                &"the project at tag `exp-1` cannot be loaded, so the card there cannot be checked: \
                  its tree holds no rivet.yaml where the project is today"
                    .to_string()
            ),
            "{e:?}"
        );
    }

    /// A card carrying another card's frozen block under its own id is
    /// not that frozen card: at a later tag it counts as changed.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_copied_frozen_block_under_another_id_is_stale() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let copy = frozen
            .trim_start_matches("artifacts:\n")
            .replace("id: EXP-1", "id: EXP-9");
        r.write("cards.yaml", &format!("{frozen}{copy}"));
        r.commit("a copy under another id");
        r.git(&["tag", "v1.0"]);
        r.write("cards.yaml", &frozen);
        r.commit("the copy removed");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(
            e.contains(
                &"`cards.yaml` at tag `v1.0` holds EXP-9, frozen at tag `exp-1`, changed since its freeze; \
                  a frozen card is never edited"
                    .to_string()
            ),
            "{e:?}"
        );
    }

    /// Freeze EXP-1 in `card` (relative to the repository), commit a tag
    /// whose card is edited (its frozen block kept), put the frozen text
    /// back; return validate's frozen-rule errors for `scope`.
    fn tag_holds_an_edited_card(r: &Repo, card: &str, scope: &ExperimentScope) -> Vec<String> {
        let path = r.root().join(card);
        freeze_card_in_file(
            "EXP-1",
            "exp-1",
            &path,
            &store_of(load_file(&path)),
            &experiment_schema(),
            r.root(),
            scope,
        )
        .unwrap();
        let frozen = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, frozen.replace("at least 20%", "at least 5%")).unwrap();
        r.commit("freeze, with an edited card");
        r.git(&["tag", "exp-1"]);
        std::fs::write(&path, &frozen).unwrap();
        r.commit("the frozen text back");
        let arts = load_file(&path);
        errors(
            &validate_experiments(arts.iter(), r.root(), Some(scope)),
            RULE_FROZEN,
        )
    }

    const AT_TAG_EDITED: &str = "the card at tag `exp-1` does not match the frozen digest; the tag was made from another version of the card";

    /// Twenty-fourth-review counterexample 1: an absolute source path is
    /// read in the checkout of the tag, not in the working tree.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_absolute_source_is_read_from_the_tag() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        std::fs::create_dir_all(r.root().join("artifacts")).unwrap();
        r.write("artifacts/cards.yaml", CARD);
        let abs = r.root().join("artifacts").to_string_lossy().to_string();
        r.write(
            "rivet.yaml",
            &format!("project:\n  name: p\nsources:\n  - path: {abs}\n    format: generic-yaml\n"),
        );
        r.commit("init");
        let e = tag_holds_an_edited_card(
            &r,
            "artifacts/cards.yaml",
            &ExperimentScope::of(&[abs.as_str()]),
        );
        assert!(e.contains(&AT_TAG_EDITED.to_string()), "{e:?}");
    }

    /// Twenty-fourth-review counterexample 2: a source directory linked by
    /// an absolute path is read in the checkout of the tag.
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_absolutely_linked_source_is_read_from_the_tag() {
        let r = Repo::new();
        r.write("cards.yaml", "artifacts: []\n");
        std::fs::create_dir_all(r.root().join("real")).unwrap();
        r.write("real/cards.yaml", CARD);
        std::os::unix::fs::symlink(r.root().join("real"), r.root().join("artifacts")).unwrap();
        r.write(
            "rivet.yaml",
            "project:\n  name: p\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
        );
        r.commit("init");
        let e = tag_holds_an_edited_card(
            &r,
            "artifacts/cards.yaml",
            &ExperimentScope::of(&["artifacts"]),
        );
        assert!(e.contains(&AT_TAG_EDITED.to_string()), "{e:?}");
    }

    /// Twenty-fourth-review side effect: the tag is written from raw blobs,
    /// so no filter runs (here one that would fail, as LFS does offline).
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn no_filter_runs_when_the_tag_is_loaded() {
        let r = Repo::new();
        r.write(".gitattributes", "*.bin filter=boom\n");
        r.git(&["config", "filter.boom.clean", "cat"]);
        r.git(&["config", "filter.boom.smudge", "false"]);
        r.git(&["config", "filter.boom.required", "true"]);
        r.write("data.bin", "payload\n");
        r.commit("init");
        r.freeze("exp-1");
        assert!(
            errors(&r.validate(), RULE_FROZEN).is_empty(),
            "{:?}",
            r.validate()
        );
    }

    /// A relative link that leaves the repository is not written into the
    /// tag's copy, so it reads nothing outside it (and no dangling link
    /// trips the loader).
    // rivet: verifies REQ-430
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_relative_link_out_of_the_repository_is_not_followed_at_the_tag() {
        let r = Repo::new();
        std::os::unix::fs::symlink("../outside.yaml", r.root().join("outside.yaml")).unwrap();
        r.commit("init");
        r.freeze("exp-1");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(!e.iter().any(|m| m.contains("cannot be loaded")), "{e:?}");
    }

    /// Tree entry paths that could leave the copy are refused before any
    /// write (a crafted tree object can carry them; git's checkout refuses
    /// them too).
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn unsafe_tree_paths_are_refused() {
        for ok in [
            "a",
            "a/b.yaml",
            "dir.d/x",
            ".github/w.yml",
            ".gitattributes",
        ] {
            assert!(safe_tree_path(ok), "{ok}");
        }
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../../x",
            "a/./b",
            "a//b",
            ".git/config",
            "a/.GIT/x",
            "a\\b",
            "a\0b",
        ] {
            assert!(!safe_tree_path(bad), "{bad:?}");
        }
    }

    /// A file is never written through a link the copy already holds.
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_file_is_not_written_through_a_link_in_the_copy() {
        let r = Repo::new();
        r.commit("init");
        let mut scan = TagScan::new(r.root(), &ExperimentScope::of(&["."]));
        let outside = tempfile::tempdir().unwrap();
        let tmp = temp_tree().unwrap();
        let tree = tmp.0.join("tree");
        std::fs::create_dir_all(&tree).unwrap();
        std::os::unix::fs::symlink(outside.path(), tree.join("d")).unwrap();
        let oid = r.git(&["rev-parse", "HEAD:cards.yaml"]);
        let listing = vec![(oid, "d/x.yaml".to_string(), false)];
        let err = scan.write_tree(&listing, r.root(), &tree).unwrap_err();
        assert!(err.contains("lies outside the tree"), "{err}");
        assert!(!outside.path().join("x.yaml").exists());
        // A `..` entry name is refused before anything is written.
        let oid = r.git(&["rev-parse", "HEAD:cards.yaml"]);
        let listing = vec![(oid, "../escape.yaml".to_string(), false)];
        let err = scan.write_tree(&listing, r.root(), &tree).unwrap_err();
        assert!(err.contains("unsafe path `../escape.yaml`"), "{err}");
        assert!(!tmp.0.join("escape.yaml").exists());
    }

    /// Twenty-fifth-review false error: the tag's project is loaded with the
    /// schemas directory this run uses (`--schemas` included), so a schema
    /// that lives only there loads at the tag too.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn the_tag_is_loaded_with_this_runs_schemas() {
        let outside = tempfile::tempdir().unwrap();
        let team = include_str!("../../schemas/experiment.yaml").replacen(
            "  name: experiment",
            "  name: team",
            1,
        );
        std::fs::write(outside.path().join("team.yaml"), team).unwrap();
        let r = Repo::new();
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, team]\nsources:\n  - path: .\n    format: generic-yaml\n",
        );
        r.commit("init");
        r.freeze("exp-1");
        let arts = r.load();
        let scope = ExperimentScope::of(&["."]);
        let d = validate_experiments_with_schemas(
            arts.iter(),
            r.root(),
            Some(&scope),
            Some(outside.path()),
        );
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
        let e = errors(
            &validate_experiments(arts.iter(), r.root(), Some(&scope)),
            RULE_FROZEN,
        );
        assert!(e.iter().any(|m| m.contains("cannot be loaded")), "{e:?}");
    }

    /// The tag's copy is readable by its owner only.
    #[cfg(unix)]
    #[test]
    fn a_temp_tree_is_private_to_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let t = temp_tree().unwrap();
        let mode = std::fs::metadata(&t.0).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }

    /// Twenty-fifth-review counterexample 2: a verdict's checked fields do
    /// not vary by variant (an overlay would carry a value the checks never
    /// read).
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_verdict_field_varied_by_variant_fails() {
        let r = Repo::new();
        r.commit("init");
        let tagged = r.freeze("exp-1");
        r.verdict(&tagged);
        let v = std::fs::read_to_string(r.root().join("verdicts.yaml")).unwrap();
        r.write(
            "verdicts.yaml",
            &v.replace(
                "    links:\n",
                "    fields-per-variant:\n      v1: {verdict: bogus, run-commit: HEAD}\n    links:\n",
            ),
        );
        assert_eq!(
            errors(&r.validate(), RULE_VERDICT),
            vec![
                "`fields-per-variant.v1` sets `verdict`; a verdict's verdict does not vary by variant".to_string(),
                "`fields-per-variant.v1` sets `run-commit`; a verdict's run-commit does not vary by variant".to_string(),
            ]
        );
    }

    /// Twenty-sixth-review counterexample 1: a later tag holding an edited
    /// copy whose frozen block was rewritten (a fresh digest, or an extra
    /// key) still names the earlier freeze; it must be that freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_holding_a_rewritten_freeze_fails() {
        for rewrite in ["digest", "malformed", "block only"] {
            let r = Repo::new();
            r.commit("init");
            r.freeze("exp-1");
            let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
            let edited = frozen.replace("at least 20%", "at least 5%");
            let copy = match rewrite {
                "digest" => {
                    let card = parse_generic_yaml_card(&edited);
                    let old = frozen_of(&card).unwrap().unwrap().card_sha256;
                    edited.replace(&old, &card_digest(&card))
                }
                "malformed" => edited.replacen("tag: ", "note: x, tag: ", 1),
                // The card unchanged (its digest still matches), only the
                // block altered: caught by comparing the block itself.
                _ => frozen.replacen("tag: ", "note: x, tag: ", 1),
            };
            r.write("cards.yaml", &copy);
            r.commit("an edited copy, its block rewritten");
            r.git(&["tag", "t2"]);
            r.write("cards.yaml", &frozen);
            r.commit("restore");
            let e = errors(&r.validate(), RULE_FROZEN);
            assert!(
                e.contains(
                    &"`cards.yaml` at tag `t2` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
                      a frozen card is never edited"
                        .to_string()
                ),
                "{rewrite}: {e:?}"
            );
        }
    }

    /// Twenty-sixth-review counterexample 2: a card's judge and held-out
    /// data do not vary by variant (they are checked from the defaults).
    // rivet: verifies REQ-430
    #[test]
    fn a_card_judge_varied_by_variant_is_a_problem() {
        let mut card = parse_generic_yaml_card(CARD);
        card.fields_per_variant.insert(
            "fast".to_string(),
            BTreeMap::from([(
                "judge".to_string(),
                rivet_yaml::from_str::<rivet_yaml::Value>("{path: judge-fast.sh}").unwrap(),
            )]),
        );
        assert_eq!(
            card_problems(&card),
            vec![
                "`fields-per-variant.fast` sets `judge`; a card's judge does not vary by variant"
                    .to_string()
            ]
        );
    }

    /// Twenty-sixth-review minor items: freeze refuses a card without an
    /// `informs` link, and a tag name that clashes with an existing tag's
    /// path; a judge reached through a linked directory freezes and checks
    /// clean.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn freeze_refuses_no_informs_and_a_clashing_tag_and_reads_a_linked_judge_dir() {
        let r = Repo::new();
        r.write(
            "cards.yaml",
            &CARD.replace(
                "    links:\n      - type: informs\n        target: REQ-1\n",
                "",
            ),
        );
        r.commit("init");
        let freeze = |r: &Repo, tag: &str| {
            freeze_card_in_file(
                "EXP-1",
                tag,
                &r.root().join("cards.yaml"),
                &r.store(),
                &experiment_schema(),
                r.root(),
                &ExperimentScope::of(&["."]),
            )
        };
        let err = freeze(&r, "exp-1").unwrap_err().to_string();
        assert!(err.contains("without an `informs` link"), "{err}");

        let r = Repo::new();
        r.commit("init");
        r.git(&["tag", "exp"]);
        let err = freeze(&r, "exp/1").unwrap_err().to_string();
        assert!(err.contains("beside the existing tag `exp`"), "{err}");
        r.git(&["tag", "-d", "exp"]);
        r.git(&["tag", "run/1"]);
        let err = freeze(&r, "run").unwrap_err().to_string();
        assert!(err.contains("tags already exist below `run/`"), "{err}");

        #[cfg(unix)]
        {
            let r = Repo::new();
            std::fs::create_dir_all(r.root().join("scripts")).unwrap();
            r.write("scripts/judge.sh", "#!/bin/sh\necho keep\n");
            std::os::unix::fs::symlink("scripts", r.root().join("tools")).unwrap();
            r.write(
                "cards.yaml",
                &CARD.replace("judge: {path: judge.sh}", "judge: {path: tools/judge.sh}"),
            );
            r.commit("init");
            r.freeze("exp-1");
            assert!(
                errors(&r.validate(), RULE_FROZEN).is_empty(),
                "{:?}",
                r.validate()
            );
        }
    }

    /// A link chain of 16 is followed to its file; one more, or a cycle, is
    /// refused instead of looping.
    #[cfg(unix)]
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn links_are_followed_up_to_sixteen() {
        let r = Repo::new();
        r.write("j0.sh", "#!/bin/sh\necho keep\n");
        for i in 1..=17 {
            std::os::unix::fs::symlink(format!("j{}.sh", i - 1), r.root().join(format!("j{i}.sh")))
                .unwrap();
        }
        std::os::unix::fs::symlink("c2.sh", r.root().join("c1.sh")).unwrap();
        std::os::unix::fs::symlink("c1.sh", r.root().join("c2.sh")).unwrap();
        let head = r.commit("links");
        assert_eq!(
            file_through_links(r.root(), &head, "j16.sh").unwrap(),
            b"#!/bin/sh\necho keep\n"
        );
        let e = file_through_links(r.root(), &head, "j17.sh").unwrap_err();
        assert!(e.contains("more than 16 links"), "{e}");
        let e = file_through_links(r.root(), &head, "c1.sh").unwrap_err();
        assert!(e.contains("more than 16 links"), "{e}");
    }

    /// A copy at a later tag whose frozen key is written escaped (no
    /// literal "frozen" in the file) is still compared with the freeze.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn an_escaped_copy_at_a_later_tag_is_checked() {
        let r = Repo::new();
        r.commit("init");
        r.freeze("exp-1");
        let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let copy =
            frozen
                .replace("at least 20%", "at least 5%")
                .replacen("frozen:", "\"\\x66rozen\":", 1);
        assert!(!copy.contains("frozen"));
        r.write("cards.yaml", &copy);
        r.commit("an escaped, edited copy");
        r.git(&["tag", "t2"]);
        r.write("cards.yaml", &frozen);
        r.commit("restore");
        let e = errors(&r.validate(), RULE_FROZEN);
        assert!(
            e.contains(
                &"`cards.yaml` at tag `t2` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
                  a frozen card is never edited"
                    .to_string()
            ),
            "{e:?}"
        );
    }

    /// Twenty-seventh-review finding 1: a tag after the freeze holds an
    /// edited copy with its block removed, or renamed to a tag never made.
    /// A tag before the freeze may still hold the draft.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_holding_an_edited_copy_without_its_block_fails() {
        for rewrite in ["drop", "rename", "escaped"] {
            let r = Repo::new();
            r.commit("init");
            r.git(&["tag", "draft"]);
            r.freeze("exp-1");
            let frozen = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
            let edited = frozen.replace("at least 20%", "at least 5%");
            let dropped = edited
                .lines()
                .filter(|l| !l.trim_start().starts_with("frozen:"))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            let copy = if rewrite == "drop" {
                dropped
            } else if rewrite == "escaped" {
                // The id written with an escape: the file holds no `EXP-1`.
                dropped.replace("- id: EXP-1", "- id: \"EXP\\x2D1\"")
            } else {
                edited.replace("tag: \"exp-1\"", "tag: \"exp-9\"")
            };
            assert_ne!(copy, edited, "{rewrite}: the rewrite must change the block");
            r.write("cards.yaml", &copy);
            r.commit("an edited copy");
            r.git(&["tag", "v2"]);
            r.write("cards.yaml", &frozen);
            r.commit("restore");
            let e = errors(&r.validate(), RULE_FROZEN);
            assert_eq!(
                e,
                vec![
                    "`cards.yaml` at tag `v2` holds EXP-1, frozen at tag `exp-1`, changed since its freeze; \
                     a frozen card is never edited"
                        .to_string()
                ],
                "{rewrite}"
            );
        }
    }

    /// Twenty-seventh-review finding 2: a project schema removed after the
    /// freeze is read from the copy committed with the tag.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_schema_removed_after_the_freeze_is_read_from_the_tag() {
        let r = Repo::new();
        std::fs::create_dir_all(r.root().join("schemas")).unwrap();
        r.write(
            "schemas/extra.yaml",
            "schema:\n  name: extra\n  version: \"0.1.0\"\n  extends: [common]\nartifact-types:\n  - name: note\n    description: a note\n",
        );
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, experiment, extra]\nsources:\n  - path: .\n    format: generic-yaml\n",
        );
        r.commit("init");
        r.freeze("exp-1");
        r.write(
            "rivet.yaml",
            "project:\n  name: p\n  schemas: [common, experiment]\nsources:\n  - path: .\n    format: generic-yaml\n",
        );
        std::fs::remove_file(r.root().join("schemas/extra.yaml")).unwrap();
        r.commit("drop the extra schema");
        let arts = r.load();
        let d = validate_experiments_with_schemas(
            arts.iter(),
            r.root(),
            Some(&ExperimentScope::of(&["."])),
            Some(&r.root().join("schemas")),
        );
        assert!(errors(&d, RULE_FROZEN).is_empty(), "{d:?}");
    }

    /// A later tag that holds the frozen card unchanged validates clean;
    /// a tag git cannot place after or before the freeze (one naming a
    /// tree) is reported, not passed.
    // rivet: verifies REQ-430
    #[cfg_attr(miri, ignore)] // spawns git, which Miri cannot run
    #[test]
    fn a_later_tag_holding_the_freeze_is_clean_and_an_unplaceable_tag_is_reported() {
        let r = Repo::new();
        r.commit("init");
        // A draft from before the freeze: placed, and no error, beside the
        // tags git cannot place.
        r.git(&["tag", "draft"]);
        r.freeze("exp-1");
        r.write("notes.txt", "later work\n");
        r.commit("later work");
        r.git(&["tag", "v2"]);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
        // A tree holding the freeze unchanged, or no card at all, is clean.
        r.git(&["tag", "tree-tag", "HEAD^{tree}"]);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
        std::fs::create_dir_all(r.root().join("sub")).unwrap();
        r.write("sub/notes.txt", "no card here\n");
        r.commit("a subdirectory");
        r.git(&["tag", "cardless-tree", "HEAD:sub"]);
        assert!(r.validate().is_empty(), "{:?}", r.validate());
        // A tree holding an edited copy is reported: with its block, as a
        // changed freeze; without it, as a copy that cannot be placed.
        let cards = std::fs::read_to_string(r.root().join("cards.yaml")).unwrap();
        let edited = cards.replace("at least 20%", "at least 5%");
        let dropped = edited
            .lines()
            .filter(|l| !l.trim_start().starts_with("frozen:"))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        for (copy, want) in [
            (
                &edited,
                "`cards.yaml` at tag `edited-tree` holds EXP-1, frozen at tag `exp-1`, changed since its freeze",
            ),
            (
                &dropped,
                "cannot tell whether tag `edited-tree` comes after tag `exp-1`, so its copy of EXP-1 in `cards.yaml`, which is not the freeze, cannot be checked",
            ),
        ] {
            r.write("cards.yaml", copy);
            r.git(&["add", "cards.yaml"]);
            let tree = r.git(&["write-tree"]);
            r.git(&["tag", "-f", "edited-tree", &tree]);
            r.git(&["reset", "-q"]);
            r.git(&["checkout", "-q", "--", "cards.yaml"]);
            let e = errors(&r.validate(), RULE_FROZEN);
            assert_eq!(e.len(), 1, "{e:?}");
            assert!(e[0].starts_with(want), "{e:?}");
        }
    }
}
