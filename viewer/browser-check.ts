// The built viewer in a real browser (checks.viewer-browser): the package served at /fold/ and a golden page at
// /fold-data/fleet/page.json, as on phobos, and headless Chromium at the phone's and the iPad's size. Each location must render the
// fold the core folds there: the page loaded the module, fetched the document, folded it and derived the DOM, all in the browser.
// Needs you is read live beside it (/fold/needs.json, two intents waiting), so every run shows Approvals; then one intent is approved
// with Enter and the other declined with its passkey button (chitin-approve's API faked here, its decline as addendum 1 names it,
// the passkey a stub: nothing real is signed),
// and each leaves, its result said in the notices zone. Through it all the zone keeps its place and size and the fold does not move:
// a notice never bumps the page (the brief's semantic-zones addendum).
//   VIEWER=<packages.viewer> CHROMIUM=<chromium binary> bun viewer/browser-check.ts <golden case>
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { core } from "../js/fold-core.ts";
import { chrome } from "./chrome.ts";
import { at, href, onlyHome } from "./view.js";

const [name = "sample"] = Bun.argv.slice(2);
const viewer = process.env.VIEWER!, chromium = process.env.CHROMIUM!;
const input = JSON.parse(readFileSync(join(import.meta.dir, "..", "goldens", `${name}.input.json`), "utf8"));
const page = JSON.stringify(input.root);
// Asleep, the host answers nothing, as phobos asleep: no refusal, no reply.
let asleep = false;
// Needs you, live: what fold serve's needs.json would list, and chitin-approve's two endpoints, faked; every call to them is kept.
const intent = (id: string, to: string, text: string) => ({ id, as: "bobby", declined: false, expired: false, to, text, queued_by: "claude-break-glass", text_hash: "deadbeefcafe", created_at: "2026-10-30T11:57:55.000Z" });
let waiting = [intent("0123456789ab", "personal-assistant", "Route the plan to the hubs."), intent("0a0a0a0a0a0a", "personal-cake-goal", "Land the edge grant.")];
const seen: string[] = [];
const answer = (v: unknown) => new Response(JSON.stringify(v), { headers: { "content-type": "application/json", "cache-control": "no-store" } });
async function live(req: Request, p: string): Promise<Response | null> {
  if (p === "/fold/needs.json") return answer({ as: "bobby", waiting, push: true });
  const m = p.match(/^\/approve\/v1\/(challenge|assertion|decline)\/([0-9a-f]{12})$/);
  if (!m) return null;
  const [, what, id] = m, it = waiting.find((w) => w.id === id);
  seen.push(`${req.method} ${p}${req.method === "POST" ? " " + req.headers.get("content-type") : ""}`);
  if (!it) return answer({ ok: false, reason: `${id} is not waiting` });
  const pk = { challenge: "AQID", rpId: "127.0.0.1", allowCredentials: [{ type: "public-key", id: "CQ" }], userVerification: "required", timeout: 60000 };
  if (what === "decline" && req.method === "GET") return answer({ ok: true, verdict: "decline", intent: it, publicKey: pk });
  if (what === "challenge") return answer({ ok: true, intent: it, frame: { hop: it.to, hash: "f00dfeed", iat: "2026-11-02T00:00:00.000Z" },
    publicKey: { challenge: "AQID", rpId: "127.0.0.1", allowCredentials: [{ type: "public-key", id: "CQ" }], userVerification: "required", timeout: 60000 } });
  const body = await req.json().catch(() => null);
  if (body?.response?.signature !== "Aw") return answer({ ok: false, reason: "not the stub's assertion" });
  waiting = waiting.filter((w) => w.id !== id);
  return answer(what === "assertion" ? { ok: true, message: "written m-9", outcome: "written" } : { ok: true, message: `${id} declined` });
}
const server = Bun.serve({
  hostname: "127.0.0.1", port: 0,
  fetch(req) {
    if (asleep) return new Promise<Response>(() => {});
    const p = new URL(req.url).pathname;
    const l = live(req, p);
    if (p === "/fold/needs.json" || p.startsWith("/approve/")) return l.then((r) => r ?? new Response("", { status: 404 }));
    if (p === "/fold-data/fleet/page.json") return new Response(page, { headers: { "content-type": "application/json" } });
    // /fold, with no slash, is the page too (as a static server or a proxy may answer it): the page must go on to /fold/
    if (p === "/fold" || p.startsWith("/fold/")) {
      const f = Bun.file(join(viewer, p.slice("/fold/".length) || "index.html"));
      return f.exists().then((ok) => (ok ? new Response(f) : new Response("", { status: 404 })));
    }
    return new Response("", { status: 404 });
  },
});
const { fold, needs } = await core(readFileSync(join(viewer, "fold_core.wasm")));
// the fleet's page as the viewer folds it: Needs you alone (Basis is Needs you, view.js onlyHome), read live, with notifications on
const nodes = new Map(fold({ root: needs({ root: onlyHome(input.root), needs: { as: "bobby", waiting, push: true }, now: Date.now() }), files: {}, opts: { localTimeZone: "UTC" } }));
const home = nodes.get("needs") as { title: string; kids: { id: string }[] };

