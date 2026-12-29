// SAFETY-REVIEW (SCRC Phase 1, DD-058): Integration test / bench code.
// Tests legitimately use unwrap/expect/panic/assert-indexing patterns
// because a test failure should panic with a clear stack. Blanket-allow
// the Phase 1 restriction lints at crate scope; real risk analysis for
// these lints is carried by production code in rivet-core/src and
// rivet-cli/src, not by the test harnesses.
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

//! Integration tests (SWE.5 level) — cross-module integration verification.
//!
//! These tests exercise the full pipeline: loading schemas, importing artifacts,
//! building the store and link graph, validating, computing matrices, and querying.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rivet_core::adapter::{Adapter, AdapterConfig, AdapterSource};
use rivet_core::diff::{ArtifactDiff, DiagnosticDiff};
use rivet_core::formats::generic::GenericYamlAdapter;
use rivet_core::links::LinkGraph;
use rivet_core::matrix::{self, Direction};
use rivet_core::model::{Artifact, Link};
use rivet_core::query::{self, Query};
use rivet_core::reqif::ReqIfAdapter;
use rivet_core::schema::{Schema, Severity};
use rivet_core::store::Store;
use rivet_core::validate;

/// Project root — two levels up from rivet-core/tests/.
fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn load_schema_files(names: &[&str]) -> Schema {
    let schemas_dir = project_root().join("schemas");
    let mut files = Vec::new();
    for name in names {
        let path = schemas_dir.join(format!("{name}.yaml"));
        assert!(path.exists(), "schema file must exist: {}", path.display());
        files.push(Schema::load_file(&path).expect("load schema"));
    }
    Schema::merge(&files)
}

fn make_artifact(id: &str, art_type: &str, title: &str) -> Artifact {
    Artifact {
        id: id.into(),
        artifact_type: art_type.into(),
        title: title.into(),
        description: None,
        status: None,
        release: None,
        tags: vec![],
        links: vec![],
        fields: BTreeMap::new(),
        fields_per_variant: Default::default(),
        provenance: None,
        source_file: None,
    }
}

fn make_artifact_full(
    id: &str,
    art_type: &str,
    title: &str,
    status: Option<&str>,
    tags: &[&str],
    links: Vec<Link>,
    fields: BTreeMap<String, rivet_yaml::Value>,
) -> Artifact {
    Artifact {
        id: id.into(),
        artifact_type: art_type.into(),
        title: title.into(),
        description: Some(format!("Description for {id}")),
        status: status.map(|s| s.to_string()),
        release: None,
        tags: tags.iter().map(|t| t.to_string()).collect(),
        links,
        fields,
        fields_per_variant: Default::default(),
        provenance: None,
        source_file: None,
    }
}

// ── Dogfood validation ──────────────────────────────────────────────────

/// Load the project's own rivet.yaml, schemas, and artifacts, then validate.
/// The project should pass validation (no errors, only warnings are acceptable).
// rivet: verifies REQ-003
#[test]
fn test_dogfood_validate() {
    let root = project_root();
    let config =
        rivet_core::load_project_config(&root.join("rivet.yaml")).expect("load rivet.yaml");

    assert_eq!(config.project.name, "rivet");

    let schema =
        rivet_core::load_schemas(&config.project.schemas, &root.join("schemas")).expect("schemas");

    let mut store = Store::new();
    for source in &config.sources {
        let artifacts = rivet_core::load_artifacts(source, &root, &schema).expect("load artifacts");
        for a in artifacts {
            store.upsert(a);
        }
    }

    assert!(
        !store.is_empty(),
        "dogfood store must have at least one artifact"
    );

    let graph = LinkGraph::build(&store, &schema);
    let diagnostics = validate::validate(&store, &schema, &graph);

    let errors: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();

    if !errors.is_empty() {
        for e in &errors {
            eprintln!("{e}");
        }
    }
    assert!(
        errors.is_empty(),
        "dogfood validation must pass with no errors (found {})",
        errors.len()
    );
}

// ── Generic YAML roundtrip ──────────────────────────────────────────────

/// Create artifacts, export to generic YAML, reimport, verify identical content.
// rivet: verifies REQ-001
#[test]
fn test_generic_yaml_roundtrip() {
    let original = vec![
        make_artifact_full(
            "RT-001",
            "requirement",
            "Roundtrip test requirement",
            Some("approved"),
            &["roundtrip", "test"],
            vec![],
            {
                let mut f = BTreeMap::new();
                f.insert("priority".into(), rivet_yaml::Value::String("must".into()));
                f
            },
        ),
        make_artifact_full(
            "RT-002",
            "design-decision",
            "Roundtrip test decision",
            Some("draft"),
            &["test"],
            vec![Link {
                link_type: "satisfies".into(),
                target: "RT-001".into(),
                external: None,
            }],
            {
                let mut f = BTreeMap::new();
                f.insert(
                    "rationale".into(),
                    rivet_yaml::Value::String("For testing".into()),
                );
                f
            },
        ),
    ];

    let adapter = GenericYamlAdapter::new();
    let config = AdapterConfig::default();

    // Export
    let yaml_bytes = adapter.export(&original, &config).expect("export");
    let yaml_str = std::str::from_utf8(&yaml_bytes).expect("valid utf-8");
    assert!(yaml_str.contains("RT-001"));
    assert!(yaml_str.contains("RT-002"));

    // Reimport
    let reimported = adapter
        .import(&AdapterSource::Bytes(yaml_bytes), &config)
        .expect("reimport");

    assert_eq!(reimported.len(), original.len());

    for (orig, re) in original.iter().zip(reimported.iter()) {
        assert_eq!(orig.id, re.id);
        assert_eq!(orig.artifact_type, re.artifact_type);
        assert_eq!(orig.title, re.title);
        assert_eq!(orig.description, re.description);
        assert_eq!(orig.status, re.status);
        assert_eq!(orig.tags, re.tags);
        assert_eq!(orig.links.len(), re.links.len());
        for (ol, rl) in orig.links.iter().zip(re.links.iter()) {
            assert_eq!(ol.link_type, rl.link_type);
            assert_eq!(ol.target, rl.target);
        }
        assert_eq!(orig.fields, re.fields);
    }
}

