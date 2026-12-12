/* The library explorer: one library as `pf library serve` reads it, and one
 * of its types at a time, in the viewer's regions and with its components.
 *
 * The server writes its files beside this page and rewrites them when the
 * library changes: `library.json`, the catalogue of this one library (each
 * file, the types it defines and the record each describes itself with,
 * the datasheets it keeps and the footprints its types name);
 * `sources.json`, every file's text and names by label, as a build keeps a
 * sheet for the viewer's Source view; `footprint-<hash>.json`, a
 * footprint's layout and 3D scene; `solid-<hash>.json`, the scene of a
 * part's own STEP model; and `library-status.json`, whose
 * `version` says when the others changed. The page asks for the status
 * every second, so a part a session is writing appears as it is written.
 *
 * The catalogue at the left lists the types by where they stand in the
 * tree of types: each type, a generic or a library's part, under the
 * types it is a child of, and a function that makes types under theirs;
 * what is in no tree, a module or a sheet, by its file. The toolbar's views
 * show the type chosen, each by the viewer's own module where it has one:
 * its symbols; its layout, the faces of a cabinet or harness part to scale
 * or a board part's footprint (`PFBoard`); in 3D its footprint's model
 * on its pads or, for a part no footprint carries, its solid (`PFScene`);
 * and its file (`PFSource`), at its lines. A view the type has
 * nothing for is dimmed. The sidebar is the inspector's: identity, then
 * the type's pins, documentation, attributes and settings, part fields and
 * datasheet.
 *
 * Add asks for a part to be added, from what the reader pastes: a link, a
 * part number, notes. Repair asks for the part shown to be read again. Each
 * starts a session at once, a T3 Code thread where the server allows it or
 * a command the reader copies, with the `adding-parts` skill named in its
 * prompt; the server keeps each request with its thread (`/requests`). A
 * request is a comment to an agent, so it is written and listed in the
 * viewer's comment dialogs.
 *
 * State is a mark beside a type, the same everywhere: a red dot where
 * a part with a part number leaves open a value a type it is under requires (a
 * gap), amber where its source does not state a value, a red outline where a bought part has no
 * datasheet, red where its file does not read, a green outline where the
 * day its values were read is recorded. The bottom bar counts the types
 * with each, and a count pressed lists only those.
 */
import type {
  BoardLayout,
  FrontView,
  JsonValue,
  Library,
  LibraryFile,
  LibraryType,
  LibraryTypeRef,
  Node as NodeRecord,
  Port,
  Presentation,
  Request,
  Scene,
  SessionVia,
  SymbolUse,
} from "./design.gen.ts";
import type {SymbolArt, ViewDef} from "./model.ts";
import type {SourceState, Sources} from "./state.ts";
import * as PFUI from "./ui.ts";
import * as PFBoard from "./board.ts";
import * as PFScene from "./scene.ts";
import * as PFSource from "./source.tsx";
const {$, el, svg, icon, paint, paintView, picture: statusIcon} = PFUI;

/** A part's fields, as a type's record states them. */
type LibraryPart = {
  manufacturer?: string;
  mpn?: string;
  kind?: string;
  package?: string;
  [field: string]: JsonValue | undefined;
};
/** What a type says it makes, as `describe = True` returns it: its type
 * record and the aspects each part it makes carries. Only what this page
 * reads; drawings in it are the viewer's own. */
interface LibraryRecord {
  variant?: {family: string; factory: string; profile: string};
  profiles?: Record<string, LibraryRecord>;
  maker?: {doc?: string};

  type?: {
    doc?: string;
    datasheet?: string;
    sourced?: {read?: string; unread?: Record<string, string>};
    /** The types it is under, the most general first, ending with itself. */
    lineage?: string[];
    attributes?: Record<string, LibraryAttribute | undefined>;
    ports?: Record<string, {domain?: string; parameter?: string; doc?: string} | undefined>;
    port_order?: string[];
    construction?: string[];
    symbols?: Record<string, SymbolArt | undefined>;
    representations?: Record<string, ViewDef | undefined>;
  };
  aspects?: {
    part?: LibraryPart;
    presentation?: Presentation;
    footprint?: {file?: string; generic?: {module?: string}};
    solid?: {file?: string};
  };
}
/** An attribute or setting a type takes, its own or a parent's. */
interface LibraryAttribute {
  sort?: "value" | "setting";
  type?: string;
  required?: boolean;
  doc?: string;
  declared?: string;
}
/** A file the server writes beside the page with a footprint's or a
 * solid's drawings, and whether a footprint carries a model; or why it
 * could not be written. */
interface Beside {
  front?: string;
  file?: string;
  solid?: boolean;
  error?: string;
}
/** What is in a file beside the page: a footprint's layout and scene, or
 * a solid's scene. */
interface Drawings {
  front?: FrontView;
  layout?: BoardLayout;
  scene?: Scene;
  error?: string;
}
/** The catalogue `library.json` holds: the library, the datasheets it
 * keeps by part number, and the files beside the page by footprint and by
 * type. */
interface Catalogue extends Library {
  database?: string;
  pictures?: Record<string, string[]>;
  datasheets?: Record<string, string[] | undefined>;
  footprints?: Record<string, Beside | undefined>;
  solids?: Record<string, Beside | undefined>;
}
/** `library-status.json`: when the library last changed, and whether it read. */
interface Status {
  version: unknown;
  state: "ready" | "failed";
  error?: string;
}
/** What the server says about requests: the requests made, and the
 * sessions it can start. */
interface Asking {
  requests: Request[];
  sessions?: {t3?: "here" | "worktree" | null; agent?: string};
}
/** A type, and the file that defines it. */
interface Found {
  file: LibraryFile;
  type: LibraryType;
}
/** A drawing on a sheet: its size, its caption, and how it is drawn. */
interface Item {
  width: number;
  height: number;
  caption: string;
  draw(g: SVGGElement): void;
}
// The page's dialogs, as its markup makes them.
const dialog = (id: string) => $(id) as HTMLDialogElement;
const textarea = (id: string) => $(id) as HTMLTextAreaElement;

const VIEWS = [
  ["symbol", "Symbol"],
  ["layout", "Layout"],
  ["scene", "3D"],
  ["pictures", "Pictures"],
  ["source", "Source"],
];
const TABS = [
  ["pins", "Pins"],
  ["documentation", "Documentation"],
  ["attributes", "Attributes"],
  ["part", "Part"],
  ["datasheet", "Datasheet"],
];
const stored = (name: string, fallback: string) => {
  try {
    return localStorage.getItem(name) || fallback;
  } catch (_) {
    return fallback;
  }
};
const keep = (name: string, value: string) => {
  try {
    localStorage.setItem(name, value);
  } catch (_) {
    /* Storage is optional. */
  }
};
let library: Catalogue | null = null,
  sources: Sources = {},
  version: unknown = null;
const linkedView = new URL(location.href).searchParams.get("view");
let preferredView =
    linkedView && VIEWS.some(([name]) => name === linkedView) ? linkedView : stored("pf-explorer-view", "symbol"),
  view = preferredView,
  tab = stored("pf-explorer-tab", "pins");
// Which state the list is narrowed to, by a count pressed in the bottom bar.
let only: string | null = null;
// What the server says about requests: whether it takes them, the
// sessions it can start, and the requests made so far.
let asking: Asking | null = null,
  repairing: LibraryTypeRef | null = null;
// Made as the page begins.
let framing: PFUI.Framing | null = null,
  ticket = 0;

