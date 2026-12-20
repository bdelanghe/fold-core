// fold-core's WebAssembly module, loaded with no generated glue. Runs in bun, deno and browsers. The module carries no zone data:
// it asks this loader for a zone's offset (fold_core.tz_offset), answered from Intl, the zone rules fold.ts itself reads.
//   fold({root, files, opts}) -> the fold list ([[id, node], ...], insertion order), exactly as goldens/<case>.folds.json holds it
//   walk({nodes, opts, facto?}) -> {walk, verdict, facto?}, exactly as goldens/walk/<case>.walk.json holds it
//   ax({node, path, mode, href, localTimeZone?}) -> one fold's accessibility tree (fold-ax.js axOf), as goldens/ax/<case>.ax.json holds it
//   html(tree) -> that tree's HTML (fold-dom.js toDom, as text: src/html.rs), as goldens/html/<case>.html.json holds it
//   site({nodes, source, base?, localTimeZone?}) -> every fold as a whole page at its real path (src/page.rs), as goldens/pages holds them
//   needs({root, needs?, error?, now}) -> the root with Needs you read live (src/needs.rs): fold serve's needs.json as Approvals, first
//     ({root, live: false, now}: a site with no live list, the root with no verdict of its own: src/needs.rs `unsigned`)
//   rotor.init/key/kinds/row -> the rotor and yank (ax-rebuild briefs/rotor-yank-core.md §6), as goldens/rotor-yank/ holds them
export type Folds = [string, Record<string, unknown>][];
export type FoldInput = { root: unknown; files?: Record<string, string>; opts?: Record<string, unknown> };
export type Finding = { fold: string; check: string; kind: "remove" | "rename" | "restructure"; blocks: boolean; said: string; reduction: string };
export type WalkInput = {
  nodes: Folds | Record<string, unknown>;
  opts: { budgets: { id: string; value: number }[]; localTimeZone?: string };
  facto?: { artifact: string; at: string; rev: string };
};
export type WalkOutput = { walk: { folds: number; reached: number; findings: Finding[] }; verdict: string; facto?: { vertices: unknown[]; edges: unknown[] } };

/** Seconds east of UTC in `zone` at `ms`, from Intl; null for a zone Intl does not know. */
const formats = new Map<string, Intl.DateTimeFormat | null>();
export function offset(zone: string, ms: number): number | null {
  let f = formats.get(zone);
  if (f === undefined) {
    try {
      f = new Intl.DateTimeFormat("en-US", { timeZone: zone, hourCycle: "h23", era: "short", year: "numeric", month: "numeric", day: "numeric", hour: "numeric", minute: "numeric", second: "numeric" });
    } catch {
      f = null;
    }
    formats.set(zone, f);
  }
  if (!f) return null;
  const t = Math.floor(ms / 1000) * 1000;
  const p = Object.fromEntries(f.formatToParts(t).map((x) => [x.type, x.value]));
  const year = p.era === "BC" || p.era === "B" ? 1 - Number(p.year) : Number(p.year);
  const local = new Date(0);
  local.setUTCFullYear(year, Number(p.month) - 1, Number(p.day));
  local.setUTCHours(Number(p.hour), Number(p.minute), Number(p.second), 0);
  return (local.getTime() - t) / 1000;
}

export type AxInput = { node: unknown; path: string[]; mode: "folds" | "slides"; href: "walk" | "viewer"; localTimeZone?: string };
export type SiteInput = { nodes: Folds | Record<string, unknown>; source: string; base?: string; localTimeZone?: string };
export type Page = { id: string; mode: "folds" | "slides"; href: string; file?: string; html?: string; error?: string };
export type NeedsInput = { root: unknown; needs?: unknown; error?: string; live?: false; now: number };
export type Ax = { role: string; name?: string; children?: Ax[]; [k: string]: unknown };

