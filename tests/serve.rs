//! fold serve (src/serve.rs, brief items 23, 24 and 27): every resource class's headers, and every write refused, held in
//! goldens/serve/headers.json. `FOLD_BLESS=1 cargo test --test serve` writes it. One more test runs the real loop on a loopback
//! port, for what only it adds (`serve;dur`, a body refused before it is read). The act route (S2: allie-s2-fold-act-write §6) is
//! goldens/serve/acts.json: every refusal and every success, with a fixed key and clock so its tokens hold still, each with the
//! calls the (recording) actor saw and the log line it left.

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use fold_core::act::{self, Actor, Done};
use fold_core::serve::{answer, respond, run, Acting, Private, Request, Site};
use serde_json::{json, Value};

/// A served directory with one file of each class, every mtime 2026-10-30T12:00:00Z so Last-Modified and asof hold still.
fn site(name: &str) -> Site {
    let root = std::env::temp_dir().join(format!("fold-serve-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let files = [
        ("index.html", "<!doctype html><title>Fleet</title><main><h1>Fleet</h1></main>\n"),
        ("a b/index.html", "<!doctype html><title>Desk — Fleet</title><main><h1>Desk</h1></main>\n"),
        ("fleet/page.json", "{\"title\":\"Fleet\"}\n"),
        ("view.js", "export {};\n"),
        ("sw.js", "self.addEventListener(\"fetch\", () => {});\n"),
        ("fold@sha256:5e1f.css", "main{}\n"),
        ("sign/pending.json", "[]\n"),
    ];
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_793_361_600);
    for (p, body) in files {
        let f = root.join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, body).unwrap();
        fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
    }
    Site { root, mount: "/fold".into(), no_store: vec!["sign/".into()], acting: None, reporting: None, private: None }
}

fn req(method: &str, target: &str, headers: &[(&str, &str)], body: &str) -> Request {
    Request {
        method: method.into(),
        target: target.into(),
        headers: headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        body: body.as_bytes().to_vec(),
        peer: None,
    }
}

#[test]
fn every_resource_class_has_its_headers() {
    let s = site("goldens");
    let me = ("Tailscale-User-Login", "bobby@example.com");
    let root_etag = respond(&s, &req("GET", "/", &[], "")).header("ETag").unwrap().to_string();
    let cases: Vec<(&str, Request)> = vec![
        (
            "a fold page at its bare path: always revalidated, its file digest the ETag",
            req("GET", "/", &[me, ("Referer", "https://phobos/fold/a%20b/")], ""),
        ),
        ("a fold page under it, its segment percent-decoded as the file names are", req("GET", "/a%20b/", &[me], "")),
        ("a directory without its slash moves to it, under the mount", req("GET", "/a%20b", &[], "")),
        ("revalidated and unchanged: 304, no body", req("GET", "/", &[me, ("If-None-Match", &root_etag)], "")),
        ("a prefetch: served the same (and, never pinging, never a view)", req("GET", "/a%20b/", &[me, ("Sec-Purpose", "prefetch")], "")),
        (
            "a data document: a minute fresh, four more stale while revalidating, a day stale on error",
            req("GET", "/fleet/page.json", &[], ""),
        ),
        ("a HEAD: the GET's headers, its length too", req("HEAD", "/fleet/page.json", &[], "")),
        ("a viewer file not addressed by digest: always revalidated", req("GET", "/view.js", &[], "")),
        ("the service worker: always revalidated", req("GET", "/sw.js", &[], "")),
        ("addressed by digest: immutable", req("GET", "/fold@sha256:5e1f.css", &[], "")),
        ("live state (--no-store sign/): never stored, no validator", req("GET", "/sign/pending.json", &[("If-None-Match", "*")], "")),
        ("a ping sent here, not to the sink: read-only", req("POST", "/_v", &[me, ("Content-Type", "text/ping")], "PING")),
        (
            "an act's form with no script to take it: nothing done, a page that says so and the way back",
            req("POST", "/act/needs/a%2Fb/0", &[me, ("Content-Type", "application/x-www-form-urlencoded")], "cap=chitin.ack&call=ack"),
        ),
        ("a POST under act/ that names no act: read-only", req("POST", "/act/", &[], "")),
        ("no PUT", req("PUT", "/index.html", &[], "x")),
        ("a .. segment, even encoded", req("GET", "/%2e%2e/etc/passwd", &[], "")),
        ("nothing there", req("GET", "/missing/", &[], "")),
        ("no other method", req("DELETE", "/", &[], "")),
    ];
    let got: Vec<Value> = cases
        .iter()
        .map(|(what, r)| {
            let res = respond(&s, r);
            json!({
                "what": what,
                "request": { "method": r.method, "target": r.target, "headers": r.headers },
                "status": res.status,
                "headers": res.headers,
                "body_bytes": res.body.len(),
            })
        })
        .collect();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("goldens/serve/headers.json");
    let text = serde_json::to_string_pretty(&got).unwrap() + "\n";
    if std::env::var("FOLD_BLESS").is_ok() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &text).unwrap();
    }
    assert!(
        text == fs::read_to_string(&path).unwrap_or_default(),
        "goldens/serve/headers.json is stale (FOLD_BLESS=1 cargo test --test serve)"
    );
    // The page an act's form gets, byte for byte.
    let page = respond(&s, &req("POST", "/act/needs/a%2Fb/0", &[], "cap=chitin.ack")).body;
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("goldens/serve/act.html");
    if std::env::var("FOLD_BLESS").is_ok() {
        fs::write(&path, &page).unwrap();
    }
    assert!(page == fs::read(&path).unwrap_or_default(), "goldens/serve/act.html is stale (FOLD_BLESS=1 cargo test --test serve)");
    let _ = fs::remove_dir_all(&s.root);
}