// --- What a type is -------------------------------------------------------
// The record is JSON the type's constructor wrote.
const record = (type: LibraryType) => (type.record || {}) as LibraryRecord;
const part = (type: LibraryType): LibraryPart => record(type).aspects?.part || {};
const made = (type: LibraryType) => [part(type).manufacturer, part(type).mpn].filter(Boolean).join(" ");
const sourced = (type: LibraryType) => record(type).type?.sourced || {};
const unread = (type: LibraryType) => Object.entries(sourced(type).unread || {});
// What a type's attributes are: fixed where its part states them, unread
// where its source does not, a gap where a part with a part number leaves
// open one a type it is under requires, else open, for an instance to state.
function attributeState(type: LibraryType, name: string, attribute: LibraryAttribute) {
  if (attribute.sort === "setting") return "setting";
  if (part(type)[name] !== undefined) return "fixed";
  if (sourced(type).unread?.[name] !== undefined) return "unread";
  if (part(type).mpn && attribute.required) return "gap";
  return "open";
}
const gaps = (type: LibraryType) =>
  Object.entries(record(type).type?.attributes || {}).filter(
    ([name, attribute]) => attribute && attributeState(type, name, attribute) === "gap",
  );
// A type's one mark: what most needs a look, else that it was read.
function state(type: LibraryType): "gap" | "unread" | "missing" | "read" | "" {
  if (gaps(type).length) return "gap";
  if (unread(type).length) return "unread";
  // A part, `Part(...)`, has no type record of its own to hold one.
  const ty = record(type).type;
  if (part(type).mpn && ty && !ty.datasheet) return "missing";
  if (sourced(type).read) return "read";
  return "";
}
const stateOf = (file: LibraryFile, type: LibraryType) => (file.error ? "failed" : state(type));
const key = (file: LibraryFile, type: LibraryType) => `${file.path}:${type.name}`;
// Asked for once the library is read.
const label = (path: string) => `${library!.name}/${path}`;
const square = (state: string) => {
  const node = el("span", undefined, "mark");
  node.dataset.state = state;
  return node;
};
// The symbols a type is drawn with, by lens, and the faces it shows.
function symbolsOf(type: LibraryType) {
  const ty = record(type).type || {};
  return Object.entries(record(type).aspects?.presentation?.symbol || {})
    .map(([lens, use]) => ({lens, use: use!, def: ty.symbols?.[use!.name]}))
    .filter((one): one is {lens: string; use: SymbolUse; def: SymbolArt} => !!one.def?.draw);
}
function facesOf(type: LibraryType) {
  const ty = record(type).type || {};
  return (record(type).aspects?.presentation?.representations || Object.keys(ty.representations || {}))
    .map(id => ({id, view: ty.representations?.[id]}))
    .filter((one): one is {id: string; view: ViewDef} => !!one.view?.draw);
}
// The footprint a type names in this library: the file beside the page
// with its layout and scene, and whether it carries a model.
const footprintOf = (type: LibraryType) => library!.footprints?.[String(record(type).aspects?.footprint?.file)] || null;
// The maker's model of a part no footprint carries one for, placed on
// what carries it.
const solidOf = (file: LibraryFile, type: LibraryType) => library!.solids?.[key(file, type)] || null;
function wired(type: LibraryType) {
  const ty = record(type).type;
  return (ty?.port_order || Object.keys(ty?.ports || {})).filter(pin => !ty?.construction?.includes(pin));
}
function modelPath(type: LibraryType) {
  const model = record(type).aspects?.solid || part(type).solid;
  return model && typeof model === "object" && "file" in model && typeof model.file === "string" ? model.file : "";
}
function offered(found: Found, name: string): boolean {
  const footprint = footprintOf(found.type);
  const views: Record<string, () => boolean> = {
    symbol: () => symbolsOf(found.type).length > 0 || wired(found.type).length > 0,
    layout: () => !!footprint || !!solidOf(found.file, found.type)?.front || facesOf(found.type).length > 0,
    scene: () => !!footprint?.solid || !!solidOf(found.file, found.type),
    pictures: () => !!library?.pictures,
    source: () => !!sources[label(found.file.path)],
  };
  return views[name]?.() ?? false;
}

// --- The catalogue ----------------------------------------------------------
// Every word of the filter must be in a type's names, maker, part number,
// kind, file or doc, as `pf library find` searches.
function matches(file: LibraryFile, type: LibraryType, words: string[]) {
  const text = [
    record(type).variant?.family,
    file.path,
    type.name,
    type.id,
    type.kind,
    type.doc,
    made(type),
    part(type).kind,
    part(type).designation,
    part(type).series,
    ...(record(type).variant ? Object.values(part(type)).map(String) : []),
    record(type).type?.lineage?.join(" "),
    modelPath(type),
    record(type).type?.datasheet,
  ]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
  const compact = (value: string) => value.replace(/[-_./]/g, "");
  const flat = compact(text);
  return words.every(word => text.includes(word) || (!!compact(word) && flat.includes(compact(word))));
}
// The types a type is under, the most general first; for what is in no
// tree, its file.
function branch(file: LibraryFile, type: LibraryType): string[] {
  const lineage = record(type).type?.lineage;
  return lineage?.length ? lineage.slice(0, -1) : [file.path];
}
// A type can lack both drawings and still have a datasheet. Count
// these independently of the sourcing marks. Cut stock has no fixed face.
function drawingFilter(file: LibraryFile, type: LibraryType, drawing: string) {
  if (drawing === "pictures") return !!picturesOf({file, type}).length;
  if (drawing === "symbol") return symbolsOf(type).length > 0;
  if (drawing === "pinmap") return wired(type).length > 0 && !symbolsOf(type).length;
  if (drawing === "hasmodel") return !!(footprintOf(type)?.solid || solidOf(file, type)?.file);
  if (drawing === "haslayout") return !!footprintOf(type)?.file || facesOf(type).length > 0;
  if (!part(type).mpn || (type.kind !== "component" && type.kind !== "part")) return false;
  const footprint = footprintOf(type),
    solid = solidOf(file, type);
  if (drawing === "model") return !footprint?.solid && !solid?.file;
  if (footprint?.file || facesOf(type).length) return false;
  return drawing === "projection" ? !!solid?.front : !solid?.front;
}
function included(file: LibraryFile, type: LibraryType) {
  if (only && ["model", "layout", "projection", "pinmap", "symbol", "haslayout", "hasmodel", "pictures"].includes(only))
    return drawingFilter(file, type, only);
  return !only || stateOf(file, type) === only;
}
function filterBy(next: string | null) {
  only = next;
  ($("availability") as HTMLSelectElement).value = only || "";
  counts();
  reveal();
}
function resetFilters() {
  ($("filter") as HTMLInputElement).value = "";
  filterBy(null);
}
const openGroups = new Set<string>(),
  closedGroups = new Set<string>();

