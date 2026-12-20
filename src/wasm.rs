//! The core as a WebAssembly module with a plain C ABI, so any JS runtime (bun, deno, a browser) loads it with
//! `WebAssembly.instantiate` and no generated glue (js/fold-core.ts is the loader).
//!
//!   alloc(len) -> ptr           the host writes its UTF-8 input there
//!   fold_json(ptr, len) -> u64  folds `{root, files, opts}` (the shape of goldens/<case>.input.json) and returns
//!                               (out_ptr << 32) | out_len: `[[id, node], ...]` in insertion order, or `{"error": "..."}`
//!   walk_json(ptr, len) -> u64  walks `{nodes, opts, facto?}` (goldens/walk/<case>.input.json): `{walk, verdict, facto?}`
//!   ax_json(ptr, len) -> u64    one fold's accessibility tree (fold-ax.js axOf) from `{node, path, mode, href, localTimeZone?}`
//!                               (`href` "walk" or "viewer", the links axOf is given in home; `node` null for a fold with no data)
//!   html_json(ptr, len) -> u64  one fold's HTML (fold-dom.js toDom, as text: src/html.rs) from its accessibility tree
//!                               (ax_json's output): `{"html": "<main>…"}`, or `{"error": "fold-ax: …"}` where toDom refuses
//!   site_json(ptr, len) -> u64  every fold of a folded document as a whole page at its real path (src/page.rs), from
//!                               `{nodes, source, base?, localTimeZone?}`: `[{id, mode, href, file, html | error}, ...]`
//!   needs_json(ptr, len) -> u64 a document with Needs you read live (src/needs.rs), from `{root, needs?, error?, now}`: the
//!                               root to fold, its sign items those of `needs` (fold serve's `needs.json`), first, as Approvals
//!   rotor_json(ptr, len) -> u64 the rotor and yank (src/rotor.rs) from `{op, tree, state?, at?, key?, opts?}`: op `init` (tree, at)
//!                               -> state, `key` (tree, state, key, opts) -> {state, effects, handled}, `kinds` (tree, state, opts)
//!                               -> [{kind, has}], `row` (tree, state) -> the cursor row or null
//!   dealloc(ptr, len)           frees either buffer
//!   seal_key(ptr, len) -> u32   this instance's seal key (src/needs.rs `set_key`): 32 random bytes the host makes at load, taken
//!                               once (1), else refused (0). Until it is given no verdict is drawn by any entry (Consolidator
//!                               ruling on fold-core#70 at 4019b92: the seal). The host frees the buffer; the key is never output.
//!
//! The exports are built for wasm32 only (a native build links src/native.rs's instead); the `*_text` entries are for both.
//!
//! `files` maps each `from` path to its text; a path not in it reads as missing, with fold.ts's ENOENT note.

use serde_json::{json, Value};

use crate::ax::{ax_of, link};
use crate::js::Clock;
use crate::rotor;
use crate::walk::{facto_body, verdict, walk, WalkOpts};
use crate::{fold, with_sources, FoldOpts};

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut b = Vec::<u8>::with_capacity(len.max(1));
    let p = b.as_mut_ptr();
    std::mem::forget(b);
    p
}

/// # Safety
/// `ptr` and `len` are a buffer this module returned (from `alloc`, or packed in a call's result), freed once.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
}

/// # Safety
/// `ptr` and `len` are bytes the host wrote into a buffer from `alloc(len)`; the host frees it.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn seal_key(ptr: *const u8, len: usize) -> u32 {
    crate::needs::set_key(std::slice::from_raw_parts(ptr, len)) as u32
}

fn json_call(input: &str, f: impl FnOnce(Value) -> Result<String, String>) -> String {
    serde_json::from_str(input)
        .map_err(|e| format!("input is not JSON: {e}"))
        .and_then(f)
        .unwrap_or_else(|e| json!({ "error": e }).to_string())
}

