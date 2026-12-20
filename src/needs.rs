//! Needs you, live (BRIEF-stint-2026-11-02-approve-into-fold; RECOMMEND-consultant-2026-11-01-reversible-no-approval-and-sign-in-basis
//! S3, S5): what waits for a person's signature, read from chitin when it is asked for (`fold serve`'s `needs.json`, src/serve.rs),
//! never from the page the producer wrote minutes ago. One function puts it into a document ([`overlay`]), so the viewer, which
//! folds it in the browser, and `basis` (`--needs <file>`) read the same folds at the same paths: `Needs you/Approvals/<item>`.
//!
//! - **Waiting:** each intent `chitin pending --as <title> --json` lists that is queued as the title, neither declined nor expired,
//!   with a 12-hex id (chitin's pending.ts `ID`), a recipient and its text ([`waiting`]). The text shown here is for reading it;
//!   what is signed is shown again from chitin-approve's own challenge, the answer the passkey signs (viewer/sign.js).
//! - **An item** is sign.ts's (home programs/fleet-map), so its fold has the producer's id (`needs/sign-<id>`), with two acts, both
//!   the passkey (`webauthn`), each a verdict on the item (BRIEF addendum 1, Bobby: "we should add a decline with passkey in the
//!   approval flow"): Approve (`approve`, the item's first act: Enter and the rotor's first action run it) and Decline (`decline`,
//!   its second). chitin-approve binds each assertion to its verdict and the item's h, so one can't be replayed as the other. Both
//!   are named by the intent alone ([`intent_of`]); the endpoints are built from that id, never read from a document.
//! - **The overlay** takes the producer's sign items out of the Needs-you section and puts the live ones first, in a titled group,
//!   "Approvals" (a fold of its own: its heading is the rotor's group heading, `]]`/`[[` step to it). When the live read failed, the
//!   group says why and holds nothing to sign, so a stale page never offers a signature. The other items stay where the producer
//!   put them: no group is invented from an id's prefix.
//! - **Notifications** (BRIEF addendum 2, Bobby: "can this page have notifications"): when `fold serve` sends them (its answer's
//!   `push: true`), Needs you itself gets two acts, "Notify me on this device" and "Stop notifying this device" (`push`/`subscribe`,
//!   `push`/`unsubscribe`), which the viewer takes. What is pushed for a new item is [`notice`]: its one line and its fold's path.

use serde_json::{json, Map, Value};

/// A seat title as chitin's proto.ts `Title` takes one: a letter or digit, then up to 127 letters, digits, `.`, `_` or `-`. A
/// record's `to` is drawn in every control on it ([`control_name`]); held to this, it can carry no bidi control, quote or space that
/// would reorder or restate the words beside it (Codex REFUSE on fold-core#70 at d7ab94d, finding 4). viewer/sign.js `seatOk` is the
/// same test.
pub fn seat_ok(t: &str) -> bool {
    let b = t.as_bytes();
    let ok = |c: &u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-');
    !b.is_empty() && b.len() <= 128 && b[0].is_ascii_alphanumeric() && b.iter().all(ok)
}

/// The id of the section the overlay writes into (home fleet_map.ts's Needs you).
pub const SECTION: &str = "needs";

/// What Approvals says when the live read failed. Why it failed is a notice, the viewer's to say in its notices zone.
pub const UNREAD: &str = "Nothing can be signed from here right now.";

/// The live group's title.
pub const APPROVALS: &str = "Approvals";

/// The prefix of a sign item's id, as sign.ts writes it.
pub const ITEM: &str = "needs/sign-";