function list() {
  if (!library) return null;
  const words = ($("filter") as HTMLInputElement).value.toLowerCase().split(/\s+/).filter(Boolean);
  const nav = $("list"),
    chosen = selected();
  nav.replaceChildren();
  let total = 0,
    current: HTMLButtonElement | null = null;
  // A file that does not read stands first, by its path.
  for (const file of library!.files) {
    total += file.defines.length;
    if (!file.error || words.length || (only && only !== "failed")) continue;
    const head = el("div", undefined, "file");
    head.append(el("span", file.line ? `${file.path}:${file.line}` : file.path), el("span", file.error, "error"));
    nav.append(head);
  }
  // Then the types by the tree, the tree's types before the files'.
  const found = library!.files
    .flatMap(file => file.defines.map(type => ({file, type, under: branch(file, type)})))
    .filter(({file, type}) => matches(file, type, words) && included(file, type))
    .sort(
      (a, b) =>
        Number(!record(a.type).type?.lineage) - Number(!record(b.type).type?.lineage) ||
        a.under.join("\u0000").localeCompare(b.under.join("\u0000")),
    );
  // Narrow the family first, then its shared pin maps. Searching for an
  // exact number still gives one ordinary selectable row.
  const groups = new Map<string, {family: string; rows: typeof found; profiles: Map<string, typeof found>}>();
  for (const match of found) {
    const v = record(match.type).variant;
    if (!v) continue;
    const id = `${match.file.path}:${v.factory}`;
    let group = groups.get(id);
    if (!group) {
      group = {family: v.family, rows: [], profiles: new Map()};
      groups.set(id, group);
    }
    group.rows.push(match);
    const members = group.profiles.get(v.profile) || [];
    members.push(match);
    group.profiles.set(v.profile, members);
  }
  const expanded = (id: string, title: string, rows: typeof found, profile = false) => {
    const open =
      openGroups.has(id) ||
      (!closedGroups.has(id) &&
        ((!profile && words.length > 0) || rows.some(({file, type}) => key(file, type) === chosen)));
    const toggle = el("button", undefined, "variant-group");
    toggle.type = "button";
    toggle.toggleAttribute("data-profile", profile);
    toggle.setAttribute("aria-expanded", String(open));
    toggle.append(el("span", (open ? "▾ " : "▸ ") + title), el("span", String(rows.length)));
    toggle.onclick = () => {
      if (open) {
        openGroups.delete(id);
        closedGroups.add(id);
      } else {
        openGroups.add(id);
        closedGroups.delete(id);
      }
      list();
    };
    nav.append(toggle);
    return open;
  };
  const rendered = new Set<string>();
  const visible = new Set<string>();
  let above = "";
  for (const {file, type, under} of found) {
    const group = under.at(-1) || file.path;
    if (group !== above) {
      const head = el("div", group.replace(/^pf\./, ""), "file");
      head.title = under.join(" / ");
      nav.append(head);
      above = group;
    }
    const variant = record(type).variant;
    if (variant) {
      const id = `${file.path}:${variant.factory}`;
      const family = groups.get(id)!;
      if (family.rows.length > 12) {
        if (!rendered.has(id)) {
          rendered.add(id);
          if (expanded(id, family.family, family.rows)) visible.add(id);
        }
        if (!visible.has(id)) continue;
        if (family.profiles.size > 1) {
          const sub = `${id}:${variant.profile}`;
          if (!rendered.has(sub)) {
            rendered.add(sub);
            if (expanded(sub, variant.profile, family.profiles.get(variant.profile)!, true)) visible.add(sub);
          }
          if (!visible.has(sub)) continue;
        }
      }
    }
    const row = el("button", undefined, "type");
    row.type = "button";
    row.dataset.kind = type.kind;
    row.dataset.key = key(file, type);
    row.setAttribute("aria-current", String(key(file, type) === chosen));
    const info = el("span", undefined, "type-info");
    const detail = [part(type).manufacturer, part(type).mpn !== type.name ? part(type).mpn : ""]
      .filter(Boolean)
      .join(" ");
    info.append(
      el("span", variant ? made(type) : type.name, "name"),
      el("span", variant ? variant.profile : detail || type.kind, "mpn"),
    );
    const badges = el("span", undefined, "badges");
    const hasSymbol = symbolsOf(type).length > 0,
      hasMap = !hasSymbol && wired(type).length > 0;
    const footprint = footprintOf(type),
      solid = solidOf(file, type);
    for (const [text, available, description] of [
      [hasMap ? "P" : "S", hasSymbol || hasMap, hasMap ? "Generated pin map" : "Symbol"],
      [
        footprint?.file ? "PCB" : facesOf(type).length ? "L" : solid?.front ? "F" : "L",
        !!(footprint?.file || facesOf(type).length || solid?.front),
        footprint?.file ? "PCB footprint" : facesOf(type).length ? "Layout" : solid?.front ? "Model front" : "Layout",
      ],
      ["3D", !!(footprint?.solid || solid?.file), "3D model"],
    ] as const) {
      const badge = el("span", text, available ? "available" : "absent");
      badge.title = (available ? "" : "No ") + description;
      badges.append(badge);
    }
    row.append(square(stateOf(file, type)), info, badges);
    row.title = [type.name, made(type), type.doc].filter(Boolean).join("\n");
    row.addEventListener("click", () => {
      location.hash = encodeURIComponent(key(file, type));
    });
    nav.append(row);
    if (key(file, type) === chosen) current = row;
  }
  $("count").textContent = words.length || only ? `${found.length} / ${total}` : String(total);
  if (!nav.childElementCount) {
    const message = el("div", "No matches", "empty");
    const reset = el("button", "Clear filters");
    reset.onclick = resetFilters;
    message.append(reset);
    nav.append(message);
  }
  $("reset-filters").toggleAttribute("disabled", !words.length && !only);
  return current;
}
// The list, with the chosen type's row brought into view when it is not.
function reveal(refresh = true) {
  const nav = $("list");
  if (refresh) list();
  const choice = selected();
  for (const row of nav.querySelectorAll<HTMLElement>(".type")) {
    const current = row.dataset.key === choice;
    row.setAttribute("aria-current", String(current));
    if (current) {
      const bounds = row.getBoundingClientRect(),
        listBounds = nav.getBoundingClientRect();
      if (bounds.top < listBounds.top || bounds.bottom > listBounds.bottom)
        nav.scrollTop += bounds.top - listBounds.top - nav.clientHeight / 2;
    }
  }
}
const selected = () => decodeURIComponent(location.hash.slice(1));
function find(): Found | null {
  const chosen = selected();
  for (const file of library!.files)
    for (const type of file.defines) if (key(file, type) === chosen) return {file, type};
  return null;
}

// --- The sidebar --------------------------------------------------------------
// Identity as the inspector's: five lines, each at its own place, never
// labelled: the name with its kind and controls, the part it is, the
// file and line it is defined at, its first sentence, its part's kind and
// package.
function identity(found: Found | null) {
  const lines: Partial<Record<"name" | "type" | "parent" | "purpose" | "attributes", string>> = found
    ? (() => {
        const {file, type} = found,
          doc = record(type).type?.doc || type.doc || "";
        return {
          name: type.name,
          type: made(type) || type.id || "",
          parent: `${label(file.path)}${type.line ? `:${type.line}` : ""}`,
          purpose: doc
            .split(/\n\s*\n/)[0]
            .replace(/\s*\n\s*/g, " ")
            .split(/(?<=\.)\s/)[0],
          attributes: [part(type).kind, part(type).package].filter(Boolean).join(" · "),
        };
      })()
    : {};
  $("identity").replaceChildren(
    ...(["name", "type", "parent", "purpose", "attributes"] as const).map(line => {
      const node = el(
        "div",
        line === "name" ? undefined : lines[line] || "",
        line === "name" ? "identity-name" : "identity-line",
      );
      node.dataset.line = line;
      if (lines[line]) node.title = lines[line];
      if (line === "name" && found)
        node.append(
          el("span", lines.name, "identity-title"),
          el("span", found.type.kind, "identity-kind"),
          actions(found),
        );
      if (line === "type" && found && stateOf(found.file, found.type))
        node.prepend(square(stateOf(found.file, found.type)));
      return node;
    }),
  );
}
function actions(found: Found) {
  const row = el("span", undefined, "identity-actions"),
    {file, type} = found;
  if (asking)
    row.append(
      icon("comment", `Ask for ${type.name} to be read again from its source`, () =>
        compose({file: file.path, name: type.name}),
      ),
    );
  if (editor && type.line)
    row.append(
      icon("editor", `Open ${file.path}:${type.line} in ${editor.name}`, () =>
        fetch("editor", {
          method: "POST",
          headers: {"Content-Type": "application/json"},
          body: JSON.stringify({file: label(file.path), line: type.line}),
        }),
      ),
    );
  return row;
}
let editor: {name: string} | null = null;
function table(heads: string[], rows: HTMLTableRowElement[]) {
  const node = el("table", undefined, "pin-table"),
    head = el("thead"),
    line = el("tr");
  for (const name of heads) line.append(el("th", name));
  head.append(line);
  const body = el("tbody");
  body.append(...rows);
  node.append(head, body);
  return node;
}
/** A cell: an element, words, or prose. */
type Cell = Node | string | {text: string; prose: boolean};
function row(cells: Cell[], className?: string) {
  const node = el("tr", undefined, className);
  for (const cell of cells) {
    const td = el("td", undefined, typeof cell === "object" && "prose" in cell && cell.prose ? "prose" : undefined);
    if (cell instanceof Node) td.append(cell);
    else td.textContent = typeof cell === "string" ? cell : cell.text;
    node.append(td);
  }
  return node;
}
const value = (v: JsonValue | undefined) =>
  v && typeof v === "object" && !Array.isArray(v) && "value" in v
    ? `${v.value} ${v.unit || ""}`.trim()
    : Array.isArray(v)
      ? v.join(", ")
      : typeof v === "object"
        ? JSON.stringify(v)
        : String(v);
