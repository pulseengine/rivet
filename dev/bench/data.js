window.BENCHMARK_DATA = {
  "lastUpdate": 1798004531801,
  "repoUrl": "https://github.com/pulseengine/rivet",
  "entries": {
    "Rivet Criterion Benchmarks": [
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "3ceaf349c021931a79dc5779af6ac18cf6fb0e04",
          "message": "fix(yaml): refuse reserved @ and ` at a scalar's start, and multi-line block keys (#1376)\n\nThe rest of #1258 after #1282:\n\n- `@` and `` ` `` are c-reserved (YAML 1.2 §5.3) and cannot start a plain\n  scalar. `a: [@x]` read as the text `@x`; it is now refused where tags\n  are refused (`refuse_unsupported`), so block values, keys, sequence\n  items and flow items all report line and column. `x@y`, `\"@x\"` and a\n  block scalar body starting with `` ` `` read as before.\n- An implicit key in block context is on one line (§7.4.2). A quoted\n  key spanning lines (`\"multi\\n  key\": 2`) was read with its break\n  folded; `parse_mapping_entry` now reports it. Flow mappings use their\n  own entry parser, so `{\"multi\\n  key\": 2}` still reads, as the spec\n  allows there.\n\nyaml-test-suite at 6e6c296a: 162 matched, 0 wrong, invalid rejected\n69 -> 71, invalid accepted 25 -> 23; the ratchet constants and the\nREADME counts (which still showed 134/122/53/41) move with it. The\npre-fix binary accepted every refused input in the new test.\n\nFixes: REQ-346\nRefs: #1258\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T10:32:30Z",
          "tree_id": "10ab947e143c7f29e82864f5d6493e38d182ecca",
          "url": "https://github.com/pulseengine/rivet/commit/3ceaf349c021931a79dc5779af6ac18cf6fb0e04"
        },
        "date": 1796212417731,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61234,
            "range": "± 511",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 749250,
            "range": "± 15577",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10181739,
            "range": "± 332392",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1197,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14505,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 361714,
            "range": "± 19825",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 60,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2017373,
            "range": "± 8868",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127730,
            "range": "± 575",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1547644,
            "range": "± 20117",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 25420625,
            "range": "± 1837221",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 553779,
            "range": "± 3337",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12851130,
            "range": "± 57679",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 776044571,
            "range": "± 3438461",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2872,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31962,
            "range": "± 534",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 828583,
            "range": "± 6675",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41463,
            "range": "± 148",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 466358,
            "range": "± 2611",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6013146,
            "range": "± 27717",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 703,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8562,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 279729,
            "range": "± 3113",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21197,
            "range": "± 122",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 122102,
            "range": "± 615",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1090071,
            "range": "± 8641",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "d6aacc047bc960f719fca7081df64e1fa7e792bc",
          "message": "fix(yaml): read single-pair flow entries ([a: 1]); out-of-range integers are an error (#1378)\n\n* fix(yaml): read single-pair flow entries, and name the integer range\n\nThe rest of #1259 after #1282:\n\n- `[a: 1]` is a single-pair entry, a one-entry mapping (YAML 1.2 §7.4.1,\n  ns-flow-pair); it was refused with \"unexpected token in flow\n  sequence\". `parse_flow_sequence` now wraps the key it consumed, from a\n  rowan checkpoint, in the Mapping / MappingEntry / Key nodes a flow\n  mapping builds, so the deserializer and the HIR walkers need nothing\n  new. The key is implicit and must be on one line (§7.4.2): a plain\n  item folded across lines (`[a\\n b: 1]`) is an error, not `[\"a\",\n  {\"b\": 1}]`.\n- An integer outside -2^63 to 2^64-1 failed with \"invalid type: integer\n  as u128\" up to 2^128, and above that fell through to the float parse\n  (`1e39`, or text when written in hex). Untyped reads now fail with\n  \"integer `N` is out of range\" for all of them; the emitter quotes\n  such strings so they read back as text. A typed u128/i128 field\n  still reads what fits it. The README's subset table names the limit.\n\nyaml-test-suite at 6e6c296a: matched 162 -> 167, refused 94 -> 89,\n0 wrong; the MATCHED ratchet and README counts move with it.\n`cargo test -p rivet-core` passes on the CST change.\n\nFixes: REQ-346\nRefs: #1259\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* fix(yaml): a flow pair's value may start on the next line; a quoted value ends at its quote\n\nMutation testing on #1378 left three mutants alive in parse_flow_pair and\ncolon_follows. Writing the tests that kill them found two misreads in the\nnew pair code:\n\n- `[a:\\n  c]` read as [{a: null}, \"c\"]. YAML's flow separation (6.7)\n  lets the value start on a later line, after comments; libyaml reads\n  [{a: c}]. The pair now skips whitespace, line breaks and comments\n  after the `:`.\n- `[a: 'q' b]` read as [{a: q}], dropping `b`. A quoted value now ends\n  at its closing quote, so the text after it is the sequence's item, as\n  `[a: [x] b]` already was.\n\nTests cover a space before the `:`, a flow-mapping value, the next-line\nand comment forms, and an alias value. Confirmed with cargo mutants on\nboth functions (--lib): 25 mutants, 0 missed. yaml-test-suite: 402\ncases, 0 wrong, counts unchanged.\n\nRefs: REQ-346\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T15:29:29Z",
          "tree_id": "5d8e3936b53b2e110c7499f4f9200b9aca3304a5",
          "url": "https://github.com/pulseengine/rivet/commit/d6aacc047bc960f719fca7081df64e1fa7e792bc"
        },
        "date": 1796228538191,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 82201,
            "range": "± 435",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 984957,
            "range": "± 11672",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 18308353,
            "range": "± 828758",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1603,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 19226,
            "range": "± 318",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 337939,
            "range": "± 4144",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 78,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 78,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 78,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2694018,
            "range": "± 23457",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 175508,
            "range": "± 1483",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 2039018,
            "range": "± 20616",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 38093833,
            "range": "± 987276",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 752005,
            "range": "± 7627",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 17272570,
            "range": "± 191353",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1048266379,
            "range": "± 5711014",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3930,
            "range": "± 71",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 43039,
            "range": "± 235",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 965674,
            "range": "± 14015",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 55335,
            "range": "± 995",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 582031,
            "range": "± 15770",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8980119,
            "range": "± 416110",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 904,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 12029,
            "range": "± 180",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 359638,
            "range": "± 2377",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 29528,
            "range": "± 229",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 169902,
            "range": "± 895",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1534861,
            "range": "± 12186",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c24b5d6a032824dec162bf62b1a2bb4241ff2910",
          "message": "fix(yaml): refuse an explicit key (? a) in a flow collection (#1381)\n\n* fix(yaml): refuse an explicit key in a flow collection\n\n`?` followed by white space is the explicit-key indicator (YAML 1.2\n§6.9.2), never text. rivet-yaml refuses explicit keys in block context,\nbut in a flow collection the lexer handed `? a` back as a plain scalar,\nso `{? a : b}` read as `{\"? a\": \"b\"}` and `[? a]` as `[\"? a\"]` (#1254).\n`refuse_unsupported`, which already catches tags, now refuses a plain\nscalar that is `?` or starts with `? `/`?\\t`, wherever it sits, with\nline and column. `?x` and a quoted `'? a'` read as before.\n\nyaml-test-suite at 6e6c296a: 162 matched, 94 refused (unchanged, so no\nvalid case moved), 0 wrong; invalid rejected 69 -> 71, invalid\naccepted 25 -> 23. The ratchets, README counts and the subset table\nrow move with it.\n\nFixes: REQ-346\nRefs: #1254\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* test(cli): yaml to-json reports an explicit key at its `?`\n\n#1254 refuses an explicit key when the scalar starts with `? `, so the\nblock form `? [a]\\n: 1` is now refused at 1:1 (the indicator) instead of\n2:1 (the `:` line). The CLI test pinned 2:1 for all three refusals; it\nnow names each case's position. Confirmed with the full cli_commands\nsuite: 275 passed.\n\nVerifies: REQ-408\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T18:32:55Z",
          "tree_id": "7db55e89c177e8aee86d555959d17eb82bf7afbe",
          "url": "https://github.com/pulseengine/rivet/commit/c24b5d6a032824dec162bf62b1a2bb4241ff2910"
        },
        "date": 1796239051000,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68420,
            "range": "± 1176",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 727775,
            "range": "± 11516",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 17114162,
            "range": "± 1610058",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1485,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17401,
            "range": "± 150",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 273346,
            "range": "± 2767",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2045820,
            "range": "± 16038",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 130416,
            "range": "± 3721",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1533049,
            "range": "± 28197",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 34059129,
            "range": "± 2679356",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 576237,
            "range": "± 1374",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12937209,
            "range": "± 322534",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 827359627,
            "range": "± 11521519",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3388,
            "range": "± 74",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35756,
            "range": "± 323",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 668985,
            "range": "± 58363",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 46588,
            "range": "± 540",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 522784,
            "range": "± 32032",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 9509361,
            "range": "± 1206281",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 854,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11132,
            "range": "± 199",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 201946,
            "range": "± 2944",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20736,
            "range": "± 507",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123847,
            "range": "± 2644",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1122346,
            "range": "± 31633",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "be9f522f6d577b305ebc53862dd5813aea4ee206",
          "message": "feat(release): verify-on lists where a requirement must pass under require: results (#1382)\n\n* feat(release): verify-on lists where a requirement must pass; require: results needs each\n\nStep 2 of #1241, with the design the maintainer chose: a declared field\nrather than a list derived from variant bindings (DD-085).\n\n`fields: { verify-on: [macos-arm64, rpi5] }` (or one name) lists\nenvironments, matched exactly against a results file's\n`run.environment`. `Evidence::require_environments` records each listed\nenvironment with no passing latest result in `not_exercised_on` and\nturns Passing into NotExercised; Failing and NoResults keep their state.\nA pass with no environment matches no name. `verify_on` keeps a\nnon-text entry as its YAML text, so a malformed list matches nothing\nand withholds rather than being dropped.\n\n`rivet release status` under `require: results` applies it per\nartifact. The not-ready listing says \"not exercised on rpi5\n(verify-on)\", appended to the failing / no-result reasons when those\napply, and the JSON row gains `not_exercised_on`, only in that mode and\nonly when non-empty. Artifacts without the field read as before.\n\nThe recorded-results topic documents the field and now says that the\nlatest result is kept per environment (REQ-417); release-status lists\nthe new reason. docs/reference is regenerated.\n\nConfirmed with the two new result_trace unit tests and the CLI test\nrelease_status_require_results_needs_a_pass_on_each_verify_on_environment\n(not cuttable naming rpi5, then cuttable once an rpi5 pass is\nrecorded). Negative control: without the require_environments call in\nrelease.rs the CLI test fails at its first assertion. cli_commands\n(276) and rivet-core --lib (1444) pass; clippy --all-targets, fmt,\nvalidate, docs check and the traceability ratchet are clean.\n\nImplements: REQ-429\nRefs: REQ-417, REQ-413, DD-085, #1241\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* fix(release): keep Evidence's public shape; require_environments returns what is missing\n\nSemver Checks failed on #1382: Evidence is exhaustively constructible\nthrough rivet-core's public API, so the added `not_exercised_on` field is\na major change (constructible_struct_adds_field). The field is gone.\n`Evidence::require_environments(&mut self, required)` now updates the\nstate as before and returns the environments with no pass; release.rs\nkeeps them beside the evidence. Text, JSON and readiness are unchanged.\n\nConfirmed with result_trace unit tests (17 passed), the cli_commands\nsuite (276 passed) and clippy --all-targets -D warnings.\n\nImplements: REQ-429\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T20:16:07Z",
          "tree_id": "35d753fffb1249a2236c3ddf3964baf2b68bf380",
          "url": "https://github.com/pulseengine/rivet/commit/be9f522f6d577b305ebc53862dd5813aea4ee206"
        },
        "date": 1796244317746,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 58524,
            "range": "± 4103",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 679735,
            "range": "± 3806",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9605256,
            "range": "± 565171",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1148,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 13684,
            "range": "± 509",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 307472,
            "range": "± 28379",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 56,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 56,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1907958,
            "range": "± 93986",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 133669,
            "range": "± 6490",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1530491,
            "range": "± 72667",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21121990,
            "range": "± 1420694",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 520773,
            "range": "± 27510",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12388273,
            "range": "± 598100",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 747028417,
            "range": "± 29770006",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2711,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 29715,
            "range": "± 903",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 772001,
            "range": "± 22726",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 38593,
            "range": "± 2550",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 429892,
            "range": "± 5896",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5534280,
            "range": "± 247322",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 612,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8953,
            "range": "± 587",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 258762,
            "range": "± 11099",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 19539,
            "range": "± 1061",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 116063,
            "range": "± 6888",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1038264,
            "range": "± 37925",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "47dd46e04d6740a76ea5621569bfee3c46219ba7",
          "message": "ci: give the full Miri sweep 115 minutes (step) and 145 (job) (#1383)\n\nThe scheduled full Miri sweep hit its 90 min step cap on 27 Nov (810 of\n957 tests done) and again on 29 Nov, both with no UB reported. The two\nruns since took 42 and 70 min on the same self-hosted pool, so the\nruntime varies with load rather than growing steadily. The step limit\ngoes to 115 min, and the job limit to 145 so setup keeps its 30 min.\nOnly schedule and workflow_dispatch runs this job; PR CI is unchanged.\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-03T04:58:53Z",
          "tree_id": "2daa35ec42d5daf8b9cb4b1bc3b8309bd08b2460",
          "url": "https://github.com/pulseengine/rivet/commit/47dd46e04d6740a76ea5621569bfee3c46219ba7"
        },
        "date": 1796277143713,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 67291,
            "range": "± 681",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 732229,
            "range": "± 30735",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 16184621,
            "range": "± 1526613",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1473,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 18253,
            "range": "± 625",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 275597,
            "range": "± 9679",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2057059,
            "range": "± 13699",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 132219,
            "range": "± 2216",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1538869,
            "range": "± 22408",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 29783364,
            "range": "± 2156534",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 582037,
            "range": "± 6266",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 15427056,
            "range": "± 305179",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1124522555,
            "range": "± 8161936",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3304,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35954,
            "range": "± 592",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 644587,
            "range": "± 33894",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 47876,
            "range": "± 1503",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 528705,
            "range": "± 2781",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 9407160,
            "range": "± 646540",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 898,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11406,
            "range": "± 171",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 198803,
            "range": "± 1604",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20490,
            "range": "± 1371",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 124687,
            "range": "± 1030",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1116770,
            "range": "± 27534",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "5af278ecd9d6e864f456e421dd225e5f5f0ba5a9",
          "message": "ci: runner-liveness job carries the fail-closed fork guard (#1384)\n\nkapsel v0.3.0's strict fork-guard rule flags runner-liveness.yml's\n`liveness` job: it runs on the self-hosted pool with a bare label list.\nIt now uses the same expression the PR workflows use, so only a\nsame-repo event lands on self-hosted. The job runs on schedule and\nworkflow_dispatch only, so it still always runs on\n[self-hosted, linux, x64, light].\n\nConfirmed with kapsel-scan --rule fork-guard: exit 1 before (FAIL\nrunner-liveness.yml:79), exit 0 after (29 self-hosted jobs guarded).\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-03T06:27:23Z",
          "tree_id": "3357e7a004a941cd679cd8a9908b0d15550ee5ba",
          "url": "https://github.com/pulseengine/rivet/commit/5af278ecd9d6e864f456e421dd225e5f5f0ba5a9"
        },
        "date": 1796285902111,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 85105,
            "range": "± 4370",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 930160,
            "range": "± 17549",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 18342393,
            "range": "± 1953628",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1884,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 24190,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 384078,
            "range": "± 1528",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 97,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2655160,
            "range": "± 27726",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 175421,
            "range": "± 1573",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1980144,
            "range": "± 19402",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 36920329,
            "range": "± 2670044",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 781221,
            "range": "± 5768",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 19869959,
            "range": "± 729744",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1349916130,
            "range": "± 19974356",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4347,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 46198,
            "range": "± 1141",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 930887,
            "range": "± 137714",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 64482,
            "range": "± 1461",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 728547,
            "range": "± 25789",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 11816441,
            "range": "± 810914",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 1150,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 14808,
            "range": "± 48",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 271327,
            "range": "± 14595",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 26758,
            "range": "± 440",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 159378,
            "range": "± 3894",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1460252,
            "range": "± 63581",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "b78f934586f276df17f00e27eab0bc45304cabe6",
          "message": "feat(experiment): experiment cards frozen at a git tag, checked by validate (#1385) (#1386)\n\nA new opt-in `experiment` schema declares experiment-card (question,\nprediction, arms, seeds, metric, acceptance and kill rules, held-out data,\njudge script; informs a requirement or decision; supersedes an earlier\ncard) and experiment-verdict (keep / tie / inconclusive / invalid, the run\ncommit, sha256 of the judge output and every evidence file; judges one\ncard).\n\n`rivet experiment freeze ID --tag T` refuses an incomplete card, a frozen\none, or an existing tag; otherwise it sets status approved and writes\nfrozen {tag, card-sha256, judge-sha256}, re-reads the file and restores it\nif the written card does not match its digest. The user commits and tags.\n\n`rivet validate` then fails when the card in the tree or at the tag no\nlonger matches card-sha256, the frozen block differs from the tag's, the\ncard was already frozen in the tag commit's parent (the tag moved past the\nfreeze commit), the judge or a held-out file changed, supersedes names an\nunfrozen card, a verdict judges an unfrozen card, a verdict's run-commit is\nnot the tag's commit, or its judge output or evidence changed.\n\nThe owner's two negative controls are tests at both levels: an edited\nfrozen card and a verdict from a later commit fail validate\n(experiment.rs unit tests and rivet-cli/tests/experiment_card.rs). With\nthe validate_experiments call removed from cmd_validate, both CLI tests\nfail at their `validate must fail` assertion. cargo mutants on\nexperiment.rs with --lib: 95 tested, 4 missed, closed by four more tests;\nthe 36 mutants of the affected functions then all caught or unviable.\n\nImplements: REQ-430\nRefs: DD-086\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-03T16:49:46Z",
          "tree_id": "bb12e7a1765bccc50e46d015b1813ea4428715f8",
          "url": "https://github.com/pulseengine/rivet/commit/b78f934586f276df17f00e27eab0bc45304cabe6"
        },
        "date": 1796318865826,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 46095,
            "range": "± 4832",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 552776,
            "range": "± 44116",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 11344455,
            "range": "± 1321097",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1057,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 12611,
            "range": "± 602",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 238197,
            "range": "± 9892",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 47,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 47,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 48,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1591063,
            "range": "± 50845",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 110590,
            "range": "± 2271",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1216416,
            "range": "± 40844",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 17669376,
            "range": "± 3763557",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 446714,
            "range": "± 10592",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 9185171,
            "range": "± 147620",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 589336818,
            "range": "± 11719615",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2591,
            "range": "± 125",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 25608,
            "range": "± 1227",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 463334,
            "range": "± 8953",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 34041,
            "range": "± 584",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 364486,
            "range": "± 7594",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 4768680,
            "range": "± 383160",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 449,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 7082,
            "range": "± 223",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 127632,
            "range": "± 3571",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 16703,
            "range": "± 854",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 100162,
            "range": "± 3656",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 892043,
            "range": "± 25638",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "b55328ab45a618a3a3bc3c0c99dd9e2a6194b1f7",
          "message": "build(deps): bump wasmtime and wasmtime-wasi to 51.0.0 together (#1389)\n\nSupersedes #1368, which moved wasmtime-wasi alone: with wasmtime left\nat 50.0.3 the graph held two wasmtime versions and rivet-core's wasm\nfeature stopped compiling (wasm_runtime.rs:147 and :270, E0308). Both\ncrates move here, with their internal crates, cranelift 0.138 and\nwit-component/wit-parser 0.263, which only the wasm feature reaches;\ndefault builds keep wit-parser 0.244.\n\nwasmtime 51 needs rustc 1.97. CI builds with 1.100.0; the MSRV job\n(1.89) checks default features, which do not include wasm.\n\nSupply chain: `cargo vet` refreshed the imported audit sets, which\ncover wasmtime 51, cranelift 0.138 and the 0.263 tool crates. wasmtime\n51 also requires libc >= 0.2.190; libc was an exemption at 0.2.186 and\nmoves to 0.2.191 as an exemption marked NOT REVIEWED (the diff was not\nread).\n\nConfirmed with cargo +1.100.0: build -p rivet-cli --features wasm,\ntest -p rivet-core --features wasm wasm_runtime::tests (13 passed; the\nspar-backed ones need SPAR_WASM_PATH, which the CI job sets), test\n--workspace (2924 passed, 0 failed), and cargo vet --locked (Vetting\nSucceeded).\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-04T11:32:18Z",
          "tree_id": "3e9ab306a91398170c8d673669ea3e6afd8aee8f",
          "url": "https://github.com/pulseengine/rivet/commit/b55328ab45a618a3a3bc3c0c99dd9e2a6194b1f7"
        },
        "date": 1796385619014,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 51379,
            "range": "± 485",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 599242,
            "range": "± 84176",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 18280400,
            "range": "± 2622618",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1101,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 13787,
            "range": "± 526",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 263322,
            "range": "± 9414",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 50,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 51,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 49,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1654137,
            "range": "± 84454",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 116280,
            "range": "± 1180",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1307054,
            "range": "± 40852",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 24996298,
            "range": "± 3117514",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 467020,
            "range": "± 6012",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 11112917,
            "range": "± 1397605",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 640995564,
            "range": "± 18732224",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2821,
            "range": "± 141",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 27211,
            "range": "± 1458",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 503640,
            "range": "± 6044",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 36439,
            "range": "± 2262",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 389602,
            "range": "± 11219",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 11371146,
            "range": "± 531695",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 567,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8351,
            "range": "± 170",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 146888,
            "range": "± 3261",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 17671,
            "range": "± 519",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 104141,
            "range": "± 3284",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 938366,
            "range": "± 31681",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "e83eede44dcb8e7b7095dfcfad13e562eededf1a",
          "message": "build(deps): bump spar-hir and spar-analysis to v0.49.0 together (#1390)\n\nSupersedes #1369, which moved spar-analysis alone. spar-hir stayed on\nv0.48.1, so Cargo.lock pinned two spar commits (cd3a5206 and 1a137206)\nand the spar single-revision guard (REQ-390, tools/release/\nspar-rev_test.sh) failed in the YAML Lint job. Both direct spar\ndependencies move here; the lock pins one commit, 1a137206, for all\neight spar crates.\n\n`cargo update` also moved bindgen's itertools from 0.12.1 to 0.10.5\n(already in the lock for criterion), an unvetted version unrelated to\nspar; that line is kept at 0.12.1, which cargo accepts under --locked.\n\nConfirmed with cargo +1.100.0: build --workspace --locked, test\n--workspace --locked (2924 passed, 0 failed), cargo vet --locked\n(Vetting Succeeded, no supply-chain change), and spar-rev_test.sh\n(\"all spar-rev checks passed\").\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-04T12:44:26Z",
          "tree_id": "7b5d92bfe2ea8c85d560c8270ca9c74af340b43e",
          "url": "https://github.com/pulseengine/rivet/commit/e83eede44dcb8e7b7095dfcfad13e562eededf1a"
        },
        "date": 1796389650041,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 60832,
            "range": "± 266",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 727241,
            "range": "± 4390",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9771727,
            "range": "± 78159",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1218,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14498,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 355755,
            "range": "± 18438",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1981461,
            "range": "± 7892",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 125883,
            "range": "± 4064",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1516851,
            "range": "± 29009",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 22602346,
            "range": "± 1231358",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 555687,
            "range": "± 2978",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12496407,
            "range": "± 55291",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 768242911,
            "range": "± 4821623",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2977,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32206,
            "range": "± 176",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 772140,
            "range": "± 5218",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42050,
            "range": "± 180",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 452354,
            "range": "± 1522",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5776677,
            "range": "± 40524",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 648,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8661,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 280720,
            "range": "± 1092",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21703,
            "range": "± 166",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 126241,
            "range": "± 725",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1127103,
            "range": "± 14314",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "cc213e5c6b8d1fe68a803ef6316ae538804f58a8",
          "message": "fix(experiment): later-tag copies match the recorded freeze; verdicts checked under --baseline (#1396)\n\nTwenty-sixth independent review of REQ-430 (on main 1b085555) found\nthree routes past the frozen-card checks and four smaller gaps.\n\n- A copy at a later tag of a card frozen at an earlier tag was compared\n  only with its own block's digest, and a malformed block was skipped,\n  so rewriting the block alongside an edit passed. Every copy whose\n  block names another tag must now equal the freeze that tag records\n  (same block, recorded card digest among its readings). A block naming\n  an existing tag that recorded no such freeze is an error too.\n- card_problems refuses `judge` and `held-out` under\n  fields-per-variant; both are checked from the default fields only.\n- cmd_validate checks experiments against the whole project when\n  --baseline scopes the store, so a verdict's card outside the\n  baseline still gets checked.\n- freeze refuses a card without an informs link, and a tag name that\n  clashes with an existing tag's path (exp/1 beside exp, or tags below\n  the name).\n- file_through_links resolves a link in any path component, so a judge\n  under a linked directory freezes and checks clean; at most 16 links.\n- git and cat-file run with GIT_NO_LAZY_FETCH=1, so a partial clone\n  fetches nothing.\n\nTests: 5 unit (experiment.rs now 124) and 1 CLI (experiment_card 10).\nEach fix has a negative control that reddens its test. Workspace suite\n3037 passed on 1.100.0; cargo mutants on the diff: core 33 caught, 0\nmissed; cli 1 caught, 0 missed. docs check and validate pass.\n\nImplements: REQ-430\nVerifies: REQ-430\nRefs: #1143\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-04T19:35:39Z",
          "tree_id": "563f307ab3904e80789d215362875fa4d659a787",
          "url": "https://github.com/pulseengine/rivet/commit/cc213e5c6b8d1fe68a803ef6316ae538804f58a8"
        },
        "date": 1796416328395,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61309,
            "range": "± 473",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 723210,
            "range": "± 1754",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9582189,
            "range": "± 64441",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1179,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14308,
            "range": "± 118",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 377787,
            "range": "± 2141",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2008316,
            "range": "± 7623",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 123775,
            "range": "± 688",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1521279,
            "range": "± 11978",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21517821,
            "range": "± 130523",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 561296,
            "range": "± 2071",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13494005,
            "range": "± 72493",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 836620975,
            "range": "± 3368709",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2908,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31702,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 817758,
            "range": "± 9066",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42051,
            "range": "± 298",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 472077,
            "range": "± 1395",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5997174,
            "range": "± 14084",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 605,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8546,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 265391,
            "range": "± 1339",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21305,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123137,
            "range": "± 379",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1102346,
            "range": "± 5704",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "434b0c35188e923927cda642e5def35b3e220e3a",
          "message": "fix(experiment): a tag after a freeze holds the card only as frozen; removed schemas read from the tag (#1398)\n\nTwenty-seventh independent review of REQ-430 (on b03081e2, now main\ncc213e5c) returned MET with two minor findings, both fixed here.\n\n- A tag made after a freeze could hold an edited copy of the card with\n  its frozen block deleted, or renamed to a tag never made, and validate\n  passed: only copies carrying a block naming an existing tag were\n  compared. Now every tag whose commit descends from a freeze's tag\n  (git merge-base --is-ancestor) must hold that card as the freeze: the\n  recorded block and the recorded card digest. A tag before the freeze\n  may hold the draft. A tag git cannot place (one naming a tree) is\n  reported instead of passed.\n- Dropping an unrelated project schema after a freeze made validate fail\n  for good (schema not found loading the project at the tag). The tag's\n  project now falls back to the schemas committed with the tag when this\n  run's schemas directory lacks one.\n\nTests: 3 unit tests (experiment.rs 127); the re-freeze test now expects\nthe extra, correct later-copy error. Negative controls redden each test\n(the schema control fails on the reviewer's exact error, not a compile\nerror). Workspace suite 3040 passed on 1.100.0; clippy clean; cargo\nmutants on the diff: 21 caught, 0 missed. docs check and validate pass.\n\nImplements: REQ-430\nVerifies: REQ-430\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-04T22:20:31Z",
          "tree_id": "252296bbdd597dc844c4d1b08d8333073d2bf9e1",
          "url": "https://github.com/pulseengine/rivet/commit/434b0c35188e923927cda642e5def35b3e220e3a"
        },
        "date": 1796425690294,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 71422,
            "range": "± 2004",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 751555,
            "range": "± 5128",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 13085999,
            "range": "± 886403",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1492,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17831,
            "range": "± 94",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 276401,
            "range": "± 2533",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2056591,
            "range": "± 6477",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 131397,
            "range": "± 881",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1501221,
            "range": "± 17275",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 24973402,
            "range": "± 1199556",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 584451,
            "range": "± 5532",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 14145003,
            "range": "± 230273",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 999695823,
            "range": "± 11616285",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3323,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35994,
            "range": "± 226",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 634109,
            "range": "± 2722",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 45772,
            "range": "± 498",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 523791,
            "range": "± 3390",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6592490,
            "range": "± 1060806",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 901,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11887,
            "range": "± 101",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 199418,
            "range": "± 2195",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21746,
            "range": "± 274",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 128384,
            "range": "± 1472",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1186484,
            "range": "± 16097",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "89419be47557c9fea3cd826bfbb8c6ef43f0a723",
          "message": "build(deps): wasmtime 51.0.1, cranelift 0.138.1 (13 RUSTSEC advisories) (#1400)\n\n* build(deps): wasmtime and wasmtime-wasi 51.0.1, cranelift 0.138.1 (13 RUSTSEC advisories)\n\nwasmtime 51.0.0 is affected by RUSTSEC-2026-0633, -0634, -0636 to -0643,\n-0645, -0646 and -0648 (memory corruption on component instantiation,\nCranelift overflows, a table.grow segfault); 51.0.1 fixes all 13.\n`cargo update -p wasmtime -p wasmtime-wasi --precise 51.0.1`: Cargo.lock\nonly, 33 packages (cranelift-* 0.138.0 -> 0.138.1, pulley, wiggle and the\nwasmtime-internal crates to 51.0.1).\n\ncargo audit now reports only RUSTSEC-2026-0462 (rmcp, already assessed and\nignored in deny.toml); cargo deny check: advisories, bans, licenses and\nsources ok.\n\nwasmtime is built only with rivet-core's `wasm` feature, which the release\nbuild (`cargo build --release -p rivet-cli`, default features) does not\nenable: `cargo tree -p rivet-cli -i wasmtime` matches nothing, the v0.43.4\nSBOM lists no wasmtime or cranelift component, and the v0.43.4 linux-gnu\nand darwin binaries hold no cranelift strings.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* build(deps): cargo vet records the 51.0.1 / 0.138.1 publisher entries\n\n`cargo vet --locked` failed on the 33 bumped wasmtime/cranelift crates\n(\"missing safe-to-deploy\"). `cargo vet` refreshed supply-chain/imports.lock:\n64 lines, each a [[publisher.*]] entry moving 51.0.0 -> 51.0.1 or\n0.138.0 -> 0.138.1 with trusted-publisher github:bytecodealliance/wasmtime,\nthe trust the imported bytecode-alliance audit set (config.toml\n[imports.bytecode-alliance]) already declares for the 51.0.0 entries.\nNo exemption added, nothing certified, config.toml unchanged.\n`cargo vet --locked` now passes: 170 fully audited, 15 partially audited,\n295 exempted.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-05T10:25:07Z",
          "tree_id": "d6ff431d01f38d642ad356f2873d764bb6436ec9",
          "url": "https://github.com/pulseengine/rivet/commit/89419be47557c9fea3cd826bfbb8c6ef43f0a723"
        },
        "date": 1796476177075,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61868,
            "range": "± 175",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 740363,
            "range": "± 1526",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9752647,
            "range": "± 439316",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1188,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14411,
            "range": "± 46",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 295795,
            "range": "± 20503",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 57,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1981334,
            "range": "± 5999",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127037,
            "range": "± 371",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1547489,
            "range": "± 12362",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21814358,
            "range": "± 194281",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 557866,
            "range": "± 1286",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13583406,
            "range": "± 72977",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 871018678,
            "range": "± 3715582",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2974,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31792,
            "range": "± 141",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 802537,
            "range": "± 9198",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42114,
            "range": "± 229",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 461698,
            "range": "± 1229",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5894847,
            "range": "± 32054",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 669,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 9086,
            "range": "± 75",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 274289,
            "range": "± 3048",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21457,
            "range": "± 97",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123907,
            "range": "± 548",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1112290,
            "range": "± 7748",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "97f2fc554e265ce3878aaa1e7b9311b583156b04",
          "message": "build(deps): serde_json 1.0.157 (RUSTSEC-2026-0649, -0650, -0659) (#1406)\n\ncargo audit reports three advisories against serde_json 1.0.149:\nRUSTSEC-2026-0650 (parsing a Value from untrusted input can overflow the\nstack), RUSTSEC-2026-0649 (deserializing RawValue from a Map skips JSON\nvalidation) and RUSTSEC-2026-0659 (a bool map key can produce a non-UTF-8\nerror message); all are fixed in 1.0.157. `cargo update -p serde_json\n--precise 1.0.157` in Cargo.lock and fuzz/Cargo.lock (compose-witness has\nno serde_json). cargo audit: only RUSTSEC-2026-0462 (rmcp, assessed and\nignored in deny.toml) remains; cargo deny check: advisories, bans,\nlicenses, sources ok.\n\ncargo vet: refreshing imports adds mozilla's two safe-to-deploy delta\naudits (1.0.149 -> 1.0.150 -> 1.0.157) to supply-chain/imports.lock; no\nexemption added, nothing certified. `cargo vet --locked` passes.\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-09T05:19:52Z",
          "tree_id": "84860f1397d982db0bdc8dea65014773c96296a6",
          "url": "https://github.com/pulseengine/rivet/commit/97f2fc554e265ce3878aaa1e7b9311b583156b04"
        },
        "date": 1796800106897,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61015,
            "range": "± 197",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 732523,
            "range": "± 2194",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9713977,
            "range": "± 99373",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1185,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14083,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 371488,
            "range": "± 7748",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1995242,
            "range": "± 6879",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127295,
            "range": "± 694",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1560702,
            "range": "± 14149",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 25090948,
            "range": "± 1856468",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 558769,
            "range": "± 1739",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13142903,
            "range": "± 64010",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 814052733,
            "range": "± 4989121",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2932,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31257,
            "range": "± 443",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 759280,
            "range": "± 2783",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41580,
            "range": "± 195",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 453998,
            "range": "± 2168",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5808736,
            "range": "± 37668",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 640,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8886,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 263251,
            "range": "± 1158",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21562,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123601,
            "range": "± 529",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1120211,
            "range": "± 11567",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2683e2da62c4f65b0e455c00342a4cc519ea724c",
          "message": "build(deps): vscode-rivet overrides glob 14.0.9 and minimatch 11.0.12 (npm advisories) (#1409)\n\nnpm audit on main's vscode-rivet lock reported 4 advisories (1 high):\nglob 13.0.6 under mocha (GHSA-c6wh-w8c3-cv3g, GHSA-qxr8-q827-836c,\nGHSA-3g3m-2fjr-6pw4) and minimatch 11.0.5 / 10.2.6 under glob, mocha\nand vscode-languageclient (GHSA-c859-jr93-m5j4, GHSA-hqmv-qgp3-jx75,\nGHSA-cf2h-pxjq-68xw, GHSA-g3hv-75wg-m249). vscode-languageclient is a\nruntime dependency, so its minimatch ships in the VSIX.\n\npackage.json raises the direct glob to ^14.0.6 and adds overrides\n(glob: $glob, minimatch: ^11.0.8); the lock resolves glob 14.0.9 and\nminimatch 11.0.12 everywhere and drops the nested mocha and\nlanguageclient copies. No other package version changes.\n\nChecked with npm 10.9.9 / node 22.23.4: npm audit reports 0\nvulnerabilities; tsc -b and the production esbuild bundle succeed;\nmocha's lookupFiles resolves the test files through glob 14.\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-09T11:38:54Z",
          "tree_id": "eeec0e2fafa4549bc1eb46dc805a59160c950eaa",
          "url": "https://github.com/pulseengine/rivet/commit/2683e2da62c4f65b0e455c00342a4cc519ea724c"
        },
        "date": 1796822360165,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 62558,
            "range": "± 345",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 735498,
            "range": "± 3331",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10186019,
            "range": "± 502048",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1205,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14487,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 373308,
            "range": "± 1623",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 56,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2038393,
            "range": "± 8311",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 131554,
            "range": "± 728",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1564836,
            "range": "± 13862",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 27850887,
            "range": "± 380452",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 551413,
            "range": "± 1996",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13154947,
            "range": "± 85162",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 826163642,
            "range": "± 4957665",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2965,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32479,
            "range": "± 93",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 769190,
            "range": "± 3935",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42943,
            "range": "± 155",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 472580,
            "range": "± 2467",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5947000,
            "range": "± 34797",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 665,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8717,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 265577,
            "range": "± 1655",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21545,
            "range": "± 125",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 122350,
            "range": "± 703",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1090759,
            "range": "± 6498",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "1c1e5d48ce7b9ffb8af8b3285c318ed8f9bb0048",
          "message": "build(deps): move serde crates and pin-project-lite off yanked versions (#1412)\n\n* build(deps): move serde, serde_core, serde_derive off yanked 1.0.229\n\nserde, serde_core and serde_derive 1.0.229 are yanked on crates.io.\nThis is a lockfile-only update to 1.0.230 in Cargo.lock and\nfuzz/Cargo.lock; no manifest changes.\n\ncargo-deny reports the yanked crates as warnings on main (rivet's\ndeny.toml leaves yanked at the default), so this clears the warnings\nrather than unblocking a failing check.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* build(deps): move pin-project-lite off yanked 0.2.17\n\npin-project-lite 0.2.17 and 0.2.18 are yanked on crates.io. This\nupdates Cargo.lock and fuzz/Cargo.lock to 0.2.19, the next version that\nisn't yanked. Lockfile only; no manifest changes. cargo-deny\nreports no yanked crates in either lockfile now.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* build(deps): move the cargo-vet exemptions to the replacement versions\n\nserde, serde_core, serde_derive 1.0.229 and pin-project-lite 0.2.17\nwere vetted by exemption, not audit, and no imported audit covers the\nreplacement versions yet. Each exemption moves to the version that\nreplaces it (1.0.230, 0.2.19): the same four crates, the same\ncriteria, no new trust entry and no added exemption. cargo vet\n--locked passes.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-09T23:28:14Z",
          "tree_id": "11db6fd25b1cd03ba5072e955f06d49c923d984a",
          "url": "https://github.com/pulseengine/rivet/commit/1c1e5d48ce7b9ffb8af8b3285c318ed8f9bb0048"
        },
        "date": 1796862370061,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 87179,
            "range": "± 2766",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 931391,
            "range": "± 5303",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 15625599,
            "range": "± 1330875",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1979,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 24108,
            "range": "± 362",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 373478,
            "range": "± 3833",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 96,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 97,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 98,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2656722,
            "range": "± 47887",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 173204,
            "range": "± 1023",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1974725,
            "range": "± 9146",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 31716422,
            "range": "± 1365340",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 770458,
            "range": "± 20247",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 19551715,
            "range": "± 285666",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1413608306,
            "range": "± 24183153",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4260,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 46052,
            "range": "± 644",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 840023,
            "range": "± 10773",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 62052,
            "range": "± 954",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 725030,
            "range": "± 5663",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8715394,
            "range": "± 253142",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 1311,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 15250,
            "range": "± 138",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 270020,
            "range": "± 3538",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 27782,
            "range": "± 613",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 170589,
            "range": "± 2064",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1550533,
            "range": "± 13454",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "2a7bcb17a7b5d7313667e8841ac4245d05133cde",
          "message": "fix(results): a failure outweighs a pass within one run (#1413)\n\nA run can record one artifact more than once (two JUnit testcases of\none class). ResultStore::latest_for and history_for took the first\nentry, so a pass followed by a failure in the same run read as a pass:\nunder release.require: results (and verify-on) `rivet release status`\nreported the release cuttable with a recorded failure.\n\nBoth now read a run's result through result_in: the first failing\nentry (fail or error) if there is one, else the first entry. Found by\nan independent review of the v0.44.0 candidate; its reproducer is kept\nas a regression test.\n\nFixes: REQ-413\nVerifies: REQ-413\n\n\n\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-10T07:16:19Z",
          "tree_id": "7e678a30672a2a02f413576508d7628253b4a93f",
          "url": "https://github.com/pulseengine/rivet/commit/2a7bcb17a7b5d7313667e8841ac4245d05133cde"
        },
        "date": 1796891202936,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 62225,
            "range": "± 326",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 744017,
            "range": "± 2301",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10381429,
            "range": "± 536322",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1239,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14497,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 359981,
            "range": "± 22196",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1986701,
            "range": "± 9734",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127338,
            "range": "± 596",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1552010,
            "range": "± 27369",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 26425008,
            "range": "± 1374093",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 557026,
            "range": "± 4021",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13103508,
            "range": "± 118957",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 825061197,
            "range": "± 3799152",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2950,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35699,
            "range": "± 437",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 767536,
            "range": "± 3413",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 43953,
            "range": "± 211",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 477840,
            "range": "± 3625",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6426741,
            "range": "± 289433",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 636,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8613,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 267524,
            "range": "± 1765",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21741,
            "range": "± 157",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 126033,
            "range": "± 1567",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1121805,
            "range": "± 15088",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "a3fa50e64a7af3a1a2529cfa0cbccef87c3b22f5",
          "message": "chore(release): v0.44.0 (#1416)\n\n* chore(release): v0.44.0 scope; REQ-423 is the v0.43.3 fix on every branch\n\nScope (owner decision 2026-12-03, ship what landed): REQ-318, 374, 375,\n378, 389, 393, 397, 419, 420, 421 and 422 move to v0.45.0 with `rivet\nrelease move`; v0.44.0 keeps REQ-429 and REQ-430, verified in this PR\nafter their independent reviews.\n\n#1371 (owner decision 2026-12-04, option 1): REQ-423 named the v0.43.3\nsecurity fix on release/v0.43.x and a variant-results draft on main.\nThe draft becomes REQ-431 (REQ-424's traces-to link follows), and the\nv0.43.3 REQ-423 (wasmtime-wasi RUSTSEC-2026-0587, verified, release\nv0.43.3) is copied to main with its two tests in\nrivet-core/tests/dependency_floors.rs, so the published v0.43.3\ncitation resolves on every branch. The tests pass on main's\nwasmtime-wasi 51.0.0 (inside the >=50.0.3 patched range).\n\nRefs: REQ-423, REQ-431\nVerifies: REQ-423\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* docs(changelog): cut 0.44.0, with the 0.43.4 and 0.43.3 release-branch sections\n\nThe [Unreleased] entries become [0.44.0] with a summary and a\nfalsification statement. The 0.43.3 and 0.43.4 sections from\nrelease/v0.43.x are carried onto main so the history reads in order.\nSince the first draft: the experiment entry covers #1391 (the tag is\nloaded with rivet's own loaders, a typed digest, freeze's refusals),\nwasmtime and wasmtime-wasi 51.0.0 (#1389) replace the 48.0.10 line,\nspar 0.49.0 (#1390) is listed, and #1354 is the documented behaviour of\nthis release (the owner's null-refusal decision lands after it).\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* docs(changelog): 0.44.0 adds #1406, #1407, #1409, #1412, #1413 and #1414; REQ-429 and REQ-430 verified\n\nThe 0.44.0 section gains these entries:\n- the in-run failure fix (#1413)\n- REQ-430 rounds 33 and 34 (#1410, #1414)\n- serde_json, the vscode-rivet npm overrides and the CI wasmtime CLI under Security\n- the yanked-crate lockfile moves under Dependencies\n\nThe summary states that REQ-430 ships hardened through round 34 and what the independent review of this candidate found and deferred.\n\nDD-085 and DD-086 are named, so changelog-drift.py no longer reports them as undocumented. Fixes to requirements scoped to earlier releases (REQ-346, REQ-413, REQ-428) and REQ-421 (scoped to 0.45.0) are cited in prose, not in claim position. The drift check passes: 5 delivered, 0 withheld, nothing undocumented or claimed but not delivered.\n\nREQ-429 advances implemented to verified via `rivet verify` (4 source markers; the acceptance clauses map to the result_trace unit tests and the CLI test, with the recorded negative control). REQ-430 advances the same way after #1414 (136 source markers, 143 experiment.rs tests; 34 review rounds, round-34 finding 5 deferred to 0.44.1 by the owner). `rivet release status v0.44.0` reports cuttable (2 accepted, 3 verified). traceability-ratchet.py against origin/main reports 0 new findings.\n\nRefs: REQ-429, REQ-430\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-10T18:32:15Z",
          "tree_id": "46b8c7bebc0f10facba6ad16bc4e1ed0476480c8",
          "url": "https://github.com/pulseengine/rivet/commit/a3fa50e64a7af3a1a2529cfa0cbccef87c3b22f5"
        },
        "date": 1796929198626,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61206,
            "range": "± 590",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 742097,
            "range": "± 2190",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10471356,
            "range": "± 215932",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1233,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14450,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 305787,
            "range": "± 25425",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1997079,
            "range": "± 9405",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 122727,
            "range": "± 461",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1513912,
            "range": "± 5568",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 28314511,
            "range": "± 554991",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 553064,
            "range": "± 3100",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12924569,
            "range": "± 63980",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 819850235,
            "range": "± 4498029",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2968,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32066,
            "range": "± 204",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 825613,
            "range": "± 6388",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42171,
            "range": "± 181",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 474436,
            "range": "± 1427",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5941464,
            "range": "± 32121",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 628,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 9694,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 277479,
            "range": "± 1792",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21203,
            "range": "± 103",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 124046,
            "range": "± 898",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1119591,
            "range": "± 14130",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6744dec74a5a7329ced6ba6597e4cec77e46ddff",
          "message": "ci: move coverage, PR-diff mutation and bench off pull_request; gate mutation in the queue (#1417)\n\n* ci: move coverage, PR-diff mutation, bench and Kani off pull_request\n\nOwner decision rust-cpu-capacity (2026-12-09, after the v0.44.0 tag):\nfree rust-cpu capacity by running the heavy advisory jobs off the\nper-PR path.\n\n- mutants-cli and mutants-core-pr run in the merge queue (and on\n  workflow_dispatch) only, diffed against merge_group.base_sha.\n- Kani runs in the merge queue, on push, schedule and dispatch, and\n  no longer on pull_request. CI Gate's skip rule follows: kani may\n  skip on pull_request, no longer in the merge queue.\n- Code Coverage runs on push to main, schedule and dispatch only.\n- Benchmarks drops its pull_request trigger; push keeps the gh-pages\n  baseline, and workflow_dispatch is added.\n- Fuzz was already off pull_request (push and schedule), unchanged.\n\nci-gate-check_test.sh: 25 cases pass. Negative control: with the old\nci-gate-check.sh the two new cases fail (PR kani skip, queue kani skip).\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* ci: gate diff-scoped mutation in the merge queue; keep Kani on PRs\n\nOwner decision rivet-mutants-gate (2026-12-10) replaces the recorded\n\"deliberately NOT gated\" mutation decision. mutants-cli and\nmutants-core-pr become CI Gate needs; both run in the merge queue on\nmerge_group.base_sha, so a surviving mutant in the queue entry's diff\nblocks the merge. mutants-core-pr drops continue-on-error.\nci-gate-check.sh lets them skip on pull_request, push and schedule, or\nwhen rust=false. Kill criterion, recorded in ci.yml: if the rust-cpu\nqueue p90 goes above 60 min after #1417, mutation moves to nightly\nadvisory, a change that goes back to the owner.\n\nThe Kani move from the previous commit is reverted. Kani runs on hosted\nubuntu, so the move freed no rust-cpu time; it stays on pull_request\nand skips in the queue, as on main.\n\nci-gate-check_test.sh passes, including 8 new mutation cases. Negative\ncontrols: main's ci-gate-check.sh fails 3 of them (the skips by event\nand detector), and a variant that also excludes merge_group fails 2\n(the queue skips with rust=true).\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-10T21:39:21Z",
          "tree_id": "96f119727fffa85c28fa52c88b551cf2393b6dc7",
          "url": "https://github.com/pulseengine/rivet/commit/6744dec74a5a7329ced6ba6597e4cec77e46ddff"
        },
        "date": 1796947833107,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61612,
            "range": "± 338",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 740319,
            "range": "± 2478",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9856540,
            "range": "± 482829",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1198,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14654,
            "range": "± 87",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 307355,
            "range": "± 24224",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 57,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2009896,
            "range": "± 17818",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 122549,
            "range": "± 550",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1517752,
            "range": "± 12180",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21462512,
            "range": "± 149209",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 552381,
            "range": "± 2177",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12822164,
            "range": "± 111980",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 809359107,
            "range": "± 3676303",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2923,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31134,
            "range": "± 248",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 794696,
            "range": "± 7240",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41938,
            "range": "± 187",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 464355,
            "range": "± 4814",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5942549,
            "range": "± 28138",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 670,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8805,
            "range": "± 58",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 285384,
            "range": "± 1606",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21192,
            "range": "± 297",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123090,
            "range": "± 537",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1111749,
            "range": "± 7939",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "26b92a1498db415f6b8430c043a9f66fbffc4d34",
          "message": "fix(yaml): cap nesting at 128 collections with a located error instead of a stack overflow (#1392) (#1419)\n\n* fix(yaml): cap nesting at 128 collections with a located error instead of a stack overflow (#1392)\n\nrivet-yaml's parser recursed once per nested collection, so a file of\n20,000 nested `[` aborted every command that reads YAML with exit 134.\nThe parser now counts open block and flow collections and refuses the\n129th with \"nesting depth limit exceeded: more than 128 nested\ncollections\" at that collection's offset. The remaining tokens go into\none error node, so the tree stays lossless, and the errors the unwinding\nwould add are dropped. 128 equals the deserializer's RECURSION_LIMIT.\n\n`rivet yaml to-json` on a debug build exits 1 with file:line:column on\nstderr and nothing on stdout for 20k and 50k nested `[` and 50k nested\n`{a: `; v0.44.0 exits 134 on the same files. Depth 128 parses, 129 is\nrefused, and 384 siblings of each collection kind parse.\n\nConfirmed with the pinned yaml-test-suite (402 cases, 0 wrong), the\ncli_commands yaml tests (14 passed), a negative control (cap disabled:\nboth refusal tests fail on their assertions) and diff-scoped\ncargo-mutants --lib (18 caught, 0 missed, 2 timeouts that are parser\ninfinite loops). The first mutants pass found the sibling gap and a\nredundant hint filter, both fixed here.\n\nREQ-432 moves to implemented with release v0.44.1; DD-087 records the\ndesign and its kill criterion.\n\nImplements: REQ-432\nRefs: DD-087\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* fix(yaml): bound alias expansion by the same 128-collection depth (#1392)\n\nThe parser cap bounds the depth a document is written at, not the depth\nit expands to. Sixty anchors that each wrapped the previous one in 126\nsequences kept every line under the cap and expanded to about 7,400\nlevels, which still overflowed the stack (exit 134).\n\nEach anchor now records its expanded height when it is defined. An\nalias whose position plus that height passes 128 collections is refused\nat the alias with its line and column, before the node is copied or\nmeasured. A document whose aliases expand past 128 levels is refused\nfrom now on; 0.44.0 accepted those when it did not crash.\n\nConfirmed with the rivet-yaml suites (126 lib tests), the pinned\nyaml-test-suite (0 wrong), the cli_commands yaml tests (14 passed), and\na negative control: with the check disabled one new test fails its\nassertion and the other overflows the stack. Diff-scoped cargo-mutants\nleft two survivors in the mapping arm of the height function; a\nmapping-headed boundary case now catches both.\n\nAn automated security review of the first push found the gap.\n\nImplements: REQ-432\nRefs: DD-087\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* test(yaml): skip the three size-bound depth tests under Miri (#1392)\n\nMiri (safety surface) timed out after 20 minutes interpreting the\n50,000-deep refusal test. The 50k-deep, 384-sibling and 60-chained-anchor\ntests exercise only rivet-yaml's safe parser and deserializer at scale;\nthey keep running natively. The 128/129 boundary tests, which reach the\nerror-node unwinding through rowan's unsafe code, still run under Miri.\nThe same cfg_attr(miri, ignore) pattern is used in rivet-core/src/reqif.rs.\n\nVerifies: REQ-432\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-12T02:22:53Z",
          "tree_id": "b82156777db709ad7b7b40c40f9aaf52c05c3ef0",
          "url": "https://github.com/pulseengine/rivet/commit/26b92a1498db415f6b8430c043a9f66fbffc4d34"
        },
        "date": 1797043651902,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 67586,
            "range": "± 293",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 730046,
            "range": "± 10246",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 13477146,
            "range": "± 1114512",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1521,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17943,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 276959,
            "range": "± 2048",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2051278,
            "range": "± 3983",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 120940,
            "range": "± 590",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1427885,
            "range": "± 11400",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 22153600,
            "range": "± 1013063",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 579920,
            "range": "± 6047",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 14159207,
            "range": "± 190269",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 975199652,
            "range": "± 6742501",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3306,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35559,
            "range": "± 227",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 650738,
            "range": "± 12955",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 46525,
            "range": "± 769",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 525358,
            "range": "± 4629",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 7981758,
            "range": "± 672226",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 834,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11385,
            "range": "± 132",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 204020,
            "range": "± 2225",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20845,
            "range": "± 647",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 124350,
            "range": "± 1777",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1120907,
            "range": "± 14205",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "199a955a73dd5e57bec647a02bd91aec51df4c7b",
          "message": "fix(yaml): colon before , ] } is an empty value in flow; those are text in block (#1379, #1420) (#1421)\n\n* fix(yaml): a colon before , ] } in a flow collection is an empty value (#1379)\n\nIn a flow collection `,` `]` `}` are not plain-safe (YAML 1.2 §7.3.3),\nso a `:` right before one is the value indicator with an empty value.\nrivet-yaml folded the `:` into the plain scalar unless white space\nfollowed it, so `[a:, b]` read as [\"a:\", \"b\"] without a diagnostic and\n`{a:, b: 1}` was refused. Both now read as YAML does: [{a: null}, \"b\"]\nand {a: null, b: 1}.\n\nlex_plain_scalar takes the flow context and ends the scalar at such a\ncolon, and the lexer's colon arm emits a Colon token for it. The parser\nalready read `[a: ]` as a single pair with a null value. A `:` before\nany other character stays part of the scalar (`[a:b]`, `[http://x]`).\n\nConfirmed with a regression test from the reported input (red before\nthe fix), a negative control per arm (either one disabled turns the\ntest red), the rivet-yaml suites (127 lib tests), the pinned\nyaml-test-suite (unchanged, 0 wrong; no case covers this input) and the\ncli_commands yaml tests (14 passed). The local diff-scoped mutants run\nwas stopped by the system for low memory before it finished building;\nthe merge-queue mutation gate runs it.\n\nAlso moves REQ-432 (#1392) to verified: every acceptance clause now\nholds, including the release build (exit 1 with file:line:column on\n20k/50k `[`, 50k `{a: ` and the chained-anchor inputs).\n\nA block value `a:,b` is still refused; YAML reads it as text. That\npredates this change and is filed as #1420.\n\nFixes: REQ-346\nVerifies: REQ-432\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* fix(yaml): `,` `]` `}` end a plain scalar only in a flow collection (#1420)\n\nThe merge-queue mutation gate found four survivors in #1379's diff: the\nflow-context flag at three lex_plain_scalar call sites and the `&&` in\nits new colon arm. They were invisible because lex_plain_scalar ended\nevery plain scalar at `,` `]` `}`, block context included, so a block\nvalue with `:` before one of them was refused either way.\n\nThat was #1420. Outside flow collections the flow indicators are\nplain-safe (YAML 1.2 §7.3.3), so `k: a:,b` is the string \"a:,b\", and\n`k: a:]` is \"a:]\"; rivet-yaml refused them with \"mapping values are not\nallowed in this context\". lex_plain_scalar now breaks on them only in a\nflow collection, and the lexer computes the flow flag once per token so\nevery call site shares it.\n\nSpec readings come from the YAML 1.2 grammar and suite case 4ABK\n(`omitted value:,`); libyaml agrees on the block cases and refuses the\nflow ones, as YAML 1.1 does.\n\nConfirmed with:\n- yaml-test-suite: matched 167 -> 170, refused 89 -> 86, 0 wrong; the\n  MATCHED ratchet moves to 170\n- 3,604 YAML files in 41 pulseengine checkouts compared with main:\n  every file main parsed gives byte-identical JSON, none is newly\n  refused, and 4 (an Ansible task in smithy checkouts) now parse, equal\n  to libyaml's reading\n- each surviving mutant applied by hand, plus `>=`, `<` and the guard\n  removal: every one turns the suite red\n- rivet-yaml 127 lib tests, cli_commands yaml 14 passed, clippy clean\n\nFixes: REQ-346\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-12T04:46:04Z",
          "tree_id": "2bb8154923f934315415ad5e6ec0852f29fdc9cb",
          "url": "https://github.com/pulseengine/rivet/commit/199a955a73dd5e57bec647a02bd91aec51df4c7b"
        },
        "date": 1797053246382,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 62171,
            "range": "± 358",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 748348,
            "range": "± 3354",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10401020,
            "range": "± 440737",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1202,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14601,
            "range": "± 80",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 390744,
            "range": "± 1968",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1952755,
            "range": "± 7891",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 122398,
            "range": "± 410",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1445637,
            "range": "± 16937",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 31425345,
            "range": "± 776397",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 560695,
            "range": "± 2428",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13430934,
            "range": "± 145628",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 826198486,
            "range": "± 4110880",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2933,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32060,
            "range": "± 271",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 868478,
            "range": "± 4956",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 40723,
            "range": "± 166",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 458672,
            "range": "± 2579",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5799720,
            "range": "± 347513",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 616,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8871,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 280867,
            "range": "± 2724",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21509,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123710,
            "range": "± 396",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1092698,
            "range": "± 10154",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "a3aadb5bc0a99ac118df4c9796d13f942833801b",
          "message": "fix(yaml): flow values may start on the next line; flow entries need a comma (#1380) (#1422)\n\nTwo flow-collection misreads, checked against libyaml (Ruby Psych):\n\n- `{a:\\n  c}` read as the keys `a` and `c`. parse_flow_mapping_entry now\n  takes s-separate after the `:` (white space, line breaks, comments),\n  as parse_flow_pair already did for `[a:\\n  c]`, so it reads `{a: c}`.\n- Two flow entries with nothing between them were read as two entries\n  (`[\"q\"\\n  b]`, `[&x a, b: *x\\n  c]`, `{a: b\\n c: d}`) or the second was\n  dropped (`{a: \"q\" b}` read as `{a: \"q\"}`). Each is now an error naming\n  the missing `,`. A quoted flow-mapping value ends at its closing quote.\n  A bare plain scalar still folds onto the next line (`[a\\n  b]`).\n\nFour assertions in existing tests recorded the lenient readings\n(`[a: \"q\"\\n  b]`, `[a: 'q' b]`, `[&x a, b: *x\\n  c]`, `{a: b\\n c: d}`);\nlibyaml refuses all four, so they now expect the error.\n\nThe yaml-test-suite rejects two more invalid cases (73 -> 75; invalid\naccepted 21 -> 19), so the ratchet constants move with it; 0 wrong.\nNo YAML file in this repository (125) or in 18 other pulseengine\ncheckouts (1,937 files) that main accepts is refused after this change.\n\nConfirmed with a regression test from the reported inputs (red before\nthe fix), a negative control for each of the four parts (each one off\nturns the test red), the rivet-yaml suites (127 lib tests) and the\ncli_commands yaml tests (14 passed).\n\nFixes: REQ-346\n\n\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-12T06:09:38Z",
          "tree_id": "45cc85df0701a33c2a71aff500fcafbb324127fb",
          "url": "https://github.com/pulseengine/rivet/commit/a3aadb5bc0a99ac118df4c9796d13f942833801b"
        },
        "date": 1797059408504,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61333,
            "range": "± 357",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 739845,
            "range": "± 2510",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10030552,
            "range": "± 159192",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1227,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14521,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 298045,
            "range": "± 25557",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 60,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1960783,
            "range": "± 10704",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 123741,
            "range": "± 474",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1500362,
            "range": "± 7425",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 24710876,
            "range": "± 1372223",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 557389,
            "range": "± 3971",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13181906,
            "range": "± 74421",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 805529764,
            "range": "± 5093553",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2918,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32234,
            "range": "± 115",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 777456,
            "range": "± 3608",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 46485,
            "range": "± 290",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 499628,
            "range": "± 3534",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6201855,
            "range": "± 68211",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 627,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 9146,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 286414,
            "range": "± 1856",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21085,
            "range": "± 162",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 127410,
            "range": "± 492",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1129030,
            "range": "± 7729",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "837d9b3c8ad4a86a7e8ac0ede64387d668c729ec",
          "message": "fix(yaml): a comment line shallower than its mapping does not end it (#1372) (#1423)\n\nA full-line comment carries no indentation (YAML 1.2 §6.6), but\nparse_block_mapping_body measured a comment line's column before its\ncomment arm: a comment at a sequence item's `- ` column, between two\nkeys of the item's mapping, ended the mapping, and the next key was\nrefused (\"this key starts at column 4, but its mapping's keys start at\ncolumn 0\"). synth's claims.yaml has this shape.\n\nAt a comment line shallower than the mapping, the parser looks past\ncomments and blank lines once: if the next content line still belongs\nto the mapping (at or past its column), the whole run is trivia inside\nit, consumed up to that line's own indent so the tab check still sees\nit. Otherwise the mapping ends as before, so a section comment above\nthe next outer key stays outside the mapping above it, and an edit that\nappends to that mapping does not land below the comment. One lookahead\nper run keeps it linear: 200,000 comment lines parse in 0.3 s (a\nlookahead per line took 2.7 s for 20,000).\n\nConfirmed with:\n- tests from the reported input, the comment's place in the tree for\n  both shapes, a tab after a comment run, and a 200,000-line run; red\n  before the fix\n- a negative control and 11 hand-applied mutants of the new code: each\n  turns the suite red or hangs it past the timeout\n- rivet-yaml 131 lib tests; yaml-test-suite unchanged (0 wrong)\n- rivet-core yaml/mutate lib tests (192), yaml_roundtrip (20) and\n  proptest_yaml (4), which edit through the tree\n- 5,025 YAML files in 52 pulseengine checkouts: no output changed,\n  none newly refused\n\nFixes: REQ-346\n\n\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-12T12:05:33Z",
          "tree_id": "3e808c3577e205856487a824b0ebfcc555cc489b",
          "url": "https://github.com/pulseengine/rivet/commit/837d9b3c8ad4a86a7e8ac0ede64387d668c729ec"
        },
        "date": 1797079880558,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61216,
            "range": "± 414",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 730595,
            "range": "± 12867",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9924306,
            "range": "± 79483",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1187,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14523,
            "range": "± 116",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 298976,
            "range": "± 15084",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 56,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 56,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 56,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1966649,
            "range": "± 11186",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 122998,
            "range": "± 589",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1515336,
            "range": "± 8064",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 25963126,
            "range": "± 1263490",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 567846,
            "range": "± 3741",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13927684,
            "range": "± 117319",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 882072900,
            "range": "± 4974319",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2850,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32103,
            "range": "± 192",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 791006,
            "range": "± 11004",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41918,
            "range": "± 207",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 460197,
            "range": "± 3827",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5989261,
            "range": "± 114659",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 597,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 10201,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 266782,
            "range": "± 1165",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21251,
            "range": "± 92",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 124633,
            "range": "± 841",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1136562,
            "range": "± 7499",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "92de725cf9d8a18e1c4942d55ff461a86b6221c9",
          "message": "fix(yaml_edit): rivet link inserts before the inter-artifact blank line (#1245) (#1425)\n\n* fix(yaml_edit): rivet link inserts before the inter-artifact blank line\n\nadd_link skipped blank lines while scanning the links block and\ninserted at block_end, so the new entry landed below the blank line\nthat separates two artifacts and became part of the next artifact's\nvisual block (#1245). The insertion point is now the line after the\nlast line deeper than `links:`; blank lines after it stay after the\nnew entry.\n\nrivet link, rivet unlink+link, batch mutations and the MCP server all\ngo through this path (mutate.rs add_link_yaml / add_link_to_file,\nmcp.rs).\n\nThe regression test uses the reported REQ-040/REQ-050 input with the\nexact expected output, plus unlink-then-link, three blank lines, the\nlast artifact with trailing blanks, a field after links and a blank\nline between two existing links. It is red on main and green with the\nfix. 6 of 6 hand mutants of the new loop are caught.\n\nFixes: REQ-034\nVerifies: REQ-034\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* test(yaml_edit): add_link under an empty links: key\n\nThe merge-queue mutation gate found that no test reaches add_link's\ninitial insertion point (links_line + 1): every case had at least one\nlink under links:, so links_line - 1 and links_line * 1 survived. The\nnew case adds a link under an empty links: key and checks it lands\ndirectly below the key, before the inter-artifact blank line. Both\nmutants now fail the test.\n\nVerifies: REQ-034\nRefs: REQ-034\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-16T12:39:10Z",
          "tree_id": "f1b36a3cb5f52ee88175e465946be2d49ed1455a",
          "url": "https://github.com/pulseengine/rivet/commit/92de725cf9d8a18e1c4942d55ff461a86b6221c9"
        },
        "date": 1797426333357,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 82059,
            "range": "± 880",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 956335,
            "range": "± 7351",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 17918535,
            "range": "± 1221494",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1593,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 19222,
            "range": "± 360",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 418205,
            "range": "± 3984",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 77,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 77,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 77,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2604013,
            "range": "± 12718",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 168102,
            "range": "± 2719",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1940181,
            "range": "± 15994",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 37521683,
            "range": "± 927195",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 756891,
            "range": "± 5036",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 19941514,
            "range": "± 299165",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1303185166,
            "range": "± 4746608",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3958,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 42501,
            "range": "± 246",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 949271,
            "range": "± 11096",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 59725,
            "range": "± 368",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 592158,
            "range": "± 3604",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 9354932,
            "range": "± 435291",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 896,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 12274,
            "range": "± 107",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 334574,
            "range": "± 3061",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 28314,
            "range": "± 745",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 176036,
            "range": "± 852",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1583920,
            "range": "± 11582",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "beda65850484ea7e0ef6807d52b0b3e54e2f0de4",
          "message": "fix(stamp): --reviewed-by keeps created-by; refuse --set-field provenance.* (#1358) (#1426)\n\n* fix(stamp): --reviewed-by keeps created-by; refuse --set-field provenance.*\n\nrivet stamp <ID> --reviewed-by <who> is the only CLI path to the\nprovenance.reviewed-by field the ai-generated-needs-review rule asks\nfor, but --created-by defaulted to ai-assisted and was always written,\nso recording a reviewer turned created-by: human into ai-assisted.\n--created-by is now optional; merge_provenance keeps a stored value\nand writes ai-assisted only when the artifact has none.\n\nrivet modify --set-field provenance.reviewed-by=x stored a literal\ndotted key under fields: that no rule reads (#1358). validate_modify\nnow refuses a set_fields key whose first segment is a reserved\ntop-level key, and for provenance the error names rivet stamp.\n\nRewriting a provenance block that was the artifact's last field also\ndeleted the blank line before the next artifact (merge_provenance and\nset_provenance); the replaced range no longer includes trailing blank\nlines.\n\nTests built from the issue's commands: a yaml_edit test with exact\nexpected output, a validate_modify test, and a CLI test that checks\nthe refused modify leaves the file byte-identical and stamp keeps\ncreated-by: human. 7 of 9 hand mutants caught; the two survivors\n(> to >= on the blank-trim bound) are equivalent because the bound\nline is the provenance: key itself. cli_commands 277 passed.\n\nFixes: REQ-337\nVerifies: REQ-337\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* refactor(yaml_edit): one helper keeps a field's trailing blank lines\n\nThe merge-queue mutation gate left 4 mutants of the two blank-trim\nloops alive (> to >=, prov_line + 1 to - 1 and * 1): the bound only\never reaches the provenance: key line, which is never blank, so the\nmutants are equivalent but still count. end_before_trailing_blanks\nfinds the last non-blank line of the range with rposition over a range\nthat starts at the key line, so there is no bound left to mutate.\nset_provenance and merge_provenance both use it.\n\nFixes: REQ-337\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-16T18:51:16Z",
          "tree_id": "a73bc57ff6d4d9070594e75e58a85771458b59f4",
          "url": "https://github.com/pulseengine/rivet/commit/beda65850484ea7e0ef6807d52b0b3e54e2f0de4"
        },
        "date": 1797448926485,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 79784,
            "range": "± 540",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 1007214,
            "range": "± 18545",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 23938138,
            "range": "± 854078",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1665,
            "range": "± 17",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 19323,
            "range": "± 96",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 381599,
            "range": "± 3048",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 87,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 87,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 87,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2516093,
            "range": "± 12772",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 158742,
            "range": "± 963",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1974448,
            "range": "± 71140",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 45748928,
            "range": "± 1281669",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 745404,
            "range": "± 10509",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 19439979,
            "range": "± 524620",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1085553968,
            "range": "± 4061408",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4047,
            "range": "± 22",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 42005,
            "range": "± 309",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 866326,
            "range": "± 27022",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 54257,
            "range": "± 635",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 602971,
            "range": "± 4862",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 11403273,
            "range": "± 308840",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 854,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 12242,
            "range": "± 136",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 352920,
            "range": "± 2856",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 27953,
            "range": "± 148",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 172093,
            "range": "± 607",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1580267,
            "range": "± 54192",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "0f9adce26069807ea20257a1b0c13505867dbe8b",
          "message": "feat(aspice): swe1-allocated-to-swe2 reports a sw-req with no architecture element (#1427)\n\nswe2-allocated-from-swe1 asks only whether each sw-arch-component is\nallocated from a requirement, so it read 100% while most sw-req had no\narchitecture element (#1403: 108 of 369 in gale, 90 of 322 in relay).\nThe reverse rule, in the backlink form of swe1-has-verification, reports\neach sw-req that no sw-arch-component is allocated from. It is a warning\nfor every project loading aspice, as the owner decided on 2026-12-05;\nthe per-project flip to error is a separate change. aspice 0.3.0 to\n0.4.0; docs/reference/schema/aspice.md regenerated.\n\nrivet coverage (text and json) and the HTML export's coverage page show\nthe rule through the generic coverage table. A rivet-core test checks\nthe rule fires at warning on the unallocated sw-req only, and fails with\nthe rule renamed out of the schema. A CLI test runs the issue's kill\ncriterion: coverage 1/2 with SWR-2 uncovered, and one more unallocated\nsw-req makes it 1/3 with exactly one more warning.\n\nImplements: REQ-010\nVerifies: REQ-010\n\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-16T20:27:51Z",
          "tree_id": "14d9b5676e7709053ae2e1b30560b5b74edbfc95",
          "url": "https://github.com/pulseengine/rivet/commit/0f9adce26069807ea20257a1b0c13505867dbe8b"
        },
        "date": 1797454013015,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 60983,
            "range": "± 984",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 734312,
            "range": "± 3100",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9929867,
            "range": "± 520705",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1227,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14139,
            "range": "± 56",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 300379,
            "range": "± 23792",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1964180,
            "range": "± 8192",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 121826,
            "range": "± 505",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1487441,
            "range": "± 13625",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 25644623,
            "range": "± 2061090",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 546894,
            "range": "± 1990",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12091858,
            "range": "± 71241",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 757537095,
            "range": "± 5745679",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2886,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31754,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 815134,
            "range": "± 8767",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42302,
            "range": "± 373",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 461447,
            "range": "± 1284",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5842216,
            "range": "± 256529",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 650,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 9310,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 288205,
            "range": "± 1507",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21479,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 125489,
            "range": "± 413",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1127101,
            "range": "± 5348",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "93275265d80c719c7aee85c5e215e06ec3c8834b",
          "message": "fix(experiment): read a card at a later tag the way its source format loads it (#1429)\n\nREQ-430 round-34 finding 5. The later-tag check and the check of copies\nheld at other tags compared a card with its freeze under both loaders'\nreadings and accepted either. In a generic-yaml source a card frozen\nwith seeds: [\"-1\", 2] and held at a later tag as seeds: [-1, 2] passed,\nbecause the stpa-yaml reading keeps -1 as the text \"-1\"; the generic\nloader the source uses reads the integer.\n\nEach card source now carries its reading (generic, stpa-yaml, or both\nwhen unknown). A tag's own rivet.yaml decides for the files it names;\ntoday's sources are the fallback, link targets and respelled sources\ninherit from the source that holds them, and a tree read whole with no\nconfig is read both ways. A file two sources load in different formats\nis still read both ways. A tag with no rivet.yaml is read whole, and\nthat fallback adds no reading of its own: a file today's source loads\nkeeps its reading (round-35 finding 1), and a file nothing else loads\nis read both ways. Block-identity lookups keep both readings, and\nso does the freeze-tag presence check, whose comparison already goes\nthrough the project's own loaders.\n\nThe regression test is the round-34 reviewer's repro (generic-yaml:\nv2 is reported) with an stpa-yaml control (clean). It fails on main and\nwhen both changed sites are reverted; either site alone catches it. A\nthird test drops rivet.yaml at v2 and fails with the fallback read\nboth ways. A second test pins the freeze-tag comparison, and a unit test covers the\nreading helpers. experiment tests 144 + 3 pass, experiment_card CLI 14.\n\nThe readings travel outside ExperimentScope, whose fields are public:\na new field breaks a struct literal (cargo-semver-checks\nconstructible_struct_adds_field). rivet validate calls the new\nvalidate_experiments_by_source_format with the project's sources; the\nexisting entry points keep their signatures and read both ways.\nConfirmed with cargo semver-checks against origin/main: no semver\nupdate required.\n\nFixes: REQ-430\nVerifies: REQ-430\n\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-18T06:08:28Z",
          "tree_id": "3e194f6ae77a4a2f68628c0df4c1a156412147dc",
          "url": "https://github.com/pulseengine/rivet/commit/93275265d80c719c7aee85c5e215e06ec3c8834b"
        },
        "date": 1797577390367,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68863,
            "range": "± 553",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 748216,
            "range": "± 5975",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 11843812,
            "range": "± 339062",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1497,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17803,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 275533,
            "range": "± 1637",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2012390,
            "range": "± 5827",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 133296,
            "range": "± 887",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1516528,
            "range": "± 42008",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 22136444,
            "range": "± 264661",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 580490,
            "range": "± 3885",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12926675,
            "range": "± 137146",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 865758090,
            "range": "± 7418828",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3315,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 36157,
            "range": "± 93",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 642342,
            "range": "± 5057",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 44186,
            "range": "± 640",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 497559,
            "range": "± 1967",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6117323,
            "range": "± 40681",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 828,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11168,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 202300,
            "range": "± 507",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20885,
            "range": "± 121",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123056,
            "range": "± 858",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1118297,
            "range": "± 19249",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "3c58b519b1b00e22bdbbedcbbd97333fd7ff9795",
          "message": "build(deps): wasmtime 51.0.2 for RUSTSEC-2026-0691, -0692, -0693 (#1431)\n\n* build(deps): wasmtime 51.0.2 for RUSTSEC-2026-0691, -0692, -0693\n\nThe three advisories of 2026-12-17 cover wasmtime 51.0.1, which\nrivet-core embeds behind the `wasm` feature: a nested entry on an\nasync fiber can abort the host (0691), Winch table.copy/fill/init can\nlet a guest corrupt host memory (0692), and GC on another thread can\nmiss stack roots and make the host panic (0693). 51.0.2 is patched for\nall three.\n\nwasmtime and wasmtime-wasi move together because their internal crates\nare pinned with `=`; cargo update moved 32 packages, all in the\nwasmtime, cranelift, pulley and wiggle family, and nothing else.\ncargo audit now reports only RUSTSEC-2026-0462 (rmcp), which deny.toml\nalready ignores with its assessment. compose-witness/ and fuzz/ have\nno wasmtime in their lockfiles. The wasmtime CLI pin in ci.yml moves\non a separate branch, since workflow changes go through the owner.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* build(deps): import the Bytecode Alliance audits for wasmtime 51.0.2\n\ncargo vet failed on the bump: the 32 crates at 51.0.2 / 0.138.2 had no\naudit. `cargo vet` refreshed imports.lock from the Bytecode Alliance's\npublished audits, which cover them as they covered 51.0.1; it also\ndropped two wasm-tools 0.261.0 publisher entries no locked crate uses\n(the lock holds wasmparser and wasm-encoder at 0.244.0 and 0.263.0).\n`cargo vet --locked` now reports Vetting Succeeded.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* build(varve): covalent layer 2026.11.10 -> 2026.12.5 (wasmtime 51.0.2)\n\nThe 2026.11.10 layer dispatches a wasmtime covered by RUSTSEC-2026-0691,\n-0692 and -0693. Layer 2026.12.5 (covalent-layers#165) ships wasmtime\n51.0.2. Confirmed with a scratch pin: `varve install` laid down\n2026.12.5 at sha256:c132d2edadac835f12e8d718f854085b324e169a009e1dda3c003eb8a1a6c455,\n`varve verify` reports the signature and both composed layers\n(2026.11.50 from realm pulseengine, 2026.12.6 from pulseengine-wasm)\nverified, and the dispatched wasmtime prints 51.0.2.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-18T18:25:25Z",
          "tree_id": "7b6df8d868fcc3623e8a3f49d3432bda05212c50",
          "url": "https://github.com/pulseengine/rivet/commit/3c58b519b1b00e22bdbbedcbbd97333fd7ff9795"
        },
        "date": 1797637093120,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68212,
            "range": "± 342",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 728217,
            "range": "± 4539",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 14933071,
            "range": "± 2728998",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1507,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17761,
            "range": "± 94",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 272990,
            "range": "± 1770",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2034614,
            "range": "± 11649",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 132822,
            "range": "± 662",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1509455,
            "range": "± 14532",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 22041382,
            "range": "± 1378964",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 577975,
            "range": "± 5942",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12967474,
            "range": "± 155299",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 886990040,
            "range": "± 10278898",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3308,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35939,
            "range": "± 697",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 631600,
            "range": "± 4513",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 45599,
            "range": "± 100",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 511152,
            "range": "± 5252",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6199985,
            "range": "± 187977",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 778,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11236,
            "range": "± 75",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 200867,
            "range": "± 790",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21011,
            "range": "± 155",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123140,
            "range": "± 557",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1113237,
            "range": "± 19102",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e00db9097a9c2c8d2683752ba16a3d9d553af6f0",
          "message": "ci: install wasmtime 51.0.2 (RUSTSEC-2026-0691, -0692, -0693) (#1437)\n\nThe wasm-component job runs the rivet CLI under the wasmtime CLI pinned\nat 51.0.1, which the three advisories of 2026-12-17 cover: a nested\nentry on an async fiber can abort the host, Winch table ops can corrupt\nhost memory, and GC on another thread can make the host panic. 51.0.2\nfixes all three.\n\nThe sha256 is the x86_64-linux tarball of v51.0.2, checked against a\nlocal download and the release asset digest. The step comment says the\nCLI tracks the version rivet-core embeds; the Cargo.lock bump is a\nseparate PR.\n\n\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-19T11:56:40Z",
          "tree_id": "de72168f076fbd0f42c418a4cb2509f3904ca05e",
          "url": "https://github.com/pulseengine/rivet/commit/e00db9097a9c2c8d2683752ba16a3d9d553af6f0"
        },
        "date": 1797683955454,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61227,
            "range": "± 769",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 736717,
            "range": "± 3181",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9783990,
            "range": "± 186960",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1210,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14285,
            "range": "± 130",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 389728,
            "range": "± 2100",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 59,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1953273,
            "range": "± 7953",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127391,
            "range": "± 730",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1567286,
            "range": "± 48347",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21440464,
            "range": "± 132084",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 556549,
            "range": "± 2866",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13010144,
            "range": "± 101720",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 795997565,
            "range": "± 8500990",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2950,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31687,
            "range": "± 80",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 829371,
            "range": "± 7973",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 40836,
            "range": "± 116",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 443247,
            "range": "± 3140",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5740086,
            "range": "± 23180",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 635,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8611,
            "range": "± 57",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 290379,
            "range": "± 2165",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21393,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123256,
            "range": "± 670",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1102047,
            "range": "± 11153",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "9c8e6ecd411040f038c93124f365277c4a83a742",
          "message": "fix(yaml): an anchor before a flow pair names its key (#1433)\n\n* test: reproduce an anchor before a flow pair naming the mapping\n\nIn a flow sequence the anchor before an implicit pair belongs to the key, and the alias resolves to the one-pair mapping instead.\n\nVerifies: REQ-346\nCo-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* fix(yaml): an anchor before a flow pair names its key\n\nIn a flow sequence, `[&x a: 1, *x]`, the anchor belongs to the implicit\nkey `a` (YAML 1.2 §7.4.2, ns-flow-pair), so `*x` is \"a\" (libyaml reads\n`[{a: 1}, a]`). The parser bumped the anchor and took a fresh checkpoint\nafter it, so the pair's Mapping node started after the anchor and the\ndeserializer pinned the anchor on the whole pair.\n\nThe flow-sequence loop now holds the checkpoint taken before an anchor.\nA pair started at it puts the anchor inside its Key node, which\n`content()` already reads as an anchored key. An anchored plain item or\nnested collection starts no node at that checkpoint, so it is anchored\nexactly as before.\n\nThe review's reproducer passes, rivet-yaml's suites (including the\nyaml-test-suite oracle) pass, and cli_commands yaml: 14 passed.\n\nFixes: REQ-346\nVerifies: REQ-346\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* feat(artifacts): REQ-433 and DD-088 put the anchor fix in v0.44.1's scope\n\n`rivet release status v0.44.1` read cuttable while the three review\ndefects the v0.44.0 notes moved to 0.44.1 had no artifact in it, so it\ncould not see them. REQ-433 states the defect and its acceptance,\nrelease v0.44.1, verified by the regression test's marker; DD-088\nrecords how it is fixed and satisfies it, as DD-087 does for REQ-432.\n\nrivet validate PASS; traceability ratchet against main: 0 new findings;\nrelease status v0.44.1 now lists 4 artifacts.\n\nImplements: REQ-433\nVerifies: REQ-433\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: Ralf Anton Beier <ralf_beier@me.com>\nCo-authored-by: Claude Fable 5.2 <noreply@anthropic.com>\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>",
          "timestamp": "2026-12-22T19:33:34Z",
          "tree_id": "c6ac5b5648fe0f44deacd414159544dceef9bbbc",
          "url": "https://github.com/pulseengine/rivet/commit/9c8e6ecd411040f038c93124f365277c4a83a742"
        },
        "date": 1797970919018,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68109,
            "range": "± 1296",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 731449,
            "range": "± 4656",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 18555015,
            "range": "± 1296249",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1487,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17760,
            "range": "± 164",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 279897,
            "range": "± 1202",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2034471,
            "range": "± 59082",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 134122,
            "range": "± 1493",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1577730,
            "range": "± 43313",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 35793075,
            "range": "± 2925960",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 577925,
            "range": "± 6514",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 14034629,
            "range": "± 302351",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 887749247,
            "range": "± 10569413",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3391,
            "range": "± 64",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 36370,
            "range": "± 251",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 641038,
            "range": "± 13779",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 44359,
            "range": "± 173",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 513513,
            "range": "± 2158",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8193187,
            "range": "± 539921",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 799,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11400,
            "range": "± 164",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 205789,
            "range": "± 4703",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21832,
            "range": "± 306",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 130721,
            "range": "± 3030",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1193862,
            "range": "± 22431",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "359794617+pulseengine-agents[bot]@users.noreply.github.com",
            "name": "pulseengine-agents[bot]",
            "username": "pulseengine-agents[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "73556ade63d671e548400623fddd4137e43ca7ef",
          "message": "fix(yaml): parse time grows linearly; text is no longer cut at a # (#1445)\n\n* fix(yaml): parse time grows linearly with the length of a value\n\nLook-ahead and position lookups in the parser run once per value instead of\nonce per line. A test holds long values to a time limit. An error on a line\nafter blank lines inside a value is reported once; it was repeated for each\nblank line.\n\nFixes: REQ-028\nVerifies: REQ-346\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* fix(yaml): limit the text aliases repeat per document\n\nA document's aliases may expand to 16,000,000 bytes of text in total; past\nthat it is refused like one past the node limit, with an error that names\nthe alias, the limit and what to do. An anchor and its aliases share one\nnode instead of holding copies.\n\nFixes: REQ-346\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* fix(yaml): refuse a lone carriage return, look columns up by position\n\nYAML breaks a line at a carriage return alone. Block scalars did not, and\nlost their text, so such a document is now an error; its tree is still\nbuilt. A token's column is looked up in a table of line starts, and a float\nhashes by its value.\n\nFixes: REQ-028, REQ-346\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n* fix(yaml): text is no longer cut at a `#` or below a block scalar header\n\nOn a wrapped line of plain text, a `#` right after a bracket, `|`, `>`, `,`\nor a closing quote started a comment, so `[#12](url)` cut the value at the\n`[` without an error. The lexer now knows where a wrapped value or a block\nscalar ends; inside, such a `#` is text and a bracket opens no collection.\n\nA comment or trailing spaces after `|-` counted as the text's first line,\nand the text below was lost or refused.\n\nThe tests also cover four changes that the mutation check of the commits\nbefore this one left standing. One could not alter any result: the loop over\nblank lines is now simpler, and that line is gone.\n\nFixes: REQ-346\nRefs: REQ-028\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjc2eE5UAjixxptFkdZ\n\n---------\n\nCo-authored-by: pulseengine-agent (rivet) <363721516+pulseengine-agent@users.noreply.github.com>\nCo-authored-by: Claude Opus 5.6 <noreply@anthropic.com>",
          "timestamp": "2026-12-23T03:56:28Z",
          "tree_id": "3c7e58ead226f6f1ab1aa9aa1cea6bb16febcfba",
          "url": "https://github.com/pulseengine/rivet/commit/73556ade63d671e548400623fddd4137e43ca7ef"
        },
        "date": 1798004530280,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 48015,
            "range": "± 868",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 554987,
            "range": "± 22599",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9430527,
            "range": "± 509751",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 990,
            "range": "± 14",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 12227,
            "range": "± 134",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 229744,
            "range": "± 3893",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 46,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 46,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 46,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1788044,
            "range": "± 27773",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 108227,
            "range": "± 4564",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1216625,
            "range": "± 25179",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 16876133,
            "range": "± 2479825",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 424162,
            "range": "± 4016",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 8959324,
            "range": "± 412371",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 572771031,
            "range": "± 10264566",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2487,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 26706,
            "range": "± 713",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 479042,
            "range": "± 7800",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 32436,
            "range": "± 549",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 355470,
            "range": "± 6828",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5013761,
            "range": "± 906829",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 505,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 7131,
            "range": "± 291",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 125807,
            "range": "± 4773",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 16397,
            "range": "± 334",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 89313,
            "range": "± 1702",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 800289,
            "range": "± 15690",
            "unit": "ns/iter"
          }
        ]
      }
    ]
  }
}