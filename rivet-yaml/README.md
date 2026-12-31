# rivet-yaml

rivet's own YAML stack: a lossless concrete syntax tree, a serde
deserializer over it, a `Value` model, and an emitter that follows libyaml's
scalar-style rules. It replaced `serde_yaml`, which was archived upstream
(RUSTSEC-2024-0449), and it reads every artifact file rivet loads.

## Depending on it

`rivet-yaml` is not on crates.io yet: publishing is blocked on the upstream
`rowan` crate being Miri-clean (#1099). Depend on it as a git dependency at a
release tag:

```toml
[dependencies]
rivet-yaml = { git = "https://github.com/pulseengine/rivet", tag = "v0.41.0" }
```

```rust
let value: rivet_yaml::Value = rivet_yaml::from_str("a: 1\nb: [x, y]\n")?;
let text = rivet_yaml::to_string(&value)?;
```

The API mirrors `serde_yaml` 0.9.34 (`from_str`, `to_string`, `Value`,
`Mapping`, `Number`), so moving a call site over is a path rename.

## Supported subset

`from_str` reads exactly one YAML document. What it does with the rest of
YAML 1.2:

rivet-yaml is compared with `saphyr-parser` and libyaml on real and generated
files. Every difference found so far is fixed or listed here.

| Construct | Behavior |
|---|---|
| Block and flow mappings and sequences | read |
| Plain, single-quoted and double-quoted scalars | read |
| Block scalars (`\|` and `>`, with chomping and indent indicators) | read |
| Anchors and aliases (`&a`, `*a`) | expanded in place, under a copy cap of 1,000,000 nodes and 16,000,000 bytes of text; a document that would expand past either is an error |
| Tags (`!t`, `!!str`) | refused with a line and column |
| Explicit and complex keys (`? a`, `? [a]`), in block and flow collections | refused |
| Multi-document streams (`---` after content) | refused, not silently truncated |
| Directives (`%YAML 1.2`, `%TAG`), also when only one document follows | refused |
| A carriage return without a line feed (YAML breaks a line there) | refused |
| Duplicate keys in one mapping | refused, naming the key |
| A flow collection that closes at its parent's column or has an entry indented by a tab, and a lone `-` in one (`waitFor: [-]`) | read, though YAML 1.2 forbids them: libyaml reads them the same way |
| Collections nested more than 128 deep | refused |
| An empty node with an anchor in a flow collection (`[a, &x]`) or as a key (`&x : 1`), and an alias as a key (`*a : 1`) | refused; `k: &x` alone reads as null |
| A wrapped plain scalar in which a quoted part holds ` #`, or in a flow collection a line starting with `\|`, `>` or `-` | refused: quote the whole value |
| A quoted scalar whose next line starts at column 0 | refused, also at the top level, where YAML allows it: a forgotten closing quote is the likelier cause |
| A top-level block scalar whose text starts at column 0, a node anchored inside `{ }` before its key (`{&a a: 1}`), a document that starts with `...`, and a second `...` at the end | refused, though YAML allows them |
| `[-]`, a wrapped line in a flow collection or in a nested item's quoted text (`- - "a` then ` b"`) indented no deeper than its parent, and `[&a` on the line before its key | read, though YAML forbids them |
| A plain key ending in `:` (`a:: b`) | refused: quote the key |
| `007`, `1e999` | read as text; YAML's core schema says integer 7 and infinity |
| Integers | read as i64 or u64 into an untyped `Value`; one outside -2^63 to 2^64-1 is an error naming the limit (a typed `i128`/`u128` field reads up to its own range). Quote it to keep it as text |
| Merge keys (`<<: *base`) | not expanded: `<<` is read as an ordinary key. `Value::apply_merge` does the YAML 1.1 merge when a caller wants it |

Input the parser cannot represent faithfully is meant to be an error. Some
invalid YAML is still accepted; the counts below show how much of the official
test suite that is.

### Scalars read into a `String` field

A `String` target takes a scalar's text, whatever type the scalar would have
on its own: `name: 1` reads as `"1"`, `name: true` as `"true"`, and a null
(`name: ~`, `name: null`, `name:`) as `"~"`, `"null"` or `""`. This is what
`serde_yaml` 0.9.34 does as well (#1354). A field that must tell null from
text should be `Option<String>`: the three null forms read as `None`, and a
quoted `'~'` reads as `Some("~")`. Typed targets (`bool`, integers, floats)
refuse a scalar of another type with a line and column.

The emitter (`to_string`) follows libyaml's scalar-style rules with
`serde_yaml`'s settings, so the files rivet writes are unchanged by the
migration.

## The oracle

The parser is checked against the official
[yaml-test-suite](https://github.com/yaml/yaml-test-suite), pinned at commit
`6e6c296ae9c9d2d5c4134b4b64d01b29ac19ff6f` (`data-2022-01-17`). CI checks it
out and `tests/yaml_test_suite.rs` runs it. With rivet-yaml 0.44.2 on
25 December 2026, of the suite's 402 cases (a case with no expected JSON is in
none of the counts below):

* 182 read exactly as the suite says;
* 74 valid cases are refused (the table above);
* 0 read silently wrong, which is the gate: a case the parser accepts must
  read as the suite says;
* of the cases that are invalid YAML, 90 are rejected and 4 are
  accepted on purpose; the test names each with its reason;
* 23 are multi-document (or empty) streams, none of which is ever read as one
  document.

It was also compared, in December 2026, with two independent parsers:
`saphyr-parser` 0.4.1 (YAML 1.2) and libyaml. 2036 YAML files of the
pulseengine repositories read the same, apart from two that rivet-yaml refuses
(a tag, a complex key). On generated inputs one value differs from what both
others read: a `|+` or `>+` scalar whose last line holds only spaces and has no
line break keeps one more line break, as the yaml-test-suite expects (cases
L24T/01 and JEF9/02). A block scalar at the end of input with no final line
break gets none, as in libyaml; saphyr adds one. The regression tests in
`src/de.rs` hold what the comparison found.

## Non-Rust consumers

A Python or Node repo cannot link the crate. The `rivet` binary prints any
YAML file as JSON through this parser, in any directory, with no
`rivet.yaml` needed:

```sh
rivet yaml to-json config.yml            # pretty-printed
rivet yaml to-json --compact config.yml  # one line
some-generator | rivet yaml to-json -    # stdin
```

* Mapping order is the document's order.
* Integer, float and bool mapping keys become their YAML text (`1`, `true`).
  A null or collection key is an error, as are NaN and infinities.
* A parse error or refused construct exits 1 with `file:line:column: message`
  on stderr and nothing on stdout.

```python
import json, subprocess
def load_yaml(path):
    out = subprocess.run(["rivet", "yaml", "to-json", path],
                         capture_output=True, text=True, check=True)
    return json.loads(out.stdout)
```
