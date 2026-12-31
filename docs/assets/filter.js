// Keep every row readable when JavaScript is disabled.
const form = document.getElementById("instruction-filter");
if (form) {
  const input = form.querySelector("input");
  const output = form.querySelector("output");
  const normalize = text => text.normalize("NFKC").toLowerCase();
  const groups = [];
  const introduction = [];
  let current;
  let total = 0;
  for (let el = form.nextElementSibling; el; el = el.nextElementSibling) {
    if (el.tagName === "H2") {
      current = { elements: [], rows: [] };
      groups.push(current);
    }
    if (!current) {
      introduction.push(el);
      continue;
    }
    current.elements.push(el);
    for (const row of el.querySelectorAll("tbody tr")) {
      // Several instructions share a row. Index each name with its common signature.
      const details = [...row.cells].slice(1).map(cell => cell.textContent).join(" ");
      const names = [...row.cells[0].querySelectorAll("code")].map(code => ({
        code, text: normalize(code.textContent + " " + details)
      }));
      total += names.length;
      current.rows.push({ row, names });
    }
  }

  function target(hash) {
    try {
      return document.getElementById(decodeURIComponent(hash.slice(1)));
    } catch {
      return null;
    }
  }

  const toc = [...document.querySelectorAll(".md-nav--secondary a[href^='#']")];

  function update() {
    const terms = normalize(input.value).split(/\s+/).filter(Boolean);
    let count = 0;
    for (const el of introduction) el.hidden = terms.length > 0;
    for (const group of groups) {
      const before = count;
      for (const { row, names } of group.rows) {
        for (const { code, text } of names) {
          code.hidden = !terms.every(term => text.includes(term));
          if (!code.hidden) count++;
        }
        row.hidden = names.every(({ code }) => code.hidden);
      }
      for (const el of group.elements) el.hidden = terms.length > 0 && count === before;
    }
    for (const link of toc) link.closest("li").hidden = target(link.hash)?.hidden ?? false;
    output.textContent = count ? `${count} / ${total} 件` :
      "一致する命令がありません。検索語を変えてください。";
  }

  function save(clearHash = true) {
    const url = new URL(location.href);
    if (clearHash) url.hash = "";
    if (input.value.trim()) url.searchParams.set("op", input.value);
    else url.searchParams.delete("op");
    history.replaceState(history.state, "", url);
  }

  function restore() {
    input.value = new URL(location.href).searchParams.get("op") || "";
    update();
    const heading = target(location.hash);
    if (heading?.hidden) {
      input.value = "";
      update();
      save(false);
      heading.scrollIntoView();
    }
  }

  input.addEventListener("input", () => { update(); save(); });
  form.addEventListener("submit", event => event.preventDefault());
  form.addEventListener("reset", event => {
    event.preventDefault();
    input.value = "";
    update();
    save();
    input.focus();
  });
  window.addEventListener("popstate", restore);
  window.addEventListener("hashchange", restore);
  form.hidden = false;
  restore();
}
