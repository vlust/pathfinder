// Generated from the Rust types by pathfinder/crates/pf-cli/src/types.rs; do not edit.
// PF_UPDATE_TYPES=1 cargo test --manifest-path pathfinder/Cargo.toml -p pf-cli --bin pf types regenerates it.

/**
 * A connection copper does not make yet, between two pads of one node.
 */
export type Airwire = { node: string, 
/**
 * The two pads' ports, by id.
 */
ports: [string, string], from: [number, number], to: [number, number], };

/**
 * An assembly with its layout read against the design: what a panel
 * drawing and a mounting plan are made from.
 */
export type Arrangement = { assembly: string, panel?: Panel, rails?: { [key in string]?: RailUse }, ducts?: { [key in string]?: DuctUse }, 
/**
 * Each placed instance, by its path in the design.
 */
placed: { [key in string]?: Placed }, 
/**
 * Mounting hardware on the rails that is no instance: end brackets,
 * end covers. On the bill of this assembly.
 */
items?: Array<RailItem>, 
/**
 * Hardware of this assembly the layout says nothing about. It is real
 * and has no recorded position; none is invented.
 */
unplaced?: Array<string>, 
/**
 * What the layout places that this build of the assembly does not
 * contain, said in words. A configured sheet leaves things out; a
 * misspelt path looks the same, so it is never silent.
 */
absent?: Array<string>, estimates?: Array<Estimate>, 
/**
 * The enclosure its sheet states, with what is on each face.
 */
enclosure?: EnclosureUse, source?: string, doc?: string, };

/**
 * The `assembly` aspect: the module is built as one physical unit of `kind`.
 */
export type Assembly = { kind: AssemblyKind } & { [key in string]?: JsonValue };

/**
 * Which physical unit a module is built as.
 */
export type AssemblyKind = "board" | "cabinet" | "harness" | "rack" | "skid" | "strip" | "system";

/**
 * A part joined to another at one of its ports with nothing built between
 * them: a transmitter on a tank's nozzle, a probe in its well. It stands
 * where that port is.
 *
 * Two parts are joined so where a net holds one port of each and nothing
 * else, and no connection builds it. The part with fewer ports in that
 * net's domain is the one attached; of two with as many, the second by
 * path.
 */
export type Attached = { 
/**
 * The part attached, and its port that touches.
 */
part: string, port: string, 
/**
 * The part it is attached to, and the port it touches there.
 */
to: string, at: string, };

/**
 * A made part whose model is older than the file it is made from: made
 * again from its source, it would not be the model drawn.
 */
export type Behind = { 
/**
 * What states it: a part type, or a library part's designation.
 */
part: string, 
/**
 * Its model and its source, as `load()` names them.
 */
model: string, source: string, };

/**
 * One footprint on the board: a part of the design, or the layout's own.
 */
export type BoardFootprint = { 
/**
 * Its reference designator, `U1`.
 */
reference: string, value: string, 
/**
 * The footprint it was made from, `library:name`.
 */
library: string, 
/**
 * Its Zener instance path, as `pcb` wrote it (`S1.C1.C`). None for a
 * footprint placed in KiCad by hand.
 */
path?: string, 
/**
 * The instance of the design it is, by path.
 */
instance?: string, 
/**
 * Its origin on the board.
 */
at: [number, number], 
/**
 * Degrees, counter-clockwise as seen from the front.
 */
rotation: number, 
/**
 * The side it is mounted on. A footprint on the back is mirrored: its
 * graphics and pads below are already so, on the back's layers.
 */
side: BoardSide, 
/**
 * Its attributes as KiCad states them: `smd` or `through_hole`, and
 * `board_only`, `exclude_from_bom`, `dnp` and the like.
 */
attributes?: Array<string>, 
/**
 * What it draws, each on its layer: silkscreen, fabrication drawing,
 * courtyard, and its visible texts.
 */
graphics: Array<Graphic>, pads: Array<Pad>, 
/**
 * Its 3D models, as the footprint places them.
 */
models?: Array<ModelRef>, };

/**
 * A board's layout, read from its KiCad file against the design. Every
 * length is in mm and every point is `[x, y]` in KiCad's frame (y down).
 */
export type BoardLayout = { 
/**
 * The board, by instance path.
 */
assembly: string, 
/**
 * The file it was read from, as the build names it.
 */
file: string, 
/**
 * The board's thickness, as the file states it.
 */
thickness: number, 
/**
 * Every layer the file declares, in the file's order.
 */
layers: Array<Layer>, 
/**
 * The copper layers, front to back: `F.Cu`, `In1.Cu`, …, `B.Cu`.
 */
copper: Array<string>, 
/**
 * The physical stack, front to back, as the file's stackup states it:
 * mask, copper and dielectric with their thickness. Empty when the file
 * states none.
 */
stackup?: Array<Stacked>, 
/**
 * The board's edge (`Edge.Cuts`), chained into closed loops: each loop
 * is the outside of a board or a hole in one. Empty when there is none,
 * or when some of it does not close (see `unclosed`).
 */
outline: Array<Contour>, 
/**
 * Where an `Edge.Cuts` line ends without meeting another: the outline
 * does not close there.
 */
unclosed?: Array<[number, number]>, footprints: Array<BoardFootprint>, 
/**
 * Track segments and arcs.
 */
tracks: Array<Track>, vias: Array<Via>, 
/**
 * Copper zones and rule areas.
 */
zones: Array<Zone>, 
/**
 * What is drawn on the board outside any footprint: `Edge.Cuts` lines,
 * silkscreen, drawings, text.
 */
graphics: Array<Graphic>, 
/**
 * Each KiCad net, by name, with the node of the design it is.
 */
nets: Array<BoardNet>, 
/**
 * The connections copper does not yet make: for each node, the pad
 * pairs that join its separate pieces of copper by the shortest way,
 * as KiCad draws its ratsnest.
 */
ratsnest?: Array<Airwire>, 
/**
 * Copper that joins pads of different nodes.
 */
shorts?: Array<Short>, 
/**
 * Components of the board that no footprint is, by path. They are real
 * and have no place; none is invented.
 */
unplaced?: Array<string>, 
/**
 * Footprints that name an instance this build of the board does not
 * contain, said in words.
 */
absent?: Array<string>, };

/**
 * A KiCad net and the node of the design it is.
 */
export type BoardNet = { 
/**
 * KiCad's name for it, which the tracks, vias and zones on it carry.
 */
name: string, 
/**
 * The node its pads' ports are on, by id; None when they are on no
 * port or on several nodes.
 */
node?: string, };

export type BoardSide = "front" | "back";

/**
 * A body of a system: an assembly that stands somewhere, and the
 * connectors it is reached at from outside.
 */
export type Body = { path: string, 
/**
 * The mating housings inside it whose ports are on its boundary, by
 * path.
 */
connectors: Array<string>, };

/**
 * Where one io field of a module is reached: the ports on its net inside the
 * module, and the ports on it outside. The inside set may have several
 * members; which of them is the plug is a library's judgement.
 */
export type Boundary = { module: string, field: string, net: string, inside: Array<string>, outside: Array<string>, };

/**
 * A build's one output: the design and what was derived from it.
 */
export type Built = { 
/**
 * The layout files read beside the sheets, as authored. They are input
 * like the records are, so a saved build derives the same answers.
 */
layouts?: Layouts, derived: Derived, version: number, root: string, instances: Array<Instance>, ports: Array<Port>, nets: Array<Net>, 
/**
 * The built spans of the nets.
 */
connections?: Array<Connection>, 
/**
 * The library records instances reference by name, written once per
 * type and stored unread.
 */
types?: { [key in string]?: JsonValue }, };

/**
 * A layout file.
 */
export type CabinetLayout = { 
/**
 * The name the assembly gives itself. When stated it has to match, so
 * a file copied beside the wrong sheet says so.
 */
assembly?: string, 
/**
 * Always `mm`: a layout is measured, and its positions are dimensions.
 */
units: string, panel?: Panel, rails?: { [key in string]?: Rail }, ducts?: { [key in string]?: Duct }, 
/**
 * Instances off any rail, by path below the assembly. Placing a module
 * places what it contains.
 */
placements?: { [key in string]?: Placement }, source?: string, doc?: string, };

/**
 * What a pin or a connection carries: one field of one signal.
 */
