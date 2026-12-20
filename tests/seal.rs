//! The seal (Consolidator ruling on fold-core#70 at 4019b92): a verdict on an intent is drawn only when it carries this instance's
//! seal, which only the live call (needs.rs `fold_live`: wasm `fold_text` with `overlay`) puts on. Hand-built fold nodes and
//! accessibility trees, with a seal missing, forged or copied from another verdict, draw nothing through any public entry: wasm
//! `ax_text`, `html_text`, `walk_text`, the C ABI (src/native.rs, called here as a host calls it), and `html::html`, `page::page`,
//! `page::acts`, `ax::acts_of` (`ax::ax_of` is wasm `ax_text`'s whole body, and is also called directly in src/needs.rs's tests).
//! The live call's own two controls are drawn, with their exact names, and no seal reaches HTML or spoken text.

use fold_core::ax::{acts_of, spoken};
use serde_json::{json, Value};

const NOW_MS: i64 = 1_793_361_600_000;
const ID: &str = "0123456789ab";
const WORDS: &str = "Route the plan to the hubs.";
const SIGN: &str = "Sign with passkey: To personal-assistant: \u{201c}Route the plan to the hubs.\u{201d}";
const DECLINE: &str = "Decline with passkey: To personal-assistant: \u{201c}Route the plan to the hubs.\u{201d}";
const AT: [&str; 3] = ["needs", "approvals", "needs-sign-0123456789ab"];

fn page() -> Value {
    json!({ "title": "Everything", "meta": { "timeZone": "UTC" }, "sections": [
        { "id": "needs", "title": "Needs you", "groups": [{ "title": "", "items": [{ "id": "needs/ask-0", "action": "Answer cake's question." }] }] }
    ] })
}

fn live() -> Value {
    json!({ "needs": { "as": "bobby", "waiting": [
        { "id": ID, "as": "bobby", "to": "personal-assistant", "text": WORDS, "declined": false, "expired": false, "queued_by": "seat-q" }
    ] }, "now": NOW_MS })
}

/// The live call's folds (wasm `fold_text` with `overlay`), as `[[id, node], ...]`.
fn folds() -> Vec<(String, Value)> {
    let out = fold_core::wasm::fold_text(&json!({ "root": page(), "overlay": live(), "opts": { "localTimeZone": "UTC" } }).to_string());
    serde_json::from_str(&out).unwrap()
}

fn node(folds: &[(String, Value)], id: &str) -> Value {
    folds.iter().find(|(i, _)| i == id).unwrap().1.clone()
}

/// A verdict shaped exactly as needs.rs `item` makes it for the live record, with `seal` as given (none: no seal at all).
fn verdict(verdict: &str, seal: Option<&str>) -> Value {
    let (c, a) = fold_core::needs::endpoints(ID, verdict).unwrap();
    let mut v = json!({ "cap": "webauthn", "call": verdict, "label": "Sign with passkey", "says": WORDS, "to": "personal-assistant",
                        "args": { "challenge": c, "assertion": a } });
    if let Some(s) = seal {
        v["seal"] = s.into();
    }
    v
}

/// A fold node, as fold makes the live item's, and a list fold with a row carrying the pair, both with verdicts sealed as `seal`.
fn hand_built(seal: Option<&str>) -> Vec<(String, Value)> {
    let item = json!({ "title": "To personal-assistant", "trail": ["Everything", "Needs you", "Approvals"], "text": WORDS, "kids": [],
                       "act": verdict("approve", seal), "acts": [verdict("decline", seal)] });
    let list = json!({ "title": "Approvals", "trail": ["Everything", "Needs you"],
                       "kids": [{ "id": "needs-sign-0123456789ab", "title": "To personal-assistant",
                                  "acts": [verdict("approve", seal), verdict("decline", seal)] }] });
    vec![("needs~approvals~needs-sign-0123456789ab".into(), item), ("needs~approvals".into(), list)]
}