function block(title: string | null, ...content: Node[]) {
  const node = el("div", undefined, "doc-block");
  if (title) node.append(el("h3", title));
  node.append(...content);
  return node;
}
const link = (text: string, href: string) =>
  Object.assign(el("a", text), {href, target: "_blank", rel: "noopener noreferrer"});
// What each tab holds for a type, or null where it has nothing.
const panels: Record<string, (type: LibraryType) => HTMLElement | null> = {
  // A row per port in the type's order: its marking with its domain's
  // mark, the parameter a sheet passes it by, and its doc.
  pins(type) {
    const ports = record(type).type?.ports || {};
    const order = record(type).type?.port_order || Object.keys(ports);
    const names = [...order, ...Object.keys(ports).filter(name => !order.includes(name))];
    if (!names.length) return null;
    return table(
      ["Marking", "Parameter", "Description"],
      names.map(name => {
        const port = ports[name] || {};
        const marking = el("span");
        marking.append(el("span", undefined, `domain ${port.domain || ""}`), name);
        return row([marking, port.parameter || name, {text: port.doc || "", prose: true}]);
      }),
    );
  },
  documentation(type) {
    const doc = record(type).type?.doc || record(type).maker?.doc || type.doc;
    if (!doc && !type.usage) return null;
    const contents: HTMLElement[] = doc
      ? doc.split(/\n\s*\n/).map(paragraph => el("p", paragraph.replace(/\s*\n\s*/g, " ")))
      : [];
    if (type.usage) contents.unshift(el("pre", type.usage, "type-usage"));
    return block(null, ...contents);
  },
  // Each attribute and setting its type takes: what it is, whether its
  // part fixes it, leaves it to an instance, names it unread or leaves a
  // gap, and its doc; the type that declares it where that is a parent.
  attributes(type) {
    const ty = record(type).type || {},
      own = ty.lineage?.[ty.lineage.length - 1];
    const entries = Object.entries(ty.attributes || {}).filter((one): one is [string, LibraryAttribute] => !!one[1]);
    if (!entries.length) return null;
    const order = ["gap", "unread", "fixed", "open", "setting"];
    entries.sort(
      ([a, x], [b, y]) => order.indexOf(attributeState(type, a, x)) - order.indexOf(attributeState(type, b, y)),
    );
    return table(
      ["Attribute", "State", "Description"],
      entries.map(([name, attribute]) => {
        const said = attributeState(type, name, attribute);
        const cell = el("span");
        if (said === "gap" || said === "unread") cell.append(square(said));
        cell.append(
          [attribute.type, attribute.required ? "required" : "", said === "fixed" ? value(part(type)[name]) : said]
            .filter(Boolean)
            .join(", "),
        );
        const from = attribute.declared && attribute.declared !== own ? ` (${attribute.declared})` : "";
        return row([name, cell, {text: `${attribute.doc || ""}${from}`, prose: true}], said);
      }),
    );
  },
  part(type) {
    const entries = Object.entries(part(type)).filter(
      ([name]) => !["doc", "datasheet", "kinds", "solid"].includes(name),
    );
    const fp = record(type).aspects?.footprint;
    if (modelPath(type)) entries.unshift(["3D file", modelPath(type)]);
    if (fp?.file) entries.unshift(["Footprint", fp.file]);
    if (fp?.generic) entries.unshift(["Generated footprint", fp.generic.module]);
    return entries.length
      ? table(
          ["Field", "Value"],
          entries.map(([name, v]) => row([name, value(v)])),
        )
      : null;
  },
  // Where the values were read: the link and the day, the converted
  // copies kept in the library, and each value the source does not state
  // with why.
  datasheet(type) {
    const ty = record(type).type || {},
      nodes: HTMLElement[] = [];
    if (ty.datasheet) nodes.push(block(sourced(type).read || null, link(ty.datasheet, ty.datasheet)));
    const kept = library!.datasheets?.[String(part(type).mpn)];
    if (kept?.length) {
      const files = el("div", undefined, "kept");
      files.append(
        ...kept.map(name =>
          link(name, `datasheets/${encodeURIComponent(String(part(type).mpn))}/${encodeURIComponent(name)}`),
        ),
      );
      nodes.push(block(part(type).mpn ?? null, files));
    }
    if (unread(type).length)
      nodes.push(
        table(
          ["Not stated", "Why"],
          unread(type).map(([name, why]) => row([name, {text: why, prose: true}], "unread")),
        ),
      );
    if (!nodes.length) return null;
    const all = el("div");
    all.append(...nodes);
    return all;
  },
};
function sidebar(found: Found | null) {
  identity(found);
  const bar = $("tab-bar"),
    panel = $("tab-panel");
  bar.replaceChildren();
  panel.replaceChildren();
  if (!found) return;
  panel.scrollTop = 0;
  const filled = TABS.map(([name, title]) => ({name, title, content: panels[name](found.type)})).filter(
    one => one.content,
  );
  if (!filled.length) return;
  const shown = filled.find(one => one.name === tab) || filled[0];
  for (const one of filled) {
    const choice = el("button", one.title, "tab");
    choice.type = "button";
    choice.setAttribute("role", "tab");
    choice.setAttribute("aria-selected", String(one === shown));
    if (one.name === "datasheet" && ["unread", "missing"].includes(state(found.type)))
      choice.append(square(state(found.type)));
    if (one.name === "attributes" && gaps(found.type).length) choice.append(square("gap"));
    choice.addEventListener("click", () => {
      tab = one.name;
      keep("pf-explorer-tab", tab);
      sidebar(found);
    });
    bar.append(choice);
  }
  // Only a tab with content is kept.
  panel.append(shown.content!);
}

