import type {Arrangement, Built} from "./design.gen.ts";
// What this page reads of the `bench` record pf-build writes into it. The
// record is JSON the build assembles by hand, so its values are read for
// what they turn out to be: any of them may be missing.
/** A quantity as the build writes it: a value and its unit. */
export interface Amount {
  value: number;
  unit?: string;
}
/** A part as its record states it. */
export interface BenchPart {
  mpn?: unknown;
  designation?: unknown;
  kind?: unknown;
  standard?: unknown;
  manufacturer?: unknown;
  spec?: {conductors?: Record<string, {gauge?: unknown; colour?: unknown}>} | string;
}
/** One line of the bill: a part, how many, and where each is. */
interface BillItem {
  part?: BenchPart;
  quantity: number;
  total_length?: Amount;
  instances?: unknown[];
  mounted?: unknown[];
  labels?: unknown[];
  parts?: unknown[];
  terminations?: unknown[];
}
/** How one end of a conductor is finished. */
export interface Finished {
  form?: string;
  parts?: BenchPart[];
}
/** A conductor's end as the wire list states it: where it lands, and how
 * it is finished. */
export interface WireEnd extends Finished {
  lands?: {part: string; port: string; strip?: [Amount, Amount]}[];
}
/** One assembly as a bench builds it: a harness or a cabinet, with its
 * tables. */
export interface Bench {
  assembly: string;
  revision: string;
  drawing: Built;
  failed?: Record<string, string[]>;
  has_layout?: boolean;
  name?: string | null;
  sheet?: string | null;
  kind: "harness" | "cabinet" | "rack";
  bill?: BillItem[];
  cutlist?: {
    designator?: string;
    instance?: string;
    connection?: string;
    part?: BenchPart;
    length?: Amount;
    route?: {length?: Amount; segments?: string[]};
  }[];
  terminations?: Connector[];
  other?: Connector[];
  leads?: Record<string, Finished & {free: boolean}>;
  layout?: Omit<Arrangement, "assembly"> & {parts: Record<string, {name: string; part?: BenchPart; purpose?: string}>};
  labels?: {text: string; part?: BenchPart; at?: string; on?: string}[];
  wires?: {
    connection: string;
    conductor: string;
    colour?: string;
    gauge?: Amount;
    length?: Amount;
    from?: WireEnd;
    to?: WireEnd;
  }[];
  strips?: {
    strip: string;
    rail: string;
    blocks?: {
      instance: string;
      block: string;
      purpose?: string;
      points?: {point: string; wires?: {conductor: string; to: string[]}[]; fitted?: string[]}[];
    }[];
  }[];
}

interface Connector {
  connector: string;
  designator: string;
  part?: BenchPart;
  rows?: Cavity[];
}
export interface Cavity extends Finished {
  cavity: string;
  conductor?: string;
  connection?: string;
  end?: string;
  spare?: boolean;
  colour?: string;
  gauge?: Amount;
  length?: Amount;
  cable?: string;
  pair?: string;
  layers?: string[];
  marker?: string;
  destinations?: {instance: string; name: string}[];
  strip?: [Amount, Amount];
}

const UNITS: Record<string, string | undefined> = {mm2: "mm²"};
const isAmount = (value: unknown): value is Amount => !!value && typeof value === "object" && "value" in value;
const size = (value: unknown) =>
  isAmount(value) ? `${value.value} ${UNITS[value.unit ?? ""] ?? value.unit ?? ""}`.trim() : "";
const text = (value: unknown) => (typeof value === "string" ? value : typeof value === "number" ? String(value) : "");
const strip = (range?: readonly (Amount | undefined)[]) =>
  !Array.isArray(range)
    ? ""
    : range[0]?.value === range[1]?.value
      ? size(range[0])
      : `${range[0]?.value}–${size(range[1])}`;
// A part by what orders it: its part number and designation; a generic
// part by its kind and what its spec says, a wire by its size and colour.
function part(one: BenchPart | null | undefined) {
  if (!one) return "";
  const named = [text(one.mpn), text(one.designation)].filter(Boolean).join(" ");
  if (named) return named;
  const cores = Object.values((one.spec && typeof one.spec === "object" ? one.spec.conductors : undefined) || {});
  const spec =
    cores.length === 1 ? [size(cores[0].gauge), text(cores[0].colour)].filter(Boolean).join(" ") : text(one.spec);
  return [text(one.kind), spec, text(one.standard)].filter(Boolean).join(" ");
}
const local = (path: string | null | undefined, assembly: string) =>
  path?.startsWith(`${assembly}/`) ? path.slice(assembly.length + 1) : path || "";

export {local, part, size, strip, text};
