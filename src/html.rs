//! fold-dom.js `toDom`, as text: one fold's accessibility tree (ax.rs) as the HTML of its `<main>`, so a server, the browser's
//! WASM and a native host all write the same bytes for one fold (BRIEF-fold-render-anywhere-2026-10-30, slice 1).
//!
//! The same one-role-one-element table and the same refusals as toDom: an unknown role, a role that needs a name without
//! one, a main that is not its path, heading and one list, a list holding anything but rows. Attributes are written in the
//! order toDom sets them, so a DOM's `outerHTML` of toDom's element reads as this does; text and attribute values are
//! escaped as the HTML serializer escapes them (and `<`, `>` in attributes too, as current browsers do).

use serde_json::Value;

use crate::js;

/// Each role's one element (fold-dom.js ELEMENT).
pub fn element(role: &str) -> Option<&'static str> {
    Some(match role {
        "main" => "main",
        "navigation" => "nav",
        "heading" => "h1",
        "list" => "ol",
        "listitem" => "li",
        "link" => "a",
        "button" => "button",
        "form" => "form",
        "textbox" => "textarea",
        "status" | "text" | "decoration" => "span",
        _ => return None,
    })
}

/// The roles that refuse to render without a name (fold-dom.js NEEDS_NAME).
pub const NEEDS_NAME: [&str; 7] = ["navigation", "heading", "list", "link", "button", "form", "textbox"];

/// What a fold's main may hold, in order: the path (its scope, as links), its heading, its one list.
pub const MAIN_ROLES: [&str; 3] = ["navigation", "heading", "list"];

fn get<'a>(o: &'a Value, k: &str) -> Option<&'a Value> {
    o.as_object().and_then(|m| m.get(k))
}

/// JS truthiness of a property.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(x)) => !x.is_empty(),
        Some(_) => true,
    }
}

fn role(ax: &Value) -> String {
    js::string(get(ax, "role"))
}

fn children(ax: &Value) -> &[Value] {
    get(ax, "children").and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

pub(crate) fn text(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '\u{a0}' => o.push_str("&nbsp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            c => o.push(c),
        }
    }
    o
}

pub(crate) fn attr(s: &str) -> String {
    text(s).replace('"', "&quot;")
}