export type Carried = { 
/**
 * The signal, by id.
 */
signal: string, field: string, };

/**
 * A device's or a module's channel, with the signal it shows.
 */
export type Channel = { 
/**
 * `<instance>#<name>`.
 */
id: string, 
/**
 * The part or module that states it.
 */
instance: string, name: string, interface: string, doc?: string, 
/**
 * In the interface's order: a part's pins, or a module's nets.
 */
fields: Array<Field>, 
/**
 * The signal it shows, by id.
 */
signal?: string, };

/**
 * One circuit a component type states, `Pins(...)`, `Signal(...)` or
 * `Channel(...)`: an entry of its record's `circuits`, by parameter.
 */
export type Circuit = { 
/**
 * The interface's name, as its library exports it.
 */
interface: string, 
/**
 * Where the interface is declared: what tells it apart.
 */
declared: string, 
/**
 * Each field of the interface, in its order, to the marking of its pin.
 */
fields: Array<[string, string]>, role?: Role | null, doc?: string | null, };

export type Comment = { id: number, text: string, on: CommentTarget, state: CommentState, 
/**
 * When it was written, in seconds since the Unix epoch.
 */
created: number, 
/**
 * The commit the sheets were at when it was written.
 */
commit?: Commit, session?: Session, };

/**
 * A change to a comment: its text, or its state.
 */
export type CommentChange = { text?: string | null, state?: CommentState | null, };

export type CommentState = "open" | "sent" | "resolved";

/**
 * What a comment is about, by what it names.
 */
export type CommentTarget = { "kind": "instance", path: string, 
/**
 * The sheet the instance is written in, where the build kept it.
 */
sheet?: string, } | { "kind": "net", id: string, label: string, } | { "kind": "connection", id: string, label: string, } | { "kind": "section", harness: string, id: string, } | { "kind": "mounting", scope: string, id: string, what: string, } | { "kind": "lines", scope: string, file: string, from: number, to: number, quote: string, };

/**
 * The commit of the repository a project's sheets are in, and whether
 * they differ from it.
 */
export type Commit = { id: string, 
/**
 * The project's files differ from the commit: the build is of
 * uncommitted work.
 */
modified: boolean, };

/**
 * A conductor or a pipe of a design, with both ends resolved.
 */
export type Conductor = { 
/**
 * The connection's id.
 */
id: string, 
/**
 * The module that states it.
 */
owner: string, 
/**
 * What is printed on it: its designator, or its name.
 */
designator: string, 
/**
 * `conductor` or `pipe`.
 */
by: string, 
/**
 * The cable it is one of several in.
 */
cable?: string, a: ConductorEnd, b: ConductorEnd, 
/**
 * The connection's attributes.
 */
attributes: { [key in string]?: JsonValue }, };

/**
 * One end of a conductor: where it is, and what it lands on.
 */
export type ConductorEnd = { 
/**
 * `a` or `b`.
 */
name: string, 
/**
 * The end as the connection states it: a port, an io field, or free.
 */
at: ConnectionEnd, 
/**
 * The net the conductor builds; both ends are on it.
 */
net: string, 
/**
 * The ports this end lands on: its own port; for a flying lead, the ports
 * outside the connection's owner on the net its io field names, where it
 * is reached; none for a free end. Several is a junction someone has to
 * decide.
 */
lands: Array<string>, };

/**
 * One built span of a net, between two of its ports: a conductor, a pipe,
 * or two ports that touch.
 */
export type Connection = { 
/**
 * The owner's path, `/connection:`, and a name unique in the owner.
 */
id: string, 
/**
 * The module that states it, or that a tool derived it in.
 */
owner: string, 
/**
 * The net it builds.
 */
net: string, a: ConnectionEnd, b: ConnectionEnd, 
/**
 * What builds it, one word the kernel compares and never enumerates:
 * `conductor`, `pipe`, `mate`.
 */
by: string, 
/**
 * What is printed on it, when anything is: `W1/1`, `L-001`.
 */
designator?: string, 
/**
 * A library record in the design's `types` table, by name.
 */
type?: string, 
/**
 * The instance it is one of several in, a cable, by path.
 */
cable?: string, attributes?: { [key in string]?: JsonValue }, 
/**
 * The source of each attribute that was not authored.
 */
provenance?: { [key in string]?: Provenance }, 
/**
 * Everything that is not connectivity, under the name of its owner.
 */
aspects?: { [key in string]?: JsonValue }, 
/**
 * Where it came from, when the source did not write it.
 */
origin?: Provenance, };

/**
 * One end of a connection.
 */
export type ConnectionEnd = { "port": string } | { "io": string } | "free";

/**
 * The contact a connector brings to a cavity: a termination type, put on
 * every end that lands there and billed with the connector.
 */
export type Contact = { termination: string, gauge?: Array<Size>, parts?: Array<JsonValue>, };

/**
 * A closed loop of the board's edge.
 */
export type Contour = { 
/**
 * The loop's points in order, the first not repeated at the end; arcs
 * and circles are flattened within 5 µm.
 */
points: Array<[number, number]>, 
/**
 * A hole in the board rather than its outside.
 */
hole: boolean, };

/**
 * What every consumer derives from a design, written beside the records so
 * that a viewer which cannot run a derivation still has its answer. It is
 * recomputed on every build and ignored when a saved design is loaded, so it
 * can never become input that contradicts the records it came from.
 */
export type Derived = { 
/**
 * Ports joined transitively through nets.
 */
nodes: Array<Node>, 
/**
 * Where each module's io is reached, inside and outside.
 */
boundaries: Array<Boundary>, 
/**
 * Every conductor and pipe, from the connections, with what each of its
 * two ends lands on.
 */
conductors: Array<Conductor>, 
/**
 * Mated connector pairs, as the wiring has them.
 */
mates: Array<Mate>, 
/**
 * Every signal a part states, with its pins, their nodes and the
 * channel that shows it.
 */
signals?: Array<Signal>, 
/**
 * Every channel a device or a module states, with its pins or nets,
 * their nodes and the signal it shows.
 */
channels?: Array<Channel>, 
/**
 * What each port and connection carries, by its id: one field of one
 * signal. What carries nothing is not listed.
 */
carried?: { [key in string]?: Carried }, 
/**
 * How every conductor end is finished, stated or derived, with its ends
 * resolved and the assembly that builds it, whose bill its parts are on.
 */
terminations?: Array<Termination>, 
/**
 * Each cabinet that has a layout, with its positions
 * resolved and the lengths its wires have to cover.
 */
arrangements?: Array<Arrangement>, 
/**
 * Each rack whose sheet states its elevation: its units, each plate
 * laid out as a cabinet's, its shelves, and its wires' lengths.
 */
racks: Array<Rack>, 
/**
 * Each harness that has a formboard, with the route of everything in it.
 */
harnesses?: Array<Harness>, 
/**
 * Each system: the bodies and parts of its top level and where every
 * run between them lands.
 */
systems?: Array<System>, 
/**
 * Each board that has a layout: its copper, footprints and outline in
 * board coordinates, every pad with the port and node it is, and the
 * connections its copper does not make yet.
 */
boards?: Array<BoardLayout>, 
/**
 * Each assembly that can be shown in 3D: a board, its body, copper and
 * parts as triangles, every solid with the instance or node it is; a
 * rack, its posts, units, plates and parts as boxes.
 */
scenes?: Array<Scene>, 
/**
 * DC current readings before project reserves and validation policy.
 */
power?: Array<PowerReading>, 
/**
 * What every check engine present concluded. With none present, that is
 * each stated requirement, reported as not verified.
 */
findings: Array<Finding>, 
/**
 * What the sheets warned about while they evaluated.
 */
diagnostics?: Array<Diagnostic>, };

/**
 * The `device` aspect: the channels a module states, one per `Channel(...)`
 * on its sheet, in its order.
 */
export type Device = Array<StatedChannel>;

/**
 * Something a sheet said about itself while it evaluated, and where.
 */
export type Diagnostic = { level: Level, at: string, message: string, };

/**
 * The way a drawing flows.
 */
export type Direction = "right" | "left" | "down" | "up";

/**
 * How a parent drawing shows an instance.
 */
export type Draw = "box" | "connection" | "frame";

/**
 * A shape and how it is drawn: its outline stroked `width` wide (none at
 * 0), its inside filled or not.
 */