// ── Schema merge preserves types ────────────────────────────────────────

/// Load common + stpa + aspice, verify all types from each are present.
// rivet: verifies REQ-010
#[test]
fn test_schema_merge_preserves_types() {
    let schema = load_schema_files(&["common", "stpa", "aspice"]);

    // STPA types
    let stpa_types = [
        "loss",
        "hazard",
        "sub-hazard",
        "system-constraint",
        "controller",
        "controlled-process",
        "control-action",
        "uca",
        "controller-constraint",
        "loss-scenario",
    ];
    for t in &stpa_types {
        assert!(
            schema.artifact_type(t).is_some(),
            "merged schema must contain STPA type '{t}'"
        );
    }

    // ASPICE types
    let aspice_types = [
        "stakeholder-req",
        "system-req",
        "system-arch-component",
        "sw-req",
        "sw-arch-component",
        "sw-detail-design",
        "unit-verification",
        "sw-integration-verification",
        "sw-verification",
        "sys-integration-verification",
        "sys-verification",
        "verification-execution",
        "verification-verdict",
    ];
    for t in &aspice_types {
        assert!(
            schema.artifact_type(t).is_some(),
            "merged schema must contain ASPICE type '{t}'"
        );
    }

    // Common link types
    let common_links = [
        "traces-to",
        "satisfies",
        "refines",
        "verifies",
        "implements",
        "derives-from",
    ];
    for l in &common_links {
        assert!(
            schema.link_type(l).is_some(),
            "merged schema must contain common link type '{l}'"
        );
    }

    // STPA link types
    assert!(schema.link_type("leads-to-loss").is_some());
    assert!(schema.link_type("prevents").is_some());
    assert!(schema.link_type("leads-to-hazard").is_some());

    // ASPICE link types
    assert!(schema.link_type("result-of").is_some());
    assert!(schema.link_type("part-of-execution").is_some());

    // Verify inverse mappings survive merge
    assert_eq!(schema.inverse_of("verifies"), Some("verified-by"));
    assert_eq!(schema.inverse_of("leads-to-loss"), Some("loss-caused-by"));
    assert_eq!(schema.inverse_of("result-of"), Some("has-result"));
}

// ── Cybersecurity schema merge ───────────────────────────────────────────

/// The cybersecurity schema loads and merges with common + aspice.
// rivet: verifies REQ-010
#[test]
fn test_cybersecurity_schema_merge() {
    let schema = load_schema_files(&["common", "aspice", "cybersecurity"]);

    // Cybersecurity types
    let sec_types = [
        "asset",
        "threat-scenario",
        "risk-assessment",
        "cybersecurity-goal",
        "cybersecurity-req",
        "cybersecurity-design",
        "cybersecurity-implementation",
        "cybersecurity-verification",
    ];
    for t in &sec_types {
        assert!(
            schema.artifact_type(t).is_some(),
            "merged schema must contain cybersecurity type '{t}'"
        );
    }

    // Cybersecurity link types
    assert!(schema.link_type("threatens").is_some());
    assert!(schema.link_type("assesses").is_some());

    // Inverse mappings
    assert_eq!(schema.inverse_of("threatens"), Some("threatened-by"));
    assert_eq!(schema.inverse_of("assesses"), Some("assessed-by"));

    // ASPICE types still present
    assert!(schema.artifact_type("sw-req").is_some());
    assert!(schema.artifact_type("unit-verification").is_some());

    // Common link types still present
    assert!(schema.link_type("mitigates").is_some());
    assert!(schema.link_type("verifies").is_some());
}

// ── Traceability matrix ─────────────────────────────────────────────────

/// Build a store with known artifacts and links, compute matrix, verify coverage.
// rivet: verifies REQ-004
#[test]
fn test_traceability_matrix() {
    let schema = load_schema_files(&["common", "stpa"]);
    let mut store = Store::new();

    // Two losses
    store
        .insert(make_artifact("L-1", "loss", "Loss 1"))
        .unwrap();
    store
        .insert(make_artifact("L-2", "loss", "Loss 2"))
        .unwrap();

    // Three hazards: two link to L-1, one links to L-2
    for (id, target) in [("H-1", "L-1"), ("H-2", "L-1"), ("H-3", "L-2")] {
        let mut h = make_artifact(id, "hazard", &format!("Hazard {id}"));
        h.links.push(Link {
            link_type: "leads-to-loss".into(),
            target: target.into(),
            external: None,
        });
        store.insert(h).unwrap();
    }

    let graph = LinkGraph::build(&store, &schema);

    // Forward: hazard -> loss via "leads-to-loss"
    let matrix = matrix::compute_matrix(
        &store,
        &graph,
        "hazard",
        "loss",
        "leads-to-loss",
        Direction::Forward,
    );
    assert_eq!(matrix.total, 3, "3 hazards total");
    assert_eq!(matrix.covered, 3, "all 3 hazards link to a loss");
    assert!((matrix.coverage_pct() - 100.0).abs() < f64::EPSILON);

    // Backward: loss <- hazard via "leads-to-loss"
    let back_matrix = matrix::compute_matrix(
        &store,
        &graph,
        "loss",
        "hazard",
        "leads-to-loss",
        Direction::Backward,
    );
    assert_eq!(back_matrix.total, 2, "2 losses total");
    assert_eq!(back_matrix.covered, 2, "both losses have backlinks");
    assert!((back_matrix.coverage_pct() - 100.0).abs() < f64::EPSILON);

    // Partial coverage: add a loss with no hazard link
    store
        .insert(make_artifact("L-3", "loss", "Uncovered loss"))
        .unwrap();
    let graph2 = LinkGraph::build(&store, &schema);
    let matrix2 = matrix::compute_matrix(
        &store,
        &graph2,
        "loss",
        "hazard",
        "leads-to-loss",
        Direction::Backward,
    );
    assert_eq!(matrix2.total, 3);
    assert_eq!(matrix2.covered, 2); // L-3 has no backlinks
    let expected_pct = (2.0 / 3.0) * 100.0;
    assert!(
        (matrix2.coverage_pct() - expected_pct).abs() < 0.01,
        "coverage should be ~66.67%, got {}",
        matrix2.coverage_pct()
    );
}

