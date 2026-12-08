/* The sidebar: the selected thing, and only that.
 *
 * One structure for every selection, so a thing is found by where it is:
 * three zones, always drawn and always in this order, none of which moves or
 * changes height because a selection has nothing for it. Identity, four
 * lines (name, type, where it is, purpose). Tabs, the same ones in the same
 * order for every part and module: Pinout (IO for a module), Channels,
 * About, Findings; a tab with nothing in it is dimmed and keeps its place.
 * And at the foot the view, Layout and 3D, at the height the reader gave it:
 * a part with nothing to draw shows the empty frame. What a selection lacks
 * is said by dimming and emptiness, never by a sentence.
 *
 * Two kinds of table, and which one a selection gets depends only on what
 * it is. A thing with pins, a part or a module, gets its pinout: one table
 * per domain under its band, Pin · Signal · Via · To · Net · Description
 * (Port · Via · To · Line · Description where fluidic), its rows grouped by
 * the interfaces it states. A thing made of connections, a cable, a net or
 * a harness section, gets Connection · Signal · From · To. Every row is one
 * line, never wrapped, and the sidebar's width says which columns show.
 * What is at a pin is a mark, what it carries a chip that follows the
 * signal. Every row is read from what the build recorded: no far end is
 * ever found by walking nets, and no signal is concluded here.
 *
 * Everything here reads the selection and the built design; selecting and
 * following are the shell's, so a click here arrives the same way as one on
 * the drawing. Nothing is concluded here that the build did not record.
 */
// @ts-nocheck
import * as PF from "./model.ts";
import * as PFUI from "./ui.ts";
import * as PFPanel from "./panel.ts";
import * as PFBoard from "./board.ts";
import * as PFScene from "./scene.ts";
import * as PFValidation from "./validation.ts";
const {$, el, button, svg, activate, localName, quantity, domainLabel} = PFUI;
const capital = word => word.charAt(0).toUpperCase() + word.slice(1);
// Which face of a part the reader chose, per part. It is the reader's, not
// the selection's, so it survives selecting something else and coming back.
const faceChoice = new Map();
// The tab and the view the reader chose last. Both are the reader's and
// carry over to the next selection: a tab is kept where it has something
// to show there, and a dimmed one only for the selection it was pressed on.
// A selection's first tab is one choice whatever it is called, Pinout, IO
// or Carries: it is the tab of what the selection is made of.
const FIRST = "first";
let wanted = {tab: FIRST, on: null},
  viewChoice = "layout";

// --- What the selection is --------------------------------------------------
// The kind of thing a selection is, read from what the build recorded.
function kindOf(idx, path, kind = "instances") {
  if (kind === "connections") return idx.connections.has(path) ? "connection" : null;
  if (kind === "nets") return idx.nets.has(path) ? "net" : null;
  const record = idx.instances.get(path);
  if (!record) return null;
  if (idx.cables.has(path)) return "cable";
  return record.kind === "module" ? "module" : "component";
}

// --- Small builders ----------------------------------------------------------
// A path as read from where the drawing is: below the scope, from the
// scope; elsewhere, from the sheet's root, whose name every path repeats.
const relative = (path, scope) =>
  path.startsWith(`${scope}/`)
    ? path.slice(scope.length + 1)
    : path.includes("/")
      ? path.slice(path.indexOf("/") + 1)
      : path;
// A link names a thing and is the only control in a table that navigates.
// In a row on a node it carries that node along: the thing it names is
// selected, and the node stays highlighted.
function link(ctx, path, label = relative(path, ctx.scope), net = null) {
  const item = button(
    label,
    event => {
      event.stopPropagation();
      ctx.select("instances", path, net);
    },
    "link",
  );
  item.dataset.select = path;
  return item;
}
// A port named the way a reader finds it: its part and its port. Following
// it opens the face of the part that port is on.
// A path as read from a module: from where the two part ways, so a part
// in the module is its name, and one further off its module too.
function readFrom(path, module) {
  const a = path.split("/"),
    b = module.split("/");
  let n = 0;
  while (n < a.length - 1 && n < b.length && a[n] === b[n]) n++;
  return a.slice(n).join("/");
}
// Read from a module, a port is named as its part marks it: a contact
// by its name, `face.1` as 1 where no other pin is a 1.
function portLink(ctx, idx, id, net = null, from = null) {
  const port = idx.ports.get(id);
  if (!port) return el("span", id);
  const item = button(
    `${from ? readFrom(port.instance, from) : relative(port.instance, ctx.scope)}.${from ? markOf(idx, port) : port.name}`,
    event => {
      event.stopPropagation();
      const face = facesOf(idx, idx.instances.get(port.instance))?.find(one => one.ports.some(p => p.id === id));
      if (face) faceChoice.set(port.instance, face.id);
      ctx.select("instances", port.instance, net);
    },
    "link",
  );
  item.dataset.select = port.instance;
  item.dataset.port = id;
  return item;
}
// A net by its name, as a link to the net.
function netLink(ctx, _idx, net, label = ctx.netLabel(net)) {
  const item = button(
    label,
    event => {
      event.stopPropagation();
      ctx.select("nets", net, net);
    },
    "link net-link",
  );
  item.dataset.net = net;
  item.title = net;
  return item;
}
// Where one end of a connection is: the ports it lands on, else the io it
// names, else free.
function endCell(ctx, idx, one, end, net, from = null) {
  const at = one?.[end];
  if (at?.lands?.length) return joined(at.lands.map(id => portLink(ctx, idx, id, net, from)));
  if (at?.at?.io)
    return el("span", `${from ? readFrom(one.owner, from) : relative(one.owner, ctx.scope)}.${at.at.io}`, "io-end");
  return at?.at === "free" ? el("span", "free", "free-end") : "";
}
// Whether a row is on what is followed: where a signal is followed, the
// row that carries it; where one wire is, that wire's row; else a row on
// the followed node.
function lit(ctx, {net, connection, signal}) {
  const {kind, followed} = ctx.highlight;
  if (kind === "signals") return !!signal && signal === followed;
  if (kind === "connections") return !!connection && ctx.highlight.connections.has(connection);
  return !!net && ctx.highlight.nets.has(net);
}
// A table of the sidebar: one line per row, never wrapped, its columns
// keyed so the sidebar's width says which of them show (the stylesheet
// holds the order of importance). Each column is `[key, heading]`. Rows
// come in sections: a section with a `bar` is a group under it, its rows
// tied by a rail, and the group closes from its bar. A row is
// `{cells: {key: content}, attrs, net, signal, className, after}`; one on
// a node highlights that node when clicked anywhere but on a control.
// The longest name a table's first column may be made wide enough for, in
// characters; a longer one ends in an ellipsis like any other value.
const NAME_FITS = 18;
function grid(ctx, columns, sections, className = "") {
  const node = el("table", undefined, `pin-table grid ${className}`),
    head = el("thead"),
    line = el("tr");
  // The first column names the row, a pin or an io, and a name is the one
  // value that is not cut: the column is as wide as the longest of the
  // table's names, the mono face making a character one `ch`. What follows
  // a name in its cell, a contact's side or a group's field, stands a
  // little off it.
  const first = columns[0][0],
    wide = part =>
      typeof part === "string"
        ? part.length
        : part
          ? part.textContent.length + (part.children?.length > 1 ? 1.5 : 0)
          : 0;
  const names = sections.flatMap(section =>
    section.rows.map(row => [row.cells[first]].flat().reduce((sum, part) => sum + wide(part), 0)),
  );
  node.style.setProperty("--name", `${Math.min(NAME_FITS, Math.max(0, ...names)) + 0.5}ch`);
  node.setAttribute("role", "table");
  line.setAttribute("role", "row");
  for (const [key, name] of columns) {
    // The via column's heading names a column of marks and goes with
    // the names beside them.
    const cell = el("th", key === "via" ? undefined : name);
    cell.scope = "col";
    if (key === "via") cell.appendChild(el("span", name, "via-name"));
    cell.dataset.col = key;
    cell.dataset.column = name;
    cell.setAttribute("role", "columnheader");
    line.appendChild(cell);
  }
  head.appendChild(line);
  node.appendChild(head);
  for (const section of sections) {
    const body = el("tbody");
    body.setAttribute("role", "rowgroup");
    if (section.bar) {
      body.className = "group";
      body.dataset.group = section.bar.key;
      body.appendChild(section.bar.row);
      body.classList.toggle("closed", !!section.closed);
    }
    if (!section.closed)
      for (const row of section.rows) {
        const tr = el("tr");
        tr.setAttribute("role", "row");
        if (row.attrs) Object.assign(tr.dataset, row.attrs);
        if (row.className) tr.className = row.className;
        if (section.bar) tr.classList.add("in");
        for (const [key, name] of columns) {
          const cell = el("td");
          cell.dataset.col = key;
          cell.dataset.column = name;
          cell.setAttribute("role", "cell");
          for (const part of [row.cells[key]].flat())
            if (part !== null && part !== undefined && part !== "")
              cell.append(typeof part === "string" ? document.createTextNode(part) : part);
          // The whole of what a cell holds is its hover text, as a cell
          // never wraps and may be cut short.
          if (cell.textContent) cell.title = cell.textContent;
          tr.appendChild(cell);
        }
        if (row.net) tr.dataset.net = row.net;
        if (row.signal) tr.dataset.signal = row.signal;
        if (row.net || row.signal)
          tr.classList.toggle(
            "highlight",
            lit(ctx, {net: row.net, connection: row.attrs?.connection, signal: row.signal}),
          );
        if (row.net) {
          tr.classList.add("net-row");
          PFUI.activate(tr, () => ctx.followNet(row.net));
          tr.removeAttribute("role");
          tr.setAttribute("role", "row");
        }
        body.appendChild(tr);
        for (const after of row.after || []) body.appendChild(after);
      }
    node.appendChild(body);
  }
  return node;
}
const joined = parts => parts.flatMap((part, n) => (n ? [", ", part] : [part]));

