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
use std::cell::RefCell;

/// A seat title as chitin's proto.ts `Title` takes one: a letter or digit, then up to 127 letters, digits, `.`, `_` or `-`. A
/// record's `to` is drawn in every control on it ([`control_name`]); held to this, it can carry no bidi control, quote or space that
/// would reorder or restate the words beside it (Codex REFUSE on fold-core#70 at d7ab94d, finding 4). viewer/sign.js `seatOk` is the
/// same test.
pub fn seat_ok(t: &str) -> bool {
    let b = t.as_bytes();
    let ok = |c: &u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-');
    !b.is_empty() && b.len() <= 128 && b[0].is_ascii_alphanumeric() && b.iter().all(ok)
}

thread_local! {
    /// The verdicts the last [`overlay`] (or [`overlay_case`]) in this thread made from the live list: each one's intent id, verdict,
    /// recipient and words. Only these are drawn ([`signs`]); a verdict any document wrote, folded or drawn without the overlay, is
    /// not, whatever it says (Codex REFUSE on fold-core#70 at d7ab94d: raw `fold`, `ax` and `html` drew a document's own verdicts).
    /// Each overlay replaces the set, a failed live read or a site with no live list empties it, so what is drawn is what waits now.
    /// Kept per thread, outside the JSON, so a document cannot write itself in: the viewer's module and `basis` fold in the thread
    /// that read the live list.
    static GRANTED: RefCell<Vec<(String, &'static str, String, String)>> = const { RefCell::new(Vec::new()) };
}

/// Replaces the drawable verdicts with exactly those `items` ([`item`]) carry.
fn grant(items: &[Value]) {
    let all = items
        .iter()
        .flat_map(get_acts)
        .filter_map(|a| {
            let (id, verdict) = intent_of(&a)?;
            Some((id, verdict, text(&a, "to")?.to_string(), text(&a, "says")?.to_string()))
        })
        .collect();
    GRANTED.with(|g| *g.borrow_mut() = all);
}

fn get_acts(i: &Value) -> Vec<Value> {
    i.get("act").into_iter().chain(i.get("acts").and_then(Value::as_array).into_iter().flatten()).cloned().collect()
}

/// Whether verdict `act` is one the last overlay in this thread made: the same intent, verdict, recipient and words.
fn granted(act: &Value) -> bool {
    let Some((id, verdict)) = intent_of(act) else { return false };
    let (to, says) = (text(act, "to").unwrap_or(""), text(act, "says").unwrap_or(""));
    GRANTED.with(|g| g.borrow().iter().any(|(i, v, t, w)| *i == id && *v == verdict && t == to && w == says))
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
/// [`item`] from the intent's record) and a seat as its recipient, and one the live overlay made ([`GRANTED`]): never a document's
/// own. Every control on an intent is one of these (ax.rs, lib.rs), so none is drawn that the live list did not offer.
pub fn signs(act: &Value) -> bool {
    control_name(act).is_some() && granted(act)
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
    // and nothing is drawn but what this overlay offers: a document with no Needs-you section offers nothing
    grant(&[]);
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
        Live::Read([]) => {
            grant(&[]);
            None
        }
        Live::Read(w) => {
            let items: Vec<Value> = w.iter().map(|w| item(w, now_ms)).collect();
            // these, and only these, are drawn ([`signs`]) until the next overlay in this thread
            grant(&items);
            Some(json!({ "title": APPROVALS, "items": items }))
        }
        // why is a notice, said in the viewer's notices zone (index.html), never in the fold: the fold only says what is so
        Live::Failed(_) => {
            grant(&[]);
            Some(json!({ "title": APPROVALS, "items": [], "empty": UNREAD }))
        }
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
        grant(&[]);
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
