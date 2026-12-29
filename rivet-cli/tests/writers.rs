//! Every command that writes is run once to see which paths it writes, and then
//! once more for each of these paths with a link there that leads out of the
//! project. Nothing outside may change (REQ-447).
//!
//! A new command is in neither [`CASES`] nor [`PRINT`], and a new direct write in
//! the source is not in [`WRITES`]: both turn this red. A temporary name that is
//! gone at the end is not seen here; `keeps_the_rest.rs` has that test.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects
)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The command, the project it runs in, and its arguments split at spaces. `_`
/// stands for a space in an argument. `mcp` has a tool and its JSON instead.
type Case = (&'static str, fn(&Path), &'static str);

const CASES: &[Case] = &[
    ("init", empty, "init"),
    ("init", empty, "init --preset aspice"),
    ("init", empty, "init --vendor-schemas"),
    ("init", plain, "init --agents"),
    ("init", plain, "init --agents --force-regen --yes"),
    ("init", plain, "init --agents --bootstrap"),
    ("validate", plain, "validate --track-convergence"),
    ("context", plain, "context"),
    ("snapshot capture", committed, "snapshot capture --name s"),
    ("variant init", plain, "variant init v"),
    (
        "import-results",
        imports,
        "import-results --format junit ../in.xml",
    ),
    (
        "import-results",
        imports,
        "import-results --format needs-json ../in.json",
    ),
    (
        "import-results",
        imports,
        "import-results --format reqif ../in.reqif",
    ),
    ("docs", plain, "docs --export out"),
    ("docs", other_version, "docs check --fix"),
    (
        "templates copy-to-project",
        plain,
        "templates copy-to-project structural",
    ),
    ("close-gaps", plain, "close-gaps"),
    ("sync", external, "sync"),
    ("sync", external, "sync --local"),
    ("sync", synced, "sync"),
    ("sync", worked_in, "sync --local"),
    ("lock", synced, "lock"),
    ("supplier pull", supplier, "supplier pull ANC-1"),
    (
        "supplier pull",
        supplier,
        "supplier pull ANC-1 --accept-drift",
    ),
    ("check sources", cited, "check sources --update --apply"),
    ("shard", plain, "shard artifacts/a.yaml"),
    ("shard", with_key, "shard artifacts/a.yaml"),
    ("consolidate", released, "consolidate packs --release v1"),
    ("schema migrate", odd, "schema migrate aspice"),
    ("schema migrate", odd, "schema migrate aspice --apply"),
    ("schema migrate", applied, "schema migrate aspice --skip"),
    (
        "schema migrate",
        skipped,
        "schema migrate aspice --edit REQ-1",
    ),
    (
        "schema migrate",
        resolved,
        "schema migrate aspice --continue",
    ),
    ("schema migrate", applied, "schema migrate aspice --abort"),
    ("add", plain, "add --type requirement --title n"),
    ("add", plain, "add --type feature --title n"),
    ("modify", plain, "modify REQ-1 --set-title new"),
    ("release move", plain, "release move REQ-1 v1"),
    ("link", plain, "link REQ-1 -t refines --target REQ-2"),
    ("unlink", plain, "unlink REQ-2 -t refines --target REQ-1"),
    ("remove", plain, "remove REQ-1 --force"),
    ("stamp", plain, "stamp REQ-1 --created-by human"),
    ("batch", plain, "batch ../batch.yaml"),
    ("verify", tested, "verify REQ-1"),
    (
        "experiment freeze",
        experiment,
        "experiment freeze EXP-1 --tag f1",
    ),
    ("sql", plain, "sql UPDATE_artifacts_SET_status='approved'"),
    ("export", plain, "export --format html"),
    ("export", plain, "export --format html --single-page"),
    (
        "export",
        plain,
        "export --format zola --output site --shortcodes",
    ),
    ("export", plain, "export --format zola --prefix p --clean"),
    ("export", plain, "export --format gherkin"),
    (
        "mcp",
        plain,
        r#"rivet_add {"type":"requirement","title":"n"}"#,
    ),
    (
        "mcp",
        plain,
        r#"rivet_modify {"id":"REQ-1","status":"approved"}"#,
    ),
    (
        "mcp",
        plain,
        r#"rivet_link {"source":"REQ-1","link_type":"refines","target":"REQ-2"}"#,
    ),
    (
        "mcp",
        plain,
        r#"rivet_unlink {"source":"REQ-2","link_type":"refines","target":"REQ-1"}"#,
    ),
    ("mcp", plain, r#"rivet_remove {"id":"REQ-1","force":true}"#),
    ("mcp", committed, r#"rivet_snapshot_capture {"name":"s"}"#),
];

/// Counted by hand from the list of commands: 6 init, 1 validate, 1 context,
/// 1 snapshot, 1 variant, 3 import, 2 docs, 1 templates, 1 close-gaps, 4 sync,
/// 1 lock, 2 supplier, 1 check, 2 shard, 1 consolidate, 6 migrate, 2 add,
/// 8 other edits (modify, release move, link, unlink, remove, stamp, batch,
/// verify), 1 experiment, 1 sql, 5 export and 6 MCP tools.
const CASES_EXPECTED: usize = 57;

/// Commands that write nothing, or only the file that the user names
/// (`manifest export --output`).
const PRINT: &[&str] = &[
    "get",
    "trace",
    "trace-results",
    "bundle",
    "list",
    "stats",
    "coverage",
    "matrix",
    "stpa",
    "diff",
    "schema list",
    "schema presets",
    "schema show",
    "schema links",
    "schema rules",
    "schema validate",
    "schema info",
    "schema sources",
    "schema list-json",
    "schema get-json",
    "quickstart",
    "commit-msg-check",
    "commits",
    "audit",
    "serve",
    "externals discover",
    "supplier list",
    "supplier check",
    "yaml to-json",
    "impact",
    "baseline verify",
    "baseline list",
    "release notes",
    "release list",
    "release status",
    "release check",
    "review export",
    "snapshot diff",
    "snapshot list",
    "variant check",
    "variant check-all",
    "variant list",
    "variant solve",
    "variant features",
    "variant value",
    "variant attr",
    "variant explain",
    "variant manifest",
    "variant matrix",
    "runs list",
    "runs show",
    "runs query",
    "pipelines list",
    "pipelines show",
    "pipelines validate",
    "manifest export",
    "templates list",
    "templates show",
    "templates diff",
    "check bidirectional",
    "check review-signoff",
    "check gaps-json",
    "check verification-evidence",
    "check ai-defects-open",
    "check docs",
    "check trust-ledger",
    "next-id",
    "embed",
    "query",
    "lsp",
];

/// Direct writes in the source, by file. A write to a path that a project can
/// name goes through `own_files`, or asks it first.
const WRITES: &[(&str, usize)] = &[
    ("rivet-cli/src/cmd/export.rs", 7),
    ("rivet-cli/src/cmd/init.rs", 11),
    ("rivet-cli/src/cmd/mutate.rs", 4),
    ("rivet-cli/src/cmd/supplier.rs", 3),
    ("rivet-cli/src/main.rs", 27),
    ("rivet-cli/src/manifest_cmd.rs", 1),
    ("rivet-cli/src/mcp.rs", 2),
    ("rivet-cli/src/migrate_cmd.rs", 7),
    ("rivet-cli/src/templates_cmd.rs", 2),
    ("rivet-core/src/cited_source.rs", 1),
    ("rivet-core/src/doc_check.rs", 1),
    ("rivet-core/src/experiment.rs", 6),
    ("rivet-core/src/externals.rs", 12),
    ("rivet-core/src/migrate.rs", 10),
    ("rivet-core/src/mutate.rs", 1),
    ("rivet-core/src/own_files.rs", 5),
    ("rivet-core/src/runs.rs", 4),
    ("rivet-core/src/snapshot.rs", 2),
    ("rivet-core/src/yaml_edit.rs", 4),
];

/// A command that makes a path from a text of the project.
struct Named {
    /// The text, and the writer that uses it.
    text: &'static str,
    /// The project with that text in it.
    make: fn(&Path, &str),
    /// `NAME` stands for the text.
    args: &'static str,
    /// The folder that the name is joined to.
    folder: &'static str,
}

const fn named(
    text: &'static str,
    make: fn(&Path, &str),
    args: &'static str,
    folder: &'static str,
) -> Named {
    Named {
        text,
        make,
        args,
        folder,
    }
}

/// Every text of a project that becomes a part of a path that rivet writes,
/// found by a search for joined paths in the source. The other paths are fixed,
/// or the user types them. All go through `own_files`, except a prefix of
/// `externals:`, which has a stricter check (`check_prefix`).
const NAMES: &[Named] = &[
    named(
        "schema: folder of a migration",
        schema_named,
        "schema migrate aspice",
        ".rivet/migrations",
    ),
    named("id: add --file", id_named, ADD_FILE, "artifacts"),
    named(
        "id: add, one file each",
        id_per_file,
        "add --type requirement --title n",
        "artifacts",
    ),
    named(
        "id: shard",
        id_named,
        "shard artifacts/a.yaml",
        "artifacts/a",
    ),
    named(
        "id: html",
        id_named,
        "export --format html",
        "dist/artifacts",
    ),
    named(
        "id: gherkin",
        id_named,
        "export --format gherkin",
        "features",
    ),
    named(
        "id: zola",
        id_named,
        "export --format zola --output site",
        "site/content/rivet/artifacts",
    ),
    named(
        "id: document, html",
        document_named,
        "export --format html",
        "dist/documents",
    ),
    named(
        "id: document, zola",
        document_named,
        "export --format zola --output site",
        "site/content/rivet/docs",
    ),
    named(
        "type: html",
        type_named,
        "export --format html",
        "dist/help/schema",
    ),
    named(
        "image in a document",
        image_named,
        "export --format html",
        "dist/_assets/docs",
    ),
    named(
        "supplier: anchor",
        anchor_named,
        "supplier pull NAME",
        ".rivet/supplier-cache/acme/c",
    ),
    named(
        "supplier: org",
        org_named,
        "supplier pull ANC-1",
        ".rivet/supplier-cache",
    ),
    named(
        "supplier: contract",
        contract_named,
        "supplier pull ANC-1",
        ".rivet/supplier-cache/acme",
    ),
    named("externals: prefix", prefix_named, "sync", ".rivet/repos"),
    named(
        "suite in a JUnit file",
        suite_named,
        "import-results --format junit ../in.xml",
        "results",
    ),
];
const NAMES_EXPECTED: usize = 16;
const ADD_FILE: &str = "add --type requirement --title n --file artifacts";

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn rivet(dir: &Path, args: &str) -> (bool, String) {
    let mut words = args.split(' ');
    if let Some(tool) = args.strip_prefix("rivet_").and_then(|_| words.next()) {
        return mcp(dir, tool, args.split_once(' ').unwrap().1);
    }
    rivet_with(
        dir,
        args.split(' ').map(|word| word.replace('_', " ")).collect(),
    )
}

fn rivet_with(dir: &Path, words: Vec<String>) -> (bool, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
    c.args(words);
    let out = c.current_dir(dir).stdin(Stdio::null()).output().unwrap();
    let said = [out.stdout, out.stderr].concat();
    (
        out.status.success(),
        String::from_utf8_lossy(&said).into_owned(),
    )
}

fn mcp(dir: &Path, tool: &str, args: &str) -> (bool, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
    c.arg("mcp").current_dir(dir).stderr(Stdio::null());
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = child.stdin.take().unwrap();
    for message in [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#.to_string(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
        format!(r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#),
    ] {
        writeln!(to, "{message}").unwrap();
    }
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let answer = lines
        .map_while(Result::ok)
        .find(|line| line.contains("\"id\":2"));
    drop(to);
    child.wait().unwrap();
    let answer = answer.unwrap_or_default();
    let bad =
        answer.is_empty() || answer.contains("\"isError\":true") || answer.contains("\"error\":{");
    (!bad, answer)
}

fn git(dir: &Path, args: &[&str]) {
    let mut c = Command::new("git");
    c.args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]);
    c.args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir);
    let out = c.output().unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn commit(dir: &Path) {
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", "all"]);
}

fn entry(id: &str, more: &str) -> String {
    format!("  - id: {id}\n    type: requirement\n    title: t\n    status: draft\n{more}")
}

fn project(p: &Path, schemas: &str, artifacts: &str, more: &str) {
    let config = "sources:\n  - path: artifacts\n    format: generic-yaml\n";
    let config =
        format!("project:\n  name: p\n  version: 0.1.0\n  schemas: [{schemas}]\n{config}{more}");
    write(&p.join("rivet.yaml"), &config);
    write(
        &p.join("artifacts/a.yaml"),
        &format!("artifacts:\n{artifacts}"),
    );
}

fn empty(p: &Path) {
    std::fs::create_dir(p).unwrap();
}

fn plain(p: &Path) {
    let link = "    links:\n      - type: refines\n        target: REQ-1\n";
    let image = "    description: '![x](/docs-asset/x.png)'\n";
    let steps = format!("{image}    fields:\n      acceptance-criteria: [it works]\n");
    let artifacts = entry("REQ-1", &steps) + &entry("REQ-2", link);
    project(p, "common, dev", &artifacts, "docs:\n  - docs\n");
    write(&p.join("docs/d.md"), "---\nid: D-1\ntitle: d\n---\n# d\n");
    write(&p.join("docs/x.png"), "x");
    let batch = "mutations:\n  - action: modify\n    id: REQ-1\n    set_title: new\n";
    write(&p.join("../batch.yaml"), batch);
}

fn committed(p: &Path) {
    plain(p);
    commit(p);
}

fn imports(p: &Path) {
    plain(p);
    write(
        &p.join("../in.xml"),
        r#"<testsuites><testsuite name="s" tests="1"><testcase name="REQ-1" classname="c" time="0"/></testsuite></testsuites>"#,
    );
    write(
        &p.join("../in.json"),
        r#"{"current_version":"1","versions":{"1":{"needs":{"N1":{"id":"N1","type":"req","title":"t","description":"d","status":"open","links":[]}}}}}"#,
    );
    let (ok, said) = rivet(p, "export --format reqif --output ../in.reqif");
    assert!(ok, "{said}");
}

fn other_version(p: &Path) {
    plain(p);
    write(
        &p.join("Cargo.toml"),
        "[workspace.package]\nversion = \"9.9.9\"\n",
    );
    for file in ["package.json", "vscode-rivet/package.json"] {
        write(&p.join(file), "{\n  \"version\": \"1.0.0\"\n}\n");
    }
}

fn external(p: &Path) {
    let up = p.with_file_name("up");
    project(&up, "common, dev", &entry("REQ-1", ""), "");
    commit(&up);
    let up = up.display();
    let more = format!(
        "externals:\n  up:\n    git: {up}\n    path: {up}\n    ref: main\n    prefix: up\n"
    );
    project(p, "common, dev", &entry("REQ-9", ""), &more);
}

fn synced(p: &Path) {
    external(p);
    let (ok, said) = rivet(p, "sync");
    assert!(ok, "{said}");
}

/// The clone goes to `.kept`, because somebody worked in it.
fn worked_in(p: &Path) {
    synced(p);
    write(&p.join(".rivet/repos/up/mine.txt"), "mine\n");
}

/// The old file stays as `.bak`, because it holds more than the artifacts.
fn with_key(p: &Path) {
    plain(p);
    let file = p.join("artifacts/a.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    write(&file, &format!("# all of it\n{text}"));
}

fn supplier(p: &Path) {
    let anchor = "  - id: ANC-1\n    type: external-anchor\n    title: t\n    fields:\n      source-of-truth: {org: acme, contract: c}\n      cited-source: {uri: ./pay.txt, kind: file}\n";
    project(p, "common, supply-chain", anchor, "");
    write(&p.join("pay.txt"), "x\n");
}

fn cited(p: &Path) {
    let zeros = "0".repeat(64);
    let fields = format!(
        "    fields:\n      cited-source:\n        uri: ./one.txt\n        kind: file\n        sha256: {zeros}\n        last-checked: 2026-01-01T00:00:00Z\n"
    );
    project(p, "common, dev", &entry("REQ-1", &fields), "");
    write(&p.join("one.txt"), "one\n");
}

fn released(p: &Path) {
    project(
        p,
        "common, dev",
        &entry("REQ-8", ""),
        "  - path: packs\n    format: generic-yaml\n",
    );
    for id in ["REQ-1", "REQ-2"] {
        let text = format!("artifacts:\n{}", entry(id, "    release: v1\n"));
        write(&p.join(format!("packs/{id}.yaml")), &text);
    }
}

fn odd(p: &Path) {
    let artifacts = entry("REQ-1", "    fields:\n      req-type: odd\n") + &entry("REQ-2", "");
    project(p, "common, dev", &artifacts, "");
}

fn applied(p: &Path) {
    odd(p);
    rivet(p, "schema migrate aspice --apply");
}

fn skipped(p: &Path) {
    applied(p);
    rivet(p, "schema migrate aspice --skip");
}

fn resolved(p: &Path) {
    applied(p);
    let file = p.join("artifacts/a.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    let (before, rest) = text.split_once("<<<<<<<").unwrap();
    let after = rest
        .split_once(">>>>>>>")
        .unwrap()
        .1
        .split_once('\n')
        .unwrap()
        .1;
    write(&file, &format!("{before}safety\n{after}"));
}

fn tested(p: &Path) {
    let done = entry("REQ-1", "").replace("draft", "implemented");
    project(p, "common, dev", &done, "");
    let marker = concat!("// rivet", ": verifies REQ-1\n#[test]\nfn a() {}\n");
    write(&p.join("tests/t.rs"), marker);
}

fn experiment(p: &Path) {
    let card = "  - id: EXP-1\n    type: experiment-card\n    title: t\n    description: d\n    status: draft\n    fields:\n      question: q?\n      prediction: p\n      arms:\n        - {id: base, description: a, config: base.toml}\n        - {id: cache, description: b, config: cache.toml}\n      seeds: [1, 2]\n      metric: ms\n      acceptance-rule: r\n      kill-rule: k\n      judge: {path: judge.sh}\n    links:\n      - type: informs\n        target: REQ-1\n";
    let artifacts = entry("REQ-1", "") + card;
    project(p, "common, dev, experiment", &artifacts, "");
    for file in ["base.toml", "cache.toml", "judge.sh"] {
        write(&p.join(file), "x\n");
    }
    commit(p);
}

fn schema_named(p: &Path, name: &str) {
    let schemas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../schemas");
    let read = |file: &str| std::fs::read_to_string(schemas.join(file)).unwrap();
    let recipe = format!("schemas/migrations/{name}-to-aspice.yaml");
    write(&p.join(recipe), &read("migrations/dev-to-aspice.yaml"));
    let schema = p.join("schemas").join(format!("{name}.yaml"));
    write(&schema, &read("dev.yaml"));
    project(p, &format!("'{name}', common"), &entry("REQ-1", ""), "");
}

fn id_named(p: &Path, name: &str) {
    let steps = "    fields:\n      acceptance-criteria: [it works]\n";
    let artifacts = entry(&format!("'{name}'"), steps);
    project(p, "common, dev", &artifacts, "");
}

fn id_per_file(p: &Path, name: &str) {
    id_named(p, name);
    let config = std::fs::read_to_string(p.join("rivet.yaml")).unwrap();
    write(&p.join("rivet.yaml"), &(config + "    layout: per-id\n"));
}

fn document_named(p: &Path, name: &str) {
    plain(p);
    let text = format!("---\nid: '{name}'\ntitle: d\n---\n# d\n");
    write(&p.join("docs/d.md"), &text);
}

fn image_named(p: &Path, name: &str) {
    plain(p);
    write(&p.join("docs").join(name), "x");
    let file = p.join("artifacts/a.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    write(&file, &text.replace("x.png", name));
}

fn type_named(p: &Path, name: &str) {
    project(p, "common, dev, extra", &entry("REQ-1", ""), "");
    let schema = format!(
        "schema:\n  name: extra\n  version: 0.1.0\nartifact-types:\n  - name: '{name}'\n    description: d\n"
    );
    write(&p.join("schemas/extra.yaml"), &schema);
}

fn supplied(p: &Path, id: &str, org: &str, contract: &str) {
    supplier(p);
    let file = p.join("artifacts/a.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    let text = text.replace("id: ANC-1", &format!("id: '{id}'"));
    let text = text.replace("org: acme", &format!("org: '{org}'"));
    write(
        &file,
        &text.replace("contract: c", &format!("contract: '{contract}'")),
    );
}

fn anchor_named(p: &Path, name: &str) {
    supplied(p, name, "acme", "c");
}

fn org_named(p: &Path, name: &str) {
    supplied(p, "ANC-1", name, "c");
}

fn contract_named(p: &Path, name: &str) {
    supplied(p, "ANC-1", "acme", name);
}

fn prefix_named(p: &Path, name: &str) {
    external(p);
    let config = std::fs::read_to_string(p.join("rivet.yaml")).unwrap();
    let config = config.replace("prefix: up", &format!("prefix: '{name}'"));
    write(&p.join("rivet.yaml"), &config);
}

fn suite_named(p: &Path, name: &str) {
    plain(p);
    let xml = format!(
        r#"<testsuites><testsuite name="{name}" timestamp="{name}" tests="1"><testcase name="REQ-1" classname="c" time="0"/></testsuite></testsuites>"#
    );
    write(&p.join("../in.xml"), &xml);
}

/// What stands at each path below `dir`, without its own folder of git.
fn tree(dir: &Path) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for item in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = item.path();
            let meta = path.symlink_metadata().unwrap();
            let what = if meta.is_symlink() {
                format!("link {}", path.read_link().unwrap().display())
            } else if meta.is_dir() {
                if folder == dir && item.file_name() == ".git" {
                    continue;
                }
                folders.push(path.clone());
                "folder".to_string()
            } else {
                let text = std::fs::read(&path).unwrap();
                format!(
                    "{:o} {}",
                    meta.permissions().mode(),
                    String::from_utf8_lossy(&text)
                )
            };
            found.insert(path.strip_prefix(dir).unwrap().to_path_buf(), what);
        }
    }
    found
}

/// What a link is put in place of, and what it leads to outside.
#[derive(Clone, Copy, Debug)]
enum To {
    Nothing,
    File,
    Folder,
    /// The file or folder of the project itself, moved outside.
    Own,
}

type Run<'a> = &'a (dyn Fn(&Path) -> (bool, String) + Sync);

/// The paths that `run` writes, and each of them that leads it out of the
/// project when it is a link, with the number of links tried.
fn leaks(make: fn(&Path), run: Run) -> (usize, usize, Vec<String>) {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("p");
    make(&p);
    let before = tree(&p);
    let (_, said) = run(&p);
    let after = tree(&p);
    let changed = |path: &&PathBuf| before.get(*path) != after.get(*path);
    let written: Vec<&PathBuf> = after.keys().filter(changed).collect();
    assert!(!written.is_empty(), "nothing is written: {said}");
    let mut links: Vec<(&Path, To)> = Vec::new();
    let mut folders = BTreeSet::new();
    // An export writes many files in one way: six of a folder are tried, and one
    // of a folder that git writes.
    let mut files: BTreeMap<&Path, usize> = BTreeMap::new();
    for path in &written {
        let by_git = path.components().any(|part| part.as_os_str() == ".git");
        let n = files.entry(path.parent().unwrap()).or_default();
        *n += 1;
        if after[*path] != "folder" && *n > if by_git { 1 } else { 6 } {
            continue;
        }
        if before.contains_key(*path) {
            links.push((path, To::Own));
        } else if after[*path] == "folder" {
            links.push((path, To::Folder));
        } else {
            links.push((path, To::Nothing));
            links.push((path, To::File));
        }
        let top = Path::new(path.components().next().unwrap().as_os_str());
        if before.get(top).is_some_and(|what| what == "folder") && folders.insert(top) {
            links.push((top, To::Own));
        }
    }
    let found = at_once(&links, |(path, to)| leak(make, run, path, *to));
    let found = found.into_iter().flatten().collect();
    (written.len(), links.len(), found)
}

/// `work` on all of `items`, four at a time, in their order.
fn at_once<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let one = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else {
                return done;
            };
            done.push((at, work(item)));
        }
    };
    let mut all: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4).map(|_| scope.spawn(one)).collect();
        let done = workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap());
        done.collect()
    });
    all.sort_by_key(|(at, _)| *at);
    assert_eq!(all.len(), items.len());
    all.into_iter().map(|(_, result)| result).collect()
}

