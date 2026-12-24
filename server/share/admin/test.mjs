// node server/share/admin/test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import admin from "./worker.js";
import site from "../worker.js";
import lists from "../lists.json" with { type: "json" };

const db = new DatabaseSync(":memory:");
db.exec(readFileSync(new URL("../schema.sql", import.meta.url), "utf8"));
const env = {
  ASSETS: { fetch: async () => new Response("page") },
  LIMIT: { limit: async () => ({ success: true }) },
  DB: { prepare: (sql) => ({ bind: (...v) => ({ run: async () => db.prepare(sql).run(...v), all: async () => ({ results: db.prepare(sql).all(...v) }) }) }) },
};
const owner = { access: {} };
const go = (path, body, { ctx = owner, origin = "https://admin", base = "https://admin", e = env } = {}) => {
  const data = body && JSON.stringify(body);
  return admin.fetch(new Request(base + path, { method: data ? "POST" : "GET", body: data, headers: data ? { origin, "content-length": String(Buffer.byteLength(data)) } : {} }), e, ctx);
};
const status = async (...a) => (await go(...a)).status;
const seen = async () => (await (await site.fetch(new Request("https://x/lists?all"), env)).json()).lists;
const find = async (id) => (await seen()).find((l) => l.id === id);

// Nobody gets in without Access
for (const path of ["/", "/data", "/admin.js", "/logo/1"]) assert.equal(await status(path, null, { ctx: {} }), 403, path);
assert.equal(await status("/approve", { id: 1 }, { ctx: {} }), 403);
const local = { ...env, LOCAL: "yes" };
assert.equal(await status("/data", null, { ctx: {}, e: local }), 403, "LOCAL opens nothing on another name");
assert.equal(await status("/data", null, { ctx: {}, e: local, base: "http://127.0.0.1:8790" }), 200);
assert.equal(await status("/data", null, { ctx: {}, base: "http://127.0.0.1:8790" }), 403);
assert.equal(await status("/hide", { id: "discord" }, { origin: "https://evil.example" }), 403, "another site cannot use the owner's sign-in");
assert.match((await go("/")).headers.get("content-security-policy"), /frame-ancestors 'none'/);

const PNG = "iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAYAAAAf8/9hAAAAFUlEQVR4nGP4TyFgGDVg1IBRAwYLAAAgHv4QkZDJkQAAAABJRU5ErkJggg==";
const before = await seen();
assert.equal(before.length, lists.length);

const mine = { name: { tr: " Oyunum ", en: "" }, about: { tr: "", en: "" }, mode: "Only", app: true, kind: "play", color: "#112233", country: "", sites: ["a.com", "a.com", "b.com"], picture: PNG };
assert.equal(await status("/save", mine), 200);
const added = (await seen()).find((l) => l.name.tr === "Oyunum");
assert.deepEqual([added.name.en, added.sites, added.app, added.kind], ["Oyunum", ["a.com", "b.com"], true, "play"]);
assert.ok(!("shipped" in added || "changed" in added || "hidden" in added));
assert.match(added.logo, /^\/logo\/[a-z0-9-]+$/);
const picture = await site.fetch(new Request("https://x" + added.logo), env);
assert.equal(Buffer.from(await picture.arrayBuffer()).toString("base64"), PNG);
for (const bad of [{ name: { tr: "" } }, { name: 5 }, { mode: "All" }, { kind: "<b>" }, { app: 1 }, { color: "red" }, { country: "tr" }, { sites: [] }, { sites: ["<b>"] }, { sites: "a.com" }, { picture: "PHN2Zz4=" }, { picture: 5 }, { id: "nobody" }, { id: 5 }])
  assert.equal(await status("/save", { ...mine, ...bad }), 400, JSON.stringify(bad));

const { logo, ...discord } = await find("discord");
assert.equal(await status("/save", { ...discord, sites: ["discord.com"], about: undefined, picture: "" }), 200);
assert.deepEqual([(await find("discord")).sites, (await find("discord")).logo], [["discord.com"], logo], "the picture stays when none is sent");
assert.equal((await seen()).findIndex((l) => l.id === "discord"), before.findIndex((l) => l.id === "discord"), "so does its place");
assert.equal(await status("/hide", { id: "discord" }), 200);
assert.equal(await find("discord"), undefined);
assert.equal(await status("/show", { id: "discord" }), 200);
assert.deepEqual((await find("discord")).sites, ["discord.com"], "hiding keeps the change");
assert.equal(await status("/reset", { id: "discord" }), 200);
assert.equal(await status("/reset", { id: added.id }), 400, "a list that exists only here is never lost");
assert.equal(await status("/hide", { id: "roblox" }), 200);
assert.equal(await status("/show", { id: "roblox" }), 200);
assert.equal(await status("/hide", { id: added.id }), 200);
assert.deepEqual(await seen(), before, "everything can be undone");

db.exec(`INSERT INTO submissions (name, about, country, sites, maker, email, logo) VALUES ('Liste', '', '', 'a.com', 'Ali', 'ali@example.com', '${PNG}')`);
assert.equal((await (await go("/data")).json()).sent[0].email, "ali@example.com");
assert.equal(await status("/logo/1"), 200, "the owner sees the picture before approving");
assert.equal((await site.fetch(new Request("https://x/logo/1"), env)).status, 404, "others do not");
for (const id of ["1", null, 1.5, undefined]) assert.equal(await status("/approve", { id }), 400);
assert.equal(await status("/approve", { id: 1 }), 200);
assert.equal((await find("c1")).name.tr, "Liste");
assert.equal(await status("/refuse", { id: 1 }), 200);
assert.equal(await find("c1"), undefined);
assert.deepEqual({ ...db.prepare("SELECT state, email, logo FROM submissions").get() }, { state: "no", email: "", logo: "" });
assert.equal(await status("/approve", { id: 1 }), 200);
assert.equal(await find("c1"), undefined, "what was refused stays refused");
assert.equal(await status("/other", { id: "discord" }), 400);
assert.equal(await status("/data", { x: "x".repeat(200_000) }), 413);
console.log("ok");
