// 上の帯に、もう一方の言葉の同じ章への link を足す（artifact-shelf の本の物から、検索を除いた物）。
// 日本語の本は site の root に、英語の本は /en/ に出る（ci/docs-build.sh）。章の file の名は 2 冊で同じ。
(() => {
  const LANGS = { ja: "日本語", en: "English" };
  const SOURCE = "ja"; // site の root に出る言葉。ほかは /<lang>/
  const lang = document.documentElement.lang;
  const siteRoot = new URL((path_to_root || "./") + (lang === SOURCE ? "" : "../"), location.href);
  const bookRoot = new URL(path_to_root || "./", location.href);
  const page = location.href.slice(bookRoot.href.length);
  const right = document.querySelector("#mdbook-menu-bar .right-buttons");
  if (!right) return;
  for (const [code, label] of Object.entries(LANGS)) {
    if (code === lang) continue;
    const a = document.createElement("a");
    a.href = new URL((code === SOURCE ? "" : code + "/") + page, siteRoot).href;
    a.textContent = label;
    a.lang = code;
    a.className = "lang-link";
    right.prepend(a);
  }
})();
