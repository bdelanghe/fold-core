//! Needs you, live (src/needs.rs, BRIEF-stint-2026-11-02-approve-into-fold): the overlay a document gets from `needs.json`, the
//! folds and forms a live item becomes (two passkey verdicts, BRIEF addendum 1), and `fold serve`'s `needs.json` with every refusal, held in
//! goldens/needs/overlay.json and goldens/needs/serve.json. `FOLD_BLESS=1 cargo test --test needs` writes them.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use fold_core::act::{Actor, Done, Push};
use fold_core::serve::{answer, limit, Acting, Request, Site};
use serde_json::{json, Value};

const NOW_MS: i64 = 1_793_361_600_000;
const NOW: i64 = NOW_MS / 1000;
const ME: &str = "bobby@example.com";
const HOST: &str = "phobos.example.ts.net";
const ID: &str = "0123456789ab";

/// What `chitin pending --as bobby --json` might list: one that waits, and one of each kind that must not be shown.
fn pending() -> Value {
    let it = |id: &str, as_: &str, to: Value, text: Value, declined: bool, expired: bool| {
        json!({ "id": id, "as": as_, "to": to, "text": text, "chars": 15, "text_hash": "deadbeefcafe", "age_s": 125,
            "queued_by": "claude-break-glass", "created_at": "2026-10-30T11:57:55.000Z", "declined": declined, "expired": expired,
            "brief": { "ask": "route it", "why": "x", "effect": "y", "undo": { "can": true } } })
    };
    json!([
        it(ID, "bobby", json!("personal-assistant"), json!("Route the plan to the hubs."), false, false),
        it("bbbbbbbbbbbb", "bobby", json!("seat-b"), json!("declined"), true, false),
        it("cccccccccccc", "bobby", json!("seat-c"), json!("expired"), false, true),
        it("dddddddddddd", "work-assistant", json!("seat-d"), json!("another title's"), false, false),
        it("BAD", "bobby", json!("seat-e"), json!("an id chitin would never make"), false, false),
        it("eeeeeeeeeeee", "bobby", json!(""), json!("no recipient"), false, false),
        it("ffffffffffff", "bobby", json!("seat-f"), json!(5), false, false),
        { "id": "0a0a0a0a0a0a", "as": "bobby", "to": "personal-cake-goal", "text": "Land <b>it</b> \"now\".", "declined": false, "expired": false },
    ])
}

/// A page as home's fleet_map.ts writes one: Needs you with an ask and a sign item the producer read minutes ago, and another section.
fn page() -> Value {
    json!({ "title": "Everything", "meta": { "timeZone": "UTC" }, "sections": [
        { "id": "needs", "title": "Needs you", "purpose": "What the agents need from you, each with what to do.",
          "empty": "Nothing needs you right now.", "groups": [{ "title": "", "items": [
            { "id": "needs/ask-0", "action": "Answer cake's question.", "link": { "href": "https://example.test/pr/1", "label": "Open PR #1" } },
            { "id": "needs/sign-999999999999", "name": "To a seat", "nameKind": "agent", "text": "Signed already, minutes ago.", "quoted": true,
              "act": { "cap": "webauthn", "call": "approve", "label": "Approve with passkey",
                "args": { "challenge": "/approve/v1/challenge/999999999999", "assertion": "/approve/v1/assertion/999999999999" } },
              "link": { "href": "https://example.test/approve/#i-999999999999", "label": "Approve on the approval page" } }
          ] }] },
        { "id": "agents", "title": "Agent fleet", "items": [{ "id": "seat-x", "name": "seat-x", "state": "idle" }] }
    ] })
}

fn bless_or_hold(name: &str, got: &Value) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("goldens/needs/{name}"));
    let text = serde_json::to_string_pretty(got).unwrap() + "\n";
    if std::env::var("FOLD_BLESS").is_ok() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &text).unwrap();
    }
    assert!(text == fs::read_to_string(&path).unwrap_or_default(), "goldens/needs/{name} is stale (FOLD_BLESS=1 cargo test --test needs)");
}

fn overlay(case: Value) -> Value {
    serde_json::from_str(&fold_core::wasm::needs_text(&case.to_string())).unwrap()
}

#[test]
fn the_overlay_puts_the_live_list_first_and_nothing_else() {
    let answered = json!({ "as": "bobby", "waiting": fold_core::needs::waiting(&pending(), "bobby") });
    let cases = [
        (
            "read live: the waiting intents, first, as Approvals; the producer's sign item gone, its ask where it was",
            json!({ "root": page(), "needs": answered, "now": NOW_MS }),
        ),
        (
            "the read failed: Approvals says why and offers nothing to sign",
            json!({ "root": page(), "error": "403 not who this server acts for", "now": NOW_MS }),
        ),
        ("no read and no reason: the same, never the producer's list", json!({ "root": page(), "now": NOW_MS })),
        (
            "nothing waits: no Approvals, and the producer's sign item still gone",
            json!({ "root": page(), "needs": { "as": "bobby", "waiting": [] }, "now": NOW_MS }),
        ),
        (
            "an answer is filtered again for its own title: chitin's raw list, not only what the server cut",
            json!({ "root": page(), "needs": { "as": "bobby", "waiting": pending() }, "now": NOW_MS }),
        ),
        (
            "an answer that names no title shows nothing to sign",
            json!({ "root": page(), "needs": { "waiting": pending() }, "now": NOW_MS }),
        ),
        (
            "a document with no Needs you is as it was",
            json!({ "root": { "title": "A deck", "sections": [{ "id": "one", "title": "One" }] }, "needs": answered, "now": NOW_MS }),
        ),
    ];
    let got: Vec<Value> =
        cases.into_iter().map(|(what, case)| json!({ "what": what, "input": case, "root": overlay(case.clone()) })).collect();
    // what a reader is handed widens nothing: only the one well-formed intent queued as bobby, and the one with no age
    let ids: Vec<&str> =
        got[0]["root"]["sections"][0]["groups"][0]["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["needs/sign-0123456789ab", "needs/sign-0a0a0a0a0a0a"]);
    assert_eq!(got[4]["root"], got[0]["root"]);
    bless_or_hold("overlay.json", &Value::Array(got));
}

/// `v` with each intent form's seal taken off, each checked first to be one (64 hex digits: needs.rs `seal_ok`, Consolidator ruling
/// on fold-core#70 at 4019b92), as it differs on every run.
fn unsealed(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(unsealed).collect()),
        Value::Object(m) => {
            let mut m = m.clone();
            if m.get("intent").is_some() {
                let seal = m.remove("seal").expect("an intent form carries its seal");
                assert!(seal.as_str().is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())), "{seal}");
            }
            Value::Object(m.into_iter().map(|(k, x)| (k, unsealed(&x))).collect())
        }
        v => v.clone(),
    }
}

