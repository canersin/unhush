"use strict";
// Everything that comes from the server or the address bar is untrusted: it only ever becomes text.
const T = {
  tr: {
    hero: "Engeli aş:", lead: "Uygulamalarını seç, tek dokunuşla Unhush'a ekle.", ours: "Resmî", theirs: "Topluluk", picked: "Seçilenler", oursText: "Unhush geliştiricisinin hazırladıkları.", advice: "Geliştiricinin önerisi", forOnly: "Whitelist için", forExcept: "Blacklist için", whyOnly: "Engellenebilen siteler. Whitelist'e eklersen Unhush engellerini aşar.", whyExcept: "Zaten açılan siteler. Blacklist'e eklersen Unhush onlara dokunmaz, bozulmazlar.", theirsText: "Kullanıcıların gönderdiği, geliştiricinin onayladığı listeler.", inviteTitle: "Senin listen de burada olsun", inviteText: "Logonu koy, sitelerini yaz, gönder. Onaylanınca herkes tek dokunuşla ekler.", emptyTheirs: "Burası henüz boş. İlk listeyi sen gönder!", photo: "Logon", photoHow: "İsteğe bağlı. Kare olarak kırpılır.", by: "Adın ya da takma adın", email: "E-posta", emailWhy: "E-postanı yalnız geliştirici görür, sitede çıkmaz. Listen reddedilirse silinir.", made: (x) => `yapan: ${x}`, badPhoto: "Bu resim açılamadı.", search: "Uygulama, liste ya da site ara", submit: "Liste gönder", report: "Sorun bildir",
    footer: "Listeler yalnız site adı taşır; gönderilenler yayınlanmadan önce incelenir. IP adresin kaydedilmez. Logolar sahiplerinindir.", get: "Unhush'u indir",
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
    n: (n) => `${n} site`, stats: (a, p, s) => `${a} uygulama, ${p ? p + " liste, " : ""}${s} site`,
    place: "Hangi ülkenin listeleri", everywhere: "Tüm ülkeler", global: "Dünya geneli",
  },
  en: {
    hero: "Unblock", lead: "Pick your apps and add them to Unhush with one tap.", ours: "Official", theirs: "Community", picked: "Selected", oursText: "Made by the developer of Unhush.", advice: "The developer suggests", forOnly: "For the whitelist", forExcept: "For the blacklist", whyOnly: "Sites that get blocked. On your whitelist, Unhush unblocks them.", whyExcept: "Sites that already open. On your blacklist, Unhush leaves them alone so they don't break.", theirsText: "Sent by users, approved by the developer.", inviteTitle: "Put your own list here", inviteText: "Add your logo, write your sites, send. Once approved, anyone can add it with one tap.", emptyTheirs: "Nothing here yet. Send the first list!", photo: "Your logo", photoHow: "Optional. It is cropped to a square.", by: "Your name or nickname", email: "E-mail", emailWhy: "Only the developer sees your e-mail; it is not shown on the site. It is erased if your list is refused.", made: (x) => `by ${x}`, badPhoto: "That picture could not be opened.", search: "Search apps, lists or sites", submit: "Submit a list", report: "Report a problem",
    footer: "Lists hold site names only, and submissions are reviewed before they appear. Your IP address is not stored. Logos belong to their owners.", get: "Get Unhush",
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
    n: (n) => `${n} site${n === 1 ? "" : "s"}`, stats: (a, p, s) => `${a} apps, ${p ? `${p} list${p === 1 ? "" : "s"}, ` : ""}${s} sites`,
    place: "Lists for which country", everywhere: "All countries", global: "Worldwide",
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
const still = media("(prefers-reduced-motion: reduce)");
const params = new URLSearchParams(location.search);
// Unhush shows this page inside itself
const inApp = params.has("app");
document.documentElement.classList.toggle("inapp", inApp);

let lang = { tr: "tr", en: "en" }[params.get("lang")] ?? saved("lang") ?? (navigator.language.startsWith("tr") ? "tr" : "en");
let theme = { dark: "dark", light: "light" }[params.get("theme")] ?? saved("theme") ?? (media("(prefers-color-scheme: light)") ? "light" : "dark");
let tab = "ours", kind = "all", advice = "", lists = null, failed = false, last = "";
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
  if (!still) burst($("add-" + mode), all);
  if (inApp) return picked.clear(), chosen(); // Unhush says what was added
  const button = el("button", { textContent: t("copy"), onclick: () => copy(last, button) });
  $("toast").replaceChildren(el("span", { textContent: t(fits ? "toast" : "long") }), button);
  $("toast").hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => ($("toast").hidden = true), 9000);
}

