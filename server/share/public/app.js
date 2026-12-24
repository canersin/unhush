"use strict";
// Everything that comes from the server or the address bar is untrusted: it only ever becomes text.
const T = {
  tr: {
    hero: "Engeli aş:", search: "Uygulama, liste ya da site ara", apps: "Uygulamalar", packs: "Listeler", submit: "Liste gönder", report: "Sorun bildir",
    footer: "Listeleri topluluk hazırlar. Yalnız site adı taşırlar; gönderilenler yayınlanmadan önce incelenir. IP adresin kaydedilmez.", get: "Unhush'u indir",
    langName: "Switch to English", theme: "Açık ya da koyu görünüm", country: "Ülke", sort: "Sırala", allCountries: "Bütün ülkeler", noCountry: "Ülke yok",
    sName: "Ada göre", sSites: "En çok site", sVotes: "En çok çalışan", add: "Unhush'a ekle", copy: "Bağlantıyı kopyala", copied: "Kopyalandı", close: "Kapat",
    all: "Hepsi", Only: "Whitelist: engeli açar", Except: "Blacklist: dokunmaz", onlyInfo: "Engelli siteler. Unhush bunların engelini açar.", exceptInfo: "Engelli olmayan, Unhush açıkken bozulabilen siteler. Unhush bunlara dokunmaz.", none: "Buna uyan bir şey yok.", failed: "Listelere ulaşılamadı. Sayfayı yenile.",
    toast: "Unhush'a gönderildi. Açılmadıysa bağlantıyı kopyala, Siteler sayfasına yapıştır.", works: "Çalışıyor", trouble: "Sorun çıkarıyor", ask: "Bu liste sende çalışıyor mu?", thanks: "Teşekkürler!",
    submitHow: "Hesap gerekmez. İnceledikten sonra burada yayınlanır.", name: "Listenin adı", about: "Kısa açıklama", what: "Ne yapsın?", modeOnly: "Whitelist: engeli açsın", modeExcept: "Blacklist: dokunmasın",
    sites: "Siteler, her satıra bir tane", cancel: "Vazgeç", send: "Gönder", sent: "Gönderildi, teşekkürler! İncelenince yayınlanacak.", notSent: "Gönderilemedi. Biraz sonra yeniden dene.",
    badSite: "Geçerli değil: ", noSites: "En az bir site yaz.", sending: "Gönderiliyor…", problemHow: "Sitenin adı, ülken ve sağlayıcının adı kaydedilir. Sık bildirilenler listelere eklenir.",
    site: "Site adresi", wontOpen: "Açılmıyor", breaks: "Unhush açıkken bozuluyor", problemSent: "Bildirildi, teşekkürler!", shared: "Seninle paylaşılan liste",
    n: (n) => `${n} site`, stats: (a, p, s) => `${a} uygulama, ${p} liste, ${s} site`,
  },
  en: {
    hero: "Unblock", search: "Search apps, lists or sites", apps: "Apps", packs: "Lists", submit: "Submit a list", report: "Report a problem",
    footer: "Lists are made by the community. They hold site names only, and submissions are reviewed before they appear. Your IP address is not stored.", get: "Get Unhush",
    langName: "Türkçeye geç", theme: "Light or dark", country: "Country", sort: "Sort", allCountries: "All countries", noCountry: "No country",
    sName: "By name", sSites: "Most sites", sVotes: "Works for most", add: "Add to Unhush", copy: "Copy link", copied: "Copied", close: "Close",
    all: "All", Only: "Whitelist: unblocks", Except: "Blacklist: leaves alone", onlyInfo: "Blocked sites. Unhush unblocks them.", exceptInfo: "Sites that are not blocked and may break with Unhush on. Unhush leaves them alone.", none: "Nothing matches that.", failed: "The lists could not be loaded. Reload the page.",
    toast: "Sent to Unhush. If it did not open, copy the link and paste it on the Sites page.", works: "Works", trouble: "Has problems", ask: "Does this list work for you?", thanks: "Thank you!",
    submitHow: "No account needed. It appears here once it is reviewed.", name: "Name of the list", about: "Short description", what: "What should it do?", modeOnly: "Whitelist: unblock them", modeExcept: "Blacklist: leave them alone",
    sites: "Sites, one per line", cancel: "Cancel", send: "Send", sent: "Sent, thank you! It will appear after a review.", notSent: "Could not be sent. Try again later.",
    badSite: "Not valid: ", noSites: "Enter at least one site.", sending: "Sending…", problemHow: "The site's name, your country and provider are saved. Sites reported often are added to the lists.",
    site: "Site address", wontOpen: "Won't open", breaks: "Breaks with Unhush on", problemSent: "Reported, thank you!", shared: "A list shared with you",
    n: (n) => `${n} site${n === 1 ? "" : "s"}`, stats: (a, p, s) => `${a} apps, ${p} lists, ${s} sites`,
  },
};
const COUNTRIES = ["TR", "RU", "AZ", "BY", "CN", "DE", "EG", "ES", "GB", "ID", "IN", "IR", "IT", "KZ", "PK", "SA", "UA", "US", "UZ", "VN"];
const $ = (id) => document.getElementById(id);
const saved = (key, value) => {
  try {
    return value === undefined ? localStorage.getItem(key) : localStorage.setItem(key, value);
  } catch {
    return null; // storage is off
  }
};
const el = (tag, props = {}, ...children) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
};
const media = (q) => matchMedia(q).matches;