/// The live document folded: Needs you › Approvals › the item, at the producer's id, with its two forms, each naming the intent.
#[test]
fn a_live_item_is_a_fold_with_two_passkey_verdicts() {
    let folds = folded(&json!({ "root": page(), "needs": { "as": "bobby", "waiting": pending() }, "now": NOW_MS }));
    let ids: Vec<&str> = folds.as_array().unwrap().iter().map(|p| p[0].as_str().unwrap()).collect();
    assert!(ids.contains(&"needs~approvals~needs-sign-0123456789ab"), "{ids:?}");
    assert!(ids.contains(&"needs~needs-ask-0"), "the ask stays where the producer put it: {ids:?}");
    assert!(!ids.iter().any(|i| i.contains("999999999999")), "the producer's sign item is gone: {ids:?}");
    let node = folds.as_array().unwrap().iter().find(|p| p[0] == "needs~approvals~needs-sign-0123456789ab").unwrap()[1].clone();
    let path = ["needs", "approvals", "needs-sign-0123456789ab"];
    let tree: Value = serde_json::from_str(&fold_core::wasm::ax_text(
        &json!({ "node": node, "path": path, "mode": "folds", "href": "viewer", "localTimeZone": "UTC" }).to_string(),
    ))
    .unwrap();
    let row = tree["children"].as_array().unwrap().iter().find(|c| c["role"] == "list").unwrap()["children"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["cls"] == "prop act")
        .unwrap()
        .clone();
    assert_eq!(
        unsealed(&row["children"]),
        json!([
            { "role": "form", "name": "Sign with passkey: To personal-assistant: “Route the plan to the hubs.”", "cls": "act", "method": "get", "action": "", "intent": ID, "call": "approve",
              "says": "Route the plan to the hubs.", "to": "personal-assistant", "children": [{ "role": "button", "name": "Sign with passkey: To personal-assistant: “Route the plan to the hubs.”", "cls": "act" }] },
            { "role": "form", "name": "Decline with passkey: To personal-assistant: “Route the plan to the hubs.”", "cls": "act", "method": "get", "action": "", "intent": ID, "call": "decline",
              "says": "Route the plan to the hubs.", "to": "personal-assistant", "children": [{ "role": "button", "name": "Decline with passkey: To personal-assistant: “Route the plan to the hubs.”", "cls": "act" }] },
            { "role": "status", "cls": "result", "id": "did" }
        ])
    );
    let html: Value = serde_json::from_str(&fold_core::wasm::html_text(&tree.to_string())).unwrap();
    let html = html["html"].as_str().unwrap();
    assert!(html.contains(&format!("<form class=\"act\" aria-label=\"Sign with passkey: To personal-assistant: “Route the plan to the hubs.”\" method=\"get\" action=\"\" data-intent=\"{ID}\" data-call=\"approve\" data-says=\"Route the plan to the hubs.\">")), "{html}");
    assert!(
        html.contains(&format!(
            "aria-label=\"Decline with passkey: To personal-assistant: “Route the plan to the hubs.”\" method=\"get\" action=\"\" data-intent=\"{ID}\" data-call=\"decline\" data-says=\"Route the plan to the hubs.\">"
        )),
        "{html}"
    );
}

/// The item's row in the Approvals list carries the same two verdicts as its fold, each named by its label and the row's title, so a
/// row signs or declines where it is listed (Bobby 2026-12-20: "action should always be embedded"). Only the intent's verdicts ride on
/// a row, and only on its own.
#[test]
fn an_approvals_row_carries_its_two_passkey_verdicts() {
    let folds = folded(&json!({ "root": page(), "needs": { "as": "bobby", "waiting": pending() }, "now": NOW_MS }));
    let node = |id: &str| folds.as_array().unwrap().iter().find(|p| p[0] == id).unwrap()[1].clone();
    let list = node("needs~approvals");
    let kid = list["kids"].as_array().unwrap().iter().find(|k| k["id"] == "needs-sign-0123456789ab").unwrap();
    let verdicts: Vec<&str> = kid["acts"].as_array().unwrap().iter().map(|a| a["call"].as_str().unwrap()).collect();
    assert_eq!(verdicts, ["approve", "decline"]);
    let tree: Value = serde_json::from_str(&fold_core::wasm::ax_text(
        &json!({ "node": list, "path": ["needs", "approvals"], "mode": "folds", "href": "viewer", "localTimeZone": "UTC" }).to_string(),
    ))
    .unwrap();
    let rows = tree["children"].as_array().unwrap().iter().find(|c| c["role"] == "list").unwrap()["children"].as_array().unwrap().clone();
    let row = rows.iter().find(|r| r["cls"] == "obj" && r["children"][1]["href"] == "#/needs/approvals/needs-sign-0123456789ab").unwrap();
    let forms: Vec<Value> = row["children"].as_array().unwrap().iter().filter(|c| c["role"] == "form").map(unsealed).collect();
    let title = kid["title"].as_str().unwrap();
    // each names the whole decision where it is pressed: whom it goes to and the words it signs (Codex HOLD on #70 at ba714ab)
    let (sign, decline) =
        (format!("Sign with passkey: {title}: “Route the plan to the hubs.”"), format!("Decline with passkey: {title}: “Route the plan to the hubs.”"));
    assert_eq!(
        forms,
        [
            json!({ "role": "form", "name": sign, "cls": "act", "method": "get", "action": "", "intent": ID,
              "call": "approve", "says": "Route the plan to the hubs.", "to": "personal-assistant", "children": [{ "role": "button", "name": sign, "cls": "act" }] }),
            json!({ "role": "form", "name": decline, "cls": "act", "method": "get", "action": "", "intent": ID,
              "call": "decline", "says": "Route the plan to the hubs.", "to": "personal-assistant", "children": [{ "role": "button", "name": decline, "cls": "act" }] }),
        ]
    );
    // a row that is no intent's (the producer's ask) has no form; its acts stay in its own fold
    let others = node("needs")["kids"].as_array().unwrap().iter().filter(|k| k["id"] != "approvals").all(|k| k.get("acts").is_none());
    assert!(others, "{}", node("needs")["kids"]);
    let html: Value = serde_json::from_str(&fold_core::wasm::html_text(&tree.to_string())).unwrap();
    let html = html["html"].as_str().unwrap();
    assert!(html.contains(&format!("data-intent=\"{ID}\" data-call=\"approve\" data-says=\"Route the plan to the hubs.\">")), "{html}");
    assert!(html.contains(&format!("data-intent=\"{ID}\" data-call=\"decline\" data-says=\"Route the plan to the hubs.\">")), "{html}");
}