export type Drawn = { width: number, fill: boolean, } & ({ "shape": "line", start: [number, number], end: [number, number], } | { "shape": "arc", start: [number, number], mid: [number, number], end: [number, number], centre: [number, number], radius: number, } | { "shape": "circle", centre: [number, number], radius: number, } | { "shape": "polygon", points: Array<[number, number]>, } | { "shape": "curve", points: [[number, number], [number, number], [number, number], [number, number]], } | { "shape": "text", text: string, at: [number, number], rotation: number, height: number, width: number, thickness?: number, 
/**
 * `left`, `center` or `right`.
 */
horizontal: string, 
/**
 * `top`, `center` or `bottom`.
 */
vertical: string, mirror?: boolean, bold?: boolean, italic?: boolean, 
/**
 * A font other than KiCad's own, by name.
 */
face?: string, });

/**
 * A hole through a pad.
 */
export type Drill = { 
/**
 * Its centre, which a pad's offset can move off the copper's.
 */
at: [number, number], 
/**
 * `round`, or `slot`: a stadium `size` wide and high, turned with the
 * pad.
 */
shape: string, 
/**
 * Width and height; the diameter twice for a round hole.
 */
size: [number, number], };

/**
 * A wiring duct along its centre line, from one point to another.
 */
export type Duct = { 
/**
 * The duct's part. Its width is the part's.
 */
part?: string, from: [number, number], to: [number, number], 
/**
 * The width of a duct with no part.
 */
width?: number, };

/**
 * A duct, its width, and how much of it is cut.
 */
export type DuctUse = { from: [number, number], to: [number, number], width: number, length: number, part?: JsonValue, };

/**
 * The enclosure an assembly is built in, and its faces.
 */
export type EnclosureUse = { part: JsonValue, 
/**
 * The component the enclosure is, where the schematic makes it one:
 * it is on the bill as that component, not again as mounted.
 */
instance?: string, width: number, height: number, depth: number, faces: { [key in string]?: FaceUse }, 
/**
 * The shafts from switches on the plate to handles on the door.
 */
shafts?: Array<ShaftUse>, };

/**
 * The length a wire has to cover between the two placed parts it joins,
 * and the way it runs to cover it.
 */
export type Estimate = { conductor: string, 
/**
 * The placed instances its two ends are at.
 */
from: string, to: string, 
/**
 * In mm, with no allowance for stripping or routing slack.
 */
length: number, 
/**
 * The way it runs on the plate, in mm from the plate's top left
 * corner: from where end a lands, into the ducts and along them, out
 * at the duct nearest end b, to where end b lands. Every leg is along
 * one axis, so the route is as long as `length`. Empty where an end is
 * on a face of the enclosure, off the plate.
 */
route?: Array<[number, number]>, 
/**
 * The ducts the route runs in, in the order it enters them.
 */
ducts?: Array<string>, 
/**
 * The length the sheet states, in mm, when it states one, or its part
 * does, for a lead a connector is delivered with.
 */
authored?: number, };

/**
 * One face: its size and what is on it.
 */
export type FaceUse = { 
/**
 * Width and height seen from outside, in mm.
 */
size: [number, number], items: Array<OnFace>, };

/**
 * One field of a signal or a channel: the pin it is on, or for a module's
 * channel the net, and the node either is on.
 */
export type Field = { field: string, port?: string, net?: string, node: string, };

export type Fill = { layer: string, points: Array<[number, number]>, };

/**
 * One check's result: which check, about what, with what outcome, and what
 * it used to conclude it.
 */
export type Finding = { id: string, check: string, outcome: Outcome, 
/**
 * Instance paths, port ids and net ids a reader can select.
 */
subjects: Array<string>, message: string, 
/**
 * Stable common cause for checks resolved by the same change.
 */
cause?: string, 
/**
 * The instances and connections the finding is about, resolved from
 * its subjects.
 */
coverage?: Array<string>, domains?: Array<string>, 
/**
 * The source of the quantity the check compared against, when it had
 * a choice: a signal class, a stated requirement, a simulation result.
 */
used?: string, };

/**
 * The hints of one sheet, by domain.
 */
export type Flow = { [key in string]?: Hints };

/**
 * The `footprint` aspect of a component: how it is realised on a board.
 */
export type Footprint = { 
/**
 * The `.kicad_mod` file, as `load()` names a file: `@hardware/footprints/SOIC-8.kicad_mod`.
 */
file?: string, 
/**
 * The Zener module that makes this part, where one does: a generic of
 * Diode's standard library, which then chooses the footprint.
 */
generic?: Generic, };

/**
 * One way a conductor end may be finished to land here, and the
 * termination types that serve it: bare if solid, in one of the ferrules
 * if fine-stranded, two in a twin ferrule.
 */
export type Form = { termination: string, stranding?: string, 
/**
 * How many conductors this form puts into the landing, when not one.
 */
conductors?: number, gauge?: Array<Size>, 
/**
 * The termination types that serve it, in the order they are tried.
 */
terminations?: Array<Offer>, };

/**
 * A formboard file.
 */
export type Formboard = { 
/**
 * The name the harness gives itself, `Harness(name = …)`. When stated
 * it has to match, so a file copied beside the wrong sheet says so.
 */
assembly?: string, units: string, nodes: { [key in string]?: FormboardNode }, 
/**
 * A file beside a sheet that states its sections pins nodes only, and
 * has none.
 */
segments?: { [key in string]?: Segment }, 
/**
 * Where the dimensions came from.
 */
source?: string, doc?: string, };

/**
 * A point of the board. With an `instance` it is where that part of the
 * harness sits; without one it is a breakout, where the bundle divides and
 * no conductor does.
 */
export type FormboardNode = { 
/**
 * A path below the harness: a connector, a splice, or a cable or wire
 * whose free end is here.
 */
instance?: string, 
/**
 * Where the drawing puts it. The sheet is a diagram and not to scale.
 */
at: [number, number], label?: string, };

/**
 * A part seen from the front, in mm in its own frame, y up.
 */
export type FrontView = { 
/**
 * The box its drawn edges span: left, bottom, right, top.
 */
bounds: [number, number, number, number], 
/**
 * Its visible edges as an SVG path, `M x y L x y …`, to 0.01 mm. The
 * y axis runs up, so a drawing with y down flips it.
 */
path: string, 
/**
 * How many edge runs it is made of.
 */
runs: number, 
/**
 * What it covers seen from the front, its silhouette, as an SVG path
 * of closed outlines in mm, y up: a hole through the part is an
 * outline inside another, so a drawing that fills it with the even-odd
 * rule shows what is behind the part through it and nothing else.
 */
fill: string, };

/**
 * One job a module's parts do together, which a schematic frames: the
 * `functions` aspect is a list of them, one per `Function(...)` in the
 * sheet. It builds nothing; it is how the sheet is shown.
 */
export type Function = { 
/**
 * What the job is called: the frame's title.
 */
name: string, 
/**
 * The module's own children that do it, by path.
 */
parts: Array<string>, 
/**
 * What the job is and how it is done, shown inside the frame.
 */
doc?: string, };

/**
 * The `functions` aspect: every job the module's sheet names.
 */
export type Functions = Array<Function>;

export type Gender = "male" | "female";

/**
 * A part made by a Zener module instead of a bare `Component`.
 */
export type Generic = { 
/**
 * The module, as Zener loads it: `@stdlib/generics/Resistor.zen`.
 */
module: string, 
/**
 * Its arguments other than `name` and its pins, as Zener takes them.
 */
args?: { [key in string]?: JsonValue }, 
/**
 * Its io for each port marking: `{"1": "P1", "2": "P2"}`.
 */
pins: { [key in string]?: string }, 
/**
 * The Zener net type an io takes where it is not `Net`, by io:
 * `{"A": "Ground"}` for the anode of Zener's unidirectional `Tvs`. The
 * board's net is cast to it where it is passed.
 */
nets?: { [key in string]?: string }, };

/**
 * Something drawn on one layer.
 */