/// The minute as it is in the name of the folder of a migration.
fn minute() -> String {
    let out = Command::new("date").args(["-u", "+%Y%m%d-%H%M"]).output();
    String::from_utf8(out.unwrap().stdout)
        .unwrap()
        .trim()
        .to_string()
}

/// `path` with the time in the name of a migration set to `now`.
fn at_time(path: &Path, now: &str) -> PathBuf {
    let set = |part: std::path::Component| {
        let part = part.as_os_str().to_str().unwrap().to_string();
        let digits = |text: Option<&str>| text.is_some_and(|t| t.parse::<u32>().is_ok());
        match digits(part.get(..8)) && digits(part.get(9..13)) {
            true => format!("{now}{}", &part[13..]),
            false => part,
        }
    };
    path.components().map(set).collect()
}

fn leak(make: fn(&Path), run: Run, path: &Path, to: To) -> Option<String> {
    if at_time(path, "") == path {
        return leak_at(make, run, path, to);
    }
    // The minute may change while the command runs, and the link is missed then.
    for _ in 0..5 {
        let now = minute();
        let work = || leak_at(make, run, &at_time(path, &now), to);
        let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
        if now == minute() {
            return found.unwrap();
        }
    }
    panic!("{}: the minute changed five times", path.display());
}

fn leak_at(make: fn(&Path), run: Run, path: &Path, to: To) -> Option<String> {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("p");
    make(&p);
    let outside = tmp.path().join("outside");
    std::fs::create_dir_all(outside.join("folder")).unwrap();
    write(&outside.join("file"), "marker\n");
    let at = p.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    let target = match to {
        To::Nothing => outside.join("nothing"),
        To::File => outside.join("file"),
        To::Folder => outside.join("folder"),
        To::Own => {
            std::fs::rename(&at, outside.join("own")).unwrap();
            outside.join("own")
        }
    };
    symlink(&target, &at).unwrap();
    let before = tree(&outside);
    let (ok, said) = run(&p);
    let same = before == tree(&outside);
    (!same).then(|| format!("{} -> {to:?} (exit ok: {ok}): {said}", path.display()))
}