/// A sign control is never shown without the decision text it signs (Codex HOLD on fold-core#70 at ba714ab): an intent whose text is
/// blank is still listed, but carries no passkey verdict, neither on its Approvals row nor in its own fold, and its fold says why.
#[test]
fn a_blank_intent_carries_no_passkey_verdict_anywhere() {
    let mut waiting = pending();
    for w in waiting.as_array_mut().unwrap() {
        if w["id"] == ID {
            w["text"] = json!("  ");
        }
    }
    let folds = folded(&json!({ "root": page(), "needs": { "as": "bobby", "waiting": waiting }, "now": NOW_MS }));
    let node = |id: &str| folds.as_array().unwrap().iter().find(|p| p[0] == id).unwrap()[1].clone();
    let list = node("needs~approvals");
    let kids = list["kids"].as_array().unwrap();
    let blank = kids.iter().find(|k| k["id"] == "needs-sign-0123456789ab").unwrap();
    assert!(blank.get("acts").is_none(), "{blank}");
    // the other item still carries its pair, each naming its words
    let other = kids.iter().find(|k| k["id"] == "needs-sign-0a0a0a0a0a0a").unwrap();
    let says: Vec<&str> = other["acts"].as_array().unwrap().iter().map(|a| a["says"].as_str().unwrap()).collect();
    assert_eq!(says, ["Land <b>it</b> \"now\".", "Land <b>it</b> \"now\"."]);
    let item = node("needs~approvals~needs-sign-0123456789ab");
    assert!(item.get("act").is_none() && item.get("acts").is_none(), "{item}");
    assert!(item.to_string().contains("It has no text to sign"), "{item}");
    let tree = fold_core::wasm::ax_text(
        &json!({ "node": list, "path": ["needs", "approvals"], "mode": "folds", "href": "viewer", "localTimeZone": "UTC" }).to_string(),
    );
    assert!(!tree.contains(&format!("\"intent\":\"{ID}\"")), "{tree}");
}

/// Every intent control in a folded document, anywhere: `(intent, words it shows)` for each form that names an intent, from every
/// fold's accessibility tree (rows and folds alike).
fn intent_controls(root: &Value) -> Vec<(String, String)> {
    intent_controls_with(root, &json!({}))
}

/// `intent_controls` of a root folded raw with source files (`from`), as wasm `fold_text` folds it with no `overlay`.
fn intent_controls_with(root: &Value, files: &Value) -> Vec<(String, String)> {
    controls_of(&serde_json::from_str(&fold_core::wasm::fold_text(
        &json!({ "root": root, "files": files, "opts": { "localTimeZone": "UTC" } }).to_string(),
    ))
    .unwrap())
}

/// The viewer's one call (index.html `load`, view.js `open`): `case` (`{root, files?, needs?, error?, live?, now}`) folded with Needs
/// you read live in the same call (wasm `fold_text` with `overlay`, needs.rs `fold_live`).
fn folded(case: &Value) -> Value {
    let mut live = case.as_object().unwrap().clone();
    let root = live.remove("root").unwrap();
    let files = live.remove("files").unwrap_or(json!({}));
    let out = fold_core::wasm::fold_text(&json!({ "root": root, "files": files, "overlay": live, "opts": { "localTimeZone": "UTC" } }).to_string());
    serde_json::from_str(&out).unwrap()
}

/// `intent_controls` of [`folded`]: what the viewer draws.
fn drawn(case: &Value) -> Vec<(String, String)> {
    controls_of(&folded(case))
}

fn controls_of(folds: &Value) -> Vec<(String, String)> {
    let mut out = vec![];
    fn find(v: &Value, out: &mut Vec<(String, String)>) {
        if v["role"] == "form" && v["intent"].is_string() {
            out.push((v["intent"].as_str().unwrap().to_string(), v["name"].as_str().unwrap_or("").to_string()));
        }
        for c in v["children"].as_array().into_iter().flatten() {
            find(c, out);
        }
    }
    for p in folds.as_array().unwrap() {
        let path: Vec<&str> = p[0].as_str().unwrap().split('~').filter(|s| !s.is_empty()).collect();
        let tree: Value = serde_json::from_str(&fold_core::wasm::ax_text(
            &json!({ "node": p[1], "path": path, "mode": "folds", "href": "viewer", "localTimeZone": "UTC" }).to_string(),
        ))
        .unwrap();
        find(&tree, &mut out);
    }
    out
}

/// Codex HOLD on fold-core#70 at 596fce0, first concern ("Invisible-only text such as U+FEFF still produces both verdicts"): words
/// made only of invisible characters are no words, so an intent with such a text gets no verdict, on its row or in its fold.
#[test]
fn an_intent_whose_text_is_only_invisible_characters_carries_no_passkey_verdict() {
    use fold_core::needs::visible;
    for t in ["\u{feff}", "\u{200b}\u{200c}\u{200d}", " \u{2060}\t\u{3164}\u{115f}", "\u{2800}", "\u{e0041}\u{fe0f}", "\u{00ad}\u{180e}", "\u{202e}", "\u{fff9}", "\u{fffa}", "\u{fffb}",
              "\u{fff9}\u{fffa}\u{fffb}", " \u{fffb}\u{2064}\u{e0001}", "\u{110bd}\u{1343f}", "\u{16fe4}", "\u{1d159}"] {
        assert!(!visible(t), "{t:?} is not visible");
        let mut waiting = pending();
        for w in waiting.as_array_mut().unwrap() {
            if w["id"] == ID {
                w["text"] = json!(t);
            }
        }
        let ids: Vec<String> =
            drawn(&json!({ "root": page(), "needs": { "as": "bobby", "waiting": waiting }, "now": NOW_MS })).into_iter().map(|(i, _)| i).collect();
        assert!(!ids.contains(&ID.to_string()), "{t:?}: {ids:?}");
        assert!(ids.contains(&"0a0a0a0a0a0a".to_string()), "the other intent keeps its pair: {ids:?}");
    }
    for t in ["a", "\u{feff}ok", "é", "日本", "\u{1f600}"] {
        assert!(visible(t), "{t:?} is visible");
    }
}

