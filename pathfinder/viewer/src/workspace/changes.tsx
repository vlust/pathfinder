/* Review one design at a time. Picking a record selects it on the live drawing
 * and locates its source when the reader switches to Files. */
import {useEffect, useRef, useState} from "preact/hooks";
import * as Api from "./api.ts";
import {hunks, type Line} from "./diff.ts";
import {viewer, whenReady} from "./frames.tsx";
import {Icon} from "./icons.tsx";
import * as S from "./state.ts";

const PLURAL: Record<string, string> = {
  instance: "instances",
  port: "ports",
  net: "nets",
  connection: "connections",
};
const SIGN = {added: "+", removed: "−", changed: "~"} as const;
const STATUS = {added: "A", deleted: "D", renamed: "R", modified: "M"} as const;
const localName = (id: string) => id.split("/").at(-1) || id;
const short = (commit: string) => commit.slice(0, 7);
/** A field's value as written: a quantity with its unit, a list joined,
 * anything else as its JSON. */
const value = (v: unknown): string => {
  if (v === null || v === undefined) return "—";
  if (typeof v === "string") return v;
  if (typeof v === "object" && !Array.isArray(v) && "value" in v) {
    const {value: amount, unit} = v as {value: unknown; unit?: unknown};
    if (typeof amount === "number" || typeof amount === "string") return `${amount} ${unit ?? ""}`.trim();
  }
  if (Array.isArray(v) && v.every(one => one === null || typeof one !== "object")) return v.join(", ");
  return JSON.stringify(v);
};

// --- Picking a change -------------------------------------------------------------
/** Show a record in the drawing, and the line it is written at. */
function pick(design: string, kind: string, id: string) {
  S.showDrawing();
  S.picked.value = {design, kind, id};
  S.scrolledTo.value = null;
  const plural = PLURAL[kind];
  if (!plural) return;
  whenReady(`design:${design}`, view => {
    view.select(plural, id);
    if (kind !== "instance") return;
    const at = view.writtenAt(id);
    if (at && S.design.value === design) S.scrolledTo.value = {path: S.fileOf(design, at.file), line: at.line};
  });
}

// --- The commit ------------------------------------------------------------------
function BasePicker() {
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const outside = (event: Event) => {
      if (!menu.current?.contains(event.target as Node)) setOpen(false);
    };
    const onEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", onEscape);
    const close = () => setOpen(false);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("blur", close);
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", onEscape);
    };
  }, [open]);
  const [references, setReferences] = useState<{
    branch: string | null;
    branches: {name: string; commit: string; when: string; subject: string}[];
    commits: {name: string; commit: string; when: string; subject: string}[];
  } | null>(null);
  const base = S.changes.value?.base,
    reference = S.changes.value?.reference ?? "HEAD";
  const choose = (name: string) => {
    setOpen(false);
    Api.chooseBase(name);
  };
  return (
    <div class="base" ref={menu}>
      <button
        type="button"
        class="base-button"
        aria-expanded={open}
        title={base ? `Compare with ${reference} · ${base.subject}` : "Choose comparison commit"}
        onClick={async () => {
          setOpen(!open);
          // Read each time it opens: a commit made since is one to choose.
          if (!open)
            try {
              setReferences(await Api.call("GET", "/workspace/references"));
            } catch (error) {
              setOpen(false);
              S.said.value = {text: (error as Error).message, error: true};
            }
        }}
      >
        <span class="base-ref">{reference}</span>
        {base ? <span class="base-commit">{short(base.commit)}</span> : null}
        {base ? <span class="base-subject">{base.subject}</span> : null}
        <Icon name="chevron" size={14} />
      </button>
      {open ? (
        <div class="base-menu" role="menu">
          {reference !== "HEAD" ? (
            <button type="button" role="menuitem" onClick={() => choose("HEAD")}>
              <span class="base-ref">HEAD</span>
              <span class="base-subject">the last commit</span>
            </button>
          ) : null}
          {references?.branches.length ? <div class="menu-key">Branches</div> : null}
          {references?.branches.map(one => (
            <button key={one.name} type="button" role="menuitem" onClick={() => choose(one.name)}>
              <span class="base-ref">{one.name}</span>
              <span class="base-subject">{one.subject}</span>
            </button>
          ))}
          {references?.commits.length ? <div class="menu-key">Commits</div> : null}
          {references?.commits.map(one => (
            <button key={one.commit} type="button" role="menuitem" onClick={() => choose(one.commit)}>
              <span class="base-commit">{one.commit}</span>
              <span class="base-subject">{one.subject}</span>
              <span class="base-when">{one.when}</span>
            </button>
          ))}
          {references ? null : <div class="menu-key">Reading…</div>}
        </div>
      ) : null}
    </div>
  );
}