/// Empty matrix has 100% coverage (vacuously true).
// rivet: partially-verifies REQ-004
#[test]
fn test_traceability_matrix_empty() {
    let schema = load_schema_files(&["common"]);
    let store = Store::new();
    let graph = LinkGraph::build(&store, &schema);

    let matrix = matrix::compute_matrix(
        &store,
        &graph,
        "loss",
        "hazard",
        "leads-to-loss",
        Direction::Forward,
    );
    assert_eq!(matrix.total, 0);
    assert_eq!(matrix.covered, 0);
    assert!((matrix.coverage_pct() - 100.0).abs() < f64::EPSILON);
}

// ── Query filters ───────────────────────────────────────────────────────

/// Insert diverse artifacts and test filtering by type, status, tag,
/// has_link_type, and missing_link_type.
// rivet: verifies REQ-001
#[test]
fn test_query_filters() {
    let mut store = Store::new();

    store
        .insert(make_artifact_full(
            "A-1",
            "requirement",
            "Req 1",
            Some("approved"),
            &["safety"],
            vec![Link {
                link_type: "satisfies".into(),
                target: "A-3".into(),
                external: None,
            }],
            BTreeMap::new(),
        ))
        .unwrap();
    store
        .insert(make_artifact_full(
            "A-2",
            "requirement",
            "Req 2",
            Some("draft"),
            &["feature"],
            vec![],
            BTreeMap::new(),
        ))
        .unwrap();
    store
        .insert(make_artifact_full(
            "A-3",
            "design-decision",
            "Decision 1",
            Some("approved"),
            &["safety"],
            vec![],
            BTreeMap::new(),
        ))
        .unwrap();
    store
        .insert(make_artifact_full(
            "A-4",
            "feature",
            "Feature 1",
            None,
            &["feature", "safety"],
            vec![Link {
                link_type: "implements".into(),
                target: "A-3".into(),
                external: None,
            }],
            BTreeMap::new(),
        ))
        .unwrap();

    // Filter by type
    let q = Query {
        artifact_type: Some("requirement".into()),
        ..Default::default()
    };
    let results = query::execute(&store, &q);
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|a| a.artifact_type == "requirement"));

    // Filter by status
    let q = Query {
        status: Some("approved".into()),
        ..Default::default()
    };
    let results = query::execute(&store, &q);
    assert_eq!(results.len(), 2); // A-1 and A-3
    assert!(
        results
            .iter()
            .all(|a| a.status.as_deref() == Some("approved"))
    );

    // Filter by tag
    let q = Query {
        tag: Some("safety".into()),
        ..Default::default()
    };
    let results = query::execute(&store, &q);
    assert_eq!(results.len(), 3); // A-1, A-3, A-4

    // Filter by has_link_type
    let q = Query {
        has_link_type: Some("satisfies".into()),
        ..Default::default()
    };
    let results = query::execute(&store, &q);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].id, "A-1");

    // Filter by missing_link_type
    let q = Query {
        missing_link_type: Some("satisfies".into()),
        ..Default::default()
    };
    let results = query::execute(&store, &q);
    assert_eq!(results.len(), 3); // A-2, A-3, A-4

    // Combine filters: type + status
    let q = Query {
        artifact_type: Some("requirement".into()),
        status: Some("approved".into()),
        ..Default::default()
    };
    let results = query::execute(&store, &q);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].id, "A-1");

    // Combine filters: tag + has_link_type
    let q = Query {
        tag: Some("safety".into()),
        has_link_type: Some("implements".into()),
        ..Default::default()
    };
    let results = query::execute(&store, &q);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].id, "A-4");
}

// ── Link graph integration ──────────────────────────────────────────────

/// Verify backlinks, orphans, and reachability across a multi-type graph.
// rivet: verifies REQ-004
#[test]
fn test_link_graph_integration() {
    let schema = load_schema_files(&["common", "stpa"]);
    let mut store = Store::new();

    store
        .insert(make_artifact("L-1", "loss", "Loss 1"))
        .unwrap();

    let mut h = make_artifact("H-1", "hazard", "Hazard 1");
    h.links.push(Link {
        link_type: "leads-to-loss".into(),
        target: "L-1".into(),
        external: None,
    });
    store.insert(h).unwrap();

    let mut sc = make_artifact("SC-1", "system-constraint", "Constraint 1");
    sc.links.push(Link {
        link_type: "prevents".into(),
        target: "H-1".into(),
        external: None,
    });
    store.insert(sc).unwrap();

    // Orphan — no links in or out
    store
        .insert(make_artifact("ORPHAN-1", "loss", "Orphan loss"))
        .unwrap();

    let graph = LinkGraph::build(&store, &schema);

    // Forward links
    assert_eq!(graph.links_from("H-1").len(), 1);
    assert_eq!(graph.links_from("SC-1").len(), 1);
    assert_eq!(graph.links_from("L-1").len(), 0);

    // Backlinks
    let bl = graph.backlinks_to("L-1");
    assert_eq!(bl.len(), 1);
    assert_eq!(bl[0].source, "H-1");
    assert_eq!(bl[0].link_type, "leads-to-loss");
    assert_eq!(bl[0].inverse_type.as_deref(), Some("loss-caused-by"));

    let bl_h = graph.backlinks_to("H-1");
    assert_eq!(bl_h.len(), 1);
    assert_eq!(bl_h[0].source, "SC-1");

    // Orphans
    let orphans = graph.orphans(&store);
    assert_eq!(orphans.len(), 1);
    assert_eq!(orphans[0], "ORPHAN-1");

    // No broken links
    assert!(graph.broken.is_empty());

    // Reachability
    let reachable = graph.reachable("SC-1", "prevents");
    assert_eq!(reachable, vec!["H-1".to_string()]);
}

// ── Validation of ASPICE types ──────────────────────────────────────────

