// What the page asks of its own host for Needs you: what waits for a signature (needs.json) and this device's notifications of it (BRIEF
// addendum 2). Nothing is signed here: each item links to its own page on chitin-approve (src/needs.rs `sign_page`), where it is read,
// approved or declined, and this page never asks that API for anything.

/** base64url to bytes, and bytes to base64url. */
export const dec = (s) => { const b = atob(s.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((s.length + 3) % 4)); const u = new Uint8Array(b.length); for (let i = 0; i < b.length; i++) u[i] = b.charCodeAt(i); return u.buffer; };
export const enc = (buf) => { let s = ""; for (const c of new Uint8Array(buf)) s += String.fromCharCode(c); return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, ""); };

const answerOf = async (r) => { try { return await r.json(); } catch { return { ok: false, reason: `the gateway answered ${r.status}` }; } };

/** Why something stopped, in words. */
export const why = (e) => (e && e.message) || String(e);

/** What fold serve's needs.json answered, as the core's needs entry takes it: {needs} or {error}. Never throws, and never waits past
 * `wait` ms: with the host asleep the page still opens on its kept copy, saying what waits can't be listed. */
export async function readNeeds(url, { fetch = globalThis.fetch, wait = 8000 } = {}) {
  try {
    const r = await fetch(url, { cache: "no-store", signal: AbortSignal.timeout(wait) });
    if (!r.ok) return { error: `${r.status} ${(await r.text().catch(() => "")).trim() || r.statusText || ""}`.trim() };
    return { needs: await r.json() };
  } catch (e) {
    return { error: why(e) };
  }
}

/**
 * Notifications on this device (BRIEF addendum 2): `call` "subscribe" asks the browser for permission and a push subscription with
 * fold serve's VAPID public key (`push/key`), and hands it to `push/subscribe`, which hands it to chitin; "unsubscribe" takes it off
 * both. `base` is the viewer's own URL (the push routes are beside it). Resolves to {ok, said}. Never throws. On an iPhone a web page
 * gets pushes only once it is on the Home Screen: then PushManager is there.
 */
export async function notifyHere(call, base, { navigator: nav = globalThis.navigator, fetch = globalThis.fetch, Notification: N = globalThis.Notification, PushManager: P = globalThis.PushManager } = {}) {
  const url = (p) => new URL(p, base).href;
  const post = async (p, body) => answerOf(await fetch(url(p), { method: "POST", cache: "no-store", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }));
  try {
    if (!nav?.serviceWorker || !P || !N) return { ok: false, said: "This browser can't notify you from this page. On an iPhone, add Basis to the Home Screen and open it from there." };
    const reg = await nav.serviceWorker.ready, had = await reg.pushManager.getSubscription();
    if (call === "unsubscribe") {
      if (!had) return { ok: true, said: "This device wasn't being notified." };
      const v = await post("push/unsubscribe", { endpoint: had.endpoint });
      await had.unsubscribe();
      return v.ok ? { ok: true, said: "This device won't be notified any more." } : { ok: false, said: `Stopped on this device, but the server said: ${v.reason ?? "no"}.` };
    }
    if (call !== "subscribe") return { ok: false, said: "That is not a notification act." };
    if ((await N.requestPermission()) !== "granted") return { ok: false, said: "Notifications are off for this site in the browser, so nothing changed." };
    const k = await answerOf(await fetch(url("push/key"), { cache: "no-store" }));
    if (typeof k.key !== "string") return { ok: false, said: `Not on: ${k.error ?? k.reason ?? "no key"}.` };
    const v = await subscribeWith(reg, had, new Uint8Array(dec(k.key)), post);
    return v.ok ? { ok: true, said: "This device will be notified when something waits for your signature." } : { ok: false, said: `Not on: ${v.reason ?? "refused"}.` };
  } catch (e) {
    return { ok: false, said: `Not on: ${why(e)}.` };
  }
}

/** Whether `had` was made with the server's key `want` (bytes). A subscription made under an older key is never pushed to again: chitin
 * signs with its own key, and the push service refuses the old one's (vapid-self-mint addendum 1.3). */
const sameKey = (had, want) => {
  const cur = had?.options?.applicationServerKey;
  if (!cur) return false;
  const a = new Uint8Array(cur);
  return a.length === want.length && a.every((b, i) => b === want[i]);
};

/** This device's subscription for the key `want`, handed to push/subscribe: `had` when it was made with that key; otherwise `had` is
 * taken off (server, then browser) and a new one made with `want`. */
async function subscribeWith(reg, had, want, post) {
  const same = sameKey(had, want);
  if (had && !same) { await post("push/unsubscribe", { endpoint: had.endpoint }); await had.unsubscribe(); }
  const sub = had && same ? had : await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: want });
  return post("push/subscribe", sub.toJSON ? sub.toJSON() : sub);
}

/**
 * On page load: when this device is already subscribed and permission is already granted, check its subscription's key against
 * fold serve's (`push/key`) and, if chitin's key changed, subscribe again with no prompt. Resolves to null when there was nothing
 * to do (no push here, no permission, no subscription, no key, or the key is the same), else {ok, said}. Never throws, never asks.
 */
export async function notifyRefresh(base, { navigator: nav = globalThis.navigator, fetch = globalThis.fetch, Notification: N = globalThis.Notification, PushManager: P = globalThis.PushManager } = {}) {
  const url = (p) => new URL(p, base).href;
  const post = async (p, body) => answerOf(await fetch(url(p), { method: "POST", cache: "no-store", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }));
  try {
    if (!nav?.serviceWorker || !P || !N || N.permission !== "granted") return null;
    const reg = await nav.serviceWorker.ready, had = await reg.pushManager.getSubscription();
    if (!had) return null;
    const k = await answerOf(await fetch(url("push/key"), { cache: "no-store" }));
    if (typeof k.key !== "string") return null;
    const want = new Uint8Array(dec(k.key));
    if (sameKey(had, want)) return null;
    const v = await subscribeWith(reg, had, want, post);
    return v.ok ? { ok: true, said: "Notifications on this device were renewed for the server's new key." } : { ok: false, said: `Notifications on this device stopped: ${v.reason ?? "refused"}.` };
  } catch (e) {
    return { ok: false, said: `Notifications on this device could not be renewed: ${why(e)}.` };
  }
}