/// An intent id as chitin's pending.ts takes one: 12 lowercase hex digits. Nothing else reaches an argv or a URL.
pub fn intent_ok(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// chitin-approve's endpoints for one verdict on one intent: the challenge (GET) and where its assertion is posted. Approve is its
/// PROTOCOL.md's `/approve/v1/challenge/<id>` and `…/assertion/<id>`; decline is addendum 1's `/approve/v1/decline/<id>`, "the same
/// challenge/assertion flow", so GET for its challenge and POST for its assertion at the one path. viewer/sign.js `ENDPOINTS` is
/// the same table.
pub fn endpoints(id: &str, verdict: &str) -> Option<(String, String)> {
    match verdict {
        "approve" => Some((format!("/approve/v1/challenge/{id}"), format!("/approve/v1/assertion/{id}"))),
        "decline" => Some((format!("/approve/v1/decline/{id}"), format!("/approve/v1/decline/{id}"))),
        _ => None,
    }
}

/// The two verdicts a Needs-you item takes, in its acts' order: Enter runs the first.
pub const VERDICTS: [(&str, &str); 2] = [("approve", "Sign with passkey"), ("decline", "Decline with passkey")];

/// Whether `t` has a character a reader can see: not only whitespace, controls, format characters (General_Category Cf, such as
/// the interlinear annotation marks U+FFF9–U+FFFB), default-ignorable code points (Unicode's Default_Ignorable_Code_Point, such as
/// U+FEFF, U+200B, U+2060 and the Hangul fillers) or the blank braille pattern U+2800. A verdict is never offered on words nobody
/// can read (Codex HOLD on fold-core#70 at 596fce0: "Invisible-only text such as U+FEFF still produces both verdicts"; at 84fa601:
/// U+FFF9–U+FFFB passed, being Cf but not default-ignorable). viewer/sign.js `visible` is the same test.
pub fn visible(t: &str) -> bool {
    t.chars().any(|c| !c.is_whitespace() && !c.is_control() && !cf(c) && !ignorable(c))
}

/// Unicode's format characters, General_Category Cf (UnicodeData.txt, Unicode 15.1).
fn cf(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x0600..=0x0605 | 0x061C | 0x06DD | 0x070F | 0x0890..=0x0891 | 0x08E2 | 0x180E | 0x200B..=0x200F
        | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD | 0x13430..=0x1343F
        | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F)
}

/// Unicode's Default_Ignorable_Code_Point (DerivedCoreProperties.txt), and the blank glyphs U+2800 (braille blank), U+16FE4
/// (Khitan small script filler) and U+1D159 (musical null notehead).
fn ignorable(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x034F | 0x061C | 0x115F..=0x1160 | 0x17B4..=0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F | 0x202A..=0x202E
        | 0x2060..=0x206F | 0x2800 | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFF8 | 0x16FE4 | 0x1BCA0..=0x1BCA3
        | 0x1D159 | 0x1D173..=0x1D17A | 0xE0000..=0xE0FFF)
}

/// `v` with every passkey verdict on an intent ([`intent_of`]) taken off every `act` and `acts` in it, at any depth. A passkey
/// control is only ever made here, from the live list's own record ([`item`]), so the words it shows are the words of the intent
/// it signs; a document's own verdicts, whatever text they sit beside, are never shown (Codex HOLD on fold-core#70 at 596fce0:
/// "Inline controls can display producer-supplied text while submission selects a different decision by intent ID").
pub fn unsigned(v: &Value) -> Value {
    let keep = |a: &&Value| intent_of(a).is_none();
    match v {
        Value::Array(a) => Value::Array(a.iter().map(unsigned).collect()),
        Value::Object(m) => {
            let mut o = Map::new();
            for (k, x) in m {
                match (k.as_str(), x) {
                    ("act" | "acts", Value::Array(a)) => {
                        o.insert(k.clone(), Value::Array(a.iter().filter(keep).map(unsigned).collect()));
                    }
                    ("act" | "acts", x) if intent_of(x).is_some() => {}
                    _ => {
                        o.insert(k.clone(), unsigned(x));
                    }
                }
            }
            Value::Object(o)
        }
        _ => v.clone(),
    }
}

fn text<'a>(o: &'a Value, k: &str) -> Option<&'a str> {
    o.get(k).and_then(Value::as_str)
}

