//! Real paths (BRIEF-fold-render-anywhere-2026-10-30, items 2 and 3; slice 2): every fold of a document as a whole page of its
//! own at `<base><segment>/…/`, written ahead (a host such as fold-serve writes each to its file), that works with JS off.
//!
//! - The page's `<title>` names the fold and its path.
//! - Every move between folds is a plain `<a href>` to a real path, in the same tab; only links off the fold open a new one.
//! - Focus moves only when you move: every such link ends in `#<id>`, and a browser focuses a fragment's target as it loads,
//!   with no script. Going in, the target is the fold's `<h1>` (focusable, `tabindex=-1`), so a screen reader starts at where
//!   you are; going back up the path, it is the row you came from. A page opened from nowhere moves no focus (lone's
//!   LONE_COGA_FOCUS_THEFT: `autofocus` would, without the reader asking).
//! - The `<h1>` and each child row have the HTML `id` of their path under the document (id.rs `html_id`, so `#<id>` needs no
//!   escaping), an element id derived from the path for convenience and never read as the data's identity. A row is the RDFa
//!   subject, a `schema:WebPageElement` whose `schema:about` is the IRI of the thing it shows (id.rs `haecceity`, brief item 20).
//! - A fold that presents as slides has a second page, `<base><segment>/…/@slides/`: `@` is always escaped in a segment
//!   (id.rs `segment_of`), so that step can never be a fold's.
//!
//! The tree is ax.rs's, given real-path links; the HTML is html.rs's, so a page's `<main>` is the fold's tree as toDom derives it.

use serde_json::{json, Value};

use crate::act::fixity;
use crate::ax::{act_id, acts_of, at, ax_of};
use crate::html::{attr, html, text};
use crate::id::{haecceity, html_id, segment_of};
use crate::js::Clock;

/// Where the pages are served from, when the host does not say.
pub const BASE: &str = "/fold/";

/// The last step of a fold's slides page.
pub const SLIDES: &str = "@slides";

/// The real path of a fold (`mode` "folds" or "slides"): each id one segment, as id.rs encodes it.
pub fn href(base: &str, path: &[String], mode: &str) -> String {
    let mut s = base.to_string();
    for p in path {
        s.push_str(&segment_of(p));
        s.push('/');
    }
    if mode == "slides" {
        s.push_str(SLIDES);
        s.push('/');
    }
    s
}

/// A step the site names its own files with: `@slides` and `index.html` at any depth (a step named `index.html` becomes a
/// directory where its parent fold's page file goes), `_acts.json` at the top. Compared ignoring ASCII case, because a Mac's
/// filesystem folds case: `@SLIDES` is the same file as `@slides`.
fn reserved(i: usize, p: &str) -> bool {
    p.eq_ignore_ascii_case(SLIDES) || p.eq_ignore_ascii_case("index.html") || (i == 0 && p.eq_ignore_ascii_case(ACTS))
}

/// The page's file under the site's directory: the href's segments as a static server decodes them, so each is the id itself.
/// An id no file name can hold (empty, `.`, `..`, or holding `/` or NUL) is refused, never written; so is one the site names its
/// own files with (`@slides`, a fold's slides page; `index.html`, a page file; `_acts.json` at the top, the act map), in any
/// ASCII case, which a page would be written over (see `reserved`).
pub fn file(path: &[String], mode: &str) -> Result<String, String> {
    let mut f = String::new();
    for (i, p) in path.iter().enumerate() {
        if p.is_empty() || p == "." || p == ".." || p.contains(['/', '\0']) || reserved(i, p) {
            return Err(format!("page: no file can hold the step {p:?}"));
        }
        f.push_str(p);
        f.push('/');
    }
    if mode == "slides" {
        f.push_str(SLIDES);
        f.push('/');
    }
    f.push_str("index.html");
    Ok(f)
}

/// The path under the document, as it stands in a haecceity.
fn under(path: &[String]) -> String {
    path.iter().map(|p| segment_of(p)).collect::<Vec<_>>().join("/")
}

