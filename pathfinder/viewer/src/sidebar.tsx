/* The sidebar: the selected thing, and only that.
 *
 * The identity shows the name and any details the selection supplies.
 * The space it leaves goes to the tabs. They appear in the same
 * order for every part and module: Pinout (IO for a module), Channels,
 * Power (where calculated), About, Findings; a tab with nothing in it is dimmed and keeps its place.
 * And at the foot the view, Layout and 3D, at the height the reader gave it:
 * a part with nothing to draw shows the empty frame. What a selection lacks
 * is said by dimming and emptiness, never by a sentence.
 *
 * Two kinds of table, and which one a selection gets depends only on what
 * it is. A thing with pins, a part or a module, gets its pinout: one table
 * in the selected domain, Pin · Signal · Via · To · Net · Description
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
 * the drawing. Each zone reads the state and draws itself again when what
 * it read changes; a row and a chip read what is followed themselves, so
 * following something marks rows without drawing the tables again.
 */
import {computed, effect, untracked, type Signal as State} from "@preact/signals";
import {type ComponentChildren, Fragment, type JSX, render} from "preact";
import {useLayoutEffect, useRef} from "preact/hooks";
import * as PFBoard from "./board.ts";
import * as PFComments from "./comments.tsx";
import {ctx} from "./context.ts";
import {type CrossSection, drawCrossSection} from "./cross-section.ts";
import type {
  BoardLayout,
  Channel,
  Connection,
  ConnectionEnd,
  Finding,
  Harness,
  Instance,
  JsonValue,
  Port,
  Route,
  SceneItem,
  Signal,
} from "./design.gen.ts";
import {drawPhysical} from "./inspector.ts";
import * as PF from "./model.ts";
import * as PFPanel from "./panel.ts";
import {powerTab} from "./power.tsx";
import {Fullscreen, Icon} from "./pictures.tsx";
import * as PFScene from "./scene.ts";
import * as PFSource from "./source.tsx";
import * as S from "./state.ts";
import * as Edges from "./edges.ts";
import * as Tabs from "./tabs.ts";
// The SDK's toggles the side is chosen with are defined before they render.
import "./elements.ts";
import type {ValueChangeEvent} from "./elements.ts";
import {$, activate, domainLabel, type Framing, framed, type ViewBox, localName, quantity, svg} from "./ui.ts";
import * as PFValidation from "./validation.ts";

const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);
const FIRST = S.FIRST_TAB;
// A JSON object as the build writes one, read key by key.
type JsonObject = {[key in string]?: JsonValue};
const objectOf = (value: JsonValue | undefined): JsonObject =>
  value && typeof value === "object" && !Array.isArray(value) ? value : {};
const present = <T,>(value: T | null | undefined): value is T => value !== null && value !== undefined;
// A set or a map signal with one entry put in, taken out or set.
function toggle(state: State<ReadonlySet<string>>, key: string) {
  const next = new Set(state.value);
  if (!next.delete(key)) next.add(key);
  state.value = next;
}
// Domain and connector side are shared. Cable ends belong to one part.
function chooseFace(path: string, face: Face) {
  if (face.domain) S.domain.value = face.domain;
  else if (face.side) S.partSide.value = face.side;
  else S.faceChosen.value = new Map(S.faceChosen.value).set(path, face.id);
}
function chooseSolid(path: string, solid: string) {
  S.solidChosen.value = new Map(S.solidChosen.value).set(path, solid);
}

// --- What the selection is --------------------------------------------------
// The kind of thing a selection is, read from what the build recorded.
function kindOf(idx: PF.Index, path: string, kind: string = "instances") {
  if (kind === "connections") return idx.connections.has(path) ? "connection" : null;
  if (kind === "nets") return idx.nets.has(path) ? "net" : null;
  const record = idx.instances.get(path);
  if (!record) return null;
  if (idx.cables.has(path)) return "cable";
  return record.kind === "module" ? "module" : "component";
}
// What the sidebar reads of a type in the build's types table: what the
// standard library writes there beside what the model reads of it.
interface TypeFacts {
  doc?: JsonValue;
  datasheet?: JsonValue;
  port_order?: string[];
  ports?: Record<string, {doc?: string} | undefined>;
  circuits?: Record<string, {role?: string; interface?: string; fields?: [string, string][]}>;
}
// The types table is JSON the build copies from the sheets' libraries.
const typeFacts = (idx: PF.Index, type: string | undefined): TypeFacts =>
  objectOf(idx.design.types?.[String(type)]) as TypeFacts;

// --- Small builders ----------------------------------------------------------
// A path as read from where the drawing is: below the scope, from the
// scope; elsewhere, from the sheet's root, whose name every path repeats.
const relative = (path: string, scope: string) =>
  path.startsWith(`${scope}/`)
    ? path.slice(scope.length + 1)
    : path.includes("/")
      ? path.slice(path.indexOf("/") + 1)
      : path;
// A piece of a table's cell: words, or something drawn with the words it
// reads as and the room it takes as a row's name, in characters: what
// follows a name in its cell, a contact's side or a group's field, stands
// a little off it.
type Piece = string | {node: JSX.Element; text: string; chars: number};
type Cell = Piece | Piece[] | null | undefined;
const drawn = (node: JSX.Element, text: string, parts = 0): Piece => ({
  node,
  text,
  chars: text.length + (parts > 1 ? 1.5 : 0),
});
const piecesOf = (cell: Cell): Piece[] =>
  (cell === null || cell === undefined ? [] : Array.isArray(cell) ? cell : [cell]).filter(piece => piece !== "");
const textOf = (cell: Cell) =>
  piecesOf(cell)
    .map(piece => (typeof piece === "string" ? piece : piece.text))
    .join("");
const charsOf = (cell: Cell) =>
  piecesOf(cell).reduce((sum, piece) => sum + (typeof piece === "string" ? piece.length : piece.chars), 0);
const nodesOf = (cell: Cell) => piecesOf(cell).map(piece => (typeof piece === "string" ? piece : piece.node));
const joined = (parts: Piece[]): Piece[] => parts.flatMap((part, n) => (n ? [", ", part] : [part]));

// A link names a thing and is the only control in a table that navigates.
// In a row on a node it carries that node along: the thing it names is
// selected, and the node stays highlighted.
function link(path: string, label = relative(path, S.scope.value), net: string | null = null): Piece {
  const open = (event: MouseEvent) => {
    event.stopPropagation();
    ctx.select("instances", path, net);
  };
  return drawn(
    <button class="link" type="button" data-select={path} onClick={open}>
      {label}
    </button>,
    label,
  );
}
// A path as read from a module: from where the two part ways, so a part
// in the module is its name, and one further off its module too.
function readFrom(path: string, module: string) {
  const a = path.split("/"),
    b = module.split("/");
  let n = 0;
  while (n < a.length - 1 && n < b.length && a[n] === b[n]) n++;
  return a.slice(n).join("/");
}
// A port named the way a reader finds it: its part and its port. Read
// from a module, a port is named as its part marks it: a contact by its
// name, `face.1` as 1 where no other pin is a 1. Following it opens the
// face of the part that port is on, in its drawing and its table.
function portLink(idx: PF.Index, id: string, net: string | null = null, from: string | null = null): Piece {
  const port = idx.ports.get(id);
  if (!port) return drawn(<span>{id}</span>, id);
  const label = `${from ? readFrom(port.instance, from) : relative(port.instance, S.scope.value)}.${from ? markOf(idx, port) : port.name}`;
  const open = (event: MouseEvent) => {
    event.stopPropagation();
    const face = facesOf(idx, idx.instances.get(port.instance))?.find(one => one.ports.some(p => p.id === id));
    if (face) chooseFace(port.instance, face);
    ctx.select("instances", port.instance);
    if (net && !S.traceOpen.value) ctx.followPort(port.net, [id]);
  };
  return drawn(
    <button class="link" type="button" data-select={port.instance} data-port={id} onClick={open}>
      {label}
    </button>,
    label,
  );
}
// A net by its name, as a link to the net.
function netLink(net: string, label = ctx.netLabel(net)): Piece {
  const open = (event: MouseEvent) => {
    event.stopPropagation();
    ctx.select("nets", net, net);
  };
  return drawn(
    <button class="link net-link" type="button" data-net={net} title={net} onClick={open}>
      {label}
    </button>,
    label,
  );
}
const ioOf = (at: ConnectionEnd | undefined) => (at && typeof at === "object" && "io" in at ? at.io : undefined);
// Where one end of a connection is: the ports it lands on, else the io it
// names, else free.
function endCell(
  idx: PF.Index,
  one: PF.IndexedConductor | undefined,
  end: PF.End,
  net: string | null,
  from: string | null = null,
): Cell {
  const at = one?.[end];
  if (at?.lands?.length) return joined(at.lands.map(id => portLink(idx, id, net, from)));
  const io = ioOf(at?.at);
  if (one && io) {
    const text = `${from ? readFrom(one.owner, from) : relative(one.owner, S.scope.value)}.${io}`;
    return drawn(<span class="io-end">{text}</span>, text);
  }
  return at?.at === "free" ? drawn(<span class="free-end">free</span>, "free") : "";
}
// Whether a row is on what is followed: where a signal is followed, the
// row that carries it; where one wire is, that wire's row; else a row on
// the followed node.
function lit(net: string | null | undefined, connection: string | undefined, signal: string | undefined) {
  const {kind, followed, connections, nets} = ctx.highlight;
  if (kind === "signals") return !!signal && signal === followed;
  if (connection && connections.has(connection)) return true;
  return !!net && nets.has(net);
}