/// The intents that wait for `title`, each `{id, as, declined: false, expired: false, to, text, queued_by?, text_hash?, created_at?, age_s?}`
/// (chitin's own shape, cut to what is shown): `pending` is `chitin pending --json`'s list, or `needs.json`'s `waiting`, read again
/// here so nothing a reader is handed can widen it.
pub fn waiting(pending: &Value, title: &str) -> Vec<Value> {
    let Some(list) = pending.as_array() else { return vec![] };
    list.iter()
        .filter(|p| !title.is_empty() && text(p, "as") == Some(title))
        .filter(|p| p.get("declined") == Some(&Value::Bool(false)) && p.get("expired") == Some(&Value::Bool(false)))
        .filter_map(|p| {
            let id = text(p, "id").filter(|i| intent_ok(i))?;
            let to = text(p, "to").filter(|t| visible(t))?;
            let said = text(p, "text")?;
            let mut m = Map::new();
            m.insert("id".into(), id.into());
            m.insert("as".into(), title.into());
            m.insert("declined".into(), false.into());
            m.insert("expired".into(), false.into());
            m.insert("to".into(), to.into());
            m.insert("text".into(), said.into());
            for k in ["queued_by", "text_hash", "created_at"] {
                if let Some(v) = text(p, k) {
                    m.insert(k.into(), v.into());
                }
            }
            if let Some(n) = p.get("age_s").filter(|n| n.as_f64().is_some_and(|f| f.is_finite() && f >= 0.0)) {
                m.insert("age_s".into(), n.clone());
            }
            Some(Value::Object(m))
        })
        .collect()
}

/// `new Date(ms).toISOString()`.
fn iso_ms(ms: i64) -> Option<String> {
    chrono::DateTime::from_timestamp_millis(ms).map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
}

/// One waiting intent as a Needs-you item, sign.ts's shape, at `now_ms`.
pub fn item(w: &Value, now_ms: i64) -> Value {
    let id = text(w, "id").unwrap_or("");
    let by = text(w, "queued_by").unwrap_or("an unknown seat");
    let hash = text(w, "text_hash").map(|h| format!(", text hash {h}")).unwrap_or_default();
    let mut m = Map::new();
    m.insert("id".into(), format!("{ITEM}{id}").into());
    m.insert("name".into(), format!("To {}", text(w, "to").unwrap_or("")).into());
    m.insert("nameKind".into(), "agent".into());
    m.insert("text".into(), text(w, "text").unwrap_or("").into());
    m.insert("quoted".into(), true.into());
    m.insert("why".into(), format!("Waits for your signature. Queued by {by}; intent {id}{hash}.").into());
    // a verdict is never offered on no words (Codex HOLD on fold-core#70 at ba714ab: a sign control is never shown without the
    // decision text it signs; and at 596fce0, nor on words nobody can see): an intent with no visible text is listed, says why, and
    // carries no passkey act
    // nor without whom it goes to, which every control for it names too ([`control_name`])
    let said = text(w, "text").filter(|t| visible(t)).filter(|_| text(w, "to").is_some_and(seat_ok));
    let says = said.is_some();
    let action = if says {
        "Approve or decline it with your passkey."
    } else {
        "It has no text to sign: ask the seat that queued it to queue it again."
    };
    m.insert("action".into(), action.into());
    // when it was queued: chitin's own time, so the item reads the same on every read; else its age at `now_ms`, as sign.ts
    let queued =
        text(w, "created_at").and_then(|c| chrono::DateTime::parse_from_rfc3339(c).ok()).and_then(|t| iso_ms(t.timestamp_millis()));
    if let Some(at) = queued.or_else(|| w.get("age_s").and_then(Value::as_f64).and_then(|s| iso_ms(now_ms - (s * 1000.0).round() as i64))) {
        m.insert("at".into(), at.into());
    }
    let act = |(verdict, label): (&str, &str)| {
        let (c, a) = endpoints(id, verdict).unwrap_or_default();
        // `says`: the record's own words, which every control for this verdict shows (ax.rs) and the viewer checks against the live
        // record again when it is pressed (index.html), so what is shown is what the intent it signs says
        json!({ "cap": "webauthn", "call": verdict, "label": label, "args": { "challenge": c, "assertion": a }, "says": said,
                "to": said.and(text(w, "to")) })
    };
    if says {
        m.insert("act".into(), act(VERDICTS[0]));
        m.insert("acts".into(), json!([act(VERDICTS[1])]));
    }
    Value::Object(m)
}