/// Verify that ASPICE traceability rules fire correctly.
// rivet: verifies REQ-004
#[test]
fn test_aspice_traceability_rules() {
    let schema = load_schema_files(&["common", "aspice"]);
    let mut store = Store::new();

    // Create a minimal ASPICE chain: stakeholder-req -> system-req -> sw-req
    store
        .insert(make_artifact(
            "STKH-1",
            "stakeholder-req",
            "Stakeholder need",
        ))
        .unwrap();

    let mut sys_req = make_artifact("SYSREQ-1", "system-req", "System requirement");
    sys_req.links.push(Link {
        link_type: "derives-from".into(),
        target: "STKH-1".into(),
        external: None,
    });
    store.insert(sys_req).unwrap();

    let mut sw_req = make_artifact("SWREQ-1", "sw-req", "Software requirement");
    sw_req.links.push(Link {
        link_type: "derives-from".into(),
        target: "SYSREQ-1".into(),
        external: None,
    });
    store.insert(sw_req).unwrap();

    // SW req without derives-from (should trigger error)
    store
        .insert(make_artifact("SWREQ-BAD", "sw-req", "Missing derivation"))
        .unwrap();

    let graph = LinkGraph::build(&store, &schema);
    let diagnostics = validate::validate(&store, &schema, &graph);

    let errors: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();

    // SWREQ-BAD should have an error for missing derives-from
    let swreq_bad_errors: Vec<_> = errors
        .iter()
        .filter(|d| d.artifact_id.as_deref() == Some("SWREQ-BAD"))
        .collect();
    assert!(
        !swreq_bad_errors.is_empty(),
        "SWREQ-BAD must have validation errors for missing derives-from"
    );
}

// ── Store upsert ────────────────────────────────────────────────────────

/// Verify that upsert correctly overwrites an existing artifact.
// rivet: verifies REQ-001
#[test]
fn test_store_upsert_overwrites() {
    let mut store = Store::new();

    store
        .insert(make_artifact("U-1", "loss", "Original"))
        .unwrap();
    assert_eq!(store.get("U-1").unwrap().title, "Original");

    store.upsert(make_artifact("U-1", "loss", "Updated"));
    assert_eq!(store.get("U-1").unwrap().title, "Updated");
    assert_eq!(store.len(), 1);
    assert_eq!(store.by_type("loss").len(), 1);
}

/// Verify that upsert with type change updates the by_type index.
// rivet: verifies REQ-001
#[test]
fn test_store_upsert_type_change() {
    let mut store = Store::new();

    store
        .insert(make_artifact("TC-1", "loss", "Was a loss"))
        .unwrap();
    assert_eq!(store.by_type("loss").len(), 1);
    assert_eq!(store.by_type("hazard").len(), 0);

    store.upsert(make_artifact("TC-1", "hazard", "Now a hazard"));
    assert_eq!(store.by_type("loss").len(), 0);
    assert_eq!(store.by_type("hazard").len(), 1);
    assert_eq!(store.len(), 1);
}

// ── ReqIF roundtrip ─────────────────────────────────────────────────────

/// Create artifacts with links and fields, export to ReqIF XML, reimport,
/// verify that all data survives the round-trip.
// rivet: verifies REQ-005
#[test]
fn test_reqif_roundtrip() {
    let original = vec![
        make_artifact_full(
            "REQ-001",
            "requirement",
            "Memory isolation requirement",
            Some("approved"),
            &["safety", "core"],
            vec![],
            {
                let mut f = BTreeMap::new();
                f.insert("priority".into(), rivet_yaml::Value::String("must".into()));
                f
            },
        ),
        make_artifact_full(
            "REQ-002",
            "requirement",
            "Access control",
            Some("draft"),
            &["security"],
            vec![Link {
                link_type: "derives-from".into(),
                target: "REQ-001".into(),
                external: None,
            }],
            BTreeMap::new(),
        ),
        make_artifact_full(
            "TC-001",
            "test-case",
            "Verify memory isolation",
            None,
            &[],
            vec![Link {
                link_type: "verifies".into(),
                target: "REQ-001".into(),
                external: None,
            }],
            BTreeMap::new(),
        ),
    ];

    let adapter = ReqIfAdapter::new();
    let config = AdapterConfig::default();

    // Export
    let xml_bytes = adapter.export(&original, &config).expect("export to ReqIF");
    let xml_str = std::str::from_utf8(&xml_bytes).expect("valid utf-8");

    // Verify XML structure
    assert!(
        xml_str.contains("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"),
        "must have XML declaration"
    );
    assert!(xml_str.contains("REQ-IF"), "must have REQ-IF root element");
    assert!(
        xml_str.contains("THE-HEADER"),
        "must have THE-HEADER element"
    );
    assert!(
        xml_str.contains("SPEC-OBJECTS"),
        "must have SPEC-OBJECTS element"
    );
    assert!(
        xml_str.contains("SPEC-RELATIONS"),
        "must have SPEC-RELATIONS element"
    );
    assert!(
        xml_str.contains("SPEC-OBJECT-TYPE"),
        "must have SPEC-OBJECT-TYPE"
    );
    assert!(
        xml_str.contains("SPEC-RELATION-TYPE"),
        "must have SPEC-RELATION-TYPE"
    );
    assert!(
        xml_str.contains("http://www.omg.org/spec/ReqIF/20110401/reqif.xsd"),
        "must use ReqIF 1.2 namespace"
    );
    assert!(
        xml_str.contains("DATATYPE-DEFINITION-STRING"),
        "must have DATATYPES"
    );

    // Reimport
    let reimported = adapter
        .import(&AdapterSource::Bytes(xml_bytes), &config)
        .expect("reimport from ReqIF");

    assert_eq!(
        reimported.len(),
        original.len(),
        "artifact count must match"
    );

    for (orig, re) in original.iter().zip(reimported.iter()) {
        assert_eq!(orig.id, re.id, "id mismatch for {}", orig.id);
        assert_eq!(
            orig.artifact_type, re.artifact_type,
            "artifact_type mismatch for {}",
            orig.id
        );
        assert_eq!(orig.title, re.title, "title mismatch for {}", orig.id);
        assert_eq!(
            orig.description, re.description,
            "description mismatch for {}",
            orig.id
        );
        assert_eq!(orig.status, re.status, "status mismatch for {}", orig.id);
        assert_eq!(orig.tags, re.tags, "tags mismatch for {}", orig.id);
        assert_eq!(
            orig.links.len(),
            re.links.len(),
            "links count mismatch for {}",
            orig.id
        );
        for (ol, rl) in orig.links.iter().zip(re.links.iter()) {
            assert_eq!(ol.link_type, rl.link_type, "link_type mismatch");
            assert_eq!(ol.target, rl.target, "link target mismatch");
        }
        assert_eq!(orig.fields, re.fields, "fields mismatch for {}", orig.id);
    }
}

