"use strict";
// Everything that comes from the server or the address bar is untrusted: it only ever becomes text.
const T = {
  tr: {
    hero: "Engeli aş:", search: "Uygulama, liste ya da site ara", submit: "Liste gönder", report: "Sorun bildir",
    footer: "Listeleri topluluk hazırlar. Yalnız site adı taşırlar; gönderilenler yayınlanmadan önce incelenir. IP adresin kaydedilmez. Logolar sahiplerinindir.", get: "Unhush'u indir",
    langName: "Switch to English", theme: "Açık ya da koyu görünüm", country: "Ülke", noCountry: "Ülke yok",
    copy: "Bağlantıyı kopyala", copied: "Kopyalandı", close: "Kapat",
    all: "Hepsi", social: "Sosyal", play: "Oyun ve medya", shop: "Alışveriş ve seyahat", bank: "Banka ve resmî", other: "Diğer", pack: "Hazır listeler",
    toOnly: "Whitelist'e ekle", doesOnly: "engelini aç", toExcept: "Blacklist'e ekle", doesExcept: "dokunma", clear: "Temizle", selectAll: "Hepsini seç", unselectAll: "Seçimi kaldır", select: "Seç", unselect: "Seçimi kaldır",
    show: "Siteleri gör", chosen: (n, s) => `${n} seçildi, ${s} site`, long: "Seçim bağlantıya sığmadı. Kopyala, Unhush'ta Siteler sayfasına yapıştır.",
    toast: "Unhush'a gönderildi. Açılmadıysa bağlantıyı kopyala, Siteler sayfasına yapıştır.", works: "Çalışıyor", trouble: "Sorun çıkarıyor", ask: "Bu liste sende çalışıyor mu?", thanks: "Teşekkürler!",
    submitHow: "Hesap gerekmez. İnceledikten sonra burada yayınlanır.", name: "Listenin adı", about: "Kısa açıklama",
    sites: "Siteler, her satıra bir tane", cancel: "Vazgeç", send: "Gönder", sent: "Gönderildi, teşekkürler! İncelenince yayınlanacak.", notSent: "Gönderilemedi. Biraz sonra yeniden dene.",
    badSite: "Geçerli değil: ", noSites: "En az bir site yaz.", sending: "Gönderiliyor…", problemHow: "Sitenin adı, ülken ve sağlayıcının adı kaydedilir. Sık bildirilenler listelere eklenir.",
    site: "Site adresi", wontOpen: "Açılmıyor", breaks: "Unhush açıkken bozuluyor", problemSent: "Bildirildi, teşekkürler!", shared: "Seninle paylaşılan liste",
    n: (n) => `${n} site`, stats: (a, p, s) => `${a} uygulama, ${p} liste, ${s} site`,
  },
  en: {
    hero: "Unblock", search: "Search apps, lists or sites", submit: "Submit a list", report: "Report a problem",
    footer: "Lists are made by the community. They hold site names only, and submissions are reviewed before they appear. Your IP address is not stored. Logos belong to their owners.", get: "Get Unhush",
    langName: "Türkçeye geç", theme: "Light or dark", country: "Country", noCountry: "No country",
    copy: "Copy link", copied: "Copied", close: "Close",
    all: "All", social: "Social", play: "Games and media", shop: "Shopping and travel", bank: "Banks and official", other: "Other", pack: "Ready-made lists",
    toOnly: "Add to whitelist", doesOnly: "unblock", toExcept: "Add to blacklist", doesExcept: "leave alone", clear: "Clear", selectAll: "Select all", unselectAll: "Unselect all", select: "Select", unselect: "Unselect",
    show: "Show the sites", chosen: (n, s) => `${n} selected, ${s} site${s === 1 ? "" : "s"}`, long: "Too many for a link that opens Unhush. Copy it and paste it on the Sites page.",
    toast: "Sent to Unhush. If it did not open, copy the link and paste it on the Sites page.", works: "Works", trouble: "Has problems", ask: "Does this list work for you?", thanks: "Thank you!",
    submitHow: "No account needed. It appears here once it is reviewed.", name: "Name of the list", about: "Short description",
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
let kind = "all", lists = null, failed = false, last = "";
const picked = new Set(); // ids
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
// One link carries any number of lists: only:Name,a.com;Other,b.com
const code = (mode, all) => `${mode.toLowerCase()}:` + all.map((l) => [encodeURIComponent(l.name[lang] || l.name.en), ...l.sites].join(",")).join(";");
const copy = (text, button) => navigator.clipboard.writeText(`${location.origin}/l#${text}`).then(() => (button.textContent = t("copied")));

let toastTimer;
function add(mode, all) {
  last = code(mode, all);
  // Windows hands an app at most about 2000 characters
  const fits = last.length < 2000 || !navigator.userAgent.includes("Windows");
  // Opens the installed app, which adds the lists and shows what came
  if (fits) location.href = "unhush:" + last;
  const button = el("button", { textContent: t("copy"), onclick: () => copy(last, button) });
  $("toast").replaceChildren(el("span", { textContent: t(fits ? "toast" : "long") }), button);
  $("toast").hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => ($("toast").hidden = true), 9000);
}

const post = (path, body) => fetch(path, { method: "POST", body: JSON.stringify(body) }).then((r) => r.ok, () => false);

function badge(l) {
  const b = el("span", { className: "badge", ariaHidden: "true" });
  if (/^[a-z0-9-]+\.(svg|png)$/.test(l.logo ?? "")) {
    b.append(el("img", { src: "/logos/" + l.logo, alt: "", loading: "lazy" }));
    if (l.logo.endsWith("png")) b.classList.add("own");
  } else b.textContent = [...(l.name[lang] || "?")][0].toLocaleUpperCase(lang);
  if (/^#[0-9a-f]{6}$/i.test(l.color ?? "")) b.style.setProperty("--c", l.color);
  return b;
}

function votes(l) {
  const out = [];
  if (l.good) out.push(" · ", el("span", { className: "good", textContent: `${l.good} ${t("works").toLocaleLowerCase(lang)}` }));
  if (l.bad) out.push(" · ", el("span", { className: "bad", textContent: `${l.bad} ${t("trouble").toLocaleLowerCase(lang)}` }));
  return out;
}

const pick = (l) => {
  if (!picked.delete(l.id)) picked.add(l.id);
  draw();
};

function card(l) {
  const name = l.name[lang] || l.name.en;
  const about = l.about?.[lang];
  const on = picked.has(l.id);
  return el("article", { className: on ? "card on" : "card" }, badge(l),
    el("div", {}, el("h3", {}, el("button", { id: "pick-" + l.id, textContent: name, ariaPressed: String(on), onclick: () => pick(l) })), ...(about ? [el("p", { textContent: about })] : []),
      el("p", {}, el("button", { className: "more", textContent: t("n", l.sites.length), title: t("show"), ariaLabel: `${name}: ${t("show")}`, onclick: () => detail(l) }), ...votes(l))),
    el("span", { className: "mark", ariaHidden: "true" }));
}

function detail(l) {
  const d = $("detail");
  const shared = l.shared; // [mode, lists] of a link someone gave
  const go = (mode, key) => el("button", { className: shared && shared[0] !== mode ? "quiet" : "", textContent: t(key), onclick: () => add(mode, shared[1]) });
  const buttons = shared ? [go("Only", "toOnly"), go("Except", "toExcept")] : [el("button", { textContent: t(picked.has(l.id) ? "unselect" : "select"), onclick: () => (d.close(), pick(l)) })];
  const parts = [
    el("div", { className: "top" }, badge(l), el("div", {}, el("h2", { textContent: l.name[lang] || l.name.en }), el("span", { className: "muted", textContent: shared ? t("shared") : (l.about?.[lang] ?? "") }))),
    el("div", { className: "actions start" }, ...buttons, el("button", { className: "quiet", textContent: t("close"), onclick: () => d.close() })),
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
  const kindOf = (l) => (l.app ? (T.en[l.kind] ? l.kind : "other") : "pack");
  $("kinds").replaceChildren(...["all", "social", "play", "shop", "bank", "other", "pack"].map((k) => el("button", { className: "quiet", textContent: t(k), ariaPressed: String(kind === k), onclick: () => ((kind = k), draw()) })));
  if (!lists) return $("cards").replaceChildren(el("p", { className: "empty", textContent: failed ? t("failed") : "…" }));
  $("stats").textContent = t("stats", lists.filter((l) => l.app).length, lists.filter((l) => !l.app).length, new Set(lists.flatMap((l) => l.sites)).size);
  const words = fold($("search").value).split(/\s+/).filter(Boolean);
  // Searching looks everywhere, not only in the chosen kind
  const shown = lists.filter((l) => {
    const all = fold([l.name.tr, l.name.en, l.about?.tr, l.about?.en, ...l.sites].join(" "));
    return words.length ? words.every((w) => all.includes(w)) : kind === "all" || kindOf(l) === kind;
  });
  // The most wanted first: blocked apps, the other apps, lists
  const rank = (l) => (l.app ? (l.mode === "Except" ? 1 : 0) : 2);
  shown.sort((a, b) => rank(a) - rank(b));
  const every = shown.length > 0 && shown.every((l) => picked.has(l.id));
  $("all").textContent = t(every ? "unselectAll" : "selectAll");
  $("all").disabled = !shown.length;
  $("all").onclick = () => (shown.forEach((l) => (every ? picked.delete(l.id) : picked.add(l.id))), draw());
  const chosen = lists.filter((l) => picked.has(l.id));
  $("pick").hidden = !chosen.length;
  document.body.classList.toggle("picking", chosen.length > 0);
  $("count").textContent = t("chosen", chosen.length, new Set(chosen.flatMap((l) => l.sites)).size);
  for (const mode of ["Only", "Except"]) $("add-" + mode).onclick = () => add(mode, chosen);
  const focus = document.activeElement?.id;
  $("cards").replaceChildren(...(shown.length ? shown.map(card) : [el("p", { className: "empty", textContent: t("none") })]));
  if (focus?.startsWith("pick-")) $(focus)?.focus(); // drawn anew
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
  options($("s-country"), [["", t("noCountry")], ...names]);
  draw();
}

// A shared link: /l#only:Name,a.com,b.com;Other,c.com
function openShared() {
  const [, mode, rest] = location.hash.match(/^#(only|except)[:,](.*)$/) ?? [];
  if (location.pathname !== "/l" || !mode) return;
  const all = [];
  for (const part of rest.split(";").slice(0, 300)) {
    const [name, ...tail] = part.split(",");
    // Without a name the first part is a site
    const sites = [...new Set((location.hash.startsWith(`#${mode},`) ? [name, ...tail] : tail).map(domain).filter(Boolean))].slice(0, 2000);
    if (!sites.length) continue;
    let title = sites[0];
    try {
      title = (location.hash.startsWith(`#${mode},`) ? "" : decodeURIComponent(name).slice(0, 120)) || title;
    } catch {} // broken code: the first site stands in for the name
    all.push({ name: { tr: title, en: title }, sites });
  }
  if (!all.length) return;
  const names = all.map((l) => l.name.tr).join(", ");
  detail({ shared: [mode === "only" ? "Only" : "Except", all], name: { tr: names, en: names }, sites: [...new Set(all.flatMap((l) => l.sites))] });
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
  const ok = await post("/submit", { name: $("s-name").value, about: $("s-about").value, country: $("s-country").value, sites });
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
$("clear").onclick = () => (picked.clear(), draw());
$("search").oninput = draw;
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