/// The intent an act is on, and its verdict, when it is one this module makes: the passkey (`webauthn`, or `approve` as sign.ts's
/// older cap) whose call is a verdict ([`VERDICTS`]; an `approve` cap's call may be `sign`) and whose args are exactly that
/// verdict's two endpoints for one intent. None for anything else, so no other act's args can point the ceremony anywhere.
pub fn intent_of(act: &Value) -> Option<(String, &'static str)> {
    let cap = text(act, "cap")?.trim();
    if cap != "webauthn" && cap != "approve" {
        return None;
    }
    let verdict = match text(act, "call").map(str::trim) {
        Some("decline") => "decline",
        Some("approve") | Some("sign") => "approve",
        _ => return None,
    };
    let args = act.get("args")?;
    let c = text(args, "challenge")?;
    let id = c.rsplit('/').next().filter(|i| intent_ok(i))?;
    (endpoints(id, verdict)? == (c.to_string(), text(args, "assertion")?.to_string())).then(|| (id.to_string(), verdict))
}

/// Whether `act` is a verdict on an intent that may be shown: one [`intent_of`] names, carrying visible words (`says`, set by
/// [`item`] from the intent's record) and a seat as its recipient, and sealed by this instance ([`seal_ok`]). Every control on an
/// intent is one of these (ax.rs, lib.rs). A document's own never reaches them: `fold` strips every verdict a document or its
/// source files carry ([`unsigned`]), and only [`fold_live`] adds the live list's, sealed, in the one call that folds them. Any
/// entry that takes hand-built nodes or trees (wasm `ax_json`, `html_json`, `walk_json`, the C ABI; `ax::ax_of`, `ax::acts_of`,
/// `html::html`, `page::page`, `page::acts`, `basis::Doc::from_nodes` with `Doc::ax` and `Doc::text`) draws none of theirs: a verdict without this instance's seal is no act (Consolidator
/// ruling on fold-core#70 at 4019b92: the seal).
pub fn signs(act: &Value) -> bool {
    control_name(act).is_some() && seal_ok(act)
}

// The seal (Consolidator ruling on fold-core#70 at 4019b92): HMAC-SHA256 (act.rs `hmac`) under a key this instance alone holds,
// over what a verdict's control shows and signs: its intent, its verdict, whom it goes to and its words. Only [`fold_live`] puts
// one on a verdict, so only the live list's are drawn, by every entry, whatever hand-built nodes or trees reach it. The key is
// random per instance: the WebAssembly host gives it at load (js/fold-core.ts `core`, wasm `seal_key`), a native build reads it
// from the OS once. It is never derived from a document, written to disk or put in any output, and it is the only state kept
// between calls. With no key (a module the host gave none) nothing is sealed and no verdict is drawn: closed.
static KEY: std::sync::OnceLock<Option<[u8; 32]>> = std::sync::OnceLock::new();

/// This instance's seal key: 32 bytes from the OS's random source, read once (none if it cannot be read: no verdict is drawn).
#[cfg(not(target_arch = "wasm32"))]
fn key() -> Option<&'static [u8; 32]> {
    KEY.get_or_init(|| {
        use std::io::Read;
        let mut k = [0u8; 32];
        std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut k)).ok().map(|_| k)
    })
    .as_ref()
}

/// This instance's seal key, as its host gave it ([`set_key`]); none until then.
#[cfg(target_arch = "wasm32")]
fn key() -> Option<&'static [u8; 32]> {
    KEY.get().and_then(Option::as_ref)
}

/// The WebAssembly host's key for this instance (wasm `seal_key`): exactly 32 random bytes, taken once; false for any other
/// length or a second call, which changes nothing. Native builds have no such door: their key is the OS's.
#[cfg(target_arch = "wasm32")]
pub fn set_key(k: &[u8]) -> bool {
    <[u8; 32]>::try_from(k).is_ok_and(|k| KEY.set(Some(k)).is_ok())
}

/// The seal over one verdict's fields, as hex: HMAC-SHA256 of each field length-prefixed (4 bytes, big-endian) after a tag, so
/// no two field lists encode alike. None with no key.
fn seal_over(id: &str, verdict: &str, to: &str, says: &str) -> Option<String> {
    let k = key()?;
    let mut msg = b"fold-core seal v1".to_vec();
    for f in [id, verdict, to, says] {
        msg.extend_from_slice(&(f.len() as u32).to_be_bytes());
        msg.extend_from_slice(f.as_bytes());
    }
    Some(crate::act::hex(&crate::act::hmac(k, &msg)))
}