/// Verify that ReqIF-exported artifacts can be loaded into a Store and
/// participate in link-graph analysis.
// rivet: verifies REQ-005
#[test]
fn test_reqif_store_integration() {
    let artifacts = vec![
        make_artifact_full(
            "SYS-001",
            "system-req",
            "System requirement",
            Some("approved"),
            &[],
            vec![],
            BTreeMap::new(),
        ),
        make_artifact_full(
            "SW-001",
            "sw-req",
            "Software requirement",
            Some("approved"),
            &[],
            vec![Link {
                link_type: "derives-from".into(),
                target: "SYS-001".into(),
                external: None,
            }],
            BTreeMap::new(),
        ),
    ];

    let adapter = ReqIfAdapter::new();
    let config = AdapterConfig::default();

    // Export then reimport via ReqIF.
    let xml_bytes = adapter.export(&artifacts, &config).expect("export");
    let reimported = adapter
        .import(&AdapterSource::Bytes(xml_bytes), &config)
        .expect("reimport");

    // Load into a store.
    let mut store = Store::new();
    for a in reimported {
        store.upsert(a);
    }

    assert_eq!(store.len(), 2);
    assert!(store.contains("SYS-001"));
    assert!(store.contains("SW-001"));

    let sw = store.get("SW-001").unwrap();
    assert_eq!(sw.links.len(), 1);
    assert_eq!(sw.links[0].link_type, "derives-from");
    assert_eq!(sw.links[0].target, "SYS-001");
}

// ── Diff: identical stores ──────────────────────────────────────────────

/// Two identical stores should produce an empty diff.
// rivet: verifies REQ-001
#[test]
fn test_diff_identical_stores() {
    let mut base = Store::new();
    base.insert(make_artifact("D-1", "loss", "Loss one"))
        .unwrap();
    base.insert(make_artifact("D-2", "hazard", "Hazard one"))
        .unwrap();

    let mut head = Store::new();
    head.insert(make_artifact("D-1", "loss", "Loss one"))
        .unwrap();
    head.insert(make_artifact("D-2", "hazard", "Hazard one"))
        .unwrap();

    let diff = ArtifactDiff::compute(&base, &head);
    assert!(diff.is_empty(), "identical stores must produce empty diff");
    assert_eq!(diff.unchanged, 2);
    assert_eq!(
        diff.summary(),
        "0 added, 0 removed, 0 modified, 2 unchanged"
    );
}

// ── Diff: added artifact ────────────────────────────────────────────────

/// An artifact present in head but not in base should appear as added.
// rivet: verifies REQ-001
#[test]
fn test_diff_added_artifact() {
    let mut base = Store::new();
    base.insert(make_artifact("D-1", "loss", "Loss one"))
        .unwrap();

    let mut head = Store::new();
    head.insert(make_artifact("D-1", "loss", "Loss one"))
        .unwrap();
    head.insert(make_artifact("D-2", "hazard", "Hazard new"))
        .unwrap();

    let diff = ArtifactDiff::compute(&base, &head);
    assert!(!diff.is_empty());
    assert_eq!(diff.added, vec!["D-2".to_string()]);
    assert!(diff.removed.is_empty());
    assert!(diff.modified.is_empty());
    assert_eq!(diff.unchanged, 1);
}

// ── Diff: removed artifact ──────────────────────────────────────────────

/// An artifact present in base but not in head should appear as removed.
// rivet: verifies REQ-001
#[test]
fn test_diff_removed_artifact() {
    let mut base = Store::new();
    base.insert(make_artifact("D-1", "loss", "Loss one"))
        .unwrap();
    base.insert(make_artifact("D-2", "hazard", "Hazard one"))
        .unwrap();

    let mut head = Store::new();
    head.insert(make_artifact("D-1", "loss", "Loss one"))
        .unwrap();

    let diff = ArtifactDiff::compute(&base, &head);
    assert!(!diff.is_empty());
    assert!(diff.added.is_empty());
    assert_eq!(diff.removed, vec!["D-2".to_string()]);
    assert!(diff.modified.is_empty());
    assert_eq!(diff.unchanged, 1);
}

// ── Diff: modified artifact (title, status, links, fields) ──────────────

/// Artifacts that exist in both stores but differ structurally should appear
/// as modified with all changed fields recorded.
// rivet: verifies REQ-001
#[test]
fn test_diff_modified_artifact() {
    let mut base = Store::new();
    base.insert(make_artifact_full(
        "M-1",
        "requirement",
        "Old title",
        Some("draft"),
        &["safety"],
        vec![Link {
            link_type: "satisfies".into(),
            target: "M-2".into(),
            external: None,
        }],
        {
            let mut f = BTreeMap::new();
            f.insert(
                "priority".into(),
                rivet_yaml::Value::String("should".into()),
            );
            f
        },
    ))
    .unwrap();

    let mut head = Store::new();
    head.insert(make_artifact_full(
        "M-1",
        "requirement",
        "New title",
        Some("approved"),
        &["safety", "core"],
        vec![
            Link {
                link_type: "satisfies".into(),
                target: "M-2".into(),
                external: None,
            },
            Link {
                link_type: "derives-from".into(),
                target: "M-3".into(),
                external: None,
            },
        ],
        {
            let mut f = BTreeMap::new();
            f.insert("priority".into(), rivet_yaml::Value::String("must".into()));
            f
        },
    ))
    .unwrap();

    let diff = ArtifactDiff::compute(&base, &head);
    assert!(!diff.is_empty());
    assert!(diff.added.is_empty());
    assert!(diff.removed.is_empty());
    assert_eq!(diff.modified.len(), 1);

    let change = &diff.modified[0];
    assert_eq!(change.id, "M-1");

    // Title changed
    assert_eq!(
        change.title_changed,
        Some(("Old title".into(), "New title".into()))
    );

    // Status changed
    assert_eq!(
        change.status_changed,
        Some((Some("draft".into()), Some("approved".into())))
    );

    // Tags: "core" added, nothing removed
    assert_eq!(change.tags_added, vec!["core".to_string()]);
    assert!(change.tags_removed.is_empty());

    // Links: derives-from -> M-3 added, nothing removed
    assert_eq!(change.links_added.len(), 1);
    assert_eq!(change.links_added[0].link_type, "derives-from");
    assert_eq!(change.links_added[0].target, "M-3");
    assert!(change.links_removed.is_empty());

    // Fields: priority changed
    assert_eq!(change.fields_changed, vec!["priority".to_string()]);

    // Description unchanged (both have one via make_artifact_full)
    assert!(!change.description_changed);
}