// Over the DevTools protocol, not --dump-dom: the page renders after its module's awaits (wasm, then the document), which the load
// event doesn't wait for, so a snapshot can catch "Loading…". Here the check waits for data-ready and reads Chrome's own
// accessibility tree (Accessibility.getFullAXTree), the tree VoiceOver gets.
async function inChrome(w: number, h: number, url: string) {
  const c = await chrome(chromium, w, h), { send, value } = c;
  try {
    await send("Page.enable");
    await send("Page.navigate", { url });
    const until = Date.now() + 20_000;
    while ((await value("document.body?.dataset.ready")) !== "1" && Date.now() < until) await Bun.sleep(100);
    const ready = (await value("document.body?.dataset.ready")) === "1";
    const { nodes } = await send("Accessibility.getFullAXTree");
    const h1 = nodes.filter((x: any) => !x.ignored && x.role?.value === "heading" && x.properties?.some((q: any) => q.name === "level" && q.value.value === 1)).map((x: any) => x.name?.value ?? "");
    const objs = await value(`document.querySelectorAll("ol.rows > li.obj").length`);
    // no address names another document: there is no Reading box (no search landmark) on any fold
    const search = nodes.filter((x: any) => !x.ignored && x.role?.value === "search").length;
    const href = await value("location.pathname + location.search + location.hash");
    // Needs you's notification acts: exactly one drawn, the one that changes something on this device (none subscribed here)
    const push = await value(`[...document.querySelectorAll("form[data-push]")].map((f) => f.dataset.push + ":" + f.getAttribute("aria-label")).join("|")`);
    const zone = await value(`[...document.querySelectorAll("#notices p")].map((p) => p.textContent).filter(Boolean).join(" | ")`);
    // The room (main.room) cuts nothing off and hides nothing: no row's words run past its mat (a fixed-height mat with overflow
    // hidden sliced them mid-glyph), every row's words are shown (More of this page's names too), and each mat's title sits under
    // its kicker, not in a column beside it. Each problem is named "<title>: <what>"; none, outside the room.
    const room: string[] = JSON.parse(await value(`JSON.stringify([...document.querySelectorAll("main.room ol.rows > li")].flatMap((li) => {
      const r = li.getBoundingClientRect(), cs = getComputedStyle(li), why = [];
      if (li.scrollHeight > li.clientHeight + 1 || li.scrollWidth > li.clientWidth + 1) why.push("its words run past its mat");
      for (const e of li.querySelectorAll(":scope > a, :scope > .hint")) {
        if (getComputedStyle(e).display === "none") why.push((e.className || e.localName) + " hidden");
        else if (e.getBoundingClientRect().bottom > r.bottom + 1) why.push((e.className || e.localName) + " cut off");
      }
      const a = li.querySelector(":scope > a");
      if (a && li.classList.contains("obj") && Math.abs(a.getBoundingClientRect().left - (r.left + parseFloat(cs.borderLeftWidth) + parseFloat(cs.paddingLeft))) > 1)
        why.push("title beside its kicker");
      return why.length ? [(a?.textContent ?? li.textContent).trim() + ": " + why.join(", ")] : [];
    }))`));
    return { ready, h1, objs, search, href, push, zone, room, err: c.err() };
  } finally { await c.close(); }
}

