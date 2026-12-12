/* A file's unified diff, read into its hunks and lines, each line with its
 * number on the side it is on: the commit's (old) and the working tree's
 * (new). */

export interface Line {
  kind: "context" | "added" | "removed";
  text: string;
  old: number | null;
  new: number | null;
  edit?: {before: string; changed: string; after: string};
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
  for (const {lines} of out) {
    for (let i = 0; i < lines.length - 1; i++) {
      // Only pair single-line replacements. A run of additions and deletions
      // need not line up, even when both sides have the same number of rows.
      if (
        lines[i].kind === "removed" &&
        lines[i + 1].kind === "added" &&
        lines[i - 1]?.kind !== "removed" &&
        lines[i + 2]?.kind !== "added"
      )
        markEdit(lines[i], lines[i + 1]);
    }
  }
  return out;
}

// Strip the common ends by code point so a mark never splits a surrogate pair.
function markEdit(old: Line, now: Line) {
  const a = Array.from(old.text),
    b = Array.from(now.text);
  const limit = Math.min(a.length, b.length);
  let start = 0,
    end = 0;
  while (start < limit && a[start] === b[start]) start++;
  while (end < limit - start && a.at(-1 - end) === b.at(-1 - end)) end++;
  if (start + end < limit / 2) return;
  const before = a.slice(0, start).join(""),
    after = a.slice(a.length - end).join("");
  const edit = (text: string) => ({before, changed: text.slice(before.length, text.length - after.length), after});
  old.edit = edit(old.text);
  now.edit = edit(now.text);
}