/// The tree as a page shows it: links into the fold are `local` (same tab), the heading has the fold's id, and each child row
/// carries its id and haecceity. No link pings: with no fold sink deployed, every followed link would POST into a 405 (Bobby
/// 10ee9ea8); `ping` comes back only when a sink is deployed for a real write.
fn mark(ax: &mut Value, base: &str, own: &str, rows: &[(String, String)]) {
    let Some(o) = ax.as_object_mut() else { return };
    let role = o.get("role").and_then(Value::as_str).unwrap_or("").to_string();
    if role == "link" && o.get("href").and_then(Value::as_str).is_some_and(|h| h.starts_with(base)) {
        o.insert("local".into(), true.into());
    }
    // An act's form posts under the viewer's mount, wherever the page sits below it.
    if role == "form" {
        if let Some(a) = o.get("action").and_then(Value::as_str).filter(|a| a.starts_with("act/")) {
            let a = format!("{base}{a}");
            o.insert("action".into(), a.into());
        }
    }
    if role == "heading" {
        o.insert("id".into(), own.into());
    }
    if role == "listitem" {
        if let Some((id, iri)) = o.get("index").and_then(Value::as_u64).and_then(|i| rows.get(i as usize)) {
            o.insert("id".into(), id.clone().into());
            o.insert("haecceity".into(), iri.clone().into());
        }
    }
    if let Some(Value::Array(cs)) = o.get_mut("children") {
        for c in cs {
            mark(c, base, own, rows);
        }
    }
}

/// The names in a tree's path (its navigation's links), root first.
fn trail(ax: &Value) -> Vec<String> {
    fn links(v: &Value, out: &mut Vec<String>) {
        if v["role"] == "link" {
            out.extend(v["name"].as_str().map(str::to_string));
        }
        for c in v["children"].as_array().into_iter().flatten() {
            links(c, out);
        }
    }
    let mut out = vec![];
    for c in ax["children"].as_array().into_iter().flatten().filter(|c| c["role"] == "navigation") {
        links(c, &mut out);
    }
    out
}

/// The page's title: the fold's name, then the path it is in.
pub fn title(ax: &Value) -> String {
    let h = ax["children"].as_array().into_iter().flatten().find(|c| c["role"] == "heading");
    let name = h.and_then(|h| h["name"].as_str()).unwrap_or("").to_string();
    let path = trail(ax);
    if path.is_empty() {
        name
    } else {
        format!("{name} — {}", path.join(" / "))
    }
}

/// One fold's whole page, from its (marked) tree: or why toDom would refuse the tree. `base` is the viewer's, whose stylesheet,
/// Home Screen manifest (viewer/manifest.webmanifest) and Basis icons the page links, as viewer/index.html does. The app
/// is Basis and fold is its engine, so the Home Screen title is Basis (Bobby dd019b77).
pub fn page(tree: &Value, base: &str) -> Result<String, String> {
    let main = html(tree)?;
    let b = attr(base);
    Ok(format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"generator\" content=\"fold-core\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta name=\"color-scheme\" content=\"light dark\">\n\
         <title>{}</title>\n<link rel=\"stylesheet\" href=\"{b}fold.css\">\n<link rel=\"manifest\" href=\"{b}manifest.webmanifest\">\n\
         <link rel=\"icon\" href=\"{b}favicon.svg\" type=\"image/svg+xml\">\n<link rel=\"apple-touch-icon\" href=\"{b}apple-touch-icon.png\">\n\
         <meta name=\"apple-mobile-web-app-title\" content=\"Basis\">\n\
         </head>\n<body>\n{main}\n</body>\n</html>\n",
        text(&title(tree))
    ))
}

/// The act map's file under the site's directory (S2 brief §2): never served, as no `_`-name is (serve.rs).
pub const ACTS: &str = "_acts.json";

/// Every act of a folded document by its act id (ax.rs `act_id`): `{item, cap, call, args, fixity}` and its `input` when it has
/// one (src/act.rs `Input`), `item` the fold's id. `fold
/// serve` reads the act a form posts to from here, never from the form, and checks a token's fixity against it.
pub fn acts(nodes: &[(String, Value)]) -> Value {
    let mut m = serde_json::Map::new();
    for (id, node) in nodes {
        let path = at(id);
        for (key, a) in acts_of(node) {
            let mut row = json!({ "item": id, "cap": a["cap"], "call": a["call"], "args": a["args"], "fixity": fixity(id, &a) });
            if let Some(i) = a.get("input") {
                row["input"] = i.clone();
            }
            m.insert(act_id(&path, &key), row);
        }
    }
    Value::Object(m)
}