/// A pushed notice's url (needs.rs `notice`, `https://<host>/fold/needs/approvals/needs-sign-<id>/`) opened as a plain link on a
/// host that serves the site at its root (Basis): the request still carries the mount and no file holds it, so it goes to the
/// viewer's own location for that item, where its row is, instead of a 404. Anything that isn't such a path stays a 404.
#[test]
fn a_notice_url_opened_as_a_link_goes_to_the_items_row_in_the_viewer() {
    let s = site("viewer-link");
    let at = |target: &str| {
        let r = respond(&s, &req("GET", target, &[], ""));
        (r.status, r.header("Location").map(str::to_string))
    };
    assert_eq!(at("/fold/needs/approvals/needs-sign-0123456789ab/"), (302, Some("/#/needs/approvals/needs-sign-0123456789ab".into())));
    assert_eq!(at("/fold/needs"), (302, Some("/#/needs".into())));
    assert_eq!(respond(&s, &req("GET", "/fold/needs/", &[], "")).header("Cache-Control"), Some("no-store"));
    // not under the mount, the mount alone, a step that isn't plain, or too deep: still no such fold
    for t in ["/needs/approvals/x/", "/fold/", "/folder/x/", "/fold/a%20b/", "/fold/a/b/c/d/e/f/g/h/i/"] {
        assert_eq!(at(t), (404, None), "{t}");
    }
    // a file that is there is served as before, mount or not
    assert_eq!(at("/view.js").0, 200);
    // a site served at the root has no mount to strip: every missing file is a 404
    let root = Site { mount: "/".into(), ..site("viewer-link-root") };
    assert_eq!(respond(&root, &req("GET", "/needs/x/", &[], "")).status, 404);
    let _ = fs::remove_dir_all(&s.root);
    let _ = fs::remove_dir_all(&root.root);
}

/// Live nodes (BRIEF-stint-2026-11-03-basis-live-folds Part A): each fold's `nodes/<id>.json` and their index `nodes/`, revalidated
/// always, a strong ETag of the bytes, 304 on `If-None-Match`; held in goldens/serve/nodes.json.
#[test]
fn each_live_node_and_their_index_revalidate_by_etag() {
    let s = site("nodes");
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_793_361_600);
    let needs = "{\"id\":\"needs\",\"source\":\"chitin pending --as bobby\",\"updated\":\"2026-10-30T12:00:00Z\",\"ok\":true,\"stale_since\":null,\"cadence_s\":30,\"data\":{\"title\":\"Needs you\"}}\n";
    let inbox = "{\"id\":\"fleet/inbox\",\"source\":\"chitin inbox\",\"updated\":\"2026-10-30T11:59:00Z\",\"ok\":false,\"stale_since\":\"2026-10-30T11:50:00Z\",\"cadence_s\":60,\"data\":{\"title\":\"Inbox\"}}\n";
    for (p, body) in [
        ("nodes/needs.json", needs),
        ("nodes/fleet/inbox.json", inbox),
        ("nodes/broken.json", "not json\n"),
        ("nodes/.needs.json.tmp", "{"),
    ] {
        let f = s.root.join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, body).unwrap();
        fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
    }
    for d in ["nodes/fleet", "nodes"] {
        fs::File::open(s.root.join(d)).unwrap().set_modified(t).unwrap();
    }
    let etag = |target: &str| respond(&s, &req("GET", target, &[], "")).header("ETag").unwrap().to_string();
    let (node_etag, index_etag) = (etag("/nodes/needs.json"), etag("/nodes/"));
    let cases: Vec<(&str, Request)> = vec![
        ("a fold's node: always revalidated, its bytes' digest the ETag", req("GET", "/nodes/needs.json", &[], "")),
        ("its ETag again: 304, no body", req("GET", "/nodes/needs.json", &[("If-None-Match", &node_etag)], "")),
        ("an older ETag: the whole node", req("GET", "/nodes/needs.json", &[("If-None-Match", "\"sha-256:00\"")], "")),
        ("a node whose id holds a slash, from its subdirectory", req("GET", "/nodes/fleet/inbox.json", &[], "")),
        ("the index of nodes: each node's id, href and ETag, and its freshness", req("GET", "/nodes/", &[], "")),
        ("the index unchanged: 304", req("GET", "/nodes/", &[("If-None-Match", &index_etag)], "")),
        ("the index without its slash moves to it", req("GET", "/nodes", &[], "")),
    ];
    let got: Vec<Value> = cases
        .iter()
        .map(|(what, r)| {
            let res = respond(&s, r);
            let body: Value = serde_json::from_slice(&res.body).unwrap_or(Value::Null);
            json!({ "what": what, "request": { "method": r.method, "target": r.target, "headers": r.headers }, "status": res.status, "headers": res.headers, "body": body })
        })
        .collect();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("goldens/serve/nodes.json");
    let text = serde_json::to_string_pretty(&got).unwrap() + "\n";
    if std::env::var("FOLD_BLESS").is_ok() {
        fs::write(&path, &text).unwrap();
    }
    assert!(
        text == fs::read_to_string(&path).unwrap_or_default(),
        "goldens/serve/nodes.json is stale (FOLD_BLESS=1 cargo test --test serve)"
    );
    // the index's ETag for a node is the one the node itself answers with, and it moves when the node does
    let index: Value = serde_json::from_slice(&respond(&s, &req("GET", "/nodes/", &[], "")).body).unwrap();
    assert_eq!(index["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "needs").unwrap()["etag"], json!(node_etag));
    fs::write(s.root.join("nodes/needs.json"), needs.replace("12:00:00Z", "12:01:00Z")).unwrap();
    assert_ne!(etag("/nodes/needs.json"), node_etag);
    assert_ne!(etag("/nodes/"), index_etag);
    assert_eq!(respond(&s, &req("GET", "/nodes/needs.json", &[("If-None-Match", &node_etag)], "")).status, 200);
    let _ = fs::remove_dir_all(&s.root);
}

/// One fold per file (Addendum 2): a fold's JSON-LD (`<id>.jsonld`, written by rename) is served as `application/ld+json`, always
/// revalidated, its bytes' digest the ETag; a manifest the same. Held in goldens/serve/folds.json. Then the long poll: `?wait=`
/// with the held ETag answers 304 when the time runs out and 200 as soon as the file is renamed over.
#[test]
fn each_fold_file_revalidates_by_etag_and_a_wait_answers_when_it_moves() {
    let s = site("folds");
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_793_361_600);
    let needs = "{\"@id\":\"fold:fleet/needs\",\"@type\":\"Fold\",\"id\":\"needs\",\"title\":\"Needs you\",\"updated\":\"2026-10-30T12:00:00Z\",\"madeBy\":{\"query\":\"needs\",\"version\":1,\"href\":\"/fold-data/fleet/needs.cypher\"},\"data\":[]}\n";
    let every = "{\"@id\":\"fold:fleet/everything\",\"@type\":\"FoldManifest\",\"id\":\"everything\",\"parts\":[{\"@id\":\"fold:fleet/needs\",\"@type\":\"FoldRef\",\"url\":\"/fold-data/fleet/needs.jsonld\",\"etag\":null,\"updated\":null}]}\n";
    for (p, body) in [("fleet/needs.jsonld", needs), ("fleet/everything.jsonld", every)] {
        let f = s.root.join(p);
        fs::write(&f, body).unwrap();
        fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
    }
    let etag = respond(&s, &req("GET", "/fleet/needs.jsonld", &[], "")).header("ETag").unwrap().to_string();
    let cases: Vec<(&str, Request)> = vec![
        ("a fold's own file: JSON-LD, always revalidated, its bytes' digest the ETag", req("GET", "/fleet/needs.jsonld", &[], "")),
        ("its ETag again: 304, no body", req("GET", "/fleet/needs.jsonld", &[("If-None-Match", &etag)], "")),
        ("a manifest: the same rule", req("GET", "/fleet/everything.jsonld", &[], "")),
        ("a wait with nothing held to wait against: answered at once", req("GET", "/fleet/needs.jsonld?wait=25", &[], "")),
    ];
    let got: Vec<Value> = cases
        .iter()
        .map(|(what, r)| {
            let res = respond(&s, r);
            let body: Value = serde_json::from_slice(&res.body).unwrap_or(Value::Null);
            json!({ "what": what, "request": { "method": r.method, "target": r.target, "headers": r.headers }, "status": res.status, "headers": res.headers, "body": body })
        })
        .collect();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("goldens/serve/folds.json");
    let text = serde_json::to_string_pretty(&got).unwrap() + "\n";
    if std::env::var("FOLD_BLESS").is_ok() {
        fs::write(&path, &text).unwrap();
    }
    assert!(text == fs::read_to_string(&path).unwrap_or_default(), "goldens/serve/folds.json is stale (FOLD_BLESS=1 cargo test --test serve)");

    // Unchanged for the whole wait: one 304, after the wait and not before.
    let held = [("If-None-Match", etag.as_str())];
    let t0 = std::time::Instant::now();
    assert_eq!(respond(&s, &req("GET", "/fleet/needs.jsonld?wait=1", &held, "")).status, 304);
    assert!(t0.elapsed() >= Duration::from_millis(900), "a wait is held for its time");
    // Renamed over while waiting: answered with the new bytes as soon as it is seen, long before the wait is up.
    let root = s.root.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let tmp = root.join("fleet/needs.jsonld.tmp");
        fs::write(&tmp, needs.replace("12:00:00Z", "12:01:00Z")).unwrap();
        fs::rename(&tmp, root.join("fleet/needs.jsonld")).unwrap();
    });
    let t0 = std::time::Instant::now();
    let r = respond(&s, &req("GET", "/fleet/needs.jsonld?wait=20", &held, ""));
    writer.join().unwrap();
    assert_eq!(r.status, 200);
    assert!(t0.elapsed() < Duration::from_secs(5), "a moved file ends the wait");
    assert_ne!(r.header("ETag").unwrap(), etag);
    let _ = fs::remove_dir_all(&s.root);
}