let lang = saved("lang") ?? (navigator.language.startsWith("tr") ? "tr" : "en");
let theme = saved("theme") ?? (media("(prefers-color-scheme: light)") ? "light" : "dark");
let kind = "app", mode = "", lists = null, failed = false;
const t = (key, ...a) => (typeof T[lang][key] === "function" ? T[lang][key](...a) : T[lang][key]);
const country = (code) => {
  try {
    return new Intl.DisplayNames(lang, { type: "region" }).of(code);
  } catch {
    return code;
  }
};
// "https://www.Example.com/a" -> "example.com", as the app does
const domain = (text) => {
  const s = text.trim().toLowerCase().replace(/^[a-z]+:\/\//, "").split(/[/?#:]/)[0].replace(/\.$/, "").replace(/^www\./, "");
  return /^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]*[a-z0-9]$/.test(s) && s.length <= 253 ? s : null;
};
const code = (l) => `${l.mode.toLowerCase()}:${encodeURIComponent(l.name[lang] || l.name.en)},${l.sites.join(",")}`;
const link = (l) => `${location.origin}/l#${code(l)}`;
const copy = (l, button) => navigator.clipboard.writeText(link(l)).then(() => (button.textContent = t("copied")));

let toastTimer;
function add(l) {
  // Opens the installed app, which adds the list and shows what came
  location.href = "unhush:" + code(l);
  const button = el("button", { textContent: t("copy"), onclick: () => copy(l, button) });
  $("toast").replaceChildren(el("span", { textContent: t("toast") }), button);
  $("toast").hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => ($("toast").hidden = true), 9000);
}

const post = (path, body) => fetch(path, { method: "POST", body: JSON.stringify(body) }).then((r) => r.ok, () => false);