/// The seal `act` should carry: over its intent and verdict ([`intent_of`]), its `to` and its `says`. None for no verdict on an
/// intent, or with no key.
fn seal_of(act: &Value) -> Option<String> {
    let (id, verdict) = intent_of(act)?;
    seal_over(&id, verdict, text(act, "to")?, text(act, "says")?)
}

/// Whether `seal` is this instance's over these fields, compared in constant time (as act.rs's token MAC is).
pub(crate) fn sealed(id: &str, verdict: &str, to: &str, says: &str, seal: &str) -> bool {
    seal_over(id, verdict, to, says)
        .is_some_and(|want| want.len() == seal.len() && want.bytes().zip(seal.bytes()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0)
}

/// Whether verdict `act` carries this instance's seal over its own intent, verdict, `to` and `says`: a seal missing, forged, or
/// copied from another verdict is none. A seal binds the content (intent, verdict, `to`, `says`), not the position or count: an
/// unchanged copy of a live verdict in the same instance verifies, and can sign only what the live call offered (Consolidator ruling
/// on fold-core#70 at 6fdf277: accepted; drawing each seal once per render is follow-up 6).
pub fn seal_ok(act: &Value) -> bool {
    let Some((id, verdict)) = intent_of(act) else { return false };
    match (text(act, "to"), text(act, "says"), text(act, "seal")) {
        (Some(to), Some(says), Some(seal)) => sealed(&id, verdict, to, says, seal),
        _ => false,
    }
}

/// `v` with every verdict on an intent that has a control ([`control_name`]) sealed by this instance, at any depth. Only
/// [`fold_live`] calls it, on the root [`overlay_case`] made, whose verdicts are the live list's alone (`overlay_with` strips the
/// rest first). With no key nothing is sealed.
fn seal(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(seal),
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                if k == "act" || k == "acts" {
                    let acts: Vec<&mut Value> = match x {
                        Value::Array(a) => a.iter_mut().collect(),
                        x => vec![x],
                    };
                    for a in acts.into_iter().filter(|a| control_name(a).is_some()) {
                        if let (Some(s), Value::Object(o)) = (seal_of(a), &mut *a) {
                            o.insert("seal".into(), s.into());
                        }
                    }
                } else {
                    seal(x);
                }
            }
        }
        _ => {}
    }
}

/// The one name a control for verdict `act` on an intent has, wherever it is drawn (src/ax.rs act_form, a row's or a fold's):
/// `<verdict's label>: To <to>: “<says>”`, the label from [`VERDICTS`] by the verdict [`intent_of`] reads from its endpoints, never
/// the act's own `label` or any title beside it. Every part is what is signed: the verdict, whom it goes to and the words, which
/// the viewer requires, exactly, of the live record when the control is pressed (viewer/sign.js `pressed`, `controlName`; Codex
/// REFUSE on fold-core#70 at f157c8b: a name that only ended with the words let a lure, the other verdict or another seat lead it).
/// None when the act is no verdict on an intent, its words are not visible ([`visible`]) or its recipient is no seat ([`seat_ok`]).
pub fn control_name(act: &Value) -> Option<String> {
    let (_, verdict) = intent_of(act)?;
    let label = VERDICTS.iter().find(|(v, _)| *v == verdict)?.1;
    let (to, says) = (text(act, "to").filter(|t| seat_ok(t))?, text(act, "says").filter(|t| visible(t))?);
    Some(format!("{label}: To {to}: \u{201c}{says}\u{201d}"))
}