// ── Diff: diagnostic changes ────────────────────────────────────────────

/// Diagnostics that appear only in head are "new"; those only in base are
/// "resolved".
// rivet: verifies REQ-004
#[test]
fn test_diff_diagnostic_changes() {
    let base_diags = vec![
        validate::Diagnostic {
            source_file: None,
            line: None,
            column: None,
            severity: Severity::Error,
            artifact_id: Some("X-1".into()),
            rule: "broken-link".into(),
            message: "link target missing".into(),
        },
        validate::Diagnostic {
            source_file: None,
            line: None,
            column: None,
            severity: Severity::Warning,
            artifact_id: Some("X-2".into()),
            rule: "allowed-values".into(),
            message: "bad value".into(),
        },
    ];

    let head_diags = vec![
        // The error on X-1 is resolved (not present in head)
        // A new error appears on X-3
        validate::Diagnostic {
            source_file: None,
            line: None,
            column: None,
            severity: Severity::Error,
            artifact_id: Some("X-3".into()),
            rule: "required-field".into(),
            message: "missing field".into(),
        },
        // The warning on X-2 persists
        validate::Diagnostic {
            source_file: None,
            line: None,
            column: None,
            severity: Severity::Warning,
            artifact_id: Some("X-2".into()),
            rule: "allowed-values".into(),
            message: "bad value".into(),
        },
    ];

    let ddiff = DiagnosticDiff::compute(&base_diags, &head_diags);

    assert_eq!(ddiff.new_errors.len(), 1);
    assert_eq!(ddiff.new_errors[0].artifact_id.as_deref(), Some("X-3"));

    assert_eq!(ddiff.resolved_errors.len(), 1);
    assert_eq!(ddiff.resolved_errors[0].artifact_id.as_deref(), Some("X-1"));

    assert!(ddiff.new_warnings.is_empty());
    assert!(ddiff.resolved_warnings.is_empty());

    assert_eq!(
        ddiff.summary(),
        "1 new errors, 1 resolved errors, 0 new warnings, 0 resolved warnings"
    );
}

// ── AADL diagram placeholder in documents ────────────────────────────────

// rivet: verifies REQ-007
#[test]
fn document_with_aadl_block_renders_placeholder() {
    let doc_content = "---\nid: DOC-ARCH\ntitle: System Architecture\n---\n\n## Flight Control Architecture\n\nThe system uses the following AADL architecture:\n\n```aadl\nroot: FlightControl::Controller.Basic\n```\n\nThis design satisfies [[SYSREQ-001]].\n";

    let doc = rivet_core::document::parse_document(doc_content, None).unwrap();
    let html = rivet_core::document::render_to_html(
        &doc,
        |id| id == "SYSREQ-001",
        |_| None,
        |_| false,
        |_| Ok(String::new()),
    );

    // AADL block becomes a diagram placeholder
    assert!(html.contains("class=\"aadl-diagram\""));
    assert!(html.contains("data-root=\"FlightControl::Controller.Basic\""));

    // Wiki-link still resolves
    assert!(html.contains("SYSREQ-001"));

    // Other text renders normally
    assert!(html.contains("Flight Control Architecture"));
}

// ── AADL adapter ─────────────────────────────────────────────────────────

// rivet: verifies REQ-001
#[test]
fn aadl_adapter_parses_spar_json() {
    use rivet_core::adapter::{Adapter, AdapterConfig, AdapterSource};
    use rivet_core::formats::aadl::AadlAdapter;

    let json = r#"{
        "root": "Pkg::Sys.Impl",
        "packages": [
            {
                "name": "Pkg",
                "component_types": [
                    { "name": "Sys", "category": "system" }
                ],
                "component_impls": [
                    { "name": "Sys.Impl", "category": "system" }
                ]
            }
        ],
        "instance": null,
        "diagnostics": [
            {
                "severity": "warning",
                "message": "No binding for cpu1",
                "path": ["root", "cpu1"],
                "analysis": "binding_check"
            }
        ]
    }"#;

    let adapter = AadlAdapter::new();
    let source = AdapterSource::Bytes(json.as_bytes().to_vec());
    let config = AdapterConfig::default();
    let artifacts = adapter.import(&source, &config).unwrap();

    // 1 type + 1 impl + 1 diagnostic = 3 artifacts
    assert_eq!(artifacts.len(), 3);
    assert!(
        artifacts
            .iter()
            .any(|a| a.artifact_type == "aadl-component" && a.id == "AADL-Pkg-Sys")
    );
    assert!(
        artifacts
            .iter()
            .any(|a| a.artifact_type == "aadl-component" && a.id == "AADL-Pkg-Sys.Impl")
    );
    assert!(
        artifacts
            .iter()
            .any(|a| a.artifact_type == "aadl-analysis-result")
    );
}

// ── AADL schema ──────────────────────────────────────────────────────────

// rivet: verifies REQ-010
#[test]
fn aadl_schema_loads() {
    let schemas_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("schemas");
    let common = rivet_core::schema::Schema::load_file(&schemas_dir.join("common.yaml")).unwrap();
    let aadl = rivet_core::schema::Schema::load_file(&schemas_dir.join("aadl.yaml")).unwrap();
    let merged = rivet_core::schema::Schema::merge(&[common, aadl]);
    assert!(merged.artifact_type("aadl-component").is_some());
    assert!(merged.artifact_type("aadl-analysis-result").is_some());
    assert!(merged.artifact_type("aadl-flow").is_some());
    assert!(merged.link_type("modeled-by").is_some());
}