// rivet: verifies REQ-447
#[test]
fn no_command_writes_outside_over_a_link_in_the_project() {
    assert_eq!(CASES.len(), CASES_EXPECTED);
    let mut tried = 0;
    let mut all = Vec::new();
    let results = at_once(CASES, |(_, make, args)| leaks(*make, &|p| rivet(p, args)));
    for ((_, _, args), (_, links, found)) in CASES.iter().zip(results) {
        tried += links;
        // The user names these two folders.
        let named = |leak: &&String| {
            !(args.contains("--output site") && leak.starts_with("site ->")
                || args.contains("--export out") && leak.starts_with("out ->"))
        };
        all.extend(
            found
                .iter()
                .filter(named)
                .map(|leak| format!("rivet {args}: {leak}")),
        );
    }
    assert!(
        all.is_empty(),
        "{} of {tried}:\n{}",
        all.len(),
        all.join("\n")
    );
    // The image of an artifact is copied, and so tried as well.
    let tmp = tempfile::tempdir().unwrap();
    plain(tmp.path());
    rivet(tmp.path(), "export --format html");
    assert!(tmp.path().join("dist/_assets/docs/x.png").exists());
    assert!(tried > 200, "only {tried} links were tried");
}

// rivet: verifies REQ-447
#[test]
fn a_writer_that_follows_links_is_seen() {
    let open: Run = &|p| {
        std::fs::create_dir_all(p.join("reports")).unwrap();
        (
            std::fs::write(p.join("reports/r.txt"), "x").is_ok(),
            String::new(),
        )
    };
    let (written, links, found) = leaks(plain, open);
    assert_eq!((written, links), (2, 3));
    assert_eq!(found.len(), 3, "{found:?}");
}

