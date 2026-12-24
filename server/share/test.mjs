// node server/share/test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import worker from "./worker.js";

const db = new DatabaseSync(":memory:");
db.exec(readFileSync(new URL("schema.sql", import.meta.url), "utf8"));
let allowed = true;
const env = {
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
for (const bad of ["", "x", "null", "[]", { ...good, app: "<b>" }, { ...good, result: 5 }]) assert.equal(await send(bad), 400);
assert.equal(await send({ ...good, log: "x".repeat(20000) }), 413);
assert.equal(await send({ ...good, tried: { a: 1 }, method: ["x"], log: 7 }), 200, "odd types are dropped");
assert.equal(await send("", "GET"), 405);

const ask = async (engine, asn = 9121) => {
  const request = new Request("https://x/methods?engine=" + encodeURIComponent(engine), { headers: { "cf-connecting-ip": "203.0.113.7" } });
  Object.defineProperty(request, "cf", { value: { asn } });
  const answer = await worker.fetch(request, env);
  return answer.status === 200 ? answer.json() : answer.status;
};
const count = db.prepare("SELECT count(*) n FROM results").get().n;
const real = { ...good, engine: "zapret2 v1.0.9" };
for (const [method, n] of [["a", 3], ["b", 4], ["rare", 2]]) for (let i = 0; i < n; i++) await send({ ...real, method });
for (let i = 0; i < 9; i++) await send({ ...real, method: "failed", result: "NoneWorked" });
assert.deepEqual(await ask("zapret2"), ["b", "a"], "most reported first, rare and failed ones left out");
assert.deepEqual(await ask("zapret2", 1), []);
assert.deepEqual(await ask("ByeDPI"), []);
assert.equal(await ask("%"), 400);
allowed = false;
assert.equal(await ask("zapret2"), 429);
assert.equal(await send(good), 429);
assert.equal(db.prepare("SELECT count(*) n FROM results").get().n, count + 18);
console.log("ok");