// rivet: verifies REQ-005
#[test]
fn strictdoc_reqif_import() {
    let reqif_path = "/tmp/zephyr-reqif/reqif/output.reqif";
    if !std::path::Path::new(reqif_path).exists() {
        eprintln!("Skipping: {reqif_path} not found");
        return;
    }
    let xml = std::fs::read_to_string(reqif_path).unwrap();
    let arts = rivet_core::reqif::parse_reqif(&xml, &std::collections::HashMap::new()).unwrap();
    // StrictDoc exports TEXT, SECTION, and REQUIREMENT types
    let reqs: Vec<_> = arts
        .iter()
        .filter(|a| a.artifact_type == "requirement")
        .collect();
    println!(
        "Total artifacts: {}, Requirements: {}",
        arts.len(),
        reqs.len()
    );
    for r in &reqs[..5.min(reqs.len())] {
        println!("  {} — {}", r.id, r.title);
    }
    // Should have human-readable IDs (ZEP-SRS-*), not UUIDs
    assert!(
        reqs.iter().any(|r| r.id.starts_with("ZEP-")),
        "Expected ZEP-* IDs from ReqIF.ForeignID, got: {:?}",
        reqs.first().map(|r| &r.id)
    );
    // Should have titles
    assert!(
        reqs.iter().all(|r| !r.title.is_empty()),
        "All requirements should have titles from ReqIF.Name"
    );
    // Should have parent links
    let with_links: Vec<_> = reqs.iter().filter(|r| !r.links.is_empty()).collect();
    println!(
        "Requirements with parent links: {}/{}",
        with_links.len(),
        reqs.len()
    );
}

// ── Schema metadata tests ──────────────────────────────────────────────

/// Verify that schema metadata fields (including new optional fields) are
/// correctly loaded from YAML schema files.
#[test]
fn test_schema_metadata_loading() {
    let schemas_dir = project_root().join("schemas");

    // Load and check the STPA schema (has namespace, extends, description)
    let stpa_path = schemas_dir.join("stpa.yaml");
    let stpa = Schema::load_file(&stpa_path).expect("load stpa schema");
    assert_eq!(stpa.schema.name, "stpa");
    assert_eq!(stpa.schema.version, "0.1.0");
    assert!(
        stpa.schema.description.is_some(),
        "stpa schema should have a description"
    );
    assert_eq!(stpa.schema.extends, vec!["common"]);
    assert!(
        stpa.schema.namespace.is_some(),
        "stpa schema should have a namespace"
    );
    assert!(
        !stpa.artifact_types.is_empty(),
        "stpa should define artifact types"
    );
    assert!(!stpa.link_types.is_empty(), "stpa should define link types");

    // Load and check the common schema (no extends, no namespace)
    let common_path = schemas_dir.join("common.yaml");
    let common = Schema::load_file(&common_path).expect("load common schema");
    assert_eq!(common.schema.name, "common");
    // 0.2.0: ai-found-defect gained a per-type `status` enum (#550 / REQ-224).
    // 0.3.1: ai-generated-needs-review can fire (REQ-388 / #958 item 5).
    // 0.4.0: discharged-clauses + discharge-note base fields (#838).
    assert_eq!(common.schema.version, "0.4.0");
    assert!(
        common.schema.description.is_some(),
        "common schema should have a description"
    );
    assert!(
        common.schema.extends.is_empty(),
        "common schema should not extend anything"
    );
    assert!(
        !common.base_fields.is_empty(),
        "common schema should define base fields"
    );

    // Load and check the dev schema
    let dev_path = schemas_dir.join("dev.yaml");
    let dev = Schema::load_file(&dev_path).expect("load dev schema");
    assert_eq!(dev.schema.name, "dev");
    // 0.2.0: added the requirement-verification rule (#555 / REQ-222).
    // 0.3.0: added the `verification` type (verifies -> requirement) so a
    // requirement can mechanically reach verified (#721 / REQ-270).
    // 0.4.0: declared test-name/test-location/steps and widened
    // `verifies` to feature + design-decision, so a dev project can record
    // a real verification measure without undeclared fields (#748 /
    // REQ-339).
    // 0.5.0: the optional `corrective` field exempts a defect-fixing
    // requirement from requirement-coverage (REQ-389).
    // 0.6.0: optional `verification-criteria` plus the wish-detector rule
    // V-requirement-has-verification-criteria (REQ-411, #1127).
    // 0.7.0: `verification.method` accepts `formal-verification` (#1352).
    assert_eq!(dev.schema.version, "0.7.0");
    assert!(
        dev.schema.description.is_some(),
        "dev schema should have a description"
    );
    assert_eq!(dev.schema.extends, vec!["common"]);

    // #555 / REQ-222: the dev schema declares a generic requirement->test
    // verification rule (`verifies` backlink, no from-types = any source type).
    let verif = dev
        .traceability_rules
        .iter()
        .find(|r| r.name == "requirement-verification")
        .expect("dev schema must declare the requirement-verification rule");
    assert_eq!(verif.required_backlink.as_deref(), Some("verifies"));
    assert!(
        verif.from_types.is_empty(),
        "requirement-verification must stay generic (empty from-types = any source)"
    );

    // New optional metadata fields default to None when not present
    assert!(
        common.schema.min_rivet_version.is_none(),
        "min_rivet_version should default to None"
    );
    assert!(
        common.schema.license.is_none(),
        "license should default to None"
    );
}

/// Verify that new optional metadata fields can be parsed from YAML.
#[test]
fn test_schema_metadata_optional_fields() {
    let yaml = r#"
schema:
  name: test-schema
  version: "1.0.0"
  description: A test schema
  min-rivet-version: "0.5.0"
  license: Apache-2.0
"#;
    let schema_file: rivet_core::schema::SchemaFile =
        rivet_yaml::from_str(yaml).expect("parse schema with optional fields");
    assert_eq!(schema_file.schema.name, "test-schema");
    assert_eq!(schema_file.schema.version, "1.0.0");
    assert_eq!(
        schema_file.schema.min_rivet_version.as_deref(),
        Some("0.5.0")
    );
    assert_eq!(schema_file.schema.license.as_deref(), Some("Apache-2.0"));
}