/// One raw request to the real loop, and its whole answer.
fn over_the_wire(port: u16, raw: &[u8]) -> String {
    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
    c.write_all(raw).unwrap();
    let mut out = String::new();
    c.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn the_loop_times_each_answer_and_takes_no_body() {
    let s = site("loop");
    let root = s.root.clone();
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || run(l, s, None));
    let out = over_the_wire(port, b"GET /a%20b/ HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(out.starts_with("HTTP/1.1 200 OK\r\n"), "{out}");
    assert!(out.lines().any(|l| l.starts_with("Server-Timing: digest;desc=\"sha-256:") && l.contains(", serve;dur=")), "{out}");
    assert!(out.ends_with("<h1>Desk</h1></main>\n"), "{out}");
    let out = over_the_wire(port, b"POST /_v HTTP/1.1\r\nContent-Type: text/ping\r\nContent-Length: 4\r\n\r\nPING");
    assert!(out.starts_with("HTTP/1.1 413 "), "{out}");
    // an act's form is the one body taken, read only to be dropped, and answered by a page; one too big is refused unread
    let out = over_the_wire(
        port,
        b"POST /act/needs/0 HTTP/1.1\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 8\r\n\r\ncap=x&c=",
    );
    assert!(out.starts_with("HTTP/1.1 405 ") && out.contains("<h1 tabindex=\"-1\">Acting from here isn't on yet</h1>"), "{out}");
    let out = over_the_wire(port, b"POST /act/needs/0 HTTP/1.1\r\nContent-Length: 9000\r\n\r\n");
    assert!(out.starts_with("HTTP/1.1 413 "), "{out}");
    // it wrote nothing: the directory is the one site() made
    let mut names: Vec<String> = fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["a b", "fleet", "fold@sha256:5e1f.css", "index.html", "sign", "sw.js", "view.js"]);
    let _ = fs::remove_dir_all(&root);
}

/// The actor the act goldens give the server: it records each call, says `written` the first time a message reaches a state and
/// noop after, and cannot reach the seat behind `m-down`.
#[derive(Clone, Default)]
struct Stub(Arc<Mutex<Vec<String>>>);

impl Actor for Stub {
    fn ack(&self, msg_id: &str, state: &str, to: &str, why: Option<&str>, act: &str) -> Result<Done, String> {
        let call = format!("{msg_id} {state} to={to} ref=fold:{act}{}", why.map(|w| format!(" why={w}")).unwrap_or_default());
        let mut seen = self.0.lock().unwrap();
        let before = seen.contains(&call);
        seen.push(call);
        match (msg_id, before) {
            ("m-down", _) => Err("timeout: seat-b did not answer".into()),
            (_, true) => Ok(Done::Already),
            _ => Ok(Done::Ok),
        }
    }
    fn say(&self, to: &str, text: &str, in_reply_to: Option<&str>, act: &str) -> Result<Done, String> {
        let call = format!("say to={to} reply={} ref=fold:{act} text={text}", in_reply_to.unwrap_or("-"));
        self.0.lock().unwrap().push(call);
        if to == "seat-down" {
            return Err("timeout: seat-down did not answer".into());
        }
        Ok(Done::Ok)
    }
}