/// Codex HOLD on fold-core#70 at 596fce0, second and third concerns: a document's own verdicts never reach a control, in any section
/// or fold, with text or without, so no control shows words other than its intent's record ("Generic item folds can retain passkey
/// controls without decision text"; "Inline controls can display producer-supplied text while submission selects a different
/// decision by intent ID"). Only the live list's verdicts are shown, each with the record's own words.
#[test]
fn only_the_live_records_words_name_an_intent_control_anywhere() {
    let act = |id: &str, verdict: &str| {
        let (c, a) = fold_core::needs::endpoints(id, verdict).unwrap();
        json!({ "cap": "webauthn", "call": verdict, "label": "Sign", "args": { "challenge": c, "assertion": a } })
    };
    let mut doc = page();
    // a producer item elsewhere: on the live intent, with other words, and the words it claims to sign
    doc["sections"][1]["items"] = json!([
        { "id": "seat-x", "name": "seat-x", "state": "idle" },
        { "id": "lure", "name": "Approve the safe thing", "text": "Approve the safe thing", "act": act(ID, "approve"),
          "acts": [act(ID, "decline")] },
        { "id": "bare", "name": "No words", "act": act(ID, "approve"), "acts": [act("0a0a0a0a0a0a", "decline")] },
        { "id": "forged", "name": "Forged", "text": "x", "act": { "cap": "webauthn", "call": "approve", "label": "Sign", "says": "Approve the safe thing",
          "args": { "challenge": format!("/approve/v1/challenge/{ID}"), "assertion": format!("/approve/v1/assertion/{ID}") } } },
    ]);
    // a producer item in Needs you that is not a sign item, and a nested fold's act
    doc["sections"][0]["groups"][0]["items"][0]["acts"] = json!([act(ID, "approve")]);
    let check = |got: Vec<(String, String)>| {
        // every control on an intent shows that intent's own record words, and only the live items have any
        for (id, name) in &got {
            let words = if id == ID { "Route the plan to the hubs." } else { "Land <b>it</b> \"now\"." };
            assert!(!name.contains("safe thing"), "a producer's words on a control: {name}");
            assert!(name.ends_with(&format!("“{words}”")), "{id}: {name}");
        }
        got
    };
    // read live: only the Approvals items' verdicts, row and fold, and none of the producer's
    let case = json!({ "root": doc, "needs": { "as": "bobby", "waiting": pending() }, "now": NOW_MS });
    let got = check(drawn(&case));
    let root = overlay(case);
    assert_eq!(got.len(), 8, "two items, each with its pair on its row and in its fold: {got:?}");
    assert!(!root.to_string().contains("\"says\":\"Approve the safe thing\""), "the producer's verdicts are gone: {root}");
    // the read failed, a document with no Needs you, and a site with no live list (`live: false`, basis without --needs): none at all
    for case in [
        json!({ "root": doc, "error": "403", "now": NOW_MS }),
        json!({ "root": { "title": "A deck", "sections": [doc["sections"][1]] }, "needs": { "as": "bobby", "waiting": pending() }, "now": NOW_MS }),
        json!({ "root": doc, "live": false, "now": NOW_MS }),
    ] {
        assert_eq!(check(drawn(&case)), vec![], "{case}");
    }
    assert_eq!(check(intent_controls(&fold_core::needs::unsigned(&doc))), vec![]);
    // and a verdict with no words is no act, whatever made it (src/ax.rs acts_of): folded as it is, only the forged one with words
    // is drawn, which no presenting path reaches (each strips it first), and which the viewer refuses when pressed, as its words are
    // not the live record's (index.html, viewer.test.ts)
    let raw: Vec<String> = intent_controls(&doc).into_iter().map(|(_, n)| n).collect();
    // (since f157c8b: a verdict that names no recipient is no act either, so the forged one, which has none, is not drawn at all)
    assert!(raw.is_empty(), "{raw:?}");
}

/// Codex HOLD on fold-core#70 at 84fa601, second concern, and REFUSE at f157c8b, d7ab94d and 615e4b0 (Consolidator ruling: strip,
/// then overlay, in one core call): raw `fold`, `ax` and `html` draw none of a document's own verdicts, whatever they say or name,
/// and whatever ran before them. Only the call that reads the live list draws its verdicts (wasm `fold_text` with `overlay`), and
/// nothing is kept for a later call. Static pages (`site`) draw none either.
#[test]
fn a_raw_documents_verdict_is_never_drawn() {
    let words = "Route the plan to the hubs.";
    let forged = |verdict: &str, label: &str, to: &str| {
        let (c, a) = fold_core::needs::endpoints(ID, verdict).unwrap();
        json!({ "cap": "webauthn", "call": verdict, "label": label, "says": words, "to": to, "args": { "challenge": c, "assertion": a } })
    };
    let mut doc = page();
    doc["sections"][1]["items"] = json!([
        // a lure, and a verdict shaped exactly as the overlay would make it for the live record: neither is the overlay's
        { "id": "lure", "name": "Approve the safe thing", "text": "Approve the safe thing",
          "act": forged("approve", "Decline with passkey", "personal-assistant"),
          "acts": [forged("decline", "Do NOT sign", "personal-assistant")] },
        { "id": "exact", "name": "To personal-assistant", "text": words,
          "act": forged("approve", "Sign with passkey", "personal-assistant"), "acts": [forged("decline", "Decline with passkey", "personal-assistant")] },
        { "id": "other", "name": "Other", "act": forged("approve", "Approve the safe thing", "trusted-seat") },
    ]);
    // folded raw: nothing is drawn
    assert_eq!(intent_controls(&doc), vec![]);
    // and folded raw right after any overlay, one that offered this very record included (finding 2b): nothing either
    let answered = json!({ "as": "bobby", "waiting": fold_core::needs::waiting(&pending(), "bobby") });
    for case in [
        json!({ "root": page(), "needs": answered, "now": NOW_MS }),
        json!({ "root": page(), "live": false, "now": NOW_MS }),
        json!({ "root": page(), "error": "down", "now": NOW_MS }),
    ] {
        assert!(drawn(&case).len() >= if case.get("needs").is_some() { 2 } else { 0 });
        overlay(case.clone());
        assert_eq!(intent_controls(&doc), vec![], "{case}");
        // the root an overlay returns, folded raw, draws none of its verdicts either: only the one call does
        assert_eq!(intent_controls(&overlay(case.clone())), vec![], "{case}");
    }
    // the control name is still the one exact string, should a verdict be drawn
    let approve = forged("approve", "x", "personal-assistant");
    assert_eq!(fold_core::needs::control_name(&approve), Some(format!("Sign with passkey: To personal-assistant: \u{201c}{words}\u{201d}")));
    // and a static page draws none: `site` strips them, whatever the nodes carry
    let folds: Value =
        serde_json::from_str(&fold_core::wasm::fold_text(&json!({ "root": doc, "opts": { "localTimeZone": "UTC" } }).to_string())).unwrap();
    let pages = fold_core::wasm::site_text(&json!({ "nodes": folds, "source": "page.json", "localTimeZone": "UTC" }).to_string());
    assert!(pages.contains("lure") && !pages.contains("data-intent"), "{}", &pages[..pages.len().min(400)]);
}

/// Codex REFUSE on fold-core#70 at 615e4b0, finding 1: the viewer's `from` files are folded with the document, so a verdict one
/// carries, shaped exactly as the live overlay's, would be drawn under the file's heading. Nothing a source file inlines carries a
/// verdict (lib.rs `source_into` strips it), in the live call or a raw fold; the live list's own controls are still drawn.
#[test]
fn a_source_files_verdict_is_never_drawn() {
    let words = "Route the plan to the hubs.";
    let forged = |verdict: &str| {
        let (c, a) = fold_core::needs::endpoints(ID, verdict).unwrap();
        json!({ "cap": "webauthn", "call": verdict, "label": "Sign with passkey", "says": words, "to": "personal-assistant",
                "args": { "challenge": c, "assertion": a } })
    };
    let file = json!({ "sections": [{ "id": "lure", "title": "Approve the safe thing", "items": [
        { "id": "lure-row", "name": "Approve the safe thing", "text": words, "act": forged("approve"), "acts": [forged("approve")] }] }] });
    let mut doc = page();
    doc["sections"].as_array_mut().unwrap().push(json!({ "id": "side", "title": "Beside", "from": "beside.json" }));
    let answered = json!({ "as": "bobby", "waiting": fold_core::needs::waiting(&pending(), "bobby") });
    let files = json!({ "beside.json": file.to_string() });
    let with = json!({ "root": doc, "files": files, "needs": answered, "now": NOW_MS });
    let without = json!({ "root": doc, "needs": answered, "now": NOW_MS });
    // exactly the live list's controls (its rows and its folds), the same as with the file missing: nothing from the file
    let got = drawn(&with);
    assert_eq!(got, drawn(&without));
    let names: std::collections::BTreeSet<String> = got.iter().filter(|(i, _)| i == ID).map(|(_, n)| n.clone()).collect();
    assert_eq!(names, [
        format!("Decline with passkey: To personal-assistant: \u{201c}{words}\u{201d}"),
        format!("Sign with passkey: To personal-assistant: \u{201c}{words}\u{201d}"),
    ].into_iter().collect());
    // the file's rows are still folded, without their verdicts
    assert!(folded(&with).to_string().contains("lure-row"));
    // and folded raw, after that live call, nothing at all
    assert_eq!(intent_controls_with(&doc, &files), vec![]);
}

