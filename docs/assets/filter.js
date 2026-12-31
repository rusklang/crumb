// Keep every row readable when JavaScript is disabled.
const filter = document.querySelector("#instruction-filter");
if (filter) {
  const input = filter.querySelector("input");
  const output = filter.querySelector("output");
  const groups = [];
  const introduction = [];
  let current;
  for (let el = filter.nextElementSibling; el; el = el.nextElementSibling) {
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
      const names = [...row.cells[0].querySelectorAll("code")];
      current.rows.push({ row, names, text: row.textContent.toLowerCase() });
    }
  }

  function update() {
    const keyword = input.value.trim().toLowerCase();
    let count = 0;
    for (const el of introduction) el.hidden = !!keyword;
    for (const group of groups) {
      let hits = 0;
      for (const {row, names, text} of group.rows) {
        const matches = names.filter(name => name.textContent.includes(keyword));
        row.hidden = !text.includes(keyword);
        for (const name of names) name.hidden = matches.length > 0 && !matches.includes(name);
        if (!row.hidden) hits += matches.length || names.length;
      }
      for (const el of group.elements) el.hidden = !!keyword && !hits;
      count += hits;
    }
    output.textContent = count ? count + " 命令" : "該当する命令はありません";
  }
  filter.hidden = false;
  input.addEventListener("input", update);
  update();

  // A TOC link should also work after its section has been filtered out.
  document.querySelectorAll(".md-nav--secondary a[href^='#']").forEach(link => {
    link.addEventListener("click", () => {
      const heading = document.getElementById(decodeURIComponent(link.hash.slice(1)));
      if (heading?.hidden) {
        input.value = "";
        update();
      }
    });
  });
}
