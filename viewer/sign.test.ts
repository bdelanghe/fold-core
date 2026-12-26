// When an item is signed here and when it is signed on chitin-approve's own page: sign.js's rule on goldens/needs/whole.json (the cases
// tests/needs.rs holds src/needs.rs to), and what the page says and links. No module of the core is needed: `bun test ./viewer/sign.test.ts`.

import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import * as signing from "./sign.js";

const { sign } = signing;
const file = (...p: string[]) => readFileSync(join(import.meta.dir, ...p), "utf8");
const cases: { what: string; to: string; text: string; whole: boolean }[] = JSON.parse(file("..", "goldens", "needs", "whole.json"));
const id = "0123456789ab", page = `/approve/${id}`, FOLLOWS = "A link to the sign page follows.";

/** A gateway that answers every request alike, and a passkey that is refused; both record that they were asked. */
function asked(status: number, answer: unknown) {
  const calls: string[] = [];
  return { calls, wait: async () => {}, say: () => {},
    fetch: (async (url: string) => { calls.push(url); return new Response(JSON.stringify(answer), { status }); }) as unknown as typeof fetch,
    credentials: { get: async () => { calls.push("passkey"); throw new Error("no passkey"); } } };
}

for (const c of cases) {
  test(`whole: ${c.what}: ${c.whole ? "signed here" : "signed on the sign page"}`, async () => {
    for (const verdict of ["approve", "decline"]) {
      const g = asked(200, { ok: true, verdict, intent: { id, to: c.to, text: c.text, text_hash: "deadbeefcafe" }, publicKey: { challenge: "AQID", rpId: "x.test" } });
      const r = await sign(id, verdict, { to: c.to, text: c.text }, g), not = verdict === "decline" ? "Not declined" : "Not signed";
      if (c.whole) {
        expect(g.calls.at(-1)).toBe("passkey");
        expect(r).toEqual({ ok: false, said: `${not}: no passkey.` });
      } else {
        expect(g.calls).toEqual([]); // nothing is asked of the gateway or of the passkey
        expect(r).toEqual({ ok: false, said: `${not}: this page can't show all of it exactly. ${FOLLOWS}`, page });
      }
    }
  });
}

test("a refused challenge is said once, in its own words, with the sign page, and is not asked again", async () => {
  const shown = { to: "personal-assistant", text: "Route the plan." };
  for (const reason of ["this intent has a long text", `This intent has a long text: read and approve it at /approve/${id}.`]) {
    // an address in the answer is not used: the link is made from the intent's id
    const g = asked(409, { ok: false, reason, page: "https://elsewhere.test/" });
    expect(await sign(id, "approve", shown, g)).toEqual({ ok: false, said: `Not signed: ${reason.replace(/\.$/, "")}. ${FOLLOWS}`, page });
    expect(g.calls).toEqual([`/approve/v1/challenge/${id}`]);
  }
});

test("page: the notice's link is there with its notice, stays while the notice does, and goes with it", () => {
  const html = file("index.html"), a = html.indexOf("let said_ = null;"), code = html.slice(a, html.indexOf("\n}\n", a) + 3);
  expect(html).toContain('<p id="notice" role="status">No notices</p><a id="sign-page" hidden>Open the sign page</a></aside>');
  expect(html).toContain("tell(r.said, r.page)");
  const els: Record<string, any> = {}, document = { getElementById: (k: string) => (els[k] ??= { textContent: "", hidden: true }) };
  const v = new Function("document", `const kept = null, failed = false; ${code}; return { say, again: () => say(said_, page_) };`)(document);
  v.say("Not signed: x.", page);
  v.again(); // as stale() does on each read
  expect([els.notice.textContent, els["sign-page"].hidden, els["sign-page"].href]).toEqual(["Not signed: x.", false, page]);
  v.say(null);
  expect([els.notice.textContent, els["sign-page"].hidden]).toEqual(["No notices", true]);
});

test("page: Enter runs an item's Approve, and never a Decline that comes first", () => {
  const html = file("index.html"), a = html.indexOf('addEventListener("keydown"'), code = html.slice(a, html.indexOf("\n});\n", a) + 5);
  const pressed = (call: string) => {
    let press: any, ran: string[] = [];
    const form = { dataset: { call }, requestSubmit: () => ran.push(call) };
    const document = { querySelector: (s: string) => (s === "main form.act" ? form : null), body: { classList: { add: () => {} } } };
    new Function("addEventListener", "document", `const rot = {}, rotorKey = () => null, here = () => ({}), location = { hash: "#/a" }, node = { kids: [] }, cur = 0,
      pathOf = () => ["a"], modeOf = () => "folds"; let reread = false, keyAt = {}; ${code}`)((_: string, f: any) => { press = f; }, document);
    press({ key: "Enter", target: { tagName: "H1" }, preventDefault: () => {} });
    return ran;
  };
  expect(pressed("approve")).toEqual(["approve"]);
  expect(pressed("decline")).toEqual([]);
});

test("page: an item with a verdict to give shows its line breaks and spaces as they are", () => {
  expect(file("fold.css")).toMatch(/main:has\(form\[data-intent\]\) ol\.rows li\.prop>span\{[^}]*white-space:pre-wrap/);
});
