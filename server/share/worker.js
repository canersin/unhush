// Receives the search result a user chose to send from Unhush, and tells which methods worked for others on the same provider, then in the same country. Cloudflare Worker with a D1 database.
// Country and provider come from Cloudflare. The IP address is used only to limit repeated requests and is never stored.
const MAX = 16 * 1024;
const text = (v, n) => (typeof v === "string" ? v.slice(0, n) : "");
const list = (v) => (Array.isArray(v) ? v.slice(0, 200).map((x) => text(x, 160)).join(", ") : "");

export default {
  async fetch(request, env) {
    const { pathname, searchParams } = new URL(request.url);
    const popular = request.method === "GET" && pathname === "/methods";
    if (request.method !== "POST" && !popular) return new Response("Unhush", { status: 405 });
    if (!popular && Number(request.headers.get("content-length") ?? MAX + 1) > MAX) return new Response("too large", { status: 413 });
    const from = request.headers.get("cf-connecting-ip") ?? "";
    if (!(await env.LIMIT.limit({ key: from })).success) return new Response("slow down", { status: 429 });
    const cf = request.cf ?? {};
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
      if (body.length > MAX) return new Response("too large", { status: 413 });
      r = JSON.parse(body);
    } catch {
      return new Response("bad request", { status: 400 });
    }
    if (!r || typeof r !== "object" || !/^\d+\.\d+\.\d+$/.test(r.app) || !/^[A-Za-z]{1,20}$/.test(r.result)) return new Response("bad request", { status: 400 });
    await env.DB.prepare(
      "INSERT INTO results (day, country, asn, provider, app, engine, os, result, method, deep, tried, dns, ports, other_programs, log, system, before, seconds) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
      .bind(
        new Date().toISOString().slice(0, 10), text(cf.country, 2), Number(cf.asn) || 0, text(cf.asOrganization, 100),
        r.app, text(r.engine, 40), text(r.os, 40), r.result, text(r.method, 60), r.deep ? 1 : 0, list(r.tried),
        r.dns ? 1 : 0, text(r.ports, 100), list(r.other_programs), text(r.log, 4000),
        text(r.system, 60), list(r.before), Number.isInteger(r.seconds) && r.seconds >= 0 && r.seconds < 1e5 ? r.seconds : null,
      )
      .run();
    return new Response("ok");
  },
};
