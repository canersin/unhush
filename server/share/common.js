// Shared by the site (worker.js) and the admin page (admin/worker.js)
import lists from "./lists.json" with { type: "json" };


export const text = (v, n) => (typeof v === "string" ? v.slice(0, n) : "");
const DOMAIN = /^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]*[a-z0-9]$/;
export const PAGE_HEADERS = {
  "content-security-policy": "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  "x-content-type-options": "nosniff",
  "referrer-policy": "no-referrer",
};

export const isDomain = (x) => typeof x === "string" && x.length <= 253 && DOMAIN.test(x);
// The page sends a small square PNG. Only its beginning is checked: it is served as image/png with nosniff, never as anything else.
export function isLogo(v) {
  if (typeof v !== "string" || v.length > 100_000 || !/^iVBORw0KGgo[A-Za-z0-9+/]+={0,2}$/.test(v)) return false;
  try {
    const head = new DataView(Uint8Array.from(atob(v.slice(0, 32)), (c) => c.charCodeAt(0)).buffer);
    return [16, 20].every((at) => head.getUint32(at) >= 16 && head.getUint32(at) <= 256) && atob(v).length > 60;
  } catch {
    return false;
  }
}
export const line = (v, n) => text(v, 1000).replace(/\p{C}/gu, "").trim().slice(0, n);

// lists.json with the changes made on the admin page. They are kept apart, so any of them can be undone.
export async function official(env) {
  const { results } = await env.DB.prepare("SELECT id, data, hidden FROM official ORDER BY rowid").bind().all();
  const changes = new Map(results.map((x) => [x.id, { ...JSON.parse(x.data), id: x.id, changed: true, hidden: x.hidden === 1 }]));
  const shipped = lists.map((l) => ({ ...(changes.get(l.id) ?? l), shipped: true }));
  for (const l of lists) changes.delete(l.id);
  return [...shipped, ...changes.values()];
}

// "12": the picture of a submission. "name-12": one put on an official list; the number changes with the picture, so caches never show the old one.
// `waiting`: also those not approved yet
export async function logoAnswer(env, name, waiting = false) {
  const sent = /^\d{1,9}$/.test(name);
  const query = sent
    ? env.DB.prepare(`SELECT logo FROM submissions WHERE id = ? AND logo <> ''${waiting ? "" : " AND state = 'ok'"}`).bind(Number(name))
    : env.DB.prepare("SELECT logo FROM official WHERE logo <> '' AND json_extract(data, '$.logo') = ?").bind("/logo/" + name);
  const { results } = await query.all();
  if (!results.length) return new Response("not found", { status: 404 });
  const png = Uint8Array.from(atob(results[0].logo), (c) => c.charCodeAt(0));
  return new Response(png, { headers: { ...PAGE_HEADERS, "content-type": "image/png", "cache-control": waiting ? "no-store" : "public, max-age=86400" } });
}

// Ours and the approved submissions, with the votes of the last 90 days; the visitor's own country first
export async function everyList(env, country) {
  const since = new Date(Date.now() - 90 * 864e5).toISOString().slice(0, 10);
  const [ours, sent, votes] = await Promise.all([
    official(env),
    env.DB.prepare("SELECT id, name, about, country, sites, maker, logo <> '' AS pictured FROM submissions WHERE state = 'ok' ORDER BY id DESC LIMIT 200").bind().all(),
    // One provider counts once a day for each answer, so pressing again and again changes little
    env.DB.prepare("SELECT list, good, count(DISTINCT day || ' ' || asn) AS n FROM votes WHERE day >= ? GROUP BY list, good").bind(since).all(),
  ]);
  const both = (x) => ({ tr: x, en: x });
  const all = [...ours.filter((l) => !l.hidden).map(({ hidden, changed, shipped, ...l }) => l), ...sent.results.map((x) => ({ id: "c" + x.id, mode: "Only", community: true, by: x.maker, logo: x.pictured ? "/logo/" + x.id : undefined, country: x.country || undefined, name: both(x.name), about: both(x.about), sites: x.sites.split(" ") }))];
  const count = (id, good) => votes.results.find((v) => v.list === id && v.good === good)?.n;
  return all.map((l) => ({ ...l, good: count(l.id, 1), bad: count(l.id, 0) })).toSorted((a, b) => (b.country === country) - (a.country === country));
}