struct El {
    tag: &'static str,
    attrs: Vec<(&'static str, String)>,
    body: String,
}

impl El {
    fn write(&self) -> String {
        let attrs: String = self.attrs.iter().map(|(k, v)| format!(" {k}=\"{}\"", attr(v))).collect();
        format!("<{t}{attrs}>{}</{t}>", self.body, t = self.tag)
    }
}

/// Whether `ax` is a form for a verdict on an intent (it has any of ax.rs act_form's `intent`, `call`, `says`, `to` or `seal`) that
/// this instance did not seal: its seal missing, forged or another verdict's, or its name or its button's not the one name its
/// verdict, recipient and words make (needs.rs `control_name`). Such a form is not drawn: a tree handed in from outside offers no
/// verdict (Consolidator ruling on fold-core#70 at 4019b92: the seal). A sealed one is drawn with neither its `to` nor its seal.
fn unsealed(ax: &Value) -> bool {
    if role(ax) != "form" || !["intent", "call", "says", "to", "seal"].iter().any(|k| get(ax, k).is_some_and(|v| !v.is_null())) {
        return false;
    }
    let s = |k: &str| get(ax, k).and_then(Value::as_str);
    let (Some(id), Some(call), Some(to), Some(says), Some(seal)) = (s("intent"), s("call"), s("to"), s("says"), s("seal")) else {
        return true;
    };
    let Some((c, a)) = crate::needs::endpoints(id, call) else { return true };
    let act = serde_json::json!({ "cap": "webauthn", "call": call, "args": { "challenge": c, "assertion": a }, "to": to, "says": says });
    let Some(want) = crate::needs::control_name(&act) else { return true };
    let named = |v: &Value| get(v, "name").and_then(Value::as_str) == Some(want.as_str());
    let buttons = children(ax).iter().all(|b| role(b) != "button" || named(b));
    !(crate::needs::sealed(id, call, to, says, seal) && named(ax) && buttons)
}

/// One node and what its parent appends after it (a link's hint).
fn node(ax: &Value, n: &mut usize, row: Option<&str>) -> Result<(El, Option<String>), String> {
    let r = role(ax);
    let tag = element(&r).ok_or_else(|| format!("fold-ax: no element for role \"{r}\""))?;
    let name = get(ax, "name").filter(|v| !v.is_null()).map(|v| js::string(Some(v)));
    if NEEDS_NAME.contains(&r.as_str()) && name.as_deref().unwrap_or("").trim().is_empty() {
        return Err(format!("fold-ax: a {r} needs a name"));
    }
    // a verdict's form this instance did not seal is not drawn ([`unsealed`])
    let kids: Vec<&Value> = children(ax).iter().filter(|c| !unsealed(c)).collect();
    let roles: Vec<String> = kids.iter().map(|c| role(c)).collect();
    if r == "main" {
        let shape: Vec<&str> = roles.iter().map(String::as_str).filter(|x| *x != "navigation").collect();
        if shape != ["heading", "list"] || roles.iter().any(|x| !MAIN_ROLES.contains(&x.as_str())) {
            return Err(format!("fold-ax: a fold is its heading and one list, not {}", roles.join(", ")));
        }
    }
    let mut e = El { tag, attrs: vec![], body: String::new() };
    // A node's own id, as a page writes it (page.rs): its path under the document, an element id and never the data's identity.
    // A row is the RDFa subject, a WebPageElement whose schema:about is the IRI of the thing it shows (brief item 20): the element
    // presents that thing, it is not it. The about is an empty span's `resource`, since the row's own link goes to a page, not to
    // the thing, and a body <link> is one lone reads as a nameless link.
    let id = get(ax, "id").and_then(Value::as_str).filter(|x| !x.is_empty());
    if let Some(id) = id {
        e.attrs.push(("id", id.to_string()));
    }
    if truthy(get(ax, "haecceity")) {
        if let Some(id) = id {
            e.attrs.push(("resource", format!("#{id}")));
        }
        e.attrs.push(("typeof", "schema:WebPageElement".into()));
        e.body.push_str(&format!("<span property=\"schema:about\" resource=\"{}\"></span>", attr(&js::string(get(ax, "haecceity")))));
    }
    if truthy(get(ax, "cls")) {
        e.attrs.push(("class", js::string(get(ax, "cls"))));
    }
    if r == "decoration" {
        e.attrs.push(("aria-hidden", "true".into()));
    }
    if r == "list" && roles.iter().any(|x| x != "listitem") {
        return Err(format!("fold-ax: a list holds rows, not {}", roles.join(", ")));
    }
    let named = name.clone().unwrap_or_default();
    if r == "list" {
        // WebKit drops list semantics under list-style:none without it.
        e.attrs.push(("role", "list".into()));
        e.attrs.push(("aria-label", named.clone()));
    }
    if r == "navigation" {
        e.attrs.push(("aria-label", named.clone()));
    }
    // An act (ax.rs act_form): named, so it is a form landmark; its cap, call and args ride as hidden fields, ahead of its button.
    if r == "form" {
        e.attrs.push(("aria-label", named.clone()));
        e.attrs.push(("method", js::string(get(ax, "method"))));
        e.attrs.push(("action", js::string(get(ax, "action"))));
        // an act on an intent (ax.rs act_form), which the viewer's script takes: its id and call
        if let (Some(i), Some(c)) = (get(ax, "intent").and_then(Value::as_str), get(ax, "call").and_then(Value::as_str)) {
            e.attrs.push(("data-intent", i.to_string()));
            e.attrs.push(("data-call", c.to_string()));
            // the words it signs, as shown: checked against the live record when it is pressed (index.html)
            if let Some(w) = get(ax, "says").and_then(Value::as_str) {
                e.attrs.push(("data-says", w.to_string()));
            }
        }
        // a notification act (ax.rs act_form): its call
        if let Some(p) = get(ax, "push").and_then(Value::as_str) {
            e.attrs.push(("data-push", p.to_string()));
        }
        for f in get(ax, "fields").and_then(Value::as_array).into_iter().flatten() {
            let (k, v) = (js::string(f.get(0)), js::string(f.get(1)));
            e.body.push_str(&format!("<input type=\"hidden\" name=\"{}\" value=\"{}\">", attr(&k), attr(&v)));
        }
    }
    // A comment's box (serve.rs's comment page): named by its label, posted as `field`, never prefilled (its name is not its text).
    if r == "textbox" {
        e.attrs.push(("aria-label", named.clone()));
        e.attrs.push(("name", js::string(get(ax, "field"))));
        e.attrs.push(("required", String::new()));
        if let Some(m) = get(ax, "maxlength").filter(|v| !v.is_null()) {
            e.attrs.push(("maxlength", js::string(Some(m))));
        }
    }
    if r == "heading" && truthy(get(ax, "focus")) {
        e.attrs.push(("tabindex", "-1".into()));
    }
    let href = get(ax, "href").and_then(Value::as_str);
    if r == "link" {
        e.attrs.push(("href", href.ok_or("fold-ax: a link needs an href")?.to_string()));
    }
    if r == "link" && truthy(get(ax, "ping")) {
        e.attrs.push(("ping", js::string(get(ax, "ping"))));
    }
    if r == "button" {
        // A button is only ever an act's, and submits its form.
        e.attrs.push(("type", "submit".into()));
    }
    if r == "status" {
        e.attrs.push(("role", "status".into()));
    }
    // Off-page links open a new tab: clax frames the page without allow-top-navigation, so a plain link there goes nowhere.
    // A link to another fold's page (`local`, page.rs) is a move within the fold, as a `#` one is.
    if r == "link" && !href.unwrap_or("").starts_with('#') && !truthy(get(ax, "local")) {
        e.attrs.push(("target", "_blank".into()));
        e.attrs.push(("rel", "noopener".into()));
    }
    if let Some(i) = get(ax, "index").filter(|v| !v.is_null()) {
        e.attrs.push(("data-i", js::string(Some(i))));
    }
    if truthy(get(ax, "name")) && kids.is_empty() && r != "list" && r != "navigation" && r != "textbox" {
        e.body.push_str(&text(&named));
    }
    for c in kids {
        let (x, hint) = node(c, n, id.or(row))?;
        e.body.push_str(&x.write());
        e.body.extend(hint);
    }
    let mut hint = None;
    if r == "link" && truthy(get(ax, "description")) {
        // The hint is read after the link's name, as its description, and shown under it.
        // In a row with an id, the hint's is that id's (`:` is escaped in every segment, so no row's id is one); else counted.
        let d = match row {
            Some(r) => format!("{r}:hint"),
            None => {
                *n += 1;
                format!("d{n}")
            }
        };
        hint = Some(format!("<span class=\"hint\" id=\"{}\">{}</span>", attr(&d), text(&js::string(get(ax, "description")))));
        e.attrs.push(("aria-describedby", d));
    }
    Ok((e, hint))
}

/// One fold's tree as its HTML, or why toDom would refuse it.
pub fn html(ax: &Value) -> Result<String, String> {
    if unsealed(ax) {
        return Err("fold-ax: a verdict's form this instance did not seal is not drawn".into());
    }
    let (e, hint) = node(ax, &mut 0, None)?;
    Ok(e.write() + &hint.unwrap_or_default())
}