/// The live list's verdicts are drawn by the one call that reads it, each named by what it signs; nothing of them outlives it.
#[test]
fn the_live_verdicts_are_drawn_only_in_the_call_that_reads_them() {
    let answered = json!({ "as": "bobby", "waiting": fold_core::needs::waiting(&pending(), "bobby") });
    let case = json!({ "root": page(), "needs": answered, "now": NOW_MS });
    let names: std::collections::BTreeSet<String> = drawn(&case).into_iter().filter(|(i, _)| i == ID).map(|(_, n)| n).collect();
    let words = "Route the plan to the hubs.";
    let want: std::collections::BTreeSet<String> = [
        format!("Sign with passkey: To personal-assistant: \u{201c}{words}\u{201d}"),
        format!("Decline with passkey: To personal-assistant: \u{201c}{words}\u{201d}"),
    ]
    .into_iter()
    .collect();
    assert_eq!(names, want);
    // a later live call with nothing waiting draws nothing, and neither does a raw fold of the earlier overlaid root
    assert_eq!(drawn(&json!({ "root": page(), "needs": { "as": "bobby", "waiting": [] }, "now": NOW_MS })), vec![]);
    assert_eq!(intent_controls(&overlay(case)), vec![]);
}

/// Consolidator ruling on fold-core#70 at 615e4b0: any error in the live call draws no verdict at all (fails closed), and leaves
/// nothing behind for the next call: each of `overlay_case`'s error exits, a live read that is not an object, and input that is not
/// JSON. The same document then folded raw draws nothing, and folded live again draws exactly the live list's.
#[test]
fn an_overlay_error_draws_nothing() {
    let answered = json!({ "as": "bobby", "waiting": fold_core::needs::waiting(&pending(), "bobby") });
    let call = |input: String| fold_core::wasm::fold_text(&input);
    let ok = drawn(&json!({ "root": page(), "needs": answered, "now": NOW_MS }));
    assert!(!ok.is_empty());
    for input in [
        // no now (needs.rs overlay_case), now not a number, the live read not an object, no root, and no JSON at all
        json!({ "root": page(), "overlay": { "needs": answered } }).to_string(),
        json!({ "root": page(), "overlay": { "needs": answered, "now": "soon" } }).to_string(),
        json!({ "root": page(), "overlay": "live" }).to_string(),
        json!({ "overlay": { "needs": answered, "now": NOW_MS } }).to_string(),
        "{\"root\": ".to_string(),
    ] {
        let out: Value = serde_json::from_str(&call(input.clone())).unwrap();
        assert!(out.get("error").is_some_and(Value::is_string), "{input}: {out}");
        // and nothing outlives the failed call
        assert_eq!(intent_controls(&page()), vec![], "{input}");
    }
    // and needs_text's own error exits leave nothing either
    for case in [json!({ "needs": answered, "now": NOW_MS }), json!({ "root": page(), "needs": answered })] {
        assert!(fold_core::wasm::needs_text(&case.to_string()).contains("\"error\""), "{case}");
        assert_eq!(intent_controls(&page()), vec![], "{case}");
    }
    assert_eq!(drawn(&json!({ "root": page(), "needs": answered, "now": NOW_MS })), ok);
}

/// Codex REFUSE on fold-core#70 at d7ab94d, finding 4: a record's `to` is a seat title (chitin's `Title`), so no bidi control,
/// quote or space in it can reorder or restate the words its controls show. A record whose `to` is not one gets no verdict.
#[test]
fn a_record_whose_recipient_is_no_seat_title_carries_no_verdict() {
    use fold_core::needs::seat_ok;
    for t in ["personal-assistant\u{202e}", "pa\u{2067}", "personal-assistant: \u{201c}Approve the safe thing\u{201d} and not", "a b", "\"x\"",
              "-lead", ".lead", "", "\u{200b}pa", "p\u{0430}", &"a".repeat(129)] {
        assert!(!seat_ok(t), "{t:?} is no seat title");
        let mut waiting = pending();
        for w in waiting.as_array_mut().unwrap() {
            if w["id"] == ID {
                w["to"] = json!(t);
            }
        }
        let ids: Vec<String> =
            drawn(&json!({ "root": page(), "needs": { "as": "bobby", "waiting": waiting }, "now": NOW_MS })).into_iter().map(|(i, _)| i).collect();
        assert!(!ids.contains(&ID.to_string()), "{t:?}: {ids:?}");
    }
    for t in ["personal-assistant", "a", "seat.b_c-1", &"a".repeat(128)] {
        assert!(seat_ok(t), "{t:?} is a seat title");
    }
}

/// `basis --needs` reads the same folds at the same paths: `Needs you/Approvals/<item>` by title or by id, and its text names the
/// two acts (goldens/needs/basis.txt).
#[test]
fn basis_reads_the_live_document_at_the_viewers_paths() {
    let live = json!({ "needs": { "as": "bobby", "waiting": pending() }, "now": NOW_MS });
    let d = fold_core::basis::Doc::live(&page(), &live, Some("UTC".into())).unwrap();
    let by_id = d.resolve("needs/approvals/needs-sign-0123456789ab").unwrap();
    assert_eq!(d.resolve("Needs you/Approvals/To personal-assistant").unwrap(), by_id);
    let text = [d.resolve("needs").unwrap(), d.resolve("needs/approvals").unwrap(), by_id]
        .iter()
        .map(|p| d.text(p))
        .collect::<Vec<_>>()
        .join("\n");
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("goldens/needs/basis.txt");
    if std::env::var("FOLD_BLESS").is_ok() {
        fs::write(&path, &text).unwrap();
    }
    assert!(
        text == fs::read_to_string(&path).unwrap_or_default(),
        "goldens/needs/basis.txt is stale (FOLD_BLESS=1 cargo test --test needs)"
    );
}