/// What the live read gave: the waiting intents, or why there are none to show.
pub enum Live<'a> {
    Read(&'a [Value]),
    Failed(&'a str),
}

fn is_sign_item(v: &Value) -> bool {
    text(v, "id").is_some_and(|i| i.starts_with(ITEM))
}

/// `root` with its Needs-you section's sign items replaced by `live`'s, first, in the titled group [`APPROVALS`]. A document with
/// no Needs-you section is returned as it is.
pub fn overlay(root: &Value, live: Live, now_ms: i64) -> Value {
    overlay_with(root, live, now_ms, false)
}

/// The two acts Needs you gets when this server sends notifications: subscribe this device, and stop.
pub const PUSH_ACTS: [(&str, &str); 2] = [("subscribe", "Notify me on this device"), ("unsubscribe", "Stop notifying this device")];

/// [`overlay`], and with `push` the section's two notification acts ([`PUSH_ACTS`]).
pub fn overlay_with(root: &Value, live: Live, now_ms: i64, push: bool) -> Value {
    // first, and whatever the document holds: no verdict but the live list's is ever offered (see [`unsigned`])
    let mut root = unsigned(root);
    let Some(sections) = root.get_mut("sections").and_then(Value::as_array_mut) else { return root };
    let Some(section) = sections.iter_mut().find(|s| text(s, "id") == Some(SECTION)) else { return root };
    let Some(sec) = section.as_object_mut() else { return root };
    if let Some(Value::Array(items)) = sec.get_mut("items") {
        items.retain(|i| !is_sign_item(i));
    }
    let mut groups = match sec.remove("groups") {
        Some(Value::Array(g)) => g,
        _ => vec![],
    };
    for g in groups.iter_mut() {
        if let Some(Value::Array(items)) = g.get_mut("items") {
            items.retain(|i| !is_sign_item(i));
        }
    }
    // an untitled group left with nothing is layout only, and an empty one says nothing: dropped
    groups.retain(|g| {
        text(g, "title").is_some_and(|t| !t.trim().is_empty()) || g.get("items").and_then(Value::as_array).is_none_or(|i| !i.is_empty())
    });
    let approvals = match live {
        Live::Read([]) => None,
        Live::Read(w) => {
            let items: Vec<Value> = w.iter().map(|w| item(w, now_ms)).collect();
            Some(json!({ "title": APPROVALS, "items": items }))
        }
        // why is a notice, said in the viewer's notices zone (index.html), never in the fold: the fold only says what is so
        Live::Failed(_) => Some(json!({ "title": APPROVALS, "items": [], "empty": UNREAD })),
    };
    groups.splice(0..0, approvals);
    sec.insert("groups".into(), groups.into());
    if push {
        let acts: Vec<Value> =
            PUSH_ACTS.iter().map(|(call, label)| json!({ "cap": "push", "call": call, "label": label, "args": {} })).collect();
        sec.insert("acts".into(), acts.into());
    }
    root
}

/// `{root, needs?, error?, now}` (the viewer's live read, as wasm `needs_json` takes it: `needs` is `needs.json`'s answer, `error`
/// why there is none, `now` the time in ms) as the overlaid root. No answer and no error reads as failed: never the producer's list.
pub fn overlay_case(case: &Value) -> Result<Value, String> {
    let root = case.get("root").ok_or("no root")?;
    // `live: false`: a site that reads no live list (no needs.json): the document as it is, with no verdict to offer
    if case.get("live") == Some(&Value::Bool(false)) {
        return Ok(unsigned(root));
    }
    let now = case.get("now").and_then(Value::as_f64).ok_or("now: the time in ms is needed")? as i64;
    let w = case.get("needs").and_then(read_answer);
    let push = case.get("needs").and_then(|n| n.get("push")) == Some(&Value::Bool(true));
    Ok(match (text(case, "error"), w) {
        (Some(e), _) => overlay(root, Live::Failed(e), now),
        (None, Some(w)) => overlay_with(root, Live::Read(&w), now, push),
        (None, None) => overlay(root, Live::Failed("the live list was not given"), now),
    })
}

/// The one call that draws the live list's verdicts (Consolidator ruling on fold-core#70 at 615e4b0): `root` (with its source
/// files already read in, lib.rs `with_sources`, which strips what they carry) with every verdict it holds stripped, Needs you
/// overlaid from `live` (`{needs?, error?, live?, now}`, as [`overlay_case`] takes it), and folded. Nothing is kept for a later call:
/// a raw `fold` after this one draws none. Any error draws nothing at all: there is no fold to draw from.
///
/// Its verdicts are sealed here, after the overlay and before the fold (Consolidator ruling on fold-core#70 at 4019b92: the seal),
/// so this call's folds are the only ones whose verdicts any entry draws; [`overlay_case`] (wasm `needs_json`, read and goldened as
/// goldens/needs/overlay.json) stays unsealed, and the same for every run.
pub fn fold_live(root: &Value, live: &Value, opts: &crate::FoldOpts) -> Result<Vec<(String, crate::Node)>, String> {
    let Some(live) = live.as_object() else { return Err("overlay: an object {needs?, error?, live?, now} is needed".into()) };
    let mut case = live.clone();
    case.insert("root".into(), root.clone());
    let mut root = overlay_case(&Value::Object(case))?;
    seal(&mut root);
    Ok(crate::fold_drawn(&root, opts))
}

/// `needs.json`'s answer: `{as, waiting, push}`, `push` whether this server sends notifications (its subscribe routes are on).
pub fn answer(title: &str, waiting: &[Value], push: bool) -> Value {
    json!({ "as": title, "waiting": waiting, "push": push })
}

/// What is pushed for one waiting intent, as a `chitin notify` record chitin's notify-sink turns into a Web Push (its webpush.ts
/// `needsYou`): the item's one line (its fold's title, `To <recipient>`: never its text, which may say more than a lock screen
/// should), the item's fold as a path on `host` under the site's `mount`, with no query or fragment
/// (`https://<host><mount>/needs/approvals/needs-sign-<id>/`;
/// the service worker opens it as the viewer's `#/needs/approvals/needs-sign-<id>`, dropping a `/fold` lead on a root-served host
/// such as Basis, and fold serve redirects it there when it is opened as a link: serve.rs `viewer_link`; no file holds it), and
/// `needs-you:sign-<id>`, the key chitin
/// pushes once per item, ever. None for an intent that isn't one ([`intent_ok`]) or a host that isn't a plain name.
pub fn notice(w: &Value, host: &str, mount: &str) -> Option<(String, String, String)> {
    let id = text(w, "id").filter(|i| intent_ok(i))?;
    let to: String = text(w, "to")?.chars().filter(|c| !c.is_control()).take(80).collect();
    if host.is_empty() || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return None;
    }
    let mount = mount.trim_end_matches('/');
    if !mount.starts_with('/') || !mount[1..].split('/').all(|s| !s.is_empty() && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')) {
        return None;
    }
    // the fold id fold() makes of the item's id (lib.rs `slug`: `/` becomes `-`)
    let fold = format!("{}{id}", ITEM.replace('/', "-"));
    Some((
        format!("To {to}"),
        format!("https://{host}{mount}/{SECTION}/{}/{fold}/", APPROVALS.to_lowercase()),
        format!("needs-you:sign-{id}"),
    ))
}