// The rotor and yank: pure over the host's tree; the host keeps the state between keys and performs the effects.
export type RotorNode = { role: string; name: string; value?: string; roleDescription?: string; kids: RotorNode[]; clip?: string };
export type Kind = { name: string; say: string; roles?: string[] };
export type Cursor = number[];
export type RotorState = {
  at: Cursor;
  view: null | { kind: string; filter: string; mode: "normal" | "filter"; from: Cursor; matches: Cursor[]; at: number };
  drawer: null | { at: number };
  last: string;
  count: string;
  hint: string;
};
export type Effects = { say: string | null; hint: string | null; copy: string[]; focus?: "tree" | "drawer"; host?: { op: string; arg?: string }[] };
export type RotorOpts = { kinds?: Kind[]; letters?: boolean; place?: Cursor };
export type Rotor = {
  init: (tree: RotorNode, at: Cursor) => RotorState;
  key: (tree: RotorNode, state: RotorState, key: string, opts?: RotorOpts) => { state: RotorState; effects: Effects; handled: boolean };
  kinds: (tree: RotorNode, state: RotorState, opts?: RotorOpts) => { kind: string; has: boolean | null }[];
  row: (tree: RotorNode, state: RotorState) => { name: string; role: string; fact: string; path: string; address: string } | null;
};

/** The rotor's four ops over one JSON call: the module's rotor_json, or the native library's (js/native.ts). */
export function rotorOver(call: (input: unknown) => any): Rotor {
  return {
    init: (tree, at) => call({ op: "init", tree, at }),
    key: (tree, state, key, opts) => call({ op: "key", tree, state, key, opts }),
    kinds: (tree, state, opts) => call({ op: "kinds", tree, state, opts }),
    row: (tree, state) => call({ op: "row", tree, state }),
  };
}

export async function core(wasm: BufferSource): Promise<{ fold: (input: FoldInput) => Folds; walk: (input: WalkInput) => WalkOutput; ax: (input: AxInput) => Ax; html: (tree: Ax) => string; site: (input: SiteInput) => Page[]; needs: (input: NeedsInput) => unknown; rotor: Rotor }> {
  type Call = (p: number, n: number) => bigint;
  let x: { memory: WebAssembly.Memory; alloc(n: number): number; dealloc(p: number, n: number): void; seal_key(p: number, n: number): number; fold_json: Call; walk_json: Call; ax_json: Call; html_json: Call; site_json: Call; needs_json: Call; rotor_json: Call };
  const tz_offset = (p: number, n: number, ms: number) => offset(new TextDecoder().decode(new Uint8Array(x.memory.buffer, p, n)), ms) ?? -2147483648;
  const { instance } = await WebAssembly.instantiate(wasm, { fold_core: { tz_offset } });
  x = instance.exports as unknown as typeof x;
  // this instance's seal key (src/needs.rs `signs`; Consolidator ruling on fold-core#70 at 4019b92: the seal): 32 random bytes, given
  // once, kept by nobody here. Without it the module draws no verdict on an intent.
  {
    const key = crypto.getRandomValues(new Uint8Array(32));
    const p = x.alloc(32);
    new Uint8Array(x.memory.buffer, p, 32).set(key);
    const took = x.seal_key(p, 32);
    new Uint8Array(x.memory.buffer, p, 32).fill(0);
    x.dealloc(p, 32);
    key.fill(0);
    if (took !== 1) throw new Error("fold-core: the module refused its seal key");
  }
  const call = (f: Call, input: unknown) => {
    const bytes = new TextEncoder().encode(JSON.stringify(input));
    const p = x.alloc(bytes.length);
    new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
    const r = f(p, bytes.length);
    x.dealloc(p, bytes.length);
    const op = Number(r >> 32n), on = Number(r & 0xffffffffn);
    const text = new TextDecoder().decode(new Uint8Array(x.memory.buffer, op, on));
    x.dealloc(op, on);
    const out = JSON.parse(text);
    if (out && !Array.isArray(out) && "error" in out) throw new Error(`fold-core: ${out.error}`);
    return out;
  };
  const rotor = rotorOver((input) => call(x.rotor_json, input));
  return { fold: (input) => call(x.fold_json, input), walk: (input) => call(x.walk_json, input), ax: (input) => call(x.ax_json, input), html: (tree) => call(x.html_json, tree).html, site: (input) => call(x.site_json, input), needs: (input) => call(x.needs_json, input), rotor };
}

/** The fold alone, as before `core`. */
export async function load(wasm: BufferSource): Promise<(input: FoldInput) => Folds> {
  return (await core(wasm)).fold;
}
