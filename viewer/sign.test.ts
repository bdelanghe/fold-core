// What waits for a signature is read here and answered on its own page: the page asks no passkey, and an item that no longer waits keeps
// no link. index.html's own code, run against a stub page. No module of the core is needed: `bun test ./viewer/sign.test.ts`.

import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import * as script from "./sign.js";

const file = (name: string) => readFileSync(join(import.meta.dir, name), "utf8");
const html = file("index.html");
const cut = (from: string, to: string) => {
  const a = html.indexOf(from), b = html.indexOf(to, a);
  if (a < 0 || b < 0) throw new Error(from);
  return html.slice(a, b + to.length);
};

test("the viewer signs nothing: no passkey is asked for and no signing address is named", () => {
  for (const f of ["index.html", "sign.js", "fold-dom.js", "view.js", "sw.js"]) {
    expect(file(f)).not.toContain("navigator.credentials");
    expect(file(f)).not.toContain("/approve/v1");
  }
  expect(Object.keys(script).sort()).toEqual(["dec", "enc", "notifyHere", "notifyRefresh", "readNeeds", "why"]);
});

/** index.html's redraw at `hash`, over folds with these ids: where it went, what it will say there, and whether it drew in place. */
function redrawn(hash: string, ids: string[], { error = null as string | null, title = "To a-seat" as string | null, kind = "" } = {}) {
  const location = { hash }, at = { drew: 0 };
  const told = new Function("location", "nodes", "at", "title", "error", "kind", `
    const rot = { kind }, needsUrl = "needs.json", live = error ? { error } : { needs: {} }, node = title ? { title } : undefined;
    const pathOf = (h) => h.replace(/^#\\/?/, "").split("/").filter(Boolean), docId = (p) => (p.length ? p.join("~") : "root"), href = (p) => "#/" + p.join("/");
    const render = () => { at.drew++; };
    let told = null;
    ${cut("function redraw()", "\n}\n")}
    redraw();
    return told;`)(location, new Map(ids.map((i) => [i, {}])), at, title, error, kind);
  return [location.hash, told, at.drew];
}
const ITEM = "#/needs/approvals/needs-sign-0123456789ab";

test("page: an item that no longer waits takes you to the nearest fold still there, and says so", () => {
  const gone = "To a-seat is no longer waiting for you.";
  expect(redrawn(ITEM, ["root", "needs", "needs~approvals"])).toEqual(["#/needs/approvals", gone, 0]);
  expect(redrawn(ITEM, ["root", "needs"])).toEqual(["#/needs", gone, 0]);
  expect(redrawn(ITEM, ["root"])).toEqual(["#/", gone, 0]);
});

test("page: anything else is drawn in place; a list that could not be read is not said to be an answer", () => {
  expect(redrawn(ITEM, ["root", "needs", "needs~approvals", "needs~approvals~needs-sign-0123456789ab"])).toEqual([ITEM, null, 1]);
  expect(redrawn("#/agents/gone", ["root", "agents"])).toEqual(["#/agents/gone", null, 1]);
  expect(redrawn(ITEM, ["root", "needs"], { kind: "links" })).toEqual([ITEM, null, 1]); // in the rotor
  expect(redrawn(ITEM, ["root", "needs"], { title: null })).toEqual([ITEM, null, 1]); // an address that never named a fold
  expect(redrawn(ITEM, ["root", "needs", "needs~approvals"], { error: "403" })).toEqual(["#/needs/approvals", null, 0]);
});

test("page: coming back to it reads what waits again, and draws what changed", async () => {
  const on: Record<string, () => void> = {}, did: string[] = [];
  const code = cut("const cameBack = ", "\n") + cut('addEventListener("focus", cameBack)', "\n") + cut('document.addEventListener("visibilitychange"', "\n");
  const document = { hidden: true, addEventListener: (k: string, f: () => void) => { on[k] = f; } };
  let changed = true;
  new Function("addEventListener", "document", "load", "redraw", `const folds = null, refs = null, needsUrl = "needs.json"; ${code}`)(
    (k: string, f: () => void) => { on[k] = f; }, document, async () => { did.push("read"); return changed; }, () => did.push("drawn"));
  on.visibilitychange();
  await Bun.sleep(0);
  expect(did).toEqual([]);
  on.focus();
  await Bun.sleep(0);
  expect(did).toEqual(["read", "drawn"]);
  document.hidden = false; changed = false;
  on.visibilitychange();
  await Bun.sleep(0);
  expect(did).toEqual(["read", "drawn", "read"]);
});

test("page: an item that waits for a signature shows its line breaks and spaces as they are", () => {
  expect(file("fold.css")).toMatch(/main:has\(li\.prop a\[href\^="\/approve\/"\]\) ol\.rows li\.prop>span\{[^}]*white-space:pre-wrap/);
});