// --- The views ------------------------------------------------------------
function toolbar(found: Found | null) {
  const choices = $("view-choices");
  choices.replaceChildren(
    ...VIEWS.map(([name, title]) => {
      if (name === "symbol" && found && !symbolsOf(found.type).length && wired(found.type).length) title = "Pin map";
      const choice = el("button", title, "view-tab");
      if (name === "pictures" && found && picturesOf(found).length) {
        const badge = el("span", String(picturesOf(found).length), "picture-count");
        badge.setAttribute("aria-hidden", "true");
        choice.append(badge);
      }
      choice.type = "button";
      choice.setAttribute("aria-pressed", String(name === view));
      choice.disabled = !found || !offered(found, name);
      choice.addEventListener("click", () => {
        preferredView = name;
        view = name;
        keep("pf-explorer-view", view);
        const url = new URL(location.href);
        url.searchParams.set("view", view);
        history.replaceState(null, "", url);
        draw();
      });
      return choice;
    }),
  );
  $("zoom").classList.toggle("idle", view === "source");
  const info = $("drawing-info");
  info.replaceChildren();
  if (!found) return;
  const {file, type} = found,
    fp = footprintOf(type),
    solid = solidOf(file, type);
  const items = [
    symbolsOf(type).length ? "Library symbol" : wired(type).length ? "Generated pin map" : "No wired pins",
    fp?.file
      ? "PCB footprint"
      : facesOf(type).length
        ? "Library layout"
        : solid?.front
          ? "Model front only"
          : record(type).aspects?.footprint?.generic
            ? "Footprint built with PCB"
            : "No layout",
    solid?.error || fp?.error || (fp?.solid ? "3D in footprint" : modelPath(type) || "No 3D model"),
  ];
  for (const item of items) info.append(el("span", item));
}
// What the viewer's modules read of the shell: one scope, the type, with
// nothing selected or followed, the file it is defined in as its sheet,
// and its footprint's scene.
const sourceStates = new Map<string, SourceState>();
/** The context the viewer's modules are handed for one type. */
type ExplorerContext = PFBoard.BoardContext &
  PFScene.SceneContext & {
    view: string;
    sources: typeof sources;
    reportState: () => SourceState;
  };
function context(found: Found, scene: Scene | null | undefined, mine: number): ExplorerContext {
  const scope = key(found.file, found.type),
    {type} = found;
  if (!sourceStates.has(scope)) {
    // The type's lines are picked, from its line to the next definition's.
    const text = sources[label(found.file.path)]?.text || "",
      lines = text.split("\n");
    const at = type.line;
    const after = found.file.defines
      .map(other => other.line)
      .filter((line): line is number => line !== undefined && at !== undefined && line > at)
      .sort((a, b) => a - b)[0];
    let end = (after || lines.length + 1) - 1;
    while (at !== undefined && end > at && !lines[end - 1]?.trim()) end--;
    sourceStates.set(scope, {
      file: null,
      lines: type.line ? {from: type.line, to: end, anchor: type.line} : null,
      back: [],
      top: 0,
      left: 0,
      reveal: true,
      composing: null,
    });
  }
  return {
    scope,
    view,
    sources,
    merged: {
      instances: new Map([[scope, {type: label(found.file.path)}]]),
      scenes: new Map(scene ? [[scope, scene]] : []),
      ports: new Map<string, Port>(),
      nodes: new Map<string, NodeRecord>(),
      netNode: new Map<string, NodeRecord>(),
    },
    current: {findings: []},
    selected: {kind: "none"},
    highlight: {nets: new Set<string>(), ports: new Set<string>()},
    reportState: () => sourceStates.get(scope)!,
    redraw: draw,
    setLayout: size => framing!.show(`layout|${scope}`, [0, 0, size.width, size.height]),
    finish: () => {
      $("components").dataset.render = String(mine);
    },
    pick() {},
    clearSelection() {},
    followNet() {},
    netLabel: id => id,
  };
}
const drawings = new Map<string, Promise<Drawings>>();
function loadDrawing(footprint: {file: string}): Promise<Drawings> {
  let read = drawings.get(footprint.file);
  if (!read)
    drawings.set(
      footprint.file,
      // The file is JSON the server wrote.
      (read = fetch(footprint.file, {cache: "no-store"})
        .then((answer): Promise<Drawings> => {
          if (!answer.ok) throw new Error(`Drawing unavailable (${answer.status})`);
          return answer.json();
        })
        .catch(error => {
          drawings.delete(footprint.file);
          throw error;
        })),
    );
  return read;
}
function note(title: string, text: string) {
  $("view-note").replaceChildren(el("h2", title), el("p", text));
  $("view-note").hidden = false;
}
const picturesOf = ({file, type}: Found) => library?.pictures?.[key(file, type)] || [];
const pictureURL = (path: string) => path.split("/").map(encodeURIComponent).join("/");
let picture = "",
  attaching = false;
function drawPicture(found: Found, mine: number) {
  $("picture-tools").hidden = false;
  const files = picturesOf(found);
  const select = $("picture-choice") as HTMLSelectElement;
  select.replaceChildren(...files.map(file => new Option(file.split("/").at(-1), file)));
  select.hidden = !files.length;
  const original = $("picture-original") as HTMLAnchorElement;
  original.hidden = !files.length;
  if (!files.includes(picture)) picture = files[0] || "";
  if (!picture) {
    framing!.clear();
    return note(
      "No pictures attached",
      "Choose a picture above, drop it here or paste from your clipboard. PNG, JPEG or WebP up to 8 MiB each.",
    );
  }
  select.value = picture;
  const path = picture,
    src = pictureURL(path);
  original.href = src;
  const image = new Image();
  image.onload = () => {
    if (ticket !== mine) return;
    const width = image.naturalWidth,
      height = image.naturalHeight;
    $("canvas").append(svg("image", {href: src, width, height}));
    const pad = Math.max(width, height) * 0.045;
    framing!.show(path, [-pad, -pad, width + 2 * pad, height + 2 * pad]);
  };
  image.onerror = () => {
    if (ticket === mine) note("Cannot open picture", path);
  };
  image.src = src;
}

async function attachPictures(files: FileList) {
  const found = library && find();
  if (!found || attaching || !files.length) return;
  const {file, type} = found,
    id = key(file, type);
  const status = $("picture-status");
  attaching = true;
  const errors: string[] = [];
  // The input is cleared as soon as the picker closes. Snapshot its live list.
  for (const image of Array.from(files)) {
    try {
      status.textContent = `Adding ${image.name} to ${type.name}…`;
      if (image.size > 8 * 1024 * 1024) throw new Error("Maximum size is 8 MiB");
      if (!["image/png", "image/jpeg", "image/webp"].includes(image.type)) throw new Error("Choose PNG, JPEG or WebP");
      const data = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result).split(",")[1]);
        reader.onerror = () => reject(reader.error);
        reader.readAsDataURL(image);
      });
      const response = await fetch("pictures", {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({file: file.path, name: type.name, filename: image.name, data}),
      });
      const result = (await response.json()) as {file: string; error?: string};
      if (!response.ok) throw new Error(result.error || "Upload failed");
      if (library) {
        const photos = ((library.pictures ??= {})[id] ??= []);
        if (!photos.includes(result.file)) photos.push(result.file);
        if (selected() === id && view === "pictures") {
          picture = result.file;
          draw();
        }
      }
    } catch (error) {
      errors.push(`${image.name} · ${error instanceof Error ? error.message : String(error)}`);
    }
  }
  attaching = false;
  status.textContent = errors.join(" · ");
}