export type Graphic = { layer: string, width: number, fill: boolean, } & ({ "shape": "line", start: [number, number], end: [number, number], } | { "shape": "arc", start: [number, number], mid: [number, number], end: [number, number], centre: [number, number], radius: number, } | { "shape": "circle", centre: [number, number], radius: number, } | { "shape": "polygon", points: Array<[number, number]>, } | { "shape": "curve", points: [[number, number], [number, number], [number, number], [number, number]], } | { "shape": "text", text: string, at: [number, number], rotation: number, height: number, width: number, thickness?: number, 
/**
 * `left`, `center` or `right`.
 */
horizontal: string, 
/**
 * `top`, `center` or `bottom`.
 */
vertical: string, mirror?: boolean, bold?: boolean, italic?: boolean, 
/**
 * A font other than KiCad's own, by name.
 */
face?: string, });

/**
 * A harness with its board read against the design: what a drawing of the
 * formboard and a cut list are made from.
 */
export type Harness = { assembly: string, 
/**
 * The board as authored, with instances as paths of the design.
 */
nodes: { [key in string]?: FormboardNode }, 
/**
 * The board's segments, with what runs through each, derived.
 */
segments: { [key in string]?: Section }, routes: Array<Route>, 
/**
 * The cover over each section that has one, by segment: cut to the
 * section's length, on the harness's bill.
 */
covers?: { [key in string]?: JsonValue }, 
/**
 * Every label the harness's `Labels` puts on it, derived.
 */
labels?: Array<Label>, 
/**
 * What the board names that this build of the harness does not
 * contain, said in words. A configured sheet leaves things out; a
 * misspelt path looks the same, so it is never silent.
 */
absent?: Array<string>, source?: string, doc?: string, };

/**
 * One thing on a rail, in the order they are snapped on: an instance by its
 * path, a part that is only mounting hardware, or a space left empty.
 */
export type Held = string | { gap: number, } | { part: string, name?: string, };

/**
 * The hints for one domain's Schematic of a sheet.
 */
export type Hints = { direction?: Direction, chains?: Array<Array<string>>, rows?: Array<Array<string>>, columns?: Array<Array<string>>, };

export type HousingRole = "plug" | "receptacle";

/**
 * One file of attribute values from outside the source: what supplied them,
 * and the values, by instance path and attribute name.
 */
export type Input = { source: string, values: { [key in string]?: { [key in string]?: JsonValue } }, };

/**
 * A node of the design tree. Every instance owns nets. A module also owns
 * children and declares io; a component also owns ports.
 */
export type Instance = { path: string, parent: string | null, kind: InstanceKind, 
/**
 * A library record in the design's `types` table, by name.
 */
type?: string, 
/**
 * A module's io: field path to the net it names.
 */
io?: { [key in string]?: string }, attributes?: { [key in string]?: JsonValue }, 
/**
 * The source of each attribute that was not authored.
 */
provenance?: { [key in string]?: Provenance }, 
/**
 * Everything that is not connectivity, under the name of its owner.
 */
aspects?: { [key in string]?: JsonValue }, 
/**
 * Where the instance came from, when the source did not write it: a
 * tool that derived it, or an input that supplied it.
 */
origin?: Provenance, };

export type InstanceKind = "module" | "component";

/**
 * The insulation a landing closes over.
 */
export type Insulation = [Quantity, Quantity] | Unlimited;

/**
 * Two harnesses' housings mated to each other: a place on the drawing
 * that both harnesses land on, each at the other's housing.
 */
export type Joint = { 
/**
 * The two housings' paths, joined by `+`, in path order.
 */
id: string, 
/**
 * The two housings, in path order.
 */
housings: Array<string>, 
/**
 * The harness each housing is in, in the same order.
 */
runs: Array<string>, };

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]?: JsonValue } | null;

/**
 * One label on a harness: its text, derived from designators, the marker
 * it is printed on, what it is on and where on the board.
 */
export type Label = { text: string, part: JsonValue, 
/**
 * A conductor's end, `<connection>#a`, or a cable's side,
 * `<cable>#b`.
 */
on: string, 
/**
 * The board node it is at, where the board places one.
 */
at?: string, };

/**
 * What one port takes.
 */
export type Landing = { 
/**
 * Separate conductors the port takes, each finished on its own.
 */
conductors?: number, gauge?: Array<Size>, insulation?: Insulation, 
/**
 * Strip length, shortest and longest.
 */
strip?: [Quantity, Quantity], forms?: Array<Form>, 
/**
 * The contact the connector brings: the port then takes a net or a
 * conductor, never a termination a sheet states.
 */
contact?: Contact, source?: string, };

/**
 * One layer the board file declares.
 */
export type Layer = { 
/**
 * KiCad's name for it: `F.Cu`, `B.SilkS`, `Edge.Cuts`.
 */
name: string, 
/**
 * `copper`, `silkscreen`, `mask`, `paste`, `adhesive`, `courtyard`,
 * `fabrication`, `edge`, `margin` or `user`.
 */
kind: string, 
/**
 * `front`, `back`, `inner` (an inner copper layer) or `none`.
 */
side: string, 
/**
 * The name the board gives it, where it gives one: `F.Silkscreen`.
 */
user?: string, };

/**
 * What a build read that is not in the design, by the module type each
 * file lies beside: a harness sheet's formboard, and the layout of any
 * other assembly's sheet.
 */
export type Layouts = { formboards?: { [key in string]?: Formboard }, placements?: { [key in string]?: CabinetLayout }, 
/**
 * The library parts the layouts name, as their libraries defined them
 * when the build read them: a rail, a duct, an end bracket. Kept with
 * the build, so a saved one bills and draws the same parts.
 */
parts?: { [key in string]?: JsonValue }, 
/**
 * The wiring each sheet's assemblies were built with, as `pf lock`
 * wrote it: input, like a layout, so a saved build is held to it too.
 */
locks?: { [key in string]?: Lock }, 
/**
 * Attribute values from outside the source, by the file they came from:
 * a measured length, a parameter database. Kept with the build.
 */
inputs?: { [key in string]?: Input }, 
/**
 * The placement hints beside each sheet that has them: the flow its
 * Schematic is arranged in ([`crate::flow`]). Input, like a layout.
 */
flows?: { [key in string]?: Flow }, 
/**
 * The text of the KiCad board each board sheet has
 * ([`pf_board::layout_file`]), as `pcb layout` and whoever placed and
 * routed it left it. Input, like a layout: a saved build reads the same
 * copper and the same embedded models again.
 */
boards?: { [key in string]?: string }, 
/**
 * Each solid's front view, by its file, each with the frame it was
 * seen in: a part type's, or a library part's that is mounting
 * hardware, a rail, a duct, an end bracket. The visible edges of its
 * maker's model and its silhouette, seen as the part stands on its
 * carrier ([`pf_scene::front`]). Input, like a layout: what the model
 * was when the build read it, so a saved build draws the same outline.
 */
views?: { [key in string]?: Array<SolidView> }, 
/**
 * Each made part whose model is older than the file it is made from,
 * as the build found the files. Input, like the views.
 */
behind?: Array<Behind>, 
/**
 * The other types the function that made each lead the design uses
 * makes, by the lead's type: what a build names where a lead its part
 * fixes does not reach. Input, like the parts the layouts name: as
 * their libraries defined them when the build read them.
 */
variants?: { [key in string]?: Array<Variant> }, };

/**
 * One leg of a run on the interconnect drawing: one place it lands.
 */
export type Leg = { 
/**
 * The body or part it lands on; none for an open leg.
 */
on?: string, 
/**
 * The housing it is mated to, for a leg that is a mated connector.
 */
connector?: string, 
/**
 * The run's own housing mated to it, for a leg that is a mated
 * connector.
 */
plug?: string, 
/**
 * The ports its leads land on, for a leg of leads.
 */
ports?: Array<string>, 
/**
 * The io it leaves at, for an open leg.
 */
io?: string, 
/**
 * The connection ends in it.
 */
ends: Array<string>, };

export type Level = "error" | "warning";

/**
 * One library: `@pf`, a named one from `pathfinder.json`, or the
 * project's own `//lib`.
 */
export type Library = { name: string, files: Array<LibraryFile>, };

/**
 * One file of a library.
 */
export type LibraryFile = { 
/**
 * Its path inside the library.
 */
path: string, defines: Array<LibraryType>, 
/**
 * Why it could not be read, when it could not.
 */
error?: string, 
/**
 * The line of this file the error is at, counted from 1, when it is
 * at one: the call that wrote what was refused, not a line of the
 * library it called.
 */
line?: number, };

/**
 * A function that made library types.
 */