/// Folds one `{root, files, opts, overlay?}` JSON text into its fold list's JSON text. With `overlay` (`{needs?, error?, live?, now}`,
/// the viewer's live read) Needs you is read live in the same call (needs.rs `fold_live`); without it no verdict is drawn.
pub fn fold_text(input: &str) -> String {
    json_call(input, |case| {
        let opts: FoldOpts = match case.get("opts") {
            Some(o @ Value::Object(_)) => serde_json::from_value(o.clone()).map_err(|e| format!("opts: {e}"))?,
            _ => FoldOpts::default(),
        };
        let files = case.get("files").and_then(Value::as_object).cloned().unwrap_or_default();
        let read = |p: &str| files.get(p).and_then(Value::as_str).map(str::to_string);
        let root = case.get("root").ok_or("no root")?;
        let folds = match case.get("overlay") {
            Some(live) => crate::needs::fold_live(&with_sources(root, &read), live, &opts)?,
            None => fold(&with_sources(root, &read), &opts),
        };
        serde_json::to_string(&folds).map_err(|e| e.to_string())
    })
}

/// Walks one `{nodes, opts, facto?}` JSON text: `nodes` is the fold collection as `[[id, node], ...]` (or an `{id: node}`
/// object), `opts` the walk's (budgets.json's `budgets`, the machine's zone), `facto` `{artifact, at, rev}` for its Observations.
pub fn walk_text(input: &str) -> String {
    json_call(input, |case| {
        let nodes: Vec<(String, Value)> = match case.get("nodes") {
            Some(Value::Array(a)) => serde_json::from_value(Value::Array(a.clone())).map_err(|e| format!("nodes: {e}"))?,
            Some(Value::Object(m)) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            _ => return Err("no nodes".into()),
        };
        let opts: WalkOpts = serde_json::from_value(case.get("opts").cloned().unwrap_or(Value::Null)).map_err(|e| format!("opts: {e}"))?;
        let r = walk(&nodes, &opts)?;
        let mut out = json!({ "walk": r, "verdict": verdict(&r) });
        if let Some(f) = case.get("facto").filter(|f| f.is_object()) {
            let s = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("");
            out["facto"] = facto_body(s("artifact"), s("at"), s("rev"), &r);
        }
        serde_json::to_string(&out).map_err(|e| e.to_string())
    })
}

/// One fold's accessibility tree, from `{node, path, mode, href, localTimeZone?}`.
pub fn ax_text(input: &str) -> String {
    json_call(input, |case| {
        let path: Vec<String> = serde_json::from_value(case.get("path").cloned().unwrap_or(json!([]))).map_err(|e| format!("path: {e}"))?;
        let mode = case.get("mode").and_then(Value::as_str).unwrap_or("folds");
        let style = case.get("href").and_then(Value::as_str).unwrap_or("walk");
        let href = link(style).ok_or_else(|| format!("href: {style} is not walk or viewer"))?;
        let clock = Clock::new(None, case.get("localTimeZone").and_then(Value::as_str));
        let tree = ax_of(case.get("node"), &path, &href, mode, &clock);
        serde_json::to_string(&tree).map_err(|e| e.to_string())
    })
}

/// A document with Needs you read live (src/needs.rs `overlay_case`), from `{root, needs?, error?, now}`: the overlaid root, to
/// read. Folded raw it draws none of its verdicts: `fold_text` with `overlay` draws them.
pub fn needs_text(input: &str) -> String {
    json_call(input, |case| serde_json::to_string(&crate::needs::overlay_case(&case)?).map_err(|e| e.to_string()))
}

/// One fold's HTML, from its accessibility tree: `{"html": ...}`.
pub fn html_text(input: &str) -> String {
    json_call(input, |ax| Ok(json!({ "html": crate::html::html(&ax)? }).to_string()))
}

