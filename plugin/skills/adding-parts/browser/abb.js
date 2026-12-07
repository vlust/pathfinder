// ABB: every value of a product, from its page on new.abb.com.
//
// Run in a browser tab open at https://new.abb.com/products/<order code>
// (ABB's servers reset scripted requests, so the page has to be a browser's).
// The page embeds the product as JSON: each value is an object with
// "attributeName" and "values": [{"text": ...}]. This walks that JSON and
// returns the rows `datasheet.py` keeps as a source:
//
//   {"url": <the page>, "title": <its title>,
//    "rows": [{"code": ..., "name": ..., "value": ...}, ...]}
//
// Save the result to a file and run
// `datasheet.py rows.json --into <library> --mpn <mpn>`.
// Left out: the page's access token, and the rows ABB repeats per sales
// unit (codes ending in `_PU<unit>`: lead time, stock, country of origin by
// warehouse), which say nothing about the part. Markup in a name or value,
// such as `U<sub>s</sub>`, is reduced to its text.
(() => {
  const rows = new Map();
  const seen = new Set();
  // A template's content is inert: nothing in it loads or runs.
  const text = (html) => {
    const node = document.createElement("template");
    node.innerHTML = String(html);
    return node.content.textContent.replace(/\s+/g, " ").trim();
  };
  const walk = (node) => {
    if (!node || typeof node !== "object" || seen.has(node)) return;
    seen.add(node);
    if (typeof node.attributeName === "string" && Array.isArray(node.values)) {
      const code = node.attributeCode || node.attributeName;
      const value = node.values
        .map((v) => (v && typeof v === "object" ? v.text ?? v.value : v))
        .filter((v) => v !== undefined && v !== null)
        .map(text)
        .filter((v) => v !== "")
        .join("; ");
      const perSalesUnit = /_PU[A-Z0-9]+$/.test(code);
      if (!node.isInternal && !node.internal && !perSalesUnit && !rows.has(code)) {
        rows.set(code, { code, name: text(node.attributeName), value });
      }
    }
    for (const value of Object.values(node)) walk(value);
  };
  if (window.model) {
    walk(window.model);
  } else {
    // Without the page's model variable, the same JSON is in a script.
    for (const script of document.scripts) {
      const source = script.textContent;
      const start = source.indexOf("{");
      if (!source.includes('"attributeName"') || start < 0) continue;
      try {
        walk(JSON.parse(source.slice(start, source.lastIndexOf("}") + 1)));
      } catch (_) {}
    }
  }
  return { url: location.origin + location.pathname, title: document.title, rows: [...rows.values()] };
})()
