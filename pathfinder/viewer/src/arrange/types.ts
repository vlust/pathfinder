/* What the arranger is given and what it answers, in the viewer's words:
 * boxes with pins on their sides, frames that boxes stand in, wires between
 * pins on nets, and the hints a sheet states. Nothing here knows the DOM or
 * any other layouter's options. */

export type Side = "WEST" | "EAST" | "NORTH" | "SOUTH";
export type Direction = "right" | "left" | "down" | "up";
export interface Point {
  x: number;
  y: number;
}
export interface Rect extends Point {
  width: number;
  height: number;
}
/** Room kept clear around a box: its caption above, a tag beside a pin. */
export interface Margin {
  top?: number;
  right?: number;
  bottom?: number;
  left?: number;
}

/** A place a wire ends on a box. A pin with no side is turned by the
 * arranger to face what it meets. */
export interface Pin {
  id: string;
  side?: Side;
  /** Pins of one group on a box face one way together. */
  group?: string;
  /** Where a free pin starts out, before the arranger has seen the sheet. */
  prefer?: Side;
}
/** Where a box's pins stand once their sides are known, and how big that
 * makes it. `at` is along the side, from the top (west, east) or the left
 * (north, south); `depth` is how far in from the side the wire ends. */
export interface Shape {
  width: number;
  height: number;
  pins: ReadonlyMap<string, {side: Side; at: number; depth?: number}>;
  margin?: Margin;
}
export interface Box {
  id: string;
  /** The frame the box stands in, none on the sheet itself. */
  frame?: string | null;
  pins: Pin[];
  /** Two groups of pins that face away from each other: a connector's
   * mating face and its wires. */
  apart?: [string, string][];
  /** The least room between this box and its neighbours across the flow,
   * where a small box (a tag) needs less than a part does. */
  clearance?: number;
  /** The box's shape once every pin has a side. */
  shape(sides: ReadonlyMap<string, Side>): Shape;
}
/** A module drawn open, or a function: a frame around the boxes in it. */
export interface Frame {
  id: string;
  frame?: string | null;
  /** The room inside the frame's edge; its head is the top. */
  padding: Required<Margin>;
  minWidth?: number;
  minHeight?: number;
}
/** A line between two pins. Wires on one net share their runs, and where
 * they part a junction says so. */
export interface Wire {
  id: string;
  a: string;
  b: string;
  net?: string;
  /** The room a wire's name takes beside it. */
  label?: {width: number; height: number};
}
/** What a sheet's author asked of the arrangement, by box. */
export interface Hints {
  /** Each box stands before the next, along the flow. */
  chains?: string[][];
  /** Boxes along the flow, in order, on one line. */
  rows?: string[][];
  /** Boxes across the flow, in one rank, in order. */
  stacks?: string[][];
}
export interface Spacing {
  /** Between two boxes across the flow. */
  box: number;
  /** Between a box and a wire passing it. */
  boxWire: number;
  /** Between two wires running side by side. */
  wire: number;
  /** The least room between two ranks of boxes. */
  rank: number;
  /** Between the separate drawings one sheet is packed from. */
  piece: number;
}
export interface Graph {
  direction?: Direction;
  boxes: Box[];
  frames?: Frame[];
  wires: Wire[];
  hints?: Hints;
  spacing?: Partial<Spacing>;
  /** An earlier arrangement of this sheet, which this one keeps close to. */
  previous?: Memory | null;
}

/** A box placed: where it stands and where each of its pins is. */
export interface PlacedBox extends Rect {
  pins: Map<string, Point & {side: Side}>;
  margin: Required<Margin>;
}
export interface RoutedWire {
  points: Point[];
  label?: Rect;
}
export interface Junction extends Point {
  /** The wire that runs on through the point. */
  wire: string;
}
/** What the arranger remembers of a sheet, to keep the next one close. */
export interface Memory {
  /** Each box's order across the flow and its rank, by box. */
  boxes: Map<string, {rank: number; across: number}>;
}
export interface Drawing {
  width: number;
  height: number;
  boxes: Map<string, PlacedBox>;
  frames: Map<string, Rect>;
  wires: Map<string, RoutedWire>;
  junctions: Junction[];
  /** The side every pin was given. */
  sides: Map<string, Side>;
  memory: Memory;
}
