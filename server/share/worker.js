// Receives the search result a user chose to send from Unhush. Cloudflare Worker with a D1 database.
// Country and provider come from Cloudflare. The IP address is used only to limit repeated requests and is never stored.
const MAX = 16 * 1024;
const text = (v, n) => (typeof v === "string" ? v.slice(0, n) : "");
const list = (v) => (Array.isArray(v) ? v.slice(0, 200).map((x) => text(x, 60)).join(", ") : "");

export default {
  async fetch(request, env) {
    if (request.method !== "POST") return new Response("Unhush", { status: 405 });
    if (Number(request.headers.get("content-length") ?? MAX + 1) > MAX) return new Response("too large", { status: 413 });
    const from = request.headers.get("cf-connecting-ip") ?? "";
    if (!(await env.LIMIT.limit({ key: from })).success) return new Response("slow down", { status: 429 });
    let r;
    try {
      const body = await request.text();
      if (body.length > MAX) return new Response("too large", { status: 413 });
      r = JSON.parse(body);
    } catch {
      return new Response("bad request", { status: 400 });
    }
    if (!r || typeof r !== "object" || !/^\d+\.\d+\.\d+$/.test(r.app) || !/^[A-Za-z]{1,20}$/.test(r.result)) return new Response("bad request", { status: 400 });
    const cf = request.cf ?? {};
    await env.DB.prepare(
      "INSERT INTO results (day, country, asn, provider, app, engine, os, result, method, deep, tried, dns, ports, other_programs, log) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
      .bind(
        new Date().toISOString().slice(0, 10), text(cf.country, 2), Number(cf.asn) || 0, text(cf.asOrganization, 100),
        r.app, text(r.engine, 40), text(r.os, 40), r.result, text(r.method, 60), r.deep ? 1 : 0, list(r.tried),
        r.dns ? 1 : 0, text(r.ports, 100), list(r.other_programs), text(r.log, 4000),
      )
      .run();
    return new Response("ok");
  },
};