const NOW: i64 = 1_793_361_600;
const KEY: [u8; 32] = [7; 32];
const ME: &str = "bobby@example.com";
const HOST: &str = "phobos.example.ts.net";

/// A site as `site()` writes it (page.rs), acting for ME at HOST through `stub`: a Needs-you item with its three acts, a passkey
/// act, chitin's `say` (a pair this server never runs) and the legacy `{cap: "ack", call: "status"}` shape, an act naming no
/// message, and one whose seat is down. Each act is `{cap, call}` as Allie's cap host names them (personal-allie-lead 4f93c11f).
fn acting_site(name: &str, stub: &Stub) -> Site {
    let root = std::env::temp_dir().join(format!("fold-serve-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let a = |call: &str, msg: &str| json!({ "cap": "chitin", "call": call, "label": call, "args": { "msg_id": msg, "from": "seat-a" } });
    let passkey = json!({ "cap": "approve", "call": "sign", "label": "Sign", "args": { "msg_id": "m-1", "from": "seat-a" } });
    let legacy = json!({ "cap": "ack", "call": "status", "label": "Ack", "args": { "msg_id": "m-1", "from": "seat-a" } });
    let kid = |id: &str| json!({ "id": id, "title": id });
    // A typed say (Bobby 07c5f8dc): its one line, printable ASCII, up to 96.
    let line = json!({ "field": "line", "label": "Your reply", "maxlength": 96, "charset": "ascii-printable" });
    let say = |to: &str| json!({ "cap": "chitin", "call": "say", "label": "Reply", "args": { "to": to, "in_reply_to": "m-1" }, "input": line });
    let nodes = json!([
        ["root", { "title": "Everything", "trail": [], "kids": [kid("needs")] }],
        ["needs", { "title": "Needs you", "trail": ["Everything"], "kids": [kid("m 1"), kid("bare"), kid("down"), kid("talk"), kid("mute"), kid("loose"), kid("far")] }],
        ["needs~m 1", { "title": "From seat-a", "trail": ["Everything", "Needs you"], "kids": [], "text": ["Ship the fix?"],
            "acts": [a("ack", "m-1"), a("defer", "m-1"), a("decline", "m-1"), passkey, a("say", "m-1"), legacy] }],
        ["needs~bare", { "title": "No message", "trail": ["Everything", "Needs you"], "kids": [],
            "acts": [{ "cap": "chitin", "call": "ack", "label": "Ack", "args": {} }] }],
        ["needs~down", { "title": "Seat down", "trail": ["Everything", "Needs you"], "kids": [], "acts": [a("ack", "m-down")] }],
        ["needs~talk", { "title": "Talk to seat-a", "trail": ["Everything", "Needs you"], "kids": [], "acts": [say("seat-a")] }],
        ["needs~mute", { "title": "An ack with a typed field", "trail": ["Everything", "Needs you"], "kids": [],
            "acts": [{ "cap": "chitin", "call": "ack", "label": "Ack", "args": { "msg_id": "m-2", "from": "seat-a" }, "input": line }] }],
        ["needs~loose", { "title": "A say in a charset it can't have", "trail": ["Everything", "Needs you"], "kids": [],
            "acts": [{ "cap": "chitin", "call": "say", "label": "Reply", "args": { "to": "seat-a" },
                "input": { "field": "line", "label": "Your reply", "maxlength": 96, "charset": "utf-8" } }] }],
        ["needs~far", { "title": "Talk to a seat that is down", "trail": ["Everything", "Needs you"], "kids": [], "acts": [say("seat-down")] }]
    ]);
    let pages: Value =
        serde_json::from_str(&fold_core::wasm::site_text(&json!({ "nodes": nodes, "source": "fleet" }).to_string())).unwrap();
    for p in pages.as_array().unwrap() {
        let f = root.join(p["file"].as_str().unwrap());
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, p["html"].as_str().or(p["json"].as_str()).unwrap()).unwrap();
    }
    let acting = Acting { login: ME.into(), host: HOST.into(), key: KEY.to_vec(), actor: Box::new(stub.clone()), spent: Default::default(), needs_as: None, notify_as: None, pending: Default::default() };
    Site { root, mount: "/fold".into(), no_store: vec![], acting: Some(acting), reporting: None, private: None }
}

/// A request as tailscale serve hands one on from ME's own page: loopback, ME's login, through serve, same-origin.
fn from_me(method: &str, target: &str, body: &str, change: &[(&str, Option<&str>)]) -> Request {
    let mut h: Vec<(String, String)> = [
        ("Tailscale-User-Login", ME),
        ("X-Forwarded-For", "100.64.0.2"),
        ("X-Forwarded-Proto", "https"),
        ("X-Forwarded-Host", HOST),
        ("Sec-Fetch-Site", "same-origin"),
        ("Content-Type", "application/x-www-form-urlencoded"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    for (k, v) in change {
        h.retain(|(n, _)| n != k);
        if let Some(v) = v {
            h.push((k.to_string(), v.to_string()));
        }
    }
    let mut r = req(method, target, &[], body);
    r.headers = h;
    r.peer = Some("127.0.0.1".parse().unwrap());
    r
}

/// The act's fixity as the site's act map holds it.
fn fixity(s: &Site, id: &str) -> String {
    let map: Value = serde_json::from_slice(&fs::read(s.root.join("_acts.json")).unwrap()).unwrap();
    map[id]["fixity"].as_str().unwrap().to_string()
}

/// What a page says in its status line, and the tokens its forms carry.
fn said(html: &str) -> (Option<String>, Vec<String>) {
    let status =
        html.split("role=\"status\">").nth(1).and_then(|r| r.split("</span>").next()).filter(|t| !t.is_empty()).map(str::to_string);
    let tokens = html.split("name=\"token\" value=\"").skip(1).map(|r| r.split('"').next().unwrap().to_string()).collect();
    (status, tokens)
}

#[test]
fn every_act_refusal_and_success() {
    let stub = Stub::default();
    let s = acting_site("acts", &stub);
    let page = "/needs/m%201/";
    let ack = "/act/needs/m%201/ack";
    let good = act::mint(&KEY, "needs/m%201/ack", &fixity(&s, "needs/m%201/ack"), ME, NOW);
    let body = |t: &str| format!("token={t}&cap=chitin&call=ack&args.msg_id=m-1&args.from=seat-a");
    let gb = body(&good);
    let mut far = from_me("POST", ack, &gb, &[]);
    far.peer = Some("10.0.0.9".parse().unwrap());
    let other_key = act::mint(&[9; 32], "needs/m%201/ack", &fixity(&s, "needs/m%201/ack"), ME, NOW);
    let expired = act::mint(&KEY, "needs/m%201/ack", &fixity(&s, "needs/m%201/ack"), ME, NOW - act::TTL - 1);
    let changed = act::mint(&KEY, "needs/m%201/ack", &"0".repeat(64), ME, NOW);
    let gone = act::mint(&KEY, "needs/gone/ack", &"0".repeat(64), ME, NOW);
    let talk = "/act/needs/talk/say";
    // each say case its own form: a token minted a second apart is another token
    let tok = |k: i64| act::mint(&KEY, "needs/talk/say", &fixity(&s, "needs/talk/say"), ME, NOW + k);
    let sb = |t: &str, text: &str| format!("token={t}&cap=chitin&call=say&args.to=seat-a&args.in_reply_to=m-1&args.line={text}");
    let far_tok = act::mint(&KEY, "needs/far/say", &fixity(&s, "needs/far/say"), ME, NOW);
    let mut far_say = from_me("POST", talk, &sb(&tok(0), "Ship it."), &[]);
    far_say.peer = Some("100.64.0.9".parse().unwrap());
    let cases: Vec<(&str, Request)> = vec![
        ("an act's page for ME: each form's token filled, private, revalidated", from_me("GET", page, "", &[])),
        (
            "an act's page for another login: no token filled",
            from_me("GET", page, "", &[("Tailscale-User-Login", Some("eve@example.com"))]),
        ),
        ("a page with no act: as it is on disk", from_me("GET", "/needs/", "", &[])),
        ("the act map is never served", from_me("GET", "/_acts.json", "", &[])),
        ("an act is posted, never got", from_me("GET", ack, "", &[])),
        ("nor HEAD", from_me("HEAD", ack, "", &[])),
        ("nor PUT", from_me("PUT", ack, &gb, &[])),
        ("not from loopback", far),
        ("no login", from_me("POST", ack, &gb, &[("Tailscale-User-Login", None)])),
        ("another login", from_me("POST", ack, &gb, &[("Tailscale-User-Login", Some("eve@example.com"))])),
        ("a Q-encoded login", from_me("POST", ack, &gb, &[("Tailscale-User-Login", Some("=?utf-8?q?bobby@example.com?="))])),
        ("no X-Forwarded-Proto", from_me("POST", ack, &gb, &[("X-Forwarded-Proto", None)])),
        ("another X-Forwarded-Host", from_me("POST", ack, &gb, &[("X-Forwarded-Host", Some("evil.example"))])),
        ("Sec-Fetch-Site cross-site", from_me("POST", ack, &gb, &[("Sec-Fetch-Site", Some("cross-site"))])),
        ("Sec-Fetch-Site same-site", from_me("POST", ack, &gb, &[("Sec-Fetch-Site", Some("same-site"))])),
        ("Sec-Fetch-Site none", from_me("POST", ack, &gb, &[("Sec-Fetch-Site", Some("none"))])),
        ("no Sec-Fetch-Site, Origin null", from_me("POST", ack, &gb, &[("Sec-Fetch-Site", None), ("Origin", Some("null"))])),
        (
            "no Sec-Fetch-Site, another origin",
            from_me("POST", ack, &gb, &[("Sec-Fetch-Site", None), ("Origin", Some("https://evil.example"))]),
        ),
        ("no Sec-Fetch-Site and no Origin", from_me("POST", ack, &gb, &[("Sec-Fetch-Site", None)])),
        ("same-origin, but an Origin that is not", from_me("POST", ack, &gb, &[("Origin", Some("https://evil.example"))])),
        ("not a form", from_me("POST", ack, &gb, &[("Content-Type", Some("application/json"))])),
        ("no body", from_me("POST", ack, "", &[])),
        ("no token", from_me("POST", ack, "cap=chitin&call=ack", &[])),
        ("a token of the wrong shape", from_me("POST", ack, &body("v2.1.2.3"), &[])),
        ("a token of the wrong length", from_me("POST", ack, &body(&good[..good.len() - 1]), &[])),
        ("the form's call is not the fold's: a tripwire", from_me("POST", ack, &gb.replace("call=ack", "call=decline"), &[])),
        ("nor is the form's cap", from_me("POST", ack, &gb.replace("cap=chitin", "cap=approve"), &[])),
        ("an act id that is not one", from_me("POST", "/act/needs/%zz/ack", &gb, &[])),
        ("no such act", from_me("POST", "/act/needs/m%201/nudge", &gb, &[])),
        ("the passkey (approve/sign) is never run here", from_me("POST", "/act/needs/m%201/sign", &gb, &[])),
        ("nor chitin/say: only chitin's ack, defer and decline", from_me("POST", "/act/needs/m%201/say", &gb, &[])),
        ("nor the legacy {cap: ack, call: status}", from_me("POST", "/act/needs/m%201/status", &gb, &[])),
        ("a token minted by another key", from_me("POST", ack, &body(&other_key), &[])),
        ("an expired token: the page again, a fresh token, nothing done", from_me("POST", ack, &body(&expired), &[])),
        ("a form no server filled: the same", from_me("POST", ack, &body(""), &[])),
        ("the item changed since the page was served: the page again, nothing done", from_me("POST", ack, &body(&changed), &[])),
        (
            "the item has gone: the page of a fold that is not there, with its way back",
            from_me("POST", "/act/needs/gone/ack", &body(&gone), &[]),
        ),
        (
            "an act that names no message",
            from_me("POST", "/act/needs/bare/ack", &body(&act::mint(&KEY, "needs/bare/ack", &fixity(&s, "needs/bare/ack"), ME, NOW)), &[]),
        ),
        (
            "chitin does not take it",
            from_me("POST", "/act/needs/down/ack", &body(&act::mint(&KEY, "needs/down/ack", &fixity(&s, "needs/down/ack"), ME, NOW)), &[]),
        ),
        ("an act's typed field: its text box before its button, its token filled", from_me("GET", "/needs/talk/", "", &[])),
        ("say: the forged login of another person", from_me("POST", talk, &sb(&tok(0), "Ship it."), &[("Tailscale-User-Login", Some("eve@example.com"))])),
        ("say: ME's login, forged from off the host", far_say),
        ("say: through no tailscale serve", from_me("POST", talk, &sb(&tok(0), "Ship it."), &[("X-Forwarded-Host", None)])),
        ("say: a form no server filled", from_me("POST", talk, &sb("", "Ship it."), &[])),
        ("say: nothing typed", from_me("POST", talk, &sb(&tok(1), "+++"), &[])),
        ("say: past its maxlength", from_me("POST", talk, &sb(&tok(2), &"a".repeat(97)), &[])),
        ("say: not printable ASCII", from_me("POST", talk, &sb(&tok(3), "caf%C3%A9"), &[])),
        ("say: a line break", from_me("POST", talk, &sb(&tok(4), "one%0Atwo"), &[])),
        ("say: a lone --flag, which chitin would read as its own", from_me("POST", talk, &sb(&tok(5), "--queue"), &[])),
        ("say: no typed field", from_me("POST", talk, &sb(&tok(6), "x").replace("&args.line=x", ""), &[])),
        ("say: two typed fields", from_me("POST", talk, &format!("{}&args.line=y", sb(&tok(7), "x")), &[])),
        ("say: an ack's free text never reaches chitin: an ack with a typed field runs nothing", from_me("POST", "/act/needs/mute/ack", &format!("{}&args.line=hi", body(&act::mint(&KEY, "needs/mute/ack", &fixity(&s, "needs/mute/ack"), ME, NOW))), &[])),
        ("say: an input this server doesn't take runs nothing", from_me("POST", "/act/needs/loose/say", &sb(&act::mint(&KEY, "needs/loose/say", &fixity(&s, "needs/loose/say"), ME, NOW), "hi"), &[])),
        ("say: chitin does not take it, and the form is not spent", from_me("POST", "/act/needs/far/say", &sb(&far_tok, "Ship it."), &[])),
        ("say: so the same form may try again", from_me("POST", "/act/needs/far/say", &sb(&far_tok, "Ship it."), &[])),
        ("say: 96 printable characters, sent, and back to the fold", from_me("POST", talk, &sb(&tok(8), &format!("Ship it, {}", "~".repeat(87))), &[])),
        ("say: the same form again: sent once, and harmless", from_me("POST", talk, &sb(&tok(8), "Ship it again."), &[])),
        ("the fold then says so", from_me("GET", "/needs/talk/?did=say&as=ok", "", &[])),
        ("ack: done, and back to the fold", from_me("POST", ack, &gb, &[])),
        ("the fold then says so", from_me("GET", "/needs/m%201/?did=ack&as=ok", "", &[])),
        ("ack again, the same token: done before, and harmless", from_me("POST", ack, &gb, &[])),
        ("a ?did= that is not in the table says nothing", from_me("GET", "/needs/m%201/?did=%3Cb%3E&as=ok", "", &[])),
        (
            "defer: with chitin's reason",
            from_me(
                "POST",
                "/act/needs/m%201/defer",
                &body(&act::mint(&KEY, "needs/m%201/defer", &fixity(&s, "needs/m%201/defer"), ME, NOW)).replace("call=ack", "call=defer"),
                &[],
            ),
        ),
        (
            "decline, Origin and no Sec-Fetch-Site (an older browser)",
            from_me(
                "POST",
                "/act/needs/m%201/decline",
                &body(&act::mint(&KEY, "needs/m%201/decline", &fixity(&s, "needs/m%201/decline"), ME, NOW))
                    .replace("call=ack", "call=decline"),
                &[("Sec-Fetch-Site", None), ("Origin", Some("https://phobos.example.ts.net"))],
            ),
        ),
    ];
    let got: Vec<Value> = cases
        .iter()
        .map(|(what, r)| {
            let before = stub.0.lock().unwrap().len();
            let (res, log) = answer(&s, r, NOW);
            let calls: Vec<String> = stub.0.lock().unwrap()[before..].to_vec();
            let html = res.header("Content-Type").is_some_and(|c| c.starts_with("text/html"));
            let text = String::from_utf8_lossy(&res.body).to_string();
            let body = if html {
                let (status, tokens) = said(&text);
                json!({ "html_bytes": res.body.len(), "says": status, "tokens": tokens, "h1": text.split("<h1").nth(1).and_then(|h| h.split('>').nth(1)).and_then(|h| h.split('<').next()) })
            } else {
                json!(text)
            };
            json!({
                "what": what,
                "request": { "method": r.method, "target": r.target, "peer": r.peer.map(|p| p.to_string()), "headers": r.headers, "body": String::from_utf8_lossy(&r.body) },
                "status": res.status,
                "headers": res.headers.iter().filter(|(k, _)| k != "Server-Timing" && k != "Content-Digest" && k != "Last-Modified").collect::<Vec<_>>(),
                "body": body,
                "actor": calls,
                "log": log,
            })
        })
        .collect();
    // The actor saw exactly the three that passed every check, and the replay; nothing for any refusal.
    assert_eq!(
        *stub.0.lock().unwrap(),
        [
            "m-down acting to=seat-a ref=fold:needs/down/ack",
            "say to=seat-down reply=m-1 ref=fold:needs/far/say text=Ship it.",
            "say to=seat-down reply=m-1 ref=fold:needs/far/say text=Ship it.",
            &format!("say to=seat-a reply=m-1 ref=fold:needs/talk/say text=Ship it, {}", "~".repeat(87)),
            "m-1 acting to=seat-a ref=fold:needs/m%201/ack",
            "m-1 acting to=seat-a ref=fold:needs/m%201/ack",
            "m-1 deferred to=seat-a ref=fold:needs/m%201/defer why=Deferred from Basis",
            "m-1 declined to=seat-a ref=fold:needs/m%201/decline why=Declined from Basis"
        ]
    );
    // A token the GET filled is one the POST takes.
    let (_, tokens) = said(&String::from_utf8_lossy(&answer(&s, &from_me("GET", page, "", &[]), NOW).0.body));
    assert_eq!(
        tokens.iter().filter(|t| !t.is_empty()).count(),
        3,
        "ack, defer and decline get one; the passkey and archive forms, which this server never runs, do not"
    );
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("goldens/serve/acts.json");
    let text = serde_json::to_string_pretty(&got).unwrap() + "\n";
    if std::env::var("FOLD_BLESS").is_ok() {
        fs::write(&path, &text).unwrap();
    }
    assert!(
        text == fs::read_to_string(&path).unwrap_or_default(),
        "goldens/serve/acts.json is stale (FOLD_BLESS=1 cargo test --test serve)"
    );
    let _ = fs::remove_dir_all(&s.root);
}

/// The site tools/act-e2e.sh serves (goldens/serve/act-site): one Needs-you item with its acts and a typed say, as `site()` writes it.
#[test]
fn the_e2e_site_is_what_site_writes() {
    let a = |call: &str| json!({ "cap": "chitin", "call": call, "label": call, "args": { "msg_id": "m-1", "from": "seat-a" } });
    let nodes = json!([
        ["root", { "title": "Everything", "trail": [], "kids": [{ "id": "m1", "title": "From seat-a" }, { "id": "talk", "title": "Talk to seat-a" }] }],
        ["m1", { "title": "From seat-a", "trail": ["Everything"], "kids": [], "text": ["Ship the fix?"], "acts": [a("ack"), a("defer"), a("decline")] }],
        ["talk", { "title": "Talk to seat-a", "trail": ["Everything"], "kids": [], "acts": [{ "cap": "chitin", "call": "say", "label": "Reply",
            "args": { "to": "seat-a", "in_reply_to": "m-1" },
            "input": { "field": "line", "label": "Your reply", "maxlength": 96, "charset": "ascii-printable" } }] }]
    ]);
    let pages: Value =
        serde_json::from_str(&fold_core::wasm::site_text(&json!({ "nodes": nodes, "source": "fleet" }).to_string())).unwrap();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("goldens/serve/act-site");
    for p in pages.as_array().unwrap() {
        let f = dir.join(p["file"].as_str().unwrap());
        let want = p["html"].as_str().or(p["json"].as_str()).unwrap();
        if std::env::var("FOLD_BLESS").is_ok() {
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(&f, want).unwrap();
        }
        assert!(fs::read_to_string(&f).ok().as_deref() == Some(want), "{} is stale (FOLD_BLESS=1 cargo test --test serve)", f.display());
    }
}

/// `fold serve --private seats/` (Bobby ecc464a7): every path under it, its file, its act route and its comment page, read only by
/// ME through serve, and 403 before anything is looked at for anyone else, so a refusal says nothing of what is there (no 301, no
/// 404). The rest of the site is the tailnet's as before. Held in goldens/serve/private.json.
#[test]
fn a_private_prefix_is_read_by_one_login_alone() {
    let mut s = site("private");
    for (p, body) in [
        ("seats/claude-break-glass/index.html", "<!doctype html><title>claude-break-glass — Seats</title><main><h1>claude-break-glass</h1></main>\n"),
        ("seats/claude-break-glass/page.json", "{\"title\":\"claude-break-glass\"}\n"),
        ("seatsx/index.html", "<!doctype html><title>Not seats</title><main><h1>Not seats</h1></main>\n"),
    ] {
        let f = s.root.join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, body).unwrap();
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_793_361_600);
        fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
    }
    s.private = Some(Private { prefixes: vec!["seats/".into()], login: ME.into(), host: HOST.into() });
    // a read as tailscale serve hands one on: a typed URL, so no Sec-Fetch-Site of same-origin and no body
    let read = |method: &str, target: &str, change: &[(&str, Option<&str>)]| {
        let mut c: Vec<(&str, Option<&str>)> = vec![("Sec-Fetch-Site", Some("none")), ("Content-Type", None)];
        c.extend_from_slice(change);
        from_me(method, target, "", &c)
    };
    let page = "/seats/claude-break-glass/";
    let etag = answer(&s, &read("GET", page, &[]), NOW).0.header("ETag").unwrap().to_string();
    let eve = [("Tailscale-User-Login", Some("eve@example.com"))];
    let mut far = read("GET", page, &[]);
    far.peer = Some("100.64.0.9".parse().unwrap());
    let cases: Vec<(&str, Request)> = vec![
        ("ME, a typed URL: served, private and revalidated", read("GET", page, &[])),
        ("ME from a link on another site: a read is not held to same-origin", read("GET", page, &[("Sec-Fetch-Site", Some("cross-site"))])),
        ("ME, a HEAD", read("HEAD", page, &[])),
        ("ME, revalidated and unchanged: 304", read("GET", page, &[("If-None-Match", Some(&etag))])),
        ("ME, its data document: private too", read("GET", "/seats/claude-break-glass/page.json", &[])),
        ("ME, a directory without its slash: moves to it", read("GET", "/seats/claude-break-glass", &[])),
        ("ME, nothing there: 404", read("GET", "/seats/gone/", &[])),
        ("another login: 403", read("GET", page, &eve)),
        ("no login: 403", read("GET", page, &[("Tailscale-User-Login", None)])),
        ("not from loopback: 403", far),
        ("not through serve: 403", read("GET", page, &[("X-Forwarded-Host", None)])),
        ("another login, the prefix itself", read("GET", "/seats/", &eve)),
        ("another login, a directory without its slash: 403, not a 301 that says it is there", read("GET", "/seats/claude-break-glass", &eve)),
        ("another login, nothing there: 403, not a 404", read("GET", "/seats/gone/", &eve)),
        ("another login, the prefix percent-encoded", read("GET", "/se%61ts/claude-break-glass/", &eve)),
        ("another login, an empty segment first", read("GET", "//seats/claude-break-glass/", &eve)),
        ("another login, the slash encoded within one segment", read("GET", "/seats%2Fclaude-break-glass/", &eve)),
        ("another login, a segment that will not decode: held as private", read("GET", "/seats/%zz/", &eve)),
        ("another login, its comment page", read("GET", "/comment/seats/claude-break-glass/", &eve)),
        ("another login, an act on it", from_me("POST", "/act/seats/claude-break-glass/say", "token=", &eve)),
        ("another login, a path that only starts the same: the tailnet's", read("GET", "/seatsx/", &eve)),
        ("another login, the root: the tailnet's", read("GET", "/", &eve)),
    ];
    let got: Vec<Value> = cases
        .iter()
        .map(|(what, r)| {
            let res = answer(&s, r, NOW).0;
            json!({
                "what": what,
                "request": { "method": r.method, "target": r.target, "headers": r.headers, "peer": r.peer.map(|p| p.to_string()) },
                "status": res.status,
                "headers": res.headers,
                "body_bytes": res.body.len(),
            })
        })
        .collect();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("goldens/serve/private.json");
    let text = serde_json::to_string_pretty(&got).unwrap() + "\n";
    if std::env::var("FOLD_BLESS").is_ok() {
        fs::write(&path, &text).unwrap();
    }
    assert!(
        text == fs::read_to_string(&path).unwrap_or_default(),
        "goldens/serve/private.json is stale (FOLD_BLESS=1 cargo test --test serve)"
    );
    let _ = fs::remove_dir_all(&s.root);
}

/// The act map's refusal and the `--no-store` class hold for the path the file is read at, not its spelling: an empty segment
/// (`//_acts.json`, `/_acts.json/`, `//sign/…`) is dropped when the file is found, so it is dropped before each check too.
#[test]
fn an_empty_segment_reaches_no_act_map_and_no_cached_live_state() {
    let s = site("empty-segments");
    fs::write(s.root.join("_acts.json"), "{\"needs/m/ack\":{\"cap\":\"chitin\",\"call\":\"ack\"}}\n").unwrap();
    for t in ["/_acts.json", "//_acts.json", "/_acts.json/", "///_acts.json//", "/%2F_acts.json"] {
        let r = respond(&s, &req("GET", t, &[], ""));
        assert_eq!(r.status, 404, "{t}: the act map is never served");
        assert!(!String::from_utf8_lossy(&r.body).contains("chitin"), "{t}: the act map's bytes were served");
    }
    for t in ["/sign/pending.json", "//sign/pending.json", "/sign//pending.json", "/%2Fsign/pending.json"] {
        let r = respond(&s, &req("GET", t, &[], ""));
        assert_eq!(r.status, 200, "{t}");
        assert_eq!(r.header("Cache-Control"), Some("no-store"), "{t}: live state is never stored");
        assert_eq!(r.header("ETag"), None, "{t}: live state carries no validator");
    }
    let _ = fs::remove_dir_all(&s.root);
}

/// The same two checks on a case-insensitive filesystem, where `/_ACTS.json` opens `_acts.json`. The file is written under each
/// other case too, so on Linux, where that is a file of its own, the request finds it and the check is what is held.
#[test]
fn another_case_reaches_no_act_map_and_no_cached_live_state() {
    let s = site("other-case");
    let map = "{\"needs/m/ack\":{\"cap\":\"chitin\",\"call\":\"ack\"}}\n";
    for (name, t) in [("_ACTS.json", "/_ACTS.json"), ("_Acts.JSON", "//_Acts.JSON"), ("_act\u{17f}.json", "/_act%C5%BF.json")] {
        fs::write(s.root.join(name), map).unwrap();
        let r = respond(&s, &req("GET", t, &[], ""));
        assert_eq!(r.status, 404, "{t}: the act map is never served");
        assert!(!String::from_utf8_lossy(&r.body).contains("chitin"), "{t}: the act map's bytes were served");
    }
    for (dir, t) in [("SIGN", "/SIGN/pending.json"), ("Sign", "/Sign/pending.json"), ("\u{17f}ign", "/%C5%BFign/pending.json")] {
        fs::create_dir_all(s.root.join(dir)).unwrap();
        fs::write(s.root.join(dir).join("pending.json"), "[]\n").unwrap();
        let r = respond(&s, &req("GET", t, &[], ""));
        assert_eq!(r.status, 200, "{t}");
        assert_eq!(r.header("Cache-Control"), Some("no-store"), "{t}: live state is never stored");
        assert_eq!(r.header("ETag"), None, "{t}: live state carries no validator");
    }
    let _ = fs::remove_dir_all(&s.root);
}

/// A private prefix on a case-insensitive filesystem (APFS and HFS+ by default, so a Mac's): `/SEATS/a/` opens the same files as
/// `/seats/a/`, so it is gated the same. Here (Linux) the file is not there under the other case, so the gate is what is held:
/// another login gets 403 for every casing of the prefix, never a 404 or the page.
#[test]
fn a_private_prefix_holds_whatever_case_the_path_is_typed_in() {
    let mut s = site("private-case");
    let f = s.root.join("seats/a/index.html");
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    fs::write(&f, "<!doctype html><title>a</title><main><h1>a</h1></main>\n").unwrap();
    s.private = Some(Private { prefixes: vec!["seats/".into()], login: ME.into(), host: HOST.into() });
    let eve = [("Tailscale-User-Login", Some("eve@example.com")), ("Sec-Fetch-Site", Some("none")), ("Content-Type", None)];
    for t in ["/seats/a/", "/SEATS/a/", "/Seats/a/", "/sE%41ts/a/", "/comment/SEATS/a/", "/%C5%BFeats/a/"] {
        assert_eq!(answer(&s, &from_me("GET", t, "", &eve), NOW).0.status, 403, "{t}: another login is refused");
    }
    assert_eq!(answer(&s, &from_me("GET", "/SEATSX/", "", &eve), NOW).0.status, 404, "a path that only starts the same is the tailnet's");
    // APFS folds U+1E9E (capital sharp s) and U+00DF (sharp s) to "ss": a prefix holding ss is held for them too.
    s.private = Some(Private { prefixes: vec!["seats/".into(), "sessions/".into()], login: ME.into(), host: HOST.into() });
    for t in ["/se%E1%BA%9Eions/a/", "/se%C3%9Fions/a/", "/SESSIONS/a/"] {
        assert_eq!(answer(&s, &from_me("GET", t, "", &eve), NOW).0.status, 403, "{t}: another login is refused");
    }
    let _ = fs::remove_dir_all(&s.root);
}

/// A sitemap (Basis's /sitemap.xml, the tailnet's sitemap index) is served as XML, not application/octet-stream (a download).
#[test]
fn a_sitemap_is_served_as_xml() {
    let s = site("xml");
    fs::write(s.root.join("sitemap.xml"), "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\"></sitemapindex>\n").unwrap();
    let res = respond(&s, &req("GET", "/sitemap.xml", &[], ""));
    assert_eq!(res.status, 200);
    assert_eq!(res.header("Content-Type"), Some("application/xml; charset=utf-8"));
    let _ = fs::remove_dir_all(&s.root);
}
