/* Inclusive material reports over each snapshot's real Part instances. */
const PFBom = (() => {
  const model = typeof PF !== "undefined" ? PF : require("./model.js");
  const cache = new WeakMap();
  const relative = (path, scope) => path === scope ? "." : path.startsWith(scope + "/") ? path.slice(scope.length + 1) : path;
  const lengthOf = instance => {
    const value = instance.attributes?.length;
    return value?.unit === "mm" && Number.isFinite(value.value) ? value.value : null;
  };
  function inventory(idx) {
    if (cache.has(idx)) return cache.get(idx);
    const domains = new Map([...idx.instances.keys()].map(path => [path, new Set()]));
    const add = (path, domain) => {
      if (!model.DOMAINS.includes(domain)) return;
      while (path && domains.has(path)) {
        domains.get(path).add(domain); path = idx.instances.get(path).parent;
      }
    };
    for (const port of idx.ports.values()) add(port.instance, port.domain);
    for (const id of idx.joins.keys()) add(idx.nets.get(id).owner, idx.nets.get(id).domain);
    for (const instance of idx.instances.values()) for (const net of Object.values(instance.io || {}))
      add(instance.path, idx.nets.get(net)?.domain);
    const items = [...idx.instances.values()].filter(instance => instance.aspects?.part != null).map(instance => {
      let owner = instance;
      while (!owner.aspects?.assembly && owner.parent) owner = idx.instances.get(owner.parent);
      return {path: instance.path, assembly: owner.path, part: instance.aspects.part,
        tag: instance.attributes?.tag || instance.path.split("/").at(-1),
        domains: [...domains.get(instance.path)].sort(), length: lengthOf(instance)};
    });
    // A termination's parts are on the bill of the assembly that builds it.
    // They are no instance: each is named by the ends it finishes and the
    // contact it is made at, as `pf bom` names it, and points at the wire
    // of its first end, which is where it is found and filtered.
    // The one point each conductor end lands on, where it lands on one: where
    // a ferrule stated before its ends were landed ends up.
    const landing = new Map();
    for (const conductor of idx.design.derived?.conductors || [])
      for (const end of [conductor.a, conductor.b])
        if (end?.lands?.length === 1) landing.set(`${conductor.instance}:${end.name}`, end.lands[0]);
    for (const termination of idx.design.derived?.terminations || []) {
      const ends = termination.ends || [], at = termination.at || null, first = ends[0] || at;
      const points = ends.map(end => landing.get(end));
      const fittedAt = at || (points.length && points.every(point => point && point === points[0]) ? points[0] : null);
      if (!first) continue;
      const path = idx.ports.get(first)?.instance || first.slice(0, first.lastIndexOf(":"));
      const label = at ? `${ends.join(" + ")} at ${at}` : ends.join(" + ");
      for (const part of termination.parts || [])
        items.push({path, assembly: termination.assembly, part, tag: label, termination: {label, form: termination.form, ends, at, fittedAt},
          domains: domains.has(path) ? [...domains.get(path)].sort() : [], length: null});
    }
    // Mounting hardware is on the bill of the assembly whose layout places
    // it, and is no instance either: a rail or a duct by its cut length, a
    // bracket by where it sits. Each is named by its place in the layout.
    const mm = value => `${Math.round(value * 10) / 10} mm`;
    for (const arranged of idx.design.derived?.arrangements || []) {
      const add = (part, label, where, length = null) => part && items.push({path: arranged.assembly,
        assembly: arranged.assembly, part, tag: label, mounting: {label, where}, domains: [], length});
      for (const [id, rail] of Object.entries(arranged.rails || {}))
        add(rail.part, `rail ${id}`, `${mm(rail.length)} cut`, rail.length);
      for (const [id, duct] of Object.entries(arranged.ducts || {}))
        add(duct.part, `duct ${id}`, `${mm(duct.length)} cut`, Math.round(duct.length * 10) / 10);
      for (const item of arranged.items || [])
        add(item.part, item.id, `on rail ${item.rail} at ${mm(item.offset)}`);
    }
    cache.set(idx, items); return items;
  }
  const visible = (item, domains) => !item.domains.length || item.domains.some(domain => domains.has(domain));
  function summarize(items) {
    const measured = items.filter(item => item.length !== null);
    const known = measured.reduce((sum, item) => sum + item.length, 0);
    return {quantity: items.length, instances: items.filter(item => !item.termination && !item.mounting).map(item => item.path),
      terminations: items.filter(item => item.termination).map(item => item.termination.label),
      mounted: items.filter(item => item.mounting).map(item => item.mounting.label), items,
      total_length: items.length && measured.length === items.length ? {value: known, unit: "mm"} : null,
      known_length: measured.length ? {value: known, unit: "mm"} : null,
      missing_lengths: items.length - measured.length};
  }
  function snapshot(idx, scope, domains = model.DOMAINS) {
    const active = model.domainSet(domains);
    const all = idx ? inventory(idx).filter(item => model.within(item.path, scope)) : [];
    const items = all.filter(item => visible(item, active)), groups = new Map();
    // Parts finishing conductor ends are a row of their own beside the same
    // part recorded as an instance: one is fitted, the other is stocked.
    for (const item of items) {
      const id = model.stable([scope, item.assembly, item.part, ...(item.termination ? ["termination"] : []),
        ...(item.mounting ? ["mounting"] : [])]);
      if (!groups.has(id)) groups.set(id, {id, assembly: item.assembly, part: item.part, termination: !!item.termination,
        mounting: !!item.mounting, items: []});
      groups.get(id).items.push(item);
    }
    const order = item => item.termination?.label ?? item.mounting?.label ?? item.path;
    const instance = item => !item.termination && !item.mounting;
    return {fullCount: all.filter(instance).length, count: items.filter(instance).length,
      mountingCount: all.filter(item => item.mounting).length,
      terminationCount: all.filter(item => item.termination).length,
      neutralCount: items.filter(item => !item.domains.length).length,
      rows: [...groups.values()].map(row => ({id: row.id, assembly: row.assembly, part: row.part, termination: row.termination,
        mounting: row.mounting,
        ...summarize(row.items.sort((a,b) => order(a).localeCompare(order(b))))}))};
  }
  const title = part => [part.manufacturer, part.mpn, part.kind].filter(Boolean).join(" · ") || "Recorded part";
  // A catalogue part carries its prose and its datasheet link with it. Both
  // describe the part and neither specifies it, so a row and its export state
  // what is ordered; the whole record stays in the selection panel.
  const specification = ({doc, datasheet, ...ordered}) => model.stable(ordered);
  function report(current, previous, scope, domains = model.DOMAINS) {
    const now = snapshot(current, scope, domains), before = snapshot(previous, scope, domains);
    const rows = new Map(), empty = () => summarize([]);
    for (const [name, data] of [["previous", before], ["current", now]]) for (const item of data.rows) {
      if (!rows.has(item.id)) rows.set(item.id, {id: item.id, assembly: item.assembly, part: item.part,
        termination: item.termination, mounting: item.mounting, current: empty(), previous: empty()});
      rows.get(item.id)[name] = item;
    }
    for (const row of rows.values()) {
      row.delta = row.current.quantity - row.previous.quantity;
      const length = value => value.quantity ? value.total_length?.value ?? null : 0;
      const a = length(row.current), b = length(row.previous);
      row.lengthDelta = a !== null && b !== null ? a - b : null;
      row.changed = model.stable(row.current.items) !== model.stable(row.previous.items);
    }
    return {scope, comparison: !!previous, current: now, previous: before, rows: [...rows.values()]};
  }
  function ordered(report, state = {}, changesOnly = false) {
    const key = row => state.sort === "quantity" ? row.current.quantity
      : state.sort === "length" ? row.current.total_length?.value ?? null : title(row.part);
    return report.rows.filter(row => !changesOnly || row.changed).sort((a,b) => {
      const group = a.assembly.localeCompare(b.assembly);
      if (group) return group;
      const x = key(a), y = key(b);
      const order = x === null ? (y === null ? 0 : 1) : y === null ? -1
        : typeof x === "number" ? x - y : x.localeCompare(y);
      return (state.descending ? -order : order) || a.id.localeCompare(b.id);
    });
  }
  // Quote all cells and neutralize spreadsheet formula prefixes in authored text.
  const cell = value => {
    let text = value == null ? "" : String(value);
    if (typeof value === "string" && /^[\s]*[=+\-@]/.test(text)) text = "'" + text;
    return '"' + text.replaceAll('"', '""') + '"';
  };
  function csv(data, rows) {
    const header = ["Assembly", "Part", "Specification", "Quantity", "Total length (mm)",
      "Known subtotal (mm)", "Instances without length", "Domains", "Instances", "Tags", "Terminations", "Mounted"];
    if (data.comparison) header.push("Previous quantity", "Quantity delta", "Previous total length (mm)",
      "Length delta (mm)", "Previous instances");
    const records = rows.map(row => {
      const current = row.current, previous = row.previous;
      const domains = [...new Set([...current.items, ...previous.items].flatMap(item => item.domains.length ? item.domains : ["unclassified"]))].sort();
      const values = [row.assembly, title(row.part), specification(row.part), current.quantity,
        current.total_length?.value, current.known_length?.value, current.missing_lengths, domains.join("; "),
        current.instances.join("; "), current.items.filter(item => !item.termination && !item.mounting).map(item => item.tag).join("; "),
        current.terminations.join("; "), current.items.filter(item => item.mounting)
          .map(item => `${item.mounting.label}: ${item.mounting.where}`).join("; ")];
      if (data.comparison) values.push(previous.quantity, row.delta, previous.total_length?.value,
        row.lengthDelta, previous.instances.join("; "));
      return values;
    });
    return [header, ...records].map(row => row.map(cell).join(",")).join("\r\n") + "\r\n";
  }
  const lengthText = value => value.total_length ? `${value.total_length.value} mm`
    : value.known_length ? `${value.known_length.value} mm known; ${value.missing_lengths} unrecorded` : "Not recorded";
  const deltaText = number => number > 0 ? `+${number}` : String(number);
  const countText = (number, noun) => `${number} ${number === 1 ? noun : noun + "s"}`;
  // A termination read from where the reader stands: its ends, and the
  // contact it is made at.
  const formName = form => form ? form[0].toUpperCase() + form.slice(1).replaceAll("-", " ") : "Termination";
  const ends = (termination, scope) => {
    const shown = termination.ends.map(end => relative(end, scope)).join(" + ");
    return termination.at ? `${shown} at ${relative(termination.at, scope)}` : shown;
  };
  function render(ctx, ticket) {
    const {$, el, button} = PFUI, host = $("report"), state = ctx.reportState();
    const focused = host.contains(document.activeElement) ? document.activeElement.dataset.reportFocus : null;
    const data = report(ctx.current, ctx.old, ctx.scope, ctx.domains);
    const rows = ordered(data, state, ctx.changesOnly);
    host.replaceChildren(); host.setAttribute("aria-label", `Bill of materials of ${ctx.scope}`);
    const heading = el("h2", "Bill of materials"), controls = el("div", undefined, "report-controls");
    const sorting = el("select"), label = el("label", "Sort within assemblies "); label.appendChild(sorting);
    sorting.dataset.reportFocus = "sort";
    for (const [value, text] of [["part","Part"],["quantity","Quantity"],["length","Material length"]]) {
      const option = el("option", text); option.value = value; sorting.appendChild(option);
    }
    sorting.value = state.sort;
    sorting.addEventListener("change", () => ctx.updateReport({sort: sorting.value}));
    const direction = button(state.descending ? "Descending ↓" : "Ascending ↑",
      () => ctx.updateReport({descending: !state.descending}), "report-action");
    direction.dataset.reportFocus = "direction";
    const download = button("Export CSV", () => {
      const url = URL.createObjectURL(new Blob([csv(data, rows)], {type:"text/csv;charset=utf-8"}));
      const link = el("a"); link.href = url; link.download = `${ctx.scope.replaceAll("/", "-")}-bom.csv`;
      link.click(); setTimeout(() => URL.revokeObjectURL(url), 1000);
    }, "report-action");
    download.dataset.reportFocus = "export";
    controls.append(label, direction, download,
      button(`Return to ${ctx.lastDrawing === "layout" ? "Layout" : "Schematic"}`,
        () => ctx.setView(ctx.lastDrawing), "report-action"));
    const shown = rows.reduce((sum,row) => sum + (row.termination || row.mounting ? 0 : row.current.quantity), 0);
    const finishing = rows.reduce((sum,row) => sum + (row.termination ? row.current.quantity : 0), 0);
    const mounting = rows.reduce((sum,row) => sum + (row.mounting ? row.current.quantity : 0), 0);
    const summary = el("p", `${shown} of ${data.current.fullCount} recorded part instances shown` +
      (data.current.terminationCount ? ` · ${finishing} of ${countText(data.current.terminationCount, "termination part")}` : "") +
      (data.current.mountingCount ? ` · ${mounting} of ${countText(data.current.mountingCount, "mounting part")}` : "") +
      ` · ${countText(rows.length, "row")}` +
      (data.comparison ? ` · Previous scope: ${data.previous.fullCount} recorded part instances` : ""), "report-summary");
    summary.setAttribute("role", "status");
    host.append(heading, controls, summary);
    host.appendChild(el("p", "Includes this scope and nested assemblies. Unclassified material stays visible under domain filters. Only explicitly recorded Parts are counted, the parts each termination fits to conductor ends, and the mounting hardware each layout places.", "hint"));
    const notices = [];
    if (!ctx.domains.size) notices.push("No connection domains selected; unclassified material remains visible.");
    if (data.current.count < data.current.fullCount || data.previous.count < data.previous.fullCount)
      notices.push("Domain filters hide some recorded parts. Full-scope totals are unchanged.");
    if (ctx.changesOnly) notices.push("Unchanged BOM rows are hidden.");
    ctx.notice(notices); ctx.empty(""); ctx.status("");
    if (!rows.length) host.appendChild(el("p", data.current.fullCount || data.previous.fullCount
      ? "No parts match these filters." : "No parts recorded in this scope.", "report-empty"));
    const groups = new Map();
    for (const row of rows) {
      if (!groups.has(row.assembly)) groups.set(row.assembly, []);
      groups.get(row.assembly).push(row);
    }
    for (const [assembly, items] of groups) {
      const section = el("details", undefined, "bom-assembly"); section.dataset.assembly = assembly;
      section.open = !state.collapsed.has(assembly);
      section.appendChild(el("summary", `${relative(assembly, ctx.scope)} · ${countText(items.reduce((sum,row)=>sum+row.current.quantity,0), "current part")}`));
      section.addEventListener("toggle", () => {
        if (!section.isConnected) return;
        if (section.open) state.collapsed.delete(assembly); else state.collapsed.add(assembly);
      });
      const table = el("table", undefined, "bom-table"), head = el("thead"), header = el("tr");
      const columns = ["Part / specification", "Quantity", "Material length"];
      if (data.comparison) columns.push("Previous", "Δ quantity", "Previous length", "Δ length");
      for (const name of columns) { const cell = el("th",name); cell.scope="col"; header.appendChild(cell); }
      head.appendChild(header); table.appendChild(head);
      const body = el("tbody");
      for (const row of items) {
        const tr = el("tr"); tr.dataset.bomRow = row.id;
        tr.addEventListener("click", event => { if (!event.target.closest("button")) ctx.selectBom(row); });
        if (ctx.selected.kind === "bom" && ctx.selected.id === row.id) tr.classList.add("selected");
        const name = el("td"), select = button(title(row.part), () => ctx.selectBom(row), "link");
        select.dataset.reportFocus = row.id; select.setAttribute("aria-pressed",String(ctx.selected.kind === "bom" && ctx.selected.id === row.id));
        name.append(select, el("div", specification(row.part), "bom-spec"));
        const neutral = [...row.current.items, ...row.previous.items].some(item => !item.domains.length);
        const domains = [...new Set([...row.current.items, ...row.previous.items].flatMap(item => item.domains))];
        name.appendChild(el("div", [...domains.map(PFUI.domainLabel), ...(neutral ? ["Unclassified material"] : [])].join(" · "), "hint"));
        const sources = row.current.quantity ? row.current.items : row.previous.items;
        name.appendChild(el("div", row.termination ? `Finishes ${sources.map(item => ends(item.termination, ctx.scope)).join(", ")}`
          : row.mounting ? `Mounting · ${sources.map(item => item.mounting.label).join(", ")}`
          : sources.map(item => `${relative(item.path, ctx.scope)}${item.tag !== item.path.split("/").at(-1) ? ` (${item.tag})` : ""}`).join(", "), "bom-sources"));
        tr.append(name, el("td",String(row.current.quantity)), el("td",lengthText(row.current)));
        if (data.comparison) tr.append(el("td",String(row.previous.quantity)), el("td",deltaText(row.delta)),
          el("td",lengthText(row.previous)), el("td",row.lengthDelta === null ? "Not recorded" : `${deltaText(row.lengthDelta)} mm`));
        body.appendChild(tr);
      }
      table.appendChild(body); section.appendChild(table); host.appendChild(section);
    }
    host.scrollTo(state.left, state.top);
    if (focused) host.querySelector(`[data-report-focus="${CSS.escape(focused)}"]`)?.focus({preventScroll:true});
    ctx.finish(ticket, {provider:"bom", availability:"ready", rows:String(rows.length)});
  }
  function inspect(ctx) {
    const {$, el, button} = PFUI, panel = $("detail"), selection = ctx.selected;
    $("preview").hidden = true; $("detail-title").textContent = "BOM constituents"; panel.replaceChildren();
    const data = report(ctx.current, ctx.old, selection.scope, ctx.domains);
    let row = data.rows.find(row => row.id === selection.id);
    if (!row) {
      row = report(ctx.current, ctx.old, selection.scope).rows.find(row => row.id === selection.id);
      if (row) panel.appendChild(el("p", "This selected part group is hidden by the domain filters.", "hint"));
    }
    if (!row) { panel.appendChild(el("p", "This part group is no longer recorded.")); return; }
    panel.append(el("h3",title(row.part)), el("p",`${row.current.quantity} current · ${lengthText(row.current)}`));
    if (data.comparison) panel.appendChild(el("p",`${row.previous.quantity} previous · ${lengthText(row.previous)} · Quantity change ${deltaText(row.delta)}`));
    panel.appendChild(el("pre",JSON.stringify(row.part,null,2)));
    if (row.termination) return inspectTerminations(ctx, row, selection.scope, data.comparison);
    if (row.mounting) {
      const list = el("ul", undefined, "record-list");
      for (const item of row.current.items.length ? row.current.items : row.previous.items)
        list.appendChild(el("li", `${item.mounting.label} · ${item.mounting.where}`));
      panel.append(el("p", `Mounting hardware of ${relative(row.assembly, selection.scope)}: placed by its layout, in no schematic.`, "hint"), list);
      return;
    }
    const paths = [...new Set([...row.current.instances, ...row.previous.instances])].sort();
    const list = el("ul",undefined,"record-list");
    for (const path of paths) {
      const now = row.current.items.find(item=>item.path===path), before = row.previous.items.find(item=>item.path===path);
      const item = el("li"), currentExists = ctx.current.instances.has(path);
      const select = button(relative(path, selection.scope), () => ctx.select("instances",path), "link");
      select.dataset.bomInstance = path;
      // Only the snapshots this constituent is actually in get a length. A
      // part it has left says nothing about what it measures now; that belongs
      // to whichever group it moved to.
      const measure = (label, item) => item ? `${label}: ${item.length ?? "not recorded"}${item.length != null ? " mm" : ""}` : null;
      item.append(select, el("p", [!data.comparison ? null : now ? "Current" : "Previous only in this group",
        before && now ? "Also in previous group" : null,
        measure(data.comparison ? "Current length" : "Length", now),
        data.comparison ? measure("Previous length", before) : null]
        .filter(Boolean).join(" · "), "hint"));
      if (!now && currentExists) item.appendChild(el("p","Inspection opens this instance's current specification.","hint"));
      const locate = button("Locate", () => ctx.locateInstance(path)); locate.dataset.locateInstance = path;
      item.appendChild(locate); list.appendChild(item);
    }
    panel.appendChild(list);
  }
  // A termination part has no instance to open: each entry names the ends
  // it finishes, and opens and locates the wire it is on.
  function inspectTerminations(ctx, row, scope, comparison) {
    const {$, el, button} = PFUI, list = el("ul", undefined, "record-list");
    const labels = [...new Set([...row.current.terminations, ...row.previous.terminations])].sort();
    for (const label of labels) {
      const now = row.current.items.find(item => item.termination.label === label);
      const one = now || row.previous.items.find(item => item.termination.label === label);
      const item = el("li"), select = button(ends(one.termination, scope), () => ctx.select("instances", one.path), "link");
      select.dataset.bomTermination = label;
      item.append(select, el("p", [formName(one.termination.form),
        `on ${relative(one.path, scope)}`, comparison ? (now ? "Current" : "Previous only in this group") : null]
        .filter(Boolean).join(" · "), "hint"));
      if (ctx.current.instances.has(one.path)) {
        const locate = button("Locate", () => ctx.locateInstance(one.path)); locate.dataset.locateInstance = one.path;
        item.appendChild(locate);
      }
      // Where it ends up: the component whose contact the end lands in.
      const host = one.termination.fittedAt && ctx.current.ports.get(one.termination.fittedAt)?.instance;
      if (host) {
        const open = button(`Fitted at ${relative(host, scope)}`, () => ctx.select("instances", host), "link");
        open.dataset.bomFittedAt = host;
        item.appendChild(open);
      }
      list.appendChild(item);
    }
    $("detail").appendChild(list);
  }
  return {inventory, snapshot, report, ordered, csv, render, inspect, title};
})();
if (typeof module !== "undefined") module.exports = PFBom;
