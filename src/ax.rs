//! fold-ax.js `axOf`: one fold as the accessibility tree the viewer derives its DOM from (and Allie reads in Chrome), and
//! walk.ts `spoken`: the words a screen reader says for it. The tree is JSON in fold-ax.js's key order, keys whose value is
//! `undefined` left out, as `JSON.stringify` leaves them out.

use serde_json::{json, Map, Value};

use crate::js::{self, Clock};

/// Where a link goes: `href(path, mode)` (mode "folds" or "slides").
pub type Href<'a> = &'a dyn Fn(&[String], &str) -> String;

/// The two links axOf is given in home: the walk's (`#/a/b`, `#slides/a/b`: walk.ts, load.ts, coldread.ts) and the viewer's
/// (viewer.html: the same, each id through `encodeURIComponent`).
pub fn link(style: &str) -> Option<fn(&[String], &str) -> String> {
    fn at(m: &str) -> &'static str {
        if m == "slides" {
            "#slides/"
        } else {
            "#/"
        }
    }
    match style {
        "walk" => Some(|p, m| format!("{}{}", at(m), p.join("/"))),
        "viewer" => Some(|p, m| format!("{}{}", at(m), p.iter().map(|x| js::encode_uri_component(x)).collect::<Vec<_>>().join("/"))),
        _ => None,
    }
}

fn get<'a>(o: &'a Value, k: &str) -> Option<&'a Value> {
    o.as_object().and_then(|m| m.get(k))
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(x)) => !x.is_empty(),
        Some(_) => true,
    }
}

/// JS `a ?? b`: a property that is missing or `null` falls through.
fn present(v: Option<&Value>) -> Option<&Value> {
    v.filter(|x| !x.is_null())
}