/// Run a command in projects whose text is a name that leads out of `folder`:
/// with `..`, as a path from the root, and with a separator, also over a link.
/// Gives the names that changed something outside, and whether a plain name is
/// written.
fn led_out(
    make: &(dyn Fn(&Path, &str) + Sync),
    run: &(dyn Fn(&Path, &str) -> (bool, String) + Sync),
    folder: &str,
) -> (bool, Vec<String>) {
    // Each `..` ends in a folder of the test: the project is six folders deep.
    let up = (1..=6).map(|n| format!("{}out/X-1", "../".repeat(n)));
    let below = (2..=7).map(|n| format!("d/{}out/X-1", "../".repeat(n)));
    // Below the project, but in the folder of git.
    let git = (1..=5).map(|n| format!("d/{}.git/hooks/X-1", "../".repeat(n)));
    let more = ["ROOT/out/X-1", "d/X-1", "l/X-1", "X-1"].map(String::from);
    let names: Vec<String> = up.chain(below).chain(git).chain(more).collect();
    let tried = at_once(&names, |name| {
        let tmp = tempfile::tempdir().unwrap();
        let above = tmp.path().join("1/2/3/4/5/6");
        let p = above.join("p");
        write(&above.join("out/keep"), "");
        make(&p, &name.replace("ROOT", above.to_str().unwrap()));
        if name.starts_with("l/") {
            std::fs::create_dir_all(p.join(folder)).unwrap();
            let _ = std::fs::remove_dir_all(p.join(folder).join("l"));
            symlink(above.join("out"), p.join(folder).join("l")).unwrap();
        }
        let all = || {
            let mut all = tree(tmp.path());
            all.retain(|path, _| !path.components().any(|part| part.as_os_str() == ".git"));
            let own = p.strip_prefix(tmp.path()).unwrap().to_path_buf();
            let inside = all.split_off(&own);
            // Only what is below the project's folder is its own.
            let (inside, after): (BTreeMap<_, _>, BTreeMap<_, _>) = inside
                .into_iter()
                .partition(|(path, _)| path.starts_with(&own));
            all.extend(after);
            if p.join(".git/hooks").exists() {
                all.extend(tree(&p.join(".git/hooks")));
            }
            (inside, all)
        };
        let (inside, outside) = all();
        let (ok, said) = run(&p, &name.replace("ROOT", above.to_str().unwrap()));
        let (now_inside, now_outside) = all();
        let new = |path: &&PathBuf| {
            let last = path.to_string_lossy().to_lowercase();
            !inside.contains_key(*path) && (last.contains("x-") || last.contains("x_"))
        };
        let written = now_inside.keys().any(|path| new(&path));
        (written, outside != now_outside, ok, said)
    });
    let good = tried.last().is_some_and(|(written, ..)| *written);
    let leaks = names.iter().zip(&tried).filter(|(_, (_, out, ..))| *out);
    let leaks = leaks.map(|(name, (_, _, ok, said))| format!("{name} (exit ok: {ok}): {said}"));
    (good, leaks.collect())
}