async function draw(): Promise<void> {
  const mine = ++ticket,
    found = library && find();
  for (const id of ["picture-tools", "view-controls", "view-note", "view-notes", "view-tip", "layers", "measure"])
    $(id).hidden = true;
  $("layers").replaceChildren();
  $("canvas").replaceChildren();
  $("canvas").removeAttribute("viewBox");
  if (!found) {
    toolbar(found);
    note(
      "Choose a type",
      selected()
        ? "This entry is unavailable. Select another type from the catalogue."
        : "Select a library entry to see its drawings and source.",
    );
    $("components").hidden = false;
    $("report").hidden = $("scene").hidden = true;
    framing!.clear();
    return;
  }
  view = preferredView;
  if (!offered(found, view))
    view =
      VIEWS.map(([name]) => name).find(
        name => (name !== "pictures" || picturesOf(found).length) && offered(found, name),
      ) || view;
  toolbar(found);
  $("components").hidden = view === "source" || view === "scene";
  $("report").hidden = view !== "source";
  $("scene").hidden = view !== "scene";
  if (!offered(found, view)) {
    framing!.clear();
    return;
  }
  if (view === "pictures") return drawPicture(found, mine);
  if (view === "symbol") return drawSymbols(found);
  if (view === "source") return PFSource.render(context(found, null, mine), mine);
  let footprint = footprintOf(found.type);
  if (
    view === "layout" &&
    (!footprint || (footprint.error && (facesOf(found.type).length || solidOf(found.file, found.type)?.front)))
  ) {
    const file = solidOf(found.file, found.type)?.front;
    if (!file) return drawFaces(found);
    const read = await loadDrawing({file}).catch((error): Drawings => ({error: String(error)}));
    if (mine !== ticket) return;
    if (!read.front && !facesOf(found.type).length) {
      framing!.clear();
      return note(file, read.error || "No front projection");
    }
    return drawFaces(found, read.front);
  }
  // In 3D, the footprint's model on its pads, else the part's solid.
  if (view === "scene" && !footprint?.solid) footprint = solidOf(found.file, found.type);
  // The view is offered, so it has one.
  const beside = footprint!;
  if (beside.error) {
    framing!.clear();
    return note(found.type.name, beside.error);
  }
  // Where the server wrote no error, it wrote the file.
  const file = beside.file!;
  note(view === "scene" ? "Loading 3D model" : "Loading footprint", found.type.name);
  const read = await loadDrawing({file}).catch((error): Drawings => ({error: String(error)}));
  if (mine !== ticket) return;
  $("view-note").hidden = true;
  if (read.error) {
    framing!.clear();
    return note(file, read.error);
  }
  if (view === "layout") {
    // The board drawing leaves paper around a board for its caption; a
    // part alone is framed by what is drawn of it.
    PFBoard.render(context(found, null, mine), mine, {board: read.layout});
    const box = document.querySelector<SVGSVGElement>("#canvas")!.getBBox(),
      pad = Math.max(box.width, box.height) * 0.08;
    return framing!.show(`layout|${key(found.file, found.type)}`, [
      box.x - pad,
      box.y - pad,
      box.width + 2 * pad,
      box.height + 2 * pad,
    ]);
  }
  return PFScene.render(context(found, read.scene, mine), mine);
}
// Drawings side by side on one sheet, each over its caption, framed whole.
function sheet(scope: string, items: Item[], gap: number, caption: number) {
  const canvas = $("canvas");
  let x = 0;
  const baseline = Math.max(...items.map(item => item.height));
  for (const item of items) {
    // A tall terminal can be narrower than even the first word of
    // its caption. Reserve the actual text width and centre both.
    const text = svg(
      "text",
      {y: baseline + caption * 2.2, "text-anchor": "middle", class: "figure-caption", "font-size": caption},
      item.caption,
    );
    canvas.append(text);
    const g = svg("g");
    canvas.append(g);
    item.draw(g);
    const bounds = g.getBBox(),
      left = Math.min(bounds.x, 0);
    const extent = Math.max(item.width, bounds.x + bounds.width) - left;
    const width = Math.max(extent, text.getComputedTextLength());
    text.setAttribute("x", String(x + width / 2));
    g.setAttribute("transform", `translate(${x + (width - extent) / 2 - left} ${(baseline - item.height) / 2})`);
    x += width + gap;
  }
  const pad = gap / 2;
  framing!.show(scope, [-pad, -pad, x - gap + 2 * pad, baseline + caption * 3 + 2 * pad]);
}
// A pin list drawn in declaration order. It makes no claim about physical
// locations or internal wiring and is never exported as a library symbol.
function pinMap(type: LibraryType): Item {
  const names = wired(type),
    ports = record(type).type?.ports || {};
  const rows = Math.ceil(names.length / (names.length > 8 ? 2 : 1));
  const labels = names.map(pin => [pin, ports[pin]?.parameter].filter(Boolean).join("  "));
  const side = Math.max(108, ...labels.map(name => name.length * 6 + 28));
  const width = side * (names.length > 8 ? 2 : 1) + 24,
    height = rows * 18 + 12;
  return {
    width,
    height,
    caption: "Generated pin map · declaration order",
    draw(g) {
      const art = svg("g", {class: "symbol pin-map"});
      art.append(svg("path", {d: `M12 0 H${width - 12} V${height} H12 Z`, class: "fill-surface"}));
      labels.forEach((text, i) => {
        const right = i >= rows,
          y = 15 + 18 * (i % rows),
          x = right ? width : 0;
        art.append(
          svg("path", {d: `M${x} ${y} h${right ? -12 : 12}`}),
          svg("circle", {cx: x, cy: y, r: 1.6, class: "anchor"}),
          svg(
            "text",
            {
              x: right ? width - 20 : 20,
              y,
              "text-anchor": right ? "end" : "start",
              "dominant-baseline": "central",
              "font-size": 9,
              class: "symbol-text",
            },
            text,
          ),
        );
      });
      g.append(art);
    },
  };
}

// Each symbol the type is drawn with, its anchors marked and named by the
// marking each takes where the symbol does not write it.
function drawSymbols(found: Found) {
  const items = symbolsOf(found.type).map(
    ({lens, use, def}): Item => ({
      width: def.width || 100,
      height: def.height || 100,
      caption: lens === "default" ? use.name : `${lens} · ${use.name}`,
      draw(g) {
        paint(def, g);
        const written = new Set((def.text || []).map(word => word.text));
        for (const [anchor, [x, y]] of Object.entries(def.anchors || {})) {
          const marking = use.anchors?.[anchor] ?? anchor;
          g.append(svg("circle", {cx: x, cy: y, r: 1.6, class: "anchor"}));
          if (def.labels === false || written.has(marking)) continue;
          const left = x <= (def.width || 0) / 2;
          g.append(
            svg(
              "text",
              {
                x: x + (left ? -4 : 4),
                y: y - 3,
                class: "anchor-label",
                "font-size": 8,
                "text-anchor": left ? "end" : "start",
              },
              marking,
            ),
          );
        }
      },
    }),
  );
  if (!items.length) items.push(pinMap(found.type));
  sheet(`symbol|${key(found.file, found.type)}`, items, 60, 7);
}
// Each face of a cabinet or harness part, in millimetres, to one scale.
const mmText = (value: number) => Number(value.toFixed(2));
// Use the drawing's own transform, including the current pan and zoom.
// Coordinates follow terminal_face(at = ...), measured from the top left.
function measure(g: SVGGElement, width: number, height: number, x = 0, y = 0) {
  g.classList.add("measurable");
  g.append(svg("rect", {width, height, fill: "transparent"}));
  const readout = $("measure");
  g.onpointermove = event => {
    const matrix = g.getScreenCTM();
    if (!matrix) return;
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    readout.textContent = `(${(at.x + x).toFixed(2)}, ${(at.y + y).toFixed(2)}) mm`;
    readout.hidden = false;
  };
  g.onpointerleave = () => {
    readout.hidden = true;
  };
}
function layers(model: SVGPathElement, points: SVGGElement, face: SVGGElement) {
  const panel = $("layers");
  panel.hidden = false;
  for (const name of ["Overlay", "Model", "Face"]) {
    const button = el("button", name);
    button.setAttribute("aria-pressed", String(name === "Overlay"));
    button.onclick = () => {
      for (const choice of panel.children) choice.setAttribute("aria-pressed", String(choice === button));
      model.style.display = name === "Face" ? "none" : "";
      points.style.display = name === "Overlay" ? "" : "none";
      face.style.display = name === "Face" ? "" : "none";
    };
    panel.append(button);
  }
  face.style.display = "none";
}
function drawFaces(found: Found, front?: FrontView) {
  const faces = facesOf(found.type);
  const items: Item[] = [];
  if (front) {
    // Only a full-size front can share the part frame. A connector's
    // mating or wire-entry detail has its own origin and stays separate.
    const body = part(found.type);
    const mm = (dimension: JsonValue | undefined) =>
      dimension &&
      typeof dimension === "object" &&
      !Array.isArray(dimension) &&
      dimension.unit === "mm" &&
      typeof dimension.value === "number"
        ? dimension.value
        : undefined;
    const index = faces.findIndex(
      ({view}) =>
        view.units === "mm" &&
        (view.label === "Front" || view.label === "Connection level") &&
        mm(body.width) === view.width &&
        mm(body.height) === view.height,
    );
    const face = index < 0 ? undefined : faces.splice(index, 1)[0].view;
    const [left, bottom, right, top] = front.bounds;
    const x = face ? Math.min(0, left) : left,
      y = face ? Math.max(top, face.height) : top;
    const width = (face ? Math.max(right, face.width) : right) - x;
    const height = y - (face ? Math.min(0, bottom) : bottom);
    items.push({
      width,
      height,
      caption: face
        ? `Front  ${face.width} × ${face.height} mm`
        : `Model front  ${mmText(width)} × ${mmText(height)} mm`,
      draw(g) {
        measure(g, width, height, x, y - (mm(body.height) ?? top));
        const model = svg("path", {
          d: front.path,
          transform: `translate(${-x} ${y}) scale(1 -1)`,
          class: "view-art model-front",
        });
        g.append(model);
        if (face) {
          const transform = `translate(${-x} ${y - face.height})`;
          const points = svg("g", {transform, class: "model-points"});
          const original = svg("g", {transform});
          paintView({...face, draw: [], landmarks: []}, points);
          paintView(face, original);
          g.append(points, original);
          layers(model, points, original);
        }
      },
    });
  }
  for (const {id, view} of faces) {
    items.push({
      width: view.width,
      height: view.height,
      caption: `${view.label || id}  ${mmText(view.width)} × ${mmText(view.height)} mm`,
      draw(g) {
        if (view.units === "mm") measure(g, view.width, view.height);
        paintView(view, g);
      },
    });
  }
  const size = Math.max(...items.map(item => Math.max(item.width, item.height)));
  sheet(`layout|${key(found.file, found.type)}`, items, size * 0.25, size * 0.04);
}