const post = (path, body) => fetch(path, { method: "POST", body: JSON.stringify(body) }).then((r) => r.ok, () => false);

function badge(l) {
  const b = el("span", { className: "badge", ariaHidden: "true" });
  if (/^\/logos?\/[a-z0-9-]+(\.png)?$/.test(l.logo ?? "")) {
    b.append(el("img", { src: l.logo, alt: "", decoding: "async" }));
  } else b.textContent = [...(l.name[lang] || "?")][0].toLocaleUpperCase(lang);
  if (/^#[0-9a-f]{6}$/i.test(l.color ?? "")) b.style.setProperty("--c", l.color);
  return b;
}

// The logos of what was added jump out of the button
function burst(from, all) {
  const at = from.getBoundingClientRect();
  if (!at.width) return;
  all.slice(0, 14).forEach((l, i) => {
    const b = badge(l);
    b.classList.add("fly");
    document.body.append(b);
    const x = at.x + at.width / 2 - 27, y = at.y - 10, turn = (i - Math.min(all.length, 14) / 2 + 0.5) * 0.24;
    b.animate(
      [
        { transform: `translate(${x}px, ${y}px) scale(.3)`, opacity: 1 },
        { transform: `translate(${x + Math.sin(turn) * 230}px, ${y - Math.cos(turn) * 210}px) scale(1) rotate(${turn * 50}deg)`, opacity: 1, offset: 0.55, easing: "ease-in" },
        { transform: `translate(${x + Math.sin(turn) * 330}px, ${y + 60}px) scale(.6) rotate(${turn * 120}deg)`, opacity: 0 },
      ],
      { duration: 1000 + i * 25, easing: "cubic-bezier(.2,.8,.3,1)" },
    ).onfinish = () => b.remove();
  });
}

// A picked logo flies down to the bar
function fly(l, card) {
  const from = card.querySelector(".badge").getBoundingClientRect();
  const b = badge(l);
  b.classList.add("fly");
  document.body.append(b);
  const x = Math.max(20, innerWidth / 2 - 370), y = innerHeight - (innerWidth < 700 ? 130 : 75);
  b.animate([{ transform: `translate(${from.x}px, ${from.y}px)` }, { transform: `translate(${(from.x + x) / 2}px, ${Math.min(from.y, y) - 50}px) scale(.9)`, offset: 0.4 }, { transform: `translate(${x}px, ${y}px) scale(.5)`, opacity: 0.3 }], { duration: 480, easing: "ease-in-out" }).onfinish = () => b.remove();
}

function votes(l) {
  const out = [];
  if (l.good) out.push(" · ", el("span", { className: "good", textContent: `${l.good} ${t("works").toLocaleLowerCase(lang)}` }));
  if (l.bad) out.push(" · ", el("span", { className: "bad", textContent: `${l.bad} ${t("trouble").toLocaleLowerCase(lang)}` }));
  return out;
}

const pick = (l) => {
  const on = !picked.delete(l.id);
  if (on) picked.add(l.id);
  const card = cards.get(l.id);
  if (card?.isConnected && !still) {
    card.classList.remove("pop");
    void card.offsetWidth; // starts the animation anew
    card.classList.add("pop");
    if (on) fly(l, card);
  }
  chosen();
};

const cards = new Map(); // by id; made once for each language
function card(l) {
  const name = l.name[lang] || l.name.en;
  const about = l.about?.[lang];
  const mark = el("span", { className: "mark", ariaHidden: "true" });
  mark.innerHTML = '<svg viewBox="0 0 24 24"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>';
  const c = el("article", { className: "card" }, badge(l),
    el("div", {}, el("h3", {}, el("button", { textContent: name, onclick: () => pick(l) })), ...(l.by ? [el("p", { className: "by", textContent: t("made", l.by) })] : []), ...(about ? [el("p", { textContent: about })] : []),
      el("p", {}, el("button", { className: "more", textContent: t("n", l.sites.length), title: t("show"), ariaLabel: `${name}: ${t("show")}`, onclick: () => detail(l) }), ...votes(l))),
    mark);
  if (/^#[0-9a-f]{6}$/i.test(l.color ?? "")) c.style.setProperty("--c", l.color === "#FFFFFF" ? "#888888" : l.color);
  c.onpointermove = (e) => {
    const at = c.getBoundingClientRect();
    c.style.setProperty("--mx", `${e.clientX - at.x}px`);
    c.style.setProperty("--my", `${e.clientY - at.y}px`);
  };
  return c;
}

function detail(l) {
  const d = $("detail");
  const shared = l.shared; // [mode, lists] of a link someone gave
  const go = (mode, key) => el("button", { className: shared && shared[0] !== mode ? "quiet" : "", textContent: t(key), onclick: () => add(mode, shared[1]) });
  const buttons = shared ? [go("Only", "toOnly"), go("Except", "toExcept")] : [el("button", { textContent: t(picked.has(l.id) ? "unselect" : "select"), onclick: () => (d.close(), pick(l)) })];
  const parts = [
    el("div", { className: "top" }, badge(l), el("div", {}, el("h2", { textContent: l.name[lang] || l.name.en }), el("span", { className: "muted", textContent: shared ? t("shared") : [l.by && t("made", l.by), l.about?.[lang]].filter(Boolean).join(" · ") }))),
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
        cards.delete(l.id);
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

const kindOf = (l) => (l.app ? (T.en[l.kind] ? l.kind : "other") : "pack");
let shown = [], order = "";

// What is picked: the bar and the ticks. The cards stay where they are.
function chosen() {
  const all = (lists ?? []).filter((l) => picked.has(l.id));
  for (const [id, c] of cards) {
    c.classList.toggle("on", picked.has(id));
    c.querySelector("h3 button").ariaPressed = String(picked.has(id));
  }
  const every = shown.length > 0 && shown.every((l) => picked.has(l.id));
  $("all").textContent = t(every ? "unselectAll" : "selectAll");
  $("all").hidden = shown.length < 2;
  $("all").onclick = () => (shown.forEach((l) => (every ? picked.delete(l.id) : picked.add(l.id))), chosen());
  document.body.classList.toggle("picking", all.length > 0);
  $("pick").inert = !all.length;
  if (!all.length) return; // it still slides away with its last text
  $("count").textContent = t("chosen", all.length, new Set(all.flatMap((l) => l.sites)).size);
  const key = all.slice(-4).map((l) => l.id).join();
  if ($("stack").dataset.key !== key) {
    $("stack").dataset.key = key;
    $("stack").replaceChildren(...all.slice(-4).map(badge));
  }
  for (const mode of ["Only", "Except"]) $("add-" + mode).onclick = () => add(mode, all);
}

function draw() {
  const words = fold($("search").value).split(/\s+/).filter(Boolean);
  const mine = (l) => !!l.community === (tab === "theirs");
  $("tabs").classList.toggle("theirs", tab === "theirs");
  for (const x of ["ours", "theirs"]) {
    $("tab-" + x).ariaPressed = String(tab === x);
    $("tab-" + x).querySelector("small").textContent = lists ? lists.filter((l) => !!l.community === (x === "theirs")).length : "";
  }
  $("kinds").hidden = tab === "theirs" || words.length > 0;
  // What the developer suggests for each list; pressing it again shows everything
  const advised = (l) => mine(l) && (!advice || l.mode === advice);
  // Outside the countries with lists of their own there may be nothing to leave alone, so nothing to choose
  const oneKind = !!lists && tab === "ours" && new Set(lists.filter(mine).map((l) => l.mode)).size < 2;
  if (oneKind) advice = "";
  $("advice").hidden = $("kinds").hidden || oneKind;
  $("advice").ariaLabel = t("advice");
  $("advice").replaceChildren(el("span", { className: "muted", textContent: t("advice") }), ...["Only", "Except"].map((m) => el("button", { className: "quiet " + m, textContent: t("for" + m), ariaPressed: String(advice === m), onclick: () => ((advice = advice === m ? "" : m), draw()) })));
  const kinds = ["all", "social", "play", "shop", "bank", "other", "pack"].filter((k) => k === "all" || !lists || lists.some((l) => advised(l) && kindOf(l) === k));
  if (!kinds.includes(kind)) kind = "all";
  $("kinds").replaceChildren(...kinds.map((k) => el("button", { className: "quiet", textContent: t(k), ariaPressed: String(kind === k), onclick: () => ((kind = k), draw()) })));
  $("explain").textContent = words.length ? "" : t(tab === "theirs" ? "theirsText" : advice ? "why" + advice : "oursText");
  $("invite").hidden = tab === "ours" || words.length > 0;
  if (!lists) {
    if (failed) $("cards").replaceChildren(el("p", { className: "empty", textContent: t("failed") }));
    else $("cards").replaceChildren(...Array.from({ length: 9 }, () => el("div", { className: "ghost" })));
    return;
  }
  // Searching looks everywhere, not only in the open tab
  shown = lists.filter((l) => {
    const all = fold([l.name.tr, l.name.en, l.about?.tr, l.about?.en, l.by, ...l.sites].join(" "));
    return words.length ? words.every((w) => all.includes(w)) : tab === "theirs" ? mine(l) : advised(l) && (kind === "all" || kindOf(l) === kind);
  });
  // The most wanted first: blocked apps, the other apps, lists
  const rank = (l) => (l.app ? (l.mode === "Except" ? 1 : 0) : 2);
  shown.sort((a, b) => rank(a) - rank(b));
  for (const l of shown) if (!cards.has(l.id)) cards.set(l.id, card(l));
  const now = lang + shown.map((l) => l.id).join();
  if (now !== order || !shown.length) {
    order = now;
    shown.forEach((l, i) => {
      const c = cards.get(l.id);
      c.style.setProperty("--i", Math.min(i, 18));
      c.classList.remove("in", "pop");
      c.classList.add("in");
    });
    $("cards").replaceChildren(...(shown.length ? shown.map((l) => cards.get(l.id)) : [el("p", { className: "empty", textContent: t(tab === "theirs" && !words.length ? "emptyTheirs" : "none") })]));
  } else $("cards").replaceChildren(...shown.map((l) => cards.get(l.id)));
  chosen();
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
  cards.clear();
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
  const logo = $("photo").classList.contains("set") ? picture() : "";
  const ok = await post("/submit", { by: $("s-by").value, email: $("s-email").value.trim(), logo, name: $("s-name").value, about: $("s-about").value, country: $("s-country").value, sites });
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
document.querySelectorAll("[data-open]").forEach((b) => {
  b.onclick = () => {
    formState(b.dataset.open[0] + "-state", "");
    $(b.dataset.open).showModal();
  };
});
// Drawn small on a canvas: the file itself, with its name and place, never leaves the device
$("s-file").onchange = async () => {
  const file = $("s-file").files[0];
  if (!file) return;
  try {
    const image = await createImageBitmap(file);
    const side = Math.min(image.width, image.height);
    const g = $("s-logo").getContext("2d");
    g.imageSmoothingQuality = "high";
    g.clearRect(0, 0, 128, 128);
    g.drawImage(image, (image.width - side) / 2, (image.height - side) / 2, side, side, 0, 0, 128, 128);
    $("photo").classList.add("set");
    formState("s-state", "");
  } catch {
    formState("s-state", "badPhoto");
  }
};
const picture = () => $("s-logo").toDataURL("image/png").split(",")[1];
document.querySelectorAll("dialog").forEach((d) => (d.onclick = (e) => (e.target === d || e.target.closest("[data-close]")) && d.close()));
$("clear").onclick = () => (picked.clear(), chosen());
for (const x of ["ours", "theirs"]) $("tab-" + x).onclick = () => ((tab = x), draw());
$("search").oninput = draw;
$("lang").onclick = () => (saved("lang", (lang = lang === "tr" ? "en" : "tr")), texts(), lists && (choose(), counts()));
$("theme").onclick = () => {
  const turn = () => (document.documentElement.dataset.theme = theme);
  saved("theme", (theme = theme === "dark" ? "light" : "dark"));
  if (still || !document.startViewTransition) return turn();
  const at = $("theme").getBoundingClientRect(), x = at.x + 22, y = at.y + 22;
  document.startViewTransition(turn).ready.then(() => {
    const far = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
    document.documentElement.animate({ clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${far}px at ${x}px ${y}px)`] }, { duration: 550, easing: "ease-in-out", pseudoElement: "::view-transition-new(root)" });
  }, () => {});
};
addEventListener("keydown", (e) => {
  if (e.key === "/" && !document.querySelector("dialog[open]") && !/INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName)) {
    e.preventDefault();
    $("search").focus();
  }
});
addEventListener("hashchange", openShared);

texts();
openShared();

// The rolling name, in the colour of the app
const heroes = [["Discord", "#5865F2"], ["Roblox", "#335FFF"], ["Wattpad", "#FF500A"], ["YouTube", "#FF0000"], ["Telegram", "#26A5E4"], ["Spotify", "#1ED760"]];
function roll(at) {
  const [name, color] = heroes[at % heroes.length];
  $("word").ariaLabel = name;
  $("word").style.setProperty("--c", color);
  $("word").replaceChildren(...[...name].map((x, i) => {
    const e = el("span", { className: "roll", textContent: x, ariaHidden: "true" });
    e.style.setProperty("--i", i);
    return e;
  }));
}
roll(0);
let turn = 0;
if (!still) setInterval(() => document.hidden || roll(++turn), 2600);

// Logos floating around the title
function float() {
  const places = [[2, 12, 1], [90, 10, 1.1], [8, 58, 0.8], [85, 62, 0.9], [15, 2, 0.7], [77, 1, 0.75], [1, 84, 0.7], [94, 38, 0.65], [20, 78, 0.6], [75, 84, 0.7], [5, 36, 0.6], [87, 88, 0.6]];
  const all = lists.filter((l) => l.app && l.logo).sort((a, b) => (a.mode === "Except") - (b.mode === "Except")).slice(0, places.length);
  $("float").replaceChildren(...all.map((l, i) => {
    const b = badge(l);
    const [x, y, s] = places[i];
    for (const [k, v] of [["--x", x + "%"], ["--y", y + "%"], ["--s", s], ["--i", i]]) b.style.setProperty(k, v);
    return b;
  }));
}

function counts() {
  const goal = [lists.filter((l) => l.app).length, lists.filter((l) => !l.app).length, new Set(lists.flatMap((l) => l.sites)).size];
  const start = performance.now();
  const step = (now) => {
    const part = still ? 1 : 1 - (1 - Math.min(1, Math.max(0, now - start) / 900)) ** 3;
    $("stats").textContent = t("stats", ...goal.map((n) => Math.round(n * part)));
    if (part < 1) requestAnimationFrame(step);
  };
  step(start);
}

// Starts with the visitor's own country, as the server sees it. A choice is remembered, so a VPN does not change it.
let every = [], here = "";
function choose() {
  const own = [...new Set(every.map((l) => l.country).filter(Boolean))];
  let chosen = saved("place") ?? here;
  if (chosen !== "all" && chosen !== here && !own.includes(chosen)) chosen = here; // its lists are gone
  lists = every.filter((l) => !l.country || chosen === "all" || l.country === chosen);
  const names = [...new Set([here, ...own])].filter(Boolean).map((c) => [c, country(c)]).sort((a, b) => a[1].localeCompare(b[1], lang));
  options($("place"), [...(here ? [] : [["", t("global")]]), ...names, ["all", t("everywhere")]]);
  $("place").value = chosen;
  $("place").hidden = !own.length;
}
$("place").onchange = () => {
  saved("place", $("place").value);
  choose();
  counts();
  draw();
};
fetch("/lists?all")
  .then((r) => (r.ok ? r.json() : Promise.reject()))
  .then((x) => {
    ({ country: here, lists: every } = x);
    choose();
    float();
    counts();
  })
  .catch(() => (failed = !lists))
  .then(draw);