function badge(l) {
  const b = el("span", { className: "badge", textContent: [...(l.name[lang] || "?")][0].toLocaleUpperCase(lang), ariaHidden: "true" });
  if (/^#[0-9a-f]{6}$/i.test(l.color ?? "")) b.style.setProperty("--c", l.color);
  return b;
}

function votes(l) {
  const out = [];
  if (l.good) out.push(" · ", el("span", { className: "good", textContent: `${l.good} ${t("works").toLocaleLowerCase(lang)}` }));
  if (l.bad) out.push(" · ", el("span", { className: "bad", textContent: `${l.bad} ${t("trouble").toLocaleLowerCase(lang)}` }));
  return out;
}

const tag = (l) => el("span", { className: "tag " + l.mode, textContent: t(l.mode) });

function card(l) {
  const name = l.name[lang] || l.name.en;
  const about = l.about?.[lang];
  return el("article", { className: "card" }, badge(l),
    el("div", {}, tag(l), el("h3", {}, el("button", { textContent: name, onclick: () => detail(l) })), ...(about ? [el("p", { textContent: about })] : []),
      el("p", {}, t("n", l.sites.length), ...(l.country ? [" · " + country(l.country)] : []), ...votes(l))),
    el("button", { className: "quiet round", textContent: "+", ariaLabel: `${t("add")}: ${name}`, title: t("add"), onclick: () => add(l) }));
}

function detail(l) {
  const d = $("detail");
  const copyButton = el("button", { className: "quiet", textContent: t("copy"), onclick: () => copy(l, copyButton) });
  const parts = [
    el("div", { className: "top" }, badge(l), el("div", {}, el("h2", { textContent: l.name[lang] || l.name.en }), el("span", { className: "muted", textContent: l.shared ? t("shared") : (l.about?.[lang] ?? "") }))),
    el("p", {}, tag(l), " ", el("span", { className: "muted", textContent: t(l.mode === "Only" ? "onlyInfo" : "exceptInfo") })),
    el("div", { className: "actions start" }, el("button", { textContent: t("add"), onclick: () => add(l) }), copyButton, el("button", { className: "quiet", textContent: t("close"), onclick: () => d.close() })),
    el("ul", { className: "sites" }, ...l.sites.map((s) => el("li", { textContent: s }))),
  ];
  if (l.id) {
    const box = el("div", { className: "votes" });
    const ask = el("p", { textContent: t("ask") });
    const vote = (good) => async () => {
      box.querySelectorAll("button").forEach((b) => (b.disabled = true));
      const ok = await post("/vote", { id: l.id, good });
      if (ok) {
        saved("vote:" + l.id, "1");
        l[good ? "good" : "bad"] = (l[good ? "good" : "bad"] ?? 0) + 1;
        draw();
      } else box.querySelectorAll("button").forEach((b) => (b.disabled = false));
      ask.textContent = t(ok ? "thanks" : "notSent");
    };
    const done = !!saved("vote:" + l.id);
    box.append(ask, el("div", { className: "actions start" }, el("button", { className: "quiet", textContent: t("works"), disabled: done, onclick: vote(true) }), el("button", { className: "quiet", textContent: t("trouble"), disabled: done, onclick: vote(false) })));
    parts.push(box);
  }
  d.replaceChildren(...parts);
  if (!d.open) d.showModal();
}

const fold = (s) => s.toLocaleLowerCase(lang).normalize("NFD").replace(/\p{M}/gu, "").replaceAll("ı", "i");

function draw() {
  for (const k of ["app", "pack"]) $("tab-" + k).ariaSelected = String(kind === k);
  for (const m of ["", "Only", "Except"]) $("mode-" + m).ariaSelected = String(mode === m);
  $("explain").textContent = mode && t(mode === "Only" ? "onlyInfo" : "exceptInfo");
  if (!lists) return $("cards").replaceChildren(el("p", { className: "empty", textContent: failed ? t("failed") : "…" }));
  const of = (k) => lists.filter((l) => !!l.app === (k === "app"));
  $("stats").textContent = t("stats", of("app").length, of("pack").length, new Set(lists.flatMap((l) => l.sites)).size);
  const words = fold($("search").value).split(/\s+/).filter(Boolean);
  const where = $("country").value;
  // Searching looks everywhere, not only in the open tab
  const shown = (words.length ? lists : of(kind)).filter((l) => {
    const all = fold([l.name.tr, l.name.en, l.about?.tr, l.about?.en, ...l.sites].join(" "));
    return words.every((w) => all.includes(w)) && (!where || !l.country || l.country === where) && (!mode || l.mode === mode);
  });
  const by = $("sort").value;
  const name = (l) => l.name[lang] || l.name.en;
  // Apps to unblock come first: that is what most people are here for
  if (!by && kind === "app") shown.sort((a, b) => (a.mode === "Except") - (b.mode === "Except"));
  if (by === "name") shown.sort((a, b) => name(a).localeCompare(name(b), lang));
  if (by === "sites") shown.sort((a, b) => b.sites.length - a.sites.length);
  if (by === "votes") shown.sort((a, b) => (b.good ?? 0) - (b.bad ?? 0) - (a.good ?? 0) + (a.bad ?? 0));
  $("cards").replaceChildren(...(shown.length ? shown.map(card) : [el("p", { className: "empty", textContent: t("none") })]));
}

const options = (select, items) => {
  const old = select.value;
  select.replaceChildren(...items.map(([value, textContent]) => el("option", { value, textContent })));
  if (items.some(([v]) => v === old)) select.value = old;
};

function texts() {
  document.documentElement.lang = lang;
  document.documentElement.dataset.theme = theme;
  document.querySelectorAll("[data-t]").forEach((e) => (e.textContent = t(e.dataset.t)));
  document.querySelectorAll("[data-p]").forEach((e) => (e.placeholder = t(e.dataset.p)));
  document.querySelectorAll("[data-l]").forEach((e) => (e.ariaLabel = e.title = t(e.dataset.l)));
  $("lang").textContent = lang === "tr" ? "EN" : "TR";
  const names = COUNTRIES.map((c) => [c, country(c)]).sort((a, b) => a[1].localeCompare(b[1], lang));
  const used = new Set((lists ?? []).map((l) => l.country));
  options($("country"), [["", t("allCountries")], ...names.filter(([c]) => used.has(c))]);
  options($("s-country"), [["", t("noCountry")], ...names]);
  options($("sort"), [["", t("sort")], ["name", t("sName")], ["sites", t("sSites")], ["votes", t("sVotes")]]);
  draw();
}

// A shared link: /l#only:Name,a.com,b.com
function openShared() {
  const [head, ...sites] = location.hash.slice(1).split(",");
  const [mode, name = ""] = head.split(":");
  if (location.pathname !== "/l" || !["only", "except"].includes(mode)) return;
  const good = [...new Set(sites.map(domain).filter(Boolean))].slice(0, 2000);
  if (!good.length) return;
  let title = good[0];
  try {
    title = decodeURIComponent(name).slice(0, 120) || title;
  } catch {} // broken code: the first site stands in for the name
  detail({ shared: true, name: { tr: title, en: title }, mode: mode === "only" ? "Only" : "Except", sites: good });
}

const formState = (id, key, extra = "", good = false) => {
  $(id).textContent = key && t(key) + extra;
  $(id).className = "state " + (good ? "good" : "bad");
};
$("submit").querySelector("form").onsubmit = async (e) => {
  e.preventDefault();
  const typed = $("s-sites").value.split(/[\s,;]+/).filter(Boolean);
  const wrong = typed.find((s) => !domain(s));
  if (wrong) return formState("s-state", "badSite", wrong.slice(0, 80));
  if (!typed.length) return formState("s-state", "noSites");
  $("s-send").disabled = true;
  formState("s-state", "sending", "", true);
  const sites = [...new Set(typed.map(domain))];
  const ok = await post("/submit", { name: $("s-name").value, about: $("s-about").value, mode: $("s-mode").value, country: $("s-country").value, sites });
  $("s-send").disabled = false;
  formState("s-state", ok ? "sent" : "notSent", "", ok);
  if (ok) for (const id of ["s-name", "s-about", "s-sites"]) $(id).value = "";
};
$("problem").querySelector("form").onsubmit = async (e) => {
  e.preventDefault();
  const site = domain($("p-site").value);
  if (!site) return formState("p-state", "badSite", $("p-site").value.slice(0, 80));
  formState("p-state", "sending", "", true);
  const ok = await post("/problem", { app: "web", site, kind: e.submitter?.value === "broken" ? "broken" : "blocked" });
  formState("p-state", ok ? "problemSent" : "notSent", "", ok);
  if (ok) $("p-site").value = "";
};
for (const id of ["submit", "problem"]) {
  $("open-" + id).onclick = () => {
    formState(id[0] + "-state", "");
    $(id).showModal();
  };
}
document.querySelectorAll("dialog").forEach((d) => (d.onclick = (e) => (e.target === d || e.target.closest("[data-close]")) && d.close()));
$("tab-app").onclick = () => ((kind = "app"), draw());
for (const m of ["", "Only", "Except"]) $("mode-" + m).onclick = () => ((mode = m), draw());
$("tab-pack").onclick = () => ((kind = "pack"), draw());
for (const id of ["search", "sort", "country"]) $(id).oninput = draw;
$("lang").onclick = () => (saved("lang", (lang = lang === "tr" ? "en" : "tr")), texts());
$("theme").onclick = () => (saved("theme", (theme = theme === "dark" ? "light" : "dark")), texts());
addEventListener("keydown", (e) => {
  if (e.key === "/" && !document.querySelector("dialog[open]") && !/INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName)) {
    e.preventDefault();
    $("search").focus();
  }
});
addEventListener("hashchange", openShared);

texts();
openShared();
const names = ["Discord", "Roblox", "Wattpad", "YouTube", "Telegram"];
let at = 0;
$("word").textContent = names[0];
if (!media("(prefers-reduced-motion: reduce)")) setInterval(() => ($("word").textContent = names[(at = (at + 1) % names.length)]), 2200);
fetch("/lists").then((r) => (r.ok ? r.json() : Promise.reject())).then((x) => (lists = x), () => (failed = true)).then(texts);