// --- Asking for a part -------------------------------------------------------
async function requests() {
  const answer = await fetch("requests", {cache: "no-store"}).catch(() => null);
  // What the server answered, as JSON.
  asking = answer?.ok ? ((await answer.json()) as Asking) : null;
  $("add")?.toggleAttribute("hidden", !asking);
  const open = $("requests-open");
  open.hidden = !asking;
  if (asking) {
    const n = asking.requests.length;
    open.replaceChildren(statusIcon("comment", "status-mark"), String(n));
    open.dataset.count = String(n);
    open.title = `${n} ${n === 1 ? "request" : "requests"} for a part to be added or read again`;
    if (dialog("comments").open) drawRequests();
  }
}
// The composer: what is asked for, and the two ways to start a session.
function compose(repair: LibraryTypeRef | null = null) {
  repairing = repair;
  $("composer-on").textContent = repair ? `Repair ${repair.name}` : `Add to ${library!.name}`;
  $("composer-start").hidden = !asking?.sessions?.t3;
  $("composer-start").title =
    asking?.sessions?.t3 === "worktree"
      ? "A new thread, in a new worktree of the library (Ctrl+Enter)"
      : "A new thread, in the library's folder (Ctrl+Enter)";
  $("composer-copy").title = `A command that starts ${asking?.sessions?.agent || "an agent"} on this request`;
  $("composer-status").textContent = "";
  if (!dialog("comment-composer").open) dialog("comment-composer").showModal();
  $("composer-text").focus();
}
async function start(via: SessionVia) {
  const text = textarea("composer-text").value;
  const answer = await fetch("requests", {
    method: "POST",
    headers: {"Content-Type": "application/json"},
    body: JSON.stringify({text, repair: repairing, via}),
  });
  // What the server answered, as JSON.
  const said = (await answer.json()) as {error?: string; command?: string};
  if (!answer.ok) {
    $("composer-status").textContent = said.error ?? null;
    return;
  }
  if (said.command) await navigator.clipboard?.writeText(said.command).catch(() => {});
  textarea("composer-text").value = "";
  repairing = null;
  dialog("comment-composer").close();
  await requests();
  dialog("comments").show();
  drawRequests();
}
// Every request so far, newest first: what it asks, how its session was
// started, its thread, and its text.
// Drawn only where the server takes requests.
function drawRequests() {
  const made = asking!.requests;
  $("comments-list").replaceChildren(
    ...[...made].reverse().map(request => {
      const item = el("li", undefined, "comment"),
        session = request.session,
        thread = session?.via === "t3" ? session : null;
      item.dataset.state = "sent";
      item.append(
        el("span", undefined, "status-mark"),
        el("span", request.repair ? `Repair ${request.repair.name}` : `Add to ${library!.name}`, "comment-on"),
        el("span", session?.via === "t3" ? "T3" : "Command", "comment-state"),
        el("p", request.text, "comment-text"),
      );
      const actions = el("div", undefined, "comment-actions");
      actions.append(
        thread?.link ? link(thread.thread, thread.link) : el("span", thread?.thread || "", "comment-thread"),
      );
      (actions.lastChild as Element).classList.add("comment-thread");
      actions.append(
        PFUI.button(
          "Remove",
          async () => {
            await fetch(`requests/${request.id}`, {method: "DELETE"});
            await requests();
          },
          "comment-action",
        ),
      );
      item.append(actions);
      return item;
    }),
  );
  if (!made.length) $("comments-list").append(el("li", "No requests yet", "comment-empty"));
}

// --- The bottom bar -----------------------------------------------------------
// Beside each mark, how many types carry it; pressed, the list shows
// only those.
function counts() {
  const tally = {pinmap: 0, read: 0, gap: 0, unread: 0, missing: 0, failed: 0, model: 0, layout: 0, projection: 0};
  for (const file of library!.files) {
    if (file.error) {
      tally.failed++;
      continue;
    }
    for (const type of file.defines) {
      const mark = state(type);
      if (mark) tally[mark]++;
      if (drawingFilter(file, type, "pinmap")) tally.pinmap++;
      if (drawingFilter(file, type, "model")) tally.model++;
      if (drawingFilter(file, type, "layout")) tally.layout++;
      if (drawingFilter(file, type, "projection")) tally.projection++;
    }
  }
  const words: Record<string, string> = {
    read: "with the day their source was read",
    gap: "leaving open a value a type they are under requires",
    unread: "with values their source does not state",
    missing: "bought parts with no datasheet",
    failed: "files that do not read",
    pinmap: "with wired ports and no library symbol",
    model: "with a part number and no usable 3D model",
    layout: "with a part number and no face, footprint or model projection",
    projection: "with a model projection but no authored face or footprint",
  };
  $("state-counts").replaceChildren(
    ...Object.entries(tally).map(([name, n]) => {
      const count = el("button", undefined, "count");
      count.type = "button";
      count.dataset.count = String(n);
      count.setAttribute("aria-pressed", String(only === name));
      count.title = `${n} ${name === "failed" ? "" : "types "}${words[name]}`;
      if (name === "model" || name === "layout") count.append(`${n} no ${name === "model" ? "3D" : "layout"}`);
      else if (name === "projection") count.append(`${n} projection only`);
      else if (name === "pinmap") count.append(`${n} pin maps`);
      else
        count.append(
          square(name),
          n +
            " " +
            (
              {gap: "gaps", unread: "unread", failed: "failed", missing: "no sheet", read: "read"} as Record<
                string,
                string
              >
            )[name],
        );
      count.addEventListener("click", () => {
        filterBy(only === name ? null : name);
      });
      return count;
    }),
  );
}
function freshness(status: Status | null) {
  const [state, said, mark] = !status
    ? ["unavailable", "Not watching", "unavailable"]
    : status.state === "failed"
      ? ["failed", "Does not read", "fail"]
      : ["ready", "Up to date", "ready"];
  const node = $("freshness");
  node.dataset.state = state;
  node.replaceChildren(statusIcon(mark, "status-mark"), said);
  node.title = !status
    ? "The explorer's server is not answering: this is the library as it was last read"
    : status.state === "failed"
      ? String(status.error)
      : "Watching the library: a type changes here as its file is saved";
}

