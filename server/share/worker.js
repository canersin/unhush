// Receives the search result or the site problem a user chose to send from Unhush, tells which methods worked for others on the same provider, then in the same country, and runs the community site (public/): lists.json plus the approved submissions. Cloudflare Worker with a D1 database.
// Country and provider come from Cloudflare. The IP address is used only to limit repeated requests and is never stored.
import lists from "./lists.json" with { type: "json" };

const MAX = 16 * 1024;
const MAX_SUBMIT = 120 * 1024; // carries a picture
const text = (v, n) => (typeof v === "string" ? v.slice(0, n) : "");
const list = (v) => (Array.isArray(v) ? v.slice(0, 200).map((x) => text(x, 160)).join(", ") : "");
const VERSION = /^\d+\.\d+\.\d+$/;
const DOMAIN = /^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]*[a-z0-9]$/;
const PAGE_HEADERS = {
  "content-security-policy": "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  "x-content-type-options": "nosniff",
  "referrer-policy": "no-referrer",
};
// The app is signed with this key on GitHub and in our F-Droid repository
const KEY = "BB:2A:71:1B:B3:DA:55:84:21:37:8C:1A:E2:64:7D:E2:6B:4E:F7:16:E4:0D:FC:BF:96:01:CA:E6:18:95:71:46";
const ANDROID_APPS = ["app.unhush", "io.github.canersin.unhush"].map((package_name) => ({
  relation: ["delegate_permission/common.handle_all_urls"],
  target: { namespace: "android_app", package_name, sha256_cert_fingerprints: [KEY] },
}));