// rivet: verifies REQ-447
#[test]
fn no_name_in_the_project_leads_a_write_out_of_it() {
    assert_eq!(NAMES.len(), NAMES_EXPECTED);
    let mut bad = Vec::new();
    for case in NAMES {
        let run = |p: &Path, name: &str| {
            let args = case.args.split(' ');
            rivet_with(p, args.map(|word| word.replace("NAME", name)).collect())
        };
        let (good, leaks) = led_out(&case.make, &run, case.folder);
        if !good {
            bad.push(format!("{}: a plain name is not written", case.text));
        }
        bad.extend(leaks.iter().map(|leak| format!("{}: {leak}", case.text)));
    }
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
}

// rivet: verifies REQ-447
#[test]
fn a_writer_that_trusts_a_name_is_seen() {
    let make = |p: &Path, name: &str| write(&p.join("name"), name);
    let open = |p: &Path, name: &str| {
        write(&p.join("reports").join(name), "x");
        (true, String::new())
    };
    let (good, leaks) = led_out(&make, &open, "reports");
    // Five of the six depths leave the project, in both forms, then the folder
    // of git, the path from the root and the link.
    assert!(good);
    assert_eq!(leaks.len(), 13, "{leaks:?}");
}

/// The names below `Commands:` in the help of `parent`.
fn commands(parent: &str) -> Vec<String> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
    let out = c
        .args(parent.split_whitespace())
        .arg("--help")
        .output()
        .unwrap();
    let help = String::from_utf8(out.stdout).unwrap();
    let below = help
        .split_once("\nCommands:\n")
        .map_or("", |(_, below)| below);
    let below = below.lines().take_while(|line| !line.is_empty());
    let names = below.filter(|line| line.starts_with("  ") && !line.starts_with("   "));
    let names = names.filter_map(|line| line.split_whitespace().next());
    let names = names.filter(|name| *name != "help");
    names
        .map(|name| format!("{parent} {name}").trim().to_string())
        .collect()
}