// --- Tables --------------------------------------------------------------------
// A table of the sidebar: one line per row, never wrapped, its columns
// keyed so the sidebar's width says which of them show (the stylesheet
// holds the order of importance). Each column is `[key, heading]`. Rows
// come in sections: a section with a `bar` is a group under it, its rows
// tied by a rail, and the group closes from its bar. A row on a node
// highlights that node when clicked anywhere but on a control.
type Column = readonly [key: string, heading: string];
interface Row {
  cells: Record<string, Cell>;
  // What the row is of, as its data attributes say it.
  data?: {portId?: string; connection?: string; unbuilt?: "true"; io?: string; member?: string; channel?: string};
  net?: string | null;
  signal?: string;
  domain?: string;
  className?: string;
  // The lines under the row: a node's other signals, opened.
  after?: Also[];
}
// A signal a row carries, and the field of it this is.
type Carry = {signal: Signal; field: string};
interface Also {
  key: string;
  carried: Carry[];
}
// A group a type states, a circuit or a channel, or an io that is an
// interface: its bar, and its rows under it.
interface Group {
  key: string;
  state: string;
  title: string;
  iface?: string;
  signal?: Signal | null;
  free: boolean;
  rows: Row[];
}
interface Section {
  bar?: Group;
  rows: Row[];
}
// The longest name a table's first column may be made wide enough for, in
// characters; a longer one ends in an ellipsis like any other value.
const NAME_FITS = 18;
function Grid({
  columns,
  sections,
  class: className = "",
  domain,
  face,
}: {
  columns: readonly Column[];
  sections: Section[];
  class?: string;
  domain?: string;
  // The face of its part the table lists, where it lists one.
  face?: string;
}) {
  // The first column names the row, a pin or an io, and a name is the one
  // value that is not cut: the column is as wide as the longest of the
  // table's names, the mono face making a character one `ch`.
  const first = columns[0][0];
  const names = sections.flatMap(section => section.rows.map(row => charsOf(row.cells[first])));
  const closed = S.groupsClosed.value;
  return (
    <table
      class={`pin-table grid ${className}`}
      style={{"--name": `${Math.min(NAME_FITS, Math.max(0, ...names)) + 0.5}ch`}}
      // biome-ignore lint/a11y/noRedundantRoles: the stylesheet lays a table out as blocks and grids, which drops the roles its elements have
      role="table"
      data-domain={domain}
      data-face={face}
    >
      <thead>
        {/* biome-ignore lint/a11y/noRedundantRoles: the stylesheet lays a table out as blocks and grids, which drops the roles its elements have */}
        <tr role="row">
          {columns.map(([key, name]) => (
            // The via column's heading names a column of marks and goes
            // with the names beside them.
            // biome-ignore lint/a11y/noRedundantRoles: the stylesheet lays a table out as blocks and grids, which drops the roles its elements have
            <th key={key} scope="col" data-col={key} data-column={name} role="columnheader">
              {key === "via" ? <span class="via-name">{name}</span> : name}
            </th>
          ))}
        </tr>
      </thead>
      {sections.map(section => {
        const shut = !!section.bar && closed.has(section.bar.state);
        return (
          <tbody
            key={section.bar?.key}
            // biome-ignore lint/a11y/noRedundantRoles: the stylesheet lays a table out as blocks and grids, which drops the roles its elements have
            role="rowgroup"
            class={section.bar ? (shut ? "group closed" : "group") : undefined}
            data-group={section.bar?.key}
          >
            {section.bar ? <GroupBar group={section.bar} shut={shut} span={columns.length} /> : null}
            {shut
              ? null
              : section.rows.map(row => (
                  <Fragment>
                    <GridRow row={row} columns={columns} grouped={!!section.bar} />
                    {(row.after || []).map(also => (
                      <tr key={also.key} class="also" data-also={also.key}>
                        <td>
                          {also.carried.map(one => (
                            <Chip signal={one.signal} field={one.field} />
                          ))}
                        </td>
                      </tr>
                    ))}
                  </Fragment>
                ))}
          </tbody>
        );
      })}
    </table>
  );
}
// One row: each cell holds what it was given, and the whole of what a
// cell holds is its hover text, as a cell never wraps and may be cut
// short. A pin row follows the connections at that pin.
function GridRow({row, columns, grouped}: {row: Row; columns: readonly Column[]; grouped: boolean}) {
  const {net, signal, data = {}} = row;
  const marked = !!(net || signal) && lit(net, data.connection, signal);
  const classes = new Set((row.className || "").split(" ").filter(Boolean));
  if (grouped) classes.add("in");
  if (marked) classes.add("highlight");
  if (net) classes.add("net-row");
  const follow = net
    ? () => {
        if (data.portId && !S.traceOpen.value) ctx.followPort(net, [data.portId]);
        else ctx.followNet(net);
      }
    : undefined;
  const keys = (event: KeyboardEvent) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      follow?.();
    }
  };
  return (
    <tr
      // biome-ignore lint/a11y/noRedundantRoles: the stylesheet lays a table out as blocks and grids, which drops the roles its elements have
      role="row"
      class={classes.size ? [...classes].join(" ") : undefined}
      data-port-id={data.portId}
      data-connection={data.connection}
      data-unbuilt={data.unbuilt}
      data-io={data.io}
      data-member={data.member}
      data-channel={data.channel}
      data-net={net || undefined}
      data-signal={signal || undefined}
      tabIndex={follow ? 0 : undefined}
      onClick={follow}
      onKeyDown={follow ? keys : undefined}
    >
      {columns.map(([key, name]) => {
        const cell = row.cells[key],
          text = textOf(cell);
        return (
          // biome-ignore lint/a11y/noRedundantRoles: the stylesheet lays a table out as blocks and grids, which drops the roles its elements have
          <td key={key} data-col={key} data-column={name} role="cell" title={text || undefined}>
            {nodesOf(cell)}
          </td>
        );
      })}
    </tr>
  );
}