/// Verify that artifact type guidance fields (description, example, common_mistakes)
/// are present and parseable in the dev schema.
#[test]
fn test_artifact_type_guidance_fields() {
    let schemas_dir = project_root().join("schemas");
    let dev_path = schemas_dir.join("dev.yaml");
    let dev = Schema::load_file(&dev_path).expect("load dev schema");

    // The requirement type should have example and common_mistakes
    let req_type = dev
        .artifact_types
        .iter()
        .find(|t| t.name == "requirement")
        .expect("dev schema must have requirement type");

    assert!(
        req_type.example.is_some(),
        "requirement type should have an example"
    );
    assert!(
        !req_type.common_mistakes.is_empty(),
        "requirement type should have common mistakes"
    );

    // Verify common_mistakes structure
    let first_mistake = &req_type.common_mistakes[0];
    assert!(
        !first_mistake.problem.is_empty(),
        "mistake should have a problem description"
    );
}

/// Verify schema metadata counts match expected values.
#[test]
fn test_schema_info_counts() {
    let schemas_dir = project_root().join("schemas");
    let stpa_path = schemas_dir.join("stpa.yaml");
    let stpa = Schema::load_file(&stpa_path).expect("load stpa schema");

    // STPA should have a good number of artifact types, link types, and rules
    assert!(
        stpa.artifact_types.len() >= 5,
        "STPA should define at least 5 artifact types, got {}",
        stpa.artifact_types.len()
    );
    assert!(
        stpa.link_types.len() >= 3,
        "STPA should define at least 3 link types, got {}",
        stpa.link_types.len()
    );
    assert!(
        stpa.traceability_rules.len() >= 3,
        "STPA should define at least 3 traceability rules, got {}",
        stpa.traceability_rules.len()
    );
}

// ── Cross-file link resolution ──────────────────────────────────────────

/// Create two temporary YAML files in different paths: file_a has REQ-001
/// linking to FEAT-001, file_b has FEAT-001. Load both via the generic
/// adapter, build the store and link graph, and verify the link resolves
/// correctly (no broken links, backlink exists on FEAT-001).
// rivet: verifies REQ-004
#[test]
fn cross_file_link_resolution() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    // file_a.yaml: a requirement that links to a feature
    let file_a_content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: Cross-file requirement
    status: approved
    links:
      - type: satisfies
        target: FEAT-001
";
    std::fs::write(dir.join("file_a.yaml"), file_a_content).expect("write file_a");

    // file_b.yaml: the feature that REQ-001 links to
    let file_b_content = "\
artifacts:
  - id: FEAT-001
    type: feature
    title: Cross-file feature
    status: approved
    links:
      - type: implements
        target: REQ-001
";
    std::fs::write(dir.join("file_b.yaml"), file_b_content).expect("write file_b");

    // Load both files through the generic adapter
    let adapter = GenericYamlAdapter::new();
    let config = AdapterConfig::default();

    let arts_a = adapter
        .import(&AdapterSource::Path(dir.join("file_a.yaml")), &config)
        .expect("import file_a");
    let arts_b = adapter
        .import(&AdapterSource::Path(dir.join("file_b.yaml")), &config)
        .expect("import file_b");

    assert_eq!(arts_a.len(), 1, "file_a should contain 1 artifact");
    assert_eq!(arts_b.len(), 1, "file_b should contain 1 artifact");

    // Build the store from both files
    let mut store = Store::new();
    for a in arts_a {
        store.insert(a).unwrap();
    }
    for a in arts_b {
        store.insert(a).unwrap();
    }

    assert_eq!(store.len(), 2, "store should have 2 artifacts");
    assert!(store.contains("REQ-001"));
    assert!(store.contains("FEAT-001"));

    // Build link graph with common schema
    let schema = load_schema_files(&["common", "dev"]);
    let graph = LinkGraph::build(&store, &schema);

    // Verify no broken links -- both targets exist
    assert!(
        graph.broken.is_empty(),
        "cross-file links should resolve (no broken links), got: {:?}",
        graph.broken
    );

    // Forward link: REQ-001 -> FEAT-001 via "satisfies"
    let req_links = graph.links_from("REQ-001");
    assert!(
        req_links
            .iter()
            .any(|l| l.target == "FEAT-001" && l.link_type == "satisfies"),
        "REQ-001 should have a forward 'satisfies' link to FEAT-001"
    );

    // Forward link: FEAT-001 -> REQ-001 via "implements"
    let feat_links = graph.links_from("FEAT-001");
    assert!(
        feat_links
            .iter()
            .any(|l| l.target == "REQ-001" && l.link_type == "implements"),
        "FEAT-001 should have a forward 'implements' link to REQ-001"
    );

    // Backlinks: FEAT-001 should have a backlink from REQ-001
    let feat_backlinks = graph.backlinks_to("FEAT-001");
    assert!(
        feat_backlinks
            .iter()
            .any(|bl| bl.source == "REQ-001" && bl.link_type == "satisfies"),
        "FEAT-001 should have a backlink from REQ-001 via 'satisfies'"
    );

    // Backlinks: REQ-001 should have a backlink from FEAT-001
    let req_backlinks = graph.backlinks_to("REQ-001");
    assert!(
        req_backlinks
            .iter()
            .any(|bl| bl.source == "FEAT-001" && bl.link_type == "implements"),
        "REQ-001 should have a backlink from FEAT-001 via 'implements'"
    );

    // No orphans -- both artifacts have links
    let orphans = graph.orphans(&store);
    assert!(
        orphans.is_empty(),
        "no orphans expected, but found: {orphans:?}"
    );

    // Validation should pass
    let diagnostics = validate::validate(&store, &schema, &graph);
    let errors: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();

    // We only care about broken-link errors here; type-specific rule errors
    // (e.g., design-decision requires 'satisfies') are not relevant
    let broken_link_errors: Vec<_> = errors.iter().filter(|d| d.rule == "broken-link").collect();
    assert!(
        broken_link_errors.is_empty(),
        "should have no broken-link errors, got: {broken_link_errors:?}"
    );
}