function DesignRecords({name}: {name: string}) {
  const changes = S.changes.value?.designs[name];

  const [all, setAll] = useState(false);
  if (!changes || (!changes.records.length && !changes.findings.length)) return null;
  const main = changes.records.filter(one => one.kind !== "type" && one.kind !== "port");
  const compact = (main.length ? main : changes.records).slice(0, 8);
  const shown = all ? changes.records : compact;
  const findings = all ? changes.findings : changes.findings.slice(0, 3);
  const extra =
    changes.records.length + changes.findings.length - compact.length - Math.min(3, changes.findings.length);
  const picked = S.picked.value;
  return (
    <section class="list-section" data-design={name}>
      {findings.map(finding => (
        <button
          type="button"
          key={finding.id}
          class="record finding"
          data-after={finding.after ?? "gone"}
          title={finding.message}
          onClick={() => finding.subjects[0] && pick(name, "instance", finding.subjects[0])}
        >
          <span class="record-sign">!</span>
          <span class="record-kind">{finding.check}</span>
          <span class="record-id">
            {finding.before ?? "new"} → {finding.after ?? "gone"}
          </span>
        </button>
      ))}
      {shown.map(record => (
        <div class="record-group" key={`${record.kind}|${record.id}`}>
          <button
            type="button"
            class="record"
            data-change={record.change}
            aria-current={picked?.design === name && picked.kind === record.kind && picked.id === record.id}
            title={record.id}
            onClick={() => pick(name, record.kind, record.id)}
          >
            <span class="record-sign">{SIGN[record.change]}</span>
            <span class="record-kind">{record.kind}</span>
            <span class="record-id">{localName(record.id)}</span>
          </button>
          {record.fields?.length &&
          picked?.design === name &&
          picked.kind === record.kind &&
          picked.id === record.id ? (
            <ul class="fields">
              {record.fields.map(field => (
                <li key={field.field}>
                  <span class="field-name">{field.field}</span>
                  <span class="field-old">{value(field.old)}</span>
                  <span class="field-arrow">→</span>
                  <span class="field-new">{value(field.new)}</span>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ))}
      {extra > 0 ? (
        <button type="button" class="link more" onClick={() => setAll(!all)}>
          {all ? "Show fewer" : `+${extra} more`}
        </button>
      ) : null}
    </section>
  );
}

function LineRow({file, line, lines}: {file: S.FileChange; line: Line; lines: Line[]}) {
  const sheet = S.sheetOf(file.path);
  const number = line.new;
  const target = S.scrolledTo.value;
  const design = S.current.value;
  const anchor = design ? S.forDesign(design.name).target.value?.on : null;
  const selected =
    anchor?.kind === "lines" &&
    anchor.file === sheet?.label &&
    number !== null &&
    number >= anchor.from &&
    number <= anchor.to;
  function ask(extend: boolean) {
    if (!sheet || !design || number === null) return;
    const previous =
      extend && anchor?.kind === "lines" && anchor.file === sheet.label && lines.some(row => row.new === anchor.from)
        ? anchor
        : null;
    const from = Math.min(previous?.from ?? number, number),
      to = Math.max(previous?.to ?? number, number);
    const quote = lines
      .filter(row => row.new !== null && row.new >= from && row.new <= to)
      .map(row => row.text)
      .join("\n");
    S.compose(design.name, {
      label: `${sheet.label}:${from}${from === to ? "" : `–${to}`}`,
      on: {kind: "lines", scope: design.instance ?? "plant", file: sheet.label, from, to, quote},
    });
  }
  return (
    <tr
      class={`line ${line.kind}`}
      data-new={number ?? undefined}
      onClick={event => {
        if (
          !sheet ||
          number === null ||
          (event.target as Element).closest("button") ||
          window.getSelection()?.toString()
        )
          return;
        const id = viewer(`design:${sheet.design}`)?.instanceAt(sheet.label, number);
        if (id) {
          pick(sheet.design, "instance", id);
        }
      }}
      data-target={(target?.path === file.path && target.line === number) || undefined}
      data-chosen={selected || undefined}
    >
      <td class="no">{line.old ?? ""}</td>
      <td class="no">{number ?? ""}</td>
      <td class="gutter">
        {number !== null && sheet && (
          <button
            class="ask-line"
            type="button"
            aria-label={`Ask about line ${number}`}
            title="Ask about this line · Shift-click to extend"
            onClick={e => ask(e.shiftKey)}
          >
            +
          </button>
        )}
      </td>
      <td class="code">
        <span class="sign">{line.kind === "added" ? "+" : line.kind === "removed" ? "−" : " "}</span>
        {line.edit ? (
          <>
            {line.edit.before}
            {line.edit.changed && <mark>{line.edit.changed}</mark>}
            {line.edit.after}
          </>
        ) : (
          line.text
        )}
      </td>
    </tr>
  );
}

export function Sheets() {
  const files = S.files.value;
  const to = S.scrolledTo.value;
  const file = files.find(one => one.path === to?.path) ?? files[0];
  const pane = useRef<HTMLElement>(null);
  useEffect(() => {
    const line = pane.current?.querySelector("tr[data-target]");
    if (line) line.scrollIntoView({block: "center"});
    else pane.current?.scrollTo(0, 0);
  }, [file?.path, to?.line]);
  if (!file) return null;
  const all = hunks(file.patch);
  return (
    <section class="changes-code" ref={pane} aria-label="Sheets">
      <article class="file-diff">
        <header class="file-head">
          <button type="button" class="back-to-design" onClick={S.showDrawing}>
            ← Design
          </button>
          <span class="file-status" data-status={file.status}>
            {STATUS[file.status]}
          </span>
          <select
            aria-label="Changed file"
            value={file.path}
            onChange={event => {
              S.scrolledTo.value = {path: event.currentTarget.value, line: 0};
            }}
          >
            {files.map(item => (
              <option key={item.path} value={item.path}>
                {item.from ? `${item.from} → ` : ""}
                {item.path}
              </option>
            ))}
          </select>
          {!S.sheetOf(file.path) && <span class="shared">Shared</span>}
          <span class="file-counts">
            <span class="added">+{file.additions}</span> <span class="removed">−{file.deletions}</span>
          </span>
        </header>
        {!all.length && <p class="empty">{file.binary ? "Binary file" : "No line changes"}</p>}
        <table class="hunks">
          {all.map(hunk => (
            <tbody key={hunk.header}>
              <tr class="hunk-head">
                <td colSpan={3} />
                <td>{hunk.section || hunk.header}</td>
              </tr>
              {hunk.lines.map((line, n) => (
                <LineRow key={n} line={line} file={file} lines={hunk.lines} />
              ))}
            </tbody>
          ))}
        </table>
      </article>
    </section>
  );
}

/** A direct route to the diff, even when the conversation is closed. */
export function DiffButton() {
  const files = S.files.value;
  if (!files.length) return null;
  const added = files.reduce((n, file) => n + file.additions, 0);
  const removed = files.reduce((n, file) => n + file.deletions, 0);
  const open = S.showingDiff.value;
  return (
    <button
      class="diff-toggle"
      type="button"
      aria-pressed={open}
      title={open ? "Back to the drawing" : "Review source changes"}
      onClick={() => {
        if (open) S.showDrawing();
        else {
          S.environment.value = "changes";
          if (matchMedia("(max-width:1050px)").matches) S.threadsOpen.value = false;
        }
      }}
    >
      <Icon name="changes" size={15} />
      <span>
        {files.length} {files.length === 1 ? "file" : "files"}
      </span>
      <span class="added">+{added}</span>
      <span class="removed">−{removed}</span>
    </button>
  );
}

/** Git state belongs to this design's conversation. The live viewer already
 * marks additions, removals and changed values as its graph updates. */
export function GitReview({design}: {design: S.DesignSummary}) {
  const git = S.summary.value?.git;
  if (!git) return null;
  const files = S.files.value;
  const count = S.records.value;
  const approve =
    S.session.value?.thread &&
    S.summary.value?.sessions.t3 === "here" &&
    design.state === "ready" &&
    S.changes.value?.reference === "HEAD" &&
    S.changes.value.base?.reference === "HEAD" &&
    files.some(file => S.sheetOf(file.path));
  return (
    <>
      <div class="review-bar">
        <span class="branch" title={git.branch ?? "Detached HEAD"}>
          {git.branch ?? "Detached"}
        </span>
        <BasePicker />
      </div>
      {S.said.value && (
        <div role="alert" class="error banner">
          {S.said.value.text}
        </div>
      )}
      {files.length > 0 && (
        <div class="review-actions">
          <DiffButton />
          {approve && (
            <button
              type="button"
              class="approve"
              disabled={S.forDesign(design.name).busy.value}
              title="Ask this design’s chat to commit the reviewed changes without pushing"
              onClick={() => Api.send(design.name, "approve")}
            >
              Approve &amp; commit
            </button>
          )}
        </div>
      )}
      {count > 0 && (
        <details class="records">
          <summary>Drawing changes · {count}</summary>
          <DesignRecords key={design.name} name={design.name} />
        </details>
      )}
    </>
  );
}
