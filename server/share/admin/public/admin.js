"use strict";
const SITE = "https://unhush-share.unhush.workers.dev";
const $ = (id) => document.getElementById(id);
const el = (tag, props = {}, ...children) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
};
const KINDS = { social: "Sosyal", play: "Oyun ve eğlence", shop: "Alışveriş", bank: "Banka", other: "Diğer" };
const RESULTS = { Found: "Bulundu", NoneWorked: "Hiçbiri açmadı" };
const regions = new Intl.DisplayNames("tr", { type: "region" });
const place = (code) => (/^[A-Z]{2}$/.test(code ?? "") ? regions.of(code) : "");
const words = (...parts) => parts.filter(Boolean).join(" · ");
const COUNTRIES = [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].flatMap((a) => [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((b) => a + b)).filter((c) => regions.of(c) !== c && !["EU", "EZ", "UN", "ZZ", "XA", "XB", "QO"].includes(c));
$("country").append(el("option", { value: "", textContent: "Hepsi" }), ...COUNTRIES.map((c) => el("option", { value: c, textContent: regions.of(c) })).sort((a, b) => a.textContent.localeCompare(b.textContent, "tr")));

let data = null, view = "sent", editing = null;

const say = (text, bad = false) => {
  $("state").textContent = text;
  $("state").classList.toggle("bad", bad);
};
async function load() {
  const r = await fetch("/data");
  if (!r.ok) throw new Error();
  data = await r.json();
  draw();
}
// Sends a change, then shows what the server now has
async function send(path, body, done) {
  document.body.inert = true;
  say("Kaydediliyor…");
  try {
    const r = await fetch(path, { method: "POST", body: JSON.stringify(body) });
    if (!r.ok) throw new Error();
    await load();
    say(done);
    return true;
  } catch {
    say("Olmadı. İnternetini kontrol et, sayfayı yenileyip yeniden dene.", true);
    return false;
  } finally {
    document.body.inert = false;
  }
}

const logoOf = (path) => (path?.startsWith("/logos/") ? SITE + path : path);
function badge(path, name, color) {
  const b = el("div", { className: "badge" }, path ? el("img", { src: logoOf(path), alt: "", loading: "lazy" }) : [...name][0].toLocaleUpperCase("tr"));
  if (color) b.style.setProperty("--c", color);
  return b;
}
const button = (textContent, onclick, className = "quiet") => el("button", { textContent, onclick, className });
const siteList = (sites) => el("details", {}, el("summary", { textContent: sites.length + " site" }), el("ul", { className: "sites" }, ...sites.map((s) => el("li", { textContent: s }))));
const empty = (textContent) => el("p", { className: "empty", textContent });

function sentRow(x) {
  const waiting = x.state === "new";
  const refuse = () => {
    const what = waiting ? "reddedilsin" : "siteden kaldırılsın";
    if (confirm(`"${x.name}" ${what} mi? Gönderenin e-postası ve logosu silinir, bu geri alınamaz.`)) send("/refuse", { id: x.id }, waiting ? "Reddedildi." : "Siteden kaldırıldı.");
  };
  return el("div", { className: "row" },
    badge(x.pictured && "/logo/" + x.id, x.name),
    el("div", {},
      el("h3", { textContent: x.name }),
      el("p", { textContent: words(x.about, place(x.country)) }),
      el("p", { textContent: words(x.maker, x.email, x.day, place(x.from_country)) }),
      siteList(x.sites.split(" "))),
    el("div", { className: "actions" }, button(waiting ? "Reddet" : "Siteden kaldır", refuse), ...(waiting ? [button("Onayla", () => send("/approve", { id: x.id }, `"${x.name}" yayında.`), "")] : [])));
}

function listRow(l) {
  const name = l.name.tr;
  const actions = l.hidden
    ? [button("Geri koy", () => send("/show", { id: l.id }, `"${name}" yeniden yayında.`))]
    : [button("Kaldır", () => send("/hide", { id: l.id }, `"${name}" kaldırıldı. Listenin sonundan geri koyabilirsin.`)), button("Düzenle", () => edit(l))];
  if (l.changed && l.shipped && !l.hidden) actions.unshift(button("İlk haline döndür", () => confirm(`"${name}" için yaptığın değişiklikler silinsin mi?`) && send("/reset", { id: l.id }, `"${name}" ilk haline döndü.`)));
  return el("div", { className: "row" + (l.hidden ? " off" : "") },
    badge(l.logo, name, l.color),
    el("div", {},
      el("h3", { textContent: name }),
      el("p", { textContent: words(l.hidden && "Kaldırıldı", l.mode === "Only" ? "Engeli aşılsın" : "Dokunulmasın", l.app ? (KINDS[l.kind] ?? KINDS.other) : "Hazır liste", place(l.country), l.about?.tr) }),
      siteList(l.sites)),
    el("div", { className: "actions" }, ...actions));
}
function drawLists() {
  const find = $("find").value.trim().toLocaleLowerCase("tr");
  const rows = data.lists.filter((l) => [l.name.tr, l.name.en, ...l.sites].join(" ").toLocaleLowerCase("tr").includes(find)).sort((a, b) => Boolean(a.hidden) - Boolean(b.hidden));
  $("rows").replaceChildren(...(rows.length ? rows.map(listRow) : [empty("Buna uyan liste yok.")]));
}

// Columns: [title, value of a row, is a number]
const table = (rows, columns) => el("div", { className: "scroll" }, el("table", {},
  el("thead", {}, el("tr", {}, ...columns.map(([textContent, , n]) => el("th", { textContent, className: n ? "n" : "" })))),
  el("tbody", {}, ...rows.map((r) => el("tr", {}, ...columns.map(([, value, n]) => el("td", { textContent: value(r), className: n ? "n" : "" })))))));

function draw() {
  const waiting = data.sent.filter((x) => x.state === "new");
  const shown = data.sent.filter((x) => x.state === "ok");
  const counts = { sent: waiting.length, lists: data.lists.filter((l) => !l.hidden).length, problems: data.problems.length, results: data.results.reduce((n, r) => n + r.n, 0) };
  for (const b of $("views").children) {
    b.lastElementChild.textContent = counts[b.dataset.view];
    b.toggleAttribute("aria-current", b.dataset.view === view);
    $(b.dataset.view).hidden = b.dataset.view !== view;
  }
  $("sent").replaceChildren(
    el("h2", { textContent: "Onay bekleyenler" }), ...(waiting.length ? waiting.map(sentRow) : [empty("Bekleyen yok. Biri liste gönderince burada çıkar.")]),
    ...(shown.length ? [el("h2", { textContent: "Topluluk sekmesinde yayında" }), ...shown.map(sentRow)] : []));
  drawLists();
  $("problems").replaceChildren(el("h2", { textContent: "Son 90 günde bildirilen siteler" }), data.problems.length
    ? table(data.problems, [["Site", (p) => p.site], ["Sorun", (p) => (p.kind === "blocked" ? "Açılmıyor" : "Unhush açıkken bozuluyor")], ["Ülke", (p) => place(p.country)], ["Sağlayıcı sayısı", (p) => p.providers, true], ["Bildirim", (p) => p.reports, true], ["Son", (p) => p.last]])
    : empty("Bildirilen sorun yok."));
  $("results").replaceChildren(el("h2", { textContent: "Son 90 günde paylaşılan aramalar" }), data.results.length
    ? table(data.results, [["Sağlayıcı", (r) => r.provider || "Bilinmiyor"], ["Ülke", (r) => place(r.country)], ["Sonuç", (r) => RESULTS[r.result] ?? r.result], ["Yöntem", (r) => r.method], ["Kaç kez", (r) => r.n, true], ["Son", (r) => r.last]])
    : empty("Henüz paylaşılan arama yok."));
}
for (const b of $("views").children) b.onclick = () => ((view = b.dataset.view), say(""), data && draw());
$("find").oninput = drawLists;

// "https://www.example.com/x" is typed as often as "example.com"
const domain = (s) => s.toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/[/?#:].*$/, "").replace(/^(\*?\.)?(www\.)?/, "");
const DOMAIN = /^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]*[a-z0-9]$/;

function edit(l) {
  editing = l;
  $("edit").querySelector("h2").textContent = l ? l.name.tr : "Yeni ekle";
  $("tr").value = l?.name.tr ?? "";
  $("en").value = l && l.name.en !== l.name.tr ? l.name.en : "";
  $("about-tr").value = l?.about?.tr ?? "";
  $("about-en").value = l && l.about?.en !== l.about?.tr ? (l.about?.en ?? "") : "";
  $("kind").value = l ? (l.app ? (KINDS[l.kind] ? l.kind : "other") : "pack") : "social";
  $("mode").value = l?.mode ?? "Only";
  $("country").value = l?.country ?? "";
  $("color").value = l?.color ?? "#5865f2";
  $("sites").value = l?.sites.join("\n") ?? "";
  $("file").value = "";
  $("photo").classList.remove("set");
  $("now").hidden = !l?.logo;
  if (l?.logo) $("now").src = logoOf(l.logo);
  $("logo").getContext("2d").clearRect(0, 0, 128, 128);
  $("wrong").textContent = "";
  $("edit").showModal();
}
$("new").onclick = () => edit(null);
$("cancel").onclick = () => $("edit").close();
$("file").onchange = async () => {
  const file = $("file").files[0];
  if (!file) return;
  try {
    const image = await createImageBitmap(file);
    const side = Math.min(image.width, image.height);
    const g = $("logo").getContext("2d");
    g.imageSmoothingQuality = "high";
    g.clearRect(0, 0, 128, 128);
    g.drawImage(image, (image.width - side) / 2, (image.height - side) / 2, side, side, 0, 0, 128, 128);
    $("photo").classList.add("set");
    $("wrong").textContent = "";
  } catch {
    $("wrong").textContent = "Bu resim açılamadı. PNG, JPG ya da WebP seç.";
  }
};
$("edit").querySelector("form").onsubmit = async (e) => {
  e.preventDefault();
  const typed = $("sites").value.split(/[\s,;]+/).filter(Boolean);
  const wrong = typed.find((s) => !DOMAIN.test(domain(s)));
  const sites = [...new Set(typed.map(domain))];
  if (wrong || !sites.length || sites.length > 500) {
    $("wrong").textContent = wrong ? `Bu bir site adresi değil: ${wrong}` : sites.length ? "En çok 500 site olabilir." : "En az bir site yaz.";
    return;
  }
  const app = $("kind").value !== "pack";
  const body = {
    id: editing?.id, app, kind: app ? $("kind").value : undefined, mode: $("mode").value, country: $("country").value, color: $("color").value, sites,
    name: { tr: $("tr").value, en: $("en").value }, about: { tr: $("about-tr").value, en: $("about-en").value },
    picture: $("photo").classList.contains("set") ? $("logo").toDataURL("image/png").split(",")[1] : "",
  };
  $("wrong").textContent = "Kaydediliyor…";
  // Stays open when it fails, so nothing typed is lost
  if (await send("/save", body, `"${body.name.tr}" yayında.`)) $("edit").close();
  else $("wrong").textContent = "Kaydedilemedi. Yeniden dene.";
};
load().then(() => say(""), () => say("Bilgiler alınamadı. Sayfayı yenile.", true));
