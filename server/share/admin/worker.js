// The owner's page: approves what people sent, changes the official lists, shows the reports.
import { PAGE_HEADERS, isDomain, isLogo, line, logoAnswer, official } from "../common.js";

const SITE = "https://unhush-share.unhush.workers.dev";
const MAX = 160 * 1024; // a list with its picture
const HEADERS = {
  ...PAGE_HEADERS,
  "content-security-policy": `default-src 'none'; script-src 'self'; style-src 'self' ${SITE}; img-src 'self' ${SITE}; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`,
  "cross-origin-resource-policy": "same-origin",
  "cache-control": "no-store",
};
const KINDS = ["social", "play", "shop", "bank", "other"];
const LOCKED = "Kilitli. Bu sayfa yalnızca Cloudflare Access girişiyle açılır.\nLocked. This page opens only through Cloudflare Access.";

// ctx.access exists only when Cloudflare Access let the visitor in. LOCAL is given only by open.sh, never deployed;
// the name check keeps other sites from reaching the page through a name that points to this computer.
const isOwner = (url, env, ctx) => Boolean(ctx.access) || (env.LOCAL === "yes" && ["127.0.0.1", "localhost"].includes(url.hostname));

async function everything(env) {
  const all = (sql) => env.DB.prepare(sql).bind().all().then((x) => x.results);
  const [lists, sent, problems, results] = await Promise.all([
    official(env),
    all("SELECT id, day, from_country, provider, name, about, country, sites, maker, email, state, logo <> '' AS pictured FROM submissions WHERE state IN ('new', 'ok') ORDER BY id DESC LIMIT 700"),
    all("SELECT site, kind, country, count(DISTINCT asn) AS providers, count(*) AS reports, max(day) AS last FROM problems WHERE day >= date('now', '-90 days') GROUP BY site, kind, country ORDER BY providers DESC, reports DESC LIMIT 100"),
    all("SELECT country, provider, result, method, count(*) AS n, max(day) AS last FROM results WHERE day >= date('now', '-90 days') GROUP BY country, provider, result, method ORDER BY n DESC LIMIT 500"),
  ]);
  return { lists, sent, problems, results };
}

// The list as it is stored, or null when something in it is wrong
function readList(r) {
  const both = (v, n) => {
    const tr = line(v?.tr, n);
    return { tr, en: line(v?.en, n) || tr };
  };
  const name = both(r.name, 60);
  const sites = Array.isArray(r.sites) ? [...new Set(r.sites)] : [];
  const good =
    name.tr && ["Only", "Except"].includes(r.mode) && typeof r.app === "boolean" && (!r.app || KINDS.includes(r.kind)) &&
    /^([A-Z]{2})?$/.test(r.country ?? "") && /^#[0-9a-f]{6}$/i.test(r.color) && sites.length > 0 && sites.length <= 500 && sites.every(isDomain);
  if (!good) return null;
  return { mode: r.mode, name, about: both(r.about, 120), sites, color: r.color, country: r.country || undefined, ...(r.app && { app: true, kind: r.kind }) };
}

// Answers true when done, false when the request makes no sense
async function change(env, what, r) {
  const run = (sql, ...v) => env.DB.prepare(sql).bind(...v).run();
  if (what === "/approve" || what === "/refuse") {
    if (!Number.isSafeInteger(r.id)) return false;
    // Refused or taken down: the sender's e-mail and picture are erased
    if (what === "/approve") await run("UPDATE submissions SET state = 'ok' WHERE id = ? AND state = 'new'", r.id);
    else await run("UPDATE submissions SET state = 'no', email = '', logo = '' WHERE id = ?", r.id);
    return true;
  }
  const old = r.id === undefined ? undefined : (await official(env)).find((l) => l.id === r.id);
  if (r.id !== undefined && !old) return false;
  if (what === "/save") {
    const list = readList(r);
    const picture = r.picture ?? "";
    if (!list || (picture !== "" && !isLogo(picture))) return false;
    const id = old?.id ?? "own-" + crypto.randomUUID();
    list.logo = picture ? `/logo/${id}-${Date.now()}` : old?.logo;
    await run(
      "INSERT INTO official (id, data, logo) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET data = ?2, logo = CASE ?3 WHEN '' THEN logo ELSE ?3 END",
      id, JSON.stringify(list), picture,
    );
    return true;
  }
  if (!old) return false;
  if (what === "/hide" || what === "/show") {
    const { id, changed, hidden, shipped, ...list } = old;
    await run("INSERT INTO official (id, data, hidden) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET hidden = ?3", id, JSON.stringify(list), what === "/hide" ? 1 : 0);
    return true;
  }
  // Back to what lists.json says; a list that exists only here would be lost, so it can only be hidden
  if (what === "/reset" && old.shipped) {
    await run("DELETE FROM official WHERE id = ?", r.id);
    return true;
  }
  return false;
}

async function answer(request, env, ctx) {
  const url = new URL(request.url);
  const say = (text, status) => new Response(text, { status, headers: { "content-type": "text/plain; charset=utf-8" } });
  if (!isOwner(url, env, ctx)) return say(LOCKED, 403);
  if (["GET", "HEAD"].includes(request.method)) {
    if (url.pathname === "/data") return Response.json(await everything(env));
    const logo = /^\/logo\/([a-z0-9-]{1,80})$/.exec(url.pathname);
    return logo ? logoAnswer(env, logo[1], true) : env.ASSETS.fetch(request);
  }
  if (request.method !== "POST") return say("bad method", 405);
  // The sign-in travels with every request, also with one that another site makes the browser send
  if (request.headers.get("origin") !== url.origin) return say("wrong origin", 403);
  if (Number(request.headers.get("content-length") ?? MAX + 1) > MAX) return say("too large", 413);
  let r;
  try {
    r = JSON.parse(await request.text());
  } catch {}
  if (!r || typeof r !== "object" || !(await change(env, url.pathname, r))) return say("bad request", 400);
  return say("ok", 200);
}

export default {
  async fetch(request, env, ctx) {
    const from = await answer(request, env, ctx);
    const to = new Response(from.body, from);
    for (const [k, v] of Object.entries(HEADERS)) to.headers.set(k, v);
    return to;
  },
};
