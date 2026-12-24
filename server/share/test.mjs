// node server/share/test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import worker from "./worker.js";

const db = new DatabaseSync(":memory:");
db.exec(readFileSync(new URL("schema.sql", import.meta.url), "utf8"));
let allowed = true;
const env = {
  ASSETS: { fetch: async (x) => new Response(new URL(x.url ?? x).pathname) },
  LIMIT: { limit: async () => ({ success: allowed }) },
  DB: { prepare: (sql) => ({ bind: (...v) => ({ run: async () => db.prepare(sql).run(...v), all: async () => ({ results: db.prepare(sql).all(...v) }) }) }) },
};
const send = async (body, method = "POST") => {
  const data = typeof body === "string" ? body : JSON.stringify(body);
  const headers = { "content-length": String(Buffer.byteLength(data)), "cf-connecting-ip": "203.0.113.7" };
  const request = new Request("https://x/", { method, headers, body: method === "POST" ? data : undefined });
  Object.defineProperty(request, "cf", { value: { country: "TR", asn: 9121, asOrganization: "TTNet" } });
  return (await worker.fetch(request, env)).status;
};
const good = { app: "0.1.3", engine: "zapret2", os: "linux x86_64", result: "Found", method: "record-mid", tried: ["record-mid 3/3"], dns: true, log: "'); DROP TABLE results; --" };

assert.equal(await send(good), 200);
const row = db.prepare("SELECT * FROM results").get();
assert.deepEqual([row.provider, row.asn, row.country, row.method, row.tried], ["TTNet", 9121, "TR", "record-mid", "record-mid 3/3"]);
assert.ok(!JSON.stringify(row).includes("203.0.113.7"), "the address must not be stored");
assert.deepEqual([row.system, row.before, row.seconds], ["", "", null], "older versions do not send these");
assert.equal(await send({ ...good, system: "Android 17, root", before: ["discord.com: open", "own site: reset"], seconds: 8 }), 200);
const full = db.prepare("SELECT * FROM results ORDER BY id DESC").get();
assert.deepEqual([full.system, full.before, full.seconds], ["Android 17, root", "discord.com: open, own site: reset", 8]);
assert.equal(await send({ ...good, seconds: "x", before: 5 }), 200);
for (const bad of ["", "x", "null", "[]", { ...good, app: "<b>" }, { ...good, result: 5 }]) assert.equal(await send(bad), 400);
assert.equal(await send({ ...good, log: "x".repeat(20000) }), 413);
assert.equal(await send({ ...good, tried: { a: 1 }, method: ["x"], log: 7 }), 200, "odd types are dropped");
assert.equal(await send("", "PUT"), 405);

const ask = async (engine, asn = 9121, country = "TR") => {
  const request = new Request("https://x/methods?engine=" + encodeURIComponent(engine), { headers: { "cf-connecting-ip": "203.0.113.7" } });
  Object.defineProperty(request, "cf", { value: { asn, country } });
  const answer = await worker.fetch(request, env);
  return answer.status === 200 ? answer.json() : answer.status;
};
const count = db.prepare("SELECT count(*) n FROM results").get().n;
const real = { ...good, engine: "zapret2 v1.0.9" };
for (const [method, n] of [["a", 3], ["b", 4], ["rare", 2]]) for (let i = 0; i < n; i++) await send({ ...real, method });
for (let i = 0; i < 9; i++) await send({ ...real, method: "failed", result: "NoneWorked" });
assert.deepEqual(await ask("zapret2"), ["b", "a", "rare"], "most reported first, failed ones left out");
db.exec("INSERT INTO results (day, country, asn, engine, result, method) SELECT day, 'TR', 1, engine, 'Found', 'rare' FROM results WHERE method = 'b'");
db.exec("INSERT INTO results (day, country, asn, engine, result, method) SELECT day, '', 0, engine, 'Found', 'unknown' FROM results WHERE method = 'b'");
assert.deepEqual(await ask("zapret2"), ["b", "a", "rare"], "own provider before the rest of the country");
assert.deepEqual(await ask("zapret2", 2), ["rare", "b", "a"], "a new provider gets the country's list");
assert.deepEqual(await ask("zapret2", 2, "DE"), []);
assert.deepEqual(await ask("zapret2", 0, ""), [], "unknown places are not mixed together");
assert.deepEqual(await ask("ByeDPI"), []);
assert.equal(await ask("%"), 400);

const call = async (path, body, country = "TR") => {
  const data = body && JSON.stringify(body);
  const headers = { "cf-connecting-ip": "203.0.113.7", ...(data && { "content-length": String(Buffer.byteLength(data)) }) };
  const request = new Request("https://x" + path, { method: data ? "POST" : "GET", headers, body: data });
  Object.defineProperty(request, "cf", { value: { country, asn: 9121, asOrganization: "TTNet" } });
  return worker.fetch(request, env);
};
const problem = { app: "0.1.7", os: "linux x86_64", site: "example.com", kind: "blocked" };
assert.equal((await call("/problem", problem)).status, 200);
assert.equal((await call("/problem", { ...problem, kind: "broken", site: "a-b.example.co.uk" })).status, 200);
for (const bad of [{ site: "<b>.com" }, { site: "1.2.3.4" }, { site: "a b.com" }, { site: "x" }, { site: ["a.com"] }, { site: "a.".repeat(200) + "com" }, { kind: "other" }, { app: 5 }])
  assert.equal((await call("/problem", { ...problem, ...bad })).status, 400, JSON.stringify(bad));