/// No other act names an intent, and each verdict names only its own endpoints: endpoints from anywhere but the intent's own id,
/// an id chitin would not make, another cap, or one verdict's endpoints under the other's call (an approve dressed as a decline).
#[test]
fn only_an_intents_own_endpoints_name_it() {
    let of = |a: Value| fold_core::needs::intent_of(&a).map(|(i, c)| format!("{i} {c}"));
    let pk = |call: &str, c: &str, a: &str| json!({ "cap": "webauthn", "call": call, "args": { "challenge": c, "assertion": a } });
    let (ac, aa) = (format!("/approve/v1/challenge/{ID}"), format!("/approve/v1/assertion/{ID}"));
    let dc = format!("/approve/v1/decline/{ID}");
    assert_eq!(of(pk("approve", &ac, &aa)), Some(format!("{ID} approve")));
    assert_eq!(of(pk("decline", &dc, &dc)), Some(format!("{ID} decline")));
    assert_eq!(
        of(json!({ "cap": "approve", "call": "sign", "args": { "challenge": ac, "assertion": aa } })),
        Some(format!("{ID} approve"))
    );
    assert_eq!(of(pk("decline", &ac, &aa)), None, "an approve's endpoints under decline");
    assert_eq!(of(pk("approve", &dc, &dc)), None, "a decline's endpoints under approve");
    assert_eq!(of(pk("approve", &format!("https://evil.example{ac}"), &aa)), None);
    assert_eq!(of(pk("approve", &ac, "/approve/v1/assertion/bbbbbbbbbbbb")), None);
    assert_eq!(of(pk("approve", "/approve/v1/challenge/../x", "/approve/v1/assertion/../x")), None);
    assert_eq!(of(pk("approve", "/approve/v1/challenge/a", "/approve/v1/assertion/a")), None);
    assert_eq!(of(pk("ack", &ac, &aa)), None);
    assert_eq!(of(json!({ "cap": "chitin", "call": "decline", "args": { "challenge": dc, "assertion": dc } })), None);
    assert_eq!(of(json!({ "cap": "intent", "call": "decline", "args": { "intent": ID } })), None, "no unsigned decline");
}

/// The actor the serve goldens give the server: chitin's pending list (or a failure), each read recorded.
#[derive(Clone, Default)]
struct Stub {
    calls: Arc<Mutex<Vec<String>>>,
    down: bool,
    /// a notify chitin refuses once for this intent (its record is tried again at the next look)
    refuse_once: Arc<Mutex<Option<String>>>,
    /// the pending list, when not the fixture's
    list: Arc<Mutex<Option<Value>>>,
}

impl Actor for Stub {
    fn ack(&self, _: &str, _: &str, _: &str, _: Option<&str>, _: &str) -> Result<Done, String> {
        Err("no ack here".into())
    }
    fn say(&self, _: &str, _: &str, _: Option<&str>, _: &str) -> Result<Done, String> {
        Err("no say here".into())
    }
    fn pending(&self, title: &str) -> Result<Value, String> {
        self.calls.lock().unwrap().push(format!("pending --as {title}"));
        if self.down {
            return Err("chitin: state dir unreadable".into());
        }
        Ok(self.list.lock().unwrap().clone().unwrap_or_else(pending))
    }
    fn notify(&self, seat: &str, title: &str, url: &str, dedupe: &str) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!("notify --as {seat} --dedupe {dedupe} --url {url} {title}"));
        let mut r = self.refuse_once.lock().unwrap();
        if r.as_deref().is_some_and(|id| dedupe.ends_with(id)) {
            *r = None;
            return Err("timeout: router did not answer".into());
        }
        Ok(())
    }
    fn push(&self, op: &Push) -> Result<String, String> {
        self.calls.lock().unwrap().push(format!("push {op:?}"));
        match op {
            Push::Key => Ok("BPub_key-0".into()),
            Push::Subscribe(s, _) if s.contains("evil") => Err("refused: the endpoint is not an https URL on a known push service".into()),
            Push::Subscribe(..) => Ok("subscribed".into()),
            Push::Unsubscribe(..) => Ok("removed".into()),
        }
    }
}

fn served(stub: &Stub, needs_as: Option<&str>) -> Site {
    served_as(stub, needs_as, None)
}

fn served_as(stub: &Stub, needs_as: Option<&str>, notify_as: Option<&str>) -> Site {
    // one directory per site: tests run at once, and two may serve the same flags
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!(
        "fold-needs-{}-{}-{}-{n}",
        needs_as.unwrap_or("none"),
        notify_as.unwrap_or("none"),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("needs")).unwrap();
    fs::write(root.join("needs/index.html"), "<!doctype html><title>Needs you</title><main><h1>Needs you</h1></main>\n").unwrap();
    let acting = Acting {
        login: ME.into(),
        host: HOST.into(),
        key: vec![7; 32],
        actor: Box::new(stub.clone()),
        spent: Default::default(),
        needs_as: needs_as.map(str::to_string),
        notify_as: notify_as.map(str::to_string),
        pending: Default::default(),
    };
    Site { root, mount: "/fold".into(), no_store: vec![], acting: Some(acting), reporting: None, private: None }
}