/// A URL the data carries, as a link's href or a form's action: kept when it can only go somewhere (http, https, mailto, or no
/// scheme: a path, a fragment), missing when its scheme could run script in the page's origin (`javascript:`, `data:`, any other).
/// The scheme is read as a browser reads it: leading C0 controls and spaces skipped, tabs and line breaks anywhere dropped.
fn safe_url(v: Option<&Value>) -> Option<&Value> {
    // Not a string (absent, null, an array, an object): no URL at all. Passing it through would let a sink stringify a script URL.
    let Some(Value::String(u)) = v else { return None };
    let u: String = u.trim_start_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    let scheme = u.find(':').map(|i| &u[..i]).filter(|s| {
        s.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    match scheme.map(str::to_ascii_lowercase).as_deref() {
        None | Some("http" | "https" | "mailto") => v,
        Some(_) => None,
    }
}

/// `[].concat(v ?? [])`.
pub(crate) fn concat(v: Option<&Value>) -> Vec<Value> {
    match present(v) {
        None => vec![],
        Some(Value::Array(a)) => a.clone(),
        Some(x) => vec![x.clone()],
    }
}

/// An object literal: a key set to `undefined` (`None`) is left out.
fn obj(kv: Vec<(&str, Option<Value>)>) -> Value {
    let mut m = Map::new();
    for (k, v) in kv {
        if let Some(v) = v {
            m.insert(k.into(), v);
        }
    }
    Value::Object(m)
}

fn prop(children: Vec<Value>, cls: &str) -> Value {
    json!({ "role": "listitem", "cls": cls, "children": children })
}

fn said(name: Value) -> Value {
    prop(vec![json!({ "role": "text", "name": name })], "prop")
}

pub(crate) fn at(id: &str) -> Vec<String> {
    if id == "root" {
        vec![]
    } else {
        id.split('~').map(str::to_string).collect()
    }
}

/// The root's name in a path that has no trail to name it (a missing fold's).
pub const ROOT: &str = "Everything";

/// A fold's path as its navigation: a link to each fold above it, named by the trail (or, with none, the root's name and then
/// the ids). A fold with no way back of its own (`always`: missing, failed, or an empty root) still gets one, to the root.
fn path_nav(path: &[String], trail: Option<&Value>, href: Href, mode: &str, always: bool) -> Option<Value> {
    let steps = if path.is_empty() && always { 1 } else { path.len() };
    let crumbs: Vec<Value> = (0..steps)
        .map(|i| {
            let name = present(trail.and_then(|t| t.get(i))).cloned().unwrap_or_else(|| match (always, i) {
                (false, _) => "Home".into(),
                (true, 0) => ROOT.into(),
                (true, _) => path[i - 1].clone().into(),
            });
            let to = &path[..i.min(path.len())];
            json!({ "role": "listitem", "children": [{ "role": "link", "name": name, "href": href(to, mode) }] })
        })
        .collect();
    (steps > 0)
        .then(|| json!({ "role": "navigation", "name": "Path", "children": [{ "role": "list", "name": "Path", "children": crumbs }] }))
}

/// The root, as a row of a fold that has no way back of its own; none on the root itself.
fn to_root(path: &[String], trail: Option<&Value>, href: Href, mode: &str) -> Option<Value> {
    let name = present(trail.and_then(|t| t.get(0))).map_or_else(|| ROOT.to_string(), |v| js::string(Some(v)));
    (!path.is_empty())
        .then(|| prop(vec![json!({ "role": "link", "name": format!("Back to {name}"), "href": href(&[], mode) })], "prop root"))
}

/// An act's own id (allie-lead 968825b4): the fold's path (each id through `encodeURIComponent`, as the viewer's links write it)
/// and the act's own key among the fold's acts ([`acts_of`]), always the last step. The key is the act's, not its place, so
/// reordering a fold's acts, or the folds around it, moves no act's id.
pub fn act_id(path: &[String], key: &str) -> String {
    path.iter().map(|p| js::encode_uri_component(p) + "/").collect::<String>() + &js::encode_uri_component(key)
}

/// A fold's acts with their keys, in order: its one `act` (fold.ts's), then its `acts` (lib.rs `Node::acts`). An act's key is its
/// own `id`, else its `call`, the verb (`ack`, `defer`, `decline`, `sign`; personal-allie-lead 4f93c11f). Two acts on one fold with the same key are a schema error:
/// each of them falls back to its index, so neither claims the other's name (goldens/pages `acts`, the `twice` fold).
pub fn acts_of(node: &Value) -> Vec<(String, Value)> {
    let all: Vec<Value> = [get(node, "act").filter(|a| truthy(Some(a))).cloned()]
        .into_iter()
        .flatten()
        .chain(concat(get(node, "acts")).into_iter().filter(|a| truthy(Some(a))))
        // a verdict on an intent without visible words to sign is no act (Codex HOLD on fold-core#70 at 596fce0: "Generic item
        // folds can retain passkey controls without decision text"): in no fold, row or page (needs.rs `signs`); nor one without
        // this instance's seal, which only the live call puts on (Consolidator ruling on fold-core#70 at 4019b92: the seal)
        .filter(|a| crate::needs::intent_of(a).is_none() || crate::needs::signs(a))
        .collect();
    let own = |a: &Value| present(get(a, "id")).map_or_else(|| js::string(get(a, "call")), |v| js::string(Some(v))).trim().to_string();
    let keys: Vec<String> = all.iter().map(own).collect();
    all.into_iter()
        .enumerate()
        .map(|(i, a)| {
            let k = &keys[i];
            let once = !k.is_empty() && keys.iter().filter(|x| *x == k).count() == 1;
            (if once { k.clone() } else { i.to_string() }, a)
        })
        .collect()
}

/// The empty token field every posting form carries, which `fold serve` fills when it serves the page (serve.rs, S2 brief §3):
/// a contract between the renderer and the server, both fold-core's, held by goldens/serve/acts.json.
pub const TOKEN_FIELD: &str = "token";

/// A fold's act as an HTML form (BRIEF-basis-forms-push-signing-2026-10-31 §1): it posts its token (empty until served), cap,
/// call and args as hidden fields to `act/<act id>` under the viewer's mount, with a native submit button. No script. The
/// passkey (`webauthn`, or `approve`) is the exception: WebAuthn runs only in a document. A passkey act on an intent (src/needs.rs
/// `intent_of`: Approve or Decline, BRIEF-stint-2026-11-02-approve-into-fold and its addendum 1) carries the intent's id and its
/// verdict for the viewer's script (viewer/sign.js), which runs the ceremony in the page. With no script, where the fold links its
/// sign page, the form GETs that page (its `#i-<intent>` kept, as a GET form keeps the action's fragment).
///
/// Notifications on this device (`push`/`subscribe`, `push`/`unsubscribe`: src/needs.rs `PUSH_ACTS`, BRIEF addendum 2) are the
/// script's too, as only a page can ask for a push subscription: they carry their call as `push`, and with no script do nothing.
///
/// A form is named by the fold's title when it is the fold's one act, else by its own label; a verdict on an intent, always by its
/// verdict, recipient and words (needs.rs `control_name`).
fn act_form(node: &Value, act: &Value, path: &[String], key: &str, one: bool) -> Value {
    let cap = js::string(get(act, "cap"));
    let intent = crate::needs::intent_of(act);
    // a verdict on an intent has one name wherever it is drawn, made here from what it signs and nothing else: its verdict's label,
    // whom it goes to and its words (needs.rs `control_name`), never the act's own label or a title beside it; the viewer requires
    // that exact name of the live record when it is pressed (viewer/sign.js `pressed`). Codex HOLD on fold-core#70 at 84fa601 and
    // REFUSE at f157c8b: a name that only ended with the words could be led by a lure, the other verdict or another recipient.
    let bound = intent.as_ref().and_then(|_| crate::needs::control_name(act));
    let says = bound.as_ref().and_then(|_| get(act, "says")).and_then(Value::as_str);
    let label = match &bound {
        Some(n) => Some(Value::String(n.clone())),
        None => get(act, "label").cloned(),
    };
    let passkey = matches!(cap.trim(), "webauthn" | "approve") && (truthy(get(node, "href")) || intent.is_some());
    let push = (cap.trim() == "push")
        .then(|| js::string(get(act, "call")))
        .filter(|c| crate::needs::PUSH_ACTS.iter().any(|(p, _)| p == c));
    let (method, action, fields) = if push.is_some() {
        ("get", "".into(), vec![])
    } else if passkey {
        ("get", present(safe_url(get(node, "href"))).cloned().unwrap_or_else(|| "".into()), vec![])
    } else {
        let mut f = vec![json!([TOKEN_FIELD, ""]), json!(["cap", cap]), json!(["call", js::string(get(act, "call"))])];
        match present(get(act, "args")) {
            None => {}
            Some(Value::Object(m)) => f.extend(m.iter().map(|(k, v)| json!([format!("args.{k}"), field(v)]))),
            Some(v) => f.push(json!(["args", field(v)])),
        }
        ("post", format!("act/{}", act_id(path, key)).into(), f)
    };
    // an intent's verdict is named by its own words even as its fold's one act, never by the fold's title
    let name = if one && says.is_none() { present(get(node, "title")).or(label.as_ref()).cloned() } else { label.clone() };
    // A typed field (src/act.rs `Input`), its text box before the button: named by its own label, posted as `args.<field>`.
    let mut kids = vec![];
    if let (false, Some(i)) = (passkey, crate::act::input_of(act)) {
        let named = present(act.get("input").and_then(|i| i.get("label"))).cloned().or(label.clone());
        kids.push(json!({ "role": "textbox", "name": named, "field": format!("args.{}", i.field), "maxlength": i.maxlength }));
    }
    kids.push(obj(vec![("role", Some("button".into())), ("name", label), ("cls", Some("act".into()))]));
    obj(vec![
        ("role", Some("form".into())),
        ("name", name),
        ("cls", Some("act".into())),
        ("method", Some(method.into())),
        ("action", Some(action)),
        ("intent", intent.as_ref().map(|(id, _)| id.clone().into())),
        ("call", intent.as_ref().map(|(_, call)| (*call).into())),
        // the words this verdict signs, as shown (needs.rs `item`: the intent record's), which the viewer checks against the live
        // record when it is pressed (index.html), so a control never signs other words than it shows
        ("says", intent.as_ref().and_then(|_| get(act, "says")).filter(|v| v.is_string()).cloned()),
        // whom it goes to and its seal, for html.rs to check the form again and then leave out (Consolidator ruling on fold-core#70
        // at 4019b92: the seal): no HTML, DOM or spoken text carries either, and a tree handed in without the seal draws no verdict
        ("to", bound.as_ref().and_then(|_| get(act, "to")).filter(|v| v.is_string()).cloned()),
        ("seal", bound.as_ref().and_then(|_| get(act, "seal")).filter(|v| v.is_string()).cloned()),
        ("push", push.map(Into::into)),
        ("fields", (!fields.is_empty()).then(|| fields.into())),
        ("children", Some(kids.into())),
    ])
}

/// A row's own passkey verdicts (lib.rs `Kid::acts`: Approve and Decline on the intent the row is), as the same forms its fold
/// shows ([`act_form`]: `data-intent` and `data-call`, taken by the viewer's script, sign.js), so the row signs or declines where
/// it is listed, with no step into the fold first (Bobby 2026-12-20, Basis Needs you: "action should always be embedded"). Each is
/// named as act_form names every verdict on an intent, from what it signs alone ("Sign with passkey: To <seat>: “<text>”",
/// needs.rs `control_name`), never the row's title, so the control says the whole decision where it is pressed (Codex HOLD on
/// fold-core#70 at ba714ab; REFUSE at f157c8b: the row's title was the document's). A verdict with no words to sign is not shown here.
/// Only an intent's own verdicts: any other act stays in its fold.
fn row_acts(kid: &Value, path: &[String], id: &str) -> Vec<Value> {
    let mut at = path.to_vec();
    at.push(id.to_string());
    concat(get(kid, "acts"))
        .into_iter()
        .filter(crate::needs::signs)
        .map(|a| {
            let key = js::string(get(&a, "call")).trim().to_string();
            act_form(kid, &a, &at, &key, false)
        })
        .collect()
}

/// The id of a fold's one status line, where `fold serve` says what an act did (S2 brief §2-3).
pub const STATUS_ID: &str = "did";

/// An arg as a field's value: a string as it is, anything else as its JSON.
fn field(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// fold-ax.js `axOf(node, path, href, mode)`. `clock`'s local zone is the machine's, where JS's `toLocaleString` reads the time.
///
/// Where fold-core leaves home's fold-ax.js (goldens/REV), on purpose: an act is a form (`act_form`); and a fold with no way back
/// of its own still has one (BRIEF-basis-forms-push-signing-2026-10-31 §5). A missing fold, a failed one (`failed`: why its data
/// could not be read) and a root with nothing in it each show the path (to the root, at least), one line saying what was asked
/// for and why there is nothing, and, off the root, a link back to it.
pub fn ax_of(node: Option<&Value>, path: &[String], href: Href, mode: &str, clock: &Clock) -> Value {
    let slides = mode == "slides";
    let Some(node) = node.filter(|n| truthy(Some(n))) else {
        let asked = if path.is_empty() { ROOT.to_string() } else { path.join(" › ") };
        let rows: Vec<Value> =
            [Some(said(format!("You asked for {asked}, and no fold has that path.").into())), to_root(path, None, href, mode)]
                .into_iter()
                .flatten()
                .collect();
        let mut children: Vec<Value> = path_nav(path, None, href, mode, true).into_iter().collect();
        children.push(json!({ "role": "heading", "name": "Nothing here", "focus": true }));
        children.push(json!({ "role": "list", "name": "Nothing here", "cls": "rows", "children": rows }));
        return json!({ "role": "main", "children": children });
    };
    let trail = get(node, "trail");
    let kids = concat(get(node, "kids"));
    let title = get(node, "title").cloned();
    let steps: Vec<(&str, &str)> = if slides {
        [("prev", "Previous: "), ("next", "Next: ")].into_iter().filter(|(k, _)| truthy(get(node, k))).collect()
    } else {
        vec![]
    };

    let mut props = vec![];
    if truthy(get(node, "stale")) {
        props.push(prop(vec![json!({ "role": "text", "name": node["stale"] })], "prop stale"));
    }
    let failed = truthy(get(node, "failed"));
    if failed {
        props.push(said(node["failed"].clone()));
    }
    props.extend(concat(get(node, "text")).into_iter().map(said));
    let acts = acts_of(node);
    if !acts.is_empty() {
        let one = acts.len() == 1;
        let mut row: Vec<Value> = acts.iter().map(|(k, a)| act_form(node, a, path, k, one)).collect();
        row.push(json!({ "role": "status", "cls": "result", "id": STATUS_ID }));
        props.push(prop(row, "prop act"));
    }
    if truthy(safe_url(get(node, "href"))) {
        let name = present(get(node, "hrefLabel")).unwrap_or(&node["href"]).clone();
        props.push(prop(vec![json!({ "role": "link", "name": name, "href": node["href"] })], "prop"));
    }
    for k in ["health", "checked"] {
        if truthy(get(node, k)) {
            props.push(said(node[k].clone()));
        }
    }

    let mut tail = vec![];
    for (k, say) in steps {
        let step = &node[k];
        let name = format!("{say}{}", js::string(get(step, "title")));
        let to = at(&js::string(get(step, "id")));
        tail.push(prop(vec![json!({ "role": "link", "name": name, "href": href(&to, mode) })], "prop step"));
    }
    if slides {
        tail.push(said("Arrows change slide; h goes back out.".into()));
    }
    if truthy(get(node, "present")) {
        let (name, other) = if slides { ("Show as folds", "folds") } else { ("Show as slides", "slides") };
        tail.push(prop(vec![json!({ "role": "link", "name": name, "href": href(path, other) })], "prop"));
    }
    if truthy(get(node, "updated")) {
        let from = present(get(node, "source")).map_or_else(|| "its writer".to_string(), |v| js::string(Some(v)));
        let when = match &node["updated"] {
            Value::String(s) => js::medium(s, clock),
            _ => "Invalid Date".into(),
        };
        tail.push(prop(vec![json!({ "role": "text", "name": format!("Data from {from}, {when}") })], "prop when"));
    }
    // The named query that made this fold (BRIEF-stint-2026-11-03-basis-live-folds Addendum 1), linked to its text when it says where.
    if let Some(m) = get(node, "madeBy").filter(|m| present(get(m, "query")).is_some()) {
        let q = js::string(get(m, "query"));
        let name = match present(get(m, "version")) {
            Some(v) => format!("Made by {q}, version {}", js::string(Some(v))),
            None => format!("Made by {q}"),
        };
        let row = match present(safe_url(get(m, "href"))) {
            Some(h) => json!({ "role": "link", "name": name, "href": h }),
            None => json!({ "role": "text", "name": name }),
        };
        tail.push(prop(vec![row], "prop made"));
    }

    let objs = kids.iter().enumerate().map(|(i, k)| {
        let id = js::string(get(k, "id"));
        let to = present(safe_url(get(k, "href"))).cloned().unwrap_or_else(|| {
            let mut p = path.to_vec();
            p.push(id.clone());
            href(&p, mode).into()
        });
        let enter = format!("⏎ go in to {}", js::string(get(k, "title")));
        let mut row = vec![
            json!({ "role": "decoration", "cls": "n", "name": (i + 1).to_string() }),
            obj(vec![
                ("role", Some("link".into())),
                ("name", get(k, "title").cloned()),
                ("href", Some(to)),
                ("description", get(k, "hint").cloned()),
            ]),
            json!({ "role": "decoration", "cls": "go", "name": "›" }),
            json!({ "role": "decoration", "cls": "enter", "name": enter }),
        ];
        row.extend(row_acts(k, path, &id));
        json!({ "role": "listitem", "index": i, "cls": "obj", "children": row })
    });

    let list_name = format!("{}{}", if slides { "Points of " } else { "" }, js::string(title.as_ref()));
    // A root with nothing in it says so; a failed fold has said why, and both keep the way back.
    let empty = path.is_empty() && props.is_empty() && kids.is_empty();
    if empty {
        props.push(said("There is nothing in this document yet.".into()));
    }
    let lost = failed || empty;
    props.extend(to_root(path, trail, href, mode).filter(|_| lost));
    let mut children: Vec<Value> = path_nav(path, trail, href, mode, lost).into_iter().collect();
    children.push(obj(vec![("role", Some("heading".into())), ("name", title), ("focus", Some(true.into()))]));
    let rows: Vec<Value> = props.into_iter().chain(objs).chain(tail).collect();
    children.push(json!({ "role": "list", "name": list_name, "cls": "rows", "children": rows }));
    let mut main = Map::new();
    main.insert("role".into(), "main".into());
    if slides {
        main.insert("cls".into(), "slide".into());
    }
    main.insert("children".into(), children.into());
    Value::Object(main)
}

/// walk.ts `spoken`: every name and description in the tree, in order, decorations left out (assistive tech never sees them).
pub fn spoken(ax: &Value) -> Vec<String> {
    if get(ax, "role").and_then(Value::as_str) == Some("decoration") {
        return vec![];
    }
    let mut out = vec![];
    for k in ["name", "description"] {
        if truthy(get(ax, k)) {
            out.push(js::string(get(ax, k)));
        }
    }
    for c in concat(get(ax, "children")) {
        out.extend(spoken(&c));
    }
    out
}
