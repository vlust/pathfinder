/* The workspace's marks, drawn on a 20 grid in the viewer's line weight:
 * each environment of the rail, and the few actions it offers. */
const PATHS = {
  // A schematic: two parts and the net between them.
  design: "M3 6h4v8H3zM13 6h4v8h-4zM7 8h6M7 12h3v-4",
  // A library: a shelf of types.
  library: "M3 4h3v12H3zM8 4h3v12H8zM13.2 4.6l2.8-.8 3 11.4-2.8.8z",
  // Changes: what was and what is, side by side.
  changes: "M6 3v14M14 3v14M3 6h6M3 14h6M11 10h6M14 7v6",
  // Simulation: a response over time.
  simulation: "M2 15h16M2 15c3 0 3-10 6-10s3 7 5 7 2-3 5-3",
  // Threads: a speech bubble.
  threads: "M3 4h14v9H9l-4 3v-3H3z",
  theme: "M10 3a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM10 3v14",
  close: "M5 5l10 10M15 5L5 15",
  back: "M12 4l-6 6 6 6",
  external: "M8 4H4v12h12v-4M11 3h6v6M17 3l-8 8",
  discard: "M4 10a6 6 0 1 0 2-4.5M4 3v3.5h3.5",
  ask: "M3 4h14v9H9l-4 3v-3H3zM10 6.5v4M8 8.5h4",
  chevron: "M6 8l4 4 4-4",
} as const;
export type IconName = keyof typeof PATHS;

export function Icon({name, size = 18}: {name: IconName; size?: number}) {
  return (
    <svg class={`icon-${name}`} width={size} height={size} viewBox="0 0 20 20" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  );
}
