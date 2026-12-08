/* A file's unified diff, read into its hunks and lines, each line with its
 * number on the side it is on: the commit's (old) and the working tree's
 * (new). */

export interface Line {
  kind: "context" | "added" | "removed";
  text: string;
  old: number | null;
  new: number | null;
}
export interface Hunk {
  header: string;
  /** What git says the hunk is in: the line above it that names a scope. */
  section: string;
  lines: Line[];
}

const HEADER = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@ ?(.*)$/;

export function hunks(patch: string): Hunk[] {
  const out: Hunk[] = [];
  let hunk: Hunk | null = null,
    old = 0,
    now = 0;
  for (const text of patch.split("\n")) {
    const header = HEADER.exec(text);
    if (header) {
      old = Number(header[1]);
      now = Number(header[2]);
      hunk = {header: text, section: header[3] || "", lines: []};
      out.push(hunk);
      continue;
    }
    if (!hunk || text.startsWith("\\")) continue;
    if (text.startsWith("+")) hunk.lines.push({kind: "added", text: text.slice(1), old: null, new: now++});
    else if (text.startsWith("-")) hunk.lines.push({kind: "removed", text: text.slice(1), old: old++, new: null});
    else if (text.startsWith(" ")) hunk.lines.push({kind: "context", text: text.slice(1), old: old++, new: now++});
  }
  return out;
}