export type LibraryGeneric = { name: string, 
/**
 * The file its body is in, as a sheet loads it: `@parts/abb.star`.
 */
file: string, 
/**
 * The line of that file that defines it, counted from 1; none for a
 * function defined inside another.
 */
line?: number, };

/**
 * One type a file defines.
 */
export type LibraryType = { name: string, kind: LibraryTypeKind, 
/**
 * The first line of its doc; none when it has no doc.
 */
doc: string | null, 
/**
 * The line of its file that defines it, counted from 1; none for a
 * sheet, which is the whole file.
 */
line?: number, 
/**
 * What a design that uses it calls it: a component's or a cable's
 * type name, `hardware.IC4`, or a module's sheet, `@hardware/X.star`.
 */
id?: string, 
/**
 * What a constructor says it makes: its type record and the aspects
 * each part it makes carries, as `describe = True` returns them. A
 * part, `Part(...)`, is its own `part` aspect, with no type record.
 */
record?: JsonValue, 
/**
 * The functions that made it, the most general first: the helper or
 * generic its constructor was made by, then a helper that called that
 * one. The types one function made are listed together; a library
 * writes nothing for it (`made_by()`). Empty for a type stated at a
 * file's top level.
 */
made_by?: Array<LibraryGeneric>, 
/**
 * How a sheet uses it, written from what it evaluated to: its
 * `load(...)` line and one call passing exactly what it requires
 * (see [`crate::usage`]); a function's, the example its docstring
 * gives. None for what a sheet does not call.
 */
usage?: string, 
/**
 * A sheet in the library's `tests/` that uses it, as a sheet loads
 * it: a module's worked example.
 */
example?: string, };

/**
 * What a library type is.
 */
export type LibraryTypeKind = "component" | "conductor" | "cable" | "module" | "interface" | "part" | "termination" | "function";

/**
 * A type of the library, by the file that defines it and its name.
 */
export type LibraryTypeRef = { file: string, name: string, };

/**
 * The wiring a sheet's assemblies were built with. `pf lock` writes it from
 * a build; every later build reads it as input, keeps the names and values
 * of the conductors the rule still derives, and reports every difference.
 */
export type Lock = { conductors: Array<LockedConductor>, 
/**
 * How each derived conductor's ends were finished: a port type that
 * would now choose another part is a finding, never a new part on the
 * shop floor.
 */
terminations?: Array<LockedTermination>, };

/**
 * One conductor as built: its two end points, relative to the module that
 * owns it, and the name and values it was given.
 */
export type LockedConductor = { name: string, a: string, b: string, colour?: string, gauge: JsonValue, };

/**
 * One termination as built, at a port, its ends and the port relative
 * to the module that owns them.
 */
export type LockedTermination = { at: string, ends: Array<string>, form: string, parts?: Array<JsonValue>, };

/**
 * Two components with a mating face each on the same nets: derived from the
 * design, never authored. `connectors` are the component paths, sorted.
 */
export type Mate = { id: string, connectors: Array<string>, nets: Array<string>, 
/**
 * Each connector's face ports, in the order of `connectors`.
 */
faces: Array<Array<string>>, 
/**
 * Each cavity of the first face and the one it meets on the second,
 * as ports, by position: spare cavities too.
 */
pairs: Array<[string, string]>, };

/**
 * The `mating` aspect. Written with one face as `{"face": [ports], ...}` and
 * with several, a bulkhead connector's two sides, as `{"faces": [{"ports":
 * [ports], ...}, ...]}`.
 */
export type Mating = { faces: Array<MatingFace> } | (Omit<MatingFace, "ports"> & { face: Array<string> });

/**
 * One mating face of a component: the ports that meet another connector,
 * and what the product states about itself. Absence means unstated, never
 * "mates with anything".
 */
export type MatingFace = { 
/**
 * The component's own ports on this face, by name.
 */
ports: Array<string>, gender?: Gender, 
/**
 * Circuit field to port designation, as allocated.
 */
allocation?: { [key in string]?: string }, family?: string, role?: HousingRole, 
/**
 * Polarisation variant. Two housings of one family in different keys do
 * not mate, so this is part of the identity rather than a note.
 */
key?: string, shell?: string, 
/**
 * The cavity layout two faces must share to mate, `11-35`.
 */
arrangement?: string, 
/**
 * The housing's cavities, one per face port and in the same order.
 */
cavities?: Array<string>, 
/**
 * Face identities, `family/role/key`, this housing is stated to mate.
 */
mates_with?: Array<string>, 
/**
 * This housing's cavity to the mating housing's cavity.
 */
correspondence?: { [key in string]?: string }, source?: string, };

/**
 * One member of a section.
 */
export type Member = { path: string, kind: MemberKind, 
/**
 * A cable's conductors that run through the section, in the cable's
 * own order.
 */
conductors?: Array<string>, 
/**
 * Its outside diameter in mm, where its type states one: a cable's
 * part's `diameter`, a conductor's `insulation`.
 */
diameter?: number, };

/**
 * What runs through a section, as one thing a cut through the harness
 * shows: a cable with its conductors, or a conductor on its own.
 */
export type MemberKind = "cable" | "conductor";

/**
 * Triangles of one colour, in the frame of the item that places them.
 */
export type Mesh = { 
/**
 * Red, green, blue and opacity, each 0 to 1.
 */
color: [number, number, number, number], 
/**
 * Vertex positions, three little-endian `f32` each, as base64.
 */
positions: string, 
/**
 * Vertex normals, as `positions`.
 */
normals: string, 
/**
 * Triangles, three little-endian `u32` vertex indices each, as base64.
 */
indices: string, };

/**
 * A 3D model on a footprint, as KiCad places it: scaled, turned about x,
 * then y, then z by `-rotate`, and moved by `offset`, in the footprint's
 * frame with z out of the side it is on.
 */
export type ModelRef = { 
/**
 * The model as the footprint names it.
 */
file: string, 
/**
 * The embedded file it is, where it is embedded in the board.
 */
embedded?: string, 
/**
 * mm.
 */
offset: [number, number, number], scale: [number, number, number], 
/**
 * Degrees about x, y and z.
 */
rotate: [number, number, number], hidden?: boolean, };

/**
 * An ideal junction of ports within its owner. A module's net is named by
 * the ports on it and may name io fields of the module; a component's net
 * names its own ports.
 */
export type Net = { id: string, owner: string, domain: string, 
/**
 * What the net carries, as a word the kernel stores and never reads:
 * `dc24v`, `pe`. It travels with the net's type into whichever module
 * owns the net, as the domain does.
 */
class?: string, name: string, 
/**
 * Where the net came from, when the source did not write it.
 */
origin?: Provenance, 
/**
 * The owner's own ports this net joins, when the owner is a component.
 */
ports?: Array<string>, 
/**
 * The owner's io fields this net joins inside it, when the owner is a
 * module: what a cable's conductor or a splice inside reaches at each of
 * those doors. Each field still names the net it was given outside.
 */
io?: Array<string>, };

/**
 * A new comment, as the viewer sends it.
 */
export type NewComment = { text: string, on: CommentTarget, };

/**
 * A request as the explorer sends it, and how its session is started.
 */
export type NewRequest = { text?: string, repair?: LibraryTypeRef | null, via: SessionVia, };

/**
 * Ports joined transitively through nets: one piece of metal, one connected
 * volume, one signal. Every net is followed, whoever owns it.
 */
export type Node = { id: string, domain: string, nets: Array<string>, ports: Array<string>, };

/**
 * One termination type a landing names: its sizes and the parts it puts
 * on, as the type states them.
 */
export type Offer = { gauge?: Array<Size>, parts?: Array<JsonValue>, };

/**
 * What sits on one end: how it is finished, by whom, and which other ends
 * share the parts, for a form that takes several.
 */
export type OnEnd = { form: string, parts?: Array<JsonValue>, 
/**
 * The port the parts go into, when the end lands on one.
 */
at?: string, 
/**
 * authored, derived, or input.
 */
origin: string, 
/**
 * The module whose sheet or policy it is.
 */
module: string, 
/**
 * The other ends in the same parts, a twin ferrule's.
 */
with?: Array<string>, 
/**
 * Brought by the component at `at`: a connector's own contact, billed
 * with the connector rather than with the conductor.
 */
brought?: boolean, };

/**
 * One part on a face: its centre in mm from the face's top left corner,
 * seen from outside, and its outline there.
 */