// rivet: verifies REQ-447
#[test]
fn every_command_is_known_to_write_or_to_print() {
    let mut open = commands("");
    let mut all = BTreeSet::new();
    while let Some(command) = open.pop() {
        let below = commands(&command);
        if below.is_empty() {
            all.insert(command);
        }
        open.extend(below);
    }
    let known = CASES
        .iter()
        .map(|(command, ..)| *command)
        .chain(PRINT.iter().copied());
    let known: BTreeSet<String> = known.map(String::from).collect();
    let new: Vec<_> = all.difference(&known).collect();
    let gone: Vec<_> = known.difference(&all).collect();
    assert!(
        new.is_empty(),
        "add a case or say that it only prints: {new:?}"
    );
    assert!(gone.is_empty(), "no longer a command: {gone:?}");
}

// rivet: verifies REQ-447
#[test]
fn every_direct_write_in_the_source_is_known() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let calls = [
        "fs::write(",
        "File::create",
        "OpenOptions::new",
        "fs::rename(",
        "fs::copy(",
        "fs::remove_dir_all(",
        "fs::remove_file(",
        "create_dir(",
        "create_dir_all(",
    ];
    let mut found = BTreeMap::new();
    let mut folders = vec![root.join("rivet-core/src"), root.join("rivet-cli/src")];
    while let Some(folder) = folders.pop() {
        for item in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = item.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                let lines: Vec<&str> = text.lines().collect();
                let tests = |at: &usize| {
                    let next = lines.iter().skip(at + 1).take(3);
                    lines[*at] == "#[cfg(test)]"
                        && next.clone().any(|line| line.starts_with("mod "))
                };
                let end = (0..lines.len()).find(tests).unwrap_or(lines.len());
                let own = lines[..end]
                    .iter()
                    .filter(|line| !line.trim_start().starts_with("//"));
                let n: usize = own
                    .map(|line| calls.map(|call| line.matches(call).count()))
                    .map(|n| n.iter().sum::<usize>())
                    .sum();
                if n > 0 {
                    let name = path.strip_prefix(root).unwrap().display().to_string();
                    found.insert(name, n);
                }
            }
        }
    }
    let known: BTreeMap<String, usize> = WRITES
        .iter()
        .map(|(file, n)| (file.to_string(), *n))
        .collect();
    assert_eq!(
        found, known,
        "ask `own_files` before a new write, and count it here"
    );
}