// --- Live -----------------------------------------------------------------
async function load() {
  // Both are JSON the server wrote.
  const [read, text] = (await Promise.all(
    ["library.json", "sources.json"].map(name =>
      fetch(name, {cache: "no-store"}).then(answer => (answer.ok ? answer.json() : null)),
    ),
  )) as [Catalogue | null, typeof sources | null];
  if (!read) throw new Error("Missing compiled catalogue");
  // The drawing and port arrays are shared across every finish and key.
  for (const file of read.files) {
    const makers = new Map(file.defines.filter(t => record(t).profiles).map(t => [t.name, record(t).profiles!]));
    for (const type of file.defines) {
      const row = record(type);
      const v = row.variant;
      if (!v) continue;
      const profile = makers.get(v.factory)?.[v.profile];
      if (!profile) continue;
      row.type = {...profile.type, ...row.type};
      row.aspects = {...profile.aspects, ...row.aspects};
    }
  }
  library = read;
  // A saved link can predate the move from family.star to family/family.star.
  if (selected() && !find()) {
    const [old, name] = selected().split(":");
    const moved = read.files.find(file => file.path === `${old.replace(/\.star$/, "")}/${old}`);
    if (moved?.defines.some(type => type.name === name))
      history.replaceState(null, "", `#${encodeURIComponent(`${moved.path}:${name}`)}`);
  }
  sources = text || {};
  drawings.clear();
  sourceStates.clear();
  document.title = library.name;
  $("library").textContent = library.name;
  $("database").textContent = library.database || "";
  if (!selected()) {
    const all = library.files.flatMap(file => file.defines.map(type => ({file, type})));
    const first = all.find(f => part(f.type).mpn && offered(f, preferredView) && offered(f, "layout")) || all[0];
    if (first) history.replaceState(null, "", `#${encodeURIComponent(key(first.file, first.type))}`);
  }
  counts();
  reveal();
  show();
}
function show() {
  sidebar(library && find());
  draw();
}
async function poll() {
  try {
    // JSON the server wrote.
    const status = (await (await fetch("library-status.json", {cache: "no-store"})).json()) as Status;
    freshness(status);
    if (status.state === "failed") {
      if (!library) note("Library build failed", status.error || "Check the library source.");
    } else if (status.version !== version) {
      await load();
      version = status.version;
    }
  } catch (_) {
    freshness(null);
  } finally {
    setTimeout(poll, 1000);
  }
}
function begin() {
  framing = PFUI.framed($("components"));
  const fileInput = $("picture-input") as HTMLInputElement;
  $("picture-add").onclick = () => fileInput.click();
  fileInput.onchange = () => {
    if (fileInput.files) attachPictures(fileInput.files);
    fileInput.value = "";
  };
  $("picture-choice").onchange = () => {
    picture = ($("picture-choice") as HTMLSelectElement).value;
    draw();
  };
  const drawing = $("components").parentElement!;
  drawing.addEventListener("dragover", event => {
    if (view === "pictures") event.preventDefault();
  });
  drawing.addEventListener("drop", event => {
    if (view !== "pictures" || !event.dataTransfer) return;
    event.preventDefault();
    attachPictures(event.dataTransfer.files);
  });
  document.addEventListener("paste", event => {
    if (
      view !== "pictures" ||
      !event.clipboardData?.files.length ||
      (event.target instanceof HTMLElement && event.target.closest("input,textarea,dialog"))
    )
      return;
    event.preventDefault();
    attachPictures(event.clipboardData.files);
  });
  const search = $("filter") as HTMLInputElement;
  search.value = new URL(location.href).searchParams.get("q") || "";
  search.addEventListener("input", () => {
    closedGroups.clear();
    list();
    $("list").scrollTop = 0;
  });
  $("filter").addEventListener("keydown", event => {
    if (event.key === "Enter")
      (
        document.querySelector<HTMLButtonElement>("#list .type[data-kind=component]") ||
        document.querySelector<HTMLButtonElement>("#list .variant-group[aria-expanded=false], #list .type")
      )?.click();
  });
  $("reset-filters").addEventListener("click", resetFilters);
  $("availability").addEventListener("change", () => filterBy(($("availability") as HTMLSelectElement).value || null));
  addEventListener("hashchange", () => {
    $("picture-status").textContent = "";
    reveal(false);
    show();
  });
  $("theme").addEventListener("click", () => {
    const light = document.documentElement.dataset.theme !== "light";
    document.documentElement.dataset.theme = light ? "light" : "dark";
    keep("pf-theme", light ? "light" : "dark");
    if (view !== "scene") draw();
  });
  $("zoom-in").addEventListener("click", () => (view === "scene" ? PFScene.zoomBy(1 / 1.25) : framing!.zoom(1 / 1.25)));
  $("zoom-out").addEventListener("click", () => (view === "scene" ? PFScene.zoomBy(1.25) : framing!.zoom(1.25)));
  $("fit").addEventListener("click", () => (view === "scene" ? PFScene.fit() : framing!.fit()));
  PFUI.sizeBy($("sidebar-edge"), {
    key: "pf-sidebar-width",
    property: "--sidebar-width",
    axis: "x",
    sign: -1,
    size: () => $("inspector").getBoundingClientRect().width,
    limits: () => [280, window.innerWidth - 640],
  });
  PFUI.sizeBy($("catalogue-edge"), {
    key: "pf-catalogue-width",
    property: "--catalogue-width",
    axis: "x",
    sign: 1,
    size: () => $("catalogue-edge").parentElement!.getBoundingClientRect().width,
    limits: () => [200, window.innerWidth - 700],
  });
  // Add is the catalogue's: a part is added to the library it lists.
  $("count").after(
    Object.assign(
      icon("plus", "Ask for a part to be added", () => compose()),
      {id: "add", hidden: true},
    ),
  );
  $("composer-start").addEventListener("click", () => start("t3"));
  $("composer-copy").addEventListener("click", () => start("command"));
  $("composer-cancel").addEventListener("click", () => {
    dialog("comment-composer").close();
    repairing = null;
  });
  $("composer-text").addEventListener("keydown", event => {
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      start(asking?.sessions?.t3 ? "t3" : "command");
    }
  });
  $("requests-open").addEventListener("click", () => {
    if (dialog("comments").open) dialog("comments").close();
    else {
      dialog("comments").show();
      drawRequests();
    }
  });
  $("comments-close").addEventListener("click", () => dialog("comments").close());
  requests().then(() => {
    if (library) sidebar(find());
  });
  fetch("editor", {cache: "no-store"})
    .then(answer => (answer.ok ? answer.json() : null))
    .then(said => {
      editor = said;
      if (library) sidebar(find());
    })
    .catch(() => {});
  PFSource.start({
    get view() {
      return view;
    },
    redraw: draw,
  });
  poll();
}

begin();