export type OnFace = { 
/**
 * The instance's path, or for mounting hardware its face and place.
 */
id: string, 
/**
 * The part, for mounting hardware that is no instance: a gland, a
 * door handle.
 */
part?: JsonValue, at: [number, number], width: number, height: number, 
/**
 * Its outline is not stated, and is drawn at a nominal size.
 */
nominal?: boolean, 
/**
 * Its front is round, `width` across.
 */
round?: boolean, 
/**
 * For a door handle placed through its switch, the switch it turns.
 */
turns?: string, 
/**
 * For a gland, the cable the sheet says passes it, by its path.
 */
cable?: string, };

/**
 * One part standing in a stack.
 */
export type OnShelf = { path: string, 
/**
 * How high its own underside is above the shelf, in mm: above what is
 * fitted to it and stands lower, a tray it sits in.
 */
bottom: number, 
/**
 * Its size as its part states it: across, up, back.
 */
size: [number | null, number | null, number | null], 
/**
 * Its centre in the rack.
 */
at: [number, number, number], };

/**
 * Ends of a run that leave it at one io field of its owner and land on
 * nothing there: a spare leg nobody has landed yet.
 */
export type Open = { 
/**
 * The io the ends leave at, as its owner names it: `spare`.
 */
io: string, ends: Array<string>, 
/**
 * The run's own housing that leaves there, mated to one outside the
 * system: a vehicle harness's umbilical receptacle.
 */
plug?: string, };

/**
 * What a check concluded. "Insufficient" is a first-class answer: a rule that
 * could not be applied has not been passed, and must never be counted as one.
 */
export type Outcome = "pass" | "fail" | "advisory" | "insufficient" | "not-applicable";

/**
 * A pad: where it is, its copper, its hole and the port it is.
 */
export type Pad = { 
/**
 * Its number on the footprint, which is the marking of the port it is.
 * Empty for a pad that is no pin, such as a mounting hole.
 */
number: string, kind: PadKind, 
/**
 * The centre of its copper shape.
 */
at: [number, number], 
/**
 * Degrees, counter-clockwise as seen from the front, the footprint's
 * rotation included.
 */
rotation: number, 
/**
 * Width and height before rotation.
 */
size: [number, number], drill?: Drill, 
/**
 * Every layer it is on, wildcards spelt out: `*.Cu` is each copper
 * layer.
 */
layers: Array<string>, 
/**
 * Whether its hole is plated: a through-hole pad's is, a
 * non-plated hole's is not, and a surface pad has none.
 */
plated: boolean, 
/**
 * The KiCad net it is on.
 */
net?: string, 
/**
 * The port it is, by id.
 */
port?: string, 
/**
 * The node its port is on, by id: by the sheet, whatever net the
 * layout gives the pad.
 */
node?: string, } & ({ "shape": "circle" } | { "shape": "rect" } | { "shape": "oval" } | { "shape": "roundrect", ratio: number, } | { "shape": "chamfered", ratio: number, chamfer: number, corners: Array<string>, } | { "shape": "trapezoid", delta: [number, number], } | { "shape": "custom", anchor: string, primitives: Array<Drawn>, });

/**
 * What a pad is for.
 */
export type PadKind = "smd" | "thru-hole" | "np-thru-hole" | "connect";

/**
 * The mounting plate everything is fitted to, with its top left corner at
 * the origin: x runs right and y runs down, in mm.
 */
export type Panel = { width: number, height: number, };

/**
 * The `part` aspect: purchased-part identity. Fields stay open, because a
 * purchased part and a generic cable specification say different things.
 */
export type Part = { [key in string]?: JsonValue };

/**
 * One placed instance, resolved.
 */
export type Placed = { 
/**
 * Its centre, in mm from the plate's top left corner.
 */
at: [number, number], rotation?: number, rail?: string, 
/**
 * Where its left edge is along its rail.
 */
offset?: number, 
/**
 * Its size as its part states it, before any rotation, in mm: how
 * much rail it takes, and how tall it stands on the panel.
 */
width?: number, height?: number, 
/**
 * Distance from the mounting face to the back of a fitted part, in mm.
 * Without a measured seat, its hosts locate it only in the panel view.
 */
stand_off?: number, 
/**
 * The placed parts it is fitted into, for a part the layout does not
 * place because it has no place of its own: a bridge, a jumper bar.
 */
on?: Array<string>, };

/**
 * Where one instance sits off a rail: its centre, and how far it is turned.
 */
export type Placement = { at: [number, number], 
/**
 * Clockwise, in degrees.
 */
rotation?: number, };

/**
 * Where a plate is in space, a rack's or a cabinet's: the point of its top
 * left corner as it is seen, the directions its x and y run in, and the
 * one its parts stand out towards, the side it is seen from.
 */
export type PlateFrame = { origin: [number, number, number], right: [number, number, number], down: [number, number, number], out: [number, number, number], };

/**
 * One place on a component where a connection ends, in one domain, on
 * exactly one net owned by an ancestor module.
 */
export type Port = { id: string, instance: string, name: string, domain: string, net: string, };

/**
 * A physical quantity at a pin or rail, independent of policy. The
 * current is a subtotal when inputs are missing. None means no known draw.
 */
export type PowerReading = { at: string, kind: string, current_ma: number | null, estimated_ma: number, unresolved_ma: number, rating_ma: number | null, upstream: Array<string>, subjects: Array<string>, issues: Array<string>, detail: string, };

/**
 * The `presentation` aspect: how a viewer names and draws an instance. Every
 * field is optional and a viewer falls back to what the records say.
 */
export type Presentation = { 
/**
 * What the instance is called in prose: "terminal strip", "cable".
 */
kind?: string, purpose?: string, 
/**
 * The drawing a module opens on.
 */
lens?: string, draw?: Draw, 
/**
 * Symbols by "default" or by the lens they apply to.
 */
symbol?: { [key in string]?: SymbolUse }, 
/**
 * Physical views of the instance's type, by name in the type record.
 */
representations?: Array<string>, };

/**
 * Where an attribute value came from, when it was not written in the sheet.
 * An attribute with no entry is authored. The kernel records the source and
 * resolves nothing.
 */
export type Provenance = { "origin": "input", source: string, } | { "origin": "derived", tool: string, };

/**
 * A measured value in the unit it was supplied in. Units are never converted:
 * numerical equivalence between two units does not prove that a commercial
 * wire size is approved for a crimp contact specified in the other.
 */
export type Quantity = { value: number, unit: string, };

/**
 * A rack with its elevation read against the design: what its build
 * drawing, its bill and its wire lengths are made from.
 */
export type Rack = { assembly: string, part: JsonValue, 
/**
 * Its height in units.
 */
units: number, 
/**
 * How far apart its front and rear posts are, where its part says.
 */
depth?: number, 
/**
 * What is on its posts, front and rear, each from the bottom.
 */
elevation: Array<RackUnit>, 
/**
 * Every plate, by the unit that is it or by `left`, `right`, `door`.
 */
plates?: { [key in string]?: RackPlate }, 
/**
 * Every shelf and drawer, by its unit.
 */
shelves?: { [key in string]?: RackShelf }, 
/**
 * What the rack is built from and its elevation does not place.
 */
unplaced?: Array<string>, 
/**
 * What a plate places that this build does not contain.
 */
absent?: Array<string>, 
/**
 * The wires from one surface to another. A wire on one plate is that
 * plate's, routed through its ducts.
 */
estimates?: Array<Estimate>, };

/**
 * A plate in the rack, a unit's panel or a side or the door, laid out as
 * a cabinet's plate is.
 */
export type RackPlate = { frame: PlateFrame, arrangement: Arrangement, };

/**
 * A shelf or a drawer and what stands on it.
 */
export type RackShelf = { 
/**
 * How wide and deep it is to stand on, in mm.
 */
width: number, depth?: number, 
/**
 * How much height its stacks have: a drawer's own, else up to the
 * next unit above it or the top of the rack.
 */
clear: number, stacks: Array<RackStack>, };

/**
 * Parts standing on one another, from the bottom.
 */
export type RackStack = { 
/**
 * How far its left edge is from the shelf's, in mm.
 */
left: number, parts: Array<OnShelf>, };

/**
 * One thing on the posts.
 */
