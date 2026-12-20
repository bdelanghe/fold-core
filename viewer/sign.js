// The sign acts, in the page (BRIEF-stint-2026-11-02-approve-into-fold and its addendum 1; RECOMMEND-consultant-2026-11-01-reversible-
// no-approval-and-sign-in-basis S3b): a Needs-you item's two verdicts, Approve and Decline, are each a passkey, run here against
// chitin-approve's own API (its PROTOCOL.md; the decline is addendum 1's, "the same challenge/assertion flow"):
//   approve: GET /approve/v1/challenge/<id>, POST /approve/v1/assertion/<id>
//   decline: GET /approve/v1/decline/<id>,   POST /approve/v1/decline/<id>
// Each challenge answers {ok, intent: {id, to, text, text_hash?}, frame?: {hash}, verdict?, publicKey}; an assertion {ok, message} or
// {ok: false, reason}. chitin binds each assertion to its verdict and the item's h, so one can't be replayed as the other.
// Find/Say/Do: signing is the Do barrier. What is signed is never read from the document the page folds: the verdict, recipient,
// text and h said before the passkey are the challenge's own, the answer the passkey signs, and the ceremony stops when they are not
// what the item showed, or when a decline's challenge does not say it is one. The endpoints are built from the intent's id (12 hex,
// chitin's), never taken from a document. The seats (and chitin, for a decline) verify the assertion; nothing here holds a key.

/** Whether `t` has a character a reader can see: not only whitespace, controls, format characters (Cf, such as U+FFF9–U+FFFB),
 * default-ignorable code points (U+FEFF, U+200B, U+2060, the Hangul fillers) or U+2800 (src/needs.rs `visible`: the same test).
 * Nothing is signed on words nobody can read (Codex HOLD on fold-core#70 at 84fa601: U+FFF9–U+FFFB passed). */
export const visible = (t) => typeof t === "string" && /[^\s\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}\u2800\u{16FE4}\u{1D159}]/u.test(t);
/** Whether `t` is a seat title as chitin's proto.ts `Title` takes one (src/needs.rs `seat_ok`: the same test). A record's `to` is
 * drawn in its controls' names, so it may carry no bidi control, quote or space (Codex REFUSE on fold-core#70 at d7ab94d). */
export const seatOk = (t) => typeof t === "string" && /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/.test(t);
/** Each verdict's control label (src/needs.rs `VERDICTS`: the same table). */
export const LABELS = { approve: "Sign with passkey", decline: "Decline with passkey" };
/** The one name a control for verdict `call` on a record going `to` a seat with words `text` has (src/needs.rs `control_name`). */
export const controlName = (call, to, text) => `${LABELS[call]}: To ${to}: \u201c${text}\u201d`;
/**
 * What a pressed control on intent `id` for verdict `call` may sign, from the live list `waiting` (needs.json's): `{shown: {to,
 * text}}` when that intent waits, its record's words are the control's `says` (its form's data-says: src/ax.rs act_form), and the
 * control's own visible name `name` (its button's text) is exactly the name that verdict on that record has, verdict, recipient and
 * words ([`controlName`]); else `{said}`, why nothing is signed. A control never signs other than it shows (Codex HOLD on
 * fold-core#70 at 596fce0 and 84fa601; REFUSE at f157c8b: a name that only ended with the words let a lure, the other verdict or
 * another recipient lead it).
 */
export function pressed(id, call, says, waiting, name) {
  const w = (Array.isArray(waiting) ? waiting : []).find((x) => x?.id === id);
  if (!w) return { said: "Nothing was signed: this isn't waiting for you now." };
  if (typeof w.text !== "string" || !visible(w.text) || !seatOk(w.to)) return { said: "Nothing was signed: it has no words to sign." };
  if (!Object.hasOwn(LABELS, call) || says !== w.text || name !== controlName(call, w.to, w.text)) {
    return { said: `Nothing was signed: that control does not name this intent's decision. It is \u201c${w.text}\u201d, to ${w.to}.` };
  }
  return { shown: { to: w.to, text: w.text } };
}
/** chitin's intent id (pending.ts `ID`). */
export const intentOk = (id) => typeof id === "string" && /^[0-9a-f]{12}$/.test(id);
/** Each verdict's challenge and assertion paths (src/needs.rs `endpoints`: the same table). */
export const ENDPOINTS = {
  approve: (id) => [`/approve/v1/challenge/${id}`, `/approve/v1/assertion/${id}`],
  decline: (id) => [`/approve/v1/decline/${id}`, `/approve/v1/decline/${id}`],
};
const DONE = { approve: (to) => `Sent to ${to}.`, decline: (_, id) => `Declined ${id}.` };
const VERB = { approve: "Signing", decline: "Declining" };
/** chitin-approve's refusals for an intent that is no longer waiting (src/approve-webauthn.ts `notWaiting`): signed, sent, declined,
 * being signed or expired. Nothing can be signed for it, so the page reads Needs you again and the row goes (Bobby, Clax on Needs
 * you 11-03: "I can't sign these two, it always fails"). */
const GONE = /^(no waiting item|[0-9a-f]{12} (was declined|is already being approved|is expired))/;