let failed = 0;
// Basis opens on Needs you and shows only it: the top, Needs you itself, and an old link to another fold all land on Needs you
const runs: [number, number, string, string][] = [[390, 844], [1024, 1366]].flatMap(([w, h]) => ["root", "needs", "goals"].map((id): [number, number, string, string] => [w, h, id, "/fold/"]));
runs.push([390, 844, "root", "/fold"]);
// the old Home Screen icon's address (the Reading box's ?dev&data=): Needs you, read live, with one line saying the address named another page
const OLD = "/fold/?dev&data=/fold-data/fleet/page", NAMED = "This address named another page; Basis shows Needs you only.";
runs.push([390, 844, "root", OLD], [1024, 1366, "needs", OLD]);
for (const [w, h, id, at0] of runs) {
  const url = `http://127.0.0.1:${server.port}${at0}${href(at(id), "folds")}`;
  const { ready, h1, objs, search, href: landed, push, zone, room, err } = await inChrome(w, h, url);
  const ok = ready && h1.length === 1 && h1[0] === home.title && objs === home.kids.length && search === 0 && landed === (at0 === OLD ? `${OLD}#/needs` : "/fold/#/needs")
    && push === "subscribe:Notify me on this device" && zone === (at0 === OLD ? NAMED : "No notices") && room.length === 0;
  console.log(`${ok ? "ok  " : "FAIL"} ${w}x${h} ${at0} ${id}: heading ${JSON.stringify(h1)}, ${objs} rows, search landmarks ${search}, at ${landed}, notify ${JSON.stringify(push)}, notices ${JSON.stringify(zone)} room ${JSON.stringify(room)} (want ${JSON.stringify(home.title)}, ${home.kids.length}, /fold/#/needs)`);
  if (!ok) { failed++; console.log(err.slice(-2000)); }
}
// Needs you at the phone's, a laptop's and a wide width: its pieces (the heading's words and every row, the notification act's among
// them) never overlap; and a long notice wraps whole in the strip (never cut with "…"), the strip keeping its height.
async function rail(w: number, h: number) {
  const c = await chrome(chromium, w, h, `chromium-rail-${w}`), { send, value } = c;
  try {
    await send("Page.enable");
    await send("Page.navigate", { url: `http://127.0.0.1:${server.port}/fold/` });
    const until = Date.now() + 20_000;
    while ((await value(`document.body?.dataset.ready === "1" && !!document.querySelector("main h1")`)) !== true && Date.now() < until) await Bun.sleep(100);
    const out = JSON.parse(await value(`(() => {
      const h1 = document.querySelector("main h1"), r = document.createRange(); r.selectNodeContents(h1);
      const parts = [["heading", r.getBoundingClientRect()],
        ...[...document.querySelectorAll("main ol.rows > li")].map((li) => [li.textContent.trim().slice(0, 30), li.getBoundingClientRect()])];
      const overlaps = [];
      for (let i = 0; i < parts.length; i++) for (let j = i + 1; j < parts.length; j++) {
        const [a, p] = parts[i], [b, q] = parts[j];
        if (p.height && q.height && p.left < q.right - 1 && q.left < p.right - 1 && p.top < q.bottom - 1 && q.top < p.bottom - 1) overlaps.push(a + " over " + b);
      }
      const zone = document.getElementById("notices"), before = zone.getBoundingClientRect().height, n = document.getElementById("notice");
      n.textContent = "A long notice: " + "every word of it is shown, wrapping onto the next line, never cut short with an ellipsis. ".repeat(3);
      const after = zone.getBoundingClientRect().height, cs = getComputedStyle(n);
      const notice = [cs.whiteSpace === "nowrap" ? "nowrap" : "", cs.textOverflow === "ellipsis" ? "ellipsis" : "", n.scrollWidth > n.clientWidth + 1 ? "runs past the strip" : "",
        Math.abs(after - before) > 0.5 ? "strip height " + before + " -> " + after : ""].filter(Boolean);
      return JSON.stringify({ overlaps, notice });
    })()`));
    return { ...out, err: c.err() };
  } finally { await c.close(); }
}
for (const [w, h] of [[390, 844], [1000, 900], [1400, 900]]) {
  const r = await rail(w, h);
  const ok = r.overlaps.length === 0 && r.notice.length === 0;
  console.log(`${ok ? "ok  " : "FAIL"} ${w}x${h} Needs you's pieces: overlaps ${JSON.stringify(r.overlaps)}, long notice ${JSON.stringify(r.notice)}`);
  if (!ok) { failed++; console.log(r.err.slice(-2000)); }
}
// The host asleep (brief items 10 and 22): /fold opened once through its service worker (sw.js), then its host answers nothing.
// Opened again, it shows the last fold it read, its rows, and a note of since when and how long ago, which is the heading's
// description in Chrome's accessibility tree, so VoiceOver hears it with the title as the page opens.
async function whileAsleep(w: number, h: number) {
  const c = await chrome(chromium, w, h, `chromium-asleep-${w}`), { send, value } = c;
  const until = Date.now() + 60_000, wait = async (e: string) => { while (!(await value(e)) && Date.now() < until) await Bun.sleep(100); return !!(await value(e)); };
  // a fresh document each time: the old one's marker gone and the new one rendered
  const opened = async () => { await value("window.__was = 1"); await send("Page.navigate", { url: `http://127.0.0.1:${server.port}/fold/` }); return wait(`!window.__was && document.body?.dataset.ready === "1"`); };
  try {
    await send("Page.enable");
    const first = (await opened()) && (await wait("!!navigator.serviceWorker.controller"));
    const kept = await opened(); // read through the worker, so the page and the document are kept
    const zones = () => value(`JSON.stringify([document.getElementById("notices").getBoundingClientRect(), document.querySelector("main").getBoundingClientRect()].flatMap((r) => [Math.round(r.top), Math.round(r.height)]).slice(0, 3))`);
    const fresh = await zones();
    asleep = true;
    const again = await opened();
    const note = await value(`document.getElementById("stale").textContent || null`), stale = await zones();
    const { nodes } = await send("Accessibility.getFullAXTree");
    const h1 = nodes.filter((x: any) => !x.ignored && x.role?.value === "heading" && x.properties?.some((q: any) => q.name === "level" && q.value.value === 1))
      .map((x: any) => [x.name?.value ?? "", x.description?.value ?? ""]);
    const objs = await value(`document.querySelectorAll("ol.rows > li.obj").length`);
    return { first, kept, again, note, h1, objs, still: fresh === stale, zones: [fresh, stale], err: c.err() };
  } finally { asleep = false; await c.close(); }
}
for (const [w, h] of [[390, 844], [1024, 1366]]) {
  const { first, kept, again, note, h1, objs, still, zones, err } = await whileAsleep(w, h);
  const said = /^Not updated since \d\d:\d\d, less than a minute ago\.$/.test(note ?? "");
  const ok = first && kept && again && said && h1.length === 1 && h1[0][0] === home.title && h1[0][1] === note && objs === home.kids.length && still;
  console.log(`${ok ? "ok  " : "FAIL"} ${w}x${h} /fold/ with its host asleep: zones fresh/stale ${JSON.stringify(zones)}, opened ${[first, kept, again]}, heading ${JSON.stringify(h1)}, ${objs} rows, note ${JSON.stringify(note)} (want ${JSON.stringify(home.title)}, ${home.kids.length})`);
  if (!ok) { failed++; console.log(err.slice(-2000)); }
}
// Needs you, live, in the browser: the item's two acts are form landmarks named by their labels; Enter on the item runs its passkey
// (the stub authenticator; the words said before it are the challenge's), it leaves, and its group says what was done; ]] then steps
// from Approvals to the next fold beside it; the other item's "Decline with passkey" button runs its passkey against the decline
// endpoint, Approvals goes, and Needs you says so.
async function signs(w: number, h: number) {
  const c = await chrome(chromium, w, h, `chromium-needs-${w}`), { send, value } = c;
  const until = Date.now() + 30_000, wait = async (e: string) => { while (!(await value(e)) && Date.now() < until) await Bun.sleep(100); return !!(await value(e)); };
  const key = async (k: string, code: string, vk: number) => { for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, key: k, code, windowsVirtualKeyCode: vk, ...(type === "keyDown" && k.length === 1 ? { text: k } : {}) }); };
  try {
    await send("Page.enable");
    await send("Page.navigate", { url: `http://127.0.0.1:${server.port}/fold/#/needs/approvals/needs-sign-0123456789ab` });
    const ready = await wait(`document.body?.dataset.ready === "1" && document.querySelector("main h1")?.textContent === "To personal-assistant"`);
    // the passkey, stubbed: what it was asked for is kept on the page
    await value(`navigator.credentials.get = async (o) => { window.__asked = [...new Uint8Array(o.publicKey.challenge)].join(",") + " " + o.publicKey.userVerification;
      const b = (n) => new Uint8Array([n]).buffer; return { id: "cred", rawId: b(9), type: "public-key", response: { clientDataJSON: b(1), authenticatorData: b(2), signature: b(3), userHandle: null } }; }`);
    const { nodes: ax } = await send("Accessibility.getFullAXTree");
    const forms = ax.filter((x: any) => !x.ignored && x.role?.value === "form").map((x: any) => x.name?.value);
    // where the zones are: the notices zone's top and height and the fold's top, in CSS px
    const rects = () => value(`JSON.stringify([document.getElementById("notices").getBoundingClientRect(), document.querySelector("main").getBoundingClientRect()].flatMap((r) => [Math.round(r.top), Math.round(r.height)]).slice(0, 3))`);
    const empty = await value(`document.getElementById("notice").textContent`), before = await rects();
    // the passkey held until released, so the zone can be measured while it says what is being signed
    await value(`window.__hold = new Promise((r) => { window.__release = r; }); const g = navigator.credentials.get; navigator.credentials.get = async (o) => { await window.__hold; return g(o); }`);
    await value(`document.querySelector("main h1").focus()`);
    await key("Enter", "Enter", 13);
    const during = (await wait(`document.getElementById("notice").textContent.startsWith("Signing for personal-assistant")`)) ? await rects() : "never said";
    await value("window.__release()");
    const approved = await wait(`location.hash === "#/needs/approvals" && document.getElementById("notice").textContent.startsWith("Sent to personal-assistant")`);
    const asked = await value("window.__asked");
    const said1 = await value(`document.getElementById("notice").textContent`), after = await rects();
    await value(`document.querySelector("main h1").focus()`);
    await key("]", "BracketRight", 221); await key("]", "BracketRight", 221);
    const stepped = await wait(`location.hash === "#/needs/needs-ask-0"`);
    await send("Page.navigate", { url: `http://127.0.0.1:${server.port}/fold/#/needs/approvals/needs-sign-0a0a0a0a0a0a` });
    await wait(`document.querySelector("main h1")?.textContent === "To personal-cake-goal"`);
    await value(`document.querySelector('form[data-call="decline"] button').click()`);
    const declined = await wait(`location.hash === "#/needs" && document.getElementById("notice").textContent.startsWith("Declined ")`);
    const groups = await value(`[...document.querySelectorAll("ol.rows > li.obj > a")].map((a) => a.textContent).join("|")`);
    const last = await rects();
    return { ready, forms, approved, asked, said1, stepped, declined, groups, empty, still: [before, during, after, last], err: c.err() };
  } finally { await c.close(); }
}
{
  const r = await signs(390, 844);
  const ok = r.ready && JSON.stringify(r.forms) === JSON.stringify(["Sign with passkey", "Decline with passkey"]) && r.approved && r.asked === "1,2,3 required"
    && r.stepped && r.declined && !r.groups.includes("Approvals") && waiting.length === 0
    && r.empty === "No notices" && r.still.every((x: string) => x === r.still[0])
    && JSON.stringify(seen) === JSON.stringify(["GET /approve/v1/challenge/0123456789ab", "POST /approve/v1/assertion/0123456789ab application/json", "GET /approve/v1/decline/0a0a0a0a0a0a", "POST /approve/v1/decline/0a0a0a0a0a0a application/json"]);
  console.log(`${ok ? "ok  " : "FAIL"} 390x844 Needs you: forms ${JSON.stringify(r.forms)}, approved by Enter ${r.approved} (passkey asked ${JSON.stringify(r.asked)}, said ${JSON.stringify(r.said1)}), ]] ${r.stepped}, declined ${r.declined}, rows ${JSON.stringify(r.groups)}, zones [notices top, height; fold top] before/during/after/last ${JSON.stringify(r.still)}, calls ${JSON.stringify(seen)}`);
  if (!ok) { failed++; console.log(r.err.slice(-2000)); }
}
server.stop(true);
process.exit(failed ? 1 : 0);