fn path_of(id: &str) -> Vec<String> {
    id.split('~').filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn ax(node: &Value, path: &[String]) -> Value {
    serde_json::from_str(&fold_core::wasm::ax_text(
        &json!({ "node": node, "path": path, "mode": "folds", "href": "viewer", "localTimeZone": "UTC" }).to_string(),
    ))
    .unwrap()
}

/// Every intent form in a tree: `(name, call)`.
fn forms(t: &Value) -> Vec<(String, String)> {
    let mut out = vec![];
    if t["role"] == "form" && t["intent"].is_string() {
        out.push((t["name"].as_str().unwrap_or("").to_string(), t["call"].as_str().unwrap_or("").to_string()));
    }
    for c in t["children"].as_array().into_iter().flatten() {
        out.extend(forms(c));
    }
    out
}

/// A C host's call into the native library (src/native.rs): its input written to `fold_core_alloc`'s buffer, the result read back
/// and freed.
fn c_abi(f: unsafe extern "C" fn(*mut u8, usize) -> fold_core::native::FoldCoreBuf, input: &Value) -> String {
    let bytes = input.to_string().into_bytes();
    unsafe {
        let p = fold_core::native::fold_core_alloc(bytes.len());
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let b = f(p, bytes.len());
        let out = std::str::from_utf8(std::slice::from_raw_parts(b.ptr, b.len)).unwrap().to_string();
        fold_core::native::fold_core_free(b.ptr, b.len);
        out
    }
}

/// Hand-built nodes whose verdicts carry no seal, a forged one, or the live call's own seal for another verdict, draw nothing
/// through any entry that takes nodes: each reads exactly as the same nodes with no verdict at all (needs.rs `unsigned`).
#[test]
fn a_verdict_with_a_missing_or_forged_seal_draws_nothing_through_any_node_entry() {
    // a real seal of this process, from the live call: the approve's, copied onto both verdicts (so wrong for the decline), and a
    // forgery of the right shape
    let live = folds();
    let real = node(&live, "needs~approvals~needs-sign-0123456789ab")["act"]["seal"].as_str().unwrap().to_string();
    let forged = "0".repeat(64);
    for seal in [None, Some(forged.as_str()), Some("not hex"), Some("")] {
        let nodes = hand_built(seal);
        let bare: Vec<(String, Value)> = nodes.iter().map(|(i, n)| (i.clone(), fold_core::needs::unsigned(n))).collect();
        for ((id, n), (_, b)) in nodes.iter().zip(&bare) {
            let path = path_of(id);
            // wasm ax_text (ax::ax_of): no intent form, and the same tree as with no verdicts
            let t = ax(n, &path);
            assert_eq!(forms(&t), vec![], "{seal:?} {id}: {t}");
            assert_eq!(t, ax(b, &path), "{seal:?} {id}");
            // the C ABI's ax (the same entry, as a C host calls it)
            let input = json!({ "node": n, "path": path, "mode": "folds", "href": "viewer", "localTimeZone": "UTC" });
            assert_eq!(c_abi(fold_core::native::fold_core_ax_json, &input), t.to_string(), "{seal:?} {id}");
            // ax::acts_of: no verdict among the fold's acts
            assert!(acts_of(n).iter().all(|(_, a)| fold_core::needs::intent_of(a).is_none()), "{seal:?} {id}");
            // html::html, wasm html_text and page::page of its tree: no intent form
            let h = fold_core::html::html(&t).unwrap();
            assert!(!h.contains("data-intent"), "{h}");
            assert!(!fold_core::wasm::html_text(&t.to_string()).contains("data-intent"));
            assert!(!fold_core::page::page(&t, "/fold/").unwrap().contains("data-intent"));
        }
        // page::acts: the act map lists none of them
        assert_eq!(fold_core::page::acts(&nodes), fold_core::page::acts(&bare), "{seal:?}");
        // basis::Doc::from_nodes, then Doc::ax and Doc::text: the same trees and text as with no verdicts, no act line for a verdict
        // (Codex REFUSE on fold-core#70 at fd4bbe5, finding 1)
        let (d, db) = (fold_core::basis::Doc::from_nodes(&nodes, Some("UTC".into())), fold_core::basis::Doc::from_nodes(&bare, Some("UTC".into())));
        for (id, _) in &nodes {
            let path = path_of(id);
            let (t, x) = (d.ax(&path), d.text(&path));
            assert_eq!(forms(&t), vec![], "{seal:?} {id}: {t}");
            assert_eq!(t, db.ax(&path), "{seal:?} {id}");
            assert_eq!(x, db.text(&path), "{seal:?} {id}");
            assert!(!x.contains("passkey"), "{seal:?} {id}: {x}");
        }
        // wasm walk_text and the C ABI's walk: the same walk as with no verdicts
        let walk = |nodes: &[(String, Value)]| json!({ "nodes": nodes, "opts": { "budgets": [{ "id": "view.words", "value": 1 }], "localTimeZone": "UTC" } });
        let w = fold_core::wasm::walk_text(&walk(&nodes).to_string());
        assert!(!w.contains("\"error\""), "{w}");
        assert_eq!(w, fold_core::wasm::walk_text(&walk(&bare).to_string()), "{seal:?}");
        assert_eq!(c_abi(fold_core::native::fold_core_walk_json, &walk(&nodes)), w, "{seal:?}");
        assert!(!w.contains("passkey"), "{w}");
    }
    // (the walk counts a drawn control's words: the live folds, whose verdicts are sealed, walk otherwise than without them)
    let walk = |nodes: &[(String, Value)]| json!({ "nodes": nodes, "opts": { "budgets": [{ "id": "view.words", "value": 1 }], "localTimeZone": "UTC" } });
    let bare: Vec<(String, Value)> = live.iter().map(|(i, n)| (i.clone(), fold_core::needs::unsigned(n))).collect();
    assert_ne!(fold_core::wasm::walk_text(&walk(&live).to_string()), fold_core::wasm::walk_text(&walk(&bare).to_string()));
    // and Doc::from_nodes of the live folds, whose verdicts this process sealed, does draw them
    let dl = fold_core::basis::Doc::from_nodes(&live, Some("UTC".into()));
    let item = path_of("needs~approvals~needs-sign-0123456789ab");
    assert_eq!(forms(&dl.ax(&item)).len(), 2);
    assert!(dl.text(&item).contains("passkey"), "{}", dl.text(&item));
    // the copied seal: right for the approve, so only the approve is drawn; the decline, carrying the approve's seal, is not
    let copied = hand_built(Some(&real));
    let t = ax(&copied[0].1, &path_of(&copied[0].0));
    assert_eq!(forms(&t), vec![(SIGN.to_string(), "approve".to_string())], "{t}");
}

/// A seal is over its verdict's intent, verdict, recipient and words: copied onto a verdict that differs in any of them it does
/// not verify, and that verdict is not drawn.
#[test]
fn a_seal_copied_onto_another_verdict_does_not_verify() {
    use fold_core::needs::{seal_ok, signs};
    let live = folds();
    let approve = node(&live, "needs~approvals~needs-sign-0123456789ab")["act"].clone();
    assert!(seal_ok(&approve) && signs(&approve), "{approve}");
    let seal = approve["seal"].as_str().unwrap().to_string();
    let other = |f: &dyn Fn(&mut Value)| {
        let mut a = approve.clone();
        f(&mut a);
        a
    };
    let (c, a) = fold_core::needs::endpoints("0a0a0a0a0a0a", "approve").unwrap();
    let (dc, da) = fold_core::needs::endpoints(ID, "decline").unwrap();
    for moved in [
        // another verdict on the same intent
        other(&|v| {
            v["call"] = "decline".into();
            v["args"] = json!({ "challenge": dc, "assertion": da });
        }),
        // the same verdict on another intent
        other(&|v| v["args"] = json!({ "challenge": c, "assertion": a })),
        // to another seat
        other(&|v| v["to"] = "trusted-seat".into()),
        // on other words
        other(&|v| v["says"] = "Approve the safe thing".into()),
        // one hex digit changed
        other(&|v| v["seal"] = format!("{}{}", if seal.starts_with('0') { '1' } else { '0' }, &seal[1..]).into()),
    ] {
        assert!(!seal_ok(&moved) && !signs(&moved), "{moved}");
        let n = json!({ "title": "x", "trail": ["Everything"], "kids": [], "act": moved });
        assert_eq!(forms(&ax(&n, &["x".to_string()])), vec![], "{n}");
    }
    // and a decline sealed by the live call is its own: its seal is not the approve's
    let decline = node(&live, "needs~approvals~needs-sign-0123456789ab")["acts"][0].clone();
    assert!(seal_ok(&decline));
    assert_ne!(decline["seal"], approve["seal"]);
}

/// An accessibility tree handed to html with an intent form whose seal is missing, forged or another's, or whose name or button
/// was changed under a real seal, draws no such form: html_text, html::html and page::page leave it out (and html refuses a tree
/// that is only such a form).
#[test]
fn html_draws_no_intent_form_it_cannot_verify() {
    let live = folds();
    let t = ax(&node(&live, &AT.join("~")), &AT.map(String::from));
    assert_eq!(forms(&t).len(), 2);
    let real = fold_core::html::html(&t).unwrap();
    assert_eq!(real.matches("data-intent").count(), 2, "{real}");
    // each change, applied to every intent form in the tree
    fn each(t: &Value, f: &dyn Fn(&mut serde_json::Map<String, Value>)) -> Value {
        match t {
            Value::Array(a) => Value::Array(a.iter().map(|x| each(x, f)).collect()),
            Value::Object(m) => {
                let mut m: serde_json::Map<String, Value> = m.iter().map(|(k, x)| (k.clone(), each(x, f))).collect();
                if m.get("role") == Some(&json!("form")) && m.contains_key("intent") {
                    f(&mut m);
                }
                Value::Object(m)
            }
            v => v.clone(),
        }
    }
    let approve_seal = |t: &Value| -> Value {
        fn find(t: &Value) -> Option<Value> {
            if t["role"] == "form" && t["call"] == "approve" {
                return Some(t["seal"].clone());
            }
            t["children"].as_array().into_iter().flatten().find_map(find)
        }
        find(t).unwrap()
    };
    let seal = approve_seal(&t);
    let changed = [
        each(&t, &|m| {
            m.remove("seal");
        }),
        each(&t, &|m| {
            m.insert("seal".into(), "0".repeat(64).into());
        }),
        each(&t, &|m| {
            m.remove("to");
        }),
        // the approve's seal on both: the decline's form is not drawn, the approve's is
        each(&t, &|m| {
            m.insert("seal".into(), seal.clone());
        }),
        // a real seal, the form's words changed (the name with them, so the name still matches): not the sealed words
        each(&t, &|m| {
            m.insert("says".into(), "Approve the safe thing".into());
            m.insert("name".into(), "Sign with passkey: To personal-assistant: \u{201c}Approve the safe thing\u{201d}".into());
        }),
        // a real seal, a lure for a name
        each(&t, &|m| {
            m.insert("name".into(), "Approve the safe thing".into());
        }),
        // a real seal, a lure on its button
        each(&t, &|m| {
            m.insert("children".into(), json!([{ "role": "button", "name": "Approve the safe thing", "cls": "act" }]));
        }),
    ];
    for (i, c) in changed.iter().enumerate() {
        let want = if i == 3 { 1 } else { 0 };
        for h in [
            fold_core::html::html(c).unwrap(),
            serde_json::from_str::<Value>(&fold_core::wasm::html_text(&c.to_string())).unwrap()["html"].as_str().unwrap().to_string(),
            fold_core::page::page(c, "/fold/").unwrap(),
        ] {
            assert_eq!(h.matches("data-intent").count(), want, "{i}: {h}");
            assert!(!h.contains("Approve the safe thing"), "{i}: {h}");
        }
    }
    // a tree that is only such a form is refused
    let lone = json!({ "role": "form", "name": SIGN, "method": "get", "action": "", "intent": ID, "call": "approve", "says": WORDS,
                       "to": "personal-assistant", "children": [{ "role": "button", "name": SIGN }] });
    assert!(fold_core::html::html(&lone).is_err());
    assert!(fold_core::wasm::html_text(&lone.to_string()).contains("\"error\""));
    let mut sealed = lone.clone();
    sealed["seal"] = seal;
    assert!(fold_core::html::html(&sealed).unwrap().contains(&format!("data-intent=\"{ID}\" data-call=\"approve\"")));
}

/// The live call (wasm `fold_text` with `overlay`) still draws its item's two controls, with their exact names, through ax_text and
/// html_text, on the item's fold and on its Approvals row; and no seal is in the HTML, a page or the spoken text.
#[test]
fn the_live_call_draws_its_two_controls_and_no_seal_reaches_html_or_speech() {
    let lf = folds();
    for (id, at) in [(AT.join("~"), AT.map(String::from).to_vec()), ("needs~approvals".to_string(), path_of("needs~approvals"))] {
        let t = ax(&node(&lf, &id), &at);
        assert_eq!(forms(&t), vec![(SIGN.to_string(), "approve".to_string()), (DECLINE.to_string(), "decline".to_string())], "{id}");
        let seals: Vec<String> = {
            fn find(t: &Value, out: &mut Vec<String>) {
                if let Some(s) = t["seal"].as_str() {
                    out.push(s.to_string());
                }
                t["children"].as_array().into_iter().flatten().for_each(|c| find(c, out));
            }
            let mut out = vec![];
            find(&t, &mut out);
            out
        };
        assert_eq!(seals.len(), 2, "{id}");
        let html: Value = serde_json::from_str(&fold_core::wasm::html_text(&t.to_string())).unwrap();
        let html = html["html"].as_str().unwrap();
        for (name, call) in [(SIGN, "approve"), (DECLINE, "decline")] {
            assert!(html.contains(&format!("aria-label=\"{name}\" method=\"get\" action=\"\" data-intent=\"{ID}\" data-call=\"{call}\" data-says=\"{WORDS}\">")), "{html}");
        }
        let pg = fold_core::page::page(&t, "/fold/").unwrap();
        let speech = spoken(&t).join("\n");
        for s in &seals {
            assert!(!html.contains(s.as_str()) && !pg.contains(s.as_str()) && !speech.contains(s.as_str()), "{id}: the seal is out");
        }
        assert!(!html.contains("seal") && !pg.contains("seal"), "{html}");
        assert!(!html.contains("=\"personal-assistant\"") && !pg.contains("=\"personal-assistant\""), "{html}");
    }
    // the live folds' acts verify, so the act map lists them
    let map = fold_core::page::acts(&lf);
    assert!(map.to_string().contains(&format!("/approve/v1/challenge/{ID}")), "{map}");
    // and the overlay as read (wasm needs_text, goldens/needs/overlay.json) carries no seal: it is the same on every run
    let read = fold_core::wasm::needs_text(&json!({ "root": page(), "needs": live()["needs"], "now": NOW_MS }).to_string());
    assert!(!read.contains("seal") && read.contains(WORDS), "{read}");
}
