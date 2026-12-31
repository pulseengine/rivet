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

//! Integration tests for the serve module.
//!
//! These tests start the rivet server on a random port, make HTTP requests,
//! and verify the responses contain the expected navigation patterns.

use std::process::{Child, Command};
use std::time::Duration;
/// Absolute path to the `rivet` binary under test.
///
/// `env!` (compile time), NOT `std::env::var` (run time). Cargo sets
/// `CARGO_BIN_EXE_<name>` for an integration test and substitutes the real
/// path at build time. Reading it at RUN time works under `cargo test`,
/// which happens to leave the variable in the test process environment, but
/// nextest spawns test processes itself and does not — so the old code fell
/// through to a hardcoded `<workspace>/target/debug/rivet` that ignores
/// `CARGO_TARGET_DIR` entirely. See REQ-314.
fn rivet_bin() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_rivet"))
}

/// Project root (one level up from rivet-cli/).
fn project_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

/// Start the rivet server and return (child, port).
fn start_server() -> (Child, u16) {
    start_server_in(&project_root())
}

/// `rivet serve` over an arbitrary project directory (a fixture).
fn start_server_in(dir: &std::path::Path) -> (Child, u16) {
    // The server picks the port and says which. A port picked here would be
    // open in this process for a moment, and on macOS the server of a test that
    // starts just then can inherit it and hold it: this server then cannot bind,
    // and the poll below connects to a socket that never answers.
    let mut child = Command::new(rivet_bin())
        .args(["serve", "--port", "0"])
        .current_dir(dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("failed to start rivet serve");
    let stderr = child.stderr.take().expect("stderr of rivet serve");
    let (lines, said) = std::sync::mpsc::channel();
    // Reads for as long as the server lives, so that it can always write.
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::BufReader::new(stderr)
            .lines()
            .map_while(Result::ok)
        {
            let _ = lines.send(line);
        }
    });

    // Wait for server to be ready. TCP accept alone is insufficient — the
    // socket binds before the artifact store finishes loading, so `fetch()`
    // can race and hit the server mid-load, getting a closed connection or
    // empty response (previous failure mode: status=0 on
    // api_artifacts_unfiltered / api_artifacts_search under Proptest load).
    //
    // Fix: wait for /api/v1/health to return 200 OK. That handler only
    // becomes reachable after routing is fully initialized and the store
    // is populated.
    //
    // The budget is 90s, not 30s: loading the dogfood corpus (742 artifacts)
    // takes ~3.4s on a quiet machine but the self-hosted fleet has run at
    // load 200+ with every runner busy (2026-10-25), which pushed startup
    // past 30s for 136 of 145 serve tests in one run. The wait is a
    // readiness poll, not a timing assertion — a slower fleet must not
    // redden an unrelated PR.
    let started = std::time::Instant::now();
    let budget = Duration::from_secs(90);
    let mut output = String::new();
    let port: u16 = loop {
        match said.recv_timeout(budget.saturating_sub(started.elapsed())) {
            Ok(line) => {
                if let Some((_, port)) = line.split_once("listening on http://127.0.0.1:") {
                    break port.trim().parse().expect("port of rivet serve");
                }
                output += &format!("{line}\n");
            }
            // The server ended, or said nothing for the whole budget.
            Err(e) => {
                let _ = child.kill();
                let status = child.wait();
                panic!("server did not start listening ({e}, {status:?}): {output}");
            }
        }
    };
    let addr = format!("127.0.0.1:{port}");
    while started.elapsed() < budget {
        if let Ok(mut stream) = std::net::TcpStream::connect(&addr) {
            use std::io::{Read, Write};
            let req = format!(
                "GET /api/v1/health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
            );
            if stream.write_all(req.as_bytes()).is_ok() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let mut buf = [0u8; 32];
                if let Ok(n) = stream.read(&mut buf) {
                    if n >= 12 && &buf[..12] == b"HTTP/1.1 200" {
                        // Shown with --nocapture and for every failing test, so
                        // a slow start is a number, not only a timeout (#1121).
                        println!("serve was ready after {:?}", started.elapsed());
                        return (child, port);
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Kill the child before panicking to avoid zombie processes.
    let _ = child.kill();
    let _ = child.wait();
    panic!("server did not become healthy within 90 seconds on port {port}");
}

/// Fetch a page via HTTP with a default 5-second read timeout. Use
/// `fetch_with_timeout` for endpoints (like `/graph?focus=...&depth=N`)
/// that legitimately need longer.
fn fetch(port: u16, path: &str, htmx: bool) -> (u16, String, Vec<(String, String)>) {
    fetch_with_timeout(port, path, htmx, Duration::from_secs(5))
}

/// Fetch a page via HTTP with a caller-chosen read timeout.
///
/// The graph view with a `focus` parameter does a BFS + layout pass that
/// can take ~5s on the dogfood corpus (742 nodes, 1477 edges) on CI
/// runners under load — which sits exactly on the default 5s timeout
/// edge and produced a chronic flake on every PR that touched any
/// rust file. Slow endpoints should call this with a generous budget
/// (e.g. 15s); they're still timing the actual work via
/// `Instant::elapsed()` and asserting separately if a hard upper
/// bound matters.
fn fetch_with_timeout(
    port: u16,
    path: &str,
    htmx: bool,
    timeout: Duration,
) -> (u16, String, Vec<(String, String)>) {
    let _url = format!("http://127.0.0.1:{port}{path}");

    // Use a minimal HTTP/1.1 request via TcpStream.
    // Retry connect in case the server briefly drops between the health check and this call.
    use std::io::{Read, Write};
    let addr = format!("127.0.0.1:{port}");
    let mut stream = None;
    for _ in 0..10 {
        match std::net::TcpStream::connect(&addr) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    let mut stream = stream
        .unwrap_or_else(|| std::net::TcpStream::connect(&addr).expect("connect after retries"));
    stream.set_read_timeout(Some(timeout)).ok();

    let hx_header = if htmx { "HX-Request: true\r\n" } else { "" };
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{hx_header}Connection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).expect("write request");

    let mut response = Vec::new();
    stream.read_to_end(&mut response).ok();
    let response = String::from_utf8_lossy(&response).to_string();

    // Parse status code
    let status = response
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);

    // Parse headers
    let mut headers = Vec::new();
    for line in response.lines().skip(1) {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }

    // Extract body (after \r\n\r\n)
    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or_default();

    (status, body, headers)
}

/// Verify that all `hx-get` links in an HTML fragment that target `#content`
/// also include `hx-push-url`.
fn assert_links_push_url(html: &str, page: &str) {
    // Simple regex-free scan: find all occurrences of hx-target="#content"
    // and check the surrounding <a ...> tag for hx-push-url
    let target_pattern = r##"hx-target="#content""##;

    let mut pos = 0;
    while let Some(idx) = html[pos..].find(target_pattern) {
        let abs = pos + idx;
        pos = abs + target_pattern.len();

        // Walk back to find the opening < of this tag
        let tag_start = html[..abs].rfind('<').unwrap_or(abs);
        // Walk forward to find the closing >
        let tag_end = html[abs..].find('>').map(|i| abs + i).unwrap_or(html.len());

        let tag = &html[tag_start..=tag_end.min(html.len() - 1)];

        // Skip form elements — they don't need push-url
        if tag.contains("<form") {
            continue;
        }

        // Skip if no hx-get (might be a different htmx attribute)
        if !tag.contains("hx-get") {
            continue;
        }

        assert!(
            tag.contains("hx-push-url"),
            "Link missing hx-push-url on page '{page}':\n  {tag}"
        );
    }
}

#[test]
fn server_pages_push_url() {
    let (mut child, port) = start_server();

    // Test key pages that have navigational links.
    //
    // Stability note: uses `fetch_page_with_retry` rather than the
    // default-5s `fetch`. /verification and /coverage iterate the
    // dogfood corpus and sit on the 5s timeout edge under CI runner
    // load — the same flake class `fetch_with_timeout`'s doc-comment
    // already calls out for /graph. Also retries once on `status == 0`
    // (transient connection drop after the health probe passed).
    // Observed failure mode: this test flapping red on PRs that did
    // not touch serve code (e.g. artifact-only diffs).
    let pages = [
        "/",
        "/artifacts",
        "/results",
        "/documents",
        "/coverage",
        "/verification",
    ];

    for page in &pages {
        let (status, body, _headers) = fetch_page_with_retry(port, page);
        assert!(status == 200, "GET {page} returned {status}, expected 200");
        assert_links_push_url(&body, page);
    }

    child.kill().ok();
    child.wait().ok();
}

/// Fetch a page with a generous 15s read timeout and one retry on
/// `status == 0` (transient connection drop after the server's health
/// probe has already passed). Used by `server_pages_push_url` to absorb
/// the CI runner-load flake class without weakening the test's
/// assertions.
fn fetch_page_with_retry(port: u16, page: &str) -> (u16, String, Vec<(String, String)>) {
    let timeout = Duration::from_secs(15);
    let first = fetch_with_timeout(port, page, true, timeout);
    if first.0 != 0 {
        return first;
    }
    std::thread::sleep(Duration::from_millis(200));
    fetch_with_timeout(port, page, true, timeout)
}

#[test]
fn non_htmx_request_serves_full_page() {
    let (mut child, port) = start_server();

    // A non-HTMX GET to /results should return 200 with full page layout
    // (wrap_full_page middleware wraps partial HTML in the shell)
    let (status, body, _headers) = fetch(port, "/results", false);

    assert!(
        status == 200,
        "non-HTMX GET /results should return 200 with full page, got {status}"
    );

    // Must contain the full page shell (nav, layout)
    assert!(
        body.contains("<nav>") || body.contains("Rivet"),
        "non-HTMX response must contain the full page layout shell"
    );

    // Must also contain the actual page content (not empty placeholder)
    assert!(
        body.contains("results") || body.contains("Results"),
        "non-HTMX response must contain the results page content"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn responses_include_csp_header() {
    let (mut child, port) = start_server();

    let (_status, _body, headers) = fetch(port, "/", false);

    let csp = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-security-policy"));

    assert!(
        csp.is_some(),
        "Response must include Content-Security-Policy header. Headers: {headers:?}"
    );

    let csp_value = &csp.unwrap().1;
    assert!(
        csp_value.contains("default-src"),
        "CSP header must contain default-src directive, got: {csp_value}"
    );

    child.kill().ok();
    child.wait().ok();
}

/// POST /reload and return the full raw HTTP response body. Retries
/// once on empty body (transient TCP read returning zero bytes after
/// the server's health probe passed — same flake class
/// `fetch_page_with_retry` and `post_reload_status` handle).
fn post_reload_response(port: u16, hx_current_url: Option<&str>) -> String {
    fn once(port: u16, hx_current_url: Option<&str>) -> String {
        use std::io::{Read, Write};
        let Ok(mut stream) = std::net::TcpStream::connect(format!("127.0.0.1:{port}")) else {
            return String::new();
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        let current_url_header =
            hx_current_url.map_or(String::new(), |u| format!("HX-Current-URL: {u}\r\n"));
        let request = format!(
            "POST /reload HTTP/1.1\r\n\
             Host: 127.0.0.1:{port}\r\n\
             HX-Request: true\r\n\
             {current_url_header}\
             Content-Length: 0\r\n\
             Connection: close\r\n\r\n"
        );
        if stream.write_all(request.as_bytes()).is_err() {
            return String::new();
        }
        let mut response = Vec::new();
        let _ = stream.read_to_end(&mut response);
        String::from_utf8_lossy(&response).to_string()
    }
    let first = once(port, hx_current_url);
    if !first.is_empty() {
        return first;
    }
    std::thread::sleep(Duration::from_millis(200));
    once(port, hx_current_url)
}

#[test]
fn reload_returns_hx_location() {
    let (mut child, port) = start_server();

    let current_url = format!("http://127.0.0.1:{port}/results");
    let response = post_reload_response(port, Some(&current_url));

    // Should contain HX-Location header pointing to /results
    let has_location = response
        .lines()
        .any(|l| l.starts_with("HX-Location") || l.starts_with("hx-location"));

    assert!(
        has_location || response.contains("/results"),
        "reload response must contain HX-Location header to stay on current page.\n\
         Response:\n{response}"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_health_returns_json() {
    let (mut child, port) = start_server();

    let (status, body, headers) = fetch(port, "/api/v1/health", false);

    assert_eq!(status, 200, "GET /api/v1/health should return 200");

    let has_json_ct = headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("content-type") && v.contains("application/json"));
    assert!(has_json_ct, "health endpoint must return application/json");

    let json: serde_json::Value = serde_json::from_str(&body)
        .unwrap_or_else(|e| panic!("health response is not valid JSON: {e}\nbody: {body}"));
    assert_eq!(json["status"], "ok");
    assert!(json["project"].is_string());
    assert!(json["version"].is_string());
    assert!(json["artifacts"].is_number());
    assert!(json["uptime_seconds"].is_number());

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_v1_cors_headers() {
    let (mut child, port) = start_server();

    let (status, _body, headers) = fetch(port, "/api/v1/health", false);
    assert_eq!(status, 200);

    let has_cors = headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("access-control-allow-origin"));
    assert!(
        has_cors,
        "API v1 endpoints must include CORS headers. Headers: {headers:?}"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn oembed_valid_artifact() {
    let (mut child, port) = start_server();

    let raw_url = format!("http://127.0.0.1:{port}/artifacts/REQ-001");
    let url = urlencoding::encode(&raw_url);
    let (status, body, _headers) = fetch(port, &format!("/oembed?url={url}&format=json"), false);

    assert_eq!(status, 200, "oEmbed with valid artifact should return 200");

    let json: serde_json::Value = serde_json::from_str(&body)
        .unwrap_or_else(|e| panic!("oEmbed response not valid JSON: {e}\nbody: {body}"));
    assert_eq!(json["version"], "1.0");
    assert_eq!(json["type"], "rich");
    assert!(json["title"].as_str().unwrap().contains("REQ-001"));
    assert!(json["html"].as_str().unwrap().contains("iframe"));
    assert!(
        json["html"]
            .as_str()
            .unwrap()
            .contains("/embed/artifacts/REQ-001")
    );
    assert!(json["width"].is_number());
    assert!(json["height"].is_number());

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn oembed_unknown_artifact_returns_404() {
    let (mut child, port) = start_server();

    let raw_url = format!("http://127.0.0.1:{port}/artifacts/NONEXISTENT-999");
    let url = urlencoding::encode(&raw_url);
    let (status, _body, _headers) = fetch(port, &format!("/oembed?url={url}"), false);

    assert_eq!(
        status, 404,
        "oEmbed with unknown artifact should return 404"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn oembed_non_artifact_url_returns_404() {
    let (mut child, port) = start_server();

    let raw_url = format!("http://127.0.0.1:{port}/coverage");
    let url = urlencoding::encode(&raw_url);
    let (status, _body, _headers) = fetch(port, &format!("/oembed?url={url}"), false);

    assert_eq!(
        status, 404,
        "oEmbed with non-artifact URL should return 404"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn oembed_xml_format_returns_501() {
    let (mut child, port) = start_server();

    let raw_url = format!("http://127.0.0.1:{port}/artifacts/REQ-001");
    let url = urlencoding::encode(&raw_url);
    let (status, _body, _headers) = fetch(port, &format!("/oembed?url={url}&format=xml"), false);

    assert_eq!(status, 501, "oEmbed with format=xml should return 501");

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn oembed_maxwidth_clamps() {
    let (mut child, port) = start_server();

    let raw_url = format!("http://127.0.0.1:{port}/artifacts/REQ-001");
    let url = urlencoding::encode(&raw_url);
    let (status, body, _headers) = fetch(port, &format!("/oembed?url={url}&maxwidth=300"), false);

    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        json["width"].as_u64().unwrap() <= 300,
        "width should be clamped to maxwidth"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_stats_response_shape() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/stats", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body)
        .unwrap_or_else(|e| panic!("stats not valid JSON: {e}\nbody: {body}"));

    assert!(json["total_artifacts"].is_number());
    assert!(json["by_type"].is_object());
    assert!(json["by_status"].is_object());
    assert!(json["validation"].is_object());
    assert!(json["coverage"].is_array());
    assert!(json["by_origin"].is_object());

    child.kill().ok();
    child.wait().ok();
}

/// REQ-265b: external artifacts have no binding to this project's feature
/// model, so under an active `--variant` scope they must be excluded, not
/// leaked in unscoped. Baseline: `origin=all` (no variant) DOES include the
/// `spar:` externals; adding `variant=minimal-ci` must drop every
/// `external:`-origin row.
///
/// rivet: verifies REQ-265
#[test]
fn api_artifacts_external_excluded_under_variant_scope() {
    let (mut child, port) = start_server();

    // Baseline — externals present when a variant is NOT active.
    let (status, body, _h) = fetch(port, "/api/v1/artifacts?limit=1000&origin=all", false);
    assert_eq!(status, 200);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let externals_unscoped = json["artifacts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| {
            a["origin"]
                .as_str()
                .is_some_and(|o| o.starts_with("external:"))
        })
        .count();
    assert!(
        externals_unscoped > 0,
        "premise: origin=all must include external artifacts (spar fixture). body: {body}"
    );

    // Scoped — the same request under an active variant must exclude externals.
    let (status_v, body_v, _h) = fetch(
        port,
        "/api/v1/artifacts?limit=1000&origin=all&variant=minimal-ci",
        false,
    );
    assert_eq!(status_v, 200);
    let json_v: serde_json::Value = serde_json::from_str(&body_v).unwrap();
    let externals_scoped = json_v["artifacts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| {
            a["origin"]
                .as_str()
                .is_some_and(|o| o.starts_with("external:"))
        })
        .count();
    assert_eq!(
        externals_scoped, 0,
        "externals must be excluded under an active variant scope (REQ-265b). body: {body_v}"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_artifacts_unfiltered() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/artifacts", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(json["total"].as_u64().unwrap() > 0, "should have artifacts");
    assert!(json["artifacts"].is_array());

    let first = &json["artifacts"][0];
    assert!(first["id"].is_string());
    assert!(first["title"].is_string());
    assert!(first["type"].is_string());
    assert!(first["origin"].is_string());
    assert!(first["links_out"].is_number());
    assert!(first["links_in"].is_number());

    child.kill().ok();
    child.wait().ok();
}

/// #622 (REQ-244): the artifacts API surfaces each artifact's lifecycle gaps
/// (`missing`), so the overview can flag them — not only the per-artifact
/// validation view. rivet's own corpus has plenty of gaps, so at least one
/// artifact must report a non-empty `missing`.
///
/// rivet: verifies REQ-244
#[test]
fn api_artifacts_expose_missing_gaps() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/artifacts?limit=1000", false);
    assert_eq!(status, 200);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let arts = json["artifacts"].as_array().expect("artifacts array");

    let with_gaps: Vec<(&str, Vec<&str>)> = arts
        .iter()
        .filter_map(|a| {
            let m = a["missing"].as_array()?;
            if m.is_empty() {
                return None;
            }
            Some((
                a["id"].as_str().unwrap_or(""),
                m.iter().filter_map(|x| x.as_str()).collect(),
            ))
        })
        .collect();
    assert!(
        !with_gaps.is_empty(),
        "at least one artifact must expose a non-empty `missing` (lifecycle gaps); \
         got {} artifacts, none with gaps",
        arts.len()
    );

    child.kill().ok();
    child.wait().ok();
}

/// #622 (REQ-244 pt2): the artifacts OVERVIEW page renders a lifecycle-gap
/// badge (server-rendered HTML — no client JS), so gaps are visible at a
/// glance, matching the per-artifact validation view. rivet's own corpus has
/// requirements without a full downstream trace, so the requirement listing
/// must contain the badge.
///
/// The badge is per-row, so it only appears on the page that actually holds a
/// gapped artifact. rivet's gaps sit on `requirement` artifacts, which sort
/// after the ~500-row page cap on the unfiltered list — so we filter to
/// `types=requirement` to land them on page 1 (matching how a user would
/// narrow the view to inspect requirement completeness).
///
/// rivet: verifies REQ-244
#[test]
fn overview_renders_lifecycle_gap_badge() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/artifacts?types=requirement&per_page=500", false);
    assert_eq!(status, 200);
    assert!(
        body.contains("gap</span>") || body.contains("gaps</span>"),
        "the artifacts overview must render a lifecycle-gap badge; \
         none found in the server-rendered HTML"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_artifacts_filter_by_type() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/artifacts?type=requirement", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    for art in json["artifacts"].as_array().unwrap() {
        assert_eq!(
            art["type"], "requirement",
            "filtered artifacts must all be requirements"
        );
    }

    child.kill().ok();
    child.wait().ok();
}

/// REQ-253: the HTML `/artifacts` view applies the s-expression predicate
/// filter (same evaluator as the JSON API), narrowing to matching artifacts.
// rivet: partially-verifies REQ-253
#[test]
fn artifacts_html_sexpr_filter_narrows_results() {
    let (mut child, port) = start_server();

    // `(has-tag "s-expression")` matches FEAT-106..108 (tagged s-expression)
    // but not FEAT-110 (tagged variant). URL-encoded in the request line.
    let (status, body, _headers) = fetch(
        port,
        "/artifacts?filter=%28has-tag%20%22s-expression%22%29&per_page=500",
        false,
    );
    assert_eq!(status, 200);
    assert!(
        body.contains("FEAT-106"),
        "s-expr filter (has-tag \"s-expression\") must include FEAT-106"
    );
    assert!(
        !body.contains("FEAT-110"),
        "s-expr filter (has-tag \"s-expression\") must exclude FEAT-110 (tagged variant)"
    );

    child.kill().ok();
    child.wait().ok();
}

/// REQ-253: the HTML `/artifacts` view applies the comma-separated `tags`
/// param (an artifact must carry all listed tags).
#[test]
fn artifacts_html_tags_param_narrows_results() {
    let (mut child, port) = start_server();

    // tag `variant` matches FEAT-110..114 but not FEAT-106 (tagged s-expression).
    let (status, body, _headers) = fetch(port, "/artifacts?tags=variant&per_page=500", false);
    assert_eq!(status, 200);
    assert!(
        body.contains("FEAT-110"),
        "tags=variant must include FEAT-110"
    );
    assert!(
        !body.contains("FEAT-106"),
        "tags=variant must exclude FEAT-106 (tagged s-expression, not variant)"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_artifacts_pagination() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/artifacts?limit=5", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let artifacts = json["artifacts"].as_array().unwrap();
    assert!(
        artifacts.len() <= 5,
        "limit=5 should return at most 5 artifacts, got {}",
        artifacts.len()
    );
    assert!(json["total"].as_u64().unwrap() >= artifacts.len() as u64);

    child.kill().ok();
    child.wait().ok();
}

/// #832 / REQ-303: silent truncation is a weak-green defect. The response
/// must carry the data needed for a consumer to detect a partial view:
/// `count` alongside `total`, and `truncated: true` when the page did not
/// return the full set. Otherwise every consumer reading `artifacts` as the
/// full set is silently wrong.
///
/// The endpoint caps `limit` at 1000 internally, so on a fixture whose
/// `total` exceeds the cap the endpoint cannot return an untruncated
/// window at all — which is *precisely why* this signal exists. The test
/// asserts the shape rather than the specific full-vs-partial state:
/// truncated iff count < total, and count == artifacts.len(), on both a
/// small window (forces truncated=true) and, when the fixture fits, a
/// window that covers the whole store (verifies truncated=false).
///
/// rivet: verifies REQ-303
#[test]
fn api_artifacts_truncation_signal() {
    let (mut child, port) = start_server();

    // Small window: truncated. count == 1, truncated: true.
    let (status, body, _headers) = fetch(port, "/api/v1/artifacts?limit=1", false);
    assert_eq!(status, 200);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let total = json["total"].as_u64().unwrap();
    let count_small = json["count"].as_u64().expect("count field required");
    let truncated_small = json["truncated"]
        .as_bool()
        .expect("truncated field required");
    assert!(
        total > 1,
        "premise: fixture must hold more than one artifact"
    );
    assert_eq!(
        count_small,
        json["artifacts"].as_array().unwrap().len() as u64,
        "count must equal artifacts.len()",
    );
    assert_eq!(count_small, 1, "limit=1 must return exactly one artifact");
    assert!(
        truncated_small,
        "limit=1 on a >1-artifact fixture must report truncated: true"
    );

    // Full window: only when the fixture fits under the endpoint's
    // internal `.min(1000)` cap. When it doesn't, an untruncated response
    // is unreachable from this endpoint — exactly the state this signal
    // exists to make legible — so we skip this leg rather than assert an
    // impossibility.
    const ENDPOINT_LIMIT_CAP: u64 = 1000;
    if total <= ENDPOINT_LIMIT_CAP {
        let url = format!("/api/v1/artifacts?limit={total}");
        let (status, body, _headers) = fetch(port, &url, false);
        assert_eq!(status, 200);
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        let count_full = json["count"].as_u64().expect("count field required");
        let truncated_full = json["truncated"]
            .as_bool()
            .expect("truncated field required");
        assert_eq!(
            count_full,
            json["artifacts"].as_array().unwrap().len() as u64,
            "count must equal artifacts.len()",
        );
        assert_eq!(count_full, total, "full window: count must equal total");
        assert!(
            !truncated_full,
            "full window: truncated must be false when count == total"
        );
    }

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_artifacts_search() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/artifacts?q=STPA", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    for art in json["artifacts"].as_array().unwrap() {
        let title = art["title"].as_str().unwrap().to_lowercase();
        assert!(
            title.contains("stpa"),
            "search results must contain 'stpa' in title, got: {title}"
        );
    }

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_stats_total_matches_by_type_sum() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/stats", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let total = json["total_artifacts"].as_u64().unwrap();
    let by_type_sum: u64 = json["by_type"]
        .as_object()
        .unwrap()
        .values()
        .map(|v| v.as_u64().unwrap())
        .sum();

    assert_eq!(
        total, by_type_sum,
        "total_artifacts ({total}) must equal sum of by_type values ({by_type_sum})"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_diagnostics_response_shape() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/diagnostics", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(json["total"].is_number());
    assert!(json["diagnostics"].is_array());

    if let Some(first) = json["diagnostics"].as_array().and_then(|a| a.first()) {
        assert!(first["severity"].is_string());
        assert!(first["rule"].is_string());
        assert!(first["message"].is_string());
    }

    child.kill().ok();
    child.wait().ok();
}

/// #832 / REQ-303: the diagnostics endpoint has the same `.min(1000)` cap
/// as the artifacts endpoint and needs the same truncation signal. The
/// consequence a client cares about — "the array I got back may not be the
/// full set" — is identical, so the response shape is aligned. Same
/// full-window caveat as `api_artifacts_truncation_signal`: when `total`
/// exceeds the endpoint's cap, an untruncated response is unreachable
/// and the "full window" leg is skipped.
///
/// rivet: verifies REQ-303
#[test]
fn api_diagnostics_truncation_signal() {
    let (mut child, port) = start_server();

    // First call: discover the fixture's `total` and check shape.
    let (status, body, _headers) = fetch(port, "/api/v1/diagnostics?limit=1", false);
    assert_eq!(status, 200);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let total = json["total"].as_u64().unwrap();
    let count_small = json["count"].as_u64().expect("count field required");
    let truncated_small = json["truncated"]
        .as_bool()
        .expect("truncated field required");
    assert_eq!(
        count_small,
        json["diagnostics"].as_array().unwrap().len() as u64,
        "count must equal diagnostics.len()"
    );

    // The fixture doesn't guarantee any diagnostics, so branch on `total`
    // rather than presume shape.
    if total > 1 {
        assert_eq!(count_small, 1, "limit=1 must return exactly one diagnostic");
        assert!(
            truncated_small,
            "limit=1 with total > 1 must report truncated: true"
        );
    } else {
        assert_eq!(count_small, total);
        assert!(!truncated_small);
    }

    // Full window: only when the fixture fits under the endpoint's cap.
    const ENDPOINT_LIMIT_CAP: u64 = 1000;
    if total <= ENDPOINT_LIMIT_CAP {
        let url = if total == 0 {
            "/api/v1/diagnostics".to_string()
        } else {
            format!("/api/v1/diagnostics?limit={total}")
        };
        let (status, body, _headers) = fetch(port, &url, false);
        assert_eq!(status, 200);
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        let count_full = json["count"].as_u64().expect("count field required");
        let truncated_full = json["truncated"]
            .as_bool()
            .expect("truncated field required");
        assert_eq!(
            count_full,
            json["diagnostics"].as_array().unwrap().len() as u64,
            "count must equal diagnostics.len()"
        );
        assert_eq!(count_full, total, "full window: count must equal total");
        assert!(
            !truncated_full,
            "full window: truncated must be false when count == total"
        );
    }

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_diagnostics_filter_severity() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/diagnostics?severity=error", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    for diag in json["diagnostics"].as_array().unwrap() {
        assert_eq!(
            diag["severity"], "error",
            "filtered diagnostics must all have error severity"
        );
    }

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_coverage_response_shape() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/coverage", false);
    assert_eq!(status, 200);

    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(json["rules"].is_array());

    if let Some(first) = json["rules"].as_array().and_then(|a| a.first()) {
        assert!(first["rule"].is_string());
        assert!(first["source_type"].is_string());
        assert!(first["link_type"].is_string());
        assert!(first["direction"].is_string());
        assert!(first["target_types"].is_array());
        assert!(first["covered"].is_number());
        assert!(first["total"].is_number());
        assert!(first["uncovered"].is_array());

        let pct = first["percentage"].as_f64().unwrap();
        assert!(
            (0.0..=100.0).contains(&pct),
            "percentage must be 0..100, got {pct}"
        );
    }

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn artifact_detail_has_oembed_discovery_link() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/artifacts/REQ-001", false);
    assert_eq!(status, 200);

    assert!(
        body.contains("application/json+oembed"),
        "artifact detail page must contain oEmbed discovery <link> tag"
    );
    assert!(
        body.contains("/oembed?"),
        "oEmbed discovery link must point to /oembed endpoint"
    );

    child.kill().ok();
    child.wait().ok();
}

/// REQ-243 (#623): the artifact detail view's source link must navigate the
/// dashboard to the built-in `/source` viewer at the artifact's definition
/// line (previously a dead `href="#"` that only worked in the VSIX editor
/// shim). It must also keep the `data-source-*` attributes so the VSIX shim
/// still opens the file in the editor.
///
/// rivet: verifies REQ-243
#[test]
fn artifact_detail_source_link_opens_source_view() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/artifacts/REQ-001", false);
    assert_eq!(status, 200);

    // Browser path: deep-links into the /source viewer via htmx (no dead #).
    assert!(
        body.contains("hx-get=\"/source/") && body.contains("href=\"/source/"),
        "artifact detail source link must navigate to the /source viewer, \
         not a dead href=\"#\""
    );
    // The header file link uses a DISTINCT class from inline cited-source refs
    // (`source-ref-link`), so selectors targeting inline refs don't catch it —
    // see aadl.spec.ts, which picks the first `a.source-ref-link`.
    assert!(
        body.contains("class=\"source-file-link\""),
        "artifact detail source link must use the distinct source-file-link class"
    );
    // VSIX path: the editor shim still gets the file + line attributes.
    assert!(
        body.contains("data-source-file="),
        "artifact detail source link must keep data-source-file for the VSIX shim"
    );
    // REQ-001 lives in a source file, so its definition line resolves and the
    // browser scroll target / VSIX line attribute must be present.
    assert!(
        body.contains("data-source-line=") && body.contains("scrollIntoView"),
        "artifact detail source link must target the artifact's definition line"
    );

    child.kill().ok();
    child.wait().ok();
}

/// REQ-238 (#547): the artifact detail view renders a graphical "Test Result
/// Trace" panel — the dashboard counterpart of `rivet trace-results`. It walks
/// forward from the artifact to the verifications/tests that trace back to it,
/// rolls them into a verdict badge, and lists each reached node with its
/// result. REQ-001 has downstream links, so the panel must be present.
///
/// REQ-274 changed the presentation from a flat Hops/Via table to a nested
/// `<details>` tree — this test now asserts the tree, and additionally that
/// every hop the trace reports actually appears. A fold/expand view whose
/// branches silently stop rendering looks identical to one that is merely
/// collapsed, so hop-count parity is the assertion that matters.
///
/// rivet: verifies REQ-238
/// rivet: verifies REQ-274
#[test]
fn artifact_detail_renders_test_result_trace() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/artifacts/REQ-001", false);
    assert_eq!(status, 200);

    assert!(
        body.contains("Test Result Trace"),
        "artifact detail must render the Test Result Trace panel for an artifact \
         with downstream verifications"
    );
    // A verdict badge must be present (passing / failing / no test evidence).
    assert!(
        body.contains("passing") || body.contains("failing") || body.contains("no test evidence"),
        "the trace panel must show a rolled-up verdict badge"
    );
    // REQ-274: rendered as a fold/expand tree, wrapped in the shared
    // collapsible_tree component (Expand All / Collapse All).
    assert!(
        body.contains("trace-results-tree") && body.contains("Expand All"),
        "the trace panel must render through the collapsible tree component"
    );
    assert!(
        !body.contains("<th>Hops</th>"),
        "the flat Hops/Via table was replaced by the tree (REQ-274)"
    );

    // The tree must actually contain hops. Foldable ones render as
    // <details class="stpa-details">, leaves as .trace-hop-leaf lines.
    //
    // Exact hop-count parity is asserted in
    // `render::artifacts::tests::rendered_trace_tree_contains_every_hop`,
    // against a synthetic trace where the expected count is known. It is
    // deliberately NOT re-derived here: there is no trace-results API route to
    // compare against, and an earlier version of this test guarded the
    // comparison on a 404 response — so it silently checked nothing while
    // reporting green, which is the exact defect class this panel is for.
    let hops =
        body.matches("class=\"stpa-details\"").count() + body.matches("trace-hop-leaf").count();
    assert!(
        hops > 0,
        "the trace tree rendered no hops at all for REQ-001, which has downstream links"
    );
    child.kill().ok();
    child.wait().ok();
}

// ── Embed resolution in documents ──────────────────────────────────────

/// The documents page should not contain any embed-error spans for valid
/// embed types (stats, coverage). This verifies the embed resolver is
/// correctly wired in the serve pipeline.
#[test]
fn documents_page_has_no_embed_errors() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/documents", false);
    assert_eq!(status, 200, "documents page should load");
    assert!(
        !body.contains("embed-error"),
        "no embed errors should appear on the documents list page"
    );

    child.kill().ok();
    child.wait().ok();
}

/// The rivet embed CLI command should produce output consistent with
/// what the serve pipeline would render (minus HTML wrapper).
#[test]
fn embed_api_stats_endpoint() {
    let (mut child, port) = start_server();

    let (status, body, _headers) = fetch(port, "/api/v1/stats", false);
    assert_eq!(status, 200, "/api/v1/stats should respond 200");
    assert!(
        body.contains("total") || body.contains("artifacts"),
        "stats API should contain stats data"
    );

    child.kill().ok();
    child.wait().ok();
}

// ── STPA-Sec Section 12.1: CSP header on all endpoints (SC-15) ────────────

// rivet: verifies SC-15
#[test]
fn test_csp_header_present() {
    let (mut child, port) = start_server();

    // CSP must be present on ALL response endpoints.
    for path in &["/", "/artifacts", "/coverage", "/documents"] {
        let (_status, _body, headers) = fetch(port, path, false);
        let csp = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-security-policy"));
        assert!(
            csp.is_some(),
            "CSP header must be present on {path}. Headers: {headers:?}"
        );
        let csp_value = &csp.unwrap().1;
        assert!(
            csp_value.contains("default-src"),
            "CSP must contain default-src on {path}, got: {csp_value}"
        );
        assert!(
            csp_value.contains("script-src"),
            "CSP must contain script-src on {path}, got: {csp_value}"
        );
    }

    child.kill().ok();
    child.wait().ok();
}

/// REQ-245 (#621): the serve shell ships a backend-unavailable banner plus the
/// htmx `sendError`/`timeout` handlers that reveal it, so a down backend is
/// signaled instead of leaving the page silently stuck. Runtime behavior
/// (kill the server, click, see the banner) is covered by Playwright; this
/// pins that the mechanism is present server-side on the full page shell.
///
/// rivet: verifies REQ-245
#[test]
fn shell_ships_backend_down_indicator() {
    let (mut child, port) = start_server();

    // Full-page load (htmx=false) returns the shell that carries the banner + JS.
    let (status, body, _headers) = fetch(port, "/stats", false);
    assert_eq!(status, 200);
    assert!(
        body.contains("id=\"backend-status\""),
        "the shell must include the backend-status banner element"
    );
    assert!(
        body.contains("htmx:sendError"),
        "the shell JS must handle htmx:sendError to reveal the banner when the backend is down"
    );

    child.kill().ok();
    child.wait().ok();
}

// ── STPA-Sec Section 12.4: Dashboard Reload Failure (H-16, SC-18) ─────────

/// POST /reload and parse the HTTP status from the response. Retries
/// once on `status == 0` — the same transient-connection-drop flake
/// class `fetch_page_with_retry` handles for GETs, observed under
/// CI runner load even though the server's health probe has already
/// passed. Used by the reload-flow tests.
fn post_reload_status(port: u16) -> u16 {
    fn once(port: u16) -> u16 {
        use std::io::{Read, Write};
        let Ok(mut stream) = std::net::TcpStream::connect(format!("127.0.0.1:{port}")) else {
            return 0;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        let request = format!(
            "POST /reload HTTP/1.1\r\n\
             Host: 127.0.0.1:{port}\r\n\
             HX-Request: true\r\n\
             Content-Length: 0\r\n\
             Connection: close\r\n\r\n"
        );
        if stream.write_all(request.as_bytes()).is_err() {
            return 0;
        }
        let mut response = Vec::new();
        let _ = stream.read_to_end(&mut response);
        let response = String::from_utf8_lossy(&response).to_string();
        response
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0)
    }
    let first = once(port);
    if first != 0 {
        return first;
    }
    std::thread::sleep(Duration::from_millis(200));
    once(port)
}

// rivet: verifies SC-18, UCA-D-4
#[test]
fn test_reload_yaml_error_returns_error_response() {
    // When a reload is triggered on our valid project, the server must return
    // a success response (200 or redirect) and not crash.
    let (mut child, port) = start_server();

    let status = post_reload_status(port);

    assert!(
        status == 200 || (300..400).contains(&status),
        "reload of valid project must not fail, got status {status}"
    );

    // Server must still be alive after reload
    let (check_status, _, _) = fetch(port, "/", false);
    assert_eq!(check_status, 200, "server must still respond after reload");

    child.kill().ok();
    child.wait().ok();
}

// rivet: verifies SC-18
#[test]
fn test_reload_failure_preserves_state() {
    // After a reload, the dashboard must still serve pages with the same
    // data.  We verify artifact count is preserved across reload.
    let (mut child, port) = start_server();

    // Get artifacts count before reload
    let (status1, body1, _) = fetch(port, "/api/v1/stats", false);
    assert_eq!(status1, 200, "pre-reload stats must work");
    let json1: serde_json::Value = serde_json::from_str(&body1).unwrap();
    let total1 = json1["total_artifacts"].as_u64().unwrap();

    // Trigger reload
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(format!("127.0.0.1:{port}")).expect("connect");
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(30)))
        .ok();
    let request = format!(
        "POST /reload HTTP/1.1\r\n\
         Host: 127.0.0.1:{port}\r\n\
         HX-Request: true\r\n\
         Content-Length: 0\r\n\
         Connection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).expect("write");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).ok();

    // After reload, stats must still be available and consistent. The reload
    // is asynchronous: the socket accepts connections while the store is
    // reloading, so an immediate fetch can hit a closed connection (status 0)
    // — under fleet load the reload window is long enough to lose that race
    // (observed 2026-10-25: post-reload stats returned 0 where 200 was due).
    // Retry until the server answers, the same way start_server_in waits for
    // health.
    let (status2, body2, _) = {
        let mut attempt = fetch(port, "/api/v1/stats", false);
        for _ in 0..300 {
            if attempt.0 == 200 {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            attempt = fetch(port, "/api/v1/stats", false);
        }
        attempt
    };
    assert_eq!(status2, 200, "post-reload stats must work");
    let json2: serde_json::Value = serde_json::from_str(&body2).unwrap();
    let total2 = json2["total_artifacts"].as_u64().unwrap();

    assert_eq!(
        total1, total2,
        "artifact count must be preserved after reload"
    );

    child.kill().ok();
    child.wait().ok();
}

// ── /graph node budget (REQ-007) ────────────────────────────────────────

/// The full graph on the dogfood dataset (~1800 artifacts) must respond
/// quickly by short-circuiting into the budget message rather than running
/// layout + SVG, which previously took ~57s and produced ~1MB of HTML.
#[test]
fn graph_full_view_respects_node_budget() {
    let (mut child, port) = start_server();

    let start = std::time::Instant::now();
    let (status, body, _) = fetch(port, "/graph", true);
    let elapsed = start.elapsed();
    eprintln!(
        "graph_full_view_respects_node_budget: GET /graph -> {} bytes in {elapsed:?}",
        body.len()
    );

    assert_eq!(status, 200, "/graph must return 200");
    assert!(
        body.contains("budget"),
        "full /graph must render the budget message (literal 'budget') when over the limit"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "/graph must respond fast when above node budget, took {elapsed:?}"
    );

    child.kill().ok();
    child.wait().ok();
}

// ── Variant scoping ──────────────────────────────────────────────────────

#[test]
fn api_artifacts_variant_scope_reduces_total() {
    // Uses the test variants declared under `artifacts/variants/` in the
    // project root (minimal-ci → 1 artifact; dashboard-only → 3).
    let (mut child, port) = start_server();

    let (s1, b1, _) = fetch(port, "/api/v1/artifacts?limit=1000", false);
    assert_eq!(s1, 200);
    let j1: serde_json::Value = serde_json::from_str(&b1).unwrap();
    let total_unscoped = j1["total"].as_u64().unwrap();
    assert!(total_unscoped > 5, "sanity: project has many artifacts");

    // minimal-ci is defined with just a single bound artifact (REQ-001).
    let (s2, b2, _) = fetch(
        port,
        "/api/v1/artifacts?variant=minimal-ci&limit=1000",
        false,
    );
    assert_eq!(s2, 200);
    let j2: serde_json::Value = serde_json::from_str(&b2).unwrap();
    let scoped_total = j2["total"].as_u64().unwrap();
    assert_eq!(scoped_total, 1, "minimal-ci binds exactly REQ-001");

    let ids: Vec<String> = j2["artifacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids, vec!["REQ-001".to_string()]);

    child.kill().ok();
    child.wait().ok();
}

/// A focused view (`?focus=REQ-001&depth=2`) stays under the budget and
/// must render SVG normally.
///
/// **Timeout**: use a 15s read timeout instead of the default 5s. The
/// focused /graph endpoint walks the BFS frontier plus the etch layout
/// pass for the dogfood corpus (742 nodes, 1477 edges); on CI runners
/// under load it sits right on the 5s edge and intermittently times
/// out. The 15s bound is well past the genuine wall-clock for this
/// endpoint and keeps the test deterministic.
#[test]
fn graph_focused_view_renders_svg() {
    let (mut child, port) = start_server();

    let start = std::time::Instant::now();
    // Use the retry wrapper (15s + one retry on status==0): besides the
    // latency edge, a transient connection drop after the health probe
    // surfaces as status=0 and flapped this test red on unrelated PRs.
    let (status, body, _) = fetch_page_with_retry(port, "/graph?focus=REQ-001&depth=2");
    let elapsed = start.elapsed();
    eprintln!(
        "graph_focused_view_renders_svg: GET /graph?focus=REQ-001&depth=2 -> {} bytes in {elapsed:?}",
        body.len()
    );

    assert_eq!(status, 200, "focused /graph must return 200");
    assert!(
        body.contains("<svg"),
        "focused /graph must render SVG, got body starting with: {}",
        body.chars().take(200).collect::<String>()
    );

    child.kill().ok();
    child.wait().ok();
}

/// REQ-387 / #956 item 8: a filter that does not parse is a 400, not "no
/// filter". It used to return every artifact with HTTP 200, so a typo read as
/// "everything matches". A valid filter still narrows the result.
// rivet: verifies REQ-387
#[test]
fn api_artifacts_malformed_filter_returns_400_not_everything() {
    let (mut child, port) = start_server();
    // `(= type "requirement"` — unbalanced paren, URL-encoded.
    let (status, body, _) = fetch(
        port,
        "/api/v1/artifacts?filter=%28%3D%20type%20%22requirement%22",
        false,
    );
    assert_eq!(
        status, 400,
        "a malformed filter must be 400, got body: {body}"
    );
    let j: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(j["error"], "invalid_filter");
    assert!(
        !j["message"].as_str().unwrap_or("").is_empty(),
        "the parse error is reported: {j}"
    );

    let (status, body, _) = fetch(port, "/api/v1/artifacts?limit=1000", false);
    assert_eq!(status, 200);
    let all: serde_json::Value = serde_json::from_str(&body).unwrap();
    let (status, body, _) = fetch(
        port,
        "/api/v1/artifacts?limit=1000&filter=%28%3D%20type%20%22requirement%22%29",
        false,
    );
    assert_eq!(status, 200, "a valid filter is accepted: {body}");
    let some: serde_json::Value = serde_json::from_str(&body).unwrap();
    let arts = some["artifacts"].as_array().unwrap();
    assert!(!arts.is_empty(), "the project has requirements");
    assert!(arts.iter().all(|a| a["type"] == "requirement"));
    assert!(
        some["total"].as_u64().unwrap() < all["total"].as_u64().unwrap(),
        "a valid filter narrows the set"
    );
    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_artifacts_unknown_variant_returns_400_json() {
    let (mut child, port) = start_server();
    let (status, body, _) = fetch(port, "/api/v1/artifacts?variant=does-not-exist", false);
    assert_eq!(status, 400, "unknown variant must be 400");
    let j: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(j["error"], "invalid_variant");
    assert!(
        j["message"].as_str().unwrap().contains("not found"),
        "error message should mention the variant isn't found: {}",
        j["message"]
    );
    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_stats_variant_scope_smaller_than_full() {
    let (mut child, port) = start_server();

    let (s1, b1, _) = fetch(port, "/api/v1/stats", false);
    assert_eq!(s1, 200);
    let j1: serde_json::Value = serde_json::from_str(&b1).unwrap();
    let total = j1["total_artifacts"].as_u64().unwrap();

    let (s2, b2, _) = fetch(port, "/api/v1/stats?variant=minimal-ci", false);
    assert_eq!(s2, 200);
    let j2: serde_json::Value = serde_json::from_str(&b2).unwrap();
    let scoped_total = j2["total_artifacts"].as_u64().unwrap();
    assert!(
        scoped_total < total,
        "scoped total must be strictly smaller"
    );
    assert_eq!(scoped_total, 1);

    child.kill().ok();
    child.wait().ok();
}

/// A very low `?limit=` forces the budget message even for a tiny focus
/// subgraph, confirming the override is wired through.
#[test]
fn graph_limit_override_triggers_budget_message() {
    let (mut child, port) = start_server();

    // Depth 3 around REQ-001 typically pulls in >1 node; limit=1 guarantees
    // we exceed the effective budget.
    let (status, body, _) = fetch(port, "/graph?focus=REQ-001&depth=3&limit=1", true);

    assert_eq!(status, 200, "/graph?limit=1 must return 200");
    assert!(
        body.contains("budget"),
        "low /graph?limit must short-circuit to budget message"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn api_coverage_honors_variant() {
    let (mut child, port) = start_server();
    let (status, body, _) = fetch(port, "/api/v1/coverage?variant=minimal-ci", false);
    assert_eq!(status, 200);
    let j: serde_json::Value = serde_json::from_str(&body).unwrap();
    // The scope only contains REQ-001 — most coverage rules will have
    // a total of at most 1.
    let rules = j["rules"].as_array().unwrap();
    assert!(!rules.is_empty(), "coverage report must have entries");
    // At least one rule's total must be <= 1 (from the 1-artifact scope)
    // even if the full project had hundreds of entries for that rule.
    assert!(
        rules
            .iter()
            .any(|r| r["total"].as_u64().unwrap_or(u64::MAX) <= 1),
        "scoped coverage must produce small totals"
    );
    child.kill().ok();
    child.wait().ok();
}

/// `?types=requirement` filters the full graph down; if the filtered
/// subgraph is under the budget it must render SVG (regression test for
/// the existing `graph with type filter renders SVG` Playwright case).
#[test]
fn graph_type_filter_renders_when_under_budget() {
    let (mut child, port) = start_server();

    let start = std::time::Instant::now();
    // The type-filtered graph still does a BFS + layout over the dogfood
    // corpus, which can brush past the default 5s read timeout on a loaded CI
    // runner — the same chronic flake the focus-graph tests hit, where a
    // timeout (or a transient connection drop after the health probe) surfaces
    // as status=0 and fails the `== 200` assertion. Use the retry wrapper
    // (15s + one retry on status==0); this test asserts on the response, not
    // on a hard latency bound. (Observed flapping red on artifact-only PRs.)
    let (status, body, _) = fetch_page_with_retry(port, "/graph?types=requirement");
    let elapsed = start.elapsed();
    let has_svg = body.contains("<svg");
    let has_budget = body.contains("budget");
    eprintln!(
        "graph_type_filter_renders_when_under_budget: GET /graph?types=requirement -> {} bytes in {elapsed:?}, svg={has_svg}, budget={has_budget}",
        body.len()
    );

    assert_eq!(status, 200, "/graph?types=requirement must return 200");
    // Either renders SVG (under budget) or renders the budget message —
    // both are acceptable. The key invariant is that the response is fast
    // and contains one of the two.
    assert!(
        body.contains("<svg") || body.contains("budget"),
        "/graph?types=requirement must produce SVG or budget message"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn variants_page_lists_declared_variants() {
    let (mut child, port) = start_server();
    let (status, body, _) = fetch(port, "/variants", false);
    assert_eq!(status, 200, "/variants must be 200");
    assert!(body.contains("minimal-ci"), "overview must list minimal-ci");
    assert!(
        body.contains("dashboard-only"),
        "overview must list dashboard-only"
    );
    assert!(
        body.contains("PASS"),
        "overview must render PASS status for solved variants"
    );
    child.kill().ok();
    child.wait().ok();
}

#[test]
fn dashboard_includes_variant_dropdown_when_model_present() {
    let (mut child, port) = start_server();
    let (status, body, _) = fetch(port, "/", false);
    assert_eq!(status, 200);
    assert!(
        body.contains("variant-selector"),
        "dropdown must render when feature model is configured"
    );
    // All declared variants must appear as <option> values.
    assert!(
        body.contains("value=\"minimal-ci\""),
        "minimal-ci option missing"
    );
    assert!(
        body.contains("value=\"dashboard-only\""),
        "dashboard-only option missing"
    );
    child.kill().ok();
    child.wait().ok();
}

#[test]
fn stats_page_shows_variant_banner_when_scoped() {
    let (mut child, port) = start_server();
    let (status, body, _) = fetch(port, "/stats?variant=minimal-ci", false);
    assert_eq!(status, 200);
    assert!(
        body.contains("Filtered to variant"),
        "banner must appear when ?variant is set"
    );
    assert!(
        body.contains("minimal-ci"),
        "banner must name the active variant"
    );
    assert!(
        body.contains("Clear filter"),
        "banner must offer a Clear filter link"
    );
    child.kill().ok();
    child.wait().ok();
}

// ── /embed/* path rewriting (REQ-007 + tests/playwright/api.spec.ts:291) ──

#[test]
fn embed_artifact_returns_200_with_embed_layout() {
    // Regression: the wrap_full_page middleware strips /embed and routes
    // to /artifacts/{id} so the dashboard can iframe-embed an artifact
    // without registering duplicate routes.  A previous URI-rewriting
    // bug (round-tripping `Uri::into_parts` / `from_parts`) left the
    // inner router with an empty matched path, returning a wrapped 404
    // — exactly the symptom Playwright's api.spec.ts:291 catches.
    let (mut child, port) = start_server();
    let (status, body, _) = fetch(port, "/embed/artifacts/REQ-001", false);
    assert_eq!(
        status, 200,
        "/embed/artifacts/REQ-001 must route through to artifact_detail"
    );
    // embed_layout (no nav, no .shell) — distinct from page_layout.
    assert!(
        !body.contains("class=\"shell\""),
        "/embed/* must not render the sidebar shell"
    );
    assert!(
        !body.contains("Main navigation"),
        "/embed/* must not render the main nav"
    );
    // Artifact body still renders (REQ-001 always exists in the test fixture).
    assert!(
        body.contains("REQ-001"),
        "embed body must contain the artifact ID, got body of length {}",
        body.len()
    );
    // htmx is loaded so the embedded view stays interactive.
    assert!(
        body.contains("htmx"),
        "embed body must include htmx (script tag)"
    );
    child.kill().ok();
    child.wait().ok();
}

// ── Variant scoping: handlers closed in feat/variant-scoping-coherence ──
//
// Before the fix, eight dashboard handlers silently dropped `?variant=`
// while the layout banner showed scoped — a coherence bug pinned by the
// Playwright "is silently UNSCOPED" test in rendering-invariants.spec.ts.
//
// These integration tests verify that each handler now (a) still returns
// 200 when given `?variant=minimal-ci`, (b) renders the variant banner
// (proving the same param the layout reads is the param the handler
// honors), and (c) returns 400 with the standard error fragment for an
// unknown variant — the same contract artifacts_list / coverage_view
// already implement.

fn assert_scoped_ok(port: u16, route: &str) {
    let (status, body, _) = fetch(port, &format!("{route}?variant=minimal-ci"), false);
    assert_eq!(status, 200, "{route} should return 200 when scoped");
    assert!(
        body.contains("Filtered to variant"),
        "{route} should render the variant banner when ?variant is set"
    );
    assert!(
        body.contains("minimal-ci"),
        "{route} banner should name the active variant"
    );
}

fn assert_scoped_400_on_unknown(port: u16, route: &str) {
    let (status, body, _) = fetch(port, &format!("{route}?variant=does-not-exist"), false);
    assert_eq!(
        status, 400,
        "{route} should return 400 for an unknown variant name"
    );
    assert!(
        body.contains("Invalid variant scope"),
        "{route} 400 body should be the standard variant_error_response"
    );
}

#[test]
fn newly_scoped_handlers_render_variant_banner() {
    // Pin the per-handler scoping contract for the eight handlers closed
    // by feat/variant-scoping-coherence: each route must (a) accept
    // `?variant=minimal-ci`, (b) render the layout banner, (c) reject
    // unknown variant names with 400.
    //
    // /search is excluded here because the wrap_full_page middleware
    // intentionally does NOT wrap /search responses (it is a fragment-only
    // endpoint consumed by the Cmd+K JS via fetch). It still has the same
    // variant-scoping contract, just no banner — see the dedicated test
    // `search_handler_honors_variant_scope` below.
    //
    // /externals is intentionally excluded from the strict-scoping list
    // (Choice C: explicit ignore + comment in views.rs) — externals are
    // loaded from sibling repos and don't participate in this project's
    // feature-model bindings, so a variant filter has no semantic meaning
    // there. The asymmetry is documented inline in views::externals_list.
    let (mut child, port) = start_server();

    for route in [
        "/graph",
        "/verification",
        "/eu-ai-act",
        "/traceability",
        "/doc-linkage",
        "/documents",
        "/results",
    ] {
        assert_scoped_ok(port, route);
        assert_scoped_400_on_unknown(port, route);
    }

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn search_handler_honors_variant_scope() {
    // /search is a fragment endpoint excluded from the layout middleware,
    // so it does NOT carry the variant banner. But the scoping contract
    // is otherwise the same as the seven banner-routes:
    //   * unknown variant → 400 with the "Invalid variant scope" body
    //   * valid variant   → 200 and the search results are filtered
    //     against the scoped store.
    let (mut child, port) = start_server();

    let (status_ok, body_ok, _) = fetch(port, "/search?q=REQ&variant=minimal-ci", false);
    assert_eq!(status_ok, 200, "/search should return 200 when scoped");
    // Non-empty body — the fragment shouldn't be a server error.
    assert!(
        !body_ok.contains("thread 'main' panicked"),
        "/search should not panic when scoped"
    );

    let (status_bad, body_bad, _) = fetch(port, "/search?q=REQ&variant=does-not-exist", false);
    assert_eq!(
        status_bad, 400,
        "/search should reject unknown variant names"
    );
    assert!(
        body_bad.contains("Invalid variant scope"),
        "/search 400 body should be the standard variant_error_response"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn externals_view_accepts_variant_param_without_400() {
    // /externals deliberately ignores `variant` (per the Choice C comment
    // in views::externals_list). The handler must still accept the param
    // gracefully so bookmarked URLs like /externals?variant=minimal-ci
    // don't error — the layout banner picks up the param via middleware.
    let (mut child, port) = start_server();
    let (status, _body, _) = fetch(port, "/externals?variant=minimal-ci", false);
    assert_eq!(
        status, 200,
        "/externals must accept ?variant gracefully even when it has no semantic effect"
    );
    let (status_unknown, _, _) = fetch(port, "/externals?variant=does-not-exist", false);
    // Choice C means the handler doesn't validate the variant — the layout
    // still renders the page and the banner shows the error inline.
    assert_eq!(
        status_unknown, 200,
        "/externals must not reject unknown variants — Choice C (explicit ignore)"
    );
    child.kill().ok();
    child.wait().ok();
}

#[test]
fn eu_ai_act_dashboard_renders_real_content() {
    // Verifies that with the rivet self-audit artifacts in place + the
    // eu-ai-act schema loaded via rivet.yaml, the /eu-ai-act dashboard
    // renders the populated Annex IV view rather than the empty
    // placeholder ("schema is not loaded for this project").
    //
    // Oracle for the eu-ai-act self-audit dogfood task: confirms the
    // is_eu_ai_act_loaded() check returns true for rivet's own store and
    // the dashboard surfaces real compliance content.
    let (mut child, port) = start_server();
    let (status, body, _headers) = fetch(port, "/eu-ai-act", false);

    assert_eq!(status, 200, "GET /eu-ai-act must return 200");

    // Must NOT be the empty-placeholder card.
    assert!(
        !body.contains("schema is not loaded for this project"),
        "/eu-ai-act must render the populated dashboard, not the placeholder.\n\
         Check that rivet.yaml lists `eu-ai-act` under schemas and that\n\
         artifacts/eu-ai-act.yaml provides ai-system-description and\n\
         conformity-declaration entries (is_eu_ai_act_loaded gate).\n\
         Body excerpt: {}",
        body.chars().take(400).collect::<String>()
    );

    // Must render the real Annex IV section table.
    assert!(
        body.contains("Compliance by Annex IV Section"),
        "/eu-ai-act must include the populated Annex IV section table"
    );
    assert!(
        body.contains("Overall Compliance"),
        "/eu-ai-act must include the overall compliance stat box"
    );

    child.kill().ok();
    child.wait().ok();
}

#[test]
fn embed_unknown_artifact_returns_200_with_not_found_body() {
    // Unknown artifact under /embed should still go through the embed
    // layout — render_artifact_detail returns a 200 with a "Not Found"
    // body, which the embed wrap preserves. Exercises the same
    // middleware-strip path as the happy case.
    let (mut child, port) = start_server();
    let (status, body, _) = fetch(port, "/embed/artifacts/DOES-NOT-EXIST", false);
    assert_eq!(status, 200);
    assert!(
        body.contains("Not Found"),
        "embed body for unknown artifact should include 'Not Found'"
    );
    assert!(
        !body.contains("Main navigation"),
        "/embed/* must not render the main nav even for not-found"
    );
    child.kill().ok();
    child.wait().ok();
}

/// Minimal raw-HTTP POST of a JSON body; returns (status, response_body).
fn post_json(port: u16, path: &str, body: &str) -> (u16, String) {
    post_json_with_origin(port, path, body, None)
}

/// As [`post_json`], but optionally sets an `Origin` header to exercise the
/// cross-origin guard on `/api/v1/sql`.
fn post_json_with_origin(port: u16, path: &str, body: &str, origin: Option<&str>) -> (u16, String) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(format!("127.0.0.1:{port}")).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    let origin_header = origin
        .map(|o| format!("Origin: {o}\r\n"))
        .unwrap_or_default();
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{origin_header}\
         Content-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).expect("write request");
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).ok();
    let resp = String::from_utf8_lossy(&resp).to_string();
    let status = resp
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let body = resp.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (status, body)
}

/// `POST /api/v1/sql` runs a read query and refuses writes (REQ-229 / serve slice).
// rivet: verifies REQ-229
#[test]
fn sql_endpoint_runs_read_query_and_refuses_writes() {
    let (mut child, port) = start_server();

    let (status, body) = post_json(
        port,
        "/api/v1/sql",
        r#"{"query":"SELECT id FROM artifacts LIMIT 1"}"#,
    );
    assert_eq!(status, 200, "read query should be 200; body: {body}");
    assert!(
        body.contains("columns") && body.contains("rows"),
        "read response must carry columns+rows: {body}"
    );

    let (wstatus, wbody) = post_json(
        port,
        "/api/v1/sql",
        r#"{"query":"UPDATE artifacts SET status='x'"}"#,
    );
    assert_eq!(
        wstatus, 400,
        "write must be rejected with 400; body: {wbody}"
    );
    assert!(
        wbody.contains("read-only"),
        "write rejection must explain read-only: {wbody}"
    );

    // Cross-origin guard: a browser cross-origin POST (Origin header set) is
    // rejected 403 even for a read, neutralizing the permissive-CORS
    // exfiltration vector.
    let (ostatus, obody) = post_json_with_origin(
        port,
        "/api/v1/sql",
        r#"{"query":"SELECT id FROM artifacts LIMIT 1"}"#,
        Some("https://evil.example"),
    );
    assert_eq!(
        ostatus, 403,
        "cross-origin request must be 403; body: {obody}"
    );

    child.kill().ok();
}

/// REQ-387 / #956 items 1–2: the dashboard and JSON API state the same
/// coverage `rivet coverage` does. On an empty scope they painted a green
/// 100% where the CLI said `n/a`, and they ignored `coverage.unmodelled-rules`.
// rivet: verifies REQ-387
#[test]
fn coverage_on_an_empty_scope_agrees_across_api_and_dashboard() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n\
         coverage:\n  unmodelled-rules:\n    - rule: requirement-verification\n      \
         reason: verified in a sibling repository\n",
    )
    .unwrap();
    let (mut child, port) = start_server_in(dir);

    let (status, body, _) = fetch(port, "/api/v1/coverage", false);
    assert_eq!(status, 200, "{body}");
    let j: serde_json::Value = serde_json::from_str(&body).unwrap();
    let rules = j["rules"].as_array().expect("rules");
    assert!(!rules.is_empty());
    for r in rules {
        assert_eq!(
            r["percentage"],
            serde_json::Value::Null,
            "empty scope is null: {r}"
        );
    }
    let rv = rules
        .iter()
        .find(|r| r["rule"] == "requirement-verification")
        .expect("rule present");
    assert_eq!(rv["unmodelled"], "verified in a sibling repository");

    let (status, body, _) = fetch(port, "/api/v1/stats", false);
    assert_eq!(status, 200);
    let j: serde_json::Value = serde_json::from_str(&body).unwrap();
    for r in j["coverage"].as_array().expect("coverage") {
        assert_eq!(r["percentage"], serde_json::Value::Null, "{r}");
    }

    let (status, html, _) = fetch(port, "/coverage", true);
    assert_eq!(status, 200);
    assert!(html.contains("n/a"), "dashboard shows n/a:\n{html}");
    assert!(
        html.contains("unmodelled: verified in a sibling repository"),
        "dashboard carries the declared reason"
    );
    assert!(!html.contains("100.0%"), "no green 100% for nothing scored");

    child.kill().ok();
    child.wait().ok();
}

/// #956: `rivet validate` failed on an id in two files and the dashboard
/// showed no error, because the store it reads keeps one artifact per id.
// rivet: verifies REQ-075
#[test]
fn a_duplicate_id_is_an_error_in_the_dashboard_too() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("artifacts")).unwrap();
    std::fs::write(
        dir.path().join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    let artifact =
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n";
    std::fs::write(dir.path().join("artifacts/a.yaml"), artifact).unwrap();
    std::fs::write(dir.path().join("artifacts/b.yaml"), artifact).unwrap();
    let (mut child, port) = start_server_in(dir.path());
    let errors = || {
        let (_, body, _) = fetch(port, "/api/v1/diagnostics?severity=error", false);
        body.matches("duplicate-artifact-id").count()
    };
    let at_start = errors();
    std::fs::remove_file(dir.path().join("artifacts/b.yaml")).unwrap();
    post_reload_response(port, None);
    let fixed = errors();
    std::fs::write(dir.path().join("artifacts/b.yaml"), artifact).unwrap();
    post_reload_response(port, None);
    let again = errors();
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!((at_start, fixed, again), (1, 0, 1));
}

/// #1121: the readiness poll tolerates a loaded runner and so hides a slow
/// start. One artifact loads in well under a second; 30 s is the bound.
// rivet: verifies REQ-007
#[test]
fn serve_starts_within_30_seconds_on_a_small_project() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("artifacts")).unwrap();
    std::fs::write(
        dir.path().join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("artifacts/a.yaml"),
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n",
    )
    .unwrap();
    let started = std::time::Instant::now();
    let (mut child, _) = start_server_in(dir.path());
    let took = started.elapsed();
    let _ = child.kill();
    let _ = child.wait();
    assert!(took < Duration::from_secs(30), "serve took {took:?}");
}