const isDomain = (x) => typeof x === "string" && x.length <= 253 && DOMAIN.test(x);
const EMAIL = /^[^\s@<>"',;]{1,64}@(?:[a-z0-9-]+\.)+[a-z]{2,}$/i;
// The page sends a small square PNG. Only its beginning is checked: it is served as image/png with nosniff, never as anything else.
function isLogo(v) {
  if (typeof v !== "string" || v.length > 100_000 || !/^iVBORw0KGgo[A-Za-z0-9+/]+={0,2}$/.test(v)) return false;
  try {
    const head = new DataView(Uint8Array.from(atob(v.slice(0, 32)), (c) => c.charCodeAt(0)).buffer);
    return [16, 20].every((at) => head.getUint32(at) >= 16 && head.getUint32(at) <= 256) && atob(v).length > 60;
  } catch {
    return false;
  }
}
const line = (v, n) => text(v, 1000).replace(/\p{C}/gu, "").trim().slice(0, n);

// Ours and the approved submissions, with the votes of the last 90 days; the visitor's own country first
async function everyList(env, country) {
  const since = new Date(Date.now() - 90 * 864e5).toISOString().slice(0, 10);
  const [sent, votes] = await Promise.all([
    env.DB.prepare("SELECT id, name, about, country, sites, maker, logo <> '' AS pictured FROM submissions WHERE state = 'ok' ORDER BY id DESC LIMIT 200").bind().all(),
    // One provider counts once a day for each answer, so pressing again and again changes little
    env.DB.prepare("SELECT list, good, count(DISTINCT day || ' ' || asn) AS n FROM votes WHERE day >= ? GROUP BY list, good").bind(since).all(),
  ]);
  const both = (x) => ({ tr: x, en: x });
  const all = [...lists, ...sent.results.map((x) => ({ id: "c" + x.id, mode: "Only", community: true, by: x.maker, logo: x.pictured ? "/logo/" + x.id : undefined, country: x.country || undefined, name: both(x.name), about: both(x.about), sites: x.sites.split(" ") }))];
  const count = (id, good) => votes.results.find((v) => v.list === id && v.good === good)?.n;
  return all.map((l) => ({ ...l, good: count(l.id, 1), bad: count(l.id, 0) })).toSorted((a, b) => (b.country === country) - (a.country === country));
}

export default {
  async fetch(request, env) {
    const { pathname, searchParams } = new URL(request.url);
    const get = ["GET", "HEAD"].includes(request.method);
    // Lets Android open those links in the app itself
    if (get && pathname === "/.well-known/assetlinks.json") return Response.json(ANDROID_APPS);
    const popular = get && pathname === "/methods";
    const community = get && pathname === "/lists";
    const logo = get && /^\/logo\/(\d{1,9})$/.exec(pathname);
    if (logo) {
      const { results } = await env.DB.prepare("SELECT logo FROM submissions WHERE id = ? AND state = 'ok' AND logo <> ''").bind(Number(logo[1])).all();
      if (!results.length) return new Response("not found", { status: 404 });
      const png = Uint8Array.from(atob(results[0].logo), (c) => c.charCodeAt(0));
      return new Response(png, { headers: { ...PAGE_HEADERS, "content-type": "image/png", "cache-control": "public, max-age=86400" } });
    }
    if (get && !popular && !community) {
      // A shared list (/l) travels after the "#", which browsers never send: the page is the same for everyone
      const file = await env.ASSETS.fetch(pathname === "/l" ? new URL("/", request.url) : request);
      const answer = new Response(file.body, file);
      for (const [k, v] of Object.entries(PAGE_HEADERS)) answer.headers.set(k, v);
      return answer;
    }
    if (request.method !== "POST" && !get) return new Response("Unhush", { status: 405 });
    const max = pathname === "/submit" ? MAX_SUBMIT : MAX;
    if (!get && Number(request.headers.get("content-length") ?? max + 1) > max) return new Response("too large", { status: 413 });
    const from = request.headers.get("cf-connecting-ip") ?? "";
    if (!(await env.LIMIT.limit({ key: from })).success) return new Response("slow down", { status: 429 });
    const cf = request.cf ?? {};
    if (community) return Response.json(await everyList(env, cf.country));
    if (popular) {
      const engine = searchParams.get("engine") ?? "";
      if (!/^[A-Za-z0-9]{1,20}$/.test(engine)) return new Response("bad request", { status: 400 });
      const since = new Date(Date.now() - 90 * 864e5).toISOString().slice(0, 10);
      const { results } = await env.DB.prepare(
        // The app tests each one before using it, so a single report is enough: this only decides what is tried first
        "SELECT method FROM results WHERE ((asn = ?1 AND asn > 0) OR (country = ?2 AND country <> '')) AND engine LIKE ?3 AND result = 'Found' AND day >= ?4 GROUP BY method ORDER BY sum(asn = ?1 AND asn > 0) DESC, count(*) DESC LIMIT 5",
      )
        .bind(Number(cf.asn) || 0, text(cf.country, 2), engine + " %", since)
        .all();
      return Response.json(results.map((x) => x.method));
    }
    let r;
    try {
      const body = await request.text();
      if (body.length > max) return new Response("too large", { status: 413 });
      r = JSON.parse(body);
    } catch {
      return new Response("bad request", { status: 400 });
    }
    const day = new Date().toISOString().slice(0, 10);
    const place = [day, text(cf.country, 2), Number(cf.asn) || 0, text(cf.asOrganization, 100)];
    if (pathname === "/vote") {
      if (typeof r?.id !== "string" || typeof r.good !== "boolean" || !(await everyList(env)).some((l) => l.id === r.id)) return new Response("bad request", { status: 400 });
      await env.DB.prepare("INSERT INTO votes (day, country, asn, list, good) VALUES (?,?,?,?,?)").bind(day, place[1], place[2], r.id, r.good ? 1 : 0).run();
      return new Response("ok");
    }
    if (pathname === "/submit") {
      const name = line(r?.name, 60);
      const sites = Array.isArray(r?.sites) ? [...new Set(r.sites)] : [];
      const maker = line(r?.by, 40);
      const email = line(r?.email, 254);
      const picture = r?.logo ?? "";
      const good = name && maker && EMAIL.test(email) && (picture === "" || isLogo(picture)) && sites.length > 0 && sites.length <= 500 && sites.every(isDomain) && /^([A-Z]{2})?$/.test(r.country ?? "");
      if (!good) return new Response("bad request", { status: 400 });
      // A flood must not fill the database: past this many unread ones, new ones are refused
      const { results } = await env.DB.prepare("SELECT count(*) AS n FROM submissions WHERE state = 'new'").bind().all();
      if (results[0].n >= 500) return new Response("try later", { status: 503 });
      await env.DB.prepare("INSERT INTO submissions (day, from_country, asn, provider, name, about, country, sites, maker, email, logo) VALUES (?,?,?,?,?,?,?,?,?,?,?)")
        .bind(...place, name, line(r.about, 120), r.country ?? "", sites.join(" "), maker, email, picture)
        .run();
      return new Response("ok");
    }
    if (pathname === "/problem") {
      if ((r?.app !== "web" && !VERSION.test(r?.app)) || !isDomain(r.site) || !["blocked", "broken"].includes(r.kind)) return new Response("bad request", { status: 400 });
      await env.DB.prepare("INSERT INTO problems (day, country, asn, provider, app, os, site, kind) VALUES (?,?,?,?,?,?,?,?)")
        .bind(...place, r.app, text(r.os, 40), r.site, r.kind)
        .run();
      return new Response("ok");
    }
    if (!r || typeof r !== "object" || !VERSION.test(r.app) || !/^[A-Za-z]{1,20}$/.test(r.result)) return new Response("bad request", { status: 400 });
    await env.DB.prepare(
      "INSERT INTO results (day, country, asn, provider, app, engine, os, result, method, deep, tried, dns, ports, other_programs, log, system, before, seconds) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
      .bind(
        ...place,
        r.app, text(r.engine, 40), text(r.os, 40), r.result, text(r.method, 60), r.deep ? 1 : 0, list(r.tried),
        r.dns ? 1 : 0, text(r.ports, 100), list(r.other_programs), text(r.log, 4000),
        text(r.system, 60), list(r.before), Number.isInteger(r.seconds) && r.seconds >= 0 && r.seconds < 1e5 ? r.seconds : null,
      )
      .run();
    return new Response("ok");
  },
};