/// The page of a fold that is not there (ax.rs `ax_of` with no node): what `fold serve` answers when an act's fold has gone.
pub fn missing(path: &[String], base: &str) -> Result<String, String> {
    let link = |p: &[String], m: &str| href(base, p, m);
    page(&ax_of(None, path, &link, "folds", &Clock::new(None, None)), base)
}

/// Every page of a folded document (`nodes`, fold's `[[id, node], …]`), in its order: a fold's page, then its slides page if it
/// presents. Each is `{id, mode, href, file, html}`, or `{id, mode, href, error}` for one that cannot be written. Last comes the
/// act map, `{id: "_acts", mode: "acts", href, file: "_acts.json", json}` ([`acts`]), from the same nodes, so the pages and the
/// acts they post to cannot disagree; a host writes its `json` as it writes a page's `html`.
pub fn site(nodes: &[(String, Value)], source: &str, base: &str, clock: &Clock) -> Vec<Value> {
    // a static page has no live list and runs no signing script, so it offers no verdict on an intent, whatever the nodes carry
    // (needs.rs `unsigned`; Codex REFUSE on fold-core#70 at f157c8b: site took folded nodes as they came)
    let nodes: Vec<(String, Value)> = nodes.iter().map(|(id, n)| (id.clone(), crate::needs::unsigned(n))).collect();
    let nodes = &nodes[..];
    let presents = |n: &Value| n.get("present").is_some_and(|p| !p.is_null());
    let folds: std::collections::HashMap<Vec<String>, &Value> = nodes.iter().map(|(id, n)| (at(id), n)).collect();
    let decks: std::collections::HashSet<Vec<String>> = nodes.iter().filter(|(_, n)| presents(n)).map(|(id, _)| at(id)).collect();
    // As slides, a link goes to a fold's slides page where it has one (it presents), else to the fold's page; at its heading.
    let page_of = |p: &[String], m: &str| href(base, p, if decks.contains(p) { m } else { "folds" });
    let link = |p: &[String], m: &str| format!("{}#{}", page_of(p, m), html_id(source, &under(p)));
    let mut out = vec![];
    for (id, node) in nodes {
        let path = at(id);
        let rows: Vec<(String, String)> = node["kids"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|k| {
                let mut p = path.clone();
                p.push(k["id"].as_str().unwrap_or("").to_string());
                let u = under(&p);
                (html_id(source, &u), haecceity(source, &u))
            })
            .collect();
        for mode in ["folds", "slides"].into_iter().filter(|m| *m == "folds" || presents(node)) {
            let mut tree = ax_of(Some(node), &path, &link, mode, clock);
            // Back up the path, each step lands on the row it was left by, where that fold lists it; else on its heading.
            let nav = tree.pointer("/children/0/role").is_some_and(|r| r == "navigation");
            if let Some(Value::Array(steps)) = tree.pointer_mut("/children/0/children/0/children").filter(|_| nav) {
                // (An empty root's one step is the root itself: its link stays, to the root's heading.)
                for (i, li) in steps.iter_mut().enumerate().take(path.len()) {
                    if let Some(a) = li.pointer_mut("/children/0").filter(|a| a["role"] == "link") {
                        let up = &path[..i];
                        let lists = folds.get(up).is_some_and(|n| n["kids"].as_array().into_iter().flatten().any(|k| k["id"] == path[i]));
                        let at = if lists { under(&path[..=i]) } else { html_id(source, &under(up)) };
                        a["href"] = format!("{}#{at}", page_of(up, mode)).into();
                    }
                }
            }
            mark(&mut tree, base, &html_id(source, &under(&path)), &rows);
            let made = file(&path, mode).and_then(|f| Ok((f, page(&tree, base)?)));
            out.push(match made {
                Ok((f, h)) => json!({ "id": id, "mode": mode, "href": href(base, &path, mode), "file": f, "html": h }),
                Err(e) => json!({ "id": id, "mode": mode, "href": href(base, &path, mode), "error": e }),
            });
        }
    }
    let map = serde_json::to_string_pretty(&acts(nodes)).unwrap_or_default() + "\n";
    out.push(json!({ "id": "_acts", "mode": "acts", "href": format!("{base}{ACTS}"), "file": ACTS, "json": map }));
    out
}
