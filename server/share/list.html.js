// The page behind a shared list link. Everything after "#" is untrusted: it is only ever shown as text.
export default `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>Unhush</title>
<style>
  :root { color-scheme: dark light; font: 16px/1.5 system-ui, sans-serif }
  body { max-width: 34rem; margin: 0 auto; padding: 2rem 1rem }
  button { font: inherit; padding: .6rem 1.2rem; border-radius: 99px; border: 1px solid; background: none; color: inherit; cursor: pointer }
  ul { padding-left: 1.2rem; overflow-wrap: anywhere }
</style>
<h1 id="title"></h1>
<p id="how"></p>
<p><button id="copy"></button></p>
<ul id="sites"></ul>
<p><a id="get" href="https://github.com/canersin/unhush"></a></p>
<script>
  const tr = navigator.language.startsWith("tr"), t = (a, b) => (tr ? a : b), put = (id, x) => (document.getElementById(id).textContent = x);
  const [mode, ...sites] = location.hash.slice(1).split(",");
  const good = ["only", "except"].includes(mode) && sites.length > 0;
  document.documentElement.lang = t("tr", "en");
  put("title", good ? t(sites.length + " sitelik Unhush listesi", "Unhush list with " + sites.length + " sites") : t("Bu bağlantıda liste yok", "No list in this link"));
  put("how", good ? t("Bağlantıyı kopyala, Unhush'ta Siteler sayfasındaki adres kutusuna yapıştır. Eklemeden önce siteler gösterilir, kendi listen silinmez.", "Copy the link and paste it into the address box on Unhush's Sites page. You see the sites before adding them, and your own list is kept.") : "");
  put("copy", t("Bağlantıyı kopyala", "Copy link"));
  put("get", t("Unhush'u indir", "Get Unhush"));
  const button = document.getElementById("copy");
  button.hidden = !good;
  button.onclick = () => navigator.clipboard.writeText(location.href).then(() => put("copy", t("Kopyalandı", "Copied")));
  if (good) document.getElementById("sites").append(...sites.slice(0, 5000).map((x) => Object.assign(document.createElement("li"), { textContent: x })));
</script>`;
