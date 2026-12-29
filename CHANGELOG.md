# Changelog

<!-- AUDIT-FILE: verified 2026-04-22 — all numeric counts in this file
     are historical snapshots taken at release time, not current state. -->

## [Unreleased]

## [0.44.2] - 2026-12-30

**Update before you next run `rivet sync --local`, and before you run a command that writes in a project that somebody else prepared.** Earlier versions could delete work in a clone, some edit commands lost or changed data and reported success, and a prepared project could make `rivet sync` run a program or make rivet write outside of the project. The release page names the versions, and the security advisory of this release the commands. The goal of this release is FEAT-142, its design DD-091 and DD-092.

### Fixed
- **`rivet sync` no longer deletes a clone that holds your work** (REQ-444). `rivet sync --local`, or `path:` in place of `git:` in `rivet.yaml`, replaced `.rivet/repos/<prefix>` by a link and deleted the clone with its commits, stashes, tags and changed or new files, without a word. rivet now deletes the clone only if every file in it is as its own last sync left it. Otherwise, and for a clone made by an older version, it moves the clone to `.rivet/repos/.kept/<prefix>-<n>` and says so; delete that folder when you no longer need it. **Before you run one of these with an older version**, look into each clone: `git status --short --ignored`, `git stash list` and `git log --oneline HEAD --branches --tags --not --remotes` must print nothing.
- **`rivet sync` works only in the clone** (REQ-444). If the clone's `.git` was damaged, git went on to the repository of your own project, and `sync` moved that one to another commit. `sync` now stops and names the clone. In a git hook, `sync` and `lock` no longer take the repository that git names in the environment for the clone.
- **`rivet sync` checks addresses and paths more strictly** (REQ-444). `git:` is an https or ssh address, a `file://` address or a path. **`http://` and `git://` are refused now**: change them to `https://`. A `prefix:` starts with a letter or digit and has only letters, digits, `-`, `_` and `.` in it. `.rivet` and `.rivet/repos` must be folders of the project, not links. A clone whose `.git/config` has settings beyond the usual ones is refused, and the message names the setting: save your work, delete the clone and sync again. Submodules of an external are not fetched.
- **`rivet sync --locked` says so if a `path:` external is at another commit than its pin.** It printed the pin. Uncommitted changes in that folder are not checked, and the message says that too.
- **YAML values that were changed or cut without a word, found by comparing rivet-yaml with two other parsers** (more of REQ-346). Against `saphyr-parser` 0.4.1 and libyaml, 2036 YAML files of the pulseengine repositories read the same; several million generated inputs showed these. Now read as YAML says: a no-break space or another Unicode space at the end of a plain value (`id: 42` plus U+00A0 was the integer 42); an anchor before a block key (`- &a b: 1` named the mapping, not the key); an anchor with no node (`&x` was `{}`); a document of one indented comment (was `{}`); a quoted part with a line break inside wrapped text; an alias whose anchor name is used again inside the first node (`a: &n {b: &n x}`, then `*n` is `x`); an anchor name that itself starts with `&` or `*`; and an alias whose anchor name also stood inside wrapped text. Now refused, where text was dropped or moved: text after `>-` or `|-` on the header line, text after an alias, `[e, &x]`, a `- ` at a column of no open sequence, `{a: >b}`, `{a: - b}`, `{a: b{c}`, an escape that names no character (`"\ud83d"` was kept as its letters), an alias inside the node it names, a `?` key on its own line, and content after a leading `...`. Now read, refused before: a scalar or flow collection on the line after `-` or after an anchor, `k:` followed by a tab, `{a` with its `,` or `}` on the next line, a quoted value on its own line, continued at the same column, and an indented comment after a top-level flow list or scalar.
- **YAML refuses more of what YAML forbids** (more of REQ-346). `glob: *` and `k: &` (quote the value), a value starting with `%`, `{,}` and `{a: 1,, b: 2}`, a comment with no space before it (`'a'#c`), a comment inside a wrapped flow item, a second anchor on one node, a byte order mark at the start of a later line, and a line indented by a tab only (`foo:`, then a tab and `bar`, was read). Also refused now: a block mapping or sequence that starts on the line of a `---` or of its anchor (`--- a: 1`), an anchor on an alias (`&b *a`), a block scalar with a blank line indented deeper than its first text line, and, in a flow collection, a tab at the start of a line that continues a value: with a forgotten comma, two entries were read as one. yaml-test-suite: 182 cases match (was 170), 90 invalid ones are rejected (was 75), 4 are accepted on purpose (was 19), 0 read wrong.
- **`rivet modify` also takes `--status`, `add --help` shows the list syntax for `--field`, and `add` writes no blank line after `artifacts:`** (#1444).
- **The first artifact of a type gets the prefix of the schema's example** (#1440), if the schema has one: a `requirement` starts as `REQ-001`. Other types keep the type's name in capitals.
- **A field that holds one artifact id and nothing else no longer gets the prose-mention warning** (#1309), for example the `control-action` field of a `uca`, where no link type fits.
- **`rivet verify` tells a verification artifact how it gets evidence** (#1119): by a marker on the test it describes. The refusal asked for an incoming `verifies` link.
- **`rivet coverage --scan-paths` applies to the rule table too** (part of #1332). It was ignored without `--tests`. A path that does not exist exits with 2.
- **`rivet add --field` refuses reserved keys such as `provenance.reviewed-by`** (#1057), as `modify --set-field` does, unless the type declares the field; `modify` accepts those now too. It stored them under `fields:`, where no rule reads them.
- **A list in an STPA file that rivet does not load is an error** (REQ-442). In a source with `format: stpa-yaml`, a list under a name the schema does not know, such as `security-losses:`, was skipped, and `rivet validate` passed. It now fails and names the file, the line and the list; `rivet list` and other commands print a warning. Put the entries under `artifacts:`, each with a `type:`.
- **`rivet validate` reads `artifacts: [{…}]`** (REQ-442). It passed without looking at artifacts written in brackets, although `rivet list` showed them.
- **A list of artifacts without the `artifacts:` key is an error** (part of #1328). `rivet validate` passed and loaded none of them.
- **Commit trailers may name an id whose last part is a word** (#1438), such as the `REQ-SEAM-…` ids of the seam stores. The commit counted as one without a trailer. A word such as `NON-ASCII` next to an id is still read as prose.
- **`rivet sync` asks the remote what a `ref` is on every run** (#1147). It stayed at the first clone's commit and reported success: after the branch moved, after `ref:` or `git:` changed, for a tag that moved, and for a branch whose name looks like a commit id. A `ref` the remote doesn't have is now an error, except that `main` and `master` still stand for a default branch of another name. A first branch that was deleted later no longer stops other refs, and without `--force`, sync refuses to leave a commit that only the cache has without a branch. `--force` names what it discards. After `sync --local`, a plain `sync` makes its own clone; it used to fetch and check out in the linked working tree.
- **`rivet add` and `batch` no longer leave a file that cannot be read.** Below `artifacts: []`, or in a list not indented by two spaces, the new entry broke the file, and the command reported success. The entry now takes the list's column, and it goes into the list for its type: `add --type hazard` wrote below `sub-hazards:` if that list came last, and the hazard was read as a sub-hazard. A file without a list for the type is refused, and so is a value that would be read back as another one. Unsafe control actions that stand in groups are added by hand. Where it cannot go in, for example below a flow list `[{id: …}]`, the command fails and the file stays as it was. To find a file that an earlier version broke, run this version's `rivet validate`: it names the file and the line. Earlier versions do not report every case, because they read an entry that is indented too deep. To repair the file, start the added entry in the same column as the others, and change `artifacts: []` to `artifacts:`.
- **`modify`, `link`, `unlink`, `remove` and `stamp` read the file back and refuse a change to anything but the named artifact.** They work on lines, and in some layouts changed a neighbour or left a file that no longer loads, with exit code 0: `--remove-tag` of the last tag in a list over several lines put it into the field above; `remove` with a comment at the left margin inside the entry left the rest to the artifact before it; an example entry in another artifact's text, or a list in it that names the artifact as `- id:`, was edited in its place. These cases work now. What still cannot be done is refused with the file unchanged, for example `remove` or `stamp` on an artifact whose YAML anchor (`&p`) others use: earlier versions left a file that no longer loads.
- **`rivet stamp` quotes names and keeps the provenance that is there.** `--reviewed-by "QA: Bob"` left a file that does not load, and on a block indented by four spaces, or with a name such as `"Doe, Jane"` in `{ }`, it lost who made the artifact, the model or the time.
- **Commands that edit artifacts at the same time no longer lose changes** (REQ-446). Each read the files and wrote them back whole, so of 20 `rivet modify` started at once on one file, one change was kept, and all 20 reported success. Commands and MCP tools that write artifacts now take turns per project folder and wait up to a minute; reading does not wait. Not on Windows, and not between two projects that share a folder of artifacts.
- **`rivet supplier pull --accept-drift` and `rivet check sources --update --apply` write the hash to the artifact that was named** (REQ-447). They took the first entry whose id starts the same way, so the hash meant for number 1 could go into number 10. In files indented another way, or with `cited-source: {…}`, they wrote nothing or left a file that does not load.
- **`rivet schema migrate --abort` brings back every file it changed and deletes none.** It emptied `artifacts/`, so files added since `--apply` were gone, and a migrated file in any other folder stayed migrated, although the message said that all was restored. What you changed in a file since `--apply` is kept in `.rivet/aborted/`. **`--skip`** no longer undoes the conflicts you had resolved before in the same file. `--apply` and `--abort` write only to files of the project.
- **`rivet schema migrate --apply` changes only the words that the migration is about** (REQ-443). It wrote each file again from its values: comments were gone, and `1.10` became `1.1`. It now edits the lines, compares old and new text by place and order before it writes, and works out every file before it changes the first one. What it cannot do by lines is refused with the file, the line and what to do, and no file is changed. **0.44.1 migrated these, 0.44.2 refuses them:** `artifacts: [{…}]`, the same written as JSON, a file whose `artifacts:` is indented, `type:` with its value on the next line, an anchor on `type:` that another artifact uses, `fields: {…}` over several lines, a field with a comment that `unmapped-fields: drop` would delete, a comment at the end of `fields:` when the last field goes to `legacy:`, a comment right below `fields:` that is indented deeper than the fields, and a value that the new schema does not allow if it goes on below its line and has a comment or a ` #` in it. 0.44.1 lost these comments. So is an artifact with two fields that would get the same name: 0.44.1 kept one of the two values and said nothing. If you add a comment below the value of the next conflict while you solve one, `schema migrate --continue` and `--skip` stop and go no further: take the comment away and run `schema migrate <target> --edit <ID>`, or bring every file back with `--abort`.
- **rivet writes only to files of the project** (REQ-447). If `sources:` names a file outside of the project, or a link leads there, rivet still reads it, but commands that edit artifacts refuse to change it: run them in the project that the file belongs to. An id that is not usable as a file name, such as one with `..` in it, is refused by `shard`, `add` with one file for each artifact, `supplier pull` and the HTML, Zola and Gherkin exports, and `schema migrate` refuses such a name of a schema, and one with a `/` in it. Every other command that writes (`init`, `import-results`, `docs --export`, `sync` and the exports among them) checks each path right before it writes there, and refuses one that a link leads out of the project or of the output folder. A path that you type may be anywhere. `init --hooks` still follows links inside `.git`.
- **`rivet shard` and `rivet consolidate` move the lines of an artifact instead of writing it again.** They dropped the comments, turned `1.10` into `1.1` and `0x1F` into `31`, and deleted the original. If a part of the original has no place in the new files, it stays as `.bak`, and the command names the lines. Before the original goes, the lines of old and new files are compared, entry by entry and in order (REQ-443). A `.bak` file that was already there is no longer overwritten.
- **`rivet modify --set-field` changes one entry in `fields: {…}`.** It wrote the others again, so `1.10` became `1.1`, and dropped the comment behind them. Braces over several lines are refused.
- **An edit no longer adds a line break to a text in the last line of a file** that ends without one.
- **The MCP tool `rivet_modify` refuses a `set_fields` entry without `=`.** It ignored the entry and reported success.
- **A YAML alias (`title: *t`) is no longer read as empty.** `rivet validate` 0.41.0 to 0.44.1 did so in every file, so an aliased status or link was missing and no rule looked at it; the other commands did so in section files (`hazards:`, `losses:`, …). `validate` now reads the value. In a section file the alias is an error that names file and line: write the value out.
- **`rivet batch` refuses a key it does not know.** `set-status` in place of `set_status`, or `release` on an `add`, was ignored and the batch reported success.
- **`rivet init` leaves files that are there as they are** (REQ-442). In a folder without a `rivet.yaml` it wrote its samples over `docs/getting-started.md` and over a file of the same name in `artifacts/`, such as `artifacts/requirements.yaml`, without a warning. It now says so for each file that it leaves, and lists them at the end.
- **`batch` and `modify --where` write through a symlink and keep the file's mode.** They replaced the link by a copy. A file that they write is no longer executable. If rivet is stopped while it writes, a file named `<file>.<16 hex digits>.rivet-tmp` can stay; you can delete it, and rivet never reads it.
- **`rivet modify --add-tag` and `--remove-tag` keep tags that hold a comma or a bracket.** They wrote the whole list again without quotes: the tag `a,b` became two tags, also when the command named another one, and `a[1]` was refused.
- **`dev` 0.7.0: `verification.method` accepts `formal-verification`** (#1352), as `aspice` and `cybersecurity` do. A proof had to be recorded as `analysis`.
- **The help for an unknown field names that field** (#1166). With two unknown fields on one artifact, both hints named the first.
- **The lifecycle section of `rivet validate` accepts any one of a rule's `from-types`** (#1441), as the rule itself does. It listed a missing `design-decision` for a requirement that a `feature` already satisfies.
- **A project without `schemas/` no longer uses `./schemas` of the directory rivet is started from** (#1167). With `--project`, the same project passed or failed depending on that directory. To use schemas from elsewhere, pass `--schemas`.
- **The dashboard reports an artifact id that is declared twice** (#956). `rivet validate` failed on it, `/validate` and `/api/v1/diagnostics` showed no error.
- **Source markers in Bazel files are read** (#1294): `*.bzl`, `*.bazel`, `BUILD` and `WORKSPACE`.
- **`check gaps-json` and `validate --explain` count `rivet: verifies` source markers** (#1284), as `coverage` and `validate` do. They listed requirements as unverified that the other two counted as verified.
- **`rivet link` no longer breaks a file whose `links:` entries are not indented by two spaces** (#809). The new entry went to a fixed column, so the file did not parse and every artifact in it was gone, although `link` said it had worked. The entry now takes the column of the others, `links: []` becomes a block list, and a result that would not read back is refused with the file unchanged.

## [0.44.1] - 2026-12-23

**Check your files if you ran `rivet shard`, `rivet consolidate` or `rivet schema migrate --apply` with 0.41.0 to 0.44.0.** Those releases cut the text of some YAML values without an error, and these three commands can write the shortened text back into ordinary artifact files. Compare the files with git. `rivet add`, `modify`, `link`, `remove`, `stamp` and `batch` keep the text, but exports and `rivet get` show it shortened. The text is cut at a `#` with no space before it that follows a bracket or a comma, as in `ldr [ip],[ip,#4]`, and below a block scalar header with a comment or trailing spaces, as in `|- # note`. STPA files (format `stpa-yaml`) were cut by 0.32.0 already, the oldest version we ran.

To find such lines, run this in your repository and look at each line it prints. Most are harmless. It missed none of 20,959 generated cases.

```sh
grep -rnE --include='*.yaml' --include='*.yml' "[][{}|>,\"']#|[|>][-+0-9]+[[:space:]]+(#|$)" .
```

**Projects that load `aspice` get new warnings.** `swe1-allocated-to-swe2` reports every SW requirement without an architecture element (#1403). They are warnings, so `rivet validate` still passes unless it runs with `--fail-on warning`.

This release limits what long values, repeated aliases and deep nesting in a YAML file can cost: parse time grows linearly with the length of a value, aliases have a size limit, and no nesting depth crashes rivet. It also fixes how several YAML forms are read, `rivet link` and `rivet stamp`.

**Some files that 0.44.0 read are now refused**, each with a line and column:
- a carriage return with no line feed after it. Convert the line ends to LF or CRLF;
- more than 128 nested collections, also through aliases;
- aliases that repeat more than 16,000,000 bytes of text;
- flow entries with no `,` between them, such as `{a: b\n c: d}`;
- text after a quoted value. In earlier versions it was dropped without an error; it's now an error. 0.42.2 dropped it inside and outside `{ }`, 0.43.3 and 0.44.0 inside `{ }`.

A comment with no space before its `#`, directly after a finished value, as in `a: 'b'#c` or `a: [b]#c`, is invalid YAML. 0.44.1 still accepts it; 0.44.2 will report an error. Put a space before the `#`.

This release is wrong if a file with LF or CRLF line ends that 0.44.0 read as YAML 1.2 says gives another value in 0.44.1; if a YAML file with 129 or more nested collections makes a rivet command crash instead of exiting with an error; or if `rivet link` puts a new entry after the blank line that separates two artifacts.

### Added
- **aspice: `swe1-allocated-to-swe2` reports an SW requirement with no architecture element** (#1403). `swe2-allocated-from-swe1` checks only that each `sw-arch-component` is allocated from a requirement, so it read 100% while most `sw-req` had no architecture element: 108 of 369 in gale, 90 of 322 in relay (survey of 2026-12-05). The reverse rule is a warning for every project loading `aspice` (draft artifacts report at info, as the other coverage rules do), and `rivet coverage`, `--format json` and the HTML export show its covered/total. aspice schema 0.3.0 → 0.4.0.

### Fixed
- **YAML text is no longer cut at a `#` with no space before it** (#1445, a fix to REQ-346). Such a `#` is text, but rivet-yaml took it as a comment and dropped the rest of the line without an error in two places: in a value after `,`, `[`, `]`, `{` or `}`, as in `ldr [ip],[ip,#4]`, and at the start of a wrapped line after one of these, `|`, `>` or a closing quote, as in the link `[#12](url)`. In files of the `generic-yaml` format 0.40.0 read both correctly, 0.41.1 and 0.44.0 did not; in `stpa-yaml` files 0.32.0 already cut them. A bracket in the text of one value no longer changes how a later value is read.
- **A comment or trailing spaces after `|+`, `|-` or `>-` no longer lose the text below** (#1445, a fix to REQ-346). `a: |- # note` in a nested mapping or list, and `a: |-` followed by more spaces than the text is indented, read as an empty text when the lines below started with `#`; other text there was refused.
- **An anchor before a flow pair names its key** (REQ-433, DD-088, #1433). In `[&x a: 1, *x]` the anchor belongs to the key `a` (YAML 1.2 §7.4.2, ns-flow-pair), so `*x` is `"a"`; rivet-yaml anchored the one-pair mapping instead and read `*x` as `{a: 1}`. An anchor before a plain item or a nested collection still names that item.
- **YAML parse time grows linearly with the length of a value** (#1445, a fix to REQ-346). A test holds it to a time limit. An error on a line after blank lines inside a value is reported once; it was repeated for each blank line.
- **A YAML file with a carriage return but no line feed after it is refused** (#1445, a fix to REQ-346), at the first one. YAML breaks a line there; rivet-yaml did not everywhere, and a block scalar in such a file lost its text without a word. Convert the file's line ends to LF or CRLF. None of about 19,000 YAML files checked has one.
- **YAML aliases repeat at most 16,000,000 bytes of text per document** (#1445, a fix to REQ-346). A document past that is refused; the error names the alias, the limit and what to do (fewer aliases, a shorter repeated text, or a split file). The limit is listed in `rivet-yaml/README.md`, next to the existing one of 1,000,000 nodes. None of 2,036 YAML files in our repositories reaches it.
- **A frozen experiment card at a later tag is read the way its source's format loads it** (#1429, #1415, a fix to REQ-430). The later-tag check compared the card with its freeze under both loaders' readings and accepted either, so in a `generic-yaml` source a card frozen with `seeds: ["-1", 2]` and held at a later tag as `seeds: [-1, 2]` passed: the `stpa-yaml` reading keeps `-1` as text, the generic loader reads the integer. Each card source now carries its format; a tag's own `rivet.yaml` decides for the files it names, today's sources are the fallback (also for a tag with no `rivet.yaml`, round-35 finding 1), and a file no source names, or two name in different formats, is read both ways. A tag whose `rivet.yaml` only changes a card source's format is reported as a change, because the card as loaded there differs from the freeze.
- **`[a:, b]` reads its first item as the pair `{a: null}`** (#1379). In a flow collection `,` `]` `}` are not plain-safe (YAML 1.2 §7.3.3), so a `:` right before one is the value indicator with an empty value. rivet-yaml read `[a:, b]` as `["a:", "b"]` without a diagnostic and refused `{a:, b: 1}`; both now read as YAML does. A `:` before any other character stays part of the scalar (`[a:b]`, `[http://x]`).
- **A block value may contain `:` before `,` `]` `}`** (#1420). Outside flow collections those characters are ordinary text (YAML 1.2 §7.3.3), so `k: a:,b` is the string `a:,b`; rivet-yaml refused it with "mapping values are not allowed in this context". An Ansible task with such a value was refused this way and now parses as libyaml reads it. Across 3,604 YAML files in 41 pulseengine checkouts, every file that parsed before gives byte-identical JSON. The yaml-test-suite matches 3 more cases (167 to 170), with 0 wrong.
- **Deeply nested YAML is a parse error, not a crash** (REQ-432, DD-087, #1392). rivet-yaml stops at the 129th nested block or flow collection with `nesting depth limit exceeded: more than 128 nested collections` at that collection's line and column. Every command that reads YAML used to abort with a stack overflow (exit 134) on such a file: on 0.44.0 a 20 KB file of 10,000 nested `[` was enough. Now `rivet yaml to-json` exits 1 on 20,000 or 50,000 nested `[` and 50,000 nested `{a: `. The cap equals the deserializer's existing recursion limit of 128. Sibling collections do not count toward the depth. Aliases take the same bound: an alias whose expanded copy would sit more than 128 collections deep is refused at its own position (`alias `a` expands past 128 nested collections`). Before, 60 chained anchors that each wrapped the previous one in 126 sequences overflowed the stack as well; a document whose aliases expand past 128 levels, which 0.44.0 accepted when it did not crash, is now refused.
- **Flow collections: a value may start on the line after its `:`, and entries need a `,` between them** (#1380). `{a:\n  c}` read as the keys `a` and `c`; it now reads as `{a: c}`, as `[a:\n  c]` already did. Two flow entries with nothing between them were read as two entries (`["q"\n  b]`, `{a: b\n c: d}`) or the second was dropped (`{a: "q" b}` read as `{a: "q"}`); each is now an error, `expected ',' or ']' between flow sequence entries` or `expected ',' or '}' between flow mapping entries`, as in libyaml. A plain scalar still folds onto the next line (`[a\n  b]` is `["a b"]`). No YAML file in 18 pulseengine repositories (1,937 files) is newly refused.
- **A comment line indented less than its mapping no longer ends it** (#1372). A full-line comment carries no indentation (YAML 1.2 §6.6), but a comment at a sequence item's `- ` column, between two keys of the item's mapping, ended the mapping, and `rivet yaml to-json` refused the next key with "this key starts at column 4, but its mapping's keys start at column 0". The comment is now trivia inside the mapping when the next content line still belongs to it. A section comment above a shallower key stays with that key, so an edit appended to the mapping above does not land below it. A run of such comments is read in one pass (200,000 lines in 0.3 s). Across 5,025 YAML files in 52 pulseengine checkouts, no file's `to-json` output changed and none is newly refused.
- **`rivet link` adds the new link before the blank line that separates artifacts** (#1245). The new entry went after the empty line that ends an artifact's `links:` list, so the next artifact lost its separating blank line and every link in such a file needed a hand cleanup (12 in one pass on pulseengine/mcp). It now follows the last existing link, and blank lines after the list stay where they were. `rivet unlink` followed by `rivet link`, the way to change a link's type, lands in the same place. The MCP server and the batch mutations share this path.
- **`rivet stamp --reviewed-by` keeps the recorded author, and `--set-field provenance.*` is refused** (#1358). `rivet stamp <ID> --reviewed-by <who>` wrote the `--created-by` default over the stored value, so recording a reviewer turned `created-by: human` into `ai-assisted`. `--created-by` is now optional: an existing value is kept, and `ai-assisted` is written only when the artifact has none. `rivet modify --set-field provenance.reviewed-by=x` stored a literal dotted key under `fields:` that the `ai-generated-needs-review` rule cannot read; a `set_fields` key whose first segment is a reserved top-level key is now refused, and the error names `rivet stamp`. Rewriting a provenance block that was the artifact's last field also deleted the blank line before the next artifact; both `stamp` paths now keep it.

### Security
- **wasmtime and wasmtime-wasi 51.0.2** (#1431), past RUSTSEC-2026-0691, -0692 and -0693. wasmtime is built only with the `wasm` feature, which the release build does not enable. CI's wasmtime CLI moves to 51.0.2 as well (#1437).

### CI
- **Coverage, PR-diff mutation testing and benchmarks run outside `pull_request`**, and the mutation gate runs in the merge queue (#1417).

## [0.44.0] - 2026-12-10

Pre-registered experiments, requirements that say where they must pass, and a commit-pinned review snapshot. An experiment card is frozen at a git tag before it runs, and `rivet validate` refuses an edited card or a verdict from another commit. A requirement can list the environments it must pass on, and `release.require: results` waits for a pass in each. `rivet review export` gives an external reviewer one JSON document pinned to a commit. Four YAML 1.2 conformance fixes, and the Intel macOS builds are gone. REQ-421 (`rivet check trust-ledger`) ships its command here but stays draft and moves to the next release with ten other unfinished items, by the owner's choice. Experiment cards (REQ-430) ship hardened through 34 rounds of fresh-context review; one round-34 finding (choosing the card reading by the source's format) moves to 0.44.1. An independent review of this release candidate found four defects: the one that let a recorded failure read as a pass is fixed here (#1413), and three (trust-ledger escape coverage, a YAML anchor before a flow pair, timestamps compared as text) move to 0.44.1.

This release is wrong if `rivet validate` passes a project in which a card frozen by `rivet experiment freeze` was edited after its tag, or in which an `experiment-verdict`'s `run-commit` is not the commit of its card's tag; if `rivet release status` under `require: results` reports an artifact with `verify-on: [X]` as ready while X has no passing latest result; or if `rivet review export` exits 0 on a working tree with an uncommitted or untracked file.

### Removed
- **No x86_64-apple-darwin (Intel macOS) assets from this release on. Intel Mac users: build from source (`cargo install --locked --git https://github.com/pulseengine/rivet --tag <tag> rivet-cli`).** The release matrix, the npm platform package `@pulseengine/rivet-darwin-x64` and the compliance action's Intel macOS download are gone. An Intel Mac cannot run the aarch64 build; Rosetta 2 translates x86_64 on Apple Silicon, not the reverse. On an Apple Silicon Mac running an x64 Node under Rosetta 2, use an arm64 Node and the darwin-arm64 build. `npm install @pulseengine/rivet` on darwin-x64 now stops with "unsupported platform" instead of trying a download that would 404; the compliance action does the same on an Intel macOS runner. Earlier releases keep their Intel macOS assets.

### Added
- **`rivet review export`** (REQ-416, #1227). `rivet review export --release vX --format json` emits a JSON snapshot of every artifact scoped to `vX` (the `rivet list --release` set) with id, type, title, status, release, description, tags, fields, links and provenance, pinned to the full `HEAD` sha in `commit`. A dirty working tree (any `git status --porcelain` entry, untracked files included) is refused with the dirty paths named. `--since <ref>` emits only the artifacts added, removed or changed for `vX` since `<ref>`, marked `change`, with `changed_fields` on changed ones. Shape: `rivet docs review-export`; contract: `schemas/json/review-export-output.schema.json`.
- **`rivet check trust-ledger`** (#1300; REQ-421 is scoped to 0.45.0). Compares the trust escapes in the proof sources with a ledger of four tab-separated fields (`section file kind name`). It scans Rocq `Admitted`/`Axiom`/`Parameter`/`Conjecture`/`Admit Obligations`, Verus `external_body`/`assume_specification`/`assume`/`admit`, and every `kani::assume` as kind `kani-assume`. It fails on an escape the ledger lacks and on a stale row of a kind it scans. Rows of other kinds, written by another repo's detector, are counted per kind and not compared. `--base <ref>` fails when the ledger gained a row since that ref (North Star O3: entries may only shrink). `--kernel <file>` compares `coqchk -o` axioms with the kernel rows. `--no-scan` only parses, counts and applies `--base`, for a ledger another repo's detector owns. `--format json` emits counts per `section/kind`. rivet's own `proofs/trust-ledger.tsv` gains its 29 `kani-assume` rows; CI still runs `tools/ci/trust-ledger.py`, which ignores them.
- **`verify-on`: a requirement lists where it must pass, and `release.require: results` needs a pass in each** (REQ-429, DD-085, #1241). `fields: { verify-on: [macos-arm64, rpi5] }` names environments, matched exactly against a results file's `run.environment`. Under `require: results` such an artifact is ready only once every listed environment has a passing latest result; a missing one reads "not exercised on rpi5 (verify-on)" in `rivet release status`, and the JSON row gains `not_exercised_on`. A pass recorded with no environment matches no listed name, and a listed entry that is not text (`[1]`, `true`, a mapping) matches no environment, even one recorded as `"1"`. Artifacts without the field read as before. See `rivet docs recorded-results`.
- **Experiment cards: pre-registered, frozen at a git tag, judged by a script** (REQ-430, DD-086, #1385). A new opt-in `experiment` schema declares `experiment-card` (question, prediction, arms, seeds, metric, acceptance and kill rules, held-out data, judge script; `informs` a requirement or decision) and `experiment-verdict` (keep, tie, inconclusive or invalid, with the run commit and sha256 of the judge output and evidence). `rivet experiment freeze <card-id> --tag <tag>` writes the card's and the judge's sha256 and sets it approved; you commit and tag. From then on `rivet validate` fails when the card or judge changes, the tag is not a tag (a branch of that name does not count), the tag moves past the freeze commit, a freeze a tag records is no longer in place (its `frozen` block removed, a second freeze under a new tag, the card re-typed, renamed or removed), a card sits outside the generic-yaml and stpa-yaml sources or has `:` in its id, a frozen card is checked in a shallow clone, a verdict judges an unfrozen card, or a verdict's `run-commit` is not the full sha of the tag's commit. A tag whose commit comes after a freeze's tag must hold the card only as frozen, and a tag naming a tree is reported when it holds the card in another form; a verdict must judge one card and carry its judge output whatever a project schema on disk allows, verdicts are checked against the whole project under `--baseline`, a project opts into the freeze scan by naming the experiment schema, declaring an experiment type or holding its own experiment artifact (an external's cards do not count), only an `experiment-card` entry records a freeze, and a freeze squash- or rebase-merged into a branch still binds that branch's later tags (#1396, #1398, #1399). A later tag holds the frozen card in its card sources exactly once and as frozen, wherever it sits there, and a tag the freeze reached by a squash or rebase merge counts as later (#1410, #1414). At a frozen card's tag, the tag's tree is written to a private temporary directory from git's raw blobs and the project there is loaded with rivet's own loaders and every source: the card must be there exactly once and match its digest (#1391). The digest hashes field values in a typed encoding, so a null map key or `.inf`/`.nan` cannot make two cards hash alike. `freeze` refuses a card without a description, outside an `artifacts:` list, or while `rivet.yaml` or the judge is not committed as it is. A frozen card is never re-frozen: a follow-up is a new card that `supersedes` it. rivet does not run experiments. See `rivet docs experiment`.

### Fixed
- **A failure outweighs a pass within one run** (#1413, a fix to REQ-413 from 0.42.2). A run that records one artifact twice (two JUnit testcases of one class) read as a pass when the pass came first, so `rivet release status` under `release.require: results` could call a release cuttable despite a recorded failure. A run now reads as failing if any of its entries for the artifact fails or errors.
- **YAML integers follow the YAML 1.2 core schema** (#1257, REQ-346). `0b101`, and a sign before `0x` or `0o` (`-0x1F`, `+0o7`), were read as integers, a YAML 1.1 convention; they now read as text, so `rivet yaml to-json` prints `"0b101"` and an integer field refuses them with a line and column. `0o17`, `0x1F`, `-5` and `+5` read as before. Strings of those forms are still written quoted.
- **YAML refuses a plain scalar that starts with `@` or `` ` ``, and a block mapping key that spans lines** (#1258, REQ-346). Both are reserved indicators (YAML 1.2 §5.3), so `a: [@x]` read as the text `@x`; it is now an error with a line and column, and `"@x"` still reads. A quoted key split over two lines (`"multi\n  key": 2`) was read with the break folded; an implicit key in block context must be on one line (§7.4.2). A flow mapping's quoted key may still span lines. yaml-test-suite now rejects 71 invalid cases and accepts 23 (was 69 and 25).
- **YAML reads a single-pair flow sequence entry, and an integer too large for a YAML value is an error that says so** (#1259, REQ-346). `[a: 1]` is a one-entry mapping (YAML 1.2 §7.4.1) and was refused with "unexpected token in flow sequence"; it now reads as `[{"a":1}]`, and a key that spans lines there is an error. An integer outside -2^63 to 2^64-1 failed with "invalid type: integer as u128" up to 2^128, and above that was silently read as a float (`1e39`), or as text when written in hex; all of them now fail with "integer `N` is out of range" and a line and column. A typed `u128`/`i128` field still reads what fits it. yaml-test-suite now matches 167 cases (was 162).
- **YAML refuses an explicit key in a flow collection instead of reading it as text** (#1254, REQ-346). `{? a : b}` read as `{"? a": "b"}`; `?` followed by a space is the explicit-key indicator, which rivet-yaml refuses in block context, and it is now refused in flow context too, with a line and column. `?x` and `'? a'` read as before.
- **`rivet export --format html` no longer panics on a multi-byte character in a document title** (#1360; REQ-428, also in 0.43.4). The doc-linkage view shortened a document's label (`title (N refs)`) by cutting it at byte 28. When that byte fell inside a multi-byte character such as an em-dash, the export panicked and exited 101, so the compliance action produced no evidence bundle. The label is now cut after 28 characters.

### Documented
- **A `String` field takes any scalar's text, null included** (#1354). `rivet_yaml::from_str` reads `1`, `true`, `~`, `null`, an empty value and `1.5` into a `String` as `"1"`, `"true"`, `"~"`, `"null"`, `""` and `"1.5"`, as serde_yaml 0.9.34 does; `Option<String>` reads the three null forms as `None` and a quoted `'~'` as `Some("~")`. The rivet-yaml README says so and a unit test pins each case.

### Security
- **wasmtime and wasmtime-wasi 51.0.1, cranelift 0.138.1** (#1389, #1400), past RUSTSEC-2026-0587 (fixed in 48.0.10 for 0.43.3, #1306) and the 13 advisories against 51.0.0: RUSTSEC-2026-0633, -0634, -0636 to -0643, -0645, -0646 and -0648 (memory corruption on component instantiation, Cranelift overflows, a `table.grow` segfault). wasmtime is built only with the `wasm` feature, which the release build does not enable (checked on the 0.43.4 linux-gnu and darwin assets: no wasmtime or cranelift in the binaries or the SBOM). libc moves to 0.2.191, which wasmtime 51 requires.
- **url 2.5.9** (RUSTSEC-2026-0592, #1327; also in 0.43.4).
- **serde_json 1.0.157** (RUSTSEC-2026-0649, -0650, -0659, #1406).
- **vscode-rivet overrides glob 14.0.9 and minimatch 11.0.12** (#1409), past GHSA-c6wh-w8c3-cv3g, GHSA-qxr8-q827-836c, GHSA-3g3m-2fjr-6pw4, GHSA-c859-jr93-m5j4, GHSA-hqmv-qgp3-jx75, GHSA-cf2h-pxjq-68xw and GHSA-g3hv-75wg-m249.
- **CI runs the wasip2 validate job on the wasmtime CLI 51.0.1** (#1407), past the same 13 wasmtime advisories.

### Dependencies
- **spar 0.49.0** (#1390): spar-hir and spar-analysis move together, so Cargo.lock pins one spar commit.
- **serde, serde_core and serde_derive 1.0.230, pin-project-lite 0.2.19** (#1412): lockfiles move off yanked versions.

### CI
- **Kani, Verus, Rocq and the trust ledger feed CI Gate** (#1305), and Kani verifies its default harness on pull requests, not only codegen (#1333).
- **Every third-party action is pinned to a full commit SHA** (#1303); every lockfile binds the build and CI pins Rust 1.100.0 (#1323).
- **`rivet validate` runs as a wasm32-wasip2 component under wasmtime** in CI (#1355).
- **The full Miri sweep gets 115 minutes per step and 145 per job** (#1383); it had timed out at 90.

## [0.43.4] - 2026-11-28

A bug-fix patch cut from `release/v0.43.x`: v0.43.3 plus the fix for #1360 and url 2.5.9 for RUSTSEC-2026-0592. main carries both.

This release is wrong if `rivet export --format html` exits non-zero on a project whose only change from a passing project is a document title with a multi-byte character, if `cargo deny check advisories` on its `Cargo.lock` reports RUSTSEC-2026-0592, or if its `Cargo.lock` differs from v0.43.3's in anything but the url 2.5.9 / form_urlencoded 1.2.3 update and the rivet version.

### Security
- **url update for RUSTSEC-2026-0592** (#1327). `Url::origin()` overflowed the stack on nested `blob:` URLs. The update moves url to 2.5.9 and form_urlencoded to 1.2.3, cherry-picked from main; Cargo Deny and the RustSec audit reject 2.5.8.

### Fixed
- **`rivet export --format html` no longer panics on a multi-byte character in a document title** (REQ-428, #1360). The doc-linkage view shortened a document's label (`title (N refs)`) by cutting it at byte 28. When that byte fell inside a multi-byte character such as an em-dash, the export panicked and exited 101, so the compliance action produced no evidence bundle. The label is now cut after 28 characters.

## [0.43.3] - 2026-11-21

A security patch cut from `release/v0.43.x` (v0.43.0 plus this fix, and no Intel macOS asset); main carries the same fix and moves on to wasmtime 50.0.3 separately. The tags v0.43.1 and v0.43.2 exist but were never published: both release runs built every target and stopped at the release note, so no GitHub Release, npm package or VSIX carries 0.43.1 or 0.43.2. v0.43.1 had no artifact scoped to it. v0.43.2's note exits non-zero by design while a scoped artifact is not verified, and REQ-423 was only implemented. Tags stay immutable, so the same content ships as 0.43.3 with REQ-423 verified by a lockfile floor test.

This release is wrong if `cargo deny check advisories` on its `Cargo.lock` reports RUSTSEC-2026-0587, or if its `Cargo.lock` differs from v0.43.0's in anything but the wasmtime-wasi 48.0.10 update and the rivet version.

### Security
- **wasmtime-wasi 48.0.10 for RUSTSEC-2026-0587** (#1306, REQ-423). The update moves the wasmtime, wiggle and pulley crates to 48.0.10 and cranelift to 0.135.10. Release binaries are built without the `wasm` feature and contain no wasmtime; the fix matters to builds with `--features wasm`. `rivet-core/tests/dependency_floors.rs` now fails every `cargo test` if `Cargo.lock` resolves an affected wasmtime-wasi again.

### Removed
- **No x86_64-apple-darwin (Intel macOS) assets from this release on.** Intel Mac users: build from source (`cargo install --locked --git https://github.com/pulseengine/rivet --tag v0.43.3 rivet-cli`). The npm package no longer lists `@pulseengine/rivet-darwin-x64` and refuses darwin-x64 with this advice; the compliance action refuses an Intel macOS runner.

## [0.43.0] - 2026-11-19

Results that say where they ran, schema fields that can refuse an unknown value, and a YAML parser that misreads less. A recorded result now names its environment, and a failure in one environment is no longer hidden by a newer pass in another. A schema field can make a value outside its allowed set fail validation, which is how pulseengine.eu's North Star `serves:` link is pinned per project. Fourteen YAML fixes, found by sieve, the yaml-test-suite and the org's own files, stop silent misreads and needless refusals.

This release is wrong if `rivet validate` passes a project whose schema sets `allowed-values-severity: error` on a field while an artifact holds a value outside its `allowed-values`, as a scalar or as a list item; if `import-results --environment` writes two environments' results to one file; or if a yaml-test-suite case at the pinned commit that this release counts as matched parses to a different value.

### Added
- **A schema field can make an unknown value fail validation, and list values are checked** (REQ-418). `allowed-values-severity: error` on a field turns a value outside `allowed-values` from a warning into an error. A field holding a list, such as `serves: [O1, O9]`, is now checked item by item; before, a list was never compared with the allowed set. This carries pulseengine.eu's North Star `serves:` link: a project schema adds `serves` to `feature` with the objective ids it accepts (see docs/schemas.md).

### Changed
- **`rivet_core::schema::FieldDef` is `#[non_exhaustive]`** (REQ-418). Adding `allowed-values-severity` broke struct literals outside rivet-core, so the workspace moves to 0.43.0, and future field keys will not break the API again. Build one with `FieldDef::default()` and set the fields you need.

### Fixed
- **YAML: a line holding only spaces between block entries is blank** (#1289). A whitespace-only line whose spaces reached the entries' indentation failed with `expected mapping key, found Some(Newline)`; PyYAML, yaml-rust2 and GitHub accept it, and two of kiln's workflows have it. Shallower, deeper and tab-holding blank lines between entries, at the root and in sequences, now read as blank too (yaml-test-suite H2RW, DK95/04 and DK95/05 now match). A tab where a block scalar's indentation goes is still refused (Y79Y/000).
- **`import-results --environment` refuses a name that would collide** (REQ-417). The name goes into the results file name; characters other than letters, digits, `-` and `_` used to be replaced by `-`, so `hil bench` and `hil-bench` wrote the same file and the second import overwrote the first. Such names are now refused.
- **JUnit import keeps the whole failure body** (#1291; extends REQ-009). A failure or error body was cut at its first entity: `expected a &lt; b` was recorded as `expected a`, because quick-xml reports an entity as its own event and only the first text event was kept, and per-event trimming dropped the spaces around it. The body now collects text, entity and CDATA events and is trimmed once when the element ends. Found while moving to quick-xml 0.42.
- **YAML: text after a closing quote is an error, not dropped** (#1246). `k: 'abc' def` read as `abc`, and `k: 'it's'` as `it`, with no diagnostic. A quoted value must now end its line, apart from spaces and a comment.
- **YAML: a key at a column no mapping uses is an error, not moved** (#1247). A line dedented between two levels (`a:` / `  b: 1` / ` c: 2`) joined the outer mapping, and one indented past its siblings joined theirs, so a field moved to another parent with no diagnostic. The error is reported once per misplaced block. This also catches a more-indented `key: value` after a scalar line (#1249, first case). In every local pulseengine checkout the set of files that fail to load is unchanged; synth's already-broken files report fewer errors.
- **YAML: a tab indenting a block entry is an error** (#1248). `\ta: 1` and `a:` / `\tb: 1` were accepted with the tab counted as one column, so the structure could differ from what an editor shows. A tab before a flow collection or a scalar on a value's next line stays allowed, as YAML specifies. No local pulseengine checkout uses tab indentation.
- **YAML: a line after a comment cannot continue a plain scalar** (#1249, second case). `text: one #c` followed by an indented `three` read as `one` and dropped `three` with no diagnostic. A comment ends a plain scalar, so the line is now an error, in mapping values, sequence items and values that start on the next line. No local pulseengine checkout hits it.
- **YAML: a block scalar at the end of a file without a final newline gains no line break** (#1250). `a: |` with `  x` as the file's last bytes read as `"x\n"`; with clip (`|`, `>`) and keep (`|+`) chomping it is now `"x"`, as YAML 1.2 §8.1.1.2 and PyYAML read it. An unterminated last line of only spaces still counts as an empty line, as yaml-test-suite expects. No value changes in any local pulseengine checkout: the 26 files without a final newline that hold a block scalar do not end in one.
- **YAML: `\f` decodes, and an escape YAML does not define is an error** (#1251). In a double-quoted scalar `\f` stayed as the two characters `\f`; it is now a form feed. An unknown escape (`\q`, `\.`) or `\x`, `\u`, `\U` without 2, 4 or 8 hex digits was kept literally and is now an error. A quote inside a plain scalar, block scalar or comment is text and is not checked. No local pulseengine checkout hits the new error.
- **YAML: a tab before `#` starts a comment** (#1256). `a: v<TAB># c` read as `"v\t# c"`; a comment may follow a space or a tab, so it is now `"v"`.
- **YAML: a leading byte order mark is not content** (#1253). A UTF-8 BOM ended up in the first key (`"\ufeffa"`), and before a sequence the document failed with `unexpected Dash`. The BOM stays in the syntax tree, so editing keeps it, but it is no longer part of any value or column.
- **YAML: a document marker ends a root value** (#1255). `--- finale` followed by `...` read as `"finale ..."`, and `---` followed by `...` read as `{}`. They are now `"finale"` and null.
- **YAML: a line cannot continue a quoted value** (#1259). `k: "q"` followed by an indented `more` read as `"q"` and dropped `more`; it is now an error, at the root, under a key and in a sequence item.
- **YAML: JSON-style flow mappings, root block scalars and root plain scalars that continue at column 0 are read** (#1259). `{"a":1}` (no space after a quoted key's `:`), `--- |` and `plain\nspans` were refused. `["a":1]` read as `["a", ":1"]`; it is now an error until single-pair flow entries are supported.
- **YAML: invalid block scalar headers are errors** (#1258). `|0`, `|10`, `|--` and `|#c` were read without a diagnostic.
- **Recorded results: a newer pass on one environment no longer hides a failure on another** (REQ-417, #1241). Readiness, `trace-results` and the results view kept one result per artifact across all runs, so a test failing on `rpi5` and passing later on `macos-arm64` read as passing, also under `release.require: results`. The latest result is now kept per `run.environment`; results files without one read as before. `rivet import-results --format junit --environment <name>` records where the tests ran. Declaring which environments a requirement must pass in is still open.
- **YAML: plain scalars inside flow collections fold across lines** (#1252). `[a\n  b]` read as `"a  b"`, and in `{ t: hello\n    world }` the second line became a key `world`; they now read `"a b"` and `{t: "hello world"}`.

### Security
- **wasmtime 48.0.9** (GHSA-5m8g-xhq4-4h93, #1280). wasmtime is built only with the `wasm` feature, which the release binaries do not enable, so the published binaries never contained the affected code.
- **chrono's RUSTSEC-2026-0543 (unmaintained) is recorded** in the cargo-deny configuration (#1276).

### Dependencies
- quick-xml 0.42 (#1291; names and text are `&str`), lsp-server 0.10 (#1292; `Response` carries one `response_result`), and minor bumps of thiserror, regex, serde, log, petgraph and the GitHub Actions in use (#1281, #1262, #1238, #1265, #1271, #1273, #1274, #1234, #1264).

### CI
- **No fork pull request reaches a self-hosted runner** (#1287). Every self-hosted job uses a fail-closed same-repository guard, and `tools/ci/check-selfhosted-fork-guard.rs` enforces it in YAML Lint, with a planted unguarded site as its negative control.
- **GitHub-hosted jobs run on `ubuntu-24.04`**, not `ubuntu-latest` (#1283), and the compliance action is pinned to a commit, not `@main` (#1243).

## [0.42.2] - 2026-11-13

The first published release of this work. The v0.42.0 and v0.42.1 tags exist but nothing was published under either: no GitHub Release, no binaries, no npm or Marketplace version. The v0.42.0 run failed at VSIX packaging; the v0.42.1 run was cancelled because GitHub no longer accepts the `macos-14` runner.

Evidence that can say how much it covers: clause discharge for `rivet verify`, recorded test results in coverage and release readiness, and `rivet yaml to-json` for tools that cannot link rivet-yaml. salsa moves to 0.28.5, which fixes RUSTSEC-2026-0308.

This release is wrong if `rivet verify` advances an artifact whose description states a numbered clause list without `--clauses-discharged`, or if `release.require: results` reports an artifact ready whose latest recorded result failed.

### Fixed in 0.42.2
- **The x86_64 macOS binary builds again** (#1240). GitHub refuses the `macos-14` runner label ("The configuration 'macos-14-arm64-us-default' is not supported"), which cancelled the v0.42.1 release run before Create GitHub Release. That build now runs on `macos-15-intel`.

### Fixed in 0.42.1 (not published)
- **The VS Code extension packages again** (#1213 regression). A dependency bump raised `@types/vscode` to ~1.145.0 while `engines.vscode` stayed ^1.91.0, and `vsce package` refuses that pair. `@types/vscode` is back at ~1.91.0, Dependabot no longer raises it past the engine, and the CI VS Code Extension job now runs `vsce package` as the release does.

### Added
- **Clause discharge in the reports** (REQ-308, #1168). `rivet coverage
  --tests` shows the discharge `rivet verify` recorded next to each marker
  count (`clauses 2/3`, `clauses stale`, or `clauses —` when the description
  states no clause list), and `rivet trace` / `rivet trace-results` show it
  for the traced requirement. JSON gains a `discharge` object
  (`{"discharged", "total", "stale"}`). A stale record shows as stale, never
  as its old fraction.
- **Repository boundary manifest** (REQ-415, #1159). A new embedded
  `manifest` schema declares `provides` (what a repo ships: crate, component,
  wit-package, release-asset, proof-target, bazel-target, required-check,
  contract, tool, oci) and `consumes` (what it pins, as
  `pin: {kind: tag|rev|sha256|path+ref|oci, value}`). `rivet validate` fails
  on an unknown kind or pin kind, an empty pin value, or a missing
  kind-specific field or locator. `rivet manifest export --format json`
  prints or writes (`--output`) `pulseengine.manifest.json`, which conforms to
  the new `schemas/pulseengine.manifest.v1.json`, keeps every declared field,
  and lists each entry's gates (`gated-by` links and `required-checks`). It
  exits 1 when a manifest artifact fails validation and 2 on a usage error.
  See `rivet docs manifest`.
- **Merge-queue ready CI, and cheaper docs-only PRs** (REQ-412). `CI` runs on
  the merge queue's `merge_group` event, so `CI Gate` reports for a queued PR;
  queue runs diff against the queue base and skip the advisory jobs. Kani,
  Verus, Rocq, Playwright and the Criterion benchmarks now run only when their
  inputs change, through the extracted `tools/ci/detect-changes.sh` and its
  self-test. Push to main still runs everything.
- **Fix-hotspot check** (REQ-409). A pull request whose title or commits are a
  `fix:` and that changes a source file with 6 or more `fix:` commits on
  `main` in the last 60 days fails the new `Fix hotspot` workflow, unless the
  PR is a `refactor:` or its body cites an open issue labelled `refactor`.
  `python3 tools/ci/fix-hotspot.py --base origin/main --distribution` lists the
  current counts; `.github/ISSUE_TEMPLATE/refactor.md` is the refactoring task,
  and AGENTS.md says what to do when the check fires.
- **`rivet yaml to-json`** (REQ-408, #1094) prints a YAML file, or stdin with
  `-`, as JSON through rivet's own parser, so Python and Node repos can read
  their inputs without a second YAML library. It works outside a rivet
  project, keeps the document's key order, and on a parse error or refused
  construct (tags, complex keys, multi-document streams) exits 1 with
  `file:line:column` on stderr and nothing on stdout. Integer, float and bool
  keys become their YAML text; null keys, NaN and infinities are errors.
  `rivet-yaml` gains a README stating the supported subset (#930).
- **Wish detector** (REQ-411, #1127). `dev` 0.6.0 and `aspice` 0.3.0 ship a
  validation rule, `V-requirement-has-verification-criteria`, that reports an
  approved-or-later requirement (dev `requirement`; aspice `system-req` and
  `sw-req`) whose `verification-criteria` is missing, empty or whitespace:
  nothing can challenge it (ASPICE SYS.2.BP1 Note 2). It reports at `info`, so
  a project whose CI fails on warnings does not turn red on upgrade. `dev`
  gains the optional `verification-criteria` field. New topic: `rivet docs
  verification-criteria`. This repository's own store reports 288 of 405.
- **Clause discharge for `rivet verify`** (REQ-308, DD-084, #838). When a description
  states a numbered clause list (lines `1.`, `2.`, ... in order, or a final `#
  rivet: clauses = N` line), `rivet verify` now refuses to advance until
  `--clauses-discharged` names the clauses the evidence discharges, and a
  partial discharge also needs `--note`. The judgement is written to the
  artifact as `discharged-clauses`, `discharge-note` and a
  `discharge-fingerprint` of the clause lines (new `common` 0.4.0 base
  fields), and `rivet validate` warns `discharge-stale` once the clauses are
  edited. Numbering that detection cannot count with certainty, including a
  code fence beside numbered lines, is refused, not guessed. A description
  with no clause list verifies as before; `--explain-clauses` shows what
  detection sees. 6 of this repository's 184 implemented artifacts state a
  clause list, and none is ambiguous. New topic: `rivet docs verify-clauses`.

### Fixed
- **A misspelled `artifacts:` key is reported** (#1224, extends REQ-294). A generic-yaml
  file whose top-level key misspells `artifacts` (`artifcats:`,
  `artefacts:`, `artifact:`) loaded 0 artifacts with no diagnostic, so
  `validate --strict` passed. When other files in the same source loaded,
  the `empty-source` check from #808 could not fire either. Any top-level
  key within edit distance 2 of `artifacts` now raises
  `artifact-root-key-near-miss`, a warning by default and an error under
  `--strict`. The `yaml_footguns` fuzz target found the case.
- **salsa 0.28.5, with spar 0.48.1** (REQ-376). rivet moves spar-hir and
  spar-analysis from spar 0.13.0 to 0.48.1 and salsa from 0.26.1 to 0.28.5
  together, since rivet-core shares salsa types with spar and the two must
  resolve to one salsa. This clears RUSTSEC-2026-0308 (salsa use-after-free),
  which `deny.toml` ignored as not applicable, and that ignore is removed. A
  test in `rivet-core/tests/dependency_floors.rs` fails if `Cargo.lock` goes
  back below 0.28.5 or resolves two salsas.
- **An under-indented quoted scalar is reported as such** (#1209). Since
  0.41.0, rivet's own YAML parser rejects a double-quoted scalar whose
  continuation lines are indented no deeper than the line it opened on, for
  example a `title:` at column 4 continued at column 2. YAML 1.2 forbids this
  (yaml-test-suite QB6E), but serde_yaml, used up to 0.37, and PyYAML accept
  it, so files that loaded before can now fail to parse. The failure used to
  read `expected ':' after mapping key`. It now names the scalar's opening
  line and both indentations, and says to indent the continuation lines
  further or join the scalar onto one line.
- **`rivet lock` pins what `rivet sync` fetches** (REQ-410, #1138). With both
  `git:` and `path:` declared, `lock` pinned the local `path:` checkout,
  whatever branch it was on and whether or not it was pushed, while `sync`
  cloned the declared `ref:`. `sync --locked` in CI then fetched commits the
  declared ref never named. `lock` now pins `.rivet/repos/<prefix>`, refuses
  when that clone is missing or is a `sync --local` link, and `lock --local`
  pins the working tree on purpose. `lock --update` used to print that it
  refreshed the pins and then did nothing more than `lock`; it now syncs
  first. A failed `git rev-parse` is an error instead of an empty pin.
- **`rivet coverage --tests` counts recorded results** (REQ-414, #1128). A
  requirement with no source marker but a passing result in `results/` — a
  hardware-in-the-loop or silicon run recorded against it, or an imported
  JUnit result for a test that verifies it — is listed as "Covered by
  recorded results" with the run and environment. A failing, errored or
  only-skipped record does not cover it, and the uncovered line says why.
  The JSON gains `covered_by_results` and `uncovered_evidence`, omitted when
  empty. New topic: `rivet docs recorded-results`.
- **`release.require: results`** (REQ-413, DD-083, #1129), the strictest
  release-readiness mode: everything `require: evidence` checks, plus a
  passing recorded result for the artifact or something tracing to it. A
  withheld artifact names why (latest result fails, only skipped or blocked,
  or none recorded), and the JSON row carries `result_evidence`. A skip is
  "not exercised", not a failure. The mode refuses to run without
  `results:`. The default and the other modes are unchanged, apart from the
  verdict line, which now says "not yet release-ready" instead of "not yet
  verified".

## [0.41.1] - 2026-10-20

A patch for one regression and two reports from downstream projects.

- **Validation no longer walks symlinks.** v0.41.0 made `validate` scan source
  for `rivet: verifies` markers, and the scan followed symlinked directories
  and ignored `.gitignore`; on WSL2 a link into the Windows drive kept it
  running for hours (#1097). The scan now stays inside the tree and honours
  ignore files, including a new `.rivetignore`.
- **The HTML export is reproducible** and no longer embeds the builder's
  workspace path (#1104).
- **Robot Framework suites count as evidence** (#1105).
- **Marker attribution and ignore-file scope tightened** (REQ-405, REQ-407).

### Upgrade note

Markers inside gitignored or symlinked directories no longer count as
evidence. List such paths in a `.rivetignore` negation (`!path`) or move them,
and run `rivet coverage --tests` before and after upgrading to compare.

### Security
- **wasmtime 48.0.6 → 48.0.7** (RUSTSEC-2026-0378, RUSTSEC-2026-0379) — a
  host panic lowering a component-model stream into a guest expecting another
  payload type, and an aarch64 Cranelift miscompile of large `br_table`
  instructions. Only `--features wasm` builds carry wasmtime; the published
  binaries do not. The `Cargo.lock` floor test now rejects 48.0.6 and 49.0.3.
- **rustls-webpki 0.103.16** (RUSTSEC-2026-0382) — certificate verification
  could accept distrusted intermediates. It reaches rivet only through the
  optional `oslc` feature; the published binaries are built without it.

### Fixed

- **Marker scanning no longer follows symlinks or ignored paths** (REQ-405,
  #1097) — the `rivet: verifies` scan that every validate run performs walked
  symlinked directories and ignored every ignore file, so on WSL2 a link into
  `/mnt/c` made validation run for hours. The walk now skips symlinks (which
  also removes link cycles) and honours `.gitignore`, `.ignore`,
  `.git/info/exclude` and a new project-local `.rivetignore`. The marker set
  found in this repository is unchanged.
- **The HTML export is reproducible and carries no local paths** (REQ-406, #1104) —
  two `rivet export -f html` runs over the same tree differed in 190 of 1215
  files because backlinks, the traceability graph and the document-linkage
  tables were built in hash-map order. The link graph now orders incoming links
  by link type then source id, and the export renders the store in id order, so
  repeated exports are byte-identical (0 of 1215 differ on this repository).
  Artifact pages also wrote `data-source-file` as an absolute path of the
  building machine; a static export now writes it relative to the project root,
  while `rivet serve` and the VS Code webview keep the real path they open.
- **Marker attribution and ignore-file scope tightened** (REQ-405, REQ-407) —
  a Robot marker is named after a test case only inside `Test Cases`, `Tasks`
  or `Keywords` sections (any case, singular or plural, any number of `*`);
  under `Settings` or `Variables` it falls back to `file:line` instead of
  taking the neighbouring setting as its name. The marker walk reads ignore
  files from the project root down to each scanned directory and no longer
  reads any above the project root, so a stray `.gitignore` in a home
  directory cannot hide evidence. `.ignore`, `.git/info/exclude`, the
  global-ignore opt-out and the symlink-loop guard now have tests that fail
  when the behaviour is reverted.

### Added

- **Robot Framework markers** (REQ-407, #1105) — `.robot` and `.resource`
  files are now scanned for `# rivet: verifies <ID>` markers; they were skipped
  before any pattern ran, so a Robot suite could never be evidence for a
  requirement. A marker on the comment lines before a test case, or inside its
  body, is attributed to that test case's name.

## [0.41.0] - 2026-10-15

v0.41.0 is about **owning what rivet reads and proving what it claims**.
Every artifact rivet loads used to pass through serde_yaml, an archived crate
whose unmaintained C port failed the advisory gate on every pull request; rivet
now reads and writes YAML with its own parser and emitter, judged against the
official yaml-test-suite.

- **Its own YAML.** The lossless CST that already backed editing now feeds a
  serde deserializer and a libyaml-compatible emitter. Before serde_yaml was
  removed the two agreed byte for byte on every YAML file and docs block in
  this repository; after, the pinned yaml-test-suite is the oracle in CI: 402
  cases, none read silently wrong. Tags are refused rather than guessed, and
  anchors expand under a copy cap.
- **Surfaces that agree.** The static export, MCP, snapshots and the coverage
  JSON now give the same answer as `rivet validate` (REQ-400), and link-type
  source and target restrictions are enforced instead of documented (REQ-401).
- **Gates that can fail.** A pull request that adds a traceability finding on
  implemented work now fails; a link with an empty target fails validation on
  both paths; Kani runs only the proofs that verify instead of dying before any
  ran; and `rivet verify --dry-run` shows the evidence before it is written.
- **Supply chain.** wasmtime and rustls advisories are cleared, and the
  advisory gate now sees dependencies behind features.

### Added
- **musl Linux release assets** (#980) — `rivet-<tag>-x86_64-unknown-linux-musl.tar.gz`
  and the aarch64 equivalent now ship alongside the gnu archives, built with
  `cross` and verified statically linked at release time. The gnu assets still
  carry a glibc floor that excludes Alpine, distroless-static, and older LTS
  distros; the musl archives pick up those targets without regressing anyone
  on the gnu triple. varve resolves a Linux host to the gnu triple
  (pulseengine/varve#175), so the musl archive is what the rolling layer
  ingests for its Linux platform keys.
- **`corrective: true` on a requirement** (dev schema 0.5.0) — a requirement
  that fixes a defect or closes a gap is satisfied by its fix, not by a
  feature or design decision, so it is exempt from `requirement-coverage`
  (through the existing `exempt-when-field`, #848). It still needs
  verification.
- **CI traceability ratchet** (part of REQ-389, which continues in the next release) — a pull request now fails when it
  adds a traceability-rule warning or error on an artifact at implemented,
  verified, accepted or released that its base did not have, for example a
  requirement promoted to implemented with no verifying test. The existing
  backlog does not fail; only what a change adds does. Both trees are judged
  by the pull request's own binary (`tools/ci/traceability-ratchet.py`).
- **`rivet verify --dry-run`** (REQ-404, #1037) — reports the evidence and
  whether the artifact would be advanced, without writing; a refusal still
  exits non-zero, so a traceability sweep can preview its effect.

### Security
- **serde_yaml and unsafe-libyaml are removed** (REQ-346) — rivet now
  parses and writes YAML with its own code. serde_yaml was archived upstream
  and RUSTSEC-2024-0449 marks its unsafe-libyaml dependency unmaintained with
  no upgrade.
- **wasmtime 48.0.3 → 48.0.5** (REQ-402; RUSTSEC-2026-0321 to
  RUSTSEC-2026-0327) — seven advisories against the WASM adapter runtime: a
  native stack buffer overflow from an unvalidated async callback result count,
  two GC heap corruptions, a `poll_oneoff` path that bypassed fuel accounting,
  uninitialised padding copied into guest memory, a host panic on pre-epoch
  timestamps, and unbounded host allocation for guests without stdio. **Who
  was affected:** source builds with `--features wasm` and `rivet-core` used as
  a library with that feature. The published binaries are built without it and
  contain no wasmtime. A test now fails on every `cargo test` run if
  `Cargo.lock` resolves an affected release again.
- **wasmtime 48.0.5 → 48.0.6** (RUSTSEC-2026-0353 to RUSTSEC-2026-0364) —
  host panics in component start functions and after traps, a missed
  async-entrypoint check and unaligned exception-tag data. Same exposure as
  above: `--features wasm` builds only. The `Cargo.lock` floor test now
  rejects 48.0.5 and 49.0.2.
- **rustls 0.23.45 → 0.23.46** (RUSTSEC-2026-0346 to RUSTSEC-2026-0349) —
  four advisories in the TLS stack: ECH-rejection data leakage, unbounded
  certificate decompression, a key-exchange downgrade and session secrets in
  `Debug` output. rustls reaches rivet only through reqwest behind
  `rivet-core`'s optional `oslc` feature; the published binaries are built
  without it.
- **The advisory gate now sees feature-gated dependencies** (REQ-402, #1034) —
  `cargo deny`, the only advisory check in CI Gate, analysed default features
  only, so it passed on wasmtime 48.0.3. It now analyses every feature. The
  advisories were caught only by the nightly `cargo audit`, which does not
  block merges.

### Fixed
- **YAML read fixes in the artifact extractor** (REQ-346), found by the
  yaml-test-suite: `...` or `---` inside a value (`title: ...`) ended the
  document and dropped the rest of the file; a block scalar took in
  less-indented comment lines after it and ignored an explicit indentation
  indicator (`|2`); a flow sequence or scalar on the line after its key, a
  flow collection spanning lines, an indented root sequence and `- - x`
  nested sequences failed to parse.
- **`rivet add --field` and `rivet validate` on mapping / sequence fields**
  (#1021, extending the v0.40.0 fix for REQ-385) —
  `--field 'produced-by={name: X, version: Y}'` on an
  `ordeal-certificate` (and every other `type: mapping` field) wrote the
  quoted string literal, so `recheck.command` and `produced-by.version` read
  as `None` for every consumer. `rivet validate` accepted it because
  `field-type-mismatch` covered only boolean/numeric declared types.
  `rivet add` now routes through the same coercion helper `rivet modify`
  uses (#1008, REQ-385), parses the value against the schema's declared
  `type: mapping` / `sequence` / `list` / `list<...>`, and refuses an input
  that is not of that shape rather than silently storing a string. The
  validate check grows the same arms, so a legacy string that landed before
  this fix is now flagged with the flow-syntax rewrite hint.
- **`rivet validate` passed a link with an empty target** — an explicit
  `target: ""` was dropped by the default (incremental) path, so `validate`
  passed while `validate --direct` reported the broken link. Both paths now
  report it. Shorthand `losses: null` still means "no link". Found by the
  yaml_footguns fuzzer, which had failed on it on every scheduled run.
- **Source markers lost ids** (part of REQ-389) — a marker naming several ids
  (`// rivet: verifies SC-15, UCA-D-3`) counted only the first, a dotted STPA
  id (`H-13.1`) was cut to its parent (`H-13`), and a file-level `//! rivet:
  verifies` marker was not read at all. All three now count. On this
  repository 32 more markers are found and 20 more artifacts carry marker
  evidence.
- **`rivet validate` ignored `exempt-when-field`** (#848) — coverage left a
  declared-exempt source (such as a GSN `undeveloped: true` goal) out of the
  rule, but the validator still warned on it. Both now agree.
- **The HTML export carries the dashboard's static sections** (REQ-400,
  #956) — it exported 10 of the dashboard's 18 nav sections. Traceability,
  verification, document linkage and test results (and externals, when
  configured) are now exported and linked; the diff, variants and source views
  stay server-only. The document-linkage graph linked each source-directory
  node to a document page that does not exist, on the dashboard and in the
  export; those nodes no longer carry a link.
- **The coverage JSON schema matches the output** (REQ-400, #956) —
  `schemas/json/coverage-output.schema.json` still described the v0.4.1
  output: it required `overall.covered` and `overall.total` (the output has
  `checks_covered` and `checks_total`) and typed every percentage as a number
  in [0, 100], where an empty scope gives `null`. The schema now documents the
  real output, and a test validates all five `--format json` outputs against
  their schemas in full rather than checking key presence.
- **The single-page export names a declared unmodelled rule's reason**
  (REQ-400, #956) — it showed a bare `n/a` for a rule the project lists in
  `coverage.unmodelled-rules`, where the dashboard and `rivet coverage` show
  `n/a — unmodelled: <reason>`. It now applies the project's declarations.
- **The static export's nav shows the same EU AI Act badge as the dashboard**
  (REQ-400, #956) — with the EU AI Act schema loaded and no artifacts, the
  dashboard showed `0` and the export showed nothing. The STPA type list behind
  both navs, hand-copied in two places, is now one shared list.
- **The HTML export's `--homepage`, `--version-label` and `--versions`
  work** (REQ-401, #958 item 2) — they were documented as writing a
  `config.js` that adds a home link and a version switcher, and were ignored:
  no `config.js` was written and no page loaded one. The export now writes it
  (the label defaults to rivet.yaml's `project.version`, a malformed
  `--versions` is an error), every page loads it with paths that resolve from
  nested pages, and the single-page export loads it too.
- **The MCP validate tool gives the same verdict as `rivet validate`**
  (REQ-400, #956 item 3) — it ran only the core validator on its cached
  project, so a file that did not parse, a duplicate ID or an overlapping
  source was FAIL on the command line and PASS over MCP. It now runs the CLI's
  own validation step, reports each diagnostic's `rule` and the count of broken
  cross-repo references, and reads the project from disk on each call.
- **`rivet validate` output is byte-identical across runs** (#1049, a REQ-029 regression) —
  the salsa conditional-rule query iterated the backing store's `HashMap`
  directly, so warnings for `ai-generated-needs-review` and other
  conditional rules reordered between runs. The direct `validate` path
  already iterated by sorted id (#746); the salsa path (the one the CLI
  takes) now does too, so repeated `rivet validate` and
  `rivet validate --format json` runs on the same inputs produce
  byte-identical stdout, and diff-based golden checks stop seeing noise.
- **`rivet validate --format json --baseline` prints valid JSON** (REQ-400) —
  the baseline header (`Baseline: v1 (N artifacts in scope)`) was printed to
  stdout in every format, so the JSON output did not parse. It now appears in
  text mode only, as part of splitting validation into a compute step that
  the MCP tool can share.
- **`--vendor-schemas` no longer claims to pin everything** (REQ-401, #958
  item 4) — the help and the schema docs said a vendored set is immune to
  release-to-release rule drift. A vendored bridge does load from disk, but a
  bridge that rivet discovers and that is not vendored, such as one a later
  release adds, still loads from the binary. The docs now say what is pinned
  and point to `rivet schema sources`, which shows on-disk versus embedded.
- **A document in a subdirectory is reported, not silently dropped**
  (REQ-401, #958 item 3) — the docs scanner reads only the top level of each
  `docs:` entry, but the docs topic said it loaded recursively, so a document
  placed one level too deep vanished without a word. `rivet validate` now
  names each nested `.md` file that has frontmatter and is not loaded, with a
  hint to list its directory as its own `docs:` entry or exclude it; the docs
  topic says "top level only".
- **Link-type source and target restrictions are enforced** (REQ-401, #958
  item 1) — `source-types` and `target-types` on a link type were documented
  as restrictions and never checked. A link from or to a type its link type
  does not allow is now a `link-type-restriction` warning, and a link field
  its own link type forbids is a `link-field-restriction-conflict`. Enforcing
  it showed three shipped schemas contradicting themselves; they are widened
  to what their own link fields require (aspice 0.2.1, score 0.1.1, stpa-sec
  0.1.1). **Behaviour change:** projects with such links now see warnings.
- **The release builds its test evidence again** (REQ-403, #1028) — v0.40.0
  shipped without its test-evidence artifact (`junit.xml`, coverage): the
  release builds the AADL renderer from exactly the spar commit in
  `Cargo.lock`, and that pin (spar v0.10.0) predates spar's solver-free WASM
  build, so a C++ solver failed to compile for `wasm32-wasip2`. spar is now
  pinned to v0.13.0, the first tag with that build. The published binaries were
  never affected.

### Changed
- **API: the YAML CST moved to `rivet-yaml`** (REQ-346) — `rivet_core::yaml_cst`
  is now a re-export of `rivet_yaml::cst`, so every path
  (`rivet_core::yaml_cst::{SyntaxKind, YamlLanguage, Token, ParseError, lex,
  parse, line_starts, offset_to_line_col}`) still resolves. cargo-semver-checks
  cannot follow re-exports of another crate's items and reports them removed;
  this is recorded as an accepted 0.41 change (maintainer decision).
- **rivet reads and writes YAML with its own parser and emitter** (REQ-346).
  Artifacts, schemas and config read exactly as before: on every YAML file
  and docs YAML block in this repository the new path matched serde_yaml
  byte for byte, and files rivet writes are unchanged. Error messages keep
  serde_yaml's form (`artifacts[1]: missing field 'type' at line 7 column 5`).
  **Behaviour change:** YAML tags (`!tag value`) are now refused with their
  position; serde_yaml accepted them. Conformance is gated in CI against the
  official yaml-test-suite: no case is read silently wrong.
- **A `rivet: verifies` source marker counts as verification evidence in
  coverage and validation** (part of REQ-389) — `rivet verify` and release readiness
  accepted a marker, but the traceability rules counted only `verifies` links,
  so a requirement verified through a marker still read as unverified in
  `rivet validate`, `rivet coverage`, the dashboard, the API, MCP and `rivet
  context`. Rules whose required backlink is `verifies` now credit markers on
  every surface. **Behaviour change:** coverage rises where markers exist
  (on this repository, requirement verification went from 7.2% to 44.1%), and
  those warnings disappear. Markers are scanned only by commands that compute
  coverage or verification. The rule descriptions in the shipped schemas still
  read "a `verifies` backlink".
- **Snapshots record an empty scope as `null`, not 100%** (REQ-400, #956) —
  `rivet snapshot` stored coverage as a number and wrote 100 for a rule or
  project with nothing to score, so a snapshot and every delta computed from
  it said 100% where the CLI, dashboard, API and MCP say n/a. Snapshot format
  v2 stores `null`; a delta against a `null` side is `null`; v1 snapshots still
  read. **Behaviour change:** consumers of snapshot JSON must accept `null`
  for `coverage.overall` and each rule's `percentage`. In rivet-core,
  `CoverageData.overall`, `CoverageRuleData.percentage` and the matching delta
  fields are now `Option<f64>`.
- **Kani runs only the proofs that verify** (REQ-391, #839) — on Linux only
  1 of the 27 harnesses verified; 25 timed out on CBMC's model of `String`,
  `Vec` and `HashMap`, and one stopped on an unsupported system call. Those
  26 are parked behind `cfg(kani_slow)` with the reason recorded in
  `proofs.rs`; they still compile and prove nothing until rewritten. The docs
  no longer count them as verification evidence.
- **`rivet verify` counts a link only from a verified artifact** (REQ-404,
  #1037) — it promoted a requirement on the mere presence of a `verifies` link,
  so in meld a requirement became `verified` while its only verifier was
  `implemented`, and the output said `evidence: 1 incoming verifies link(s)`.
  A link now counts only when its source is `verified`, `released` or
  `accepted`; the output names each linked artifact with its status, and
  a link from an unverified one is listed but not counted. **Behaviour change:**
  `verify` now refuses a requirement whose only evidence is a link from an
  unverified artifact; verify that artifact first, or add a
  `// rivet: verifies <ID>` marker. Already-verified artifacts are unchanged.
- **The release publishes to Open VSX without a stored token** (toward REQ-397, verified against these assets after the release) —
  with trusted publishing, the release job exchanges its GitHub OIDC token for
  a five-minute token that can publish only this extension. The job chooses
  its mode explicitly: an `OVSX_PAT` secret publishes with the token, the
  repository variable `OPENVSX_TRUSTED_PUBLISHING=true` publishes by trusted
  publishing, and with neither it warns and skips. A configured registration
  that cannot obtain a token is an error, never a skip. `ovsx` is pinned to
  1.2.0, the first release that supports it.

## [0.40.0] - 2026-10-01

v0.39.0 stopped the release surface from saying one thing and doing another.
v0.40.0 applies the same test to the rest of rivet: **surfaces that stopped
telling the truth, and the checks that would have caught them**. Most of it was
found by comparing rivet's own surfaces with each other, or its output with a
real system's, rather than by a report.

- **The same fact, one answer.** Coverage for an empty scope was `n/a` on the
  CLI and a green 100% on the dashboard, the static export, the JSON API, MCP
  and `rivet context`; a malformed HTTP filter returned everything; ReqIF
  erased `release`; OSLC called a rewired artifact unchanged. Each surface now
  routes the fact through one function, and tests assert the surfaces agree.
- **Evidence judged by what each type actually needs.** The release note and
  `release: require: evidence` read the schema's own rules per type instead of
  asking every artifact for a `verifies` link.
- **Checks that could not fail, now can.** The review gate for AI-authored
  artifacts never fired; the spar drift guard never matched; `docs check`
  passed over a CHANGELOG that listed work under the wrong releases. Each now
  fires, and each fix carries a test that fails when it is reverted.
- **Measured against real systems.** The `needs.json` importer, checked for the
  first time against sphinx-needs 8.5.0 output, now keeps 809 of 809 links and
  their types (it kept 331, all as `satisfies`). Cross-repo backlinks are no
  longer invented from ID collisions (115 of 172 on ordeal were).
  The comparison with sphinx-needs that found the importer gap also records
  what rivet will not build beside it (DD-082): no LLM quality scoring, no
  proprietary ALM connectors, no S-CORE-specific tooling before S-CORE
  decides.

### Added
- **The built-in reference is readable outside the binary** (REQ-396) —
  `rivet docs --export docs/reference` writes every `rivet docs` topic as
  Markdown; the export is committed, and `rivet docs check` fails when it no
  longer matches the binary. A `context7.json` makes rivet discoverable to AI
  coding assistants through Context7; a test keeps its guidance to real
  commands, flags and filters.
- **The release workflow can publish the VS Code extension to Open VSX** —
  the registry VSCodium, Cursor and Windsurf install from; previously only the
  Microsoft Marketplace. The job confirms the version is listed before
  reporting success. It needs an `OVSX_PAT` secret and warns and skips without
  one; the listing is confirmed once a release runs with the token.
- **`release: require: evidence`** (REQ-384) — a mode that makes "cuttable"
  stricter instead of looser: an artifact is release-ready only when its
  status is ready **and** no `error`-severity traceability rule for its type
  is missing. `accepted` alone is no longer enough; warning and info rules
  stay advisory. `rivet release status` names the rule that blocks each
  withheld artifact. `rivet docs release-status` now says where cuttable is
  defined: the `release:` block per project, rule severity per type (DD-081).
  **Behaviour change:** `release.require` accepts only `status`, `coverage`
  or `evidence`; any other value — `coverag` was silently ignored — now fails
  the release commands.

### Security
- **wasmtime 47.0.4 → 48.0.3** (RUSTSEC-2026-0315, RUSTSEC-2026-0316) — two
  advisories let a guest escape its fuel budget: `call_ref` and exception
  `catch` drop fuel accounting, and dynamic record lifting allocates past the
  limit. rivet's WASM adapter runtime bounds guests with fuel. The 47 line has
  no fixed release. Preopened adapter directories stay read-only
  (`FsPerms::ReadOnly`, 48's merge of the former directory and file
  permissions).

### Fixed — safety
- **`--qualification-mode` no longer allows `docs check --fix`** (REQ-396) —
  it treated every `docs` command as read-only, but `--fix` rewrites
  documentation files; `--fix` and the new `--export` are refused in that mode.
- **`verified` can no longer be written without evidence** (REQ-381, #952) —
  `rivet verify` refuses to advance an artifact without a `verifies` link or a
  source marker, and that refusal is what `verified` means. But `rivet modify
  --set-status verified`, `rivet sql UPDATE … SET status='verified'`,
  `rivet batch` and the MCP modify tool all wrote it with no evidence at all.
  They now refuse and name `rivet verify` as the path. `accepted` stays
  directly settable: it records a human decision, with `reviewed-by`.
- **`--qualification-mode` is now an allowlist** (REQ-381, #952) — it promised
  to refuse anything outside the tool-confidence claim, which declares five
  things out of scope, and refused exactly one: `sync`. It also ran after
  `init`, `context`, `lsp` and `mcp` were dispatched, so it never saw them —
  and `mcp` exposes write tools the claim explicitly declares not qualified.
  It now runs before any dispatch and permits only the covered commands plus
  those that only read and print. **Behaviour change:** in this mode, `modify`,
  `sql` writes, `export`, `context` (without `--stdout`), `verify`, `mcp` and
  the other writers are refused.

### Fixed
- **Importing `needs.json` keeps every link and its type** (REQ-398) —
  checked for the first time against real sphinx-needs 8.5.0 output (useblocks'
  public demo): of 809 links only 331 arrived as links, all typed `satisfies`,
  and the rest (`implements`, `derives_from`, `mitigates`, …) landed in
  `fields` as untyped text. Every sphinx-needs link field now imports as a link
  typed by its name (`derives_from` → `derives-from`). **Behaviour change:** a
  project whose schema does not declare those link types now sees them in
  `rivet validate`, instead of losing them silently.
- **The CHANGELOG told a wrong release history, and no gate noticed**
  (REQ-399) — a second `[0.33.0]` section listed v0.34.0 work, and the
  `[0.31.0]` and `[0.16.0]` sections carried fixes that first shipped in later
  releases. All three are restored from their tags. `rivet docs check` now
  fails on a repeated release heading, a repeated subsection heading in an
  untagged section, and a released section that no longer matches its tag,
  apart from the `Closed issues` block `rivet release` adds. It reports when it
  could not compare any section because no tag was available.
- **No surface reports 100% coverage for an empty scope any more** (REQ-387,
  #956 items 1–2) — only the CLI rendered `n/a`; the dashboard, static
  export, JSON API and MCP painted a green 100%, `rivet context` told an agent
  "Overall: 100.0%", and `--fail-under` reported `"passed": true` in the run
  that exited 1. All now say `n/a` / `null`, and all honour
  `coverage.unmodelled-rules` with the declared reason. New
  `percentage_opt()`-style methods replace the deprecated ones that return 100.
  **Behaviour change for API consumers:** `/api/v1/coverage`, `/api/v1/stats`
  and the MCP coverage tool return `"percentage": null` for a rule with nothing
  to score (`total: 0`); a Grafana panel reading the field should treat null as
  no data rather than zero.
- **Cross-repo backlinks are no longer invented from ID collisions**
  (REQ-395, #1015) — an external artifact's unprefixed link target, which
  names its own artifact, was counted as a backlink to whichever artifact of
  the consuming project shared that ID. On
  ordeal, 115 of 172 reported backlinks were such collisions. Only a prefixed
  reference (`prefix:ID`) crosses a project boundary now.
- **The review gate on AI-authored artifacts can now fire** (REQ-388, #958) —
  `ai-generated-needs-review` could never fire on a valid store, for two
  reasons: it tested `status: active`, which is not a status, and it read
  `provenance.created-by` / `provenance.reviewed-by`, which dotted paths never
  resolved. **Behaviour change:** an AI-authored artifact that is approved or
  later (approved, implemented, verified, released, accepted) and has no
  `reviewed-by` now gets a warning; record one with `rivet stamp <ID>
  --reviewed-by <name>`. A conditional rule that no allowed value can satisfy
  is now reported (`conditional-rule-unreachable`). `common` schema 0.3.1.
- **Documentation that described behaviour rivet does not have** (REQ-388,
  #958) — AGENTS.md named a `baseline` field for release planning (it is
  `release`), inside a section `rivet init --agents` would overwrite; the MCP
  catalog said fifteen tools and omitted `rivet_bundle`; smaller claims about
  rule consistency, orphan detection, JSON schemas and `init` are corrected.
- **`--set-field` writes the type the schema declares** (REQ-385, #1008) —
  `rivet modify --set-field backlog=true` wrote the string `"true"` for a
  field declared boolean, so `exempt-when-field`, which honours only a boolean,
  silently did not apply. `modify`, `batch` and the MCP modify tool now write
  boolean, integer and number fields as unquoted typed values, and refuse a
  value that doesn't parse (`'yes' is not a boolean`). `rivet validate` warns
  (`field-type-mismatch`) on strings older versions already wrote.
- **Surfaces that disagreed about the same fact now agree** (REQ-387, #956,
  items 4–8):
  - A malformed `filter=` on the HTTP API returned **every artifact with HTTP
    200**; it is now a 400 `invalid_filter`, as on the CLI.
  - A ReqIF round trip erased every artifact's `release`; it now travels as
    `rivet:release`.
  - OSLC sync called an artifact unchanged while ignoring its links; links and
    fields now count.
  - `rivet bundle --as yaml` dropped an external link's delegation payload that
    `--as jsonl` kept.
  - The `supply-chain-dev` bridge shipped on disk but not in the binary, so
    `common, dev, supply-chain` failed with an undefined link type.
- **20 mutants that survived the scheduled mutation run are killed**
  (REQ-386, #1009) — no test checked which field the conditional-rule and
  variant machinery reads: deleting the `status` and `description` lookups
  survived. In-module tests now cover variant field lookup, condition
  equivalence and conditional-rule overlap, and a lossless truncated-input test
  kills 11 further survivors in the s-expression lexer.
- **One spar revision per binary** (REQ-390, #951) — the release built the
  `rivet serve` AADL renderer from spar's default-branch HEAD while the native
  parser stayed on the `Cargo.lock` pin, and the drift guard in `build.rs`
  could never fire (it looked for `rev =`; the pin is `tag =`). The release
  now fetches exactly the locked commit, `scripts/build-wasm.sh` refuses any
  other, and `build.rs` warns on drift. `build.rs` also no longer runs `git
  checkout` inside your sibling spar repository.
- **The release note no longer reports design decisions as unevidenced**
  (REQ-383) — it asked every artifact type for a `verifies` link, so the
  v0.39.0 note listed 6 of 14 delivered artifacts, all accepted and reviewed,
  as having "NO verification evidence". It now judges each artifact by the
  traceability rules its schema declares for its type, lists every rule's
  state per artifact, counts advisory misses, and adds an **Approval** section
  with the `reviewed-by` records. The JSON keeps every existing field and adds
  `rules`, `has_evidence`, `reviewed_by`, `without_evidence` and
  `missing_error_rules`.
- **`rivet sql` help no longer says it is read-only** (#952) — it said "runs
  read-only SQL" and "writes are a planned follow-up slice" while `UPDATE`
  wrote to the project. It also named an in-memory SQLite; the engine has been
  gluesql since REQ-231.
- **Help text no longer points at docs topics that do not exist** (REQ-382,
  #1002) — `rivet release status --help` sent readers to `rivet docs
  release-status`, which printed "Unknown topic" on every install even though
  the document existed in the repository; an embedded topic likewise pointed at
  `rivet docs coverage`. The release-status note is now embedded, and **an
  unknown topic now exits 1** — it exited 0, so no script could detect a
  dangling pointer. A test now requires every `rivet docs <topic>` pointer in
  the help text and embedded topics to resolve.

## [0.39.0] - 2026-09-25

v0.38.0 fixed a parser that was wrong five ways. This release is about the
layer above it: **places where rivet said one thing and did another** — and
most were found by measuring rivet against its own claims rather than by a
report.

- The release note existed and **reached nobody**. Since v0.37.0 rivet has
  generated an Automotive SPICE 11-03 note from the trace, while every release
  still shipped a flat pull-request list as its body. It is now generated in CI at
  the tag, signed alongside the binaries, used as the release body, and placed
  in the compliance bundle — the one artefact meant to stand alone.
- Bulk mutations **looked atomic and were not**. `modify --where` and `batch`
  validated everything first and then wrote one file at a time; reproduced on
  this repository, a failing bulk modify exited 1 with eleven files already
  rewritten.
- The semver gate **passed having checked nothing** — "0 checks: 0 pass, 254
  skip" against a squatted crate — and, once pointed at the right baseline,
  turned out to have no lint for a retyped public field. Both are now on the
  record beside the gate.

Three long-open research questions also closed by recorded decision rather
than by code — Google's Open Knowledge Format, autoformalizing requirements to
Lean, and a supply-chain evidence bridge — each read from source, and each
**accepted by the maintainer**, not by the tool. They carry `reviewed-by`,
making them the first human-reviewed records in rivet's own store.

**One caveat in this release's own note.** The generated 11-03 note reports six
artifacts as having "NO verification evidence". Those six are the accepted
decisions above: their evidence is a named human's acceptance, which is the
correct evidence for a decision, not a test. The generator does not yet
distinguish *accepted by a reviewer* from *unevidenced*; that is a known gap,
not a finding against these six.

### Fixed
- **The generated release note now ships with the release** (REQ-369) — the
  release body was `gh release create --generate-notes`, a flat list of merged
  pull requests. The 11-03 note is now generated in CI at the tag, collected
  before the checksum step so the cosign signature over `SHA256SUMS.txt` covers
  it, and used as the release body with GitHub's list appended underneath. The
  body is composed explicitly rather than by combining `--notes-file` with
  `--generate-notes`, whose interaction gh does not document, and is read back
  after publishing — the job fails if the note is not in it. Because
  `release.yml` only runs on a tag, the logic lives in a sourceable script with
  its own oracle, or it would have shipped never having run.
- **The semver gate verified by measurement, with its limit recorded**
  (REQ-368) — against `origin/main` it runs "196 checks: 196 pass"; the pre-fix
  form ran "0 checks: 0 pass, 254 skip" against a squatted crates.io
  placeholder — and **both exit 0**. Recorded beside the gate: a green Semver
  Checks is not "no breaking change". cargo-semver-checks has no lint for a
  public field whose type changed, shown on this release's own `SqlResult`
  change.
- **The compliance bundle now carries the generated release note** (REQ-371) —
  the bundle is the audit deliverable, holding the traceability matrix,
  coverage, validation, rendered specs and the ReqIF/generic-yaml exports, and
  it contained no release note. An assessor handed the bundle alone therefore
  got no Automotive SPICE 11-03 item, even though rivet generates one from the
  trace and now ships it as a signed release asset. The bundle receives the
  **same** generated note rather than a regenerated one, so the two copies
  cannot disagree. A requested file that does not exist fails the build rather
  than being skipped — a bundle silently lacking a document it advertises is
  the defect being closed.

- **Bulk mutations are no longer half-applied** (REQ-366, REQ-367 — #965, #955)
  — `modify --where` and `batch` both validated every target up front, which
  reads as all-or-nothing, and then wrote one file at a time. Reproduced on a
  pristine copy of this repository, a bulk `modify --where` setting a release
  exited 1 naming an artifact belonging to the vendored external project, with
  **eleven files already rewritten**. An agent reading exit 1 reasonably
  concludes nothing was written. Both commands now compute every file's new content before committing
  any of it, and each file is committed via a temporary file plus a rename so
  none is ever observed half-written. `--where` also no longer selects external
  artifacts, which are read-only here, and `rivet modify` on an external is now
  refused by name in the pre-pass instead of failing inside the write loop.
  This does **not** make the commit atomic across files: a process killed
  mid-commit can still leave some files updated. Cross-file atomicity needs a
  journal; the defect fixed here is a computation error leaving files
  rewritten, and staging removes that class entirely.

<!-- rivet-docs-check: ignore TR-038 -->

### Added
- **`release` is now a column in `rivet sql`** (REQ-372) — the artifacts table
  projected `id`, `type`, `title`, `description`, `status` and `fields_json`
  but not `release`, so the obvious planning query failed outright with
  `identifier not found: release`. There was no workaround: `release` is a
  first-class field, not an entry in `fields`, so neither `fields_json` nor the
  `fields` table could reach it. `SELECT release, COUNT(*) FROM artifacts
  GROUP BY release` now works, as does joining release against status,
  provenance or links.
- **`witness-sha256` and `bit-map-sha256` fields on
  `ordeal-certificate`** (#988) — additive optional fields mirroring
  the ordeal-cert/v1 `witness.assignment_sha256` and
  `witness.bit_map_sha256` (ordeal TR-038). Consumed by the downgrade
  above; absence remains valid for existing SAT bundles (INFO level for
  unknown neighbouring fields preserved, 0.32.0 compatibility).
- **`rivet release list`** (REQ-370) — enumerates every release label the store
  knows about with its artifact total, its verified count and whether it is
  cuttable. `rivet release status` already answered "is this one release ready",
  but only if you knew the version string; nothing answered "which releases are
  there". Git tags are a different set — a label exists as soon as work is
  scoped to it, so an unreleased version and a non-version label like `backlog`
  have no tag and never show up in `git tag`. Labels sort in version order, so
  v0.9.0 precedes v0.10.0, and labels that do not parse as versions sort last.
  The readiness verdict is computed by the same code path `release status` uses,
  so the two cannot disagree. The footer names the two follow-on queries, since
  the other half of the request was to be told the query rather than memorise
  it. A shipped release may legitimately read "not cuttable": its artifacts were
  scoped before the readiness rule existed, and the output says so.

### Changed
- **`rivet sql --format json` now emits typed cells** (REQ-373) — every cell
  used to cross `SqlResult.rows: Vec<Vec<String>>`, so `SELECT COUNT(*)`
  arrived as the string `"2"` and `jq 'map(.n) | add'` failed on rivet's own
  machine-readable output. Counts are now JSON numbers, booleans are booleans,
  and **SQL `NULL` is `null` rather than `""`** — so a consumer can finally
  tell "no release" from "release is empty". The `table` and `csv` formats are
  unchanged: they are text by definition and stringify at the edge, and NULL
  still renders as empty there rather than as the word `null`. `SqlResult.rows`
  is now `Vec<Vec<SqlValue>>`, a breaking change to a rivet-core public type
  that the 0.x minor bump permits.
- **`V-ordeal-cert-sat-is-self-checked` downgrade condition** (#988) —
  the honest-SAT-boundary warning no longer fires on a SAT certificate
  used as a `verifies` source when the bundle carries `witness-sha256`
  (envelope `witness.assignment_sha256`, ordeal TR-038) AND the recheck
  was recorded as `verification-result: pass`. The boundary moves from
  "SAT verdict" to "SAT bundle without a re-checked witness" — the same
  recheck-gates-verifies shape UNSAT already uses. The warning still
  fires for SAT bundles that carry no witness; this changes what
  `rivet validate` reports on downstream corpora that ingest TR-038
  bundles.

### Decided
Three research questions open since April–June closed by a recorded decision,
each read from source and accepted by the maintainer (`reviewed-by`), not by
the tool.
- **Google's Open Knowledge Format — acknowledge** (REQ-341, DD-078, #549) —
  five of the nine constructs that make a rivet trace checkable have no OKF
  representation, and its spec takes the opposite position on each. See
  `docs/design/okf-fidelity.md`.
- **Autoformalizing requirements to Lean — a bounded spike** (REQ-340, DD-080,
  #508) — the lead's premise that rivet's requirements are "pre-grounded" is
  false on rivet's own corpus, and two of its four citations are not in their
  sources. The maintainer chose a pre-registered spike over the
  recommendation to acknowledge. See `docs/design/autoformalization-assessment.md`.
- **Supply-chain evidence bridge — split** (REQ-344, DD-079, #107) — the
  schema exists and every release already produces the evidence as signed
  assets; nothing turns them into artifacts. The SBOM and attestation half
  folds into the release record; the AI bill of materials stays separate. See
  `docs/design/supply-chain-bridge-assessment.md`.

## [0.38.0] - 2026-09-23

v0.37.0 collected diagnostics that lied about themselves. This release is about
the layer underneath all of them: **rivet's own YAML reader was wrong in five
different ways, and every one of them was silently corrupting data in
production.** Not one was reported by a user. Each was found by comparing
rivet's two parsers against each other, or against an independent reader, over
the real corpus — and each fix reddened the gate that found it before it went
green.

The worst of them: 148 of 154 STPA descriptions in this repository were read
wrong (REQ-361), every controller's `feedback` field existed nowhere in rivet's
model (REQ-365), and a description written by PyYAML's own `safe_dump` was
truncated at its first line with `rivet validate` still reporting PASS
(REQ-364). The differential gate that caught the last two did not exist when
the release opened; REQ-348 built it, and it has since found a live defect on
its first run every time it was widened.

### Added
- **`rivet consolidate <dir> --release <version>`** (REQ-334) — the inverse of
  `rivet shard`: packs a shipped release's per-id files back into one file, and
  refuses to write an empty pack rather than reporting success over nothing.
- **Unscoped work is now surfaced in release readiness** (REQ-345) — 601 of 706
  artifacts carried no `release:` and were invisible to every readiness query.
  `rivet release status` now reports them as an explicit informational count.
- **`rivet get` renders `release` and `provenance`** (REQ-355) — the
  single-artifact inspector hid two first-class fields, which is why an earlier
  parser investigation could not compare provenance at all.
- **`rivet add --release`** (#962) — assigns a release at creation instead of
  requiring a second `modify` call.

### Fixed — the YAML read path
- **Block scalars were not folded** (REQ-361) — `>` and its `-`/`+` chomping
  were ignored on the rowan path, so 148 of 154 STPA descriptions disagreed
  with PyYAML in production. Ported from PyYAML's own scanner.
- **Flow mappings were dropped with no parse error** (REQ-353) — `yaml_cst` had
  no `FlowMapping` node, so `provenance: {…}` was read as nothing on 18
  artifacts. Flow mappings now emit the same `Mapping` node a block mapping
  does, so every existing walker gained flow support without knowing flow
  exists.
- **Top-level domain keys were silently dropped** (REQ-362) — an artifact
  writing `priority:` beside `id:` instead of under `fields:` lost them on
  load. They are now preserved into `fields`, with the canonical entry winning
  on collision. Refusing them instead broke a real external source, which is
  why preservation is the fix.
- **Multi-line plain scalars were truncated at the first line** (REQ-363) — the
  CST kept continuation lines only up to a blank line, and the HIR stopped at
  the first newline. Both now fold per YAML 1.2 §7.3.3.
- **Quoted scalars spanning lines were truncated** (REQ-364, #969) — opening
  quote kept, the rest dropped, no diagnostic. PyYAML's default `safe_dump`
  wraps long quoted strings at 80 columns, so STPA files written by Python
  tooling lost descriptions. A quoted token may now continue only onto a line
  indented strictly deeper than the one it opened on, which also bounds an
  older runaway where a trailing backslash carried a token past its line.
- **List-of-mapping fields became their first key names** (REQ-365, #971) —
  `control-actions: [{ca, target, action}, …]` read as `["ca","ca","ca"]` on
  the production `stpa-yaml` path. All 8 controllers in this repository's own
  control structure were affected, and every `feedback` entry was lost.

### Fixed — gates that passed while checking nothing
- **The two YAML parsers are now compared against each other** (REQ-348) — and
  the `safety/stpa` partition, where REQ-361's corruption lived undetected, is
  compared against an independent parse rather than by hand. 12 files, 347
  artifacts, 835 values, 0 mismatches.
- **`rivet check sources` exited 0 over zero cited-sources** (REQ-357) — a
  drift gate reporting success having verified nothing.
- **A CI gate could not be evidence** (REQ-352) — the marker scanner read
  neither config files nor `.github`, so two requirements had no route to
  verified.
- **`source-ref` had no drift detection** (REQ-358) — 55 artifacts referenced
  external files through a plain string while the drift-checked `cited-source`
  field sat unused on every type.
- **A bridge schema's obligations vanished when a base was dropped** (REQ-356),
  and **a bridge dropped into `schemas/` was never auto-discovered** (REQ-359)
  while the docs read as though it would be.
- **The advisories check never ran** (REQ-347) — `cargo deny check` omitted
  `advisories`, so thirteen reasoned ignores were dead config and `cargo-audit`
  sat outside `CI Gate`.
- **The runner-liveness probe** measured queue latency rather than liveness and
  its one correct answer was unreachable (REQ-354), ran on the hosted pool it
  was meant to watch (REQ-343), and fired nightly until a real outage arrived
  as the hundredth identical alert (REQ-351).

### Fixed — tooling
- **Prose-mention validation matched multi-segment ids by their suffix** (#972)
  — in a project whose ids carry a two-segment prefix, a mention of the full id
  matched only its trailing segment, and the remediation the rule printed would
  have created a false trace to an unrelated requirement.
- **`classify_failure` called a real failure `setup-failed`** (#973) when only
  GitHub's Post cleanup steps were skipped.
- **`modify` now re-parses its own output** as a post-write safety gate (#979).
- **The semver gate ran 0 of 254 checks** (#968) — it compared rivet-core
  against an unrelated crates.io `rivet-core 0.1.0`. It now compares against the
  PR's base branch, with a version bump as the explicit escape.
- **Kani stopped adopting broken upstream releases** (#839) — the action is
  SHA-pinned and the tool pinned to 0.67.0; 0.68.0 ICEs on this crate graph.

### Known gaps
- REQ-346 (remove the unmaintained `serde_yaml`) moved out of this release to
  the next minor. Step 1
  shipped here — the `rivet-yaml` crate, a safe-Rust port of serde_yaml's value
  model — but rivet still reads and writes through serde_yaml. The five defects
  above were all found while measuring that migration; they are its
  preconditions.
- REQ-351 is `verified` with no verification evidence a scanner can see: it was
  measured operationally, by the alert not firing across four nightlies while
  the trigger condition recurred. `rivet release notes` reports this.


### Fixed
- **`rivet check verification-evidence` reported success on an empty scan**
  (#954) — extending the gate REQ-236 shipped in v0.23.0: `cmd_check_verification_evidence` returned
  `Ok(missing.is_empty())`, which is `true` when no artifact carries a
  `fields.steps[].run` naming a cargo-test filter. The text output had
  already been fixed to warn (#770), but the exit code and the JSON `ok`
  field kept saying pass. On the rivet corpus itself the step ran in the
  gated `traceability` job and again in the hosted floor, green twice per
  push, having verified nothing. The decision now lives in
  `check::verification_evidence::gate_reason`, mirroring REQ-357's
  `check sources --min` pattern, and is covered by unit tests.

### Added
- **`rivet check verification-evidence --min N`** (#954) — caller-opted
  floor on the number of named-test step(s) checked. Defaults to 0, which
  keeps the previous behaviour for projects that legitimately carry none.
  A project that expects named-test steps declares how many, and a corpus
  that drops below the floor — steps deleted, or steps that stopped parsing
  after a schema rename — fails instead of passing quietly, catching the
  drift class the command exists to find.

## [0.37.0] - 2026-09-09

v0.36.0 collected signals that lied about the code. This release collects
signals that lied about **themselves** — and three of them were defects in the
very checks shipped to fix the previous ones. `classify_stall` named a cause it
could not observe, in the code REQ-317 shipped one day earlier to stop exactly
that. Its replacement then did it again, twice, by two different routes. A
diagnostic is not exempt from the discipline it enforces.

One addition, and it is the one that makes this note itself checkable: rivet can
now state what a release contains, instead of the scope being retyped by hand.

### Closed issues

15 report(s) answered since `v0.36.0`.

- **#748** — dev schema has no verification-measure type — the only ones shipped drag in ASPICE's SWE.3 chain
- **#787** — coverage --tests: rivet-marker attribution binds to the wrong fn (preceding helper instead of the following #[test])
- **#788** — coverage: requirement-verification link rule reports 0% while --tests markers show 100% and statuses are verified
- **#807** — `check verification-evidence` is useless as a gate: blind to nested workspaces (false fail) + satisfied by an empty stub (false pass)
- **#854** — friction: a dead externals path: poisons all cross-repo resolution (no git: fallback), and validate then reports '0 broken cross-refs' beside dozens of unresolved-target errors
- **#862** — ci: the self-hosted fleet restarts mid-run, killing all in-flight jobs and reporting them as failures
- **#880** — add assigns an ID that ignores the repo's own prefix convention, and there is no --id
- **#885** — The same allowed-values constraint is a hard ERROR in 'rivet add' and a WARNING in 'rivet validate' — a repo's artifacts can sit in a state its own tool refuses to create, with CI green (60% of jess's AFDs do)
- **#887** — rivet add: no way to choose an artifact ID, and the derived one can be actively misleading
- **#892** — coverage --tests attributes every source marker to the PRECEDING function, so each traceability link names the wrong test
- **#895** — bridge-schema coverage rules are reported but their definitions are not discoverable — a failing rule cannot be acted on
- **#901** — rivet add cannot create an artifact with the ID that rivet next-id -p just named
- **#907** — release status can't be scoped to the local project — externals sharing a version label make it permanently NOT cuttable
- **#910** — rivet coverage --tests attributes each marker to the PRECEDING function, not the test it sits on
- **#912** — rivet stamp replaces the provenance block entirely: deletes model on 270 artifacts, session-id on 4, and rewrites timestamp on 575

_(4 auto-filed runner-liveness tracking issue(s) closed in this
window and are excluded — they are opened and closed by the probe itself,
not release content.)_

### Added
- **`rivet release notes <version>`** (REQ-327, #900) — generates the release
  note from the artifact store and the commit trailers, implementing Automotive
  SPICE PAM v4.1 information item 11-03, which SPL.2.BP6 requires accompany each
  release. Until now the scope was re-typed by hand into CHANGELOG prose and had
  drifted from the release-scope query twice, caught only by diffing the two
  manually. Sections: identification, functionalities provided, limitations in
  relation to the committed scope, result of verification measures, and the
  commits since a base ref whose trailers name an artifact in this release.
  The note **ends by naming the eight 11-03 elements rivet does not compute**,
  each with the evidence it would need — a note that silently omits a required
  element is worse than one declaring the gap. `#N` tokens are reported as
  **refs, never as closures**: under squash-merge a subject's `#N` is usually
  the pull request, and the two are indistinguishable from the text.

### Fixed
- **`rivet stamp` destroyed provenance** (REQ-337, #912) — `set_provenance`
  replaced the whole block, so every sub-field the caller did not pass was
  dropped. Measured on this repository with the documented hook invocation
  across 1026 artifacts: `model` **deleted on 270**, `session-id` on 4,
  `timestamp` rewritten on 575. The model field is the worse loss — the
  documented automatic invocation erased the field the documented manual one
  exists to set, and for a project shipping EU AI Act artifacts, which model
  generated an artifact *is* the provenance. Now merges; `timestamp` is
  create-only, matching its own definition as the time of creation.
- **Release readiness counted other projects** (REQ-338, #907) — a version
  label shared with a linked external project made a release permanently
  uncuttable, because the verdict depended on another project's schedule.
  Externals are now excluded from the verdict and reported separately.
  `release notes` had shipped with the same scoping and was listing another
  project's unverified work as *this* release's withheld scope.
- **The liveness probe reported an outage that was not happening** (REQ-342,
  #919) — a failed runner lookup was substituted with an empty pool, which the
  classifier read as every runner being down. The lookup needs the
  `administration` scope, not grantable to `GITHUB_TOKEN`, so it failed on every
  probe: **every self-hosted stall reported `pool-offline` whatever its cause**.
  A second route remained after the first fix — a non-empty error body survives
  an emptiness check — so the payload must now *be* a runner list.
- **A dependency wait was reported as a capacity stall** (REQ-325) — a job
  queued behind its `needs` returned `hosted-starved` while the fleet sat at
  `online=12 busy=1`. Now classified `dependency-blocked`, and the probe does
  not file an issue for it.
- **The mutation gate reported unkillable mutants** (REQ-324) — mutants inside
  `#[cfg(kani)]` code cannot be killed by construction, since `cargo test` never
  compiles those modules. Reporting them trains readers to dismiss the report,
  which is what makes the next real survivor cheap to ignore.
- **`coverage --tests` named the wrong test** (REQ-326, #892, #787) — each
  marker was attributed to the PRECEDING function, so every evidence line named
  a different test than the one that ran.
- **The same evidence read 0% and 100%** (REQ-329, #788) — coverage link rules
  cannot see source markers, so two views of one project disagreed by a hundred
  points with nothing telling a release gate it was reading the narrower one.
- **`next-id` stripped hyphens; `add --field` misfiled base fields** (REQ-330,
  #887) — a hyphenated prefix came back with its hyphens removed, so a project
  whose convention is a multi-segment prefix got an id series that did not match
  it. Separately, `--field release=…` wrote a first-class field into custom
  fields, leaving the artifact invisible to the very query the field exists for.
- **A dead externals path poisoned all cross-repo resolution** (REQ-331, #854) —
  one nonexistent `path:` stopped every external loading. Now falls back to the
  git cache when one is declared, and says so.
- **The `dev` schema could not record a real verification measure** (REQ-339,
  #748) — `verifies` accepted only `requirement`, and `test-name`,
  `test-location` and `steps` were undeclared, so migrating off a hand-rolled
  workaround would have relocated the undeclared-field warnings rather than
  removing them.

## [0.36.0] - 2026-09-05

Every member of this release is a signal that lied. Not a wrong answer — a
confident one, from a check that ran, reported, and measured less than its name
claimed. Six were reported by people using rivet; three the tooling found on
itself; one arrived from a fuzz run on a six-byte input.

### Added
- **`coverage.unmodelled-rules`** (REQ-320, #871) — a project may declare a
  preset rule it does not model, with a **required** reason. Adopting `aspice`
  for SWE.1/SWE.6 drags in SWE.2/3/4 rows a project may never intend to
  satisfy, and an unmodelled level rendered as an empty row forever,
  indistinguishable from one nobody got round to. The rule stays in the report,
  annotated — hiding it is the failure this replaces. A declaration fails the
  run when it goes **stale** (the rule acquires a population) or names a rule
  that does not exist, because an exemption that outlives its reason is the
  same defect as the 100% it replaced.
- **`rivet commits` reports trailer/status drift** (REQ-315) — an artifact a
  merged commit claims to implement, still sitting at `proposed`/`draft`. A
  trailer is a link, not a state transition, so release readiness reported
  shipped scope as unshipped; it happened five times in one cycle, caught only
  by manual audit. Advisory by default, error under `--strict`, and
  deliberately **not** auto-advancing: whether shipped code discharges every
  acceptance clause is a judgement (REQ-308). On rivet's own history it found 30.

### Fixed
- **`check verification-evidence` was satisfiable by the stub it exists to
  catch** (REQ-306 / REQ-295, #807) — it asserted only that a function of that
  *name* existed somewhere, so an empty `#[test] fn x() {}` passed, and so did a
  non-test helper sharing the name. The old extractor documented this
  over-approximation as "the SAFE direction… can only suppress a false error,
  never invent one". That is not the safe direction: a check that can only
  under-report is a check you cannot fail. Evidence now requires a test-family
  attribute **and** a non-empty body.
- **`schema validate` reported false errors and could not fail** (REQ-322,
  #876) — `required-backlink` was checked against forward link-type names, so
  two rules in the shipped `safety-case` preset were reported as unknown. Worse,
  the command printed `Result: 2 error(s)` and exited 0 regardless, so it could
  not gate anything — very likely why the false positives survived to ship.
- **The rowan YAML parser silently dropped every document after the first**
  (REQ-321) — found by the `yaml_footguns` fuzz target from a six-byte input. A
  source declaring two artifacts returned one with no diagnostic, while the
  serde path rejected the same input: two parsers disagreeing, which is the one
  thing rivet cannot afford. The CLI was unaffected. Fixed by making them agree,
  not by adding multi-document support.
- **`coverage --tests` skipped shell scripts entirely** (REQ-319, #870) — the
  identical `# rivet: verifies REQ-X` comment was read from Python and not from
  shell, because `detect_language` had no `sh` entry. Not every falsifiable
  check is a unit test, and a requirement whose only evidence is a CI shell gate
  could not reach `verified` by any honest route. Shell scripts and
  shebang-detected extensionless gates are now scanned.
- **27 of 28 integration tests resolved the rivet binary at run time**
  (REQ-314) — falling back to a hardcoded `target/debug/rivet` that ignores
  `CARGO_TARGET_DIR`. Under nextest with a custom target dir: 2315 tests run,
  391 failed. CI could never have caught it and, after the fix, still could not
  catch a regression — CI does not set `CARGO_TARGET_DIR`, so the wrong lookup
  resolved by luck. A source-scanning guard holds the invariant instead.
- **CI stalls and failures are classified rather than guessed** (REQ-317 /
  REQ-316) — the liveness probe's own diagnose hint told readers to run a
  **repo**-scope runner query that returns 0 on a healthy org-registered pool
  and can never say otherwise. It reported a duration alone, so hosted
  starvation and a dead pool produced identical alerts, and it counted queue age
  on runs that had already completed. A job killed by a fleet restart reports
  `failure` with no failed step, which renders identically to a broken test and
  had already produced one published misattribution. Both are now classifiers
  with fixtures, run in CI. A fifth failure mode is covered: label-partitioned
  saturation, where the pool reads a third idle while every job for the label in
  demand queues.

### Known residuals
- `alternate-backlinks` link types are not validated at all — a check that does
  not fire rather than one that fires wrongly.
- Full per-target command resolution for `verification-evidence` is not
  implemented; matching is tighter but still not command-reachability.
- The root cause of the self-hosted fleet restarts was found by the
  infrastructure maintainer (`needrestart` under `unattended-upgrades`) and the
  fix is deployed, but suppression of a real restart is not yet demonstrated —
  tracked as REQ-323, scoped to the next release.

## [0.35.0] - 2026-08-27

The friction round. Every issue a human reported this cycle is fixed here —
#832, #833, #835, #848, #852, #853, #854, #856 — alongside the three
customer-requested dashboard changes.

### Added
- **`rivet sync --locked`** (REQ-311, #853) — check out the exact commits
  recorded in `rivet.lock` instead of each external's `ref:` head. `rivet lock`
  wrote pins that `sync` never read, so a consumer's committed lock pinned for
  provenance while its federated CI validated against whatever the sibling
  repos' heads happened to be: a force-push, artifact rename or bad commit
  silently changed what CI saw, and a run could not be reproduced later.
  Mirroring cargo, `--locked` never updates the lock and **fails rather than
  floating** when it cannot honour it — a missing lockfile or an unpinned
  external are both hard errors. Each resolved commit is printed so a CI log
  records what was actually validated.
- **`rivet context --stdout` / `--brief`** (REQ-297, #811) — read project state
  without mutating the working tree.
- **Declared-blocked acceptance criteria** (REQ-313, #856) — an
  `acceptance-criteria` entry may be a mapping (`text` / `status` /
  `blocked-by`) as well as a bare string, so a criterion an author knows is not
  yet dischargeable has somewhere to live other than shouty caps inside the
  string. A criterion `blocked-by` the release its own artifact is scoped to is
  a **deadlock** and is now an error: the release cannot be cut until the
  artifact verifies, and the artifact cannot verify until that release ships.

### Fixed
- **Declared incompleteness scored as an oversight** (REQ-309, #848) — a safety
  goal carrying GSN's `undeveloped: true` counted identically to a goal someone
  forgot. The schema's own rule description already promised the exemption
  (*"unless marked undeveloped"*) while `undeveloped` appeared in no Rust file.
  A traceability rule may now name an exempting boolean field via
  `exempt-when-field`; an exempt source leaves the denominator and is reported
  as its own named count. A forgotten goal moves the figure 100% → 50%, where
  it is loud, instead of hiding among declared gaps.
- **`validate --explain` reported `from one of []`** (REQ-310, #852) for a rule
  that is satisfiable — which reads as "no type may source this link" and sent
  the reporter toward filing a schema gap that did not exist. The source set is
  now derived from the types that declare the ability to source the link, and a
  rule nothing can satisfy says so explicitly.
- **A dead `externals` path reported `0 broken cross-refs`** (REQ-312, #854).
  When external loading fails, cross-ref resolution never runs — and a zero read
  as "the cross-repo graph is clean" when it meant "the graph was never
  checked". On the reporting project that hid 12 genuine dangling refs behind 38
  phantom errors. The summary now says `cross-refs NOT CHECKED`.
- **Overlapping `sources` collided every id with itself** (REQ-302, #746) — 184
  phantom errors masked 6 real ones. Sources are deduped at load; diagnostic
  order is now total, so report diffing between baselines works.
- **`check verification-evidence` was blind to nested workspaces** (REQ-236,
  #807) — `--manifest-path` was parsed and then discarded. 14 false failures to
  green.
- **`/api/v1/artifacts` truncated silently** (REQ-303, #832) — the cap dropped
  17 of 1017 artifacts with nothing marking the payload partial.

### Changed
- **`--help` no longer carries internal bookkeeping** (REQ-298, #812) — REQ ids,
  issue numbers and doc paths are gone; longest line 97 columns, down from 405.
- **Dashboard and export raised to WCAG AA** (REQ-276) — accent `#3a86ff` →
  `#2059b8`. Six unit tests compute relative luminance over the palette, parsing
  the hex values out of the live CSS so the audit cannot drift from what ships.
- **The test-result trace renders as a fold/expand tree** (REQ-274) — a 40-hop
  ASPICE chain was a flat table; deep branches now collapse with counts. Native
  `<details>`, so it works in `rivet serve` and the static export alike.
- **Tag filtering is a real facet** (REQ-275) — a server-rendered checkbox list
  over the whole project with Select All / Unselect All and a filter box,
  driving the `tags` param. A `tag-match` parameter makes the combinator
  explicit (`all of` by default, so existing URLs are unchanged).

### Internal
- **CI gates that could not fail** (REQ-304 #833, REQ-305 #835) — the Test job's
  evidence step could produce no JUnit XML and still go green (a swallowed
  install, a fallback that dropped both XML and retries, and an upload that
  ignored a missing file). The Proptest job ran without nextest retries, so a
  documented port race reddened it repeatedly. Both fixed; doctests moved to a
  gating job, where they had never been.
- **Kani proofs did not compile** (REQ-309 follow-up, #865) — REQ-309 added two
  fields to `CoverageEntry` and missed the `#[cfg(kani)]` harness, which is
  invisible to `cargo build`, `cargo test` and `clippy --all-targets`. The Kani
  job was reporting a genuine `error[E0063]` that was repeatedly dismissed as
  infrastructure flake.
- **Per-PR mutation coverage for rivet-core** (REQ-299) — previously rivet-cli
  only.

### Known residuals
The nine `implemented` artifacts in this release each carry a named
undischarged clause, recorded in the artifact rather than rounded up to
`verified`: the `--fail-under` policy on REQ-309, the `git:` fallback and
`rivet lock` error message on REQ-312, and release-status categories on
REQ-313. Deferred to the next minor: REQ-295, 306, 314, 315, 316, 317.


## [0.34.0] - 2026-08-20

Evidence you can check. Five places where a gate ran, reported green, and
checked less than its name claimed — plus the silent-empty-load window where
`validate` printed PASS over zero artifacts read.

### Added
- **`rivet context --stdout` / `--brief`** (REQ-297, #811) — `rivet context`
  previously took no arguments and unconditionally wrote
  `.rivet/agent-context.md`, so a SessionStart hook that only wanted to *read*
  project state mutated the working tree. `.rivet/` is gitignored in this repo
  but not in consumers, making the side effect invisible here and visible
  everywhere else, with an accidental commit one `git add -A` away. `--stdout`
  prints the document and writes nothing; `--brief` drops the schema/link/rule
  reference (stable material better fetched via `rivet docs`) and keeps the
  state a hook actually wants — project, artifact counts, coverage gaps,
  verdict. Note that the **default path still writes the file** — that is
  deliberate and asserted by a test, but it does mean the reported side effect
  persists unless you pass `--stdout`, so hooks should use the new flag rather
  than relying on any change to the default.

### Changed
- **`--help` no longer carries internal bookkeeping** (REQ-298, #812) — help
  text is the surface a new user meets first, and rivet's carried REQ ids,
  GitHub issue numbers and in-repo doc paths that mean nothing outside this
  repository, with the `trace` entry reaching **405 characters** on one line.
  Provenance belongs in the artifacts, which is exactly what rivet makes
  queryable (`rivet get REQ-167`); duplicating it into help just made the help
  the second-best copy. Every top-level entry is now a single sentence: `rivet
  -h` has zero REQ ids, zero issue references, and no line over 100 columns
  (longest is 97, `trace` down from 405). Longer prose moved into per-command
  `--help` long help. *(The issue also asked to tighten the top-level list so
  the common path is legible; that was implemented as one-sentence-per-entry
  and the list is still 52 flat commands — the residual is tracked as
  REQ-307.)*

### Fixed
- **`check verification-evidence` was blind to nested workspaces** (REQ-236,
  #807) — a step of the shape
  `cargo test --manifest-path <nested>/Cargo.toml <filter>` reported
  "no test matching found" even though the test existed. `--manifest-path` was
  parsed only so its value would not be mistaken for the positional filter, and
  was then discarded. The flag already names precisely the directory that should
  be scanned; it is now threaded back through, widening the scan for that step
  only. One reporting project went from 14 false failures and exit 1 to green.
  *(This is Defect 1 of two in #807; the check is still name-existence rather
  than command-reachability, so an empty stub can still satisfy it — tracked as
  REQ-306.)*
- **Overlapping `sources` made every id collide with itself** (REQ-302, #746) —
  when two configured `sources[]` paths overlapped, every artifact loaded twice
  and `duplicate-artifact-id` fired against itself. On one project this produced
  **184 phantom errors that masked 6 genuine ones**, which is the failure mode
  that matters: a wall of false errors is functionally identical to no error
  reporting. Overlapping source paths are now deduped at load time. Separately,
  diagnostic output order was non-deterministic, so two runs over an unchanged
  tree produced different orderings and report diffing — how a compliance
  workflow detects drift between baselines — was useless. Diagnostics now carry
  a total order.

- **Silent empty load: config typos and empty sources scored green** (REQ-294, #808)
  — for a compliance tool, `validate` PASS and `coverage` `100.0%` over a
  zero-artifact load is the worst possible failure direction. Two independent
  triggers demonstrated it: (1) a `generic-yaml` artifact file with a near-miss
  root key (`requirements:` instead of `artifacts:`) silently classified as
  non-artifact YAML and dropped; (2) a mis-keyed `sources:` at the top level of
  `rivet.yaml` (or an explicitly empty `sources: []`) disabled every input, and
  the per-source diagnostic loop had nothing to iterate. Four new diagnostics
  close the gap — `artifact-root-key-near-miss` names the offending root key
  and suggests `artifacts:`; `empty-source` fires per source that yielded zero
  artifacts; `no-sources` fires when the config declares zero sources at all;
  `unknown-config-key` warns on any top-level `rivet.yaml` key not in the
  `ProjectConfig` schema. Three of the four are Warning by default and Error
  under `--strict`; **`no-sources` is an Error by default** — see the
  behaviour-change note below. `coverage` now renders `n/a` (never `100.0%`) for empty-scope
  rules and gains a `--strict-empty` flag that exits non-zero on an empty load;
  `--fail-under` also exits non-zero when the load was empty.

### Changed (potentially breaking for machine consumers)
- **`rivet validate` now EXITS NON-ZERO when `rivet.yaml` declares no sources**
  (previously exit 0 with a PASS). This is the one severity in the #808 set that
  is Error by default rather than `--strict`-only, and the asymmetry is
  deliberate. The other three new diagnostics each have a legitimate case — a
  freshly-scaffolded project whose source is not yet populated
  (`empty-source`), a downstream repo carrying its own top-level keys such as
  sigil's `schemas-path:` (`unknown-config-key`), and a heuristic that can
  misfire (`artifact-root-key-near-miss`). Zero configured sources has no
  legitimate case: `rivet init` always scaffolds `sources:`, so a fresh project
  validates with 0 warnings and cannot trip this. Leaving it a warning would
  have kept the exit code green on exactly the silent-empty-load the diagnostic
  exists to catch — pipelines gate on exit codes, and a `--strict`-only
  escalation is inert for any project (this one included) that runs plain
  `rivet validate`. If you have a project that intentionally configures no
  sources, add a `sources:` entry or run with the finding acknowledged; there is
  no scenario in which rivet can meaningfully validate zero inputs.
- **`rivet coverage --format json` gains an `empty_scope: bool` field** on every
  per-rule entry, every V-closure entry, and the `overall` block; when it is
  true, the corresponding `percentage` (and `accounted_percentage` on rule
  entries) emits `null` instead of `100.0`. Consumers that parsed `percentage`
  as a required number must handle `null` for empty scopes — but doing so is
  now the difference between a satisfied gate and an empty one.
- **`rivet coverage` text output renders empty-scope rules as `n/a%`** rather
  than `100.0%`, with a leading "No artifacts loaded — every rule scores n/a
  (0/0)" banner when the whole report is empty. A screen scraper matching
  the exact `100.0%` string will need to accept `n/a%` as a value.

### Internal
- **Release test-evidence bundles were empty since v0.31.0** (#293) — the
  `Build test evidence` job had been failing on every release since v0.31.0
  while `continue-on-error: true` kept it out of sight, so **v0.31.0, v0.32.0,
  v0.33.0 and v0.33.1 each shipped a compliance bundle containing no test
  evidence**. The job comment blamed a flaky WASI cross-compile; the actual
  failure was `mcp_integration` deriving the `rivet` binary path from
  `current_exe()` and landing in a build-script `OUT_DIR`. It was the only one
  of 28 integration tests not using `CARGO_BIN_EXE_rivet`. This is the first
  release expected to carry real test evidence again — verify the bundle rather
  than assuming it.

## [0.33.1] - 2026-08-19

Patch release for one P0 data-loss bug in the artifact write path. Reported
externally against v0.32.0 and reproduced on `main`.

### Fixed

- **`rivet modify --set-field` silently corrupted multi-line values, or made the
  file unparseable** (REQ-293, #806) — the custom-`fields:` write path replaced
  the target key with a **single-line assignment**, orphaning every continuation
  line that belonged to it: a block scalar body (`|`, `>`, `|-`), a nested block
  mapping, or a block list. Both failure modes **exit 0** after printing
  `modified <ID>`:

  1. **Silent corruption** — the orphaned body folds into the new value as a
     YAML multi-line plain scalar. Setting `rationale=short` over a two-line
     block produced `'short first body line second body line'`. The file still
     parses, so nothing goes red.
  2. **Unparseable file** — if a body line contains `: ` (i.e. ordinary prose),
     the parse hard-fails. rivet drops a file it cannot parse, so **every
     artifact in that file vanishes** — the same downstream shape as #573/#687.

  A 10-shape matrix run against the built binary found **6 corrupting shapes**;
  all 6 are clean after the fix, with the single-line and base-field cases
  (`--set-description`, `--set-status`) unaffected in both directions.

  Root cause was two sibling paths upholding one invariant unevenly.
  `YamlEditor::set_field` replaces a key's **full on-disk extent** via
  `field_block_end` + `splice` — that is what #613/#618/#625 fixed, and its
  comment says so. The custom-fields loop 700 lines below never received the
  same treatment and **had no multi-line-value test at all**, which is how three
  rounds of hardening missed it. The fix mirrors the sibling, using `sub_indent`
  as the indent basis since custom fields sit one level deeper under `fields:`.

  Eight regression tests were added, each asserting **exact equality** of the
  resulting value rather than merely that the output parses — mode 1 produces a
  valid file and still loses data, so a parse-only assertion would go green on
  the bug. Run against the reverted fix, 7 fail and the 2 controls stay green.

  This is the **fourth** data-loss bug in the same hand-rolled line-oriented
  writer (#573 flow maps, #618/#625 block lists, REQ-287 tag quoting, now #806).
  The systemic response — a mutation-safety property harness over the whole
  write surface — is tracked in #809 for the next minor release.

## [0.33.0] - 2026-08-18

Gate potency — *a gate that cannot fail is not a gate*. Four required CI checks
ran, reported green, and could not go red. Ported from spar's gate audit
(spar#381/#383/#384/#388) and each reproduced here with direct evidence.

### Fixed
- **Mutation gate could never fail** (REQ-288, #768) — the rivet-cli *hard* gate
  read `mutants-out/missed.txt`, a path cargo-mutants has never written (it
  writes `<output>/mutants.out/`), so `MISSED` stayed `0` and the gate passed
  regardless of survivors. Evidence: an uploaded artifact's real `missed.txt`
  lists 5 survivors while the job printed `Surviving mutants: 0`. Two further
  rivet-only defects compounded it: the gate ran `-- --lib` against a crate with
  **no lib target** (`cargo test -p rivet-cli --lib` errors), so no test ever
  exercised any mutant and all 29 integration test files were excluded; and the
  artifact-upload globs never matched, so no rivet-cli mutants report had ever
  been produced. Now reads the real path, **fails loudly when the report is
  absent** (a missing report must never read as a clean one), drops `--lib`, and
  scopes the per-PR run with `--in-diff` so a correct gate fits the time budget.
- **Format gate was blind to a whole workspace** (REQ-289, #769) —
  `cargo fmt --all` covers *this* workspace, not the repo. rivet has two
  (`/` and `fuzz/`); the root check passed while `fuzz/` carried real drift in 5
  tracked files. The gate now derives the workspace list so a new nested
  workspace cannot silently escape it.
- **Changed-areas filter was under-scoped and failed open** (REQ-291, #771) — a
  `rust=false` verdict skips Clippy/Test/MSRV/Semver/Miri/Proptest, and on GitHub
  a *skipped* required context is indistinguishable from a passed one. Embedded
  schemas (`include_str!`) and composite actions did not match the filter, and an
  errored `git diff` yielded the permissive verdict. Now derives the real build
  inputs and fails **closed**.
- **Externals fell off the end of `/artifacts`** (#778) — external artifacts were
  appended after every local one and then paginated, so once a project's local
  count exceeded the page window they became unreachable while `total` still
  counted them, and every visible row read `origin: local`. Growth-triggered: no
  commit broke it. Externals are now emitted before locals. A failed external
  load also no longer degrades silently to "no externals".

- **`rivet check verification-evidence` is now wired into CI + reports an empty
  scan honestly** (REQ-290, #770) — the anti-rot check for stale
  `cargo test <filter>` names (REQ-236, hardened again in REQ-280 for nextest
  filtersets) BUILT the tool that catches spar#388's failure shape, but no
  workflow ran it, so the protection was opt-in-by-memory. Two fixes: (1) the
  Traceability job (both self-hosted and the hosted fallback) now runs `rivet
  check verification-evidence`, reusing the release binary the neighboring
  `validate` step already built; (2) an empty scan (`0 named-test step(s)`)
  previously rendered as `✓ … all reference an existing test` — a checkmark
  over nothing checked, the same weak-green shape the check exists to kill —
  and now renders as an explicit `⚠ … no named-test step(s) found to check —
  nothing was verified` with `empty_scan: true` in JSON output so a machine
  can tell the vacuous case from a genuine pass.

  **Known limitations — stated plainly, because this release is about gates that
  prove less than they appear.** (a) An empty scan still **exits 0**, so CI
  scores it a pass; what changed is the rendering and the JSON, not the verdict.
  On rivet's own repo the check currently examines **0 steps**, so this gate
  protects downstream projects, not this one. (b) Post-release, two further
  defects were reported and confirmed (#807): the check is blind to tests in
  nested independent workspaces because a step's `--manifest-path` value is
  parsed and then discarded rather than widening the scan root (false failures),
  and it verifies only that a *name* exists somewhere scanned — so an empty stub
  `#[test] fn the_name() {}` satisfies it (false pass). Both are tracked in
  #807 for the next release, and must be fixed in that order.

### Security

- **`h2` 0.4.13 → 0.4.16** (RUSTSEC-2026-0258, *unbounded empty DATA frames*).
  The advisory was published 2026-08-17, after this release branch was cut, and
  turned the Security Audit gate red during the pre-tag check. `h2` reaches
  rivet through `axum` → `hyper`, so it is in the live request path of `rivet
  serve` — not a dev-only dependency. Lockfile-only change: the `h2` entry moves
  and nothing else does, `cargo build --locked` is clean, and `cargo audit` with
  CI's ignore set exits 0.

## [0.32.0] - 2026-08-05

Weak-green hardening + mutation reliability + security. This release began as a
deliberate audit of rivet's own "green that proves less than it appears."

### Fixed
- **P0 data loss: `rivet modify --add-tag`/`--remove-tag` could drop the whole
  file** (REQ-287) — the tag flow list was re-emitted without quoting individual
  tags (unlike the hardened `set-field`/`add` paths). A tag carrying a YAML flow
  indicator — e.g. a legitimately-quoted `"release: v1.0"` read back from the
  store — was re-emitted bare, turning the flow list into a map so the WHOLE file
  failed to parse and **every artifact in it silently vanished**, while `modify`
  exited 0 reporting success. A benign, unrelated `--add-tag` was enough to
  trigger it. Each tag is now quoted via `yaml_quote_inline_scalar`; a regression
  test guards it. (Found by a mutation-path stress audit that otherwise cleared
  `set-field`/`link`/`unlink`/`sql UPDATE`/`add` as faithful.)
- **Embedded docs no longer contradict the binary** (REQ-284) — a docs
  countercheck found 8 truth-drifts that `rivet docs check` (token hygiene only)
  passed clean: the `json-output` doc claimed a `{command, data:{…}}` envelope no
  command emits (payload keys are top-level); three diagnostics docs used
  `modify --field` (the flag is `--set-field`); `known-type` used a non-existent
  `modify --type`; `broken-link` used a wrong `add` signature; `unknown-link-type`
  pointed at a non-existent `rivet docs links` topic (it is `rivet schema links`);
  and a coverage jq recipe used a stale `.entries[]` key (`.rules[]`).

### Security
- **wasmtime + wasmtime-wasi 45 → 47** — clears **RUSTSEC-2026-0222** (stores can
  mix up type indices between engines) in the host wasm seam. `rkyv`'s
  RUSTSEC-2026-0235 is a justified `cargo-audit` ignore: it is an optional feature
  of `rust_decimal` that rivet does not enable (never compiled into any binary).

## [0.31.0] - 2026-08-05

### Added
- **`rivet validate --strict` — compliance-gate mode** (REQ-283) — `validate`
  PASS proves link integrity and required-field presence, but by default says
  nothing about field *values* or *names*: a value outside a schema
  `allowed-values` enum is only a Warning, and an undeclared field name only Info,
  so the gate exits 0 over both (the `status` field's enum was uniquely an Error —
  an asymmetry). `--strict` promotes `allowed-values` and `unknown-field`
  diagnostics to errors so CI can enforce field-value/name correctness. Opt-in by
  design — a project may carry pre-existing violations, so the default stays
  lenient (same rationale as `--strict-orphans`). A persistent `rivet.yaml`
  `validate.strict` switch is a planned follow-on. Reported downstream.
- **`ordeal-certificate` evidence artifact type** (REQ-277, #693 Part 2,
  ordeal#67) — new embedded schema `schemas/ordeal-certificate.yaml` describing an
  ordeal-cert/v1 bundle (ordeal v0.17.0, `cert-bundle` feature): `produced-by` /
  `checked-by` tool blocks, `attests-kind`/`attests-claim`/`attests-standards`,
  `cnf-sha256`/`proof-sha256` content addressing, and a structured `recheck`
  block (`command`, `expect-exit`). A typed `attests-transform` link-field
  (inverse `transform-attested-by`) enforces allowed targets via the existing
  `link-target-type` check. Coverage semantics: a RE-CHECKED certificate
  (`verification-result: pass`) is a verification link whose `verifies`
  backlinks count toward `requirement-verification`; a never-re-checked
  certificate that claims `verifies` is a validation error
  (`V-ordeal-cert-recheck-gates-verifies`). The honest SAT boundary
  (self-checked model, warning as a `verifies` source) and the v1 inline-only
  reader boundary (`cnf-ref`/`proof-ref` → legible Unsupported-class error
  mirroring ordeal's `BundleError::Unsupported`) are baked into the schema.
  Docs: `rivet docs schema/ordeal-certificate`.

### Fixed
- **`rivet check verification-evidence` no longer false-errors on nextest
  filtersets** (REQ-280) — a verification step whose `run` selects tests via a
  `cargo nextest run -E`/`--filter-expr` filterset (e.g. `test(/message::/)` or a
  set expression) was reported as a *missing test*. The parser did not treat
  `-E`/`--filter-expr` as value-taking, so it grabbed the filterset expression —
  literal shell quotes included — as if it were a plain positional substring
  filter, then substring-matched it against bare `fn` names (which can never
  contain a `test(/re/)` string or a `mod::path` segment) → a false negative that
  wrongly blocked a `verified` requirement. Reported downstream against v0.30.0.
  The parser now uses a quote-aware tokenizer and consumes the filterset value, so
  it can never surface as a bogus filter; a filterset step is reported as
  **skipped (not verified)** — a skipped safety check must never read as a passed
  one — rather than errored. Actually evaluating filtersets is tracked as REQ-281.

## [0.30.0] - 2026-07-23

CI resilience + compliance-export robustness.

### Added
- **Per-PR WASM-seam CI gate** (REQ-268) — the composition core is exposed as a
  Wasm component (`compose-witness/` + the host `wasm` feature via wasmtime), but
  per-PR CI only ever built the default features; a break in the host-side wasm
  seam was invisible until `release.yml` ran on a tag. Adds a `wasm-seam` job
  (gated by a paths-filter on `compose-witness/`, `wasm_runtime.rs`,
  `feature_model.rs`, `*.wit`, the wasm build script, and `assets/wasm/`) that runs
  `cargo build -p rivet-cli --features wasm` on every PR touching the seam.
- **Self-hosted runner disk cleanup** (REQ-271, #567) — a reusable
  `.github/actions/free-space` composite action prunes docker/bazel/cargo caches
  and `/tmp`, reporting before/after free space, so long-lived self-hosted runners
  stop failing compile-heavy jobs on a full disk. (Currently wired into the
  `wasm-seam` job; broadening to all compile-heavy jobs is queued for v0.31.)
- **Hosted traceability fallback** (REQ-272, #509) — a `push`-only
  `traceability-hosted-fallback` job on `ubuntu-latest` runs `rivet validate`, so a
  self-hosted-pool outage can no longer silently zero out main's traceability
  enforcement. Skipped on PRs (self-hosted carries the per-PR gate). Complements the
  runner-liveness alert workflow shipped earlier.

### Fixed
- **AADL diagrams no longer stuck on "Loading…" forever in static export**
  (REQ-273, #468) — the static compliance report embedded an AADL placeholder that
  only `rivet serve` could fill client-side (spar-WASM + `/source-raw` + `/wasm`
  endpoints a static bundle lacks), so the report looked broken. Static export now
  emits an honest fallback — a "rendered interactively in `rivet serve`" note plus
  the AADL source in a `<details>` block — and the fix lands at the render source,
  so the prior post-hoc text replacements become harmless no-ops. Real inline SVG
  still activates automatically once a non-stub spar-wasm component is embedded
  (cross-repo, spar#259), with no further code change.

## [0.29.0] - 2026-07-21

### Added
- **Dev-native `verification` type** (REQ-270, #721) — the `dev` schema declared
  the `requirement-verification` rule but shipped no type that could
  source a `verifies` link to a `requirement`, so `type: requirement` could never
  mechanically reach `verified` on any dev-only project. Adds a `verification`
  type with a required `verifies → [requirement]` link-field, so a lightweight
  project closes the right side of its own V without adopting ASPICE. Bumps
  `dev@0.2.0 → 0.3.0`.
- **`export --variant <NAME>`** (REQ-265d) — a variant-scoped compliance export.
  The variant's per-variant field overlay is baked into each artifact's top-level
  fields before export, across all formats (reqif, generic-yaml, gherkin, zola,
  and the html/single-page audit bundle) — no hand-translation of IDs into an
  s-expr `--filter`. Mirrors `list --variant` / `query --variant`.
- **`variant manifest` disk-verifies source globs** (REQ-265c) — every binding
  `source:` glob's base directory is checked against disk; a missing base warns
  loudly (stderr + JSON `source_warnings`), and `--strict` escalates it to a
  nonzero exit.

### Fixed (variant hardening, continued)
- **Shared child no longer mis-reported as a cycle** (REQ-269) — a feature
  reachable through two parents (a diamond / DAG) was rejected as a cycle;
  `validate_tree` now tracks the current DFS path (recursion stack) instead of a
  global visited set, so a diamond loads while a genuine back-edge cycle is still
  rejected. Surfaced by REQ-266's coverage.
- **`serve` variant scope no longer leaks externals** (REQ-265b) — external
  artifacts (which have no binding to the project's feature model) are excluded
  from `/artifacts` under an active variant instead of appearing unscoped.
- **External source links are honest** (REQ-265a) — `resolve_source_file` returns
  no link for an out-of-project path rather than emitting a dead link the
  `/source` guard rejects.

### Testing
- **Constraint-solver property tests** (REQ-266) — the proptest strategies now
  generate cross-tree constraints, fuzzing the solver's highest-risk paths
  (`implies` propagation, `excludes`, REQ-257's fail-loud gate) with an
  independent oracle that a green `solve()` never silently passes a violated
  constraint. Previously zero constraint coverage.

## [0.28.0] - 2026-07-16

### Fixed (variant hardening P1 — DD-076: broken config must fail loud, not present as absent)
- **`serve` variant discovery surfaces parse errors** (REQ-260) — a malformed,
  cyclic, or attribute-invalid feature model (or binding) used to be `.ok()`-
  swallowed into `model: None`, so `resolve()` reported "no feature model
  configured for this project" — actively misleading, since the model exists but
  is broken. The dashboard now renders a red "Feature model failed to load" banner
  with the parse diagnostic instead of presenting a broken config as an absent one.
- **Unknown feature-attribute keys reach `validate`** (REQ-261) —
  `FeatureModel.attribute_warnings` (a misspelled `attributes:` key that bypasses
  type/range checking) was populated but no CLI/MCP caller read it. `rivet validate
  --model --binding` now emits these on stderr, and `--strict-variants` escalates
  them to a nonzero exit — bad input no longer produces a green load.
- **`serve` accepts the wrapped variant shape** (REQ-262) — variant discovery
  parsed only the flat `VariantConfig` shape, so an init-scaffolded `variant:`-
  wrapped file (the shape `rivet variant init` writes, #514) was silently invisible
  in the dashboard. Discovery now uses `VariantConfig::from_yaml_str` + `load`, so
  wrapped variants and composed feature-model-binding files are both honored.

### Added
- **CI variant + binding gate** (REQ-263) — the Traceability job now runs
  `rivet variant check` over every `artifacts/variants/*.yaml` and
  `rivet validate --model --binding --strict-variants` on the project's bindings,
  failing the PR on a nonsensical variant or a binding that maps a feature to a
  nonexistent artifact ID. No broken variant can ship again (the repo's own
  `full-desktop.yaml` was committed broken precisely because nothing ran it).

## [0.27.0] - 2026-07-15

### Added
- **LSP enum-value + base-key completion** (REQ-256, #546) — the language server
  completes a field's allowed values from the schema (e.g. `status:` →
  draft/proposed/…/accepted, sourced from `schema.base_fields`, never hardcoded)
  and the base artifact keys (id/type/title/status/tags/links/fields) at the
  artifact top level.

### Fixed (variant hardening — a 4-persona review, DD-076: fail-loud over silent-pass)
- **Constraints fail loud** (REQ-257) — a feature-model constraint using a
  predicate the solver can't evaluate (e.g. `(> asil-numeric 2)`) previously
  *silently passed*; `solve()` now emits `SolveError::UnevaluatableConstraint`
  instead of a vacuous success.
- **Binding + constraint linkage is validated** (REQ-258, REQ-259) —
  `rivet validate --model --binding` now errors on a binding that maps a feature
  to a **nonexistent artifact ID**, and a constraint referencing a **feature name
  not in the model** now errors instead of being vacuously satisfied. Also fixes
  the committed-broken `artifacts/variants/full-desktop.yaml` (it selected
  features absent from the model) and widens the model's `scope` group so a
  composite CLI+dashboard variant is expressible.
- **`modify --set-field` colon-space corruption** (#687) — values are now quoted
  so a `key: value`-style field value no longer corrupts the YAML on write.

### Docs
- **Canonical feature-model attributes documentation** (REQ-264, #546) —
  disambiguates the "attribute" overload (top-level `attribute-schema:` type
  declarations vs per-feature `attributes:` values), documents that there is no
  `documentation` field, and relabels the design/comparison docs shipped-vs-proposed.

## [0.26.0] - 2026-07-11

### Added
- **Richer serve dashboard filtering** (REQ-253, #674) — the `/artifacts` view now
  accepts a `tags=` filter (comma-separated; matches artifacts carrying all listed
  tags) and a full **s-expression `filter=`** predicate — the same language as
  `rivet list --filter` and the JSON API, e.g. `(has-tag "safety")`,
  `(= status "approved")`, `(and (= type "requirement") (has-tag "stpa"))`. A
  filter input is added to the toolbar; the filter composes with the active
  variant scope and survives the type/status/sort/pagination controls. An
  unparseable filter narrows to nothing with an inline error rather than passing
  silently.
- **`rivet release check --variant`** (REQ-254, DD-075, #673) — checks a release
  against a variant's scope in one view: partitions release-tagged artifacts into
  in-scope (release ∩ variant), out-of-scope (tagged but excluded by the variant),
  and variant-only, then reports cuttability scoped to the intersection. Exits
  non-zero when not cuttable, or under `--strict` when any artifact is out-of-scope.
  The release-readiness predicate is now shared with `rivet release status` so the
  two cannot drift.

### Fixed
- **Compliance-report tarball size guard** (#671) — the release compliance action
  now fails if the produced tarball exceeds a hard MB cap (default 50 MB), so a
  producer regression can't ship an ~800 MB "compliance report" again.
- **cargo-mutants memory guard** (#590) — both mutation-testing jobs cap per-process
  address space at 48 GiB (`ulimit -v`) so a memory-runaway mutant aborts ENOMEM
  process-local instead of tripping the system-wide OOM-killer on shared runners.

## [0.25.0] - 2026-07-10

### Added
- **Schema-aware LSP completion** (REQ-246, DD-071, #546) — the language server
  now offers context-sensitive completions for artifact `type`, link `type`, and
  field keys, driven by the active schema. First slice; enum-value and snippet
  completion are follow-ons.
- **Backend-unavailable banner on the dashboard** (REQ-245, #621) — when the
  `rivet serve` backend is down, the browser view surfaces a clear banner instead
  of silently serving stale or broken content.
- **Per-result tracking links** (REQ-248, DD-072, #548) — test results can carry
  links to the PRs / remote issues that produced them, and the dashboard renders
  a Tracking column. Only `http`/`https` URLs become live links (XSS guard).
- **Schema version pin drift warning** (REQ-249, DD-073, #431) — a project can
  declare expected schema versions in `rivet.yaml :: project.schema-pins`;
  `rivet validate` warns on stderr when a resolved embedded-schema version drifts
  from its pin, catching silent-upgrade changes to validation semantics.

### Changed
- **crates.io publishing investigated; decision + blocker recorded** (REQ-250,
  REQ-252, DD-074, #557). Publishing is blocked on two walls — the natural crate
  names are squatted upstream (resolved by a deferred `rivet-sdlc-*` rename,
  DD-074) and the dependency closure includes git-only crates (`pulseengine/spar`
  + a `rowan` fork) that crates.io rejects transitively (REQ-252). No packaging
  code lands until those clear; rivet remains npm-distributed for now.

### Fixed
- **Security: crossbeam-epoch 0.9.18 → 0.9.20** (RUSTSEC-2026-0204).
- **Security: quick-xml 0.37 → 0.41** (RUSTSEC-2026-0194, RUSTSEC-2026-0195).
- **Serializer field-drop guard** (#634) — `mutate::render_artifact_yaml` is a
  hand-rolled allowlist emitter; a compile-time exhaustiveness guard now fails
  the build if an `Artifact` field is added without wiring it into the emitter,
  so new fields can no longer be silently dropped on write.
- **Cross-repo UnknownPrefix scoping** (#649) — `rivet validate` no longer flags
  externally-owned link prefixes; the check is scoped to consumer-owned links.
- **Embedded aspice schema is self-consistent** (#652). The
  `swe1-has-verification` coverage rule lists `unit-verification` and
  `sw-integration-verification` as `verifies` satisfiers for `sw-req`, but
  those types' `verifies` link-fields only allowed
  `sw-detail-design` / `sw-arch-component` targets — the satisfiers were
  unreachable and `rivet validate` warned against its own embedded schema
  (facets 1 & 2 of #648; facet 3 was fixed in #650). `sw-req` is now an
  allowed `verifies` target for both types, so the coverage rule is
  reachable and an `implemented` sw-req with a real unit / integration
  verification linked no longer carries a permanent, unfixable
  lifecycle-coverage gap. Regression test in
  `rivet-core/tests/schema_validation_rules.rs` asserts the embedded
  common+aspice schema surfaces zero `coverage-rule-consistency`
  diagnostics.

## [0.24.0] - 2026-07-02

### Added
- **Graphical req → test-result trace on the dashboard** (REQ-238, #547) — the
  artifact detail view renders a "Test Result Trace" panel: it walks forward to
  the verifications/tests that trace back to the artifact, rolls their recorded
  results into a verdict badge (passing / failing / no test evidence), and lists
  each reached node with its hop distance, link type, and latest result. The
  dashboard counterpart of `rivet trace-results` (which shipped in 0.23.0).
- **Per-artifact lifecycle-gap badge in the serve overview** (REQ-244, #622) —
  the artifacts overview flags what each artifact is still missing to complete
  its downstream trace (⚠ N gap(s)), matching the per-artifact validation view.
  The artifacts API exposes the same per-artifact `missing` field for bulk
  queries.

### Changed / Fixed
- **Artifact-view source link opens the built-in `/source` viewer at the
  artifact's definition line** (REQ-243, #623) — previously a dead `href="#"`
  that did nothing in a plain browser and only worked via the VSIX editor shim.
  The dashboard now deep-links into the source viewer (scrolling to the line)
  while keeping the `data-source-*` attributes so the VSIX webview still opens
  the file in the editor.
- **`rivet check bidirectional` no longer demands non-authorable inverses**
  (#648). When a schema declares `link-types.X.inverse: Y` but does *not*
  declare `Y` as its own `link-types:` entry, authoring a `Y` link would
  make `rivet validate` FAIL with `unknown-link-type`. The oracle now
  treats such forward links as bidirectionally-implicit — the schema is
  unidirectionally declared and demanding a materialized inverse would
  make the oracle unsatisfiable in tandem with `validate`. Fixes the
  aspice-schema case (`satisfies`, `verifies`, `derives-from`) where one
  oracle's green was another's red. Adds `Schema::is_authorable_link_type`.

## [0.23.0] - 2026-07-01

Theme: **Traceability evidence** — make the requirement → verification → test
chain mechanically drift-proof, and make the validator's own signals
trustworthy and consistent. Six requirements, each shipped with a regression
test proven to fail without the fix. Planned, executed, and gated entirely with
rivet's own `release:` tooling.

### Added
- **`rivet check verification-evidence`** (REQ-236, #556) — a named-test-exists
  oracle. A verification step commonly ties a requirement to a test via
  `fields.steps[].run: "cargo test -p X some_test"`, but `cargo test typo`
  exits 0 with "0 passed", silently keeping the requirement `verified`. This
  asserts every named cargo-test filter matches a real test in the scanned Rust
  sources; a missing test fails the check.
- **`rivet trace-results <id>`** (REQ-238, #547) — the forward req → test-result
  trace: from a requirement, walk backlinks (through the ASPICE V) to the tests
  that cover it and their latest pass/fail, with a roll-up verdict. Text or
  JSON; exits non-zero on a failing covering test. The graphical dashboard view
  built on this JSON is scoped to v0.24.
- **`release:` readiness is configurable** (REQ-240, #612) — `rivet.yaml`'s
  `release.ready-when: [<status>…]` extends the release-ready status set, and
  `release.require: coverage` derives readiness from validate V-closure so a
  V-model/ASPICE project (which verifies via links, not a status flip) can green
  `rivet release status`. Purely additive; defaults unchanged.

### Changed / Fixed
- **`rivet validate` and `rivet validate --direct` now produce identical
  output** (REQ-241, #620). The substantive divergence (self-satisfying links
  counted as coverage) was the v0.22.2 fix; the last residual difference (an
  `--explain` hint naming a different example artifact by iteration order) is now
  deterministic.
- **The default marker scan reaches member crates in a cargo workspace**
  (REQ-242, #603) — a workspace whose root also has its own `tests/` (rivet
  itself) previously hid member-crate `verifies` markers from `rivet verify` /
  `coverage --tests`. Shared workspace-aware defaults; the two never disagree.
- **The validator and the commit-trailer parser agree on artifact-id shape**
  (REQ-239, #577) — a digit-bearing prefix like `MAD1-101` is now a valid commit
  ref (was rejected, forcing a rename loop), and `rivet validate` warns early
  (`commit-ref-shape`) when an id can't be used as a trailer reference.
- **A lifecycle-completeness gap for a sw-req now names the ASPICE chain**
  (REQ-237, #350) — instead of a bare `missing: unit-verification, …`, it points
  at the required intermediate (add a `sw-detail-design` that this artifact
  traces to, verified by a `unit-verification`), so authoring a direct link
  isn't the first, rejected, guess.

### Deferred
- **REQ-238's graphical dashboard trace view** → v0.24 (needs the serve/frontend
  work + the Playwright E2E gate). The trace *mechanism* above ships now.

## [0.22.2] - 2026-06-30

Theme: **Dogfooding hardening** — a focused patch from an internal bug-hunt of
rivet's own write/validate paths, plus a security-advisory bump. One P0
data-loss fix, three correctness fixes (each with a regression test proven to
fail without the fix), and a wasmtime security update.

### Fixed
- **`rivet modify --add-tag` / `--remove-tag` no longer corrupts a block-style
  `tags:` list (data loss).** The new tag set renders as a flow list
  (`tags: [a, b, c]`) and replaces the existing `tags:` field; the field-replace
  path used a scalar-only extent helper that recognised only `|`/`>` block
  scalars, so a block-style list —
  ```yaml
  tags:
    - core
    - safety
  ```
  had only its `tags:` key line rewritten, orphaning the `- item` children under
  the new value. The file then failed to parse and **every** artifact in it
  silently vanished from the loaded store (`rivet list` → 0 artifacts), though
  `modify` reported success. The replace path now uses the same `field_block_end`
  extent helper as the insert path (consuming block scalars, nested mappings, and
  block lists); the scalar-only helper was deleted so it cannot be reintroduced.
  Same class as #573 / #613. Found by dogfooding (#625). (REQ-034)
- **`rivet validate` no longer counts a self-satisfying link (`REQ-X → REQ-X`)
  as closing a traceability rule (false PASS).** An author could pass
  `validate --direct` (and the MCP `rivet_validate` tool, which shares the same
  library path) by linking an artifact to itself, with zero real upstream trace.
  `rivet coverage` already excluded self-links, so the two could give opposite
  verdicts on the same project. `validate` now applies the same guards
  (`l.target != id`, `bl.source != id`). (#627, REQ-004)
- **`rivet release status` no longer reports an empty release scope as
  cuttable.** A scope with zero artifacts (a version nobody has assigned work to,
  or — most commonly — a mistyped version) was vacuously cuttable: exit 0,
  `"cuttable": true`. A `rivet release status vX.Y.Z || fail` CI gate therefore
  greened on "ship a release containing nothing". An empty scope is now not
  cuttable (exit non-zero). (#628, REQ-007)
- **`rivet add` routes new artifacts deterministically when a type spans more
  than one source file.** Routing used `store.iter()` (HashMap order, seeded
  per-process), so the destination file flipped run-to-run on identical input.
  It now iterates in id-sorted order — the lowest-id artifact of the type decides
  the file, every call. (#629, REQ-007)

### Security
- **Bumped `wasmtime` / `wasmtime-wasi` 44.0.3 → 45.0.3 for RUSTSEC-2026-0188**
  (WASI hard links and renames bypass `wasmtime-wasi`'s `FilePerms` on the
  destination path). rivet's only wasmtime user is the compose-witness component
  runner (`rivet-core/src/wasm_runtime.rs`, `wasm` feature). The bump is
  source-compatible — the WASI host code compiles unchanged and all
  `wasm_runtime` tests pass. (#632, REQ-086)

## [0.22.1] - 2026-06-27

### Fixed
- **`rivet modify --set-release` no longer corrupts an artifact with a folded
  (`>`) or literal (`|`) `description:` scalar (data loss).** A follow-up to the
  v0.21.1 fix: the insert-position logic consumed a field's block extent but
  **broke on the first blank line** — and a block scalar can contain internal
  blank lines (a folded `description:` with a blank between paragraphs is very
  common). So `--set-release` spliced the new `release:` key *inside* the scalar,
  truncating the description and producing an invalid/misattributed value
  (silent — `modify` reported success). The inserter now peeks past blank runs:
  a blank belongs to the scalar only when a deeper-indented line follows.
  Reported on real v0.22.0 use (#613). (REQ-004)

## [0.22.0] - 2026-06-27

Theme: **Release planning, complete** — turn the v0.21 `release:` field into a
full, dogfooded workflow. v0.22 is the first rivet release planned, executed,
and gated entirely with rivet's own tooling: the plan lives in `release:`-tagged
artifacts, and `rivet release status` is the authority that called it cuttable.

### Added
- **`rivet list --release <ver>`** (REQ-232, #516) — the release-planning view;
  keep only artifacts scoped to a release. Sugar for `(= release "<ver>")`,
  composes with `--type`/`--status`/`--filter`.
- **`rivet release status <ver>`** (REQ-233, #516) — readiness burn-down:
  per-status counts of the artifacts in a release, the not-yet-`verified` set
  that blocks the cut, and a cuttable verdict. **Exits non-zero while not
  cuttable**, so CI can gate a release on it. `--format json` too.
- **`rivet release move <id> <ver>`** (REQ-234, #516) — re-target an artifact to
  a release as a logged scope decision; reports the old → new transition,
  idempotent, via the safe modify write-path.
- **`rivet shard <file>`** (REQ-235, #490 / DD-070) — split a single-file
  artifact source into one `<ID>.yaml` per artifact so existing projects adopt
  the conflict-free per-id layout (the data-migration half of #490). Reversible
  and lossless: writes the per-id files, verifies they hold the same id set,
  backs up the original, reloads the whole project to confirm nothing was lost,
  and only then removes the backup — restoring + refusing on any mismatch.

## [0.21.1] - 2026-06-26

### Fixed
- **`rivet modify --set-release` (and any new-base-field insert) no longer
  corrupts artifacts with a trailing block mapping (data loss).** `--set-release`
  — shipped in v0.21.0 — spliced the new `release:` key *between* a trailing
  `provenance:` block and its children, producing invalid YAML so the artifact
  (and its file-mates) vanished on reload. Since every AI-stamped artifact has a
  `provenance:` block, this hit most artifacts the command touched. The inserter
  now skips a field's full extent, including nested block-mapping children, and
  places the new field after the whole block. Found by dogfooding the v0.21.0
  release field. (REQ-004)

## [0.21.0] - 2026-06-26

Theme: **Authoring & release ergonomics** — fix the dogfooding friction that
bites while planning and editing artifacts, and make release-planning a
first-class, queryable dimension rather than a tag convention.

### Added
- **First-class `release:` field on artifacts (REQ-010, #516).** Optional
  top-level scope (e.g. `release: v0.21.0`) on every artifact — the
  release-planning axis the status lifecycle always implied. An unassigned
  artifact is backlog; readiness is the query "which artifacts in
  `release: vX.Y` are not yet `verified`". Threaded through every load/save and
  query path (generic-yaml + the rowan-yaml loader, `render_artifact_yaml`,
  importers) so the value round-trips with no data loss. Set it with
  `rivet modify <ID> --set-release vX.Y`; filter with
  `rivet list --filter '(= release "vX.Y")'` (also emitted in
  `list --format json`). Slice 1 of #516; a `--release` list filter and a
  release-readiness burn-down query follow.

### Fixed
- **`modify --set-field` no longer corrupts flow-style `fields:` maps
  (REQ-004, #573).** Setting a custom field on an artifact whose `fields:` was
  written inline (`fields: { a: 1 }`) used to append a block child under the
  flow mapping, producing invalid YAML — the file then failed to parse and
  **every artifact in it silently vanished** (data loss). The flow map is now
  normalized to block style via the real YAML parser before the insert.
- **`rivet verify` from a cargo workspace root (#574).** Confirmed the default
  marker scan finds `// rivet: verifies <ID>` markers in workspace member
  crates (the project-root fallback shipped in v0.18.0); added a regression
  test so the behaviour cannot silently regress. (REQ-226)
- **CI hygiene (#293):** `import_alias_works_for_reqif` is now cfg-gated to
  match the `import` alias (which only exists with the `wasm` feature off), so
  the nightly `--all-features` test-evidence job stops failing on it.

## [0.20.0] - 2026-06-25

Theme: **SQL over the artifact store** — query *and* change artifacts in the
query language LLMs know best, with no MCP server required.

### Added

- **REQ-229 / #580 — `rivet sql "<query>"`.** Read-only SQL over the artifact
  graph, projected as virtual tables (`artifacts`, `links`, `fields`,
  `provenance`). Works as a plain CLI command — **no server, no MCP** (for
  environments that forbid adding MCP servers). Expresses JOINs/aggregations the
  s-expression filter can't, e.g. the V-closure set is one query:
  `SELECT id FROM artifacts WHERE status='implemented' AND id NOT IN
  (SELECT target FROM links WHERE link_type='verifies')`. Output: `table` /
  `json` / `csv`.
- **REQ-230 / #582 — `rivet sql` writes (`UPDATE`).** `UPDATE artifacts SET
  {status|title|description} WHERE …` routes through the same validated path as
  `rivet modify`: every change is validated *before* any file is written
  (all-or-nothing), and applied via the indentation-safe YAML editor so sibling
  fields are preserved. Writes to `fields`/`links`, `INSERT`, and `DELETE` are
  refused with a clear message.
- **#583 — serve `POST /api/v1/sql`.** The same executor over HTTP, so a running
  `rivet serve` is queryable by any agent that can POST JSON. **Read-only by
  design** (a network endpoint must not accept arbitrary mutations) and rejects
  cross-origin requests (403) to close the permissive-CORS exfiltration vector.

### Changed

- **REQ-231 / #586 — SQL engine: rusqlite → gluesql-core (pure Rust).** The
  facade no longer compiles the bundled SQLite C amalgamation on every build —
  removing the per-CI-job weight that was compounding self-hosted runner
  contention. Behavior is identical (engine swapped behind the unchanged
  `sql::query`/`plan_write` API); `rusqlite` + `libsqlite3-sys` are gone from the
  dependency tree. (Design: DD-068 / DD-069.)

### Docs

- **#584 — documentation synced to the implementation.** Fixed a broken README
  quick-start command, understated export-format lists, a stale MCP tool count
  and install URL; documented `rivet sql`, `rivet verify`, the combined
  `rivet coverage` V-closure metric, the `cited-source` base field, and
  `rivet init --vendor-schemas`.

## [0.19.0] - 2026-06-24

Theme: **measure the V** — a combined closure metric plus build/parse fixes.

### Added

- **REQ-228 / #571 — combined V-closure metric in `rivet coverage`.** For every
  source type governed by more than one traceability rule, `rivet coverage` now
  reports the *intersection* — the share of artifacts satisfying **every**
  applicable rule (e.g. requirements that are BOTH satisfied AND verified). This
  is strictly stronger than the per-rule numbers, which hide the gap when
  different artifacts miss different rules: on this repo requirements are 12.8%
  V-closed vs 25.1% satisfied. `--format json` gains a `closure` array
  (`closed`/`total`/`open_ids`/`percentage`/`rule_names`). External-boundary
  (supplier-delegated) artifacts count as closed, matching the 3-state
  `accounted` convention.

### Fixed

- **REQ-227 / #543 — `rivet-core --features wasm` test build compiles.** The
  host `model::Link` gained an `external` field (prefix:ID externals); an
  "add it everywhere" pass had leaked it into the WIT-generated `types::Link`
  constructors, which carry only `link-type` + `target`, breaking
  `cargo test -p rivet-core --features wasm` (E0560). The host→WIT conversion
  now omits the host-only field; the `.wit` is unchanged.
- **#572 / #570 — YAML plain multi-line scalars parse as sequence items.** The
  rowan-yaml CST no longer mis-folds a plain multi-line scalar that continues
  onto an indented next line.

## [0.18.0] - 2026-06-23

Theme: **close the right side of the V** — make requirement→test→evidence a
first-class, drift-checked, status-advancing trace, and remove the schema
friction that blocked declaring verification artifacts.

### Added

- **REQ-226 / #559 — `rivet verify <ID>`.** Advances an `implemented` artifact
  to `verified` iff it has verifying evidence — an incoming `verifies` link OR a
  `// rivet: verifies <ID>` source marker (scanned from `src/` + `tests/`, or
  `--scan <path>`). Refuses with an actionable message when there's no evidence;
  no-ops if already `verified`; rejects non-`implemented` states. The write
  reuses the schema-validated `modify --set-status` path. Nothing previously
  advanced status from test evidence (`import-results` is a separate run-log),
  so a requirement stayed `implemented` no matter how many passing tests
  verified it.
- **REQ-222 / #555 — `requirement-verification` traceability rule.** A `dev`
  schema rule (`required-backlink: verifies`, severity warning) surfaces
  requirements with no incoming verification in the coverage report, closing the
  right side of the V in the rule set. (`dev` 0.1.0 → 0.2.0.)
- **REQ-225 / #556 — `cited-source` usable on any artifact type.** The
  sha256-stamped, drift-checked `cited-source` field is now a `common`
  base-field, so verification artifacts (`sw`/`unit`/`sys-verification`) can
  carry a tamper-evident citation without being flagged `unknown-field` — the
  requirement→test→evidence chain is exactly where it's wanted. The drift
  checker discovers it by name, so it runs on those types too. (`common`
  0.2.0 → 0.3.0.)

### Fixed

- **REQ-224 / #550 — per-type `status` enum overrides the global lifecycle.** A
  type that declares its own `status` field with allowed-values is now validated
  against that enum instead of the base lifecycle, so domain status sets (e.g.
  `ai-found-defect`'s `open`/`triaged`/`resolved`) validate correctly.
  (`common` 0.1.0 → 0.2.0.)
- **REQ-223 / #552 — `rivet add` synthesizes a default file for a new artifact
  type** instead of forcing `--file`. A first-of-its-type artifact lands in
  `<src_dir>/<type>s.yaml` with an `artifacts:` header.
- **REQ-221 / #530 — bundled bridge schemas load by name.** A consumer can list
  a bundled `*.bridge` schema by name in `schemas:` and the loader falls back to
  the embedded bridge after the embedded base schema.

### CI

- **#560 — VSIX Marketplace publish is non-blocking.** The release workflow no
  longer lets a Marketplace publish failure (expired PAT) mark the whole Release
  run as `failure` and skip the npm publish that gates on it.

## [0.17.0] - 2026-06-19

### Security

- **RUSTSEC-2026-0182 / #542 — bump wasmtime 43 → 44.0.3.** A new advisory flags
  a WASIp1 `fd_renumber` resource leak in `wasmtime-wasi`, fixed in 44.0.3. The
  Security Audit gate had gone red repo-wide; rivet's only wasmtime consumer is
  the compose-witness component runner (`wasm_runtime.rs`), which compiles
  unchanged against the new API. `cargo audit` is clean afterward.

### Added

- **#540 / #541 — `rivet check docs` oracle.** Enumerates every candidate path
  the doc scanner considered and tags each `loaded` / `skipped (<reason>)` /
  `excluded (<glob>)`. `--format json` emits the canonical
  `{oracle, entries, total, by_status}` envelope; `--strict` exits non-zero when
  any candidate is skipped (allowlist exclusions do not trip strict).
- **REQ-202 / #456 — minimal `--no-default-features` build.** `rivet-cli` gates
  the serve + MCP + LSP stack behind cargo features (all kept in `default`, so
  the published binary is byte-for-byte unchanged). `cargo build -p rivet-cli
  --no-default-features` yields the validate/list/add/commit-check core with
  none of axum/rmcp/lsp-server compiled in; `--format html` export, `snapshot`,
  and `embed` (which share the dashboard renderer) are serve-gated and refuse
  with a clear message in the minimal build.
- **REQ-220 / #431 — `rivet init --vendor-schemas`.** Writes the resolved
  built-in schemas (plus auto-discovered bridges) on-disk into `schemas/`, so a
  project pins its validation against rivet upgrades (the loader prefers on-disk
  over the embedded copy). Never overwrites an existing schema file.
- **#509 — runner-liveness alert.** A GitHub-hosted scheduled workflow
  (`runner-liveness.yml`) probes the self-hosted runner pool and queued-run age
  every 15 minutes and raises a durable `runner-down` tracking issue when the
  pool stalls, instead of every gate queueing forever with no signal.

### Fixed

- **REQ-218 / #479 — `next-id` honors IDs claimed in git history.** Allocation
  scanned only the working tree, so a reverted commit or an in-flight branch
  could reissue an ID already claimed elsewhere (the reverted-but-burned-ID
  trap). `next-id`
  and `add` now also consider IDs claimed in commit trailers / subject tags
  across all refs; overridable with `RIVET_NEXTID_NO_GIT=1`.
- **REQ-219 / #500 — JSON error envelope on a parse failure.** A misplaced
  top-level `--project`/`--schemas` (they are deliberately not clap `global`)
  left stdout empty under `--format json`, giving consumers a cryptic "EOF while
  parsing". Such invocations now emit a one-line `{error, hint}` envelope on
  stdout; non-JSON parse errors keep the stderr-only behavior.
- **#532 / #539 — variant loader skips feature-model binding files.**
  `load_variant_configs_from_dir` no longer trips over `variant:`-wrapped
  binding files.
- **#522 / #525 — restore `accepted` to the canonical status enum.**

### Changed

- **#533 — npm/npx is now a first-class install path** in the README, with the
  stale committed `npm/` + `platform-packages/` versions synced; RELEASING.md
  documents which version locations are authoritative vs workflow-managed.
- **#523 / #526 — mutation-testing CI moved off `lean-mem` to `rust-cpu`.**

## [0.16.1] - 2026-06-14

### Fixed

- **REQ-217 / #514 — `variant check` accepts the form `variant init` writes.**
  `rivet variant init` scaffolds a `variant:`-wrapped bindings file (and prints
  the `variant check --variant <that file>` command to run), but `check` parsed
  `--variant` strictly as the flat `{name, selects}` form and rejected it with
  `missing field 'name'`. `VariantConfig::from_yaml_str` now accepts both forms
  across every `--variant` path, so the init→check happy path works.
- **REQ-216 / #518 — mutating commands refuse on a parse-broken source.** A
  source file dropped from the graph by a YAML parse error (merge conflict,
  manual edit, or an unquoted-colon title pre-REQ-198) is invisible to the
  loader, so `next-id` allocated IDs against the *partial* store — colliding
  with the unparsed file's artifacts (the report saw five artifacts share one
  id) — and `add` exited 0 on the error. `rivet next-id` and `rivet add` now
  hard-fail (non-zero) with an actionable message when any source failed to
  parse; read-only commands still warn-and-continue.

## [0.16.0] - 2026-06-09

### Added

- **REQ-213 / #510 — `rivet schema presets`.** Lists every built-in schema
  preset you can declare in `rivet.yaml`'s `schemas:` (name, version,
  artifact-type count, description), so the enableable standard set —
  DO-178C / ISO 26262 / IEC 61508 / EN 50128 and the rest — is discoverable
  instead of undocumented. Needs no project; works in a bare directory.
- **REQ-211 / #506, #511 — `rivet list --format json --full`.** Emits each
  artifact's `description`, `tags`, and `fields` in bulk, so a machine-readable
  query for a custom field value (e.g. `release`/`baseline`) no longer needs one
  `rivet get` per artifact or a raw YAML parse.
- **REQ-212 / REQ-051, #436 — CI traceability gate.** A `traceability` job in
  `ci.yml` runs `rivet validate` (fail on errors) + `rivet commits` (orphan /
  broken-trailer gate on PRs): the traceability tool now gates its own PRs. The
  in-CI mechanism of REQ-051 (marking it a *required* check remains an operator
  step, #436).
- **Release planning via the `baseline` field (#512).** Documented in AGENTS.md
  that `baseline` is rivet's release field (`vX.Y.Z-track` while in progress →
  `vX.Y.Z` when shipped); readiness is the query
  `rivet list --filter '(= baseline "vX.Y.Z-track")'`. v0.16.0 is the first
  release scoped this way.

- **REQ-162 / #352, #355 — canonical status lifecycle is now enforced.** The
  shared `schemas/common.yaml` `status` base-field declares
  `[draft, proposed, approved, implemented, verified, released, deprecated, rejected]`,
  so a typo'd / off-vocabulary status now fails `rivet validate` with a
  `status-allowed-values` ERROR + remediation instead of passing silently, and
  the set is discoverable. Absent status is unaffected. The rivet repo's own 7
  drifting artifacts (`accepted`/`active`/`partial`) were migrated to fit.
  **Downstream note:** projects sharing `common.yaml` must use a status in this
  set or extend it. (#355 Finding 2 — the `approved`-hardcoded ASPICE promotion
  gates — is a separate follow-up needing a `status-at-least` predicate.)


- **REQ-161 / #408 — `rivet validate --structural`.** Gates only on
  structural-integrity diagnostics (broken links, duplicate ids, parse errors,
  bad link targets, cardinality, schema-rule inconsistencies), hiding
  coverage/lint findings (missing/extra/typo'd fields, orphans, prose-mention,
  near-duplicates). This gives bulk-edit and status-promotion workflows a
  meaningful "did I break the graph?" check independent of coverage noise —
  what spar/sigil hand-rolled as a `0 broken cross-refs` gate. Backed by a new
  `Diagnostic::is_structural()` classification (explicit allowlist; a unit test
  enumerates every built-in rule). The rivet repo `validate --structural`
  PASSes with 0 shown.

### Fixed

- **REQ-168 / #428 — `rivet bundle --incoming`.** `bundle` built the closure
  from *outgoing* links only, so bundling a requirement (a graph sink —
  everything links *to* it, it links *out* to nothing) returned just the bare
  artifact, dropping the realizing DDs/features/tests you actually want for LLM
  context. `--incoming` now also follows backlinks (sorted, so the bundle is
  reproducible — #415). `bundle()` stays outgoing-only for API/MCP stability.

- **REQ-167 / #426 — `rivet trace <id>`.** Added the discoverable namesake
  verb for the per-artifact traceability view (rules satisfied/missing, incoming
  + outgoing links, diagnostics) — previously reachable only via the
  non-obvious `rivet validate --explain <id>` (which stays as an alias). Also
  made that view **deterministic**: incoming links and the rule-satisfier
  representative were HashMap-ordered (varied per run); both now sort by
  (source, link-type), so `trace`/`--explain` output is reproducible audit
  evidence (#415).

- **REQ-166 / #402 — `rivet matrix` infers direction + link from the from/to
  pair.** `--direction` is now optional; omit it and the command probes the
  graph for the direction and link type that actually connect `--from` to
  `--to`, so `rivet matrix --from design-decision --to requirement` renders the
  real `satisfies` matrix instead of the old empty `backward` default. Explicit
  `--direction forward`/`backward` is byte-identical to before — inference only
  affects the omitted path. (CLI command only; the `{{matrix:from:to}}` embed is
  a separate follow-up.) Test `matrix_infers_direction_when_omitted`.

- **REQ-165 / #355 Finding 2 — ASPICE verification gates accept forward target
  status.** The three `V-*-verification-needs-approved-*` status gates hardcoded
  `(forall-linked "verifies" (= status "approved"))`, so an approved/released
  verifier mis-fired when the req/design it verifies had moved *past* approved
  (implemented / verified / released) — promoting `approved → implemented`
  wrongly re-raised "needs an approved design". Each consequent now accepts
  approved-or-beyond `(or approved implemented verified released)`; a target
  still below approved (draft/proposed) correctly still fires. Schema-only;
  regression test `aspice_status_gate_accepts_forward_target_status`.

- **REQ-163 / #420 — compliance CI now forwards the version-switcher + back-link
  inputs.** The published report for 0.15.0 lost the version selector and "back"
  nav that 0.1.0 has. `rivet export` still supports them (`--homepage`,
  `--versions`, `--version-label`), but the CI didn't pass them: the reusable
  `compliance.yml` sent `version:` (ignored — the action input is `report-label`)
  and never exposed `other-versions`, and `release.yml` passed no homepage.
  `compliance.yml` now maps `version → report-label` + adds an `other-versions`
  passthrough, and `release.yml` labels with the tag and sets a default homepage.
  (The cross-version switcher needs the full version list, which only the
  pulseengine.eu site pipeline knows — root-cause fix tracked on #420.)

- **REQ-160 / #415 — deterministic `list` / export / migrate output.**
  `query::execute` (behind `rivet list`, the MCP query tool, and `{{query:…}}`
  embeds) now returns results sorted by id — `rivet list`'s default path
  previously didn't sort, so order was nondeterministic. `rivet export`
  (ReqIF/Zola) and `rivet schema migrate` likewise sort before emitting, so
  exports and generated migrations are byte-reproducible across runs. Built on
  REQ-159's `iter_sorted()`.

### Added

- **REQ-159 / #415 — `Store::iter_sorted()` for deterministic iteration.**
  `Store::iter()` is `HashMap`-ordered (nondeterministic per process), which is
  how the REQ-158 `rivet add` note picked a different artifact in CI than
  locally and made the proptest job flaky. `iter()` now documents that its
  order is unspecified and points at the new `iter_sorted()` (ascending by id)
  for callers that produce stable output or select a representative. Migrating
  existing call sites and an ordered-map backing are tracked as follow-ups on
  #415.

- **REQ-158 / #397 — near-duplicate-intent detection.** `rivet add` rejects a
  duplicate *id* but nothing flagged a duplicate *intent* — two artifacts that
  say the same thing under different ids — so a backlog accreted near-dups.
  A new shared `rivet_core::similarity` signal (Jaccard overlap of significant,
  stopword-stripped title tokens, bounded `[0,1]`, threshold 0.6 — calibrated
  so the rivet repo's own 158 *requirements* produce zero pairs) now backs two
  surfaces: `rivet validate` emits a non-blocking `near-duplicate-intent`
  **INFO** diagnostic for each same-type pair at/above threshold (on both the
  salsa and `--direct` paths), and `rivet add` prints a non-blocking
  `note: intent is N% similar to <ID> …` before adding. Across *all* types the
  rivet repo surfaces 10 such pairs — all genuine near-duplicates (e.g. two
  `feature`s both titled "Property-based tests (proptest)"; two
  `system-constraint`s stating identical-results-to-full-validation) — INFO, so
  `validate` still PASSes. Per-rule suppression in `rivet.yaml` is a noted
  follow-up (no diagnostic-suppression config exists yet; INFO keeps it
  non-disruptive meanwhile).

### Fixed

- **REQ-157 / #406 — `rivet validate` no longer prints the per-file `skipping
  <file>` parse-error WARN twice.** It loaded each source once for validation
  and again for the REQ-075 duplicate-id re-scan, and both loads emitted the
  per-file WARN. The re-scan now uses a new quiet loader
  (`load_artifacts_with_report_quiet`), so the WARN fires once while the hard
  `artifact-parse-error` ERROR diagnostic and `Result: FAIL` are unchanged. The
  public `load_artifacts` signature is untouched; other commands' per-file WARN
  is preserved. Regression test
  `validate_emits_single_skip_warn_for_malformed_source`.

### Changed

- **REQ-156 / #410 — schema-level consistency checks now route through a single
  `Schema::consistency_diagnostics()` chokepoint.** Both the salsa (default
  `rivet validate`) and `--direct` paths call exactly one method instead of
  hand-registering each check at three call sites, so a future schema-level
  check can't land on some surfaces but not others — closing the salsa/direct
  divergence class REQ-146 just fixed for status-gate rules. Pure refactor:
  diagnostic output is unchanged (`validate` and `validate --direct` produce
  identical results on the rivet repo). Unit test asserts the chokepoint
  surfaces both conditional-rule and coverage-rule consistency diagnostics.

### Fixed

- **REQ-148 / #350 — new `coverage-rule-consistency` schema check flags a
  `required-backlink` rule that advertises an unsatisfiable satisfier.** When a
  coverage rule lists a `from-type` in `from-types` that the schema's own
  link-target rules can never let form the backlink (aspice
  `swe1-has-verification` lists `unit-verification`, whose `verifies`
  link-field targets only `sw-detail-design`, not `sw-req`), authors hit a
  confusing wall: the rule says "add a `verifies` from a unit-verification" but
  authoring that link is rejected by `link-target-type`. `validate` now emits a
  schema-level warning naming the rule, the unreachable from-type, what its
  link-field actually targets, and the fix (widen the target-types or drop the
  from-type). Runs on both the salsa and `--direct` paths (no divergence, cf.
  REQ-146); conservative (only flags a *declared* link-field that demonstrably
  excludes the target). Unit tests `coverage_rule_flags_unsatisfiable_from_type`
  / `coverage_rule_silent_when_all_from_types_linkable`. Whether the aspice
  `from-types` themselves are right is a separate compliance call (#350/#355).
- **REQ-155 / #353 — `prose-mention-without-typed-link` no longer fires an
  unactionable warning (or pressures a false trace).** When an artifact's
  prose names an id-shaped token that resolves to an artifact its own type
  cannot link to under the schema, `validate` used to advise "add a link in
  `links:`" — impossible when no such link type exists, and dangerous when
  the token is a coincidental id collision (following the advice fabricates a
  wrong trace; reported on the `sigil` project). The diagnostic is now
  suppressed when the schema permits no link type connecting the mentioning
  type to the mentioned type. Link types with empty `source-types`/
  `target-types` ("any → any") are unaffected, so only fully-constrained
  schemas change behaviour. Unit test
  `prose_mention_suppressed_when_no_schema_valid_link_type`.
- **REQ-154 / #353 — `rivet list` and `rivet stats` now loudly flag artifact
  sources dropped by a parse error.** A single stray top-level key (e.g.
  `unknown field 'loss-coverage', expected 'artifacts'`) drops a whole file —
  including its valid `artifacts:` list — from the graph. `rivet validate`
  already surfaced this as a hard `artifact-parse-error` ERROR, but `list`/
  `stats` returned a silently-smaller graph whose only signal was a `WARN`
  preamble line an agent could pipe away. They now print a consolidated
  "N artifact source(s) skipped due to parse errors" block to stderr naming
  each dropped file and pointing at `rivet validate`. Clean projects emit
  nothing new. Regression test (`list_reports_parse_error_skipped_sources`).
- **REQ-153 / #403 — `rivet impact --since` no longer massively over-reports.**
  The baseline was reconstructed with a bespoke per-file parser inconsistent
  with the live loader, so `impact --since` flagged hundreds of unchanged
  artifacts as added/changed (503 changed + 354 added on the rivet repo when
  only ~7 REQs actually changed). The baseline now materialises the git ref's
  tree (`git archive`) and loads it through the same `load_project_full` /
  `load_artifacts` path the live store uses, so only genuine changes surface
  (3 changed + 7 added on that same diff). The bespoke parse helpers were
  removed. Regression test on a 2-commit fixture.

- **REQ-152 — `rivet matrix` no longer silently renders an all-empty matrix as
  "no traceability".** The matrix defaults (`--direction backward`, auto-detected
  link) produced an all-`(none)` result for a forward relationship like
  `design-decision --satisfies--> requirement` — a dangerous false-negative for
  a traceability tool. When the matrix is all-empty (sources exist, zero links),
  it now emits an actionable stderr hint, naming the opposite `--direction` when
  that would surface links (e.g. "0 via 'satisfies' (backward), but 67 do with
  `--direction forward`") or pointing at `rivet schema show <from>` / `--link`
  otherwise. Matrices with links are unchanged. (Inferring direction from the
  link's source/target so the default just works is a tracked follow-up.)

## [0.15.0] - 2026-06-02

Self-contained & sub-directory-safe exports, agent-ergonomic CLI, and
validation-parity fixes. **Headline:** the Zola/HTML export no longer emits
absolute `/<prefix>/artifacts/…` links that 404 on a sub-directory deploy
(REQ-115/116/118) — the fix that missed the v0.14.0 cutoff. Plus query-driven
bulk `modify --where`, `list --rank-by-backlinks`, a global `--quiet`,
`validate --explain`/`--min-severity`, a salsa status-gate soundness fix, and
external `prefix:ID` resolution for hyphenated project slugs.

### Added

- **REQ-151 / #353 — global `-q`/`--quiet` flag.** Suppresses the WARN-level
  log preamble (e.g. "could not load externals: …") that otherwise prefixes a
  command's output, emitting only ERROR-level logs. A command's own stdout and
  hard-error reporting are untouched, so it pairs with `--format json` for
  clean machine-consumable output. Complements `-v/--verbose` (mutually
  exclusive). Closes the `--quiet` half of #353's agent-ergonomics asks.

- **REQ-128 — `rivet list --rank-by-backlinks`.** Orders the listing by
  inbound-link count (descending) — the most depended-upon artifacts first,
  i.e. the highest-impact-if-changed nodes — and surfaces the count (an
  inbound-count column in text, an `inbound_links` field in JSON). The
  complement of `--orphans`: where `--orphans` finds asserted-but-unanchored
  claims, this finds the load-bearing hubs. Built on `LinkGraph::backlinks_to`;
  exact integer counts, deterministic (ties break by id). Completes REQ-128.

- **REQ-138 / #378 — Zola export build smoke check (`scripts/zola-export-smoke.sh`).**
  Exports the corpus into a scaffolded Zola site whose `base_url` is a
  sub-directory deploy, runs a real `zola build`, and fails on a build error
  OR on any built-HTML artifact/document link that drops the deploy sub-path.
  This is the end-to-end gate the string-asserting unit tests can't give —
  "export succeeded" now provably implies "the site builds and its links
  resolve under a sub-directory." It catches the REQ-115/REQ-116/REQ-118 link
  class. Skips cleanly when `zola` isn't installed (so it can gate on
  availability). Verified: passes on the current corpus; the leak detector
  fires on the pre-fix absolute-link pattern.

- **REQ-145 / #386 — test-results import honors a `rivet_tc_id` testcase
  property.** A JUnit `<testcase>` may now declare its artifact id explicitly
  with `<property name="rivet_tc_id" value="…"/>`; that value becomes the
  imported result's artifact id, overriding every classname/name heuristic and
  the marker fallback. Previously the id was derived from `classname` + `name`,
  which rarely matched a real artifact, so the result linked to nothing. The
  parser now reads `<property>` children of a testcase (suite-level and
  unrelated properties are ignored); absent the property, behaviour is
  unchanged. Tests cover property-present, property-overrides-classname-id, and
  property-absent.

- **REQ-141 / #353 — `rivet modify --where '<s-expr>'`: query-driven bulk
  modify.** Select every artifact matching the same s-expression filter
  `rivet query` uses and apply any `--set-*` change in a single in-process
  pass — load once, validate all targets up front (all-or-nothing), write each
  affected file once. Because it never re-spawns a subprocess per ID, it can't
  race the way a shell loop of per-ID `rivet modify` calls can (the friction
  reported in #353). `--where` is mutually exclusive with a positional `<ID>`;
  `--dry-run` previews the match set without writing; an empty match set is a
  loud no-op (`no artifacts match the --where filter`). E.g. `rivet modify
  --where '(= status "draft")' --set-status implemented`. Integration tests.

- **REQ-128 / #358 — `rivet list --orphans`.** Lists only artifacts with no
  inbound and no outbound links — disconnected from the traceability graph,
  i.e. an asserted-but-unanchored claim (a requirement no test verifies, a
  decision no hazard drives). Combine with `--type`. Built on the existing
  `LinkGraph::orphans`; works in text and `--format json`. (The
  inbound-link-count ranking report remains a follow-up.)

- **REQ-125 / #349 / #350 / #358 — `rivet validate --explain <ID>`.** Explains
  one artifact: which traceability rules target its type and whether each is
  satisfied (and via which incoming/outgoing link, or what's missing — e.g.
  "needs an incoming 'satisfies' from one of [design-decision, feature]"), its
  links both directions, and its own diagnostics with remediation. Answers the
  "why is <ID> reported (un)covered?" question three agents independently
  asked for.

- **REQ-135 / #354 — `rivet modify`/`add` reject a status outside the enum.**
  Building on the retained `base-fields`, `validate_add` and `validate_modify`
  now reject a `status` value outside the `status` base-field's declared
  `allowed-values` *at mutation time* (so a typo never reaches a file), with
  the allowed set named. Inert when no enum is declared.

- **REQ-135 — status enum can now be enforced (the mechanism).** The merged
  `Schema` dropped `base-fields` entirely, so `status` (a base field) could
  never be enum-validated — the root cause behind a 4-issue cluster
  (#352/#354/#355/#353). `Schema::merge` now retains `base_fields`, and
  `validate` checks `artifact.status` against the `status` base-field's
  `allowed-values` when declared (rule `status-allowed-values`, with REQ-124
  remediation: "set to one of […]" / "widen the schema"). Non-breaking: with
  no `allowed-values` declared (today's `common.yaml`) the check is inert.
  Declaring the canonical lifecycle set activates enforcement.

- **Issue #357 — `validate --min-severity` filters display noise.** `rivet
  validate` printed every diagnostic; on a clean repo that is ~160 advisory
  warnings for 0 errors, burying the actionable ones. `rivet validate
  --min-severity error` (or `warning`/`info`) now shows only diagnostics at
  or above the floor, with a one-line note of how many were suppressed.
  Counts and exit code are unchanged (display-only).

- **Issues #359 / #360 — `rivet modify --set-description` + clearer usage.**
  `description` is a top-level base field, but the CLI exposed no
  `--set-description` flag — so updating a description forced
  `--set-field description=...`, which `mutate` then *rejected* with a hint
  pointing at a `--set-description` flag that did not exist. The flag is now
  wired (the core `ModifyParams.set_description` + `yaml_edit` already
  supported it). `rivet modify --help` now shows `--set-*` examples and a
  note that positionals (`modify <ID> status approved`) are not valid.

- **Issue #358 — incoming links are visible from `get` and `list`.** The
  single most common traceability question — "what verifies / satisfies X?"
  — lives on the backlink side, but `rivet get <ID>` only showed outbound
  `links` and `rivet list --format json` collapsed links to an integer
  count. Now `rivet get` emits an `incoming_links` array (`{type, source,
  inverse}`) in JSON and an `Incoming:` section in text, and `list
  --format json` emits the real link objects (matching `get`) instead of a
  count. Built on the existing `LinkGraph::backlinks_to`. (REQ-128.)

### Fixed

- **REQ-147 / #350 — coverage diagnostics now say HOW to satisfy a missing
  backlink.** A `required-backlink` coverage miss used to print only the rule
  description ("… should be verified …"), leaving the author to
  reverse-engineer which link type and source types satisfy it. The diagnostic
  now appends "— needs an incoming `<link>` link from one of [<types>]", and
  the `Lifecycle coverage gaps` summary points at `rivet validate --explain
  <ID>` for the full per-rule breakdown (incoming link + source types +
  alternates). Schema-agnostic; no rule semantics changed.

- **REQ-146 / #355 — default `rivet validate` now evaluates status-gate
  validation-rules (parity with `--direct` / `gaps-json`).** The incremental
  salsa path (`db::validate_all`) ran structural (phases 1-7) and conditional
  (phase 8) rules but silently skipped the status-gate `validation-rules`
  (phase 9 — the V-model promotion gates). So the default `rivet validate`
  PASSED a project that `rivet check gaps-json` and `rivet validate --direct`
  FAILED on a gate violation — a soundness gap in the default surface. Both
  salsa entry points now evaluate `validation_rules` against the same
  store/schema/graph; all validation surfaces agree. Regression test.

- **REQ-144 — source view no longer links an id that is a substring of a
  longer id.** The source viewer matched artifact ids into code/doc lines with
  `str::contains`, so a short id was linked when it appeared only as a
  substring of a longer, fully-qualified id (a base id nested inside a
  prefixed one) — a phantom trace edge. Matching is now whole-token: an id only
  matches when bounded by a non-`[A-Za-z0-9-]` character (hyphen is part of the
  id, not a delimiter). Regression test. (User-reported.)

- **REQ-143 — external artifact refs with a hyphenated prefix now resolve
  (were 404).** Browsing `/artifacts/linc-mesh:A-AVTP-STREAM` in serve returned
  "Artifact does not exist", and external `prefix:ID` refs with a kebab-case
  prefix were unresolved in document rendering, even though the artifact
  existed in the external project. `parse_artifact_ref` required the prefix to
  be *purely* lowercase ASCII (no hyphens), so a slug like `linc-mesh` fell
  through to a local lookup — even though externals are *stored* as
  `<prefix>:<id>` with that same hyphenated prefix, so the parse no longer
  round-tripped its own output. Now accepts a kebab slug (leading lowercase
  letter, then lowercase / digits / hyphens). One shared gate, so both the
  serve detail view and document link resolution are fixed; Kani round-trip
  proof updated. Regression tests.

- **REQ-142 / #381 — s-expr filter parse error now shows the field-equality
  form.** The filter dialect (shared by `query`, `list --filter`,
  `export --filter`, `modify --where`) puts an operator in head position, but
  the common first attempt `(status "draft")` (field name in head) failed with
  only a list of head forms and no example. The `unknown head symbol` note now
  states the head is an operator and shows `(= status "draft")` /
  `(and (= type "requirement") (has-tag "safety"))` inline — reaching every
  command that parses a filter, since the note is generated once in
  `sexpr_eval`. `export --filter` help also gained an example.

- **REQ-139 — directory import no longer warns on legitimate non-artifact
  YAML.** The generic-YAML directory load warned `[WARN] skipping <file>` for
  *every* file it declined to load — including expected non-artifact YAML
  under the source path (`bindings.yaml`, `feature-model.yaml`,
  `variants/*.yaml`). On a real project that put a WARN line in front of every
  command, burying the signal (reported in #353). The load-path WARN now keys
  off the existing REQ-062 `SkipKind`: it fires only for a genuinely malformed
  *artifact* file (`ParseError`) and stays silent for `NotArtifactFile`.
  `rivet validate` still re-scans and surfaces the malformed case as a hard
  `artifact-parse-error` Error, so nothing is lost. Regression test.

- **REQ-115 / REQ-116 / REQ-118 — Zola export links survive a sub-directory
  deploy.** Artifact cross-links, document `[[ID]]` wiki-links, and the
  `rivet_artifact` shortcode card all emitted absolute `/<prefix>/artifacts/…`
  paths, which drop the deploy sub-path and 404 on a GitHub-Pages-style project
  site served under `/<repo>/`. Markdown links now use Zola internal links
  (`@/<prefix>/artifacts/<slug>.md`) and the shortcode uses `get_url(…)` — both
  resolved against `base_url`. A wiki-/cross-link whose target isn't in the
  export degrades to plain text rather than leak an absolute path or break the
  downstream `zola build` with a dangling internal link. Verified end-to-end
  with a real `zola build` under a sub-directory `base_url` (504 links rewritten,
  0 absolute, 0 dangling); regression test (`export_zola.rs`) pins the generated
  link forms. (The HTML-export half of REQ-118 was already covered by REQ-105's
  `rewrite_static_links`, which rewrites `href`/`hx-get`/`src`.)

- **REQ-123 (F2 silent-failure) — ReqIF import fails on a title-less
  SPEC-OBJECT.** A SPEC-OBJECT with neither a `ReqIF.Name` attribute nor a
  `@LONG-NAME` used to import as an artifact with an empty `title` (a required
  base field) via `unwrap_or_default()` — a silently-invalid artifact. Import
  now returns an `Err` naming the object. Completes the ReqIF F2 sweep
  (REQ-119, REQ-120, REQ-123). Regression test.

- **REQ-119 (F2 silent-failure) — ReqIF import fails on an unresolved enum
  ref.** An `ENUM-VALUE-REF` matching no defined `ENUM-VALUE` identifier was
  silently dropped via `filter_map`, yielding a degraded/incomplete field
  value with no signal — an internally-inconsistent ReqIF imported as if
  clean. Import now returns an `Err` naming the unresolved ref(s). Regression
  test.

- **REQ-120 (F2 silent-failure) — ReqIF directory import fails loudly on a
  corrupt file.** `import_reqif_directory` used to skip a malformed `.reqif`
  with only a (often-suppressed) `log::warn!`, silently importing partial
  interchange data with no signal to the caller. It now collects every parse
  failure and returns an `Err` naming each un-imported file. Regression test.

- **REQ-117 — static export no longer emits a `localhost` oEmbed tag.** Every
  exported artifact page carried an oEmbed discovery `<link>` pointing at
  `http://localhost:<port>`, meaningless (and broken metadata) in a static
  `export --format html` that has no server. The tag is now emitted only when
  served (a real, non-zero port).

- **Issue #349 — `required-backlink` rules now match the inverse-name
  convention.** Schemas (e.g. `safety-case.yaml`) declare
  `required-backlink: supported-by` — the *inverse* of the forward
  `supports` link — and both `rivet validate` and `rivet coverage`
  compared that name against the stored `Backlink.link_type`, which
  holds the *forward* name. Result: GSN safety-case rules like
  `goal-has-support` fired (and counted as uncovered) for every
  artifact, even when the supporting solution was correctly linked.
  Match now accepts either the forward or the inverse name, so
  both conventions (`dev.yaml` uses forward, `safety-case.yaml` uses
  inverse) validate consistently. Same fix path additionally evaluates
  `alternate-backlinks` in both engines — previously a goal satisfied
  only via an alternate (e.g. `decomposed-by` instead of
  `supported-by`) was reported as missing.
- **REQ-110 / REQ-111 — coverage "totals" no longer masquerade as artifact
  counts.** The dashboard overview rendered `{covered} / {total} artifacts
  covered` and the `coverage --format json` `overall` object exposed
  `total`/`covered`, but both aggregate *per-rule* denominators — an artifact
  satisfying N traceability rules is counted N times — which is a different
  cardinality from the distinct-artifact `total` the `stats` command reports
  under the same key. The numbers are unchanged (per the relabel decision);
  the label is now honest: the HTML reads "coverage checks" and the JSON
  `overall` exposes `checks_covered` / `checks_total` (the ambiguous
  `total`/`covered` keys are removed from the `overall` object — a JSON
  consumer change). Per-rule `entries[]` keep `covered`/`total`, which are
  correct at rule scope.
## [0.14.0] — 2026-05-30

Theme: **agent-actionable validation + self-contained export**. Two
user-facing features: the validator now tells an agent *what to do* about a
diagnostic (not just what is wrong), and `export --format html` produces a
genuinely portable static site.

### Added

- **REQ-124 — agent-actionable diagnostic remediation.** A validation error
  stated *what* was wrong but not *what to do*, nor which of the competing
  fixes was right. The witnessed failure: an agent saw a `link-target-type`
  error and "fixed forward" by inventing type-invalid links on sibling
  artifacts, turning 26 warnings into 8 errors. The new
  `rivet-core::remediation` module re-derives a structured `Remediation`
  from the diagnostic plus the live schema + store — a post-construction
  pass keyed by `Diagnostic.rule`, so the ~70 diagnostic construction sites
  and the hot validation path are untouched. Each remediable diagnostic now
  renders a rustc-style `help:` block (artifact-fix first, schema-fix
  second, each tagged so a tool can tell the surfaces apart) in text, a
  `remediation` object in `--format json`, and a
  `rivet docs diagnostics/<rule>` explanation topic. Eight rules covered:
  `link-target-type`, `broken-link`, `unknown-link-type`, `required-field`,
  `allowed-values`, `cardinality`, `unknown-field`, `known-type`. Each
  re-derives the offending link/field/value and the schema menu of allowed
  alternatives faithfully — matching the validator's own known-set. The
  `link-target-type` doc explicitly warns against the fix-forward-onto-
  siblings anti-pattern. 12 unit tests.

### Fixed

- **REQ-105 — HTML export is self-contained.** `export --format html`
  reused the serve dashboard's rendering but shipped none of serve's runtime
  assets, so the static site was broken in three ways: absolute `/artifacts/X`
  links that only resolve under a live server, an unbundled `svg-viewer.js`,
  and uncopied `/docs-asset/` images. Export now rewrites route links to
  relative `.html` paths (depth-aware), bundles a standalone `svg-viewer.js`
  into `_assets/`, and copies referenced doc images into `_assets/docs/`
  with path-traversal hardening (component-based safe-path check +
  canonicalize containment, rejecting symlink/absolute escape). Verified on a
  real export: 0 absolute routes, all links resolve. Playwright `export.spec`
  updated to assert relative links.

### Roadmap

- Filed (draft, not yet implemented): REQ-110..123 (oracle-verified bug-hunt
  findings across cross-command reporting, git/remote semantics, path/URL
  leakage, and F2 silent-failure), and REQ-125..130 (gbrain-derived
  deterministic-armor backlog: `validate/coverage --explain`,
  `list --orphans`, baseline-snapshot drift gate, MCP fail-closed invariant,
  `--review-candidates`, and supersession-as-additive-link).

## [0.13.3] — 2026-05-29

Theme: **serve dashboard correctness — three user-reported fixes**.
All three surfaced from real cross-repo / variant usage; each ships
with a regression test.

### Fixed

- **REQ-106 — variant scope resolves bindings embedded in the variant
  file.** The serve dashboard reported `bound_artifact_count: 0` for
  every variant while the CLI (`variant solve --binding <variant-file>`)
  reported the correct counts. `ProjectVariants::discover` only loaded a
  separate project-level `bindings.yaml`; when the `bindings:` section is
  embedded in the variant file itself (the variant IS its own binding
  model) the dashboard saw no binding. Discovery now also parses each
  variant file as a `FeatureBinding`, and scope resolution prefers the
  variant's own embedded binding (falling back to the project-level
  one) — mirroring the CLI's `--binding <variant-file>` self-reference.
- **REQ-108 — external artifact links route to the artifact detail.**
  An artifact's outgoing link to a cross-repo `prefix:id` target linked
  to `/externals/<prefix>` (the project-list page) instead of
  `/artifacts/<prefix>:<id>` (the external artifact's own detail view,
  which already resolves against the synced external's store). You could
  reach an external artifact by typing the URL but never by clicking a
  link. Now links to the detail view, keeping the prefix badge. A
  Playwright guard asserts external references never route to
  `/externals/`. (Not a regression — present since the LSP-WebView
  rendering landed — but a real navigation gap now that cross-repo
  externals are in active use.)
- **REQ-107 — sequence / mapping field values render structurally.**
  A field whose value was a sequence of mappings rendered as the Rust
  `Debug` form (`Sequence [Mapping {"kind": String("e"), …}]`). Added a
  recursive `render_field_value` that renders scalars as text,
  sequences as `<ul>`, and mappings as nested `<dl>` — no Debug tokens
  reach the page.

## [0.13.2] — 2026-05-28

Theme: **ReqIF interchange completeness + export polish**. The
v0.13.1 export-format end-to-end test surfaced four findings; this
release ships the three that are contained, low-risk fixes and tracks
the rest (HTML link decoupling, serve-dashboard bugs) as REQs.

### Added

- **REQ-103 — ReqIF import reachable from the CLI.**
  `rivet import-results --format reqif <file>` parses an OMG ReqIF 1.2
  file (e.g. a DOORS / Polarion export) into rivet artifacts and writes
  generic YAML. `parse_reqif` already lived in rivet-core but was
  reachable only via the supplier-pull cache, so the DOORS/Polarion
  round-trip was export-only. Round-trip (`export --format reqif` →
  `import-results --format reqif`) preserves artifact + link counts.

### Fixed

- **REQ-104 — ReqIF export emits a SPECIFICATION + SPEC-HIERARCHY.**
  The export carried SPEC-OBJECTs + SPEC-RELATIONs + SPEC-OBJECT-TYPEs
  but no document tree, so importers rendered a flat object pool (some
  reject a hierarchy-less file). Export now emits one SPECIFICATION
  referencing a SPECIFICATION-TYPE, with one SPEC-HIERARCHY entry per
  SPEC-OBJECT in store order. Object/relation payload unchanged (797
  objects + 1551 relations on the rivet corpus — round-trip preserved).
- **REQ-102 — `gherkin` advertised in `rivet export --help`.** The
  format was accepted but undocumented; help text + the
  unsupported-format error now list it (and zola).
- **Test stabilisation: cited-source staleness fixture.** The
  `check_sources_strict_audit_gate` integration test hardcoded a
  `last-checked` date that aged past the 30-day staleness threshold,
  failing the "clean fixture passes" assertion once >30 days elapsed.
  The fixture now generates a fresh timestamp at test time.

### Documented (tracked, not implemented in v0.13.2)

- **REQ-105** — HTML export emits absolute server-route links
  (`href="/artifacts/X"`, no `.html`) inherited from the reused serve
  rendering, so static/file or sub-path hosting has broken internal
  navigation. Fix (relative links / `--base-path` + decouple export
  from the serve module) is regression-risky; deferred to the next
  minor release.
- **REQ-106** — serve dashboard reports `bound_artifact_count: 0`
  because the variant view calls the solver without self-referencing
  the variant file as its `--binding`. User-reported.
- **REQ-107** — sequence/mapping field values render as Rust `Debug`
  output instead of structured HTML. User-reported.
- **REQ-108** — serve external-artifact navigation (prefix:ID detail
  view, followable cross-repo references, inbound internal links) +
  shortcut-link contrast on the light background. User-reported.
- **REQ-109** — variant scoping for documents (design question).

## [0.13.1] — 2026-05-24

Theme: **silent-failure closeout + release-pipeline standardization**.
Fixes a rowan-yaml CST bug that hid links from the salsa validate
path for flush-left YAML (the format `serde_yaml::to_string` emits),
adopts the cross-repo standardized release pattern (SBOM + SLSA +
build-env), and pulls in the matured spar v0.10.0 toolchain.

### Fixed

- **REQ-091 — rowan-yaml flush-left link loss.** The salsa parser
  used by default `rivet validate` silently dropped artifacts written
  in YAML's zero-indent (flush-left) list style. `extract_schema_driven`
  returned 0 artifacts + 0 diagnostics while `parse_generic_yaml`
  (the `--direct` legacy path) returned them correctly — the link
  graph the validator should grade was invisible. Fixed in two places:
  - `yaml_cst::parse_mapping_entry` accepts `child_indent ==
    entry_indent` when the next-line content is a `Dash` (YAML's
    zero-indent block-sequence rule).
  - `extract_links_via_serde` emits a parse diagnostic on
    `serde_yaml::from_str` failure instead of silently returning an
    empty link vec (F2 loud-fail).
  Surfaced previously-silent cardinality errors in the
  `apply_rewrites_dev_to_aspice` migration test — test updated to
  document the migration's actual structural-only contract.

### Changed

- **Release pipeline standardized to the cross-repo synth pattern.**
  Every release now ships a CycloneDX SBOM
  (`rivet-X.Y.Z.cdx.json`), a SLSA v1 build-provenance attestation
  (`gh attestation verify ... --repo pulseengine/rivet`), the
  already-existing cosign-keyless-signed `SHA256SUMS.txt`, and a
  `build-env.txt` capturing the rustc / cargo / cosign / runner
  versions a release was produced with. Asset staging dir renamed
  `release/` → `release-assets/` for cross-repo verification-script
  parity.

- **spar dependency bumped `84a7363` → tag.** Brings in hir-def fixes
  (`applies_to` accepts feature paths per AADL v2.3, nested binding
  path resolution 3+ levels), assertion-eval fixes (`has()`,
  `count()`), and the v0.10.x EMV2 / NC tightness / mermaid /
  trace-topology capabilities. AADL adapter
  (`rivet-core/src/formats/aadl.rs`) compiles unchanged against the
  bumped API surface.

### Infrastructure

- **`rules_wasm_component` pinned via `git_override` in `MODULE.bazel`.**
  Earlier add of the `bazel_dep` without a matching override left
  Rocq Proofs CI red on every PR because the Bazel Central Registry
  has no `rules_wasm_component@1.0.0`. Pin to current
  `rules_wasm_component@main` HEAD so Bazel's shallow git fetch on
  self-hosted runners resolves the dep cleanly.

## [0.13.0] — 2026-05-24

Theme: **cross-repo feature models + audit-deliverable releases**.
v0.12.0's multi-file feature-model composition (REQ-083) now reaches
across git repositories via the consumer's `rivet.yaml` `externals:`,
and the GitHub Release ships the full audit bundle auditors actually
use instead of navigation-shell HTML.

### Added

- **REQ-085 — cross-repo feature model composition.** A mount in a
  `feature-model-binding` of the form `<external-prefix>:<inner-path>`
  resolves through the consumer's `rivet.yaml` `externals:` — single
  source of truth, no git config duplicated in the binding. Rides the
  existing `rivet sync` plumbing entirely. Both the core API
  (`FeatureModel::load_composed_with_externals` /
  `FeatureModel::load_with_externals`) and the CLI (`rivet variant`,
  `rivet validate --model`) are threaded; an unknown prefix is a hard
  error, never a silent local-path fallback (REQ-083 F2 ethos).
- **REQ-090 — audit-deliverable release bundle.** The GitHub Release
  attaches the full ~50 MB compliance tarball — rendered specs with
  resolved artifact tables + coverage + matrix + validate + ReqIF
  (OMG, importable into DOORS / Polarion / codeBeamer) +
  generic-yaml + README — instead of the previous 7 MB navigation
  shell. The compliance action grows an opt-in
  `include-data-formats` input (default false, backward-compatible);
  release.yml flips `single-page: false` + `include-data-formats: true`.
  Feasible at this size because v0.12.0's REQ-088 shared-assets
  dedup landed.

### Documented (no implementation in v0.13.0)

- **REQ-091** — clean-room-verified finding:
  `yaml_hir::extract_schema_driven` (the default rowan-yaml salsa
  load path) silently drops flush-left artifacts. The original
  parallel-agent attribution (`GenericYamlAdapter` /
  `parse_generic_yaml`) was falsified by probe — those return the
  expected 1 artifact + 1 link. Contributing factor:
  `extract_links_via_serde` silently `Vec::new()`s on
  `serde_yaml::from_str` parse error. Fix tracked for the next patch
  release; `rivet validate --direct` (legacy non-incremental) is the
  reliable path in the meantime.
- **REQ-092** — design for a future per-source-line traceability
  subcommand (Eclipse S-CORE `score_source_code_linker` equivalent)
  to ease S-CORE → rivet migration. Tracked for a later minor
  release.

### Maintenance

- `schemas/score.yaml` aligned with an Eclipse S-CORE comparison
  (+453 lines, -14 lines); worked conversion sketch added under
  `examples/score-conversion/`.
- `rules_rocq_rust` bumped to `e4660cc` (hermetic rules_rust toolchain)
  in the Bazel module config.
- Test stabilisation: `server_pages_push_url` switched to a 15s
  timeout + retry-on-status-0 to absorb the runner-load flake class.

## [0.12.0] — 2026-05-22

Theme: **multi-file feature models**. A product line can now be authored
as a top-level feature model plus per-level sub-models in their own
files — vehicle → powertrain → ECU — each file a valid, independently
solvable model on its own. Minor version: new file kind and new
`rivet variant` input behaviour, no breaking schema or CLI removal.

### Added

- **`feature-model-binding` files** (REQ-083) — a `kind:
  feature-model-binding` file with a `compose:` list mounts standalone
  sub-model files onto parent features. Each mount declares an explicit,
  unique `prefix:` and the sub-model's features are namespaced under it
  (`pwt:four-wheel`), mirroring the `externals: prefix:ID` model.
  Composition is recursive (a sub-model may itself be a parent) and
  resolves to one tree that `solve` / `check` / `explain` / `list`
  operate on. `FeatureModel::load_composed` / `FeatureModel::load`.
- Every `rivet variant` command accepts a binding file wherever it
  accepts a plain model (`rivet variant list --model binding.yaml`) —
  the file's `kind:` selects composition vs. single-file parsing.

### Changed

- The s-expression lexer accepts `:` inside a symbol, so a namespaced
  feature reference (`prefix:feature`) lexes as one token — required for
  cross-prefix constraints like `(implies car pwt:four-wheel)`.

### Notes

- Composition resolves sub-model files by path **relative to the binding
  file, within one repository**; pulling a sub-model from another git
  repo is not yet supported (tracked separately). A broken mount —
  missing file, unknown or `leaf` mount point, duplicate prefix, cyclic
  composition — is a hard error, never a silent skip.

## [0.11.1] — 2026-05-21

Theme: **the Mythos silent-failure hunt**. A `scripts/mythos/`
slop-hunt re-run after v0.11.0 — adjusted with a new degraded-input
oracle (`discover-silent-failure.md`) targeting the F2 silent-failure
class the cross-git investigation surfaced — swept the ingest/parse
subsystems the FEAT-135 waves did not cover. Four discovery agents
returned four confirmed findings; in every case the subsystem already
contained a sibling check doing the right thing and one code path that
forgot to. Filed as REQ-078..REQ-081 (`artifacts/mythos-silent-failure-findings.yaml`).
A fifth fix, REQ-082, addresses a user-reported v0.11.0 regression.
Patch-shaped: every change is a localized fix, no new flags, no schema
change.

### Fixed

- **`rivet commits` silently treated malformed artifact trailers as
  benign orphans** — a one-keystroke typo (`Implements: REQ-O1`) or a
  typo'd trailer key (`Implments:`) produced an empty `artifact_refs`,
  classified `Orphan` (warning, exit 0). Malformed references are now
  flagged as broken, asymmetric with the existing `BrokenRef` check
  for well-formed-but-unknown IDs (REQ-078).
- **ReqIF import silently typed a SPEC-OBJECT `unknown`** when its
  `<TYPE>` was missing or referenced an undeclared SPEC-OBJECT-TYPE —
  `parse_reqif` returned `Ok`. It now rejects the import naming the
  offending SPEC-OBJECT, matching the sibling dangling-SPEC-RELATION
  check (REQ-079).
- **Schema migration skipped the enum value-check on field-map-renamed
  fields** — a source value out of the target field's `allowed_values`
  enum produced zero conflicts and migrated `COMPLETE`. The renamed
  path now hits the same conflict path as the non-renamed path
  (REQ-080).
- **`needs.json` import accepted duplicate artifact IDs** — two
  sphinx-needs entries sharing one inner `id` both imported, exit 0.
  The importer now rejects the collision, reusing REQ-075's
  `detect_duplicate_ids` so the uniqueness rule has one definition
  (REQ-081).
- **`rivet validate` counted linked external repos' own schema
  violations against the consumer** — after `rivet sync`, a consumer
  project reported thousands of errors all originating from loaded
  external repos' artifacts, contradicting REQ-065 / AoU-X1. External
  (`prefix:`-qualified) artifacts now stay in the store ONLY so the
  consumer's `prefix:ID` cross-links resolve; every per-artifact
  validation pass skips them. The supplier's diagnostics remain opt-in
  via `--with-externals-validate` (REQ-082). User-reported.

## [0.11.0] — 2026-05-21

Theme: **the cross-git investigation**. A 2026-05-19 investigation
(six adversarial personas, ten scenarios, three test-bed repos in
different orgs) found eleven ways `rivet validate` could report a
green PASS while the project was, in fact, broken — the Cederqvist
"the tool reports textual success over a semantically-failed
operation" cliff. The findings were filed as typed Rivet artifacts
(FEAT-135, REQ-062..REQ-077) and closed across three waves. Minor
version: new flags and validation behaviour, no breaking schema or
CLI removal — but `rivet validate` is now stricter (it fails on
inputs it previously skipped silently), so a project that "passed"
on 0.10.x may legitimately FAIL on 0.11.0. That is the fix working.

### Added

- `rivet validate --with-externals-validate` — runs validate inside
  each linked external project and surfaces its diagnostics under a
  `cross_repo_diagnostics` array (REQ-065).
- `rivet validate --strict-orphans` — promote `orphan-artifact`
  warnings to errors for CI (REQ-076).
- `rivet supplier pull --accept-drift` — the explicit auditor
  override for sha256 drift (REQ-068).
- `rivet docs cross-repo-ci` — a new topic: the multi-repo CI
  sequence, a worked GitHub Actions example, the AoU register
  (REQ-071).
- `docs/rivet-is-not.md` — an ISO 26262-10 SEooC Safety-Manual-draft
  "Rivet is not..." doc with the Cross-org Assumptions-of-Use
  register AoU-X1..X7 (REQ-072), linked from the README.
- `external-anchor` schema now declares the `cited-source` field
  (REQ-066); `docs/historical/` archive + `docs/README.md`.

### Fixed

- **`rivet validate` reported `PASS` over artifact files that failed
  to parse** — the skip was a stderr log line, uncounted. Skipped
  files are now Error diagnostics (`artifact-parse-error`) and the
  run exits non-zero (REQ-062). The headline finding.
- **Duplicate artifact IDs** silently collapsed via `Store::upsert`
  last-write-wins — now detected at load time (`duplicate-artifact-id`,
  REQ-075). The new check immediately surfaced a real `REQ-060`
  collision in Rivet's own `artifacts/` (resolved → `REQ-077`).
- **Orphan artifacts** (no inbound/outbound links) were invisible to
  `rivet validate` — now reported (`orphan-artifact`, Warning;
  REQ-076).
- `rivet init --preset {do-178c, en-50128, iec-61508, iec-62304}`
  produced unvalidatable projects — the four safety-critical schemas
  are now embedded in the binary (REQ-063).
- A `derives-from-external` link did not satisfy a required
  `derives-from` link-field — the cross-org variant now counts
  (REQ-064).
- `rivet supplier pull` silently overwrote the cache on sha256
  drift — it now refuses, naming both hashes (REQ-068).
- Stale documentation: MSRV (1.85 → 1.89), the schema/oracle/module
  counts in `schemas.md` / `architecture.md` / `oracles.md` (REQ-074).

### Changed

- `rivet validate --format json` diagnostics now include the `rule`
  field.
- 17 stale planning docs archived to `docs/historical/`;
  `docs/historical/` is doc-check-exempt like `plans/` / `design/`.
- The `rivet docs cross-repo` topic now documents both cross-repo
  mechanisms (`externals:` vs `external-anchor` + `cited-source`)
  and when to use each (REQ-067).

## [0.10.1] — 2026-05-19

Theme: **adversarial-review action items + user-reported regressions**.
Six PRs landed in three days, each citing a specific finding from the
v0.10.0 adversarial-review batch (DPO / Auditor / Formal-Skeptiker /
Supply-Chain-Pentester / PM / Mobile-Scale lenses) or a direct user bug
report. Patch-shaped because every change is additive: no breaking
schema or CLI changes, only new fields/subcommands/heuristics.

### Added

- **`rivet audit`** subcommand (#297, partially closes #127). Read-only
  AI-session/commit traceability gate. Two checks: (a) every AI-authored
  commit (detected via `Co-Authored-By: ...noreply@anthropic.com` or
  `Generated-With:`/`Created-By: ai|ai-assisted` trailers) must have an
  `ai-session` artifact whose `commit-sha` matches; (b) every
  `ai-session.commit-sha` must point at a commit that exists and is
  reachable from HEAD. Composes with `rivet check ai-defects-open`
  (#295) — together they are the two operational TD1 loops the dossier
  §3 layer 5 names.

- **`rivet check ai-defects-open`** oracle (#295, TCL workstream B).
  Blocks release if any `ai-found-defect` with `triage-status: open`
  links to a `released`/`approved` artifact, OR if `triaged-by` equals
  the originating session's `invoker` (DPO segregation-of-duties).
  Ships the gate the dossier §3 had previously *claimed* without
  implementing.

- **`dpia` artifact type** in `schemas/common.yaml` (#295). DSGVO Art. 35
  Data Protection Impact Assessment record. Fields: `dpo-sign-off`,
  `personal-data-categories`, `risk-assessment`, `mitigation-measures`,
  `consultation-date`. Companion fields on `ai-session`: `lawful-basis`,
  `retention-period`, `erasure-mechanism`. Schema only — validate-time
  enforcement of the link from `invoker`-bearing sessions is deferred.

- **Variant-aware validate** (#298, Phase 2 of #287). The
  `fields_for_variant` resolver shipped in v0.10.0 now flows through
  validate's required-fields, allowed-values, and conditional-rule
  checks. New public APIs:
  `validate_with_variant`, `validate_with_externals_and_variant`,
  `validate_structural_with_variant`,
  `validate_structural_with_externals_and_variant`. CLI's
  `--variant <name>` flag finally has teeth.

- **JUnit importer marker join** (#302). New
  `parse_junit_xml_with_markers(xml, markers)` adds a 5th heuristic to
  `artifact_id_for`: when the existing fallback fires (cargo-nextest
  output without bracketed `[REQ-NNN]`), look up a marker whose
  `test_name` matches the case name. CLI's
  `rivet import-results --format junit` scans the project's
  `src/`+`tests/` for `// rivet: verifies REQ-NNN` markers and threads
  them in. Restores the test → artifact link that was silently dropped.

### Fixed

- **JUnit import overwrote previous runs** (#302, user-reported).
  `suite_to_run` derived `run_id` purely from the testsuite name, so
  a second CI run with the same name wiped the first. Now appends
  either the slugified `<testsuite timestamp>` (most CI emits it) or a
  16-hex `DefaultHasher` content digest. Idempotent on re-import of the
  same artefact, distinct on a new CI run.

- **Salsa `build_store` was not memoized** (#295, Mobile/Scale lens
  finding). Marked `#[salsa::tracked]` plus `#[salsa::tracked]` on
  `build_store_with_extras`. Required adding `PartialEq` to `Store`.
  Previously every revision rebuilt the whole HashMap (cloning every
  artifact) — the "incremental validator" was doing an O(N) rebuild on
  every keystroke. Now cache-hits on identical inputs.

- **Dossier scope statement overstated v0.10.0** (#295, Auditor +
  Formal-Skeptiker lens). `docs/design/tool-qualification-dossier.md`
  gained §0 "Honest scope statement" enumerating what is NOT yet
  defensible: no independent confirmation reviewer; unverified
  DO-330/IEC 62304/EN 50128 cross-walks; unproven five-layer
  independence; 29-mutant testing baseline; one `Admitted` Rocq theorem
  (`vmodel_chain_two_steps`); one `assume`'d Verus obligation
  (`backlink_symmetric`); unsigned SHA256SUMS; no DPIA enforcement.
  Strips the "Kani 2000+ proofs" claim (real number: 27 harnesses).
  Companion typed claim `TQ-CONF-RIVET.fields.scope` updated to match.

### Changed

- **Release `SHA256SUMS` now signed via sigstore keyless OIDC** (#296,
  Supply-Chain-Pentester lens). New artifacts on the release page:
  `SHA256SUMS.txt.cosign.bundle`, `SHA256SUMS.txt.sig`,
  `SHA256SUMS.txt.pem`. Trust anchor binds to the GitHub-Actions
  workflow identity (issuer
  `https://token.actions.githubusercontent.com`, subject
  `.github/workflows/release.yml@refs/tags/vX.Y.Z`). Verification is
  documented in new `RELEASING.md`. No long-lived signing key to rotate.

- **`build-test-evidence` non-blocking again** (#294). The release
  workflow's `build-test-evidence` job pulls in the spar wasm32-wasip2
  build, which transitively requires the highs-sys C++ solver and a
  flaky WASI cross-compile. Made `continue-on-error: true` and dropped
  from `create-release.needs`. Future tag pushes survive without
  manual republishing. Root-cause investigation tracked in #293.

- **`cargo-mutants --jobs 4 → --jobs 2`** (#301). lean-mem runners
  were hitting their 32G cgroup ceiling under 4-way parallel mutation
  testing (~8G/worker triggering swap-death-spiral). 2-way gives
  ~16G/worker with comfortable headroom. Each shard takes ~2× as long
  (was 12-20 min, now 20-40 min) but the lean-mem pool stops needing
  emergency cgroup-ceiling bumps.

## [0.10.0] — 2026-05-16

Theme: **audit-grade story**. Three orthogonal features that together
move rivet from "trace your project" to "describe the boundary and
defend the tool's role across it." Variant-aware properties (#255),
supplier-boundary coverage (#253), AI session provenance (#127), and
the tool-qualification dossier (TCL workstream A) ship as the four
mechanical primitives behind that story.

### Added

- **Variant-aware properties — per-variant field values** (#285,
  closes #255). New `fields-per-variant` map on every artifact +
  `Artifact::fields_for_variant(Option<&str>) -> Cow<...>` resolver
  with a zero-allocation `Borrowed` fallback. Schema-driven YAML
  parser recognises the typed key (no fall-through to the generic
  `fields` map). `#[derive(Default)]` on `Artifact` so future struct
  additions stay additive. Phase 2 (variant config loading +
  validate/coverage wiring) tracked in #287.

- **Cross-org / supplier-boundary coverage MVP** (#286, closes #253).
  New `external-anchor` artifact type in `schemas/common.yaml` marks
  the typed leaf at a supplier hand-off. `CoverageEntry` gains
  `external_boundary` + `external_boundary_ids` so the auditor sees
  three categories instead of two — satisfied / delegated to supplier
  / genuinely uncovered. The classification rule only honours
  on-contract anchors (anchor's `expected-derived-types` overlaps the
  rule's target types) — off-contract anchors do NOT silently absorb
  gaps. New `rivet supplier list` + `rivet supplier check` commands.
  `rivet coverage` JSON output extended additively. Phase 2
  (federation handshake, `rivet supplier pull` for ReqIF/file) tracked
  in #288.

- **AI session provenance — schema half** (#289, partially closes
  #127). New `ai-session` artifact type in `schemas/common.yaml`
  pins a Claude Code (or other AI) session to a commit so the auditor
  can reconstruct who/what authored a change: session-id, session-hash
  (SHA-256 of transcript), model-id, tool-version, commit-sha,
  started/ended timestamps, invoker. New link type `produced-by`
  carries the artifact → session relationship. Phase 2 (commit hook
  + audit-side enforcement subcommand) tracked alongside.

- **Tool-qualification workstream A — typed claim + dossier** (#289).
  New `tool-confidence` artifact type in `schemas/iso-26262.yaml`
  carries the typed TI/TD/TCL claim with `regime:` field so the
  DO-330/26262 numbering cross-walk is machine-readable. New
  `ai-found-defect` artifact type in `schemas/common.yaml` captures
  errors introduced by AI authoring that rivet's detection layer
  caught (severity, triage-status, detected-by). Companion link types
  `defect-against` and `corrects`. Dogfood claim `TQ-CONF-RIVET`
  (`safety/tool-qualification/rivet-tool-confidence.yaml`) at
  TI2/TD1/TCL1. Companion dossier at
  `docs/design/tool-qualification-dossier.md` rendered via
  `rivet docs tool-qualification`.

- **`rivet stats --qualification`** (#289). JSON-only configuration
  baseline manifest for the dossier — lists rivet version, schemas
  in use, every `tool-confidence` artifact, and `ai-found-defect`
  aggregates (by severity, by triage-status, open-IDs). The snapshot
  a safety manager pastes into the dossier evidence section.

- **`--qualification-mode` flag** (#289). Top-level flag that
  refuses out-of-scope subcommands per the dossier scope list.
  Initial gate refuses `rivet sync` (Phase 2 federation not yet
  qualified); read-only commands stay allowed. The flag is sticky
  for one invocation only.

- **`rivet coverage --aggregate <FILE>...`** (#188 sub-issue 3). File-based
  cross-repo V&V matrix aggregator: each repo's CI emits its
  `rivet coverage --matrix --format json`, a top-level job merges them
  into one matrix (text / markdown / html / json). Needs no GitHub API
  access — inputs are plain files; duplicate `(repo, id)` rows are
  coalesced so re-runs are idempotent, and the merged JSON re-feeds the
  aggregator unchanged.

### Fixed

- **TCL/TQL numbering convention in dogfood STPA** (#289, TCL design
  A1). `safety/stpa/tool-qualification.yaml` header now follows ISO
  26262-8 Table 3 unambiguously (TCL1 = lowest demand) instead of
  mixing 26262 and DO-330 conventions. The typed `tool-confidence`
  artifact's `regime` field disambiguates downstream.

## [0.9.0] — 2026-05-11

Theme: backlog drain. Ships the rivet-bundle command, the s-expr
`linked-via` operator, and the V&V coverage matrix CLI — three feature
requests that had been queued since v0.5. Plus infrastructure: CI
concurrency control across all workflows, migration to self-hosted
smithy runners for the long-tail jobs, and the release-npm trigger fix
that closes the v0.7.0/v0.8.0 npm-publication gap. Also retires the
RUSTSEC-2026-0114 wasmtime suppression introduced in v0.8.0.

### Added

- **`rivet bundle <ID> --depth N --as {yaml,jsonl}`** (#266, closes #206).
  Context-window-friendly artifact bundle: walk N hops from a root
  artifact and emit the closure as either YAML or JSONL. Output is
  paste-ready into chat/IDE contexts where the full repo doesn't fit.

- **`rivet coverage --matrix`** (#243, closes #188). Renders a V&V
  coverage matrix from `repo-status` artifacts — per-commit, per-repo,
  per-technique. Closes the dashboard gap for cross-repo V&V tracking.

- **s-expr `linked-via` operator + `linked-*` family docs** (#265,
  closes #190). Adds the missing predicate for "artifact links via
  *this specific link type*" queries; previously there was no clean way
  to express "missing outbound link of type X". Documents the full
  `linked-*` semantic family.

- **Externals: per-repo schema loading** (#267, closes #245). Each
  external repository now loads its own schemas alongside its
  artifacts. Prefixed artifacts (`other-repo:REQ-001`) are now
  type-checked against the external's schemas, not just the local
  schema set.

### Fixed

- **STPA: TCL numbering corrected to ISO 26262-8 (TCL1)** (#257,
  closes #254 part A1). Tool Confidence Level dossier now uses the
  ISO 26262-8 numbering scheme (TCL1/TCL2/TCL3) and includes a
  DO-330 cross-walk for aviation tooling. Pure data fix; no schema
  change.

- **wasmtime 42 → 43 (closes RUSTSEC-2026-0114)** (#260, closes #259).
  Retires the `cargo audit --ignore RUSTSEC-2026-0114` suppression
  added in v0.8.0. wasmtime is behind the optional wasm feature gate
  and rivet's usage doesn't allocate large wasmtime tables, but
  upstream is the correct fix.

- **`release-npm.yml` trigger switched to `workflow_run`** (#261).
  v0.7.0 and v0.8.0 npm publication had silently failed because the
  upstream Release workflow authenticated with `GITHUB_TOKEN`, which
  GitHub deliberately blocks from firing downstream `release:
  published` events. The `workflow_run` trigger is the documented
  escape hatch. Both v0.7.0 and v0.8.0 were retroactively published
  to npm via `workflow_dispatch`.

### Changed

- **CI concurrency control across all workflows** (#258). Adds
  per-workflow concurrency groups: `Benchmarks` and `CI` cancel
  superseded PR runs; `Compliance Report`, `Release`, and `Release
  NPM` serialize without cancellation (partial publication of signed
  artifacts / npm packages leaves state inconsistent).

- **CI migrated to self-hosted smithy runners** (#262). 16 of 21
  `ci.yml` jobs now run on the `smithy` runner pool instead of
  GitHub-hosted runners. Cuts queue time on the long-tail jobs
  (mutation testing, Verus, MSRV) at the cost of taking on disk-space
  hygiene as a self-hosted-runner concern.

- **Dependabot configuration added** (#216). Weekly dependency
  updates across github-actions, cargo (workspace + per-crate), and
  npm ecosystems.

## [0.8.0] — 2026-05-01

Theme: post-0.7.0 dogfood-driven follow-ups. The 12-persona dogfood
against 0.7.0 surfaced docs-corpus drift, coverage-gate flaws, and
CLI asymmetries on cited-source + schema-migrate. All three are
fixed here.

### Fixed

- **Stale literals shipped in 0.7.0 docs** (#252, closes #247).
  Tech-writer + DevOps personas independently flagged four embedded-
  doc literals: quickstart Step 1's `rivet 0.5.0` example, `rivet
  docs mcp`'s hardcoded `serverInfo.version: "0.5.0"`,
  `rivet docs schema/eu-ai-act`'s wrong `rivet init --schema X`
  flag, and a shipped `(TODO)` marker in `rivet docs schema/dev`.
  Plus 2 bonus drift items the agent caught: `v0.5.0` example tag
  in the `impact` topic, and `rivet export --gherkin` (the actual
  flag is `--format gherkin`).

  All six fixed. To prevent the class of drift from re-shipping,
  `rivet docs check` learned three new invariants that scan the
  embedded docs strings (the things `rivet docs <topic>` prints):
  - **`EmbeddedVersionLiterals`** flags any `vX.Y.Z`/`X.Y.Z` token
    that doesn't match the workspace version unless it's in
    `rivet.yaml`'s new `docs-check.allowed-version-literals`
    allowlist (used for legitimate non-rivet versions like ASPICE
    process IDs and the rmcp crate pin).
  - **`EmbeddedFlagReferences`** flags every `rivet <subcmd>
    --<flag>` token in topic bodies whose flag isn't declared on
    that subcommand in the live clap tree.
  - **`EmbeddedTodoMarkers`** flags `TODO` / `FIXME` / `XXX`
    markers in shipped doc bodies.

  Also adds a new `rivet docs docs-check` topic explaining the
  full invariant set (markdown-side + embedded-doc-side).

### Added

- **`rivet docs check --coverage --warn-only`** mode + tightened
  rule (#250, closes #248). The 0.7.0 `--coverage` gate marked
  `batch`, `query`, `stamp`, `lsp` as covered via parent-mapping
  even though the parent topic body never mentioned them. Rule 4
  (umbrella mapping) now requires the child subcommand's name to
  appear in the parent topic's body (whole-word, case-insensitive).
  Result: `lsp` and `batch` are now correctly reported as gaps.

  The default `--coverage` (no flag) is now silent-print exit 0,
  `--coverage --warn-only` prints + emits `::warning::` GitHub
  annotations, `--coverage --strict` exits 1 on any uncovered.
  `--warn-only` and `--strict` are mutually exclusive. CI uses
  `--warn-only` explicitly so the contract is legible at the call
  site.

- **`rivet check sources --strict`** — read-only audit mode for
  cited-source drift (#251, closes #249 part 1). Walks every
  artifact, reports per-artifact verdict (match / drift /
  missing-hash / stale), exits 1 on any non-match. Read-only —
  does NOT modify any YAML, even on drift detection. Mutually
  exclusive with `--update`. Replaces the "run `--update --apply`
  then `git diff --exit-code`" mutation-and-audit pattern with a
  clean read-only gate.

- **`rivet validate --strict-cited-source-stale`** — promotes
  `cited-source-stale` Info diagnostics to Error (#251, closes
  #249 part 2). Defaults off; current behavior preserved. Enables
  audit gates that enforce "every cited-source must be re-checked
  within 30 days." `cited-source-stale` now fires for missing,
  unparseable, OR older-than-30-days `last-checked` (was: only
  missing).

- **`rivet schema migrate --list`** — recipe discovery (#251,
  closes #249 part 3). Without `<target>`, prints all available
  recipes (built-in + project-local under `schemas/migrations/`)
  as a text table, or JSON with `--format json`. Project-local
  recipes shadow built-ins of the same name. Mutually exclusive
  with `<target>` and the action flags.

### Workspace

- Workspace, vscode-rivet, and npm root package versions bumped to
  0.8.0. Platform packages stay on the release-npm.yml override
  path.

### Verified

- cargo check, cargo clippy --workspace -- -D warnings, cargo fmt
  --all clean.
- cargo test workspace passes (912 unit tests + integration tests).
- `rivet docs check` clean against the rivet repo.
- `rivet docs check --coverage` reports 46/81 covered (was 48/81;
  rule 4 tightening correctly surfaces `lsp` + `batch` as gaps).
- `rivet check sources --strict` round-trips: clean fixture exits
  0; off-disk source edit exits 1 with no YAML mutation;
  `--update --apply` restores 0.
- `rivet schema migrate --list` enumerates the canned
  `dev-to-aspice` recipe.

## [0.7.0] — 2026-04-29

Theme: schema migration Phase 2 + docs coverage gate + housekeeping.
The migrate state machine is now the full git-rebase analogue —
conflict markers, `--continue`, `--skip`, `--edit` — and the embedded
docs corpus has a mechanical coverage check to prevent future drift.
Plus four hygiene PRs that had been sitting in the backlog.

### Added

- **`rivet schema migrate` Phase 2** — git-rebase-style conflict
  resolution UX (#242). When `--apply` hits a conflict, merge-conflict-
  style markers (`<<<<<<<` / `=======` / `>>>>>>>`) are spliced into
  the affected artifact YAML and the migration pauses. Three new
  subcommands resolve from there:
  - `--continue` — verify markers are gone, re-validate the touched
    artifact, advance to the next conflict or COMPLETE.
  - `--skip` — drop the current artifact from the migration; restore
    its pre-migration form from the snapshot, advance.
  - `--edit <id>` — re-stamp markers on a previously-resolved
    conflict for re-editing.

  New `MigrationState::Conflict` state, `current-conflict` pointer
  file wired in, `manifest.yaml` extended with per-artifact
  `resolutions: pending|resolved|skipped`. The diff engine now also
  emits `FieldValueConflict` when a source value violates the target
  field's `allowed-values` enum (the canonical conflict shape).

- **`MigrationConflict` invariant in `rivet docs check`** — scans
  `artifacts/**/*.yaml` for unresolved conflict markers. Catches
  accidental commits with markers still in the YAML; the gate is
  always-on so a half-resolved migration can't slip into git.

- **`rivet docs check --coverage`** subcommand-coverage gate (#241).
  Walks the live clap CLI tree, builds every subcommand path
  (top-level + nested actions), and cross-references each against
  the embedded `rivet docs` topic registry. Default is warn-only;
  `--strict` makes uncovered paths fail the build. JSON output for
  CI consumption. Wired into the `docs-check` CI job (warn-only
  initially; flip to `--strict` once the documented gaps are filled).
  Initial inventory: 48/81 paths covered (59%); 33 uncovered across
  7 families (variant, baseline, snapshot, runs, pipelines,
  templates, close-gaps).

### Changed (housekeeping merges)

- **`feat(validate)`: warn when prose names an artifact id without
  a typed link** (#234, closes #207). `rivet validate` now scans
  every artifact's `description` and string-typed fields for tokens
  matching `\b[A-Z][A-Z0-9]*-[0-9]+\b`. When such a mention resolves
  to an existing artifact and there's no typed link to it,
  `prose-mention-without-typed-link` warns. Suppressed for self-refs
  and unresolved IDs; deduplicated per artifact-pair.

- **`feat(schemas)`: vv-coverage repo-status type for V&V technique
  tracking** (#232, partial #188). New `vv-coverage` schema with the
  `repo-status` artifact type, designed as the source-of-truth shape
  for the planned `rivet coverage --matrix` rendering surface and
  cross-repo aggregation.

- **`feat(mutants)`: canonical cargo-mutants template + docs +
  schema fields** (#229, closes #185). Reusable `mutants.toml` +
  workflow YAML template under `templates/cargo-mutants/`, doc
  topic, and schema fields for tracking surviving mutants per
  test layer.

- **`docs(pre-commit)`: canonical 21-hook template + tier docs**
  (#222, closes #186). Copy-pasteable `templates/pre-commit/
  .pre-commit-config.yaml` and `docs/pre-commit.md`.

### Fixed

- **Release workflow now idempotent on existing tag** (#244). The
  `Create Release` step in `release.yml` previously failed with
  "a release with the same tag name already exists" if the
  maintainer ran `gh release create` manually right after pushing
  the tag — which happened on every release in the v0.5.0 / v0.5.1
  / v0.6.0 sequence. Net effect was that those release pages have
  no binary / VSIX / SHA256 assets attached. The step now detects
  an existing release and uploads assets via `gh release upload
  --clobber`, otherwise creates the release with assets. v0.7.0
  ships clean assets out of the box; older releases need manual
  asset upload if desired.

### Workspace

- Workspace, vscode-rivet, and npm root package versions bumped to
  0.7.0. Platform packages stay on the release-npm.yml override
  path.

### Known issues

- **v0.5.0 / v0.5.1 / v0.6.0 release pages have no binary assets.**
  The Release workflow doesn't have `workflow_dispatch`, so
  re-running on those tags isn't possible without a manual
  `gh release upload`. Tracked as a follow-up; v0.7.0 onward is
  unaffected.

## [0.6.0] — 2026-04-29

Theme: schema migration + cited-source faithfulness. Two marquee
features landing together — both surfaced during the post-0.5.0
fresh-user dogfood (#236, #237).

### Added

- **`rivet schema migrate <target-preset>`** — git-rebase-style preset/
  version migration with snapshot/abort. Phase 1 ships the diff engine
  + plan/apply/abort/status/finish. Three change classes (mechanical,
  decidable-with-policy, conflict). Mechanical-only auto-applied;
  conflicts bail loudly (Phase 2 will add merge-conflict-style markers
  + `--continue` / `--skip`). Storage layout under `.rivet/migrations/
  <ts>-<src>-to-<tgt>/` with full pre-migration snapshot, manifest,
  state file. One canned recipe ships:
  `schemas/migrations/dev-to-aspice.yaml` covering type renames
  (`requirement` -> `sw-req`, `feature` -> `sw-arch-component`),
  link-type renames (`satisfies` -> `derives-from`), and policy
  declarations (`unmapped-fields: keep-as-orphan`). 8 unit tests
  + 5 integration tests covering apply, abort byte-symmetry, and
  roundtrip. `rivet docs schema-migrate` documents the state machine
  and recipe format. (#238 / issue #236)

- **`cited-source` typed schema field** — first-class affordance for
  artifacts citing external sources. Field shape:
  `{ uri, kind: file|url|github|oslc|reqif|polarion, sha256, last-checked }`.
  Phase 1 ships the `kind: file` backend: `rivet validate`
  re-reads cited files, recomputes sha256, emits a new
  `cited-source-drift` diagnostic on mismatch (severity Warning by
  default, Error with `--strict-cited-sources`). URI scheme allowlist
  enforced at validation time to mitigate exfiltration / SSRF surface.
  New `rivet check sources` subcommand walks every cited-source and
  surfaces drift; `--update` interactively refreshes hashes,
  `--update --apply` batch-updates. The `dev` preset's `requirement`
  type opts in first; other presets adopt incrementally via overlay.
  `rivet docs schema-cited-sources` documents per-kind backend
  behaviour, the `last-checked` semantics, and the security model.
  (#239 / issue #237)

  Phase 2 backends (`url`, `github`, `oslc`, `reqif`, `polarion`)
  are deferred. Phase 3 LLM-judge layer documented as opt-in
  `Severity::Info` future work; *not* shipped here. The cited paper
  (arXiv 2604.19459) is explicitly *not* the motivation — it studies
  formal-proof faithfulness, not prose-to-prose comparison;
  RAG-grounding (FActScore, FaithEval) is the right literature for
  the LLM-judge path if/when it materializes.

### Workspace

- Workspace, vscode-rivet, and npm root package versions bumped to
  0.6.0. Platform packages stay on the release-npm.yml override path.

### Verified

- cargo check, cargo clippy --workspace -- -D warnings,
  cargo test -p rivet-cli (passes including new migrate + cited-source
  integration tests),
- `rivet schema migrate aspice` (plan + apply on a fresh `dev`
  project) returns PASS,
- `rivet validate` on a `cited-source: { kind: file, ... }` fixture
  catches drift after the underlying file changes,
- `rivet check sources --update --apply` restores PASS state.

## [0.5.1] — 2026-04-28

Theme: post-0.5.0 first-contact polish. Three fresh-user dogfood passes
(plus three parallel scenario-based ones — safety engineer / STPA,
compliance lead / Polarion-import, AI integrator / MCP) surfaced two
real bugs and one big doc gap. All three are fixed here.

### Fixed

- **`rivet init --preset aspice` seed now validates clean** (#233).
  Two bugs in the shipped aspice preset: the `common` schema registers
  `allocated-to` with `inverse: allocated-from` but never declares
  `allocated-from` as a forward token, so the seed's
  `sw-arch-component -> allocated-from -> sw-req` link was rejected.
  And the seed's `system-req` had no `derives-from` target, so the
  `sys2-derives-from-sys1` rule failed on the first
  `rivet validate` post-init. Now: `aspice` declares `allocated-from`
  as a forward link-type, and the seed grows a `stakeholder-req`
  V-model root with the `system-req -> derives-from -> stakeholder-req`
  link wired up. `rivet init --preset aspice && rivet validate`
  now returns `Result: PASS (0 warnings)`.

### Added

- **`rivet mcp --list-tools` and `rivet mcp --probe`** (#231). Two
  new flags for MCP discoverability — Scenario-C dogfood found that
  AI integrators wiring rivet's MCP server into a custom client burned
  ~30 minutes on JSON-RPC framing and writing throwaway requests just
  to enumerate the tool catalog.
  - `--list-tools` walks the registered tool router and prints the
    catalog (15 tools today). Default output is a human table;
    `--format json` emits the JSON-RPC `tools/list` payload exactly
    as the wire server would. Does not start the server.
  - `--probe` runs the in-process equivalent of
    `tools/call rivet_list` (no args) against the current project and
    prints the decoded `result.content[0].text` payload — same envelope
    a real MCP client would observe — without spinning up stdio.
  - Both reuse the same handlers the wire server dispatches to, so
    output cannot drift from a real session.
- **`rivet docs mcp` embedded topic** (#231). New ~1400-word doc
  covering: line-delimited JSON-RPC framing (NOT LSP-style
  Content-Length), the 3-message handshake (`initialize` ->
  `notifications/initialized` -> `tools/list`/`tools/call`), the
  full 15-tool catalog with input-schema summaries, the
  `result.content[0].text` envelope gotcha (tool results arrive as a
  stringified JSON document, not a structured object), the
  `rivet_reload`-after-mutation convention, and copy-pasteable
  smoke-test recipes.

### Changed

- **Quickstart rewrite for fresh-user clarity** (#230). Two clean-room
  dogfood passes plus three parallel scenario-based passes (safety
  engineer / STPA, compliance / Polarion-import / ASPICE overlay,
  AI integrator / MCP) surfaced six concrete issues that confuse a
  real first-contact user, all fixed here. Highlights:
  - New "What is rivet?" preamble (typed YAML + schema + graph + four
    interfaces; DOORS/Polarion/Jira analogy) so readers don't have to
    assemble the mental model by osmosis.
  - Step 2 now branches on preset choice: for `dev`, the seed is a
    placeholder (write your own in step 3); for `stpa`/`aspice`/etc.,
    the seed is a worked example in domain vocabulary — read it,
    skip step 3, jump to step 4.
  - Step 3's `rm artifacts/requirements.yaml` is gated to `dev` only
    so non-`dev` seed files aren't accidentally nuked.
  - Step 7's Python oracle uses the actual JSON key (`errors`, not
    `error_count`); a real broken link now exits 1.
  - Step 9 replaces the Mythos red-team scaffold reference (out of
    scope for first contact) with "add a living document" using
    markdown frontmatter + `{{stats}}` / `{{coverage}}` /
    `[[REQ-001]]` embeds + an explicit `rivet serve` restart oracle.
  - New "Existing-repo bring-up" appendix: explicit `rivet init`
    non-destructiveness contract, complete copy-pasteable ASPICE
    `sw-req` overlay (with `polarion_id` / `polarion_status` / `asil`
    additions and the required `derived-from` link-field with
    target-types verbatim from `rivet schema show`), and the
    `sw-req -> system-req -> stakeholder-req` stub-parent chain
    explained.
  - New "Common gotchas" appendix G.1 - G.7: LSP overlay blindness,
    overlay merge field-drop, forward/inverse link-type direction,
    doc vs artifact refs, `imported-stub` honesty, lifecycle severity
    scaling intent, `rivet schema show` preset locality.
  - Wall-time wins (round 3 dogfood vs round 1): STPA bring-up went
    from 13 min to 36 sec; Polarion -> ASPICE overlay went from 7 min
    to 3.8 min.

Workspace, vscode-rivet, and npm root package versions bumped to
0.5.1. Platform packages stay on the release-npm.yml override path.

Verified: cargo check, cargo clippy --workspace -- -D warnings,
cargo test -p rivet-cli, `rivet init --preset aspice && rivet validate`
returns PASS, `rivet docs mcp` prints the new topic,
`rivet mcp --list-tools` produces a 15-tool catalog,
`rivet mcp --probe` returns artifacts.

## [0.5.0] — 2026-04-27

Theme: oracle-gated agent pipelines + restored formal-method backstops +
mutation testing as a hard signal. The agent-first pillar (CLI + MCP +
LSP) now has a documented oracle-driven workflow (Mythos slop-hunt), an
external-coverage consumer (witness coverage), and a 16-shard mutation
matrix that surfaced and killed ~125 surviving mutants across the core
crate. Verus and Rocq verification jobs are fully restored, the
dashboard's variant scoping is coherent across all eight relevant
handlers, and `rivet docs check` no longer silently passes on
non-rivet markdown that drifted into a scanned directory.

### Added

- **README rewrite + `rivet quickstart`** — new oracle-gated 10-step
  walk-through (`rivet docs quickstart` or the `rivet quickstart`
  alias). Each step has a deterministic oracle command + expected
  output so an AI agent can follow the doc autonomously. README now
  leads with the three-pillar synthesis (typed atoms, oracle-gated
  agents, agent-first form factor) instead of a feature list.
- **Mythos slop-hunt agent pipeline** — `scripts/mythos/{rank,discover,validate,emit}.md`
  + `HOWTO.md`. Four-prompt audit adapted from Anthropic's red-team
  scaffold. Hunts dead code, duplicate parsers, and untraceable
  modules. Excision-primary / trace-interpretive oracle. (#205)
- **Agent-pipelines schema block** — `agent-pipelines:` per-schema
  declaration of which oracles apply, how to rank gaps, and what
  closure routing applies. Surfaced through `rivet pipelines list` /
  `rivet pipelines show` / `rivet close-gaps`. (#205)
- **CoverageStore** — typed witness-coverage consumer for external
  coverage-evidence files. Lets `rivet validate` and `rivet coverage`
  ingest tarpaulin/llvm-cov-style evidence as first-class artifacts
  with module digests, run metadata, and per-module summaries. (#208)
- **Variant scoping for 8 dashboard handlers** —
  `?variant=<name>` query parameter is now honoured uniformly across
  `/artifacts`, `/coverage`, `/stpa`, `/matrix`, `/stats`, `/graph`,
  `/source`, and `/diagnostics`. Closes the incoherence flagged in the
  PR #215 audit. (#223)
- **Docs warn-or-allowlist** — `rivet docs check` now surfaces non-rivet
  markdown files that drifted into a scanned directory under
  `rivet.yaml: docs:`. Default is `warn`; `rivet.yaml:
  docs-check.allowlist` flips specific paths back to silent. Resolves
  Task #56 — files like vendor docs no longer break the gate but no
  longer hide either. (#224)
- **10 new Playwright rendering-invariant tests** — coverage of the
  full route surface, with explicit `.svg-viewer` wrap pins, mermaid
  inline-render assertions, and graph-route timeouts validated. (#215)

### Changed

- **Mutation testing — 16-shard `rivet-core` matrix, 30 s timeout** —
  CI now shards the rivet-core mutation run across 16 jobs with a 30 s
  per-mutant timeout (down from 90 s). The shard reduction surfaced
  ~125 previously-untested mutants; PR #218 + #221 added ~64 new tests
  to kill them across `embed`, `reqif`, `validate`, `commits`,
  `coverage_evidence`, `compliance`, `convergence`, `links`, and
  `store`. Net effect: mutation run is faster *and* the kill rate is
  higher. (#218, #221)
- **Verus verification fully restored** — corrected `vstd` lemma paths
  after upstream rename, replaced `matches!` macros with `is`
  operators, fixed `lemma_div_multiples_vanish` invocation, added
  `#[trigger]` annotations to backlink-symmetry / reachable-in
  quantifiers, eliminated mid-quantifier in multi-step reachable case,
  cast nat→int in `lemma_div_is_ordered`. 15 specs proven. (#212)
- **Rocq proofs fully restored** — restored `Validation.v` import,
  replaced every `Admitted.` with a real proof. Schema and validation
  semantics now machine-checked end-to-end. (#210)
<!-- rivet-docs-check: ignore UNKNOWN-999 -->
- **Serve middleware preserves response status** —
  `wrap_full_page` was unconditionally rewriting downstream
  4xx/5xx responses to 200. Status is now preserved through the
  full-page wrapper so `/artifacts/UNKNOWN-999` correctly returns
  HTTP 404, etc. (#213)
- **Dashboard `/embed/*` route mounting** — moved under `Router::nest`
  so the embed routes inherit the same middleware stack as the rest of
  the dashboard (auth, layout-wrap exclusion, CSP). (#218)

### Fixed

- **Playwright suite green (384 passed)** — closed the remaining 8
  dashboard test failures (description-mermaid wrap, graph-render
  timeout, source-browser cross-reference, doc-linkage reverse index,
  variant-banner persistence). (#211, #213, #215, #217, #220)
- **Graph-route per-test timeout** — bumped 30 s → 60 s for slow CI
  runners; the layout engine occasionally exceeded the old budget on
  the larger test fixture. (#214)
- **`cargo fmt` drift** in mutation-test additions cleaned up. (#219)
- **CI**: Kani PR-smoke wiring, mutation shard config, Verus log
  upload. (#209)

### Tests

- **+10 Playwright rendering-invariant tests** — pin the
  `.svg-viewer` wrap, mermaid inline rendering, and graph-route
  timeouts. (#215)
- **+~64 rivet-core unit tests** killing surviving mutants across
  `embed`, `reqif`, `validate`, `commits`, `coverage_evidence`,
  `compliance`, `convergence`, `links`, `store`. (#218, #221)
- **CoverageStore unit + integration tests** — round-trip + summary
  invariants on witness coverage. (#208)

### Distribution

- **Workspace version bump** to `0.5.0` in `Cargo.toml`. The
  `rivet-cli`, `rivet-core`, and `etch` crates inherit via
  `version.workspace = true`.
- **VS Code extension** `vscode-rivet/package.json` bumped to `0.5.0`.
- **npm root package** `@pulseengine/rivet` bumped to `0.5.0`. Platform
  package versions are filled in by the `release-npm.yml` workflow on
  tag.

### Status (v0.5.x in flight)

- **Variant tooling** — six open product questions tracked in
  `.rivet/mythos/variant-matrix-design.md` (matrix emission, t-wise
  sampling, attribute-schema scope, audit cardinality, CLI
  ergonomics, dashboard interplay).
- **Formal-method gaps** — three documented gaps in Verus coverage
  (variant solver completeness, salsa incremental fixpoint, ReqIF
  round-trip). The larger gale-style differential-testing bar is
  a follow-up release item.

## [0.4.3] — 2026-04-23

### `rivet variant` — build-system query surface and solve debugger

Three new subcommands complete the variant-scoped CLI surface
(`REQ-046`). Feature models can now carry typed `attributes:` per
feature, round-tripped through `solve()` and emitted into seven
different build systems — the same one variant YAML can configure
Cargo, CMake, Bazel, a C/C++ header, Make, shell env, or structured
JSON without divergent hand-written shims.

- `rivet variant features --format {json,env,cargo,cmake,cpp-header,bazel,make}`
  emits every effective feature plus its `attributes:` entries with long,
  namespaced identifiers (`RIVET_FEATURE_*`, `RIVET_ATTR_*`). Every format
  is **loud on failure** — a variant that violates a constraint exits
  non-zero with the violation list, never a partial emission.
  Non-scalar attribute values (lists/maps) only serialise through
  `--format json`; build-system formatters return `Error::Schema` rather
  than invent a silent flattening convention.

- `rivet variant value FEATURE` — shell-friendly single-feature probe with
  exit codes `0` (selected), `1` (unselected), `2` (unknown feature or
  variant fails to solve). Designed for `if rivet variant value … ; then …`.

- `rivet variant attr FEATURE KEY` — print one attribute value. Scalars
  print bare; list/map values print as JSON so shells can parse
  structurally.

- `rivet variant explain [FEATURE]` — dev/debug UX for "why did my
  variant pick/skip feature X?". Full audit mode prints every effective
  feature with its origin (`selected` / `mandatory` / `implied by <X>` /
  `allowed`), plus the unselected set and the full constraint list.
  Single-feature focus mode zooms on one feature and lists every
  constraint that mentions it.

Feature models gained an `attributes:` key per feature, parsed as
`BTreeMap<String, serde_yaml::Value>`. The shipped
`examples/variant/feature-model.yaml` now carries realistic metadata
(`asil-numeric`, `compliance`, `locale`) so the worked examples in
`docs/getting-started.md` run against the fixture and produce the
documented output.

Test coverage: 11 unit tests in `rivet_core::variant_emit::tests` for
per-format rendering, 15 integration tests in
`rivet-cli/tests/variant_emit.rs` for CLI end-to-end, exit-code
contract, loud-on-failure path, and the realistic-example smoke across
all seven formats.

### S-expression follow-ups

- `(> (count <scope>) N)` now lowers to a new `CountCompare` expr
  variant that evaluates the count against the store once and compares
  to an integer threshold. Previously the audit documented `(count …)`
  as "meant for numeric comparisons" but no lowering existed — you
  could only use it as a standalone predicate. Every comparison operator
  (`>`, `<`, `>=`, `<=`, `=`, `!=`) now accepts a `(count …)` LHS with
  an integer RHS.

- `(matches <field> "<regex>")` validates the regex at lower time
  instead of silently returning `false` at runtime on malformed
  patterns. Closes the "mysterious empty result" footgun — typing
  `(matches id "[")` used to match nothing and cost debug time; now it
  produces a parse error with the compiler's message. Non-literal
  patterns (rare; from field interpolation) still use the runtime-lenient
  path.

- `docs/getting-started.md` gains dedicated sections for count
  comparisons and regex validation, plus a note that dotted accessors
  like `links.satisfies.target` are not supported — use the purpose-built
  `linked-by` / `linked-from` / `linked-to` / `links-count` predicates.

### Rivet Delta CI action — SVG render for email/mobile

`rivet-delta.yml` workflow now pre-renders the summary Mermaid diagram
to SVG and pushes it to an orphan `rivet-delta-renders` branch, so email
notifications and the GitHub mobile app show the diagram inline instead
of a `<mermaid>` text block that nothing except the web UI can render.
Classification-priority ordering in `scripts/diff-to-markdown.mjs` is
also fixed so multi-label changes (`breaking` + `additive` → `breaking`)
pick the most severe.

### Stamp command

- `rivet stamp all --missing-provenance` filter now correctly checks the
  first-class `provenance:` struct field (previously it looked for a
  `provenance` entry in generic `fields:` and was therefore a no-op).
- `set_provenance` no longer aborts the whole batch on a single
  CST-invisible artifact; it warns and skips that one artifact and
  continues.

### Safety-Critical Rust Consortium (SCRC) clippy escalation — Phase 1

Follow-up to the v0.4.2 commitment recorded in `DD-058`. The full
restriction-lint family is now declared at `warn` in
`[workspace.lints.clippy]`; new call sites in any workspace crate that
trip one of these lints will surface in CI. The 5,204 pre-existing
violations across 95 files are grandfathered in via file-scope
`#![allow(...)]` annotations, each stamped with a `SAFETY-REVIEW`
rationale tying back to `DD-058`. See `artifacts/v043-artifacts.yaml`
(`DD-059`) for the per-lint disposition and follow-on plan.

Lints now declared workspace-wide (all at `warn` with per-site opt-in
allow blocks):

- `unwrap_used`, `expect_used`
- `indexing_slicing`, `arithmetic_side_effects`
- `as_conversions`, `cast_possible_truncation`, `cast_sign_loss`
- `wildcard_enum_match_arm`, `match_wildcard_for_single_variants`
- `panic`, `todo`, `unimplemented`, `dbg_macro`
- `print_stdout`, `print_stderr`

`cargo clippy --all-targets --workspace -- -D warnings` exits 0.
`cargo test --workspace` stays green (all 36 test binaries pass).
`rivet docs check` stays PASS.

Phase 2 (tracked as DD-060) will walk the grandfathered file-scope
allows and either rewrite them to non-lint form or replace them with
per-site `#[allow(...)]` annotations carrying inline rationales.

## [0.4.2] — 2026-04-23

<!-- rivet-docs-check: ignore SEC-AS-001 -->

This release closes 18 silent-accept findings discovered through dogfooding
plus a customer bug-hunt pass. Theme: every place where invalid input used
to silently succeed now surfaces a typed error or warning. Most are tiny
behavioural changes; the cumulative effect is a much louder pipeline.

### Correctness fixes (silent-accept antipattern)

- **Required-link cardinality silently passed on flow-style YAML** —
  `links: [{type: X, target: Y}]` parsed without error but the cardinality
  counter saw zero, so a "required" link could be entirely absent and
  `rivet validate` still returned PASS. Same hole for the named-field form
  `targets: [SEC-AS-001]` derived from a schema's `link-fields[].name`. Both
  shapes now produce identical `Vec<Link>` and the cardinality counter sees
  them. (issue #3)
- **Schema link-fields referencing undeclared link types** were emitted as
  `Warning` from `rivet validate` (overall result still PASS) and silently
  tolerated at schema load. Now `Error` with one diagnostic per
  `(artifact, link-type)` pair, plus a new `Schema::validate_consistency()`
  for fail-fast load-time checks. (issue #1)
- **`{{group:TYPE:FIELD}}` two-arg form** discarded the second arg, treating
  the type name as the field — every artifact bucketed into `"unset"`.
- **`{{query (...) :limit 10}}`** colon-prefixed options were silently
  dropped because the parser only recognised `key=value`. Now rejected with
  a hint pointing to the correct syntax. New `fields=id,title,asil` option
  customises columns.
- **`{{coverage:typo-rule}} / {{matrix:UnknownType:Y}} / {{diagnostics:warnings}}`**
  all rendered blank or all-results when given typo'd arguments. Each now
  errors with a list of valid values.
- **Standalone `{{artifact|links|table:…}}` on its own line** wrapped in
  `<p>` producing invalid HTML nesting. Block-level embeds now emit
  directly.
- **`#[serde(deny_unknown_fields)]`** added to every schema-author struct
  (`SchemaFile`, `SchemaMetadata`, `ArtifactTypeDef`, `FieldDef`,
  `LinkFieldDef`, `LinkTypeDef`, `TraceabilityRule`, `ConditionalRule`,
  `MistakeGuide`, `AlternateBacklink`) plus the artifact-level `Link` and
  `Provenance` structs. Typo'd YAML keys now error at load time instead of
  being silently dropped. New `LinkFieldDef.description` and
  `TraceabilityRule.alternate_backlinks` to surface fields the bundled
  schemas were already using.
- **YAML CST parser** now handles inline `# comments` on mapping lines —
  the LSP previously emitted `expected mapping key, found Some(Comment)`
  on every CI workflow file. (issue #6b)
- **`rivet docs check`** now honors `rivet.yaml` `docs:` paths instead of
  only scanning the top-level `docs/` directory; projects with
  `crates/*/docs` or `rivet/docs` layouts no longer get silently skipped.

### LSP

- **LSP resolves workspace schemas** — was reading from the launching
  process's CWD. User-extended schema files referenced via
  `rivet.yaml: schemas:` now load correctly. (issue #6a)

### Dashboard / UI

- **Artifact detail page** lists the documents that `[[ID]]`-reference it
  (reverse index — closes the loop on the existing forward `/doc-linkage`
  view).
- **Mermaid + AADL diagrams** on artifact detail and `schema/show` pages
  now wrap in `.svg-viewer` so they get the same zoom / fullscreen / popout
  toolbar as graph and doc-linkage views. Parity test in
  `diagram-viewer.spec.ts` pins the invariant.
- **Document headings** carry stable `id="…"` slugs so in-page TOC links
  and `#anchor` URLs navigate. (B1)
- **Variants in the dashboard** are now documented in `getting-started.md`
  and `what-is-rivet.md`. The auto-discovery convention, sidebar entry,
  header dropdown and `/variants` overview are spelled out.

### Documentation invariants

- **External-namespace exemption** for `ArtifactIdValidity`. Three layers
  to escape the `[A-Z]+-NNN`-pattern check when the prose legitimately
  references external IDs (Jira, Polarion, hazard catalogs):
  - `rivet.yaml: docs-check.external-namespaces: [GNV, GNR, HZO, UC]`
  - `rivet.yaml: docs-check.ignore-patterns: [<regex>]`
  - HTML-comment directives: `<!-- rivet-docs-check: ignore GNV-396 -->`
    or `<!-- rivet-docs-check: ignore-line -->`.
- **AGENTS.md template** now ships an `ignore SC-1 REQ-001 FEAT-042`
  directive so a fresh `rivet init && rivet docs check` doesn't fail on
  its own example IDs. (issue #2)
- **`AUDIT:` marker syntax** documented for the `ArtifactCounts`
  invariant.
- **`conditional-rules:` worked example** in `getting-started.md`.
- **`<!-- BEGIN/END rivet-managed -->` contract** documented for
  `rivet init --agents`. Content outside the markers is preserved across
  regeneration.

### CLI

- **`rivet stamp` batch flags**: `--type PATTERN` (glob or exact type),
  `--changed-since REF` (git-aware), `--missing-provenance`. No more
  `xargs` loops to stamp a batch of artifacts. (issue #4)
- **`rivet init --agents --force-regen`** now requires `--yes` to confirm
  the destructive overwrite. The flag was previously one accidental
  trigger away from destroying a hand-written AGENTS.md.
- **`rivet embed artifact:X / links:X / table:T:F`** error message now
  explains why the embed only renders inside markdown documents instead
  of the cryptic "handled inline" string.

### Looking ahead — Safety-Critical Rust roadmap

The next planned release will start a workspace-wide clippy lint
escalation aligned with the Safety-Critical Rust Consortium guidelines:
`unwrap_used`, `expect_used`, `indexing_slicing`,
`wildcard_enum_match_arm`, `as_conversions`, `arithmetic_side_effects`,
and `print_stdout` / `print_stderr` outside the CLI binary. Each lint
will be enabled at `warn` first with per-site `allow` annotations
carrying a `// SAFETY-REVIEW:` rationale, then escalated to `deny` once
the backlog is drained. A later release will raise the `rivet-core`
coverage gate from 40% → 70% and flip mutation testing to a hard gate.

The eight commits in this release already implement the SCRC pattern
"no silent acceptance of malformed input" empirically — the lint
escalation makes the same discipline mechanical.

## [0.4.1] — 2026-04-22

### Correctness fixes (HIGH)

- **`rivet variant check` silently passed on cross-tree constraint violations** — `(implies X (not Y))` with both selected returned `Ok` because the solver only propagated bare-feature consequents and never evaluated compound expressions. Added a generic `eval_constraint` pass after propagation with proper propositional semantics (#156)
- **`rivet validate` (salsa default mode) silently dropped AADL + external artifacts** — non-YAML adapter sources (`aadl`/`reqif`/`needs-json`/`wasm`) fell through a `log::debug!` in `run_salsa_validation`, so every link into them was a phantom broken-link. Users had to pass `--direct` to get correct results. New `ExtraArtifactSet` salsa input + `_with_extras` query variants; default and `--direct` modes now produce identical diagnostic counts (#157)

### Silent-accept bugs fixed (from Mythos discovery + YAML fuzzer)

- **`yaml_hir.rs`**: null/`~`/empty shorthand-link values no longer emit phantom `Link { target: "null" }` (#168)
- **`formats/generic.rs`**: `GenericFile` now rejects unknown top-level keys (`artifact:` typo → error instead of silent `Ok(vec![])`) (#168)
- **`coverage.rs`**: self-satisfying links (`DD-001 → DD-001`) no longer inflate coverage (#168)
- **`validate.rs` + `coverage.rs`**: empty `from_types`/`target_types` on `TraceabilityRule` unified to "match any" semantics — was contradictory between the two reports (#168)

### ReqIF fidelity (6 round-trip bugs)

- **Provenance** (`created-by`, `model`, `timestamp`, `reviewed-by`, `reviewed-timestamp`) now round-trips via `rivet:*` string attributes — was unconditionally dropped (#175)
- **Non-string `fields` values** encoded typed (bool/number/list/mapping) — was `format!("{:?}", …)` garbage (#175)
- **Tags** serialized as JSON array with comma/whitespace safety (#175)
- **CREATION-TIME** header stamped with ISO 8601 UTC — was hardcoded empty (#175)
- **`DATATYPE-DEFINITION-ENUMERATION`** emitted when schema declares `allowed-values:` (opt-in via `ReqIfAdapter::with_schema`) (#175)
- **Dangling `SPEC-RELATION` targets** rejected with `Error::Adapter` — was silent phantom-link creation (#175)

### New features

- **`rivet variant init <name>`** — scaffolds `feature-model.yaml` + `bindings.yaml` with commented starter config (#174)
- **`rivet variant check-all --model M --binding B`** — iterates every declared binding; exits 0 iff all pass (#174)
- **`rivet validate --fail-on <error|warning|info>`** — configurable exit-code gate (#177)
- **`rivet coverage --fail-under N`** — CI gate on overall coverage (#177)
- **`rivet query --sexpr "..."`** — CLI mirror of MCP `rivet_query` (#180)
- **`rivet docs embeds`** — lists every registered embed token with signature + example (#180)
- **`rivet docs check`** — 8-invariant doc-vs-reality release gate (required CI + release job) (#178)
- **`rivet schema list-json` / `get-json`** — JSON schemas for CLI outputs (`validate-output`, `stats-output`, `coverage-output`, `list-output`) (#177)
- **Serve dashboard: variant selector + `/variants` overview + per-route filtering** — `?variant=<name>` on `/artifacts`, `/coverage`, `/stpa`, `/matrix`, `/stats`. Banner when filter active. (#179)
- **Embeds**: `{{query:(sexpr)}}`, `{{stats:type:NAME}}`, `{{group:FIELD}}` (#180)
- **Mermaid renders inline** in artifact descriptions (pulldown-cmark event-mapper) (#180)
- **Managed-section markers** for `rivet init --agents` — AGENTS.md/CLAUDE.md regen preserves content between `<!-- BEGIN rivet-managed -->` markers; `--migrate` and `--force-regen` flags for existing files (#167)

### Distribution

- **npm**: `@pulseengine/rivet` with per-platform `optionalDependencies` (linux x64/arm64, darwin x64/arm64, win32 x64). Publishes on tag with `NPM_TOKEN`. Enables `npx @pulseengine/rivet mcp` for Claude Code MCP integration (#166)
- **VS Code extension**: VSIX now attached to every GitHub Release; Marketplace publish wired correctly (previous `release-results` dependency pointed at a non-existent job in a different workflow — that's why the extension never shipped to Marketplace before) (#163)

### Developer ergonomics

- **Pre-commit hook**: marker discovery (walks up for `rivet.yaml`) — survives `rivet.yaml` relocation (#174)
- **`FilterError` messages**: semantic notes ("expected s-expression form: `(implies A B)`; got infix") on common user-error shapes (#174)
- **`rivet variant solve` output**: distinguishes `UserSelected` / `Mandatory` / `ImpliedBy(name)` / `Allowed` origins (#174)
- **Search URL persistence**: Cmd+K overlay now pushes `?cmdk=<q>` via `history.replaceState`, reload preserves (#159)

### Documentation

- `docs/what-is-rivet.md` — positioning doc in the v0.1.0 blog cadence (Problem → Answer → Evidence per use-case). README intro rewritten (#172)
- `docs/design/doc-reality-audit.md` — one-time register of 28 doc-vs-reality mismatches (#171)
- `docs/design/ai-evidence-trend-research.md` — competitive landscape; top-3 parallels (pharaoh, Continue.dev, SpecStory); EU AI Act / ISO/IEC 42001 / safety-standards update drivers (#173)
- `docs/design/ai-safety-cyber-hitl.md` — "AI proposes, qualified human owns judgment" frame + 4-point HITL contract + FAQ (#176)
- `docs/design/iso26262-artifact-mapping.md` — gap register (32.5% EXACT / 42.5% APPROX / 25% ABSENT) (#164)
- `docs/design/polarion-reqif-fidelity.md` — field-by-field fidelity for Polarion REST vs ReqIF paths (#169)
- `docs/design/sexpr-artifact-format.md` — Option-A-through-D cost analysis for s-expr as second format (#162)
- `docs/design/cli-gaps-2026-04.md` — 5 missing CLI features + ranked backlog (#161)
- `docs/design/release-channels.md` — npm/brew/cargo/docker/Marketplace distribution plan (#166)
- `docs/feature-model-schema.md` + `docs/feature-model-bindings.md` — feature-model YAML reference (#174)

### Testing

- **YAML footgun fuzzer**: 3 libfuzzer targets + `oracle_smoke` harness. 5 empirical silent-accept bugs found on the v0.4.0 corpus before fixes landed (#160)
- **Docs-check gate** now required on every PR + release tag (#178)

### Dependencies
- `rustls-webpki 0.103.12` (RUSTSEC-2026-0098 / 2026-0099); `thin_vec` UAF (RUSTSEC-2026-0103) ignored via deny.toml (transitive via `salsa 0.26.0`, no direct use)

## [0.4.0] — 2026-04-19

### Features

- **Verification pyramid** — STPA-Sec test suite (16 tests), differential YAML parsing (rowan vs serde_yaml), operation-sequence property tests, Kani BMC expanded from 15 to 27 harnesses covering the core public API, Verus/Rocq jobs wired into CI via Bazel (#150)
- **Variant / Product-Line Engineering** — feature-model schema, constraint solver, `rivet variant check/list/solve`, s-expression query language with forall/exists quantifiers and reachable graph traversal
- **Zola static-site export** — multi-project filtered export with `--prefix` namespacing, wiki-link resolution, JSON data files, TOML escaping
- **Sphinx-needs JSON import adapter** — migration path from sphinx-needs projects
- **LSP code actions** — quick-fix for missing-link diagnostics
- **MCP CRUD + integration tests** — query, modify, link, unlink, remove
- **AI-in-the-loop STPA + security analysis**
- **`rivet validate --variant`** — variant-scoped validation
- **EU AI Act runtime evidence**

### Fixes

- **STPA extraction** — suffix-based UCA discovery (e.g. `*-ucas` sections) and nested `control-actions` inside controllers; previously 0 control-action artifacts on real STPA projects, now extracted correctly (#150)
- **`rivet-core` unwrap hardening** — 12 production `unwrap()` sites replaced with safe `let Some(_) = _ else` patterns in validate, matrix, diff, mutate
- **Zola export** — TOML escaping, title fallback, date handling, mermaid block rendering
- **Playwright regressions** — coverage-view strict-mode violation, control-action title assumptions, `/graph` timeout handling (#151)
- **Deps** — rustls-webpki 0.103.12 (patches RUSTSEC-2026-0098 / -0099) (#151)
- **Clippy** — junit.rs `collapsible-match` from Rust 1.95 (#151)
- **Tool qualification** — STPA, requirements, MCP audit, regex bounds, `export --clean`, import verification

### Testing

- **27 Kani BMC harnesses** — up from 15, covering commit parsing, artifact IDs/ranges, trailer parsing, store upsert, diff, validation guards, markdown render, HTML strip
- **Differential YAML parser tests** — 6 tests comparing the rowan parser against serde_yaml for equivalence
- **Proptest operation sequences** — 3 tests fuzzing random insert/upsert/validate sequences against store invariants
- **Dual-crate mutation testing** — rivet-cli now covered alongside rivet-core, 40-minute CI timeout

### CI

- **Kani job enabled** — previously commented out
- **Verus + Rocq jobs** — added via Bazel (marked `continue-on-error: true` pending toolchain stabilization)
- **CLI mutation testing** — added alongside core

## [0.2.0] — 2026-03-21

### Features

- **LSP server** (`rivet lsp`) — language server with diagnostics, hover, go-to-definition, and completion for artifact YAML files; re-validates on file save (#58, #60, #61)
- **Baseline-scoped validation** — `--baseline v0.1.0` flag on validate, list, stats, coverage, export scopes to named artifact sets (#58)
- **STPA-Sec security analysis** — 31 adversarial threat artifacts (5 losses, 6 hazards, 6 constraints, 7 UCAs, 7 scenarios) with dashboard section (#45)
- **Eclipse SCORE schema** — 40+ artifact types mapping the SCORE metamodel for safety-critical automotive/embedded development (#61)
- **Self-contained binary** — HTMX, Mermaid, and Google Fonts bundled via `include_str!`; no CDN dependencies (#45)
- **Dashboard filter/sort/pagination** — `?types=`, `?q=`, `?sort=`, `?dir=`, `?per_page=`, `?page=` on `/artifacts` and `/stpa` (#52)
- **AADL compound graph layout** — nested `aadl-component` containers rendered via Etch compound layout engine (#45)
- **HTML export: STPA + graph pages** — static STPA hierarchy and SVG traceability graph in export output (#45)
- **Document-to-document references** — `[[DOC-ID]]` in document bodies resolves to `.doc-ref` links (#45)
- **`rivet init --agents`** — generates project-aware AGENTS.md (universal AI agent instruction standard, 25+ tools) (#59)
- **`rivet batch`** — atomic multi-mutation files for bulk artifact operations (#43)
- **`rivet add --link`** — add links inline when creating artifacts (#42)
- **`--format json` on validate and coverage** — machine-readable output for all query commands (#43)
- **Cross-repo fixes** — `rivet link` with externals, `--skip-external-validation`, `rivet sync --local` (#45)
- **Reusable UI components** — ViewParams, FilterBar, Pagination, SortableTable extracted to `components.rs` (#56)
- **Startup update check** — non-blocking background thread checks GitHub releases once per 24h (#56)
- **8 new ARCH components** — phase-3 requirements now have architecture allocation (#56)
- **WASM stubs in build.rs** — `--features embed-wasm` removed; build.rs generates stubs automatically (#50)
- **Etch rendering** — port-aware layout, orthogonal routing, interactive HTML, SVG edge render order fixes (#37, #53, #55)

### Security

- **Mermaid `securityLevel: strict`** — prevents XSS via crafted Mermaid diagrams (#61)
- **SSC-3: localhost default** — dashboard binds to 127.0.0.1 by default, warns on 0.0.0.0 (#52)
- **SSC-6: YAML document-size limit** — 10 MB limit in generic and STPA adapters prevents DoS (#52)
- **CSP `font-src data:`** — allows base64-embedded fonts without CSP violations (#47)
- **HTML escaping** — wiki-link IDs, source file refs, results view fields all properly escaped (#61)
- **WASM graceful fallback** — HEAD probe, no console error spam when spar WASM unavailable (#48, #49)

### Performance

- **7.8x store insert speedup** — O(n²) `contains()` → O(1) direct insert (#58)
- **Regex pre-compilation** — conditional validation rules compile regex once, not per-artifact (#58)
- **Zero-copy field reads** — `Cow<str>` for `get_field_value` eliminates unnecessary clones (#58)
- **Cached diagnostics** — `page_layout()` uses cached results instead of recomputing per page view (#61)

### Testing

- **235+ Playwright E2E tests** across 22 spec files covering all routes (#45, #51, #54, #62)
- **Playwright CI job** — runs after unit tests, builds release binary, installs Chromium (#45)
- **Audit regression tests** — 17 tests for security, performance, edge cases, consistency (#62)
- **Mutation testing** — 0 missed mutants in rivet-core (#63)
- **Coverage fixes** — 27 new tests for store, schema, model patch coverage (#60)
- **324 `// rivet: verifies` markers** across 22 source files for test scanner (#52)

### Fixes

- **Navigation `href="#"` eliminated** — all 65 occurrences replaced with real paths (#46)
- **`/assets/*` excluded from layout middleware** — HTMX/Mermaid JS served correctly (#47)
- **Print button** — `new URL()` replaced with string concat, mermaid.js added to print layout (#51, #57)
- **UTF-8 string slicing** — `&title[..26]` → `chars().take(26)` prevents panic on multi-byte chars (#61)
- **Serve integration test timeout** — 5s → 15s for slow CI runners (#45)

### V-Model & Traceability

- **0 lifecycle coverage gaps** — DD-036–039, FEAT-064–065, TEST-011–015 close all holes
- **3 structural gaps closed** — REQ-003 → FEAT-016, REQ-009 → FEAT-014, REQ-022 → DD-039
- **447 artifacts**, validate PASS, 0 warnings

### Infrastructure

- **7 stale branches deleted** — clean branch list (main, gh-pages only)
- **Pre-commit config** — large asset exclusion for mermaid.min.js and fonts.css

## [0.1.0] — 2026-03-14

Initial release. See git history for details.