// --- Marks ---------------------------------------------------------------------
// What is at a pin, drawn: a line in the wire's colours with its
// designator and colour code; two short bars face to face, a mate; a
// thick line in the fluidic colour, a pipe; a dashed line in the warning
// colour, a net that says the pin goes somewhere where nothing is built;
// a cross, NotConnected(). Where nothing was stated nothing is drawn.
const VIA_SAYS = {wire: "conductor", pipe: "pipe", mate: "mate", open: "net, nothing built", nc: "NotConnected()"};
function viaMark(via) {
  const mark = svg("svg", {viewBox: "0 0 28 12", class: "via-mark", "aria-label": VIA_SAYS[via.kind]});
  mark.dataset.via = via.kind;
  const line = (stroke, more = {}) => svg("path", {d: "M1 6 H27", stroke, "stroke-width": 2, fill: "none", ...more});
  if (via.kind === "wire") {
    const inks = via.inks?.length ? via.inks : ["var(--wire-unknown)"];
    mark.appendChild(line(inks[0]));
    if (inks[1]) mark.appendChild(line(inks[1], {"stroke-dasharray": "4 4"}));
  } else if (via.kind === "pipe")
    mark.appendChild(svg("path", {d: "M1 6 H27", stroke: "var(--fluidic)", "stroke-width": 4, fill: "none"}));
  else if (via.kind === "open") mark.appendChild(line("var(--warn)", {"stroke-dasharray": "3 3"}));
  else if (via.kind === "mate")
    mark.appendChild(
      svg("path", {
        d: "M1 6 H11 M11 1.5 V10.5 M17 1.5 V10.5 M17 6 H27",
        stroke: "var(--ink)",
        "stroke-width": 1.6,
        fill: "none",
      }),
    );
  else
    mark.appendChild(
      svg("path", {
        d: "M9.5 1.5 L18.5 10.5 M18.5 1.5 L9.5 10.5",
        stroke: "var(--ink)",
        "stroke-width": 1.6,
        fill: "none",
      }),
    );
  return mark;
}
// What builds a connection, as a mark: a conductor in its colours, a
// pipe, or a mate.
function viaOf(idx, id) {
  const one = idx.conductors.get(id) || idx.connections.get(id);
  if (one?.by === "mate") return {kind: "mate", connection: id};
  if (one?.by === "pipe") return {kind: "pipe", connection: id};
  const colour = PF.wireColour(one?.attributes?.colour);
  return {
    kind: "wire",
    connection: id,
    inks: colour.inks || [],
    code: colour.colours.length ? colour.label.replace(/\//g, "") : "",
  };
}
// The via cell: the mark, and beside it the connection's designator as a
// link and its colour code, where the sidebar has room for them.
function viaCell(ctx, idx, via, named = false) {
  if (!via) return null;
  const parts = [viaMark(via)];
  if (via.connection && via.kind !== "mate") {
    const net = idx.connections.get(via.connection)?.net || null;
    const name = el("span", undefined, `via-name${named ? " always" : ""}`);
    const pick = button(
      PF.connectionName(idx, via.connection),
      event => {
        event.stopPropagation();
        ctx.select("connections", via.connection, net);
      },
      "link connection-link",
    );
    pick.dataset.connection = via.connection;
    pick.title = via.connection;
    name.appendChild(pick);
    if (via.code) name.append(" ", el("span", via.code, "via-code"));
    parts.push(name);
  }
  return parts;
}
// A signal, as a chip: its name, then the field of it this is. Pressed,
// it follows the whole signal and selects the part that states it.
function chip(ctx, signal, field = "") {
  const item = button(
    signal.name,
    event => {
      event.stopPropagation();
      ctx.followSignal(signal.id);
    },
    "sig",
  );
  if (field) item.appendChild(el("i", field));
  item.dataset.signal = signal.id;
  item.classList.toggle("on", ctx.highlight.kind === "signals" && ctx.highlight.followed === signal.id);
  return item;
}
// Which rows' other signals are open, and which groups are closed: the
// reader's, kept per selection while the page is open.
const opened = new Set(),
  closed = new Set();
let refill = () => {};
// The signal cell of a pin or a connection: the signal it carries, and
// where its node has others, their count, which opens into their chips
// on a line of their own under the row. `columns` is how many columns the
// table has, which that line spans.
function signalCell(ctx, idx, {carried, net, key}) {
  const on = net ? PF.signalsOnNode(idx, net) : [];
  const others = on.filter(one => one.signal.id !== carried?.signal.id);
  const cell = el("span", undefined, "sigs"),
    after = [];
  if (carried) cell.appendChild(chip(ctx, carried.signal, carried.field));
  if (others.length) {
    const open = opened.has(key);
    const more = button(
      open ? "−" : `+${others.length}`,
      event => {
        event.stopPropagation();
        if (opened.has(key)) opened.delete(key);
        else opened.add(key);
        refill();
      },
      "more",
    );
    more.setAttribute("aria-expanded", String(open));
    cell.appendChild(more);
    if (open) {
      const line = el("tr", undefined, "also"),
        all = el("td");
      line.dataset.also = key;
      all.append(
        ...[...(carried ? [{signal: carried.signal, field: carried.field}] : []), ...others].map(one =>
          chip(ctx, one.signal, one.field),
        ),
      );
      line.appendChild(all);
      after.push(line);
    }
  }
  return {cell: cell.childNodes.length ? cell : null, after};
}
// A number of things, by the word for one.
const count = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

// The route a conductor takes on its harness's formboard, as the build
// derived it, with its sections in order from end a.
function routeOf(idx, id) {
  for (const harness of idx.harnesses.values())
    for (const route of harness.routes || []) if ((route.conductors || []).includes(id)) return {harness, route};
  return null;
}
// A part's ports in its type's order.
function portsOf(idx, record) {
  const order = idx.design.types?.[record.type]?.port_order || [];
  return [...(idx.instancePorts.get(record.path) || [])].sort((a, b) => {
    const x = order.indexOf(a.name),
      y = order.indexOf(b.name);
    return (x < 0 ? Infinity : x) - (y < 0 ? Infinity : y) || a.name.localeCompare(b.name, undefined, {numeric: true});
  });
}
// The faces of a part: one per physical view where its type states more
// than one with the ports each shows (a mating face first, as it is made;
// a port no view shows is on each),
// else one per domain where its ports are in two. Each face is one picture
// and one table. Null for a part with one face.
function facesOf(idx, record) {
  if (record?.kind !== "component") return null;
  const ports = portsOf(idx, record);
  const views = PF.views(idx, record.path).filter(view => !view.missing && (view.regions || []).length);
  if (views.length > 1) {
    const faces = views.map(view => {
      const shows = new Set(view.regions.map(region => region.port));
      return {
        id: view.id,
        label: view.label || view.id,
        mating: view.kind === "mating-face",
        view,
        ports: ports.filter(port => shows.has(port.name)),
      };
    });
    // A port no view draws, a connector's shell, is on every face's table.
    const unshown = ports.filter(port => !faces.some(face => face.ports.includes(port)));
    for (const face of faces) face.ports.push(...unshown);
    return [...faces.filter(face => face.mating), ...faces.filter(face => !face.mating)];
  }
  const domains = PF.DOMAINS.filter(domain => ports.some(port => port.domain === domain));
  if (domains.length < 2) return null;
  // A view whose regions reach ports draws the face of their domain and
  // no other: a transmitter's connector is its electrical face, and its
  // fluidic face stays empty until a view of its process side exists. A
  // view with no regions is of the whole part, on each face.
  const drawn = PF.views(idx, record.path).filter(one => !one.missing);
  const reaches = (view, domain) =>
    !(view.regions || []).length ||
    view.regions.some(region => ports.some(port => port.name === region.port && port.domain === domain));
  return domains.map(domain => ({
    id: domain,
    label: domainLabel(domain),
    domain,
    view: drawn.find(view => reaches(view, domain)) || null,
    ports: ports.filter(port => port.domain === domain),
  }));
}
// The face of a part shown now: the reader's choice, else the first.
function faceOf(idx, record) {
  const faces = facesOf(idx, record);
  if (!faces) return null;
  return faces.find(face => face.id === faceChoice.get(record.path)) || faces[0];
}

// --- Zone 1: Identity --------------------------------------------------------
// Four lines, each at its own place for every selection and never
// labelled, since the place says what a line is: the name, the type, where
// it is, and its purpose in this project. A line with nothing for this
// selection stays, empty, so the next one never moves. A value the sheet
// gives it is in About, not here.
const LINES = ["name", "type", "where", "purpose"];
function identity(lines) {
  $("identity").replaceChildren(
    ...LINES.map(line => {
      // The name line is a row: the name, and at its right end the controls
      // on what it names, which keep their places.
      const node = el(
        "div",
        line === "name" ? undefined : lines[line] || "",
        line === "name" ? "identity-name" : "identity-line",
      );
      if (line === "name")
        node.append(el("span", lines.name || "", "identity-title"), el("span", undefined, "identity-actions"));
      node.dataset.line = line;
      if (lines[line]) node.title = lines[line];
      return node;
    }),
  );
}
// Where a thing is: the modules above it, as a path is read.
const where = path => (path || "").split("/").filter(Boolean).join(" / ");
// What a thing is: its kind, then the product or the sheet it is, as a
// reader orders or opens it. A part is its maker and part number (else
// its model or series); a module the sheet that makes it.
function typeLine(record, kind = PF.identity(record).type) {
  if (record.kind === "module") return facts(kind, record.type);
  const part = record.aspects?.part || {};
  const product = [part.mpn, part.model, part.designation, part.series].find(
    value => typeof value === "string" && value,
  );
  return facts(kind, [part.manufacturer, product].filter(Boolean).join(" "));
}
// Where a control on what the sidebar names goes: the name line's right
// end. The first one put there is the rightmost.
const actions = () => $("identity").querySelector('[data-line="name"] .identity-actions');
// A module drawn on this Schematic opens or closes in place from its
// name line too, as its box's toggle does.
function frameToggle(ctx, record) {
  if (
    ctx.view !== "schematic" ||
    PF.fromLibrary(record) ||
    record.path === ctx.scope ||
    !PF.within(record.path, ctx.scope)
  )
    return;
  const open = ctx.drawnOpen(record.path);
  const control = PFUI.icon(
    open ? "collapse" : "expand",
    `${open ? "Close" : "Open"} ${localName(record.path)} in place on this sheet`,
    () => ctx.toggleFrame(record.path),
    "identity-frame",
  );
  control.dataset.frameToggle = record.path;
  control.dataset.frameOpen = String(open);
  // Leftmost, as it is there only on a Schematic: the others stay put.
  actions().prepend(control);
}
const facts = (...values) => values.filter(Boolean).join(" · ");
// A value as the sheet gave it: a colour by its code, a quantity with its
// unit. A structure is not a value, and is read in its own tab.
function valueText(key, value) {
  if (key === "colour" && typeof value === "string") {
    const colour = PF.wireColour(value);
    return colour.colours.length ? colour.label : value;
  }
  return quantity(value) || (["string", "number", "boolean"].includes(typeof value) ? String(value) : null);
}
// An instance's own attribute values, key beside value. Its purpose has
// its own line in the identity.
const attributeRows = record =>
  Object.entries(record?.attributes || {})
    .filter(([key]) => key !== "purpose")
    .map(([key, value]) => [key, valueText(key, value)])
    .filter(([, text]) => text !== null);

// --- Zone 3: The view ----------------------------------------------------------
// Layout and 3D, always there, at the height the reader gave the zone, so
// nothing above it moves between selections. Layout draws the face of a
// part shown now; where the part has more than one face, a stack of chips
// in the frame's corner chooses among them by their short names, and the
// choice changes the drawing and the Pinout table together. A part placed
// on a board is drawn as it is placed, its footprint alone, and a board as
// it is laid out, each by what draws the board in the main view; each pad
// is the pin it is, as a connector's cavity is. 3D draws the part's own
// model, or the board's scene, by what draws the main 3D view. A view
// with nothing to draw is an empty frame, and its tab is dimmed. The
// reader frames the drawing: the wheel zooms about the pointer, a drag
// pans (turns, in 3D), and Fit shows the whole of it again. A different
// face opens whole; the same face redrawn keeps its framing.
let framing = null;
const VIEWS = [
  ["layout", "Layout"],
  ["3d", "3D"],
];
// The zone's 3D canvas: one, kept from one selection to the next, made
// the first time a model is shown.
let solidView = null;
function solidZone() {
  if (!solidView) {
    const canvas = el("canvas", undefined, "picture-solid");
    canvas.id = "picture-solid";
    canvas.tabIndex = 0;
    solidView = PFScene.viewport(canvas);
  }
  return solidView;
}
// A pad's number is drawn only where it can be read at the framing shown,
// one smaller left out rather than crowded, and none larger than a
// heading, however large its pad: sizes in px on the screen.
const READABLE = 8,
  LARGEST = 13;
function legible() {
  const canvas = $("preview-canvas"),
    at = canvas?.getScreenCTM?.();
  if (!at) return;
  const px = Math.hypot(at.a, at.b);
  for (const label of canvas.querySelectorAll(".pad-number")) {
    const size = Number(label.dataset.size);
    label.setAttribute("font-size", String(Math.min(size, LARGEST / px)));
    label.classList.toggle("unread", size * px < READABLE);
  }
}
function picture(ctx, record, {views = true} = {}) {
  const zone = $("picture"),
    path = record?.path || null,
    idx = ctx.snapshotFor("instances", path);
  // What is laid out on a board: the board itself, or a part placed on it.
  const laid = !path
    ? null
    : idx.boards?.has(path)
      ? {board: idx.boards.get(path), footprint: null}
      : PFBoard.placed(idx, path);
  const faces = record && views && !laid ? facesOf(idx, record) : null,
    face = faces ? faceOf(idx, record) : null;
  const available = path && views ? PF.views(idx, path).filter(view => !view.missing) : [];
  const chosen = face ? face.view : available[0] || null;
  const solid = path ? PFScene.ownScene(idx, path) : null;
  const has = {layout: !!laid || available.length > 0, "3d": !!solid};
  const tabs = $("picture-tabs"),
    frame = $("picture-frame");
  tabs.replaceChildren(
    ...VIEWS.map(([id, label]) => {
      const choice = button(
        label,
        () => {
          viewChoice = id;
          render(ctx);
        },
        "picture-tab",
      );
      choice.setAttribute("role", "tab");
      choice.dataset.view = id;
      choice.setAttribute("aria-selected", String(id === viewChoice));
      choice.classList.toggle("nil", !has[id]);
      return choice;
    }),
  );
  frame.replaceChildren();
  const drawing = viewChoice === "layout" ? laid || chosen : null,
    model = viewChoice === "3d" ? solid : null;
  zone.classList.toggle("empty", !drawing && !model);
  $("picture-fit").disabled = !drawing && !model;
  if (viewChoice === "layout" && faces) {
    const chips = el("div", undefined, "picture-faces");
    chips.id = "picture-faces";
    chips.setAttribute("role", "tablist");
    for (const one of faces) {
      const chip = button(
        one.label,
        () => {
          faceChoice.set(path, one.id);
          render(ctx);
        },
        "picture-face",
      );
      chip.setAttribute("role", "tab");
      chip.dataset.face = one.id;
      chip.setAttribute("aria-selected", String(one.id === face.id));
      chip.classList.toggle("nil", !one.view);
      chips.appendChild(chip);
    }
    frame.appendChild(chips);
  }
  if (!model) solidView?.hide();
  if (model) {
    framing.clear();
    const solids = solidZone();
    solids.canvas.setAttribute("aria-label", `3D of ${path}`);
    frame.appendChild(solids.canvas);
    if (solids.show(model.scene, {items: model.items, key: path})) solids.draw();
    else solids.canvas.remove();
    return;
  }
  if (!drawing) {
    framing.clear();
    return;
  }
  const canvas = svg("svg", {
    id: "preview-canvas",
    role: "img",
    preserveAspectRatio: "xMidYMid meet",
    "aria-label": `${laid ? (laid.footprint ? "Footprint" : "Layout") : drawing.label} of ${path}`,
  });
  if (laid) {
    canvas.dataset.face = laid.footprint ? "footprint" : "board";
    const box = laid.footprint
      ? PFBoard.drawPart(canvas, laid.board, laid.footprint, {
          pad: (element, one) => padControl(ctx, idx, element, one),
        })
      : PFBoard.drawBoard(canvas, laid.board, {pad: (element, one) => padControl(ctx, idx, element, one)});
    frame.appendChild(canvas);
    frame.style.setProperty("--faces", "0px");
    framing.show(`${path}|${canvas.dataset.face}`, box);
    return;
  }
  canvas.dataset.face = face?.id || drawing.id;
  drawPhysical(ctx, canvas, drawing, path, {domain: face?.domain || null, onPort: port => ctx.followNet(port.net)});
  frame.appendChild(canvas);
  // The drawing keeps a margin to the frame, and clear of the chips: its
  // box starts right of them, so a chip never covers a contact.
  const chips = $("picture-faces");
  frame.style.setProperty("--faces", chips ? `${chips.offsetLeft + chips.offsetWidth}px` : "0px");
  framing.show(`${path}|${drawing.id}|${face?.domain || ""}`, [0, 0, drawing.width, drawing.height]);
}
// A pad drawn in the zone is the pin it is, as a connector's cavity is:
// it carries its port, is marked while that port is on what is followed,
// and pressed it follows its node. A pad that is no port, a mechanical
// one, is copper and nothing more.
function padControl(ctx, idx, element, one) {
  const port = one.pad.port ? idx.ports.get(one.pad.port) : null;
  if (!port) return;
  const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
  element.dataset.portId = port.id;
  element.classList.toggle("highlight", traced === idx && ctx.highlight.ports.has(port.id));
  if (port.net) {
    activate(element, event => {
      event?.stopPropagation();
      ctx.followNet(port.net);
    });
    element.setAttribute("aria-label", `${capital(PF.words(port.domain).port)} ${port.name}`);
  }
}
// The zone is framed, fitted and sized once, when the page starts.
function start() {
  framing = PFUI.framed($("picture-frame"), () => legible());
  $("picture-fit").addEventListener("click", () => (viewChoice === "3d" ? solidView?.fit() : framing.fit()));
  // The view's height: its upper edge is dragged, and the height is kept
  // for every selection after. The tabs keep room over it.
  PFUI.sizeBy($("picture-edge"), {
    key: "pf-picture-height",
    property: "--picture-height",
    axis: "y",
    sign: -1,
    size: () => $("picture").getBoundingClientRect().height,
    limits: () => [140, $("inspector").clientHeight - $("identity").offsetHeight - 160],
  });
}
// A physical view: its art, its landmarks, and a region per port. A
// port is marked while its node is highlighted. Where the view is
// drawn to be read (the sidebar's picture, a face on a cabinet's plate) a
// port is also a control, and `onPort` says what clicking it does.
function drawPhysical(
  ctx,
  canvas,
  chosen,
  path,
  {idx = ctx.snapshotFor("instances", path), filterDomains = false, domain = null, onPort = null} = {},
) {
  PFUI.paintView(chosen, canvas, region => {
    const port = idx.ports.get(`${path}:${region.port}`);
    if (filterDomains && port && !ctx.domains.has(port.domain)) return null;
    if (domain && port && port.domain !== domain) return null;
    const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
    const followed = port && traced === idx && ctx.highlight.ports.has(port.id);
    return shape => {
      shape.setAttribute("class", `pin-region ${port?.domain || ""} ${followed ? "highlight" : ""}`);
      if (port) shape.dataset.portId = port.id;
      if (port && onPort && port.net) {
        activate(shape, event => {
          event?.stopPropagation();
          onPort(port);
        });
        shape.setAttribute("aria-label", `${capital(PF.words(port.domain).port)} ${region.port}`);
      }
    };
  });
}

// --- Zone 2: Tabs ------------------------------------------------------------
// The tabs, each `{id, name, label, count, fill}`: all of them always
// drawn, in their order. One with no `fill` has nothing for this selection
// and is dimmed in its place; pressed, it shows its empty panel. The tab
// shown is the one the reader chose last, where it has something here,
// else the first that has.
function tabs(key, list) {
  const bar = $("tab-bar"),
    panel = $("tab-panel");
  const shown =
    list.find(one => one.id === wanted.tab && (one.fill || wanted.on === key)) || list.find(one => one.fill) || list[0];
  bar.replaceChildren(
    ...list.map(one => {
      const tab = button(
        one.label || one.name,
        () => {
          wanted = {tab: one.id, on: key};
          tabs(key, list);
        },
        "tab",
      );
      if (one.count) tab.appendChild(el("span", String(one.count), "tab-count"));
      tab.setAttribute("role", "tab");
      tab.dataset.tab = one.name;
      tab.setAttribute("aria-selected", String(one === shown));
      tab.classList.toggle("nil", !one.fill);
      return tab;
    }),
  );
  panel.replaceChildren();
  shown.fill?.(panel);
  // Opening a row's signals or closing a group fills the same tab again,
  // where the reader was in it.
  refill = () => {
    const top = panel.scrollTop;
    tabs(key, list);
    panel.scrollTop = top;
  };
}
// A part's and a module's four tabs. Channels is the channels the part
// states, or those of everything in the module, counted.
const NO_CHANNELS = {id: "Channels", name: "Channels"};
const partTabs = (key, first, about, findings, io = false, channels = NO_CHANNELS) =>
  tabs(key, [{id: FIRST, name: "Pinout", label: io ? "IO" : "Pinout", fill: first}, channels, about, findings]);
// Any other selection: the table of what it is made of, under a name for
// what it lists, then About and Findings.
const otherTabs = (key, name, first, about, findings) => tabs(key, [{id: FIRST, name, fill: first}, about, findings]);

// A section or a mounting is no subject a finding names: its Findings
// tab is in its place, dimmed.
const NO_FINDINGS = {id: "Findings", name: "Findings"};
// Findings that cover this thing, as recorded, each naming what it is
// about as a link: a net by its name. The tab counts them.
function findingsTab(ctx, path) {
  const list = ctx.current.instances.has(path)
    ? PF.findings(ctx.current, path)
    : ctx.current.findings.filter(finding => (finding.subjects || []).includes(path));
  return {
    id: "Findings",
    name: "Findings",
    count: list.length,
    fill: list.length
      ? panel => {
          const items = el("ul", undefined, "record-list finding-list");
          for (const finding of list) items.appendChild(PFValidation.card(ctx, finding, ctx.current));
          panel.appendChild(items);
        }
      : null,
  };
}

// What is true of every instance of a part: its type's documentation,
// its part record as values, and its datasheet.
function partOf(idx, record) {
  const type = idx.design.types?.[record.type] || {},
    part = record.aspects?.part || {};
  const datasheet =
    typeof type.datasheet === "string" ? type.datasheet : typeof part.datasheet === "string" ? part.datasheet : null;
  const rows = [];
  if (part.manufacturer) rows.push(["manufacturer", part.manufacturer]);
  if (part.mpn) rows.push(["part number", part.mpn]);
  for (const [key, value] of Object.entries(part)) {
    if (["manufacturer", "mpn", "datasheet", "doc", "kind", "type", "spec"].includes(key)) continue;
    const text = quantity(value) || (typeof value === "string" || typeof value === "number" ? String(value) : null);
    if (text !== null) rows.push([key, text]);
  }
  // A cable's construction, as its datasheet states it.
  const spec = part.spec || {};
  const some = value => value && typeof value === "object" && Object.keys(value).length > 0;
  // Its conductors by count, and their gauge when they share one; each
  // conductor's own colour is on its connection.
  if (some(spec.conductors)) {
    const all = Object.values(spec.conductors);
    rows.push(["conductors", String(all.length)]);
    const gauges = [...new Set(all.map(one => quantity(one?.gauge)).filter(Boolean))];
    if (gauges.length === 1) rows.push(["gauge", gauges[0]]);
  }
  if (some(spec.pairs))
    rows.push([
      "pairs",
      Object.entries(spec.pairs)
        .map(([pair, cores]) => `${pair}: ${[cores].flat().join("/")}`)
        .join(", "),
    ]);
  const screens = spec.screens || spec.shields;
  if (some(screens))
    rows.push([
      "screens",
      Object.entries(screens)
        .map(
          ([id, one]) =>
            `${id}: ${[one?.layers || []].flat().join(" + ")}${one?.cores ? `, ${PF.words("electrical").built}s ${one.cores.join(", ")}` : ""}${one?.drain ? `, drain ${one.drain}` : ""}`,
        )
        .join("; "),
    ]);
  for (const [key, value] of Object.entries(spec)) {
    const text =
      quantity(value) ||
      (typeof value === "string" || typeof value === "number" || typeof value === "boolean"
        ? String(value)
        : Array.isArray(value)
          ? value.join(", ")
          : null);
    if (text !== null && text !== "") rows.push([key, text]);
  }
  return {doc: PF.doc(idx, record), rows, datasheet};
}
// What the sheet writes on this instance: its purpose and its own doc.
function projectOf(record) {
  const presentation = record?.aspects?.presentation || {};
  return {text: [PF.identity(record).purpose, presentation.doc || record?.doc || ""].filter(Boolean).join("\n\n")};
}

// The About tab: three blocks, always, in this order and each under its
// key. In this project, what the sheet states of this one instance and
// what the build counts in it; Attributes, the values the sheet gives it;
// and the part (the sheet, for a module), what is true of every instance
// of it, its datasheet last. A block with nothing keeps its place, empty.
function aboutTab({project = {}, attributes = [], part = {}, partTitle = "The part"}) {
  const filled =
    project.text || project.rows?.length || attributes.length || part.doc || part.rows?.length || part.datasheet;
  return {
    id: "About",
    name: "About",
    fill: filled
      ? panel => {
          const block = (title, fill) => {
            const section = el("section", undefined, "doc-block");
            section.appendChild(el("h3", title));
            fill(section);
            if (section.children.length === 1) section.appendChild(el("span", undefined, "doc-none"));
            panel.appendChild(section);
          };
          const prose = (section, text) => {
            for (const paragraph of PF.paragraphs(text || "")) section.appendChild(el("p", paragraph, "doc-text"));
          };
          block("In this project", section => {
            prose(section, project.text);
            if (project.rows?.length) section.appendChild(valueList(project.rows));
          });
          block("Attributes", section => {
            if (attributes.length) section.appendChild(valueList(attributes));
          });
          block(partTitle, section => {
            prose(section, part.doc);
            if (part.rows?.length) section.appendChild(valueList(part.rows));
            if (part.datasheet) {
              try {
                const url = new URL(part.datasheet);
                if (["http:", "https:"].includes(url.protocol)) {
                  const anchor = el("a", "Datasheet", "datasheet-link");
                  anchor.href = url.href;
                  anchor.target = "_blank";
                  anchor.rel = "noopener noreferrer";
                  section.appendChild(anchor);
                }
              } catch {
                /* Not a link. */
              }
            }
          });
        }
      : null,
  };
}
// Values, key beside value. A key is the design's own word and stays as
// written; a value too long for the sidebar wraps.
function valueList(rows) {
  const list = el("dl", undefined, "facts");
  for (const [key, value] of rows) {
    const term = el("dt", key),
      text = el("dd", value);
    text.title = value;
    list.append(term, text);
  }
  return list;
}

// --- The tables ------------------------------------------------------------------
const portsOnNet = (idx, net) => idx.design.ports.filter(port => port.net === net).map(port => port.id);
// What a pin does, as its type states it. It is the type's and stays
// with the part: no other table carries it.
const portDoc = (idx, port) =>
  idx.design.types?.[idx.instances.get(port.instance)?.type]?.ports?.[port.name]?.doc || "";
// Whether the sheet passed a port NotConnected(): free on purpose.
const notConnected = (idx, port) =>
  (idx.instances.get(port.instance)?.aspects?.["pf.not_connected"] || []).includes(port.name);
// Which domains have a Signal column: those a signal is carried in.
const SIGNALLED = new Set(["electrical"]);
// The columns of a domain's table, in their order of importance as the
// stylesheet shows them: Pin, Signal, Via, To, Net, Description; a fluidic
// table says Port and Line, and has no Signal.
const portColumns = (domain, first = capital(PF.words(domain).port)) => [
  ["pin", first],
  ...(SIGNALLED.has(domain) ? [["signal", "Signal"]] : []),
  ["via", "Via"],
  ["to", "To"],
  ["net", capital(PF.words(domain).net)],
  ["note", "Description"],
];
const CONNECTION_COLUMNS = [
  ["via", "Connection"],
  ["signal", "Signal"],
  ["from", "From"],
  ["to", "To"],
];

// What is at a pin, one entry per thing: each connection that lands on
// it, with the end it runs to; else its mate and the port it meets; else
// NotConnected(); else, where its net has other ports, the net with
// nothing built, and those ports; else nothing.
function atPin(ctx, idx, port, from) {
  const at = idx.atPort.get(port.id) || [];
  if (at.length)
    return at.map(({id, other}) => ({
      via: viaOf(idx, id),
      connection: id,
      to: endCell(ctx, idx, idx.conductors.get(id), other, port.net, from),
    }));
  const mate = idx.matedTo.get(port.id);
  if (mate) return [{via: {kind: "mate"}, to: portLink(ctx, idx, mate, port.net, from)}];
  if (notConnected(idx, port)) return [{via: {kind: "nc"}}];
  const others = port.net ? portsOnNet(idx, port.net).filter(id => id !== port.id) : [];
  if (others.length)
    return [
      {
        via: {kind: "open"},
        unbuilt: true,
        to:
          others.length === 1
            ? portLink(ctx, idx, others[0], port.net, from)
            : netLink(ctx, idx, port.net, `${others.length} ${PF.words(port.domain).port}s`),
      },
    ];
  return [{via: null}];
}
// A pin's name in its row: bold, and after it, quieter, which side of a
// contact it is or which field of its group. The back of a contact hangs
// under its face, tied to it, and does not repeat the contact's name.
function pinName(name, side, sub) {
  const cell = el("span", undefined, "pin-name");
  if (sub) cell.appendChild(el("span", "└", "tie"));
  else if (name) cell.appendChild(el("b", name));
  if (side) cell.appendChild(el("i", side));
  return cell;
}
// The rows of one pin: one per thing at it, the first naming the pin and
// saying what it carries and what the type says of it, the next ones tied
// under it. A pin with nothing at it, or NotConnected(), is dimmed.
function pinRows(ctx, idx, port, {label, from, key, quiet = false}) {
  const carried = PF.carriedBy(idx, port.id),
    signalled = SIGNALLED.has(port.domain) && !quiet;
  return atPin(ctx, idx, port, from).map((one, n, all) => {
    const {cell, after} =
      signalled && !n ? signalCell(ctx, idx, {carried, net: port.net, key}) : {cell: null, after: []};
    return {
      attrs: {
        portId: port.id,
        ...(one.connection ? {connection: one.connection} : {}),
        ...(one.unbuilt ? {unbuilt: "true"} : {}),
      },
      net: port.net,
      signal: carried?.signal.id,
      domain: port.domain,
      after,
      className: [
        !one.via || one.via.kind === "nc" ? "off" : "",
        n < all.length - 1 ? "joined" : "",
        n ? "sub again" : "",
      ]
        .filter(Boolean)
        .join(" "),
      cells: {
        pin: n ? null : label(),
        signal: cell,
        via: viaCell(ctx, idx, one.via),
        to: one.to,
        net: one.via && one.via.kind !== "nc" && port.net ? netLink(ctx, idx, port.net) : null,
        note: n ? "" : portDoc(idx, port),
      },
    };
  });
}
// A part's contacts: a net of its own that joins two of its ports named
// alike after their side, `face.A` and `back.A`, is contact A.
function contactsOf(idx, record) {
  const contacts = new Map(),
    split = name => (name.includes(".") ? [name.slice(0, name.indexOf(".")), name.slice(name.indexOf(".") + 1)] : null);
  for (const net of idx.design.nets) {
    if (net.owner !== record.path || (net.ports || []).length !== 2) continue;
    const [a, b] = net.ports.map(id => idx.ports.get(id));
    const [x, y] = [a, b].map(port => port && split(port.name));
    if (!x || !y || x[1] !== y[1] || x[0] === y[0]) continue;
    contacts.set(a.id, {name: x[1], side: x[0], partner: b.id});
    contacts.set(b.id, {name: y[1], side: y[0], partner: a.id});
  }
  return contacts;
}
// The name a part marks a port with, per index and part.
const marks = new WeakMap();
function markOf(idx, port) {
  if (!marks.has(idx)) marks.set(idx, new Map());
  const parts = marks.get(idx);
  if (!parts.has(port.instance)) {
    const record = idx.instances.get(port.instance),
      contacts = record ? contactsOf(idx, record) : new Map();
    const marked = markedNames(idx.instancePorts.get(port.instance) || []);
    parts.set(port.instance, one => contacts.get(one.id)?.name ?? marked(one));
  }
  return parts.get(port.instance)(port);
}
// A pin by the name it is marked with: `face.1` is pin 1 where no other
// pin of the part is a 1.
function markedNames(ports) {
  const suffix = name => (name.includes(".") ? name.slice(name.indexOf(".") + 1) : name);
  const seen = new Map();
  for (const port of ports) seen.set(suffix(port.name), (seen.get(suffix(port.name)) || 0) + 1);
  const names = new Set(ports.map(port => port.name));
  return port => {
    const short = suffix(port.name);
    return short !== port.name && seen.get(short) === 1 && !names.has(short) ? short : port.name;
  };
}
// A group's bar: a caret that closes it, its name, its interface, and at
// the right the signal it is or the one its channel shows. A free
// channel's bar is dimmed.
function groupBar(ctx, group, shut, span) {
  const row = el("tr", undefined, `group-bar${group.free ? " off" : ""}`),
    cell = el("th");
  cell.colSpan = span;
  cell.scope = "rowgroup";
  const right = el("span", undefined, "group-right");
  if (group.signal) right.appendChild(chip(ctx, group.signal));
  cell.append(
    el("span", shut ? "▸" : "▾", "caret"),
    el("span", group.title, "group-title"),
    ...(group.iface ? [el("span", group.iface, "group-iface")] : []),
    right,
  );
  row.appendChild(cell);
  row.dataset.group = group.key;
  row.setAttribute("aria-expanded", String(!shut));
  row.addEventListener("click", () => {
    if (closed.has(group.state)) closed.delete(group.state);
    else closed.add(group.state);
    refill();
  });
  return row;
}
// One table per domain, each under its band, electrical over fluidic. A
// domain the selection has nothing in keeps its band, dimmed, and no
// table. In a table the groups come first, each under its bar, then the
// pins in none.
function domainTables(ctx, panel, {groups, loose, first}) {
  for (const domain of PF.DOMAINS) {
    const columns = portColumns(domain, first);
    const sections = [
      ...groups
        .map(group => {
          const rows = group.rows.filter(row => row.domain === domain);
          const shut = closed.has(group.state);
          return rows.length
            ? {bar: {key: group.key, row: groupBar(ctx, group, shut, columns.length)}, closed: shut, rows}
            : null;
        })
        .filter(Boolean),
      {rows: loose.filter(row => row.domain === domain)},
    ].filter(section => section.bar || section.rows.length);
    const band = el("div", undefined, `domain-band ${domain}${sections.length ? "" : " off"}`);
    band.dataset.domain = domain;
    band.append(el("i"), el("span", domainLabel(domain)));
    panel.appendChild(band);
    if (sections.length) {
      const node = grid(ctx, columns, sections, `connections ports ${domain}`);
      node.dataset.domain = domain;
      panel.appendChild(node);
    }
  }
}
// A part's pinout: the groups its type states, a circuit or a channel,
// each its interface's fields on their pins, and then every pin in none,
// a contact's face and back together. A pin that is a field of several
// groups is a row in each.
function partPinout(ctx, idx, record) {
  const path = record.path,
    ports = portsOf(idx, record);
  if (!ports.length) return null;
  const from = record.parent || path,
    contacts = contactsOf(idx, record),
    marked = markedNames(ports);
  const byName = new Map(ports.map(port => [port.name, port]));
  const nameOf = port => contacts.get(port.id)?.name ?? marked(port);
  return panel => {
    const grouped = new Set();
    const groups = Object.entries(idx.design.types?.[record.type]?.circuits || {})
      .map(([parameter, circuit]) => {
        const id = `${path}#${parameter}`,
          channel = circuit.role === "channel" ? idx.channels.get(id) : null;
        const signal =
          circuit.role === "signal" ? idx.signals.get(id) : channel?.signal ? idx.signals.get(channel.signal) : null;
        const members = (circuit.fields || [])
          .map(([field, marking]) => [field, byName.get(marking)])
          .filter(([, port]) => port);
        for (const [, port] of members) grouped.add(port.id);
        return {
          key: parameter,
          state: `${path}|${parameter}`,
          title: parameter,
          iface: circuit.interface,
          signal,
          free: !!channel && !signal,
          rows: members.flatMap(([field, port]) =>
            pinRows(ctx, idx, port, {
              label: () => pinName(nameOf(port), field),
              from,
              key: `${path}|${parameter}|${port.id}`,
            }),
          ),
        };
      })
      .filter(group => group.rows.length);
    const loose = [],
      done = new Set();
    for (const port of ports) {
      if (grouped.has(port.id) || done.has(port.id)) continue;
      const contact = contacts.get(port.id),
        partner = contact && idx.ports.get(contact.partner);
      done.add(port.id);
      const rows = pinRows(ctx, idx, port, {
        label: () => pinName(nameOf(port), contact?.side),
        from,
        key: `${path}||${port.id}`,
      });
      loose.push(...rows);
      if (partner && !grouped.has(partner.id) && !done.has(partner.id)) {
        done.add(partner.id);
        rows.at(-1).className += " joined";
        // The back of a contact carries what its face does: its chip is
        // on the face's row, once.
        const same = PF.carriedBy(idx, partner.id)?.signal.id === PF.carriedBy(idx, port.id)?.signal.id;
        loose.push(
          ...pinRows(ctx, idx, partner, {
            label: () => pinName("", contacts.get(partner.id).side, true),
            from,
            key: `${path}||${partner.id}`,
            quiet: same,
          }).map(row => ({...row, className: `${row.className} sub`})),
        );
      }
    }
    domainTables(ctx, panel, {groups, loose});
  };
}
// A module's io, as a part's pinout: each io that is an interface a
// group, its fields under it, then the io that is one net. A field's row
// says what is built where it crosses the module's edge, and what that
// carries.
function moduleIo(ctx, idx, record) {
  const path = record.path;
  const declared = Object.entries(record.aspects?.["pf.io"] || {}).sort(([, a], [, b]) => (a.at ?? 0) - (b.at ?? 0));
  const fieldsOf = (name, io) =>
    io.fields ||
    Object.keys(record.io || {}).filter(
      field => field === name || field.startsWith(`${name}.`) || field.startsWith(`${name}[`),
    );
  if (!declared.some(([name, io]) => fieldsOf(name, io).length)) return null;
  const inside = port => PF.within(idx.ports.get(port)?.instance || "", path);
  // What is built at a field is a conductor on its net, or one that leaves
  // its own module at an io field on that net: a lead on a net of the
  // harness's own reaches the field through that io, not through the net.
  const leaves = net =>
    [...idx.conductors.values()]
      .filter(one =>
        ["a", "b"].some(end => one[end]?.at?.io && idx.instances.get(one.owner)?.io?.[one[end].at.io] === net),
      )
      .map(one => one.id);
  // What is at a field: each connection that crosses there and what it
  // runs to outside; else the mate an inside port meets an outside one
  // at; else the net, with nothing built, and its ports outside.
  function atField(field, net) {
    const seen = new Set(),
      found = [];
    const add = (id, to) => {
      seen.add(id);
      found.push({via: viaOf(idx, id), connection: id, to});
    };
    for (const id of new Set([...(idx.netConnections.get(net) || []), ...leaves(net)])) {
      const one = idx.conductors.get(id);
      for (const [end, other] of [
        ["a", "b"],
        ["b", "a"],
      ]) {
        if (seen.has(id)) continue;
        // A conductor of this module that leaves it at this field: it runs
        // to what its end there lands on, outside.
        if (one.owner === path && one[end].at?.io === field) {
          add(
            id,
            joined(
              (one[end].lands || []).filter(port => !inside(port)).map(port => portLink(ctx, idx, port, net, path)),
            ),
          );
          continue;
        }
        // One that lands here and runs on outside, or comes from outside
        // this module and ends free there, cut back.
        if (!one[end].lands?.some(inside)) continue;
        const outside = (one[other].lands || []).filter(port => !inside(port));
        if (outside.length) add(id, joined(outside.map(port => portLink(ctx, idx, port, net, path))));
        else if (!PF.within(one.owner, path) && one[other].at === "free")
          add(id, endCell(ctx, idx, one, other, net, path));
      }
    }
    if (found.length) return found;
    const own = portsOnNet(idx, net).filter(inside);
    const mated = own.find(port => idx.matedTo.has(port) && !inside(idx.matedTo.get(port)));
    if (mated) return [{via: {kind: "mate"}, to: portLink(ctx, idx, idx.matedTo.get(mated), net, path)}];
    const others = portsOnNet(idx, net).filter(port => !inside(port));
    if (others.length)
      return [
        {
          via: {kind: "open"},
          unbuilt: true,
          to:
            others.length === 1
              ? portLink(ctx, idx, others[0], net, path)
              : netLink(ctx, idx, net, `${others.length} ${PF.words(idx.nets.get(net)?.domain).port}s`),
        },
      ];
    return [{via: null}];
  }
  // What a field carries: the connection built there, else the port
  // inside that is on it.
  const carriedAt = (net, connection) =>
    (connection && PF.carriedBy(idx, connection)) ||
    portsOnNet(idx, net)
      .filter(inside)
      .map(port => PF.carriedBy(idx, port))
      .find(Boolean) ||
    null;
  const rowsOf = (field, name, key) => {
    const net = record.io[field],
      domain = idx.nets.get(net)?.domain || "electrical";
    return atField(field, net).map((one, n, all) => {
      const carried = carriedAt(net, one.connection);
      const {cell, after} = SIGNALLED.has(domain)
        ? signalCell(ctx, idx, {carried, net, key: `${key}|${n}`})
        : {cell: null, after: []};
      return {
        attrs: {
          io: field,
          ...(one.connection ? {connection: one.connection} : {}),
          ...(one.unbuilt ? {unbuilt: "true"} : {}),
        },
        net,
        signal: carried?.signal.id,
        domain,
        after,
        className: [!one.via ? "off" : "", n < all.length - 1 ? "joined" : "", n ? "sub again" : ""]
          .filter(Boolean)
          .join(" "),
        cells: {
          pin: n ? null : pinName(name),
          signal: cell,
          via: viaCell(ctx, idx, one.via),
          to: one.to,
          net: one.via ? netLink(ctx, idx, net) : null,
          note: "",
        },
      };
    });
  };
  return panel => {
    const groups = [],
      loose = [];
    for (const [name, io] of declared) {
      const fields = fieldsOf(name, io);
      // An io that is one net is a pin in no group; one whose fields are
      // named under it is an interface, a group.
      if (fields.every(field => field === name)) {
        for (const field of fields) loose.push(...rowsOf(field, field, `${path}||${field}`));
        continue;
      }
      const channel = idx.channels.get(`${path}#${name}`),
        signal = channel?.signal ? idx.signals.get(channel.signal) : null;
      groups.push({
        key: name,
        state: `${path}|${name}`,
        title: name,
        iface: io.type,
        signal,
        free: !!channel && !signal,
        rows: fields.flatMap(field =>
          rowsOf(
            field,
            field.startsWith(`${name}.`) ? field.slice(name.length + 1) : field.slice(name.length) || field,
            `${path}|${name}|${field}`,
          ),
        ),
      });
    }
    domainTables(ctx, panel, {groups, loose, first: "Io"});
  };
}
// The Channels tab: Channel · Signal · Pins · Interface, one channel a
// line, a module's named from it down. A channel's name selects its part
// or module; a channel that shows no signal is dimmed.
function channelsTab(ctx, idx, record) {
  const path = record.path,
    list = PF.channelsIn(idx, path);
  if (!list.length) return NO_CHANNELS;
  const own = record.kind === "component" ? markedNames(portsOf(idx, record)) : null;
  // What an io of the module carries: the first port inside on its net
  // that carries anything.
  const ioCarries = net =>
    idx.design.ports
      .filter(port => port.net === net && PF.within(port.instance, path))
      .map(port => PF.carriedBy(idx, port.id))
      .find(Boolean)?.signal.id || null;
  // A channel's pins as the selection is reached at them: a part's own
  // pins; or the module's io on each field's node, those that carry the
  // signal the channel shows where several share the node, a rail.
  const pinsOf = channel => {
    const names = channel.fields.flatMap(field => {
      if (own && field.port) return [own(idx.ports.get(field.port) || {name: field.port})];
      const on = Object.entries(record.io || {}).filter(([, net]) => idx.netNode.get(net)?.id === field.node);
      return (on.length > 1 ? on.filter(([, net]) => channel.signal && ioCarries(net) === channel.signal) : on).map(
        ([name]) => name,
      );
    });
    const stem = name => (name.includes(".") ? name.slice(0, name.lastIndexOf(".") + 1) : "");
    return names
      .map((name, n) => (n && stem(name) && stem(name) === stem(names[0]) ? name.slice(stem(name).length) : name))
      .join(" · ");
  };
  const columns = [
    ["channel", "Channel"],
    ["signal", "Signal"],
    ["pins", "Pins"],
    ["iface", "Interface"],
  ];
  return {
    id: "Channels",
    name: "Channels",
    count: list.length,
    fill: panel => {
      const rows = list.map(channel => {
        const signal = channel.signal ? idx.signals.get(channel.signal) : null;
        const name = channel.instance === path ? channel.name : `${relative(channel.instance, path)} · ${channel.name}`;
        const pick = link(ctx, channel.instance, name);
        return {
          attrs: {channel: channel.id},
          signal: signal?.id,
          className: signal ? "" : "off",
          cells: {
            channel: pick,
            signal: signal ? chip(ctx, signal) : null,
            pins: pinsOf(channel),
            iface: channel.interface,
          },
        };
      });
      panel.appendChild(grid(ctx, columns, [{rows}], "channels"));
    },
  };
}
// The trace: every port on the followed node, or every pin a followed
// signal is carried on, in a table like a part's pinout, its first cell
// naming the part and port, which selects the part.
function traceTable(ctx, ids) {
  const idx = ctx.merged;
  const ports = ids
    .map(id => idx.ports.get(id))
    .filter(Boolean)
    .sort(
      (a, b) =>
        a.instance.localeCompare(b.instance, undefined, {numeric: true}) ||
        a.name.localeCompare(b.name, undefined, {numeric: true}),
    );
  const domain = ports[0]?.domain || "electrical";
  return grid(
    ctx,
    portColumns(domain),
    [
      {
        rows: ports.flatMap(port =>
          pinRows(ctx, idx, port, {label: () => portLink(ctx, idx, port.id), key: `trace|${port.id}`}),
        ),
      },
    ],
    `connections ports trace-table ${domain}`,
  );
}
// Connection · Signal · From · To: one row per connection, what it is
// built as, what it carries, and its ends as recorded.
function connectionRow(ctx, idx, id, {member, className, from} = {}) {
  const one = idx.conductors.get(id),
    net = idx.connections.get(id)?.net || null;
  const carried = PF.carriedBy(idx, id);
  const {cell, after} = signalCell(ctx, idx, {carried, net, key: `connection|${id}`});
  return {
    attrs: {connection: id, ...(member ? {member} : {})},
    net,
    signal: carried?.signal.id,
    className,
    after,
    cells: {
      via: viaCell(ctx, idx, viaOf(idx, id)),
      signal: cell,
      from: endCell(ctx, idx, one, "a", net, from),
      to: endCell(ctx, idx, one, "b", net, from),
    },
  };
}
const connectionTable = (ctx, rows, className = "connections") =>
  grid(ctx, CONNECTION_COLUMNS, [{rows}], `conn ${className}`);
// A cable's conductors in the cable's own order: by designator, a screen
// after the cores it encloses.
const byDesignator = idx => (x, y) =>
  PF.connectionName(idx, x).localeCompare(PF.connectionName(idx, y), undefined, {numeric: true});

// --- One renderer per kind of selection --------------------------------------
// A part: its pinout, the same tables whichever face the view shows.
function component(ctx, record) {
  const idx = ctx.merged,
    path = record.path;
  identity({
    name: localName(path),
    type: typeLine(record),
    where: where(record.parent),
    purpose: PF.identity(record).purpose,
  });
  picture(ctx, record);
  partTabs(
    `instances:${path}`,
    partPinout(ctx, idx, record),
    aboutTab({project: projectOf(record), attributes: attributeRows(record), part: partOf(idx, record)}),
    findingsTab(ctx, path),
    false,
    channelsTab(ctx, idx, record),
  );
}

// What a module holds, counted: its parts, and its conductors and cables.
// A conductor of a cable is counted with its cable.
function contents(idx, path) {
  const inside = idx.design.instances.filter(one => one.path !== path && PF.within(one.path, path));
  const parts = inside.filter(one => one.kind === "component" && !idx.cables.has(one.path)).length;
  const cables = inside.filter(one => idx.cables.has(one.path)).length;
  const loose = [...idx.conductors.values()].filter(
    one => one.by === "conductor" && !one.cable && PF.within(one.owner, path),
  ).length;
  return [
    ["parts", String(parts)],
    ...(cables ? [["cables", String(cables)]] : []),
    ...(loose ? [[`${PF.words("electrical").built}s`, String(loose)]] : []),
  ];
}

// A module's ports are its io fields. A connection is at one where it
// crosses the module's edge there: one end inside, on a port or on this io,
// and the other outside.
function module(ctx, record) {
  const idx = ctx.merged,
    path = record.path;
  // An assembly's kind (Cabinet, Harness, System), the kind its sheet's
  // last call names, is its type: what the workshop builds it as.
  identity({
    name: localName(path),
    type: typeLine(record),
    where: where(record.parent),
    purpose: PF.identity(record).purpose,
  });
  frameToggle(ctx, record);
  picture(ctx, record, {views: false});
  partTabs(
    `instances:${path}`,
    moduleIo(ctx, idx, record),
    aboutTab({
      project: {...projectOf(record), rows: contents(idx, path)},
      attributes: attributeRows(record),
      part: partOf(idx, record),
      partTitle: "The sheet",
    }),
    findingsTab(ctx, path),
    true,
    channelsTab(ctx, idx, record),
  );
}

// A connection: what is built, the net it builds as a link, its ends, how
// each end is finished, and the run it takes through a harness. Its first
// tab is its Ends.
function connection(ctx, id) {
  const idx = ctx.merged,
    record = idx.connections.get(id),
    one = idx.conductors.get(id);
  identity({
    name: PF.connectionName(idx, id),
    type: PF.connectionKind(record, idx),
    where: where(record.cable || record.owner),
    purpose: "",
  });
  picture(ctx, null);
  const found = routeOf(idx, id);
  const fill = panel => {
    const about = el("dl", undefined, "connection-facts");
    const fact = (term, ...value) => {
      about.append(el("dt", term), el("dd"));
      about.lastChild.append(...value);
    };
    fact("Net", netLink(ctx, idx, record.net));
    if (record.cable) fact("Cable", link(ctx, record.cable, relative(record.cable, ctx.scope), record.net));
    for (const end of ["a", "b"]) {
      const finished = record.aspects?.terminations?.[end];
      if (finished)
        fact(
          `End ${end}`,
          [finished.form, ...(finished.parts || []).map(part => [part.spec, part.standard].filter(Boolean).join(" "))]
            .filter(Boolean)
            .join(" · "),
        );
    }
    if (found)
      fact(
        "Runs through",
        ...joined(
          (found.route.segments || []).map(section => {
            const segment = found.harness.segments?.[section] || {};
            const pick = button(
              [section, typeof segment.length === "number" ? `${segment.length} mm` : ""].filter(Boolean).join(" · "),
              event => {
                event.stopPropagation();
                ctx.selectSection(found.harness.assembly, section, record.net);
              },
              "link",
            );
            pick.dataset.section = section;
            return pick;
          }),
        ),
      );
    panel.appendChild(about);
    panel.appendChild(connectionTable(ctx, [connectionRow(ctx, idx, id, {from: record.owner})]));
  };
  otherTabs(
    `connections:${id}`,
    "Ends",
    fill,
    aboutTab({
      attributes: attributeRows({attributes: one?.attributes || record.attributes}),
      part: partOf(idx, record),
    }),
    findingsTab(ctx, id),
  );
}

// A cable: its conductors, in the cable's own order.
function cable(ctx, record) {
  const idx = ctx.merged,
    path = record.path;
  identity({
    name: localName(path),
    type: typeLine(record, "Cable"),
    where: where(record.parent),
    purpose: PF.identity(record).purpose,
  });
  picture(ctx, null);
  const ids = [...(idx.cables.get(path) || [])].sort(byDesignator(idx));
  const conductors = ids.length
    ? panel =>
        panel.appendChild(
          connectionTable(
            ctx,
            ids.map(id => connectionRow(ctx, idx, id, {from: record.parent})),
          ),
        )
    : null;
  otherTabs(
    `instances:${path}`,
    capital(`${PF.words("electrical").built}s`),
    conductors,
    aboutTab({project: projectOf(record), attributes: attributeRows(record), part: partOf(idx, record)}),
    findingsTab(ctx, path),
  );
}

// A net: its name, its class, the connections that build it and the
// ports nothing built reaches. Whether it is open is a finding's to say.
function net(ctx, id) {
  const idx = ctx.merged,
    record = idx.nets.get(id);
  const ids = [...(idx.netConnections.get(id) || [])].sort(byDesignator(idx));
  const ports = portsOnNet(idx, id),
    reached = new Set(ids.flatMap(one => ["a", "b"].flatMap(end => idx.conductors.get(one)?.[end]?.lands || [])));
  identity({
    name: ctx.netLabel(id),
    type: `${humanDomain(record.domain)} net`,
    where: where(record.owner),
    purpose: record.class ? `class ${record.class}` : "",
  });
  picture(ctx, null);
  const connections =
    ids.length || ports.length
      ? panel => {
          const rows = [
            ...ids.map(one => connectionRow(ctx, idx, one, {from: record.owner})),
            ...ports
              .filter(port => !reached.has(port))
              .map(port => {
                const carried = PF.carriedBy(idx, port);
                const {cell, after} = signalCell(ctx, idx, {carried, net: id, key: `net|${port}`});
                return {
                  attrs: {portId: port, unbuilt: "true"},
                  net: id,
                  signal: carried?.signal.id,
                  after,
                  cells: {
                    via: [viaMark({kind: "open"}), el("span", ctx.netLabel(id), "via-name net-name")],
                    signal: cell,
                    from: portLink(ctx, idx, port, id, record.owner),
                    to: "",
                  },
                };
              }),
          ];
          panel.appendChild(connectionTable(ctx, rows));
        }
      : null;
  otherTabs(
    `nets:${id}`,
    "Connections",
    connections,
    aboutTab({
      project: {
        rows: [
          ["ports", String(ports.length)],
          ["connections", String(ids.length)],
        ],
      },
    }),
    findingsTab(ctx, id),
  );
}
const humanDomain = domain => (domain ? domainLabel(domain) : "");

// A section of a harness: what it carries, between its two ends.
function section(ctx) {
  const {scope: harness, id} = ctx.selected,
    idx = ctx.merged;
  const segment = idx.harnesses.get(harness)?.segments?.[id];
  const nodes = idx.harnesses.get(harness)?.nodes || {};
  const end = node => nodes[node]?.label || (nodes[node]?.instance ? relative(nodes[node].instance, harness) : node);
  identity({name: id, type: "Harness section", where: where(harness), purpose: segment?.label});
  picture(ctx, null);
  const members = segment?.members || [];
  otherTabs(
    `section:${harness}:${id}`,
    "Carries",
    members.length ? panel => carriesTable(ctx, panel, members, harness) : null,
    aboutTab({
      project: {
        rows: segment
          ? [
              ["from", end(segment.from)],
              ["to", end(segment.to)],
            ]
          : [],
      },
      attributes: typeof segment?.length === "number" ? [["length", `${segment.length} mm`]] : [],
    }),
    NO_FINDINGS,
  );
}
// What one would see cutting the harness here: the build's ordered
// members, a cable with its conductors under it, then the loose conductors.
function carriesTable(ctx, panel, members, harness) {
  const idx = ctx.merged;
  const cables = members.filter(one => one.kind === "cable"),
    loose = members.filter(one => one.kind !== "cable");
  const conductors = cables.reduce((sum, one) => sum + (one.conductors || []).length, 0) + loose.length;
  panel.appendChild(
    el(
      "div",
      `${cables.length} ${cables.length === 1 ? "cable" : "cables"} · ` +
        count(conductors, PF.words("electrical").built),
      "carries-count",
    ),
  );
  // A conductor is on one node, and its row highlights it; a cable's own
  // row is on several and highlights nothing.
  const rows = [];
  for (const one of cables) {
    rows.push({
      attrs: {member: one.path},
      className: "member-row",
      cells: {via: link(ctx, one.path, relative(one.path, ctx.selected.scope))},
    });
    for (const id of one.conductors || [])
      rows.push(connectionRow(ctx, idx, id, {className: "member-row core", member: id, from: harness}));
  }
  for (const one of loose)
    rows.push(connectionRow(ctx, idx, one.path, {className: "member-row", member: one.path, from: harness}));
  panel.appendChild(connectionTable(ctx, rows, "carries"));
}

// Mounting hardware, a rail or a duct: a part, so it has a part's tabs,
// and its pins and channels are dimmed, as it has none.
function mounting(ctx) {
  const {what, record} = ctx.selected;
  identity({name: what, type: PFPanel.partName(record.part), where: where(ctx.selected.scope), purpose: ""});
  picture(ctx, null);
  const part = record.part || {};
  const rows = Object.entries(part)
    .filter(([key]) => !["datasheet", "doc", "kind"].includes(key))
    .map(([key, value]) => [key === "mpn" ? "part number" : key, quantity(value) || String(value)]);
  partTabs(
    `mounting:${ctx.selected.id}`,
    null,
    aboutTab({
      part: {doc: part.doc || "", rows, datasheet: typeof part.datasheet === "string" ? part.datasheet : null},
    }),
    NO_FINDINGS,
  );
}

function render(ctx) {
  const selected = ctx.selected,
    idx = ctx.merged;
  $("inspector").dataset.selection = ["instances", "connections", "nets"].includes(selected.kind)
    ? kindOf(idx, selected.id, selected.kind) || "none"
    : selected.kind;
  if (selected.kind === "section") return section(ctx);
  if (selected.kind === "mounting") return mounting(ctx);
  if (selected.kind === "connections" && idx.connections.has(selected.id)) return connection(ctx, selected.id);
  if (selected.kind === "nets" && idx.nets.has(selected.id)) return net(ctx, selected.id);
  // Nothing selected is the opened module, shown exactly as selecting it
  // from its parent shows it: a module looks the same from both sides.
  const record = idx.instances.get(selected.kind === "instances" ? selected.id : ctx.scope);
  if (!record) return;
  const kind = kindOf(idx, record.path);
  if (kind === "cable") return cable(ctx, record);
  if (kind === "module") return module(ctx, record);
  return component(ctx, record);
}
// Highlighting changes nothing in the sidebar but which rows are marked
// and which ports on the picture are.
function refreshHighlight(ctx) {
  for (const row of document.querySelectorAll("#tab-panel tr:is([data-net],[data-signal])"))
    row.classList.toggle(
      "highlight",
      lit(ctx, {net: row.dataset.net, connection: row.dataset.connection, signal: row.dataset.signal}),
    );
  for (const one of document.querySelectorAll("#tab-panel .sig[data-signal]"))
    one.classList.toggle("on", ctx.highlight.kind === "signals" && ctx.highlight.followed === one.dataset.signal);
  const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
  for (const region of document.querySelectorAll("#picture :is(.pin-region,.pad)[data-port-id]"))
    region.classList.toggle("highlight", ctx.highlight.ports.has(region.dataset.portId) && !!traced);
}
// Where an instance's model stands on the screen in the view's 3D, as the
// main view's `PFScene.locate` says it for its own: what a test turns.

export {start, render, drawPhysical, refreshHighlight, kindOf, facesOf, traceTable};