export type RackUnit = { 
/**
 * Its side and lowest unit, `front-U20`: what its plate or shelf, its
 * findings and its bill line are called.
 */
id: string, side: string, 
/**
 * The lowest unit it takes, from U1 at the bottom, and how many.
 */
at: number, units: number, 
/**
 * The rack's component it is, where it is one.
 */
instance?: string, part: JsonValue, 
/**
 * How far it reaches back from its posts, where its part says.
 */
depth?: number, 
/**
 * The post holes it covers, on its side's posts, from the bottom and
 * the left post first as its side is seen: across the opening's frame
 * as the rack's x runs, and up from the bottom of U1, in mm.
 */
holes: Array<[number, number]>, };

/**
 * A mounting rail, running right from `at`, the left end of its centre
 * line, and what it holds from left to right.
 */
export type Rail = { 
/**
 * The rail's part, as `"@library/file.star:NAME"`.
 */
part?: string, at: [number, number], 
/**
 * Its cut length.
 */
length: number, holds?: Array<Held>, };

/**
 * A part that is mounting hardware and nothing else, where it sits.
 */
export type RailItem = { 
/**
 * What the layout names it, or its rail and its place among the
 * parts there.
 */
id: string, part: JsonValue, rail: string, offset: number, at: [number, number], width?: number, height?: number, };

/**
 * A rail and what is on it.
 */
export type RailUse = { at: [number, number], length: number, part?: JsonValue, 
/**
 * How much panel the profile takes across its run: its part's width,
 * or a TS 35's.
 */
profile: number, 
/**
 * What it holds, left to right: instance paths and item ids.
 */
holds: Array<string>, 
/**
 * The widths of what it holds added up, when every one is stated.
 */
used?: number, };

export type Request = { id: number, 
/**
 * What the reader wrote or pasted.
 */
text: string, 
/**
 * The part to repair; none for a part to add.
 */
repair?: LibraryTypeRef, 
/**
 * When it was asked, in seconds since the Unix epoch.
 */
created: number, session?: Session, };

/**
 * A stated constraint: which check, on which subjects (instance paths, port
 * ids or net ids), with what parameters.
 */
export type Requirement = { check: string, at: Array<string>, params?: { [key in string]?: JsonValue }, };

/**
 * The `requirements` aspect: the constraints a module states with
 * `require()`, in the order it stated them.
 */
export type Requirements = Array<Requirement>;

/**
 * What a circuit of a type is to the part: the part's function, or one of
 * a device's channels.
 */
export type Role = "signal" | "channel";

/**
 * The run of the board one carrier takes.
 */
export type Route = { 
/**
 * What is routed as one thing: a cable, or a conductor on its own.
 */
carrier: string, 
/**
 * The conductors it is made of, by connection id. A conductor on its
 * own is its only one.
 */
conductors: Array<string>, 
/**
 * The nodes its two ends are at, when the board places them.
 */
from?: string, to?: string, 
/**
 * The segments it runs through, in order from `from`.
 */
segments: Array<string>, 
/**
 * Their lengths added up, in mm, when every one of them has a length.
 */
length?: number, 
/**
 * Extra length in mm for conductors and cables, separate from the span.
 */
allowance?: number, 
/**
 * The length it is cut to, in mm, as the design states it.
 */
cut?: number, };

/**
 * One run between bodies and parts.
 */
export type Run = { 
/**
 * The harness's or the cable's path, or the connection's id.
 */
id: string, kind: RunKind, 
/**
 * What is printed on it.
 */
designator: string, 
/**
 * The connections it is made of, in id order.
 */
connections: Array<string>, 
/**
 * Where it lands, in the order of [`Landing`]'s fields.
 */
lands: Array<RunLanding>, 
/**
 * The body or part it leaves: where the first of its connections, in
 * id order, lands with its end `a`. A cable's end A is where its sheet
 * starts it; a harness leaves where it is plugged in.
 */
from?: string, 
/**
 * The ends that leave it at an io field and land on nothing, by field.
 */
open?: Array<Open>, 
/**
 * What the interconnect drawing draws of it, by [`fold`]: one leg per
 * place it lands. A run of two legs is a line, of more a bundle.
 */
legs: Array<Leg>, };

/**
 * What a run is: what is bought and laid as one piece.
 */
export type RunKind = "harness" | "cable" | "conductor" | "pipe" | "cord";

/**
 * One place a run lands: a connector of a body or part, or one of its
 * ports.
 */
export type RunLanding = { 
/**
 * The body or part it lands on.
 */
on: string, 
/**
 * The housing of `on` it is mated to, where it lands on a connector.
 */
connector?: string, 
/**
 * The port of `on` it lands on, where it lands without a connector.
 */
port?: string, 
/**
 * The run's own housing mated to `connector`: a harness's plug.
 */
plug?: string, 
/**
 * The connection ends that land here, `<connection>#a`.
 */
ends: Array<string>, };

/**
 * One assembly's scene.
 */
export type Scene = { 
/**
 * The assembly it shows, by instance path.
 */
assembly: string, 
/**
 * Triangle meshes, each of one colour. An item names the ones it is
 * made of, so a model fitted forty times is stored once.
 */
meshes: Array<Mesh>, 
/**
 * What stands in the scene: each a set of meshes, placed.
 */
items: Array<SceneItem>, 
/**
 * The corners of the box around everything, `[min, max]`. A scene with
 * nothing in it has both corners at the origin.
 */
bounds: [[number, number, number], [number, number, number]], 
/**
 * What the scene leaves out or could not make, in words: a part with no
 * model, a model that would not tessellate.
 */
notes?: Array<string>, };

/**
 * One thing in a scene.
 */
export type SceneItem = { kind: SceneItemKind, 
/**
 * Indices into [`Scene::meshes`].
 */
meshes: Array<number>, 
/**
 * Where the meshes stand: a 4 by 4 matrix, column-major, from the
 * meshes' frame into the scene's.
 */
transform: [number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number], 
/**
 * Where the meshes stand in a part's own frame, for a part placed on a
 * carrier: on its footprint's origin, unturned, its top up, as a view
 * of the part alone shows it. [`Item::transform`] is this, then the
 * placing.
 */
own?: [number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number], 
/**
 * The instance it is, by path: selecting it selects that instance.
 */
instance?: string, 
/**
 * For a part fitted to that instance, a printed tray or a housing,
 * the role it is fitted in: a view of the instance alone can show it
 * apart from its host.
 */
fitted?: string, 
/**
 * The node it is part of, by id: following it follows that node.
 */
node?: string, 
/**
 * The layer it is on, where the assembly has layers (`F.Cu`).
 */
layer?: string, };

/**
 * What an item is, which decides how a viewer draws and picks it.
 */
export type SceneItemKind = "body" | "copper" | "marking" | "part";

/**
 * A segment of the board as built: as authored, with what runs through it.
 */
export type Section = { from: string, to: string, length?: number, 
/**
 * Extra length in mm for conductors and cables, separate from the span.
 */
allowance?: number, label?: string, 
/**
 * The conductors that run through it, derived.
 */
carries: Array<string>, 
/**
 * The same conductors as a cut through the section shows them: cables
 * first, each with its cores, then single wires, each group by
 * designator in natural order (W2 before W10).
 */
members: Array<Member>, 
/**
 * The members whose type states no outside diameter, which a drawing
 * of the cross-section cannot size.
 */
without_diameter?: Array<string>, 
/**
 * The bundle's outside diameter in mm, when every member states its
 * own: the circle that holds their cross sections at a fill of
 * `BUNDLE_FILL`. A rule of thumb for round members, not a measurement.
 */
diameter?: number, };

/**
 * A run of the board between two nodes.
 */
export type Segment = { from: string, to: string, 
/**
 * Its measured length. Without one, nothing routed through it has a
 * routed length.
 */
length?: number, 
/**
 * Extra length in mm for conductors and cables, separate from the span.
 */
allowance?: number, label?: string, 
/**
 * Instances sent through this segment on purpose. Anything named in
 * any segment takes exactly the segments that name it.
 */
carries?: Array<string>, };

/**
 * The session something a reader wrote was given to.
 */
export type Session = { "via": "t3", thread: string, link?: string, } | { "via": "command" };

/**
 * Comments given to a session, and how it is started.
 */
export type SessionStart = { comments: Array<number>, via: SessionVia, };

/**
 * How the reader asked for a session to be started.
 */
export type SessionVia = "t3" | "command";

/**
 * The shaft from a switch on the plate to the handle on the door that
 * turns it.
 */