/** base64url to bytes, and bytes to base64url (chitin-approve's page's `dec`/`enc`). */
export const dec = (s) => { const b = atob(s.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((s.length + 3) % 4)); const u = new Uint8Array(b.length); for (let i = 0; i < b.length; i++) u[i] = b.charCodeAt(i); return u.buffer; };
export const enc = (buf) => { let s = ""; for (const c of new Uint8Array(buf)) s += String.fromCharCode(c); return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, ""); };

const TRIES = 3;
const answerOf = async (r) => { try { return await r.json(); } catch { return { ok: false, reason: `the gateway answered ${r.status}` }; } };
/** chitin-approve's retry rule: a 429 (every chitin slot busy; chitin never ran) is asked again, and so is a challenge chitin was too
 * slow on (504); an assertion is never asked again after a 504, since that run may have spent it. */
async function again(send, also, wait) {
  for (let n = 1; ; n++) {
    const r = await send();
    if (n >= TRIES || !(r.status === 429 || r.status === also)) return answerOf(r);
    await wait(1500 * n);
  }
}

/** Why a ceremony stopped, in words. */
export const why = (e) => (e && e.name === "NotAllowedError") ? "the passkey was cancelled or timed out" : typeof e === "string" ? e : (e && e.message) || String(e);

/** The item's h, as the challenge gives it: its frame's hash (approve), else the intent's text hash. */
const hOf = (c) => (typeof c.frame?.hash === "string" ? c.frame.hash : typeof c.intent?.text_hash === "string" ? c.intent.text_hash : null);

/**
 * One verdict on one intent with the passkey: `verdict` is "approve" or "decline". `shown` is what the item showed ({to, text});
 * `say(line)` is told the challenge's own words before the passkey is asked. Resolves to {ok: true, said} or {ok: false, said,
 * changed?}. Nothing is signed when the challenge's intent is not the one shown, or its verdict is not the one asked for.
 */
export async function sign(id, verdict, shown, { fetch = globalThis.fetch, credentials = globalThis.navigator?.credentials, say = () => {}, wait = (ms) => new Promise((z) => setTimeout(z, ms)) } = {}) {
  const not = verdict === "decline" ? "Not declined" : "Not signed";
  if (typeof verdict !== "string" || !Object.hasOwn(ENDPOINTS, verdict)) return { ok: false, said: "Not signed: that is not a verdict." };
  if (!intentOk(id)) return { ok: false, said: `${not}: that is not an intent.` };
  const [challenge, assertion] = ENDPOINTS[verdict](id);
  try {
    const c = await again(() => fetch(challenge, { cache: "no-store" }), 504, wait);
    if (!c.ok && typeof c.reason === "string" && GONE.test(c.reason)) return { ok: false, changed: true, said: `Nothing to sign: ${c.reason}.` };
    if (!c.ok) throw c.reason ?? "the challenge was refused";
    // a decline's challenge must say it is one (addendum 1's binding); an approve's may say so, and may not say otherwise
    if (verdict === "decline" ? c.verdict !== "decline" : c.verdict !== undefined && c.verdict !== "approve") throw `the challenge is not for ${verdict === "decline" ? "a decline" : "an approval"}`;
    const it = c.intent ?? {}, h = hOf(c);
    if (it.id !== undefined && it.id !== id) throw "the challenge is for another intent";
    if (typeof it.text !== "string" || typeof it.to !== "string" || !h) throw "the challenge did not say what it signs";
    if (!visible(it.text) || !visible(it.to)) throw "the challenge's words are blank, so there is nothing to read before signing";
    if (it.to !== shown?.to || it.text !== shown?.text) return { ok: false, changed: true, said: `${not}: this changed since you opened it. Read it again: to ${it.to}, “${it.text}”.` };
    say(`${VERB[verdict]} for ${it.to}, #${h}: “${it.text}”. Your passkey asks next.`);
    const pk = c.publicKey;
    const cred = await credentials.get({ publicKey: { challenge: dec(pk.challenge), rpId: pk.rpId, allowCredentials: (pk.allowCredentials ?? []).map((x) => ({ type: "public-key", id: dec(x.id) })), userVerification: "required", timeout: pk.timeout } });
    const r = cred.response;
    const body = { id: cred.id, rawId: enc(cred.rawId), type: cred.type, response: { clientDataJSON: enc(r.clientDataJSON), authenticatorData: enc(r.authenticatorData), signature: enc(r.signature), userHandle: r.userHandle ? enc(r.userHandle) : null } };
    const v = await again(() => fetch(assertion, { method: "POST", cache: "no-store", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }), 0, wait);
    if (!v.ok) throw v.reason ?? "the assertion was refused";
    // a decline says so once (Bobby, 11-03: "Declined. 9916582af1bb declined" is "a bit repetitive"); a send adds chitin's message
    return { ok: true, said: verdict === "decline" ? DONE.decline(it.to, id) : `${DONE.approve(it.to)}${v.message ? ` ${v.message}` : ""}` };
  } catch (e) {
    return { ok: false, said: `${not}: ${why(e)}.` };
  }
}

/** What fold serve's needs.json answered, as the core's needs entry takes it: {needs} or {error}. Never throws, and never waits past
 * `wait` ms: with the host asleep the page still opens on its kept copy, saying nothing here can be signed. */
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