/// A `needs.json` answer read back (`basis --needs`, the viewer): the waiting list, filtered again for its own `as`.
pub fn read_answer(v: &Value) -> Option<Vec<Value>> {
    let title = text(v, "as")?;
    Some(waiting(v.get("waiting")?, title))
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    /// `ax::ax_of` itself (wasm `ax_text` is its whole body; tests/seal.rs covers that and every other entry): a hand-built node
    /// whose verdicts carry no seal or a forged one draws no intent form, and the live call's own does (Consolidator ruling on
    /// fold-core#70 at 4019b92: the seal).
    #[test]
    fn ax_of_draws_only_sealed_verdicts() {
        let (c, a) = super::endpoints("0123456789ab", "approve").unwrap();
        let act = |seal: Option<String>| {
            let mut v = json!({ "cap": "webauthn", "call": "approve", "label": "x", "says": "Go.", "to": "seat-a",
                                "args": { "challenge": c, "assertion": a } });
            if let Some(s) = seal {
                v["seal"] = s.into();
            }
            v
        };
        let drawn = |act: Value| {
            let n = json!({ "title": "t", "trail": ["Everything"], "kids": [], "act": act });
            let href = crate::ax::link("viewer").unwrap();
            let t = crate::ax::ax_of(Some(&n), &["t".into()], &href, "folds", &crate::js::Clock::new(None, Some("UTC")));
            t.to_string().contains("\"intent\":\"0123456789ab\"")
        };
        let mut root = json!({ "act": act(None) });
        super::seal(&mut root);
        let sealed = root["act"]["seal"].as_str().unwrap().to_string();
        assert!(!drawn(act(None)));
        assert!(!drawn(act(Some("0".repeat(64)))));
        assert!(!drawn(act(Some(sealed[1..].to_string()))));
        assert!(drawn(act(Some(sealed))));
    }
}