const problems = db.prepare("SELECT * FROM problems").all();
assert.deepEqual(problems.map((p) => [p.site, p.kind, p.country, p.asn]), [["example.com", "blocked", "TR", 9121], ["a-b.example.co.uk", "broken", "TR", 9121]]);
assert.ok(!JSON.stringify(problems).includes("203.0.113.7"));

const served = await (await call("/lists")).json();
const { country: where, lists: all } = await (await call("/lists?all")).json();
assert.equal(where, "TR");
for (const nowhere of ["", "T1", "XX"]) assert.equal((await (await call("/lists?all", null, nowhere)).json()).country, "");
assert.equal(served[0].country, "TR");
const seenFrom = async (country, path = "/lists") => (await (await call(path, null, country)).json()).map((l) => l.country);
assert.ok(served.every((l) => !l.country || l.country === "TR") && served.some((l) => !l.country));
assert.deepEqual(new Set(await seenFrom("RU")), new Set(["RU", undefined]), "only the visitor's own country");
for (const nowhere of ["US", "T1", ""]) assert.deepEqual(new Set(await seenFrom(nowhere)), new Set([undefined]), "nothing local elsewhere");
assert.ok(["TR", "RU"].every((c) => all.some((l) => l.country === c)), "?all has every country");
for (const l of all) {
  assert.ok(l.id && l.name.tr && l.name.en && (l.app || (l.about.tr && l.about.en)) && ["Only", "Except"].includes(l.mode) && l.sites.length, l.name.en);
  assert.equal(new Set(l.sites).size, l.sites.length, "listed twice in " + l.name.en);
  for (const site of l.sites) assert.match(site, /^(?!www\.)(?:[a-z0-9-]+\.)+[a-z]{2,}$/, l.name.en);
}
assert.equal(new Set(all.map((l) => l.id)).size, all.length);
const shared = await call("/l");
assert.match(shared.headers.get("content-security-policy"), /default-src 'none'/);
assert.equal(await shared.text(), "/");

const PNG = "iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAYAAAAf8/9hAAAAFUlEQVR4nGP4TyFgGDVg1IBRAwYLAAAgHv4QkZDJkQAAAABJRU5ErkJggg==";
const sent = { name: " Oyun\n siteleri ", about: "", country: "TR", sites: ["a.com", "b.com", "a.com"], by: "Ali", email: "ali@example.com", logo: PNG };
assert.equal((await call("/submit", sent)).status, 200);
for (const bad of [{ name: "" }, { by: "" }, { by: undefined }, { email: "" }, { email: undefined }, { email: "ali" }, { email: "<b>@x.com" }, { logo: "PHN2Zz4=" }, { logo: 5 }, { logo: PNG + "<" }, { logo: PNG.slice(0, 20) }, { name: 5 }, { country: "tr'" }, { sites: [] }, { sites: "a.com" }, { sites: ["<b>"] }, { sites: [["a.com"]] }, { sites: Array(501).fill(0).map((_, i) => `s${i}.com`) }])
  assert.equal((await call("/submit", { ...sent, ...bad })).status, 400, JSON.stringify(bad).slice(0, 60));
const find = async () => (await (await call("/lists")).json()).find((l) => l.id === "c1");
assert.equal(await find(), undefined, "waits for approval");
assert.equal((await call("/logo/1")).status, 404, "so does its picture");
assert.equal((await call("/vote", { id: "c1", good: true })).status, 400);
db.exec("UPDATE submissions SET state = 'ok'");
assert.deepEqual(await find(), { id: "c1", mode: "Only", community: true, by: "Ali", logo: "/logo/1", country: "TR", name: { tr: "Oyun siteleri", en: "Oyun siteleri" }, about: { tr: "", en: "" }, sites: ["a.com", "b.com"] });
const picture = await call("/logo/1");
assert.deepEqual([picture.headers.get("content-type"), picture.headers.get("x-content-type-options")], ["image/png", "nosniff"]);
assert.equal(Buffer.from(await picture.arrayBuffer()).toString("base64"), PNG);
assert.ok(!(await (await call("/lists")).text()).includes("example.com"), "the e-mail is never shown");
for (const good of [true, true, false]) assert.equal((await call("/vote", { id: "c1", good })).status, 200);
assert.equal((await call("/vote", { id: "c1", good: 1 })).status, 400);
assert.deepEqual([(await find()).good, (await find()).bad], [1, 1], "one provider counts once a day");
db.exec("INSERT INTO submissions (state) SELECT 'new' FROM (WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 500) SELECT i FROM n)");
assert.equal((await call("/submit", sent)).status, 503);
assert.equal((await (await call("/.well-known/assetlinks.json")).json()).length, 2);

allowed = false;
assert.equal((await call("/problem", problem)).status, 429);
assert.equal(await ask("zapret2"), 429);
assert.equal(await send(good), 429);
assert.equal(db.prepare("SELECT count(*) n FROM results").get().n, count + 26);
console.log("ok");
