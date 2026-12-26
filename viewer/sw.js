// The viewer's service worker (COGNITIVE-BROWSER-SDK-2026-10-30 step 3; brief items 10 and 22). phobos sleeps while Bobby is away,
// so with its host asleep /fold must still open and show the last fold it read, said as not updated since then (index.html).
// - The shell (this build's files) is kept in a cache named by the build's digest (@VERSION@, set by packages.viewer); like the page, it goes
//   to the network first and is answered from that cache only when the network is late or down (shellFile). A new build installs a new
//   cache and drops the old.
// - A page (a navigation) and the data (the document and its `from` files, any other GET on this origin) go to the network first.
//   What comes back is kept; with no answer within WAIT ms, or none at all, the kept copy answers, marked `Fold-Stored: <ISO time>`
//   (when it was kept), which is how the viewer knows it is showing the past. Nothing is kept that was not a 200.
// - Nothing but GET on this origin is touched: no write goes through here (brief item 27). Nor is live state: a request the page
//   makes with `cache: "no-store"` (Needs you's needs.json, sign.js; each live fold's node and their index, view.js revalidate, so
//   its 304 reaches the page as one) or anything under /approve/ (chitin-approve's own pages and API, which a
//   kept copy must never answer for) goes to the network alone, as if this worker were not here.
const SHELL = "fold-shell-@VERSION@", DATA = "fold-data", WAIT = 3000;
const FILES = ["./", "view.js", "fold-dom.js", "sign.js", "clax.js", "theme.tokens.json", "fold-core.js", "fold_core.wasm", "fold.css", "fonts/atkinson-hyperlegible-next.woff2", "manifest.webmanifest",
  "favicon.svg", "apple-touch-icon.png", "icon-192.png", "icon-512.png", "icon-maskable-512.png"];
const scope = new URL("./", self.location).href;
const shell = new Set(FILES.filter((f) => f !== "./").map((f) => new URL(f, scope).href));

self.addEventListener("install", (e) => e.waitUntil(caches.open(SHELL).then((c) => c.addAll(FILES)).then(() => self.skipWaiting())));
self.addEventListener("activate", (e) => e.waitUntil(
  caches.keys().then((ks) => Promise.all(ks.filter((k) => k.startsWith("fold-shell-") && k !== SHELL).map((k) => caches.delete(k)))).then(() => self.clients.claim()),
));

// The network's answer within WAIT ms (kept when it is a 200), else the kept copy marked with when it was kept, else the network's late
// answer or its failure.
async function fresh(req) {
  const net = fetch(req).then(async (r) => {
    if (r.status === 200) {
      const h = new Headers(r.headers);
      h.set("Fold-Stored", new Date().toISOString());
      const body = await r.clone().arrayBuffer();
      await (await caches.open(DATA)).put(req.url, new Response(body, { status: 200, statusText: r.statusText, headers: h }));
    }
    return r;
  });
  const late = new Promise((r) => setTimeout(r, WAIT, null));
  const first = await Promise.race([net.catch(() => null), late]);
  if (first) return first;
  const kept = await (await caches.open(DATA)).match(req.url) ?? (req.mode === "navigate" ? await (await caches.open(SHELL)).match("./") : undefined);
  return kept ?? net;
}

// A shell file: the network's answer within WAIT ms, else this build's kept copy, else the network's late answer or its failure.
// Not cache-first: the page itself goes to the network first (fresh), so a cache-first shell paired a new index.html with the last
// build's modules until the new worker installed, and the page died on an import ("view.js does not provide an export named
// 'haecceityOf'", stuck at Loading…, 2026-11-02). The page and its shell now come from the same place: both from the network while
// the host is up, both from the kept copies while it sleeps.
async function shellFile(req, key) {
  const net = fetch(req);
  const late = new Promise((r) => setTimeout(r, WAIT, null));
  const first = await Promise.race([net.then((r) => (r.ok ? r : null), () => null), late]);
  return first ?? (await caches.match(key, { cacheName: SHELL })) ?? net;
}

// Needs you's notifications (BRIEF addendum 2): chitin's notify-sink pushes {text, path} (its webpush.ts; {title, url, tag} is read
// too), the item's one line and its fold's page path (/fold/needs/approvals/<item>/). Shown with that line and nothing else, tagged
// by the item, and with no sound or vibration of its own: the system's settings decide. A tap opens the item in the viewer
// (#/needs/approvals/<item>), where the link to its sign page is, in a window already open on this app if there is one.
const NEEDS = "#/needs";
/** A pushed fold path as the viewer's location: only a path under this app's own, each step plain; anything else is Needs you. */
function itemUrl(p) {
  const root = new URL(scope).pathname;
  // chitin names every pushed path under the mount /fold/ (webpush.ts safePath), but Basis is served at the root of its own origin
  // (https://basis.<tailnet>.ts.net/, scope "/"): the mount is then not part of the app's location, so #/fold/needs/... would open nothing.
  if (typeof p === "string" && root === "/" && p.startsWith("/fold/")) p = p.slice("/fold".length);
  if (typeof p !== "string" || !p.startsWith(root)) return scope + NEEDS;
  const steps = p.slice(root.length).split("/").filter(Boolean);
  if (!steps.length || steps.length > 8 || !steps.every((s) => /^[A-Za-z0-9._~-]{1,80}$/.test(s) && s !== "." && s !== "..")) return scope + NEEDS;
  return scope + "#/" + steps.join("/");
}
self.addEventListener("push", (e) => {
  let d = {};
  try { d = e.data ? e.data.json() : {}; } catch {}
  const line = [d.title, d.text].find((t) => typeof t === "string" && t.trim()) ?? "Something needs you";
  const url = itemUrl(d.url ?? d.path);
  e.waitUntil(self.registration.showNotification(line.trim().slice(0, 120), { tag: typeof d.tag === "string" ? d.tag : url, data: { url } }));
});
self.addEventListener("notificationclick", (e) => {
  e.notification.close();
  const url = e.notification.data?.url ?? scope + NEEDS;
  e.waitUntil(self.clients.matchAll({ type: "window", includeUncontrolled: true }).then(async (cs) => {
    // a window of this app goes there; navigate() refuses a window this worker doesn't control (and some browsers lack it), so
    // then a window opens there instead: a tap always lands on the item
    const c = cs.find((x) => x.url.startsWith(scope));
    if (c?.navigate) {
      try { await c.focus(); return await c.navigate(url); } catch {}
    }
    return self.clients.openWindow(url);
  }));
});

self.addEventListener("fetch", (e) => {
  const req = e.request, u = new URL(req.url);
  if (req.method !== "GET" || u.origin !== self.location.origin || req.headers.get("accept") === "text/event-stream") return;
  if (req.cache === "no-store" || u.pathname.startsWith("/approve/")) return;
  if (shell.has(u.origin + u.pathname)) e.respondWith(shellFile(req, u.origin + u.pathname));
  else e.respondWith(fresh(req));
});