/// Every fold's page, from `{nodes, source, base?, localTimeZone?}`: `nodes` as walk_json takes them, `source` the document's
/// name (the root of each haecceity), `base` where the pages are served from (page.rs BASE when not given).
pub fn site_text(input: &str) -> String {
    json_call(input, |case| {
        let nodes: Vec<(String, Value)> = match case.get("nodes") {
            Some(Value::Array(a)) => serde_json::from_value(Value::Array(a.clone())).map_err(|e| format!("nodes: {e}"))?,
            Some(Value::Object(m)) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            _ => return Err("no nodes".into()),
        };
        let source = case.get("source").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or("no source: a document is named")?;
        let base = case.get("base").and_then(Value::as_str).unwrap_or(crate::page::BASE);
        if !base.starts_with('/') || !base.ends_with('/') {
            return Err(format!("base: {base} is not a path from / to a /"));
        }
        let clock = Clock::new(None, case.get("localTimeZone").and_then(Value::as_str));
        serde_json::to_string(&crate::page::site(&nodes, source, base, &clock)).map_err(|e| e.to_string())
    })
}

/// The rotor and yank, from `{op, tree, state?, at?, key?, opts?}`.
pub fn rotor_text(input: &str) -> String {
    json_call(input, |case| {
        let get = |k: &str| case.get(k).cloned().unwrap_or(Value::Null);
        let tree: rotor::Node = serde_json::from_value(get("tree")).map_err(|e| format!("tree: {e}"))?;
        let state = || -> Result<rotor::State, String> { serde_json::from_value(get("state")).map_err(|e| format!("state: {e}")) };
        let opts: rotor::Opts = match get("opts") {
            Value::Null => rotor::Opts::default(),
            o => serde_json::from_value(o).map_err(|e| format!("opts: {e}"))?,
        };
        let out = match case.get("op").and_then(Value::as_str) {
            Some("init") => json!(rotor::init(&tree, serde_json::from_value(get("at")).unwrap_or_default())),
            Some("key") => json!(rotor::key(&tree, &state()?, get("key").as_str().ok_or("no key")?, &opts)),
            Some("kinds") => json!(rotor::kinds(&tree, &state()?, &opts)
                .into_iter()
                .map(|(kind, has)| json!({ "kind": kind, "has": has }))
                .collect::<Vec<_>>()),
            Some("row") => json!(rotor::row(&tree, &state()?)),
            op => return Err(format!("op: {op:?} is not init, key, kinds or row")),
        };
        serde_json::to_string(&out).map_err(|e| e.to_string())
    })
}

#[cfg(target_arch = "wasm32")]
unsafe fn call(ptr: *const u8, len: usize, f: fn(&str) -> String) -> u64 {
    let input = std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("");
    let out = f(input).into_bytes().into_boxed_slice();
    let (n, p) = (out.len(), Box::into_raw(out) as *mut u8);
    ((p as u64) << 32) | n as u64
}

/// # Safety
/// `ptr` and `len` are UTF-8 the host wrote into a buffer from `alloc(len)`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn fold_json(ptr: *const u8, len: usize) -> u64 {
    call(ptr, len, fold_text)
}

/// # Safety
/// `ptr` and `len` are UTF-8 the host wrote into a buffer from `alloc(len)`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn walk_json(ptr: *const u8, len: usize) -> u64 {
    call(ptr, len, walk_text)
}

/// # Safety
/// `ptr` and `len` are UTF-8 the host wrote into a buffer from `alloc(len)`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn ax_json(ptr: *const u8, len: usize) -> u64 {
    call(ptr, len, ax_text)
}

/// # Safety
/// `ptr` and `len` are UTF-8 the host wrote into a buffer from `alloc(len)`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn html_json(ptr: *const u8, len: usize) -> u64 {
    call(ptr, len, html_text)
}

/// # Safety
/// `ptr` and `len` are UTF-8 the host wrote into a buffer from `alloc(len)`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn site_json(ptr: *const u8, len: usize) -> u64 {
    call(ptr, len, site_text)
}

/// # Safety
/// `ptr` and `len` are UTF-8 the host wrote into a buffer from `alloc(len)`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn needs_json(ptr: *const u8, len: usize) -> u64 {
    call(ptr, len, needs_text)
}

/// # Safety
/// `ptr` and `len` are UTF-8 the host wrote into a buffer from `alloc(len)`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn rotor_json(ptr: *const u8, len: usize) -> u64 {
    call(ptr, len, rotor_text)
}