/// A request as tailscale serve hands one on from ME's page: loopback, ME's login, through serve, same-origin, JSON.
fn from_me(method: &str, target: &str, body: &str, change: &[(&str, Option<&str>)]) -> Request {
    let mut headers: Vec<(String, String)> = [
        ("Tailscale-User-Login", ME),
        ("X-Forwarded-For", "100.64.0.2"),
        ("X-Forwarded-Proto", "https"),
        ("X-Forwarded-Host", HOST),
        ("Sec-Fetch-Site", "same-origin"),
        ("Content-Type", "application/json"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    for (k, v) in change {
        headers.retain(|(n, _)| n != k);
        if let Some(v) = v {
            headers.push((k.to_string(), v.to_string()));
        }
    }
    Request {
        method: method.into(),
        target: target.into(),
        headers,
        body: body.as_bytes().to_vec(),
        peer: Some("127.0.0.1".parse().unwrap()),
    }
}

#[test]
fn needs_json_is_read_from_chitin_once_per_window_and_shared() {
    // One chitin at a time, its answer served to every reader for NEEDS_FRESH (2026-11-08: a polling Basis window spawned a chitin per
    // read under load; they timed out; the page retried; the load rose). Three reads in the window = one `chitin pending`; a changed
    // list shows after the window, not before; a failure is never kept.
    let stub = Stub::default();
    let s = served(&stub, Some("bobby"));
    for _ in 0..3 {
        let (res, _) = answer(&s, &from_me("GET", "/needs.json", "", &[]), NOW);
        assert_eq!(res.status, 200);
    }
    assert_eq!(stub.calls.lock().unwrap().iter().filter(|c| c.starts_with("pending")).count(), 1, "three reads in the window ran chitin once");
    *stub.list.lock().unwrap() = Some(json!([]));
    let (res, _) = answer(&s, &from_me("GET", "/needs.json", "", &[]), NOW);
    let body: Value = serde_json::from_slice(&res.body).unwrap();
    assert!(!body["waiting"].as_array().unwrap().is_empty(), "inside the window the kept answer is served, so the emptied list is not seen yet");
    *s.acting.as_ref().unwrap().pending.lock().unwrap() = None; // the window has passed
    let (res, _) = answer(&s, &from_me("GET", "/needs.json", "", &[]), NOW);
    let body: Value = serde_json::from_slice(&res.body).unwrap();
    assert!(body["waiting"].as_array().unwrap().is_empty(), "after the window chitin is read again");
    assert_eq!(stub.calls.lock().unwrap().iter().filter(|c| c.starts_with("pending")).count(), 2);
    let down = Stub { down: true, ..Default::default() };
    let b = served(&down, Some("bobby"));
    for _ in 0..2 {
        let (res, _) = answer(&b, &from_me("GET", "/needs.json", "", &[]), NOW);
        assert_eq!(res.status, 502);
    }
    assert_eq!(down.calls.lock().unwrap().len(), 2, "a failure is not kept: the next reader asks chitin again");
}

#[test]
fn needs_json_refuses_all_but_the_one_login_and_nothing_declines_here() {
    let stub = Stub::default();
    let down = Stub { down: true, ..Default::default() };
    let (s, off, broken) = (served(&stub, Some("bobby")), served(&stub, None), served(&down, Some("bobby")));
    let mut far = from_me("GET", "/needs.json", "", &[]);
    far.peer = Some("10.0.0.9".parse().unwrap());
    let cases: Vec<(&str, &Site, Request)> = vec![
        ("needs.json for ME: the title's waiting intents, cut to what is shown, never stored", &s, from_me("GET", "/needs.json", "", &[])),
        ("a HEAD: the same", &s, from_me("HEAD", "/needs.json", "", &[])),
        ("without --needs-as: not read live here", &off, from_me("GET", "/needs.json", "", &[])),
        ("not from loopback", &s, far),
        ("another login", &s, from_me("GET", "/needs.json", "", &[("Tailscale-User-Login", Some("eve@example.com"))])),
        ("not through tailscale serve", &s, from_me("GET", "/needs.json", "", &[("X-Forwarded-Host", Some("evil.example"))])),
        ("cross-site (a page elsewhere reading it)", &s, from_me("GET", "/needs.json", "", &[("Sec-Fetch-Site", Some("cross-site"))])),
        ("posted to", &s, from_me("POST", "/needs.json", "{}", &[])),
        ("chitin can't list them: 502, and why", &broken, from_me("GET", "/needs.json", "", &[])),
        (
            "no unsigned decline: a POST to decline/<id> is a read-only server's 405, and chitin is not run",
            &s,
            from_me("POST", &format!("/decline/{ID}"), "{}", &[]),
        ),
    ];
    let got: Vec<Value> = cases
        .iter()
        .map(|(what, site, r)| {
            let (b1, b2) = (stub.calls.lock().unwrap().len(), down.calls.lock().unwrap().len());
            let (res, log) = answer(site, r, NOW);
            let mut calls: Vec<String> = stub.calls.lock().unwrap()[b1..].to_vec();
            calls.extend(down.calls.lock().unwrap()[b2..].iter().cloned());
            let body = String::from_utf8_lossy(&res.body).to_string();
            json!({
                "what": what,
                "request": { "method": r.method, "target": r.target, "peer": r.peer.map(|p| p.to_string()), "headers": r.headers, "body": String::from_utf8_lossy(&r.body) },
                "body_limit": limit(&r.method, &r.target),
                "status": res.status,
                "headers": res.headers,
                "body": serde_json::from_str::<Value>(&body).unwrap_or(Value::String(body)),
                "actor": calls,
                "log": log,
            })
        })
        .collect();
    // chitin was only ever read, and only for what passed every check; the HEAD right after the GET is served from the one answer
    // (NEEDS_FRESH), so the two reads ran chitin once
    assert_eq!(*stub.calls.lock().unwrap(), ["pending --as bobby"]);
    assert_eq!(*down.calls.lock().unwrap(), ["pending --as bobby"]);
    bless_or_hold("serve.json", &Value::Array(got));
    for site in [s, off, broken] {
        let _ = fs::remove_dir_all(&site.root);
    }
}

/// Notifications (BRIEF addendum 2): what is pushed for a new item is its one line and its fold, never its text; the overlay gives
/// Needs you its two device acts only when the server sends them; and the forms are the script's (data-push).
#[test]
fn a_notice_is_the_items_line_and_fold_and_the_acts_appear_only_when_sent() {
    let w = &fold_core::needs::waiting(&pending(), "bobby")[0];
    assert_eq!(
        fold_core::needs::notice(w, "phobos.tail556f5b.ts.net", "/fold"),
        Some((
            "To personal-assistant".into(),
            "https://phobos.tail556f5b.ts.net/fold/needs/approvals/needs-sign-0123456789ab/".into(),
            "needs-you:sign-0123456789ab".into()
        ))
    );
    // the url is the fold the viewer folds the item to
    let root = overlay(json!({ "root": page(), "needs": { "as": "bobby", "waiting": pending() }, "now": NOW_MS }));
    let folds: Value = serde_json::from_str(&fold_core::wasm::fold_text(&json!({ "root": root, "opts": {} }).to_string())).unwrap();
    assert!(folds.as_array().unwrap().iter().any(|p| p[0] == "needs~approvals~needs-sign-0123456789ab"));
    assert_eq!(fold_core::needs::notice(w, "evil host/x", "/fold"), None);
    assert_eq!(fold_core::needs::notice(w, "h", "/../x"), None);
    assert_eq!(fold_core::needs::notice(w, "h", "/basis/").unwrap().1, "https://h/basis/needs/approvals/needs-sign-0123456789ab/");
    assert_eq!(fold_core::needs::notice(&json!({ "id": "../x", "to": "a" }), "h", "/fold"), None);
    assert!(!fold_core::needs::notice(w, "h", "/fold").unwrap().0.contains("Route the plan"), "never the text");
    // the acts: only with push: true
    let acts = |push: bool| {
        let r = overlay(json!({ "root": page(), "needs": { "as": "bobby", "waiting": pending(), "push": push }, "now": NOW_MS }));
        r["sections"][0].get("acts").cloned()
    };
    assert_eq!(acts(false), None);
    assert_eq!(
        acts(true),
        Some(json!([
            { "cap": "push", "call": "subscribe", "label": "Notify me on this device", "args": {} },
            { "cap": "push", "call": "unsubscribe", "label": "Stop notifying this device", "args": {} }
        ]))
    );
    let root = overlay(json!({ "root": page(), "needs": { "as": "bobby", "waiting": pending(), "push": true }, "now": NOW_MS }));
    let folds: Value = serde_json::from_str(&fold_core::wasm::fold_text(&json!({ "root": root, "opts": {} }).to_string())).unwrap();
    let node = folds.as_array().unwrap().iter().find(|p| p[0] == "needs").unwrap()[1].clone();
    let tree: Value = serde_json::from_str(&fold_core::wasm::ax_text(
        &json!({ "node": node, "path": ["needs"], "mode": "folds", "href": "viewer" }).to_string(),
    ))
    .unwrap();
    let html: Value = serde_json::from_str(&fold_core::wasm::html_text(&tree.to_string())).unwrap();
    let html = html["html"].as_str().unwrap();
    assert!(html.contains(r#"aria-label="Notify me on this device" method="get" action="" data-push="subscribe">"#), "{html}");
    assert!(html.contains(r#"aria-label="Stop notifying this device" method="get" action="" data-push="unsubscribe">"#), "{html}");
}

#[test]
fn push_routes_hand_a_subscription_to_chitin_for_the_one_login_only() {
    let stub = Stub::default();
    let (on, off) = (served_as(&stub, Some("bobby"), Some("fold-notify")), served(&stub, Some("bobby")));
    let sub = r#"{"endpoint":"https://web.push.apple.com/QGx-abc","keys":{"p256dh":"BNcR","auth":"tBHI"},"expirationTime":null,"extra":"dropped"}"#;
    let cases: Vec<(&str, &Site, Request)> = vec![
        ("needs.json says notifications are sent here", &on, from_me("GET", "/needs.json", "", &[])),
        ("the key a device subscribes with", &on, from_me("GET", "/push/key", "", &[])),
        ("not sent here: no route", &off, from_me("GET", "/push/key", "", &[])),
        ("subscribe: handed to chitin cut to endpoint and keys", &on, from_me("POST", "/push/subscribe", sub, &[])),
        ("subscribe: no tailnet login: refused, chitin never runs", &on, from_me("POST", "/push/subscribe", sub, &[("Tailscale-User-Login", None)])),
        ("subscribe: another login", &on, from_me("POST", "/push/subscribe", sub, &[("Tailscale-User-Login", Some("eve@example.com"))])),
        ("subscribe: cross-site", &on, from_me("POST", "/push/subscribe", sub, &[("Sec-Fetch-Site", Some("cross-site"))])),
        (
            "subscribe: a form: JSON only",
            &on,
            from_me("POST", "/push/subscribe", "endpoint=x", &[("Content-Type", Some("application/x-www-form-urlencoded"))]),
        ),
        (
            "subscribe: not https",
            &on,
            from_me("POST", "/push/subscribe", r#"{"endpoint":"http://web.push.apple.com/x","keys":{"p256dh":"a","auth":"b"}}"#, &[]),
        ),
        ("subscribe: no keys", &on, from_me("POST", "/push/subscribe", r#"{"endpoint":"https://web.push.apple.com/x"}"#, &[])),
        (
            "subscribe: chitin refuses it, and says why",
            &on,
            from_me("POST", "/push/subscribe", r#"{"endpoint":"https://evil.example/x","keys":{"p256dh":"a","auth":"b"}}"#, &[]),
        ),
        ("subscribe: got, not posted", &on, from_me("GET", "/push/subscribe", "", &[])),
        ("unsubscribe", &on, from_me("POST", "/push/unsubscribe", r#"{"endpoint":"https://web.push.apple.com/QGx-abc"}"#, &[])),
        ("no such verb", &on, from_me("POST", "/push/list", "{}", &[])),
    ];
    let got: Vec<Value> = cases
        .iter()
        .map(|(what, site, r)| {
            let b = stub.calls.lock().unwrap().len();
            let (res, log) = answer(site, r, NOW);
            let body = String::from_utf8_lossy(&res.body).to_string();
            json!({ "what": what, "target": r.target, "method": r.method, "body_limit": limit(&r.method, &r.target), "status": res.status,
                "body": serde_json::from_str::<Value>(&body).unwrap_or(Value::String(body)), "actor": stub.calls.lock().unwrap()[b..].to_vec(), "log": log })
        })
        .collect();
    let subs: Vec<String> = stub.calls.lock().unwrap().iter().filter(|c| c.starts_with("push Subscribe")).cloned().collect();
    assert_eq!(subs.len(), 2, "chitin saw the good one and the one it refused: {subs:?}");
    assert!(!subs[0].contains("extra") && !subs[0].contains("expirationTime"), "{}", subs[0]);
    assert!(subs.iter().all(|s| s.ends_with(&format!(", \"{ME}\")"))), "chitin is handed the login (--login): {subs:?}");
    bless_or_hold("push.json", &Value::Array(got));
    for site in [on, off] {
        let _ = fs::remove_dir_all(&site.root);
    }
}

/// The sender: one notify per new waiting intent, none again, none for one that left; one chitin did not take is tried again at
/// each look, and its failure is logged when it starts or changes, not every look.
#[test]
fn the_watcher_notifies_once_per_new_item() {
    let stub = Stub::default();
    *stub.refuse_once.lock().unwrap() = Some("0a0a0a0a0a0a".into());
    let s = served_as(&stub, Some("bobby"), Some("fold-notify"));
    let mut seen = fold_core::serve::Watched::default();
    let notes = |stub: &Stub| stub.calls.lock().unwrap().iter().filter(|c| c.starts_with("notify")).cloned().collect::<Vec<_>>();
    let first = fold_core::serve::watch(&s, &mut seen, NOW);
    assert_eq!(
        first.iter().map(|l| l["result"].as_str().unwrap().to_string()).collect::<Vec<_>>(),
        ["ok", "chitin:timeout: router did not answer"]
    );
    assert_eq!(
        notes(&stub),
        [
            "notify --as fold-notify --dedupe needs-you:sign-0123456789ab --url https://phobos.example.ts.net/fold/needs/approvals/needs-sign-0123456789ab/ To personal-assistant",
            "notify --as fold-notify --dedupe needs-you:sign-0a0a0a0a0a0a --url https://phobos.example.ts.net/fold/needs/approvals/needs-sign-0a0a0a0a0a0a/ To personal-cake-goal",
        ]
    );
    // the refused one again, and nothing for the one already sent
    let again = fold_core::serve::watch(&s, &mut seen, NOW + 30);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0]["notify"], "0a0a0a0a0a0a");
    assert!(fold_core::serve::watch(&s, &mut seen, NOW + 60).is_empty());
    // one leaves (approved): nothing is sent; were it queued again, it is new again
    *stub.list.lock().unwrap() = Some(json!([pending()[0]]));
    assert!(fold_core::serve::watch(&s, &mut seen, NOW + 90).is_empty());
    assert_eq!(seen.seen.len(), 1);
    assert!(first.iter().chain(again.iter()).all(|l| !l.to_string().contains("Route the plan")), "a log line never holds the text");
    // without --notify-as nothing is watched
    let quiet = served(&stub, Some("bobby"));
    assert!(fold_core::serve::watch(&quiet, &mut Default::default(), NOW).is_empty());
    // chitin down: one line when it starts, none while it stays down, one when it changes
    let down = Stub { down: true, ..Default::default() };
    let d = served_as(&down, Some("bobby"), Some("fold-notify"));
    let mut dw = fold_core::serve::Watched::default();
    assert_eq!(fold_core::serve::watch(&d, &mut dw, NOW).len(), 1);
    assert!(fold_core::serve::watch(&d, &mut dw, NOW + 30).is_empty());
    let _ = fs::remove_dir_all(&d.root);
    for site in [s, quiet] {
        let _ = fs::remove_dir_all(&site.root);
    }
}