// --- Marks ---------------------------------------------------------------------
// What is at a pin, drawn: a line in the wire's colours with its
// designator and colour code; two short bars face to face, a mate; a
// thick line in the fluidic colour, a pipe, or in the network's, a cord;
// a dashed line in the warning
// colour, a net that says the pin goes somewhere where nothing is built;
// a cross, NotConnected(). Where nothing was stated nothing is drawn.
interface Via {
  kind: "wire" | "pipe" | "cord" | "mate" | "open" | "nc";
  connection?: string;
  inks?: string[];
  code?: string;
}
const VIA_SAYS: Record<Via["kind"], string> = {
  wire: "conductor",
  pipe: "pipe",
  cord: "cord",
  mate: "mate",
  open: "net, nothing built",
  nc: "NotConnected()",
};
function viaMark(via: Via): Piece {
  const line = (stroke: string, dashes?: string) => (
    <path d="M1 6 H27" stroke={stroke} stroke-width={2} fill="none" stroke-dasharray={dashes} />
  );
  const inks = via.inks?.length ? via.inks : ["var(--wire-unknown)"];
  const strokes =
    via.kind === "wire" ? (
      [line(inks[0]), inks[1] ? line(inks[1], "4 4") : null]
    ) : via.kind === "pipe" ? (
      <path d="M1 6 H27" stroke="var(--fluidic)" stroke-width={4} fill="none" />
    ) : via.kind === "cord" ? (
      <path d="M1 6 H27" stroke="var(--network)" stroke-width={3} fill="none" />
    ) : via.kind === "open" ? (
      line("var(--warn)", "3 3")
    ) : via.kind === "mate" ? (
      <path d="M1 6 H11 M11 1.5 V10.5 M17 1.5 V10.5 M17 6 H27" stroke="var(--ink)" stroke-width={1.6} fill="none" />
    ) : (
      <path d="M9.5 1.5 L18.5 10.5 M18.5 1.5 L9.5 10.5" stroke="var(--ink)" stroke-width={1.6} fill="none" />
    );
  return drawn(
    <svg viewBox="0 0 28 12" class="via-mark" aria-label={VIA_SAYS[via.kind]} data-via={via.kind}>
      {strokes}
    </svg>,
    "",
    via.kind === "wire" && inks[1] ? 2 : 1,
  );
}
// What builds a connection, as a mark: a conductor in its colours, a
// pipe, a cord, or a mate.
function viaOf(idx: PF.Index, id: string): Via {
  const one = idx.conductors.get(id) || idx.connections.get(id);
  if (one?.by === "mate") return {kind: "mate", connection: id};
  if (one?.by === "pipe") return {kind: "pipe", connection: id};
  if (one?.by === "cord") return {kind: "cord", connection: id};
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
function viaCell(idx: PF.Index, via: Via | null): Cell {
  if (!via) return null;
  const parts = [viaMark(via)],
    id = via.connection;
  if (id && via.kind !== "mate") {
    const net = idx.connections.get(id)?.net || null,
      name = PF.connectionName(idx, id);
    const open = (event: MouseEvent) => {
      event.stopPropagation();
      ctx.select("connections", id, net);
    };
    parts.push(
      drawn(
        <span class="via-name">
          <button class="link connection-link" type="button" data-connection={id} title={id} onClick={open}>
            {name}
          </button>
          {via.code ? [" ", <span class="via-code">{via.code}</span>] : null}
        </span>,
        via.code ? `${name} ${via.code}` : name,
        via.code ? 2 : 1,
      ),
    );
  }
  return parts;
}
// A signal, as a chip: its name, then the field of it this is. Pressed,
// it follows the whole signal and selects the part that states it.
function Chip({signal, field = ""}: {signal: Signal; field?: string}) {
  const {kind, followed} = ctx.highlight;
  const follow = (event: MouseEvent) => {
    event.stopPropagation();
    ctx.followSignal(signal.id);
  };
  return (
    <button
      class={kind === "signals" && followed === signal.id ? "sig on" : "sig"}
      type="button"
      data-signal={signal.id}
      onClick={follow}
    >
      {signal.name}
      {field ? <i>{field}</i> : null}
    </button>
  );
}
const chip = (signal: Signal, field = ""): Piece => drawn(<Chip signal={signal} field={field} />, signal.name + field);
// The signal cell of a pin or a connection: the signal it carries, and
// where its node has others, their count, which opens into their chips
// on a line of their own under the row.
function signalCell(
  idx: PF.Index,
  {carried, net, key}: {carried: Carry | null; net: string | null | undefined; key: string},
): {cell: Piece | null; after: Also[]} {
  const on = net ? PF.signalsOnNode(idx, net) : [];
  const others = on.filter(one => one.signal.id !== carried?.signal.id);
  const parts: JSX.Element[] = [],
    after: Also[] = [];
  let text = "";
  if (carried) {
    parts.push(<Chip signal={carried.signal} field={carried.field} />);
    text += carried.signal.name + carried.field;
  }
  if (others.length) {
    const open = S.signalsListed.value.has(key),
      said = open ? "−" : `+${others.length}`;
    const more = (event: MouseEvent) => {
      event.stopPropagation();
      toggle(S.signalsListed, key);
    };
    parts.push(
      <button class="more" type="button" aria-expanded={open ? "true" : "false"} onClick={more}>
        {said}
      </button>,
    );
    text += said;
    if (open) after.push({key, carried: [...(carried ? [carried] : []), ...others]});
  }
  return {cell: parts.length ? drawn(<span class="sigs">{parts}</span>, text, parts.length) : null, after};
}
// A number of things, by the word for one.
const count = (n: number, word: string | null) => `${n} ${word}${n === 1 ? "" : "s"}`;

// The route a conductor takes on its harness's formboard, as the build
// derived it, with its sections in order from end a.
function routeOf(idx: PF.Index, id: string): {harness: Harness; route: Route} | null {
  for (const harness of idx.harnesses.values())
    for (const route of harness.routes || []) if ((route.conductors || []).includes(id)) return {harness, route};
  return null;
}
// A part's ports in its type's order.
function portsOf(idx: PF.Index, record: Instance) {
  const order = typeFacts(idx, record.type).port_order || [];
  return [...(idx.instancePorts.get(record.path) || [])].sort((a, b) => {
    const x = order.indexOf(a.name),
      y = order.indexOf(b.name);
    return (x < 0 ? Infinity : x) - (y < 0 ? Infinity : y) || a.name.localeCompare(b.name, undefined, {numeric: true});
  });
}
// One face of a part: a picture and a table.
interface Face {
  id: string;
  label: string;
  mating?: boolean;
  domain?: PF.Domain;
  view: PF.ViewDef | null;
  ports: Port[];
  // Which side of the part the face is, where its faces are its sides:
  // the kind of its view, `mating-face` or `wire-entry`.
  side?: string;
}
// The faces of a part: one per physical view where its type states more
// than one with the ports each shows (a mating face first, as it is made;
// a port no view shows is on each), else one per domain where its ports
// are in two. Null for a part with one face. Views each of a different
// kind are the part's sides, one part seen from each, a connector's
// mating face and its wire entry; two views of one kind are two ends, a
// moulded cable's two mating faces, and are no sides.
function facesOf(idx: PF.Index, record: Instance | undefined): Face[] | null {
  if (record?.kind !== "component") return null;
  const ports = portsOf(idx, record);
  const views = PF.views(idx, record.path).filter(
    (view): view is PF.ViewDef => !view.missing && !!(view.regions || []).length,
  );
  if (views.length > 1) {
    const kinds = new Set(views.map(view => view.kind || ""));
    const sided = !kinds.has("") && kinds.size === views.length;
    const faces: Face[] = views.map(view => {
      const shows = new Set((view.regions || []).map(region => region.port));
      return {
        id: view.id,
        label: view.label || view.id,
        mating: view.kind === "mating-face",
        view,
        ports: ports.filter(port => shows.has(port.name)),
        side: sided ? view.kind : undefined,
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
  const drawnViews = PF.views(idx, record.path).filter((one): one is PF.ViewDef => !one.missing);
  const reaches = (view: PF.ViewDef, domain: string) =>
    !(view.regions || []).length ||
    (view.regions || []).some(region => ports.some(port => port.name === region.port && port.domain === domain));
  return domains.map(domain => ({
    id: domain,
    label: domainLabel(domain),
    domain,
    view: drawnViews.find(view => reaches(view, domain)) || null,
    ports: ports.filter(port => port.domain === domain),
  }));
}
// A part follows the toolbar domain, the shared connector side, or
// the last physical end chosen on this particular part.
function faceShown(faces: Face[] | null, path: string): Face | null {
  if (!faces) return null;
  if (faces[0].domain) return faces.find(one => one.domain === S.shownDomain.value) || faces[0];
  const chosen = faces[0].side ? faces.find(one => one.side === S.partSide.value) : null;
  return chosen || faces.find(one => one.id === S.faceChosen.value.get(path)) || faces[0];
}

// --- Zone 1: Identity --------------------------------------------------------
// The name, then the type, location and purpose when supplied.
interface Lines {
  name?: string;
  type?: string;
  where?: string;
  purpose?: string;
}
const LINES = ["type", "where", "purpose"] as const;
function LocatePart() {
  const part = S.selected.value;
  if (part.kind !== "instances" || (S.view.value !== "schematic" && S.view.value !== "layout")) return null;
  const name = localName(part.id);
  if (S.drawnPart.value === part.id)
    return <Icon name="locate" label={`Locate ${name} on drawing`} onClick={ctx.locate} />;
  const record = ctx.merged.instances.get(part.id);
  const sheet = PF.sheetOf(record);
  if (record?.kind !== "component" || !sheet || PF.aspects(ctx.merged.instances.get(sheet))["pf.location"]) return null;
  if (S.view.value === "schematic" && sheet === S.scope.value) {
    const domains = PF.instanceDomains(ctx.merged, part.id);
    if (!domains.length || domains.includes(S.shownDomain.value)) return null;
  }
  return <Icon name="locate" label={`Locate ${name} in ${sheet} schematic`} onClick={ctx.locateOnSheet} />;
}
function Identity() {
  const one = shown.value;
  if (!one) return null;
  const {lines} = one;
  return (
    <>
      {/* The name line is a row: the name, and at its right end the
          controls on what it names, which keep their places. */}
      <div class="identity-name" data-line="name" title={lines.name || undefined}>
        <span class="identity-title">{lines.name || ""}</span>
        <span class="identity-actions">
          <LocatePart />
          {one.module ? <FrameToggle record={one.module} /> : null}
          <PFSource.SourceAction />
          <PFComments.CommentAction />
        </span>
      </div>
      {LINES.map(line => (
        <div key={line} class="identity-line" data-line={line} title={lines[line] || undefined}>
          {lines[line] || ""}
        </div>
      ))}
    </>
  );
}
// Where a thing is: the modules above it, as a path is read.
const where = (path: string | null | undefined) => (path || "").split("/").filter(Boolean).join(" / ");
const facts = (...values: (string | null | undefined)[]) => values.filter(Boolean).join(" · ");
// What a thing is: its kind, then the product or the sheet it is, as a
// reader orders or opens it. A part is its maker and part number (else
// its model or series); a module the sheet that makes it.
function typeLine(record: Instance, kind = PF.identity(record).type) {
  if (record.kind === "module")
    return facts(
      kind,
      PF.aspects(record)["pf.location"] ? record.type?.replace(/\.star$/, ".layout.star") : record.type,
    );
  const part = PF.aspects(record).part || {};
  const product = [part.mpn, part.model, part.designation, part.series].find(
    value => typeof value === "string" && value,
  );
  return facts(kind, [part.manufacturer, product].filter(Boolean).join(" "));
}
// A module drawn on this Schematic opens or closes in place from its
// name line too, as its box's toggle does. It is the leftmost control,
// as it is there only on a Schematic: the others stay put.
function FrameToggle({record}: {record: Instance}) {
  const scope = S.scope.value;
  if (
    PF.aspects(record)["pf.location"] ||
    S.view.value !== "schematic" ||
    record.path === scope ||
    !PF.within(record.path, scope)
  )
    return null;
  const open = ctx.drawnOpen(record.path);
  return (
    <Icon
      name={open ? "collapse" : "expand"}
      label={`${open ? "Close" : "Open"} ${localName(record.path)} in place on this sheet`}
      class="identity-frame"
      data-frame-toggle={record.path}
      data-frame-open={String(open)}
      onClick={() => ctx.toggleFrame(record.path)}
    />
  );
}
// A value as the sheet gave it: a colour by its code, a quantity with its
// unit. A structure is not a value, and is read in its own tab.
function valueText(key: string, value: JsonValue | undefined) {
  if (key === "colour" && typeof value === "string") {
    const colour = PF.wireColour(value);
    return colour.colours.length ? colour.label : value;
  }
  return (
    quantity(value) ||
    (typeof value === "string" || typeof value === "number" || typeof value === "boolean" ? String(value) : null)
  );
}
type Fact = readonly [key: string, value: string];
// An instance's own attribute values, key beside value. Its purpose has
// its own line in the identity.
const attributeRows = (record: {attributes?: JsonObject} | undefined): Fact[] =>
  Object.entries(record?.attributes || {})
    .filter(([key]) => key !== "purpose")
    .map(([key, value]) => [key, valueText(key, value)] as const)
    .filter((row): row is Fact => row[1] !== null);

// --- Zone 3: The view ----------------------------------------------------------
// Layout and 3D, always there, at the height the reader gave the zone, so
// nothing above it moves between selections. Layout draws the face of a
// part shown now. A part with sides, a connector's mating face and its
// wire entry, is shown from one side at a time, chosen once in the bar
// between the table and the drawing: the drawing is that side, the wire
// entry the mating face mirrored, and the Pinout table lists that side's
// pins with what is at each. The side is the reader's and carries to the
// next part, as Layout or 3D does. A part with ports in several domains follows
// the toolbar. A moulded cable chooses its end by a stack of chips in
// the frame's corner, which changes the drawing alone. A part placed
// on a board is drawn as it is placed, its footprint alone, and a board as
// it is laid out, each by what draws the board in the main view; each pad
// is the pin it is, as a connector's cavity is. 3D draws the part's own
// model, or the board's scene, by what draws the main 3D view. A view
// with nothing to draw is an empty frame, and its tab is dimmed. The
// reader frames the drawing: the wheel zooms about the pointer, a drag
// pans (turns, in 3D), and Fit shows the whole of it again. A different
// face opens whole; the same face redrawn keeps its framing. A part with
// parts fitted to it, a scope in its printed tray, is drawn in 3D whole,
// or by chips in the corner its own model alone or each fitted part
// alone, each with its size dimensioned over it. A module other than a
// board has no view here: the main view draws it, whole.
const VIEWS = [
  ["layout", "Layout"],
  ["3d", "3D"],
] as const;
// What is laid out on a board: the board itself, or a part placed on it.
interface Laid {
  board: BoardLayout;
  footprint: unknown;
}
// What the picture calls of the board's drawing, which board.ts draws
// untyped: a pad hook is told each pad drawn, and a drawing answers the
// box it fills.
type PadHook = (element: SVGElement, one: {pad: {port?: string}}) => void;
// What a part's 3D can show: all of it, its own model, or a part fitted
// to it, each by the items that are it.
interface Solid {
  id: string;
  label: string;
  items: SceneItem[];
}
function solidsOf(record: Instance, items: SceneItem[]): Solid[] {
  const roles = [...new Set(items.map(item => item.fitted).filter((role): role is string => !!role))];
  if (!roles.length) return [];
  const part = (record.aspects?.part || {}) as Record<string, unknown>;
  const own = typeof part.mpn === "string" ? part.mpn : localName(record.path);
  return [
    {id: "all", label: "all", items},
    {id: "own", label: own, items: items.filter(item => !item.fitted)},
    ...roles.map(role => ({id: `fitted:${role}`, label: role, items: items.filter(item => item.fitted === role)})),
  ];
}
const Board = PFBoard as unknown as {
  placed(idx: PF.Index, path: string): Laid | null;
  drawPart(root: SVGSVGElement, board: BoardLayout, footprint: unknown, options: {pad: PadHook}): ViewBox;
  drawBoard(root: SVGSVGElement, board: BoardLayout, options: {pad: PadHook}): ViewBox;
};
// What the zone shows for the selection: the faces of a part and the one
// shown, what each view has, and what is drawn now.
const picture = computed(() => {
  const record = shown.value?.picture.record ?? null,
    views = shown.value?.picture.views ?? true;
  const path = record?.path ?? null,
    idx = ctx.snapshotFor("instances", path ?? "");
  const board = path ? idx.boards.get(path) : undefined;
  const laid: Laid | null = !path ? null : board ? {board, footprint: null} : Board.placed(idx, path);
  // The sides are the part's, chosen whatever the zone draws; other faces
  // are its drawing's.
  const all = record && views ? facesOf(idx, record) : null;
  const sides = all?.[0].side ? all : null;
  const faces = all && !laid ? all : null;
  const face = record ? faceShown(faces, record.path) : null;
  const available = path && views ? PF.views(idx, path).filter((view): view is PF.ViewDef => !view.missing) : [];
  const chosen = face ? face.view : available[0] || null;
  const own = path ? PFScene.ownScene(idx, path) : null;
  const solids = own && record ? solidsOf(record, own.items) : [];
  const solid = solids.find(one => one.id === S.solidChosen.value.get(path ?? "")) || solids[0] || null;
  const cut = shown.value?.picture.cut;
  const has = {layout: !!cut || !!laid || available.length > 0, "3d": !!own};
  const shows = S.pictureShows.value;
  return {
    path,
    idx,
    sides,
    faces,
    face,
    solids,
    solid,
    has,
    shows,
    hidden: (!!record && !views && !board) || (!!face?.domain && !chosen && !own),
    cut: shows === "layout" ? cut : null,
    laid: shows === "layout" ? laid : null,
    view: shows === "layout" && !laid ? chosen : null,
    model:
      shows === "3d" && own
        ? {scene: own.scene, items: solid ? solid.items : own.items, key: `${path}|${solid?.id ?? ""}`}
        : null,
  };
});
type Picture = typeof picture.value;
// The zone's 3D view: one, kept from one selection to the next, made the
// first time a model is shown.
let solidView: ReturnType<typeof PFScene.viewport> | null = null;
// The dimensions over it, drawn again with every frame.
let dimensions: SVGSVGElement | null = null;
function solidZone() {
  if (!solidView) {
    const canvas = document.createElement("canvas");
    canvas.className = "picture-solid";
    canvas.id = "picture-solid";
    canvas.tabIndex = 0;
    dimensions = svg("svg", {id: "picture-dimensions", "aria-hidden": "true"}) as SVGSVGElement;
    solidView = PFScene.viewport(canvas, {drawn: frame => dimension(dimensions!, frame), room: 1.35});
  }
  return solidView!;
}
// A model's size over it: each dimension's line, its witness lines and its
// length, as the 3D view measures them.
function dimension(over: SVGSVGElement, frame: PFScene.Drawn) {
  over.replaceChildren();
  over.setAttribute("viewBox", `0 0 ${frame.width} ${frame.height}`);
  for (const one of PFScene.measure(frame)) {
    const group = svg("g", {class: "dimension", "data-axis": String(one.axis), "data-length": one.length.toFixed(2)});
    const line = ([a, b]: [number, number][]) =>
      group.appendChild(svg("line", {x1: a[0], y1: a[1], x2: b[0], y2: b[1]}));
    line([one.from, one.to]);
    for (const witness of one.witness) line(witness);
    const label = svg("text", {
      x: one.at[0],
      y: one.at[1],
      transform: `rotate(${one.angle.toFixed(1)} ${one.at[0]} ${one.at[1]})`,
    });
    label.textContent = one.text;
    group.appendChild(label);
    over.appendChild(group);
  }
}
let framing: Framing;
// A pad's number is drawn only where it can be read at the framing shown,
// one smaller left out rather than crowded, and none larger than a
// heading, however large its pad: sizes in px on the screen.
const READABLE = 8,
  LARGEST = 13;
function legible() {
  const canvas = document.querySelector<SVGSVGElement>("#preview-canvas"),
    at = canvas?.getScreenCTM?.();
  if (!canvas || !at) return;
  const px = Math.hypot(at.a, at.b);
  for (const label of canvas.querySelectorAll<SVGElement>(".pad-number")) {
    const size = Number(label.dataset.size);
    label.setAttribute("font-size", String(Math.min(size, LARGEST / px)));
    label.classList.toggle("unread", size * px < READABLE);
  }
}
// The bar over the frame: the views, Layout and 3D, the side of a part
// with sides, and Fit at its end. A view with nothing for this selection
// is dimmed, and still pressable.
function PictureBar() {
  const {has, shows, sides, path} = picture.value;
  const choose = (event: Tabs.TabChange) => {
    const view = VIEWS.find(([id]) => id === event.detail.value);
    if (view) S.pictureShows.value = view[0];
  };
  return (
    <>
      <pf-tabs id="picture-views" value={shows} onvaluechange={choose}>
        <pf-tab-list id="picture-tabs">
          {VIEWS.map(([id, label]) => (
            <pf-tab key={id} value={id}>
              <button class={has[id] ? "picture-tab" : "picture-tab nil"} type="button" data-view={id}>
                {label}
              </button>
            </pf-tab>
          ))}
        </pf-tab-list>
      </pf-tabs>
      {sides && path ? <SideChoices sides={sides} shown={faceShown(sides, path)} path={path} /> : null}
      <Icon
        id="picture-fit"
        name="fit"
        label="Fit"
        title="Fit the component to the view"
        onClick={() => (S.pictureShows.value === "3d" ? solidView?.fit() : framing.fit())}
      />
      <Fullscreen target="picture" disabled={!has[shows]} />
    </>
  );
}
// The side a part is shown from, its table and its drawing together: one
// choice of one, made as toggles as the toolbar's are, which an agent
// reads and sets as the reader does. It sits in the bar between the two
// it changes, and stays there whether the zone draws Layout or 3D, since
// the table follows it either way.
function SideChoices({sides, shown, path}: {sides: Face[]; shown: Face | null; path: string}) {
  const choose = (event: ValueChangeEvent<string[]>) => {
    const [value] = event.detail.value,
      face = sides.find(one => one.side === value);
    if (face) chooseFace(path, face);
  };
  return (
    <ui-toggle-group
      id="side-choices"
      class="switch"
      aria-label="Side"
      deselectable="false"
      value={shown?.side ? [shown.side] : []}
      onvaluechange={choose}
    >
      {sides.map(one => (
        <ui-toggle key={one.side} value={one.side!}>
          <button class="side-choice" type="button" data-side={one.side} data-face={one.id}>
            {one.label}
          </button>
        </ui-toggle>
      ))}
    </ui-toggle-group>
  );
}
// The frame holds the face chips, and the drawing beside them, which is
// drawn into the frame once the chips are in place.
function PictureFrame() {
  const shown = picture.value;
  useLayoutEffect(() => drawPicture(shown));
  const {faces, face, path, solids, solid} = shown;
  if (shown.shows === "3d" && path && solids.length)
    return (
      <pf-tabs
        id="picture-solid-tabs"
        orientation="vertical"
        value={solid?.id}
        onvaluechange={event => chooseSolid(path, event.detail.value)}
      >
        <pf-tab-list id="picture-solids" class="picture-faces">
          {solids.map(one => (
            <pf-tab key={one.id} value={one.id}>
              <button class="picture-face" type="button" data-solid={one.id}>
                {one.label}
              </button>
            </pf-tab>
          ))}
        </pf-tab-list>
      </pf-tabs>
    );
  // The toolbar chooses the domain and the side bar chooses the physical side.
  if (shown.shows !== "layout" || !faces || faces[0].side || faces[0].domain || !path) return null;
  return (
    <pf-tabs
      id="picture-face-tabs"
      orientation="vertical"
      value={face?.id}
      onvaluechange={event => {
        const chosen = faces.find(one => one.id === event.detail.value);
        if (chosen) chooseFace(path, chosen);
      }}
    >
      <pf-tab-list id="picture-faces" class="picture-faces">
        {faces.map(one => (
          <pf-tab key={one.id} value={one.id}>
            <button class={one.view ? "picture-face" : "picture-face nil"} type="button" data-face={one.id}>
              {one.label}
            </button>
          </pf-tab>
        ))}
      </pf-tab-list>
    </pf-tabs>
  );
}
// The drawing in the frame now: a picture, or the 3D view's canvas.
let drawing: Element | null = null;
function drawPicture({path, idx, face, laid, view, model, hidden, cut}: Picture) {
  const frame = $("picture-frame");
  drawing?.remove();
  drawing = null;
  dimensions?.remove();
  // A module is the main view's to draw: the zone and its edge go.
  $("picture").hidden = hidden;
  $("picture-edge").hidden = hidden;
  $("picture").classList.toggle("empty", !cut && !laid && !view && !model);
  ($("picture-fit") as HTMLButtonElement).disabled = !cut && !laid && !view && !model;
  if (!model) solidView?.hide();
  if (model) {
    framing.clear();
    const solids = solidZone();
    solids.canvas.setAttribute("aria-label", `3D of ${path}`);
    frame.appendChild(solids.canvas);
    frame.appendChild(dimensions!);
    if (solids.show(model.scene, {items: model.items, key: model.key})) {
      solids.draw();
      drawing = solids.canvas;
    } else {
      solids.canvas.remove();
      dimensions!.remove();
    }
    return;
  }
  if (cut) {
    const canvas = svg("svg", {
      id: "preview-canvas",
      role: "group",
      "aria-label": `Cross-section of ${cut.name}`,
      "data-face": "cross-section",
    });
    const box = drawCrossSection(canvas, S.indexes.value.merged, cut, ctx.pick);
    frame.appendChild(canvas);
    frame.style.setProperty("--faces", "0px");
    drawing = canvas;
    framing.show(shown.value?.key, box);
    return;
  }
  if (!path || (!laid && !view)) {
    framing.clear();
    return;
  }
  const canvas = svg("svg", {
    id: "preview-canvas",
    role: "img",
    preserveAspectRatio: "xMidYMid meet",
    "aria-label": `${laid ? (laid.footprint ? "Footprint" : "Layout") : view?.label} of ${path}`,
  });
  drawing = canvas;
  if (laid) {
    canvas.dataset.face = laid.footprint ? "footprint" : "board";
    const pad: PadHook = (element, one) => padControl(idx, element, one);
    const box = laid.footprint
      ? Board.drawPart(canvas, laid.board, laid.footprint, {pad})
      : Board.drawBoard(canvas, laid.board, {pad});
    frame.appendChild(canvas);
    frame.style.setProperty("--faces", "0px");
    framing.show(`${path}|${canvas.dataset.face}`, box);
    return;
  }
  if (!view) return;
  canvas.dataset.face = face?.id || view.id;
  drawPhysical(ctx, canvas, view, path, {
    domain: face?.domain || null,
    onPort: port => ctx.followPort(port.net, [port.id]),
  });
  frame.appendChild(canvas);
  // The drawing keeps a margin to the frame, and clear of the chips: its
  // box starts right of them, so a chip never covers a contact.
  const chips = document.getElementById("picture-faces");
  frame.style.setProperty("--faces", chips ? `${chips.offsetLeft + chips.offsetWidth}px` : "0px");
  framing.show(`${path}|${view.id}|${face?.domain || ""}`, [0, 0, view.width, view.height]);
}
// A pad drawn in the zone is the pin it is, as a connector's cavity is:
// it carries its port, is marked while that port is on what is followed,
// and pressed it follows its node. A pad that is no port, a mechanical
// one, is copper and nothing more.
function padControl(idx: PF.Index, element: SVGElement, one: {pad: {port?: string}}) {
  const port = one.pad.port ? idx.ports.get(one.pad.port) : null;
  if (!port) return;
  const traced = ctx.highlight.snapshot === "previous" ? ctx.old : ctx.current;
  element.dataset.portId = port.id;
  element.classList.toggle("highlight", traced === idx && ctx.highlight.ports.has(port.id));
  if (port.net) {
    activate(element, (event?: Event) => {
      event?.stopPropagation();
      ctx.followNet(port.net);
    });
    element.setAttribute("aria-label", `${capital(PF.words(port.domain).port)} ${port.name}`);
  }
}

// --- Zone 2: Tabs ------------------------------------------------------------
// The tabs, each `{id, name, label, count, fill}`: all of them always
// drawn, in their order. One with no `fill` has nothing for this selection
// and is dimmed in its place; pressed, it shows its empty panel. The tab
// shown is the one the reader chose last, where it has something here,
// else the first that has.
interface Tab {
  id: string;
  name: string;
  label?: string;
  count?: number;
  fill?: (() => ComponentChildren) | null;
}
function shownTab({key, tabs}: Shown) {
  const wanted = S.sidebarTab.value;
  return (
    tabs.find(one => one.id === wanted.tab && (one.fill || wanted.on === key)) || tabs.find(one => one.fill) || tabs[0]
  );
}
// The tabs over the shown tab's panel. There is one panel, whose value is
// the shown tab's: a tab with nothing in it shows a panel with nothing in
// it, and the panel is the same element, scrolled where the reader left it,
// whichever tab it shows.
function SidebarTabs() {
  const one = shown.value;
  const current = one ? shownTab(one) : null;
  const choose = (tab: string) => {
    if (one) S.sidebarTab.value = {tab, on: one.key};
  };
  return (
    <pf-tabs id="sidebar-tabs" value={current?.id} onvaluechange={event => choose(event.detail.value)}>
      <pf-tab-list id="tab-bar">
        {one?.tabs.map(tab => (
          <pf-tab key={tab.id} value={tab.id}>
            {/* The shown tab, pressed, is the reader's choice too, which the
                list does not report as a change. */}
            <button
              class={tab.fill ? "tab" : "tab nil"}
              type="button"
              data-tab={tab.name}
              onClick={() => tab === current && choose(tab.id)}
            >
              {tab.label || tab.name}
              {tab.count ? <span class="tab-count">{String(tab.count)}</span> : null}
            </button>
          </pf-tab>
        ))}
      </pf-tab-list>
      <pf-tab-panel value={current?.id ?? ""}>
        <div id="tab-panel">{current ? <TabPanel tab={current} /> : null}</div>
      </pf-tab-panel>
    </pf-tabs>
  );
}
// Opening a row's signals or closing a group draws the same tab again,
// where the reader was in it.
function TabPanel({tab}: {tab: Tab}) {
  return tab.fill?.() ?? null;
}
// A part's and a module's tabs. Channels is the channels the part
// states, or those of everything in the module, counted.
const NO_CHANNELS: Tab = {id: "Channels", name: "Channels"};
const partTabs = (
  first: Tab["fill"],
  about: Tab,
  findings: Tab,
  io = false,
  channels: Tab = NO_CHANNELS,
  power?: Tab,
): Tab[] => [
  {id: FIRST, name: "Pinout", label: io ? "IO" : "Pinout", fill: first},
  channels,
  ...(power ? [power] : []),
  about,
  findings,
];
// Any other selection: the table of what it is made of, under a name for
// what it lists, then About and Findings.
const otherTabs = (name: string, first: Tab["fill"], about: Tab, findings: Tab): Tab[] => [
  {id: FIRST, name, fill: first},
  about,
  findings,
];

// A section or a mounting is no subject a finding names: its Findings
// tab is in its place, dimmed.
const NO_FINDINGS: Tab = {id: "Findings", name: "Findings"};
// Findings that cover this thing, as recorded, each naming what it is
// about as a link: a net by its name. The tab counts them.
function findingsTab(path: string): Tab {
  const idx = ctx.current;
  const list = idx.instances.has(path)
    ? PF.findings(idx, path)
    : idx.findings.filter(finding => (finding.subjects || []).includes(path));
  return findingsList(idx, list);
}
function findingsList(idx: PF.Index, list: Finding[]): Tab {
  return {
    id: "Findings",
    name: "Findings",
    count: list.length,
    fill: list.length ? () => <FindingCards list={list} idx={idx} /> : null,
  };
}
// A finding is drawn as the Validation report draws it.
function FindingCards({list, idx}: {list: Finding[]; idx: PF.Index}) {
  const host = useRef<HTMLUListElement>(null);
  useLayoutEffect(() => {
    host.current?.replaceChildren(...list.map(finding => PFValidation.card(ctx, finding, idx)));
  }, [list, idx]);
  return <ul class="record-list finding-list" ref={host} />;
}

// What is true of every instance of a part: its type's documentation,
// its part record as values, and its datasheet.
interface PartFacts {
  doc?: string;
  rows?: Fact[];
  datasheet?: string | null;
}
function partOf(idx: PF.Index, record: {type?: string; aspects?: JsonObject}): PartFacts {
  const type = typeFacts(idx, record.type),
    part = objectOf(record.aspects?.part);
  const datasheet =
    typeof type.datasheet === "string" ? type.datasheet : typeof part.datasheet === "string" ? part.datasheet : null;
  const rows: Fact[] = [];
  if (part.manufacturer) rows.push(["manufacturer", String(part.manufacturer)]);
  if (part.mpn) rows.push(["part number", String(part.mpn)]);
  for (const [key, value] of Object.entries(part)) {
    if (["manufacturer", "mpn", "datasheet", "doc", "kind", "type", "spec"].includes(key)) continue;
    const text = quantity(value) || (typeof value === "string" || typeof value === "number" ? String(value) : null);
    if (text !== null) rows.push([key, text]);
  }
  // A cable's construction, as its datasheet states it.
  const spec = objectOf(part.spec);
  const some = (value: JsonValue | undefined) => !!value && typeof value === "object" && Object.keys(value).length > 0;
  // Its conductors by count, and their gauge when they share one; each
  // conductor's own colour is on its connection.
  if (some(spec.conductors)) {
    const all = Object.values(objectOf(spec.conductors));
    rows.push(["conductors", String(all.length)]);
    const gauges = [...new Set(all.map(one => quantity(objectOf(one).gauge)).filter(Boolean))];
    if (gauges.length === 1) rows.push(["gauge", gauges[0]]);
  }
  if (some(spec.pairs))
    rows.push([
      "pairs",
      Object.entries(objectOf(spec.pairs))
        .map(([pair, cores]) => `${pair}: ${[cores].flat().join("/")}`)
        .join(", "),
    ]);
  const screens = spec.screens || spec.shields;
  if (some(screens))
    rows.push([
      "screens",
      Object.entries(objectOf(screens))
        .map(([id, value]) => {
          const one = objectOf(value);
          return `${id}: ${[one.layers || []].flat().join(" + ")}${one.cores ? `, ${PF.words("electrical").built}s ${[one.cores].flat().join(", ")}` : ""}${one.drain ? `, drain ${one.drain}` : ""}`;
        })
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
  const doc = (typeof type.doc === "string" && type.doc) || (typeof part.doc === "string" && part.doc) || "";
  return {doc, rows, datasheet};
}
// What the sheet writes on this instance: its purpose.
const projectOf = (record: Instance) => ({text: PF.identity(record).purpose});

// The About tab: three blocks, always, in this order and each under its
// key. In this project, what the sheet states of this one instance and
// what the build counts in it; Attributes, the values the sheet gives it;
// and the part (the sheet, for a module), what is true of every instance
// of it, its datasheet last. A block with nothing keeps its place, empty.
function aboutTab({
  project = {},
  attributes = [],
  part = {},
  partTitle = "The part",
}: {
  project?: {text?: string; rows?: Fact[]};
  attributes?: Fact[];
  part?: PartFacts;
  partTitle?: string;
}): Tab {
  const filled =
    project.text || project.rows?.length || attributes.length || part.doc || part.rows?.length || part.datasheet;
  const block = (title: string, parts: (JSX.Element | null)[]) => {
    const some = parts.filter(present);
    return (
      <section class="doc-block">
        <h3>{title}</h3>
        {some.length ? some : <span class="doc-none" />}
      </section>
    );
  };
  return {
    id: "About",
    name: "About",
    fill: filled
      ? () => (
          <>
            {block("In this project", [...prose(project.text), project.rows?.length ? valueList(project.rows) : null])}
            {block("Attributes", [attributes.length ? valueList(attributes) : null])}
            {block(partTitle, [
              ...prose(part.doc),
              part.rows?.length ? valueList(part.rows) : null,
              datasheetLink(part.datasheet),
            ])}
          </>
        )
      : null,
  };
}
const prose = (text: string | undefined) =>
  PF.paragraphs(text || "").map(paragraph => <p class="doc-text">{paragraph}</p>);
function datasheetLink(datasheet: string | null | undefined) {
  if (!datasheet) return null;
  try {
    const url = new URL(datasheet);
    if (!["http:", "https:"].includes(url.protocol)) return null;
    return (
      <a class="datasheet-link" href={url.href} target="_blank" rel="noopener noreferrer">
        Datasheet
      </a>
    );
  } catch {
    return null; /* Not a link. */
  }
}
// Values, key beside value. A key is the design's own word and stays as
// written; a value too long for the sidebar wraps.
const valueList = (rows: Fact[]) => (
  <dl class="facts">
    {rows.map(([key, value]) => (
      <>
        <dt>{key}</dt>
        <dd title={value}>{value}</dd>
      </>
    ))}
  </dl>
);

// --- The tables ------------------------------------------------------------------
const portsOnNet = (idx: PF.Index, net: string | undefined) =>
  net === undefined ? [] : (PF.portsByNet(idx).get(net) || []).map(port => port.id);
// What a pin does, as its type states it. It is the type's and stays
// with the part: no other table carries it.
const portDoc = (idx: PF.Index, port: Port) =>
  typeFacts(idx, idx.instances.get(port.instance)?.type).ports?.[port.name]?.doc || "";
// Which domains have a Signal column: those a signal is carried in.
const SIGNALLED = new Set(["electrical"]);
// The columns of a domain's table, in their order of importance as the
// stylesheet shows them: Pin, Signal, Via, To, Net, Description; a fluidic
// table says Port and Line, and has no Signal.
const portColumns = (domain: string, first = capital(PF.words(domain).port)): Column[] => [
  ["pin", first],
  ...(SIGNALLED.has(domain) ? [["signal", "Signal"] as const] : []),
  ["via", "Via"],
  ["to", "To"],
  ["net", capital(PF.words(domain).net)],
  ["note", "Description"],
];
const CONNECTION_COLUMNS: Column[] = [
  ["via", "Connection"],
  ["signal", "Signal"],
  ["from", "From"],
  ["to", "To"],
];

// One thing at a pin or a field: how it is built, the connection that
// builds it, and where it runs to.
interface At {
  via: Via | null;
  connection?: string;
  to?: Cell;
  unbuilt?: boolean;
}
// What is at a pin, one entry per thing: each connection that lands on
// it, with the end it runs to; else its mate and the port it meets; else
// NotConnected(); else, where its net has other ports, the net with
// nothing built, and those ports; else nothing.
function atPin(idx: PF.Index, port: Port, from: string | null): At[] {
  const at = idx.atPort.get(port.id) || [];
  if (at.length)
    return at.map(({id, other}) => ({
      via: viaOf(idx, id),
      connection: id,
      to: endCell(idx, idx.conductors.get(id), other, port.net, from),
    }));
  const mate = idx.matedTo.get(port.id);
  if (mate) return [{via: {kind: "mate"}, to: portLink(idx, mate, port.net, from)}];
  if (PF.notConnected(idx, port)) return [{via: {kind: "nc"}}];
  const others = port.net ? portsOnNet(idx, port.net).filter(id => id !== port.id) : [];
  if (others.length)
    return [
      {
        via: {kind: "open"},
        unbuilt: true,
        to:
          others.length === 1
            ? portLink(idx, others[0], port.net, from)
            : netLink(port.net, `${others.length} ${PF.words(port.domain).port}s`),
      },
    ];
  return [{via: null}];
}
// A pin's name in its row: bold, and after it, quieter, which side of a
// contact it is or which field of its group. The back of a contact hangs
// under its face, tied to it, and does not repeat the contact's name.
function pinName(name: string, side?: string, sub = false): Piece {
  return drawn(
    <span class="pin-name">
      {sub ? <span class="tie">└</span> : name ? <b>{name}</b> : null}
      {side ? <i>{side}</i> : null}
    </span>,
    (sub ? "└" : name) + (side || ""),
    (sub || name ? 1 : 0) + (side ? 1 : 0),
  );
}
// The rows of one pin: one per thing at it, the first naming the pin and
// saying what it carries and what the type says of it, the next ones tied
// under it. A pin with nothing at it, or NotConnected(), is dimmed.
function pinRows(
  idx: PF.Index,
  port: Port,
  {label, from = null, key, quiet = false}: {label: () => Piece; from?: string | null; key: string; quiet?: boolean},
): Row[] {
  const carried = PF.carriedBy(idx, port.id),
    signalled = SIGNALLED.has(port.domain) && !quiet;
  return atPin(idx, port, from).map((one, n, all) => {
    const {cell, after} = signalled && !n ? signalCell(idx, {carried, net: port.net, key}) : {cell: null, after: []};
    return {
      data: {portId: port.id, connection: one.connection, unbuilt: one.unbuilt ? "true" : undefined},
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
        via: viaCell(idx, one.via),
        to: one.to,
        net: one.via && one.via.kind !== "nc" && port.net ? netLink(port.net) : null,
        note: n ? "" : portDoc(idx, port),
      },
    };
  });
}
// A part's contacts: a net of its own that joins two of its ports named
// alike after their side, `face.A` and `back.A`, is contact A.
interface Contact {
  name: string;
  side: string;
  partner: string;
}
function contactsOf(idx: PF.Index, record: Instance) {
  const contacts = new Map<string, Contact>(),
    split = (name: string) =>
      name.includes(".") ? [name.slice(0, name.indexOf(".")), name.slice(name.indexOf(".") + 1)] : null;
  for (const net of idx.design.nets) {
    if (net.owner !== record.path || (net.ports || []).length !== 2) continue;
    const [a, b] = (net.ports || []).map(id => idx.ports.get(id));
    if (!a || !b) continue;
    const x = split(a.name),
      y = split(b.name);
    if (!x || !y || x[1] !== y[1] || x[0] === y[0]) continue;
    contacts.set(a.id, {name: x[1], side: x[0], partner: b.id});
    contacts.set(b.id, {name: y[1], side: y[0], partner: a.id});
  }
  return contacts;
}
// The name a part marks a port with, per index and part.
const marks = new WeakMap<PF.Index, Map<string, (port: Port) => string>>();
function markOf(idx: PF.Index, port: Port) {
  let parts = marks.get(idx);
  if (!parts) marks.set(idx, (parts = new Map()));
  let mark = parts.get(port.instance);
  if (!mark) {
    const record = idx.instances.get(port.instance),
      contacts = record ? contactsOf(idx, record) : new Map<string, Contact>();
    const marked = markedNames(idx.instancePorts.get(port.instance) || []);
    mark = one => contacts.get(one.id)?.name ?? marked(one);
    parts.set(port.instance, mark);
  }
  return mark(port);
}
// A pin by the name it is marked with: `face.1` is pin 1 where no other
// pin of the part is a 1.
function markedNames(ports: readonly {name: string}[]) {
  const suffix = (name: string) => (name.includes(".") ? name.slice(name.indexOf(".") + 1) : name);
  const seen = new Map<string, number>();
  for (const port of ports) seen.set(suffix(port.name), (seen.get(suffix(port.name)) || 0) + 1);
  const names = new Set(ports.map(port => port.name));
  return (port: {name: string}) => {
    const short = suffix(port.name);
    return short !== port.name && seen.get(short) === 1 && !names.has(short) ? short : port.name;
  };
}
// A group's bar: a caret that closes it, its name, its interface, and at
// the right the signal it is or the one its channel shows. A free
// channel's bar is dimmed.
function GroupBar({group, shut, span}: {group: Group; shut: boolean; span: number}) {
  return (
    <tr
      class={`group-bar${group.free ? " off" : ""}`}
      data-group={group.key}
      aria-expanded={shut ? "false" : "true"}
      onClick={() => toggle(S.groupsClosed, group.state)}
    >
      <th colSpan={span} scope="rowgroup">
        <span class="caret">{shut ? "▸" : "▾"}</span>
        <span class="group-title">{group.title}</span>
        {group.iface ? <span class="group-iface">{group.iface}</span> : null}
        <span class="group-right">{group.signal ? <Chip signal={group.signal} /> : null}</span>
      </th>
    </tr>
  );
}
// The toolbar already names the active domain. Only label the table when
// inspecting a part outside that lens (for example a tank found via search).
function domainTable({groups, loose, first, face}: {groups: Group[]; loose: Row[]; first?: string; face?: string}) {
  const lens = S.shownDomain.value;
  const has = (domain: PF.Domain) =>
    loose.some(row => row.domain === domain) || groups.some(group => group.rows.some(row => row.domain === domain));
  const domain = has(lens) ? lens : PF.DOMAINS.find(has);
  if (!domain) return null;
  const sections = groups
    .map((group): Section | null => {
      const rows = group.rows.filter(row => row.domain === domain);
      return rows.length ? {bar: group, rows} : null;
    })
    .filter(present);
  const rows = loose.filter(row => row.domain === domain);
  if (rows.length) sections.push({rows});
  return (
    <>
      {domain !== lens && (
        <div class={`domain-band ${domain}`}>
          <i />
          {domainLabel(domain)}
        </div>
      )}
      <Grid
        columns={portColumns(domain, first)}
        sections={sections}
        class={`connections ports ${domain}`}
        domain={domain}
        face={face}
      />
    </>
  );
}
// A part's pinout: the groups its type states, a circuit or a channel,
// each its interface's fields on their pins, and then every pin in none,
// a contact's face and back together. A pin that is a field of several
// groups is a row in each. A part with sides lists the pins of the side
// it is shown from and no other, each by its contact's name alone: a
// field the type names on the other side is its contact on this one.
function partPinout(idx: PF.Index, record: Instance): Tab["fill"] {
  const path = record.path,
    ports = portsOf(idx, record);
  if (!ports.length) return null;
  const from = record.parent || path,
    contacts = contactsOf(idx, record),
    marked = markedNames(ports),
    faces = facesOf(idx, record);
  const byName = new Map(ports.map(port => [port.name, port]));
  const nameOf = (port: Port) => contacts.get(port.id)?.name ?? marked(port);
  return () => {
    const side = faces?.[0].side ? faceShown(faces, path) : null,
      on = side ? new Set(side.ports.map(port => port.id)) : null;
    // A pin as this table lists it: itself, or on a side, the contact's
    // pin on that side; none where the contact has no pin there.
    const here = (port: Port | undefined) => {
      if (!port || !on || on.has(port.id)) return port;
      const partner = idx.ports.get(contacts.get(port.id)?.partner ?? "");
      return partner && on.has(partner.id) ? partner : undefined;
    };
    const grouped = new Set<string>();
    const groups: Group[] = Object.entries(typeFacts(idx, record.type).circuits || {})
      .map(([parameter, circuit]) => {
        const id = `${path}#${parameter}`,
          channel = circuit.role === "channel" ? idx.channels.get(id) : null;
        const signal =
          circuit.role === "signal" ? idx.signals.get(id) : channel?.signal ? idx.signals.get(channel.signal) : null;
        const members = (circuit.fields || [])
          .map(([field, marking]) => [field, here(byName.get(marking))] as const)
          .filter((member): member is readonly [string, Port] => !!member[1]);
        for (const [, port] of members) grouped.add(port.id);
        return {
          key: parameter,
          state: `${path}|${parameter}`,
          title: parameter,
          iface: circuit.interface,
          signal,
          free: !!channel && !signal,
          rows: members.flatMap(([field, port]) =>
            pinRows(idx, port, {
              label: () => pinName(nameOf(port), field),
              from,
              key: `${path}|${parameter}|${port.id}`,
            }),
          ),
        };
      })
      .filter(group => group.rows.length);
    const loose: Row[] = [],
      done = new Set<string>();
    for (const port of ports) {
      if (grouped.has(port.id) || done.has(port.id) || (on && !on.has(port.id))) continue;
      const contact = contacts.get(port.id),
        partner = contact && !on ? idx.ports.get(contact.partner) : undefined;
      done.add(port.id);
      const rows = pinRows(idx, port, {
        label: () => pinName(nameOf(port), on ? undefined : contact?.side),
        from,
        key: `${path}||${port.id}`,
      });
      loose.push(...rows);
      if (partner && !grouped.has(partner.id) && !done.has(partner.id)) {
        done.add(partner.id);
        const last = rows[rows.length - 1];
        last.className += " joined";
        // The back of a contact carries what its face does: its chip is
        // on the face's row, once.
        const same = PF.carriedBy(idx, partner.id)?.signal.id === PF.carriedBy(idx, port.id)?.signal.id;
        loose.push(
          ...pinRows(idx, partner, {
            label: () => pinName("", contacts.get(partner.id)?.side, true),
            from,
            key: `${path}||${partner.id}`,
            quiet: same,
          }).map(row => ({...row, className: `${row.className} sub`})),
        );
      }
    }
    return domainTable({groups, loose, face: side?.id});
  };
}
// A module's io, as a part's pinout: each io that is an interface a
// group, its fields under it, then the io that is one net. A field's row
// says what is built where it crosses the module's edge, and what that
// carries.
function moduleIo(idx: PF.Index, record: Instance): Tab["fill"] {
  const path = record.path,
    io = record.io || {};
  const declared = Object.entries(PF.aspects(record)["pf.io"] || {}).sort(([, a], [, b]) => (a.at ?? 0) - (b.at ?? 0));
  const fieldsOf = (name: string, one: PF.DeclaredIo) =>
    one.fields ||
    Object.keys(io).filter(field => field === name || field.startsWith(`${name}.`) || field.startsWith(`${name}[`));
  if (!declared.some(([name, one]) => fieldsOf(name, one).length)) return null;
  const inside = (port: string) => PF.within(idx.ports.get(port)?.instance || "", path);
  // What is built at a field is a conductor on its net, or one that leaves
  // its own module at an io field on that net: a lead on a net of the
  // harness's own reaches the field through that io, not through the net.
  const leaves = (net: string | undefined) =>
    [...idx.conductors.values()]
      .filter(one =>
        (["a", "b"] as const).some(end => {
          const at = ioOf(one[end]?.at);
          return !!at && idx.instances.get(one.owner)?.io?.[at] === net;
        }),
      )
      .map(one => one.id);
  // What is at a field: each connection that crosses there and what it
  // runs to outside; else the mate an inside port meets an outside one
  // at; else the net, with nothing built, and its ports outside.
  function atField(field: string, net: string | undefined): At[] {
    const seen = new Set<string>(),
      found: At[] = [];
    const add = (id: string, to: Cell) => {
      seen.add(id);
      found.push({via: viaOf(idx, id), connection: id, to});
    };
    for (const id of new Set([...(idx.netConnections.get(net) || []), ...leaves(net)])) {
      const one = idx.conductors.get(id);
      if (!one) continue;
      for (const [end, other] of [
        ["a", "b"],
        ["b", "a"],
      ] as const) {
        if (seen.has(id)) continue;
        // A conductor of this module that leaves it at this field: it runs
        // to what its end there lands on, outside.
        if (one.owner === path && ioOf(one[end].at) === field) {
          add(
            id,
            joined(
              (one[end].lands || []).filter(port => !inside(port)).map(port => portLink(idx, port, net ?? null, path)),
            ),
          );
          continue;
        }
        // One that lands here and runs on outside, or comes from outside
        // this module and ends free there, cut back.
        if (!one[end].lands?.some(inside)) continue;
        const outside = (one[other].lands || []).filter(port => !inside(port));
        if (outside.length) add(id, joined(outside.map(port => portLink(idx, port, net ?? null, path))));
        else if (!PF.within(one.owner, path) && one[other].at === "free")
          add(id, endCell(idx, one, other, net ?? null, path));
      }
    }
    if (found.length) return found;
    const own = portsOnNet(idx, net).filter(inside);
    const mated = own.find(port => idx.matedTo.has(port) && !inside(idx.matedTo.get(port)!));
    if (mated) return [{via: {kind: "mate"}, to: portLink(idx, idx.matedTo.get(mated)!, net ?? null, path)}];
    const others = portsOnNet(idx, net).filter(port => !inside(port));
    if (others.length && net)
      return [
        {
          via: {kind: "open"},
          unbuilt: true,
          to:
            others.length === 1
              ? portLink(idx, others[0], net, path)
              : netLink(net, `${others.length} ${PF.words(idx.nets.get(net)?.domain).port}s`),
        },
      ];
    return [{via: null}];
  }
  // What a field carries: the connection built there, else the port
  // inside that is on it.
  const carriedAt = (net: string | undefined, connection: string | undefined) =>
    (connection && PF.carriedBy(idx, connection)) ||
    portsOnNet(idx, net)
      .filter(inside)
      .map(port => PF.carriedBy(idx, port))
      .find(present) ||
    null;
  const rowsOf = (field: string, name: string, key: string): Row[] => {
    const net = io[field],
      domain = idx.nets.get(net ?? "")?.domain || "electrical";
    return atField(field, net).map((one, n, all) => {
      const carried = carriedAt(net, one.connection);
      const {cell, after} = SIGNALLED.has(domain)
        ? signalCell(idx, {carried, net, key: `${key}|${n}`})
        : {cell: null, after: []};
      return {
        data: {io: field, connection: one.connection, unbuilt: one.unbuilt ? "true" : undefined},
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
          via: viaCell(idx, one.via),
          to: one.to,
          net: one.via && net ? netLink(net) : null,
          note: "",
        },
      };
    });
  };
  return () => {
    const groups: Group[] = [],
      loose: Row[] = [];
    for (const [name, one] of declared) {
      const fields = fieldsOf(name, one);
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
        iface: one.type,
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
    return domainTable({groups, loose, first: "Io"});
  };
}
// The Channels tab: Channel · Signal · Pins · Interface, one channel a
// line, a module's named from it down. A channel's name selects its part
// or module; a channel that shows no signal is dimmed.
const CHANNEL_COLUMNS: Column[] = [
  ["channel", "Channel"],
  ["signal", "Signal"],
  ["pins", "Pins"],
  ["iface", "Interface"],
];
function channelsTab(idx: PF.Index, record: Instance): Tab {
  const path = record.path;
  const domain = S.shownDomain.value;
  const list = PF.channelsIn(idx, path).filter(channel =>
    channel.fields.some(field => idx.nodes.get(field.node)?.domain === domain),
  );
  if (!list.length) return NO_CHANNELS;
  const own = record.kind === "component" ? markedNames(portsOf(idx, record)) : null;
  // What an io of the module carries: the first port inside on its net
  // that carries anything.
  const ioCarries = (net: string | undefined) =>
    (net === undefined ? [] : PF.portsByNet(idx).get(net) || [])
      .filter(port => PF.within(port.instance, path))
      .map(port => PF.carriedBy(idx, port.id))
      .find(present)?.signal.id || null;
  // A channel's pins as the selection is reached at them: a part's own
  // pins; or the module's io on each field's node, those that carry the
  // signal the channel shows where several share the node, a rail.
  const pinsOf = (channel: Channel) => {
    const names = channel.fields.flatMap(field => {
      if (own && field.port) return [own(idx.ports.get(field.port) || {name: field.port})];
      const on = Object.entries(record.io || {}).filter(([, net]) => idx.netNode.get(net ?? "")?.id === field.node);
      return (on.length > 1 ? on.filter(([, net]) => channel.signal && ioCarries(net) === channel.signal) : on).map(
        ([name]) => name,
      );
    });
    const stem = (name: string) => (name.includes(".") ? name.slice(0, name.lastIndexOf(".") + 1) : "");
    return names
      .map((name, n) => (n && stem(name) && stem(name) === stem(names[0]) ? name.slice(stem(name).length) : name))
      .join(" · ");
  };
  return {
    id: "Channels",
    name: "Channels",
    count: list.length,
    fill: () => {
      const rows = list.map((channel): Row => {
        const signal = channel.signal ? idx.signals.get(channel.signal) : null;
        const name = channel.instance === path ? channel.name : `${relative(channel.instance, path)} · ${channel.name}`;
        return {
          data: {channel: channel.id},
          signal: signal?.id,
          className: signal ? "" : "off",
          cells: {
            channel: link(channel.instance, name),
            signal: signal ? chip(signal) : null,
            pins: pinsOf(channel),
            iface: channel.interface,
          },
        };
      });
      return <Grid columns={CHANNEL_COLUMNS} sections={[{rows}]} class="channels" />;
    },
  };
}
/** The trace as a table: every port on the followed node, or every pin a
 * followed signal is carried on, in a table like a part's pinout, its
 * first cell naming the part and port, which selects the part. */
export function TraceTable({ids}: {ids: readonly string[]}) {
  const idx = ctx.merged;
  const ports = ids
    .map(id => idx.ports.get(id))
    .filter(present)
    .sort(
      (a, b) =>
        a.instance.localeCompare(b.instance, undefined, {numeric: true}) ||
        a.name.localeCompare(b.name, undefined, {numeric: true}),
    );
  const domain = ports[0]?.domain || "electrical";
  const rows = ports.flatMap(port =>
    pinRows(idx, port, {label: () => portLink(idx, port.id), key: `trace|${port.id}`}),
  );
  return <Grid columns={portColumns(domain)} sections={[{rows}]} class={`connections ports trace-table ${domain}`} />;
}
// Connection · Signal · From · To: one row per connection, what it is
// built as, what it carries, and its ends as recorded.
function connectionRow(
  idx: PF.Index,
  id: string,
  {member, className, from = null}: {member?: string; className?: string; from?: string | null} = {},
): Row {
  const one = idx.conductors.get(id),
    net = idx.connections.get(id)?.net || null;
  const carried = PF.carriedBy(idx, id);
  const {cell, after} = signalCell(idx, {carried, net, key: `connection|${id}`});
  return {
    data: {connection: id, member},
    net,
    signal: carried?.signal.id,
    className,
    after,
    cells: {
      via: viaCell(idx, viaOf(idx, id)),
      signal: cell,
      from: endCell(idx, one, "a", net, from),
      to: endCell(idx, one, "b", net, from),
    },
  };
}
const connectionTable = (rows: Row[], className = "connections") => (
  <Grid columns={CONNECTION_COLUMNS} sections={[{rows}]} class={`conn ${className}`} />
);
// A cable's conductors in the cable's own order: by designator, a screen
// after the cores it encloses.
const byDesignator = (idx: PF.Index) => (x: string, y: string) =>
  PF.connectionName(idx, x).localeCompare(PF.connectionName(idx, y), undefined, {numeric: true});

// --- What each kind of selection shows --------------------------------------
// The whole of what the sidebar shows for a selection: its identity, the
// module whose name line opens it in place, what the picture is of, and
// its tabs, keyed by the selection a tab is chosen on.
interface Shown {
  key: string;
  lines: Lines;
  module: Instance | null;
  picture: {record: Instance | null; views: boolean; cut?: CrossSection};
  tabs: Tab[];
}
const NO_PICTURE = {record: null, views: true};
// The pinout follows the active domain and, for connectors, the chosen side.
function component(idx: PF.Index, record: Instance): Shown {
  const path = record.path;
  return {
    key: `instances:${path}:${S.shownDomain.value}`,
    lines: {
      name: localName(path),
      type: typeLine(record),
      where: where(record.parent),
      purpose: PF.identity(record).purpose,
    },
    module: null,
    picture: {record, views: true},
    tabs: partTabs(
      partPinout(idx, record),
      aboutTab({project: projectOf(record), attributes: attributeRows(record), part: partOf(idx, record)}),
      findingsTab(path),
      false,
      channelsTab(idx, record),
      powerTab(idx, path),
    ),
  };
}
// What a module holds, counted: its parts, and its conductors and cables.
// A conductor of a cable is counted with its cable.
function contents(idx: PF.Index, path: string): Fact[] {
  const inside = idx.design.instances.filter(one => one.path !== path && PF.within(one.path, path));
  const parts = inside.filter(one => one.kind === "component" && !idx.cables.has(one.path)).length;
  const cables = inside.filter(one => idx.cables.has(one.path)).length;
  const loose = [...idx.conductors.values()].filter(
    one => one.by === "conductor" && !one.cable && PF.within(one.owner, path),
  ).length;
  return [
    ["parts", String(parts)],
    ...(cables ? [["cables", String(cables)] as const] : []),
    ...(loose ? [[`${PF.words("electrical").built}s`, String(loose)] as const] : []),
  ];
}
// A module's ports are its io fields. A connection is at one where it
// crosses the module's edge there: one end inside, on a port or on this
// io, and the other outside. An assembly's kind (Cabinet, Harness,
// System), the kind its sheet's last call names, is its type: what the
// workshop builds it as.
function module(idx: PF.Index, record: Instance): Shown {
  const path = record.path;
  return {
    key: `instances:${path}:${S.shownDomain.value}`,
    lines: {
      name: localName(path),
      type: typeLine(record),
      where: where(record.parent),
      purpose: PF.identity(record).purpose,
    },
    module: record,
    picture: {record, views: false},
    tabs: partTabs(
      moduleIo(idx, record),
      aboutTab({
        project: {...projectOf(record), rows: contents(idx, path)},
        attributes: attributeRows(record),
        part: PF.aspects(record)["pf.location"] ? {} : partOf(idx, record),
        partTitle: "The sheet",
      }),
      findingsTab(path),
      true,
      channelsTab(idx, record),
    ),
  };
}
// How each end of a connection is finished, as the build states it.
type Finished = {form?: string; parts?: {spec?: string; standard?: string}[]};
// A connection: what is built, the net it builds as a link, its ends, how
// each end is finished, and the run it takes through a harness. Its first
// tab is its Ends.
function connection(idx: PF.Index, record: Connection): Shown {
  const id = record.id,
    one = idx.conductors.get(id);
  const found = routeOf(idx, id);
  // The terminations aspect is JSON the build writes per end.
  const terminations = objectOf(record.aspects?.terminations) as Record<string, Finished | undefined>;
  const fill = () => {
    const facts: [string, Cell][] = [["Net", netLink(record.net)]];
    if (record.cable) facts.push(["Cable", link(record.cable, relative(record.cable, S.scope.value), record.net)]);
    for (const end of ["a", "b"]) {
      const finished = terminations[end];
      if (finished)
        facts.push([
          `End ${end}`,
          [finished.form, ...(finished.parts || []).map(part => [part.spec, part.standard].filter(Boolean).join(" "))]
            .filter(Boolean)
            .join(" · "),
        ]);
    }
    if (found) {
      const {length, allowance, cut} = found.route;
      const mm = (value: number) => quantity({value: Math.round(value * 1000) / 1000, unit: "mm"});
      const derived = objectOf(one?.attributes?.length);
      const actual = cut ?? (derived.unit === "mm" && typeof derived.value === "number" ? derived.value : undefined);
      facts.push(["Route length", length === undefined ? "Unknown" : mm(length)]);
      if (allowance) facts.push(["Allowance", mm(allowance)]);
      if (actual !== undefined) {
        facts.push([cut === undefined ? "Derived cut" : "Cut length", mm(actual)]);
        if (length !== undefined) {
          const spare = actual - length - (allowance || 0);
          if (Math.abs(spare) > 1e-6) facts.push([spare < 0 ? "Short by" : "Spare", mm(Math.abs(spare))]);
        }
      }
    }
    if (found)
      facts.push([
        "Runs through",
        joined(
          (found.route.segments || []).map(section => {
            const segment = found.harness.segments?.[section],
              label = [section, typeof segment?.length === "number" ? `${segment.length} mm` : ""]
                .filter(Boolean)
                .join(" · ");
            const open = (event: MouseEvent) => {
              event.stopPropagation();
              ctx.selectSection(found.harness.assembly, section, record.net);
            };
            return drawn(
              <button class="link" type="button" data-section={section} onClick={open}>
                {label}
              </button>,
              label,
            );
          }),
        ),
      ]);
    return (
      <>
        <dl class="connection-facts">
          {facts.map(([term, value]) => (
            <>
              <dt>{term}</dt>
              <dd>{nodesOf(value)}</dd>
            </>
          ))}
        </dl>
        {connectionTable([connectionRow(idx, id, {from: record.owner})])}
      </>
    );
  };
  return {
    key: `connections:${id}`,
    lines: {
      name: PF.connectionName(idx, id),
      type: PF.connectionKind(record, idx),
      where: where(record.cable || record.owner),
      purpose: "",
    },
    module: null,
    picture: NO_PICTURE,
    tabs: otherTabs(
      "Ends",
      fill,
      aboutTab({
        attributes: attributeRows({attributes: one?.attributes || record.attributes}),
        part: partOf(idx, record),
      }),
      findingsTab(id),
    ),
  };
}
// A cable: its conductors, in the cable's own order.
function cable(idx: PF.Index, record: Instance): Shown {
  const path = record.path;
  const ids = [...(idx.cables.get(path) || [])].sort(byDesignator(idx));
  const size = objectOf(objectOf(record.aspects?.part).diameter);
  const diameter = size.unit === "mm" && typeof size.value === "number" ? size.value : undefined;
  return {
    key: `instances:${path}`,
    lines: {
      name: localName(path),
      type: typeLine(record, "Cable"),
      where: where(record.parent),
      purpose: PF.identity(record).purpose,
    },
    module: null,
    picture: ids.length
      ? {
          ...NO_PICTURE,
          cut: {
            name: localName(path),
            cable: true,
            diameter,
            members: [{kind: "cable", path, conductors: ids, diameter}],
          },
        }
      : NO_PICTURE,
    tabs: otherTabs(
      capital(`${PF.words("electrical").built}s`),
      ids.length ? () => connectionTable(ids.map(id => connectionRow(idx, id, {from: record.parent}))) : null,
      aboutTab({project: projectOf(record), attributes: attributeRows(record), part: partOf(idx, record)}),
      findingsTab(path),
    ),
  };
}
// A net: its name, its class, the connections that build it and the
// ports nothing built reaches. Whether it is open is a finding's to say.
function net(idx: PF.Index, id: string): Shown | null {
  const record = idx.nets.get(id);
  if (!record) return null;
  const ids = [...(idx.netConnections.get(id) || [])].sort(byDesignator(idx));
  const ports = portsOnNet(idx, id),
    reached = new Set(
      ids.flatMap(one => (["a", "b"] as const).flatMap(end => idx.conductors.get(one)?.[end]?.lands || [])),
    );
  const connections =
    ids.length || ports.length
      ? () =>
          connectionTable([
            ...ids.map(one => connectionRow(idx, one, {from: record.owner})),
            ...ports
              .filter(port => !reached.has(port))
              .map((port): Row => {
                const carried = PF.carriedBy(idx, port);
                const {cell, after} = signalCell(idx, {carried, net: id, key: `net|${port}`});
                const label = ctx.netLabel(id);
                return {
                  data: {portId: port, unbuilt: "true"},
                  net: id,
                  signal: carried?.signal.id,
                  after,
                  cells: {
                    via: [viaMark({kind: "open"}), drawn(<span class="via-name net-name">{label}</span>, label)],
                    signal: cell,
                    from: portLink(idx, port, id, record.owner),
                    to: "",
                  },
                };
              }),
          ])
      : null;
  return {
    key: `nets:${id}`,
    lines: {
      name: ctx.netLabel(id),
      type: `${record.domain ? domainLabel(record.domain) : ""} net`,
      where: where(record.owner),
      purpose: record.class ? `class ${record.class}` : "",
    },
    module: null,
    picture: NO_PICTURE,
    tabs: otherTabs(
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
      findingsTab(id),
    ),
  };
}
// A section of a harness: what it carries, between its two ends.
function section(idx: PF.Index, harness: string, id: string): Shown {
  // A pigtail's run stands for the sections of its open leads, `S1+S2`:
  // one run from where they leave, carrying every lead.
  const ids = id.split("+");
  const segments = ids.map(one => idx.harnesses.get(harness)?.segments?.[one]).filter(one => !!one);
  const segment = segments[0];
  const pigtail = ids.length > 1;
  const nodes = idx.harnesses.get(harness)?.nodes || {};
  const end = (node: string) => {
    const one = nodes[node];
    return one?.label || (one?.instance ? relative(one.instance, harness) : node);
  };
  // A pigtail's leads in the order they are marked, W3 before W16.
  const members = segments.flatMap(one => one.members || []);
  if (pigtail)
    members.sort((x, y) =>
      PF.connectionName(idx, x.path).localeCompare(PF.connectionName(idx, y.path), undefined, {numeric: true}),
    );
  const cover = objectOf(idx.harnesses.get(harness)?.covers?.[ids[0]]);
  const sleeve = cover.mpn || cover.designation || cover.kind;
  const cut: CrossSection = {
    name: pigtail ? "Open leads" : id,
    members,
    diameter: pigtail ? undefined : segment?.diameter,
    cover: sleeve ? String(sleeve) : undefined,
  };
  const attributes: Fact[] = [];
  if (typeof segment?.length === "number") attributes.push(["length", `${segment.length} mm`]);
  if (segment?.allowance) attributes.push(["allowance", quantity({value: segment.allowance, unit: "mm"})]);
  if (cut.diameter) attributes.push(["estimated diameter", `${cut.diameter} mm`]);
  if (cut.cover) attributes.push(["cover", cut.cover]);
  if (Array.isArray(cover.expansion)) attributes.push(["cover range", cover.expansion.map(quantity).join(" – ")]);
  const missing = members.filter(m => m.diameter === undefined);
  if (missing.length)
    attributes.push([
      "unknown diameter",
      missing.map(m => (m.kind === "cable" ? localName(m.path) : PF.connectionName(idx, m.path))).join(", "),
    ]);
  const checks = new Set(
    ids.flatMap(key => [`harness-cover:${harness}#${key}.cover`, `harness-layout:${harness}#${key}`]),
  );
  for (const route of idx.harnesses.get(harness)?.routes || [])
    if (route.segments.some(key => ids.includes(key))) checks.add(`route-length:${route.carrier}`);
  const issues = idx.findings.filter(
    f => (f.outcome === "fail" || f.outcome === "insufficient" || f.outcome === "advisory") && checks.has(f.id),
  );
  const to = pigtail ? `${ids.length} open leads` : segment ? end(segment.to) : "";
  return {
    key: `section:${harness}:${id}`,
    lines: {
      name: pigtail ? `${ids.length} open leads` : id,
      type: pigtail ? "Harness pigtail" : "Harness section",
      where: where(harness),
      purpose: segment?.label,
    },
    module: null,
    picture: members.length ? {...NO_PICTURE, cut} : NO_PICTURE,
    tabs: otherTabs(
      "Carries",
      members.length ? () => carriesTable(idx, members, harness) : null,
      aboutTab({
        project: {
          rows: segment
            ? [
                ["from", end(segment.from)],
                ["to", to],
              ]
            : [],
        },
        attributes,
      }),
      findingsList(idx, issues),
    ),
  };
}
// What one would see cutting the harness here: the build's ordered
// members, a cable with its conductors under it, then the loose
// conductors. A conductor is on one node, and its row highlights it; a
// cable's own row is on several and highlights nothing.
function carriesTable(idx: PF.Index, members: {path: string; kind: string; conductors?: string[]}[], harness: string) {
  const cables = members.filter(one => one.kind === "cable"),
    loose = members.filter(one => one.kind !== "cable");
  const conductors = cables.reduce((sum, one) => sum + (one.conductors || []).length, 0) + loose.length;
  const rows: Row[] = [];
  for (const one of cables) {
    rows.push({
      data: {member: one.path},
      className: "member-row",
      cells: {via: link(one.path, relative(one.path, harness))},
    });
    for (const id of one.conductors || [])
      rows.push(connectionRow(idx, id, {className: "member-row core", member: id, from: harness}));
  }
  for (const one of loose)
    rows.push(connectionRow(idx, one.path, {className: "member-row", member: one.path, from: harness}));
  return (
    <>
      <div class="carries-count">
        {`${cables.length} ${cables.length === 1 ? "cable" : "cables"} · ${count(conductors, PF.words("electrical").built)}`}
      </div>
      {connectionTable(rows, "carries")}
    </>
  );
}
// Mounting hardware, a rail or a duct: a part, so it has a part's tabs,
// and its pins and channels are dimmed, as it has none. The layout's
// selection carries what it names and its record, read from the layout.
function mounting(selected: Extract<S.Selection, {kind: "mounting"}>): Shown {
  const stated = selected.record.part;
  const part: JsonObject = stated && typeof stated === "object" && !Array.isArray(stated) ? stated : {};
  const rows = Object.entries(part)
    .filter(([key]) => !["datasheet", "doc", "kind"].includes(key))
    .map(([key, value]): Fact => [key === "mpn" ? "part number" : key, quantity(value) || String(value)]);
  return {
    key: `mounting:${selected.id}`,
    lines: {
      name: selected.what,
      type: PFPanel.partName(selected.record.part),
      where: where(selected.scope),
      purpose: "",
    },
    module: null,
    picture: NO_PICTURE,
    tabs: partTabs(
      null,
      aboutTab({
        part: {
          doc: part.doc ? String(part.doc) : "",
          rows,
          datasheet: typeof part.datasheet === "string" ? part.datasheet : null,
        },
      }),
      NO_FINDINGS,
    ),
  };
}
function describe(): Shown | null {
  const selected = S.selected.value,
    idx = S.indexes.value.merged;
  if (selected.kind === "section" || selected.kind === "mounting") {
    return selected.kind === "section" ? section(idx, selected.scope, selected.id) : mounting(selected);
  }
  if (selected.kind === "connections") {
    const record = idx.connections.get(selected.id);
    if (record) return connection(idx, record);
  }
  if (selected.kind === "nets" && idx.nets.has(selected.id)) return net(idx, selected.id);
  // Nothing selected is the opened module, shown exactly as selecting it
  // from its parent shows it: a module looks the same from both sides.
  const record = idx.instances.get(selected.kind === "instances" ? selected.id : S.scope.value);
  if (!record) return null;
  const kind = kindOf(idx, record.path);
  if (kind === "cable") return cable(idx, record);
  if (kind === "module") return module(idx, record);
  return component(idx, record);
}
// What the sidebar shows. A selection that names nothing in the build
// leaves it as it was.
let last: Shown | null = null;
const shown = computed(() => (last = describe() ?? last));

/** The sidebar's zones, each drawn by itself from the state. The picture
 * is framed, fitted and sized once, here. */
export function start() {
  Tabs.define();
  Edges.define();
  framing = framed($("picture-frame"), () => legible());
  // The view's height: its upper edge is dragged, and the height is kept
  // for every selection after. The tabs keep room over it.
  Edges.sizedBy({pane: $("picture"), state: S.pictureHeight, property: "--picture-height", key: "pf-picture-height"});
  // The side parts are shown from is kept between reloads.
  try {
    const side = localStorage.getItem("pf-side");
    if (side) S.partSide.value = side;
  } catch (_) {
    /* Storage is optional. */
  }
  effect(() => {
    const side = S.partSide.value;
    try {
      localStorage.setItem("pf-side", side);
    } catch (_) {
      /* Storage is optional. */
    }
  });
  render(<Identity />, $("identity"));
  render(<SidebarTabs />, $("tabs"));
  render(<PictureBar />, $("picture-bar"));
  render(<PictureFrame />, $("picture-frame"));
  // What the sidebar shows, as the page says it: the kind of thing
  // selected.
  effect(() => {
    const selected = S.selected.value,
      idx = S.indexes.value.merged;
    $("inspector").dataset.selection =
      selected.kind === "instances" || selected.kind === "connections" || selected.kind === "nets"
        ? kindOf(idx, selected.id, selected.kind) || "none"
        : selected.kind;
  });
  // Following something changes nothing in the picture but which of its
  // ports are marked.
  effect(() => {
    void S.followed.value;
    untracked(() => {
      const {highlight} = ctx,
        traced = highlight.snapshot === "previous" ? ctx.old : ctx.current;
      for (const disc of document.querySelectorAll<SVGElement>("#picture [data-cross-member]"))
        disc.classList.toggle("highlight", highlight.connections.has(disc.dataset.crossMember || ""));
      for (const region of document.querySelectorAll<SVGElement>("#picture :is(.pin-region,.pad)[data-port-id]"))
        region.classList.toggle("highlight", highlight.ports.has(region.dataset.portId || "") && !!traced);
    });
  });
}