export type ShaftUse = { 
/**
 * The switch, by its path, and the handle, by its id on the door.
 */
switch: string, handle: string, 
/**
 * Where it comes out of the switch, in mm from the plate's top left
 * corner, and how far out of the plate.
 */
at: [number, number], out: number, 
/**
 * The shaft, as stated or chosen: a library's part, and its length.
 * None where no length the handle takes serves the door's distance.
 */
part?: JsonValue, length?: number, 
/**
 * From the switch's front to the door's outside, in mm: the least the
 * shaft serves, where the plate can be set at a depth.
 */
distance: number, };

/**
 * One sheet as it was read: its file, from the project's folder, its
 * text, and the instances it writes. A schematic and its layout sheet are
 * each one, the schematic naming the other.
 */
export type Sheet = { file: string, text: string, 
/**
 * The schematic's layout sheet, by the label it is kept under here.
 */
layout?: string, 
/**
 * Each instance a statement of this sheet makes, by its name in the
 * module the sheet defines, in the order of its lines. A module of this
 * type, wherever it is used, holds an instance of each name.
 */
writes?: Array<Writes>, 
/**
 * Each name in the file that leads somewhere, as
 * `[line, from, to, file, line, column]`: the line it is on and the
 * columns it spans, and the label of the file it is defined in and the
 * place there. Lines count from 1, columns from 0 in characters. There
 * are many, so each is a row rather than a record.
 */
names?: Array<[number, number, number, string, number, number]>, };

/**
 * Copper that joins pads of more than one node.
 */
export type Short = { nodes: Array<string>, 
/**
 * The ports of the pads on that copper.
 */
ports: Array<string>, };

/**
 * A part's signal, with the channel that shows it.
 */
export type Signal = { 
/**
 * `<instance>#<parameter>`.
 */
id: string, 
/**
 * What a reader calls it: the part's tag, `tag.parameter` where its
 * type states several.
 */
name: string, interface: string, 
/**
 * The part that states it, and the parameter of its type.
 */
instance: string, parameter: string, doc?: string, 
/**
 * In the interface's order.
 */
fields: Array<Field>, 
/**
 * The channel that shows it, by id.
 */
channel?: string, };

/**
 * One accepted conductor size: a size as listed, or a range.
 */
export type Size = { "size": Quantity } | { "range": [Quantity, Quantity] };

/**
 * A model's front view, and the frame it was seen in: a solid's file is
 * stated with one frame in one place and another elsewhere, and each is
 * its own view.
 */
export type SolidView = { right: [number, number, number], up: [number, number, number], 
/**
 * The model point at the part's origin, in mm.
 */
origin: [number, number, number], 
/**
 * How much of the model it draws: `fine`, `calm` or `coarse`.
 */
detail: string, 
/**
 * Not flattened: serde buffers a flattened field, and the exact
 * numbers the workspace keeps do not read back from the buffer.
 */
view: FrontView, };

/**
 * One layer of the physical stack.
 */
export type Stacked = { 
/**
 * The layer's name: a board layer (`F.Cu`) or a dielectric
 * (`dielectric 1`).
 */
name: string, 
/**
 * What it is, as KiCad says it: `copper`, `core`, `prepreg`,
 * `Top Solder Mask`.
 */
kind: string, thickness?: number, material?: string, 
/**
 * A colour as KiCad names it (`Green`, or `#RRGGBBAA`).
 */
color?: string, };

/**
 * One channel a module states over its nets, `Channel(...)` on its sheet.
 */
export type StatedChannel = { 
/**
 * Its name, where it is not over an io: then it is the io's.
 */
name?: string, interface: string, declared: string, 
/**
 * Each field of the interface, in its order, to the net it is.
 */
fields: Array<[string, string]>, doc?: string, };

/**
 * One termination a layout sheet states at a port alone: what every
 * conductor end derived to that port ends in.
 */
export type StatedTermination = { 
/**
 * How the ends are finished: bare, ferrule, twin-ferrule, crimp, lug.
 * A landing table's forms use the same words.
 */
form: string, 
/**
 * The port the parts go into.
 */
at: string, 
/**
 * How many ends one of it takes, when not one: two for a twin ferrule.
 */
conductors?: number, 
/**
 * The parts, each a small part record (`kind`, and what a buyer needs).
 */
parts?: Array<JsonValue>, 
/**
 * authored, derived, or input. Aspects carry no provenance of their own,
 * so the entry does (T7).
 */
origin?: string, };

/**
 * An instance's use of a drawn symbol. The geometry itself is the viewer's
 * to read and to check: it is found under this name in the instance's type
 * record, or given here when the drawing was made for this instance alone.
 */
export type SymbolUse = { name: string, 
/**
 * Which port each anchor reaches. An anchor with no entry reaches
 * the port of its own name.
 */
anchors?: { [key in string]?: string }, definition?: JsonValue, };

/**
 * What a system's top level is made of, and where each run lands.
 */
export type System = { 
/**
 * The system's module.
 */
assembly: string, 
/**
 * Its child modules that are not harnesses, by path.
 */
bodies: Array<Body>, 
/**
 * Its child components that are not cables, by path.
 */
parts: Array<string>, 
/**
 * Everything that runs between its bodies and parts, by id.
 */
runs: Array<Run>, 
/**
 * Each part joined to another part at a port with nothing built
 * between them, by part.
 */
attached?: Array<Attached>, 
/**
 * Where two of its harnesses plug into each other, by id.
 */
joints?: Array<Joint>, };

/**
 * A termination with its ends resolved and its assembly found.
 */
export type Termination = { 
/**
 * The module that stated it.
 */
module: string, form: string, at?: string, ends: Array<string>, parts?: Array<JsonValue>, origin: string, 
/**
 * Who builds it, and whose bill its parts are on: the lowest common
 * assembly of its ends' conductors, or the component's for a contact
 * it brings.
 */
assembly: string, 
/**
 * Brought by the component at `at`, a connector's own contact.
 */
brought?: boolean, };

/**
 * The `terminations` aspect: a module's list.
 */
export type Terminations = Array<StatedTermination>;

/**
 * A track: a segment or an arc of copper on one layer.
 */
export type Track = { layer: string, width: number, net?: string, } & ({ "shape": "line", start: [number, number], end: [number, number], } | { "shape": "arc", start: [number, number], mid: [number, number], end: [number, number], centre: [number, number], radius: number, } | { "shape": "circle", centre: [number, number], radius: number, } | { "shape": "polygon", points: Array<[number, number]>, } | { "shape": "curve", points: [[number, number], [number, number], [number, number], [number, number]], } | { "shape": "text", text: string, at: [number, number], rotation: number, height: number, width: number, thickness?: number, 
/**
 * `left`, `center` or `right`.
 */
horizontal: string, 
/**
 * `top`, `center` or `bottom`.
 */
vertical: string, mirror?: boolean, bold?: boolean, italic?: boolean, 
/**
 * A font other than KiCad's own, by name.
 */
face?: string, });

export type Unlimited = "unlimited";

/**
 * A type the function that made a lead makes: what a sheet calls it, and
 * its part.
 */
export type Variant = { name: string, part: JsonValue, };

/**
 * A via: a plated hole joining copper layers.
 */
export type Via = { at: [number, number], 
/**
 * The copper ring's outer diameter.
 */
diameter: number, drill: number, 
/**
 * The first and last copper layer it joins, front to back; every
 * copper layer between them is joined too.
 */
layers: [string, string], 
/**
 * `through`, `blind`, `buried` or `micro`.
 */
kind: string, net?: string, };

/**
 * An instance a sheet writes: its name in the module, and the first and
 * last line of the statement that makes it, counted from 1.
 */
export type Writes = { from: number, to: number, name: string, };

/**
 * A zone: copper poured within an outline, or a rule area that keeps
 * copper out.
 */
export type Zone = { name?: string, net?: string, layers: Array<string>, 
/**
 * The outline it was drawn with: one ring, or more where it has holes.
 */
outline: Array<Array<[number, number]>>, 
/**
 * The copper KiCad poured, as filled rings on their layer. A ring may
 * touch itself: KiCad joins a fill's holes to its outside by slits.
 * Empty when the zone was never filled, or keeps copper out.
 */
fills: Array<Fill>, 
/**
 * A rule area rather than copper.
 */
keepout?: boolean, };
