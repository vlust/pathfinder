/* Changes: everything that differs from the commit compared with, before
 * it is committed, in the sheets and in the drawing at once.
 *
 * At the left, the commit to make and what it holds: the files, and per
 * design the records their builds differ in, field by field, and the
 * findings whose outcome moved. In the middle, the lines of every file
 * that changed. At the right, the design drawn, its changes marked as the
 * viewer marks them against a previous build. The three follow each
 * other: a record picked at the left is selected in the drawing and its
 * line scrolled to in the sheets; a line pressed in the sheets selects the
 * part it writes. A line can be asked about, which starts a thread.
 */
import {useEffect, useRef, useState} from "preact/hooks";
import * as Api from "./api.ts";
import {hunks, type Line} from "./diff.ts";
import {Frames, viewer, whenReady} from "./frames.tsx";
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
  S.picked.value = {design, kind, id};
  S.reviewing.value = design;
  const plural = PLURAL[kind];
  if (!plural) return;
  whenReady(`review:${design}`, view => {
    view.select(plural, id);
    if (kind !== "instance") return;
    const at = view.writtenAt(id);
    if (at) S.scrolledTo.value = {path: S.fileOf(design, at.file), line: at.line};
  });
}

// --- The commit ------------------------------------------------------------------
function BasePicker() {
  const [open, setOpen] = useState(false);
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
    <div class="base">
      <button
        type="button"
        class="base-button"
        aria-expanded={open}
        title="What the changes are compared with"
        onClick={async () => {
          setOpen(!open);
          // Read each time it opens: a commit made since is one to choose.
          if (!open) setReferences(await Api.call("GET", "/workspace/references"));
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

function Commit() {
  const files = S.changes.value?.files ?? [];
  const taken = files.filter(one => !S.leftOut.value.has(one.path)).length;
  const said = S.said.value;
  return (
    <div class="commit">
      <textarea
        id="commit-message"
        rows={3}
        aria-label="Commit message"
        placeholder="What this change does"
        value={S.commitMessage.value}
        onInput={event => {
          S.commitMessage.value = event.currentTarget.value;
        }}
        onKeyDown={event => {
          if (event.key === "Enter" && (event.ctrlKey || event.metaKey) && taken) {
            event.preventDefault();
            Api.commit();
          }
        }}
      />
      <div class="commit-foot">
        <span class={`said${said?.error ? " error" : ""}`} role="status">
          {said?.text ?? ""}
        </span>
        <button
          id="commit"
          type="button"
          class="primary"
          disabled={!taken || !S.commitMessage.value.trim()}
          title="Commit the files ticked (Ctrl+Enter)"
          onClick={Api.commit}
        >
          Commit {taken} {taken === 1 ? "file" : "files"}
        </button>
      </div>
    </div>
  );
}

function Files() {
  const files = S.changes.value?.files ?? [];
  const atHead = (S.changes.value?.reference ?? "HEAD") === "HEAD";
  if (!files.length) return null;
  return (
    <section class="list-section">
      <h3 class="list-key">
        Files <span class="key-count">{files.length}</span>
      </h3>
      {files.map(file => (
        <div class="file-row" key={file.path} data-status={file.status}>
          <input
            type="checkbox"
            checked={!S.leftOut.value.has(file.path)}
            aria-label={`Commit ${file.path}`}
            onChange={event => {
              const next = new Set(S.leftOut.value);
              if (event.currentTarget.checked) next.delete(file.path);
              else next.add(file.path);
              S.leftOut.value = next;
            }}
          />
          <span class="file-status" title={file.status}>
            {STATUS[file.status]}
          </span>
          <button
            type="button"
            class="link file-path"
            title={file.path}
            onClick={() => {
              S.scrolledTo.value = {path: file.path, line: 0};
              const sheet = S.sheetOf(file.path);
              if (sheet) S.reviewing.value = sheet.design;
            }}
          >
            {file.path}
          </button>
          <span class="file-counts">
            <span class="added">+{file.additions}</span> <span class="removed">−{file.deletions}</span>
          </span>
          {atHead ? (
            <button
              type="button"
              class="icon file-discard"
              title={`Discard the changes to ${file.path}`}
              aria-label={`Discard ${file.path}`}
              onClick={() => {
                if (confirm(`Discard every change to ${file.path}? This cannot be undone.`)) Api.discard(file.path);
              }}
            >
              <Icon name="discard" size={14} />
            </button>
          ) : null}
        </div>
      ))}
    </section>
  );
}

function DesignRecords({name}: {name: string}) {
  const changes = S.changes.value?.designs[name];
  const summary = S.designs.value.find(one => one.name === name);
  const [all, setAll] = useState(false);
  if (!changes || (!changes.records.length && !changes.findings.length)) return null;
  const records = changes.records.filter(one => one.kind !== "type" || all);
  const shown = all ? records : records.slice(0, 40);
  const picked = S.picked.value;
  return (
    <section class="list-section" data-design={name}>
      <h3 class="list-key design-key">
        <button
          type="button"
          class="link"
          aria-pressed={S.reviewing.value === name}
          onClick={() => {
            S.reviewing.value = name;
          }}
        >
          {name}
        </button>
        {summary?.changes ? (
          <span class="key-count">
            {summary.changes.added ? <span class="added">+{summary.changes.added}</span> : null}
            {summary.changes.changed ? <span class="changed">~{summary.changes.changed}</span> : null}
            {summary.changes.removed ? <span class="removed">−{summary.changes.removed}</span> : null}
          </span>
        ) : null}
      </h3>
      {changes.findings.map(finding => (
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
          {record.fields?.length ? (
            <ul class="fields">
              {record.fields.slice(0, 6).map(field => (
                <li key={field.field}>
                  <span class="field-name">{field.field}</span>
                  <span class="field-old">{value(field.old)}</span>
                  <span class="field-arrow">→</span>
                  <span class="field-new">{value(field.new)}</span>
                </li>
              ))}
              {record.fields.length > 6 ? <li class="field-more">{record.fields.length - 6} more</li> : null}
            </ul>
          ) : null}
        </div>
      ))}
      {records.length > shown.length || changes.records.some(one => one.kind === "type") ? (
        <button type="button" class="link more" onClick={() => setAll(!all)}>
          {all ? "Fewer" : `All ${changes.records.length}, types too`}
        </button>
      ) : null}
    </section>
  );
}

function ChangeList() {
  const designs = S.designs.value.filter(one => {
    const changes = S.changes.value?.designs[one.name];
    return changes && (changes.records.length || changes.findings.length);
  });
  const files = S.changes.value?.files ?? [];
  const failed = S.designs.value.filter(one => one.state === "failed");
  return (
    <aside class="changes-list" aria-label="Changes">
      <header class="pane-head">
        <BasePicker />
      </header>
      <div class="changes-scroll">
        <Commit />
        {failed.map(one => (
          <div class="build-failed" key={one.name}>
            <span class="build-failed-name">{one.name} does not build</span>
            <pre>{one.error}</pre>
          </div>
        ))}
        <Files />
        {designs.map(one => (
          <DesignRecords key={one.name} name={one.name} />
        ))}
        {!files.length && !designs.length ? (
          <p class="empty">
            Nothing differs from {S.changes.value?.reference ?? "HEAD"}
            {S.changes.value?.base ? ` · ${short(S.changes.value.base.commit)}` : ""}.
          </p>
        ) : null}
      </div>
    </aside>
  );
}

// --- The sheets -------------------------------------------------------------------
function Asking({path}: {path: string}) {
  const asking = S.asking.value;
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  if (!asking || asking.path !== path) return null;
  const send = async () => {
    const sheet = S.sheetOf(path);
    if (!sheet || !text.trim()) return;
    const root =
      viewer(`review:${sheet.design}`)?.root() ??
      S.designs.value.find(one => one.name === sheet.design)?.instance ??
      "";
    try {
      await Api.ask(
        sheet.design,
        {kind: "lines", scope: root, file: sheet.label, from: asking.from, to: asking.to, quote: asking.text},
        text,
      );
      S.asking.value = null;
      setText("");
    } catch (failure) {
      setError(String((failure as Error).message || failure));
    }
  };
  return (
    <div class="asking">
      <div class="asking-head">Lines {asking.from === asking.to ? asking.from : `${asking.from}–${asking.to}`}</div>
      <textarea
        rows={3}
        aria-label="Question"
        placeholder="Ask about these lines, or say what should change"
        value={text}
        ref={element => element?.focus()}
        onInput={event => setText(event.currentTarget.value)}
        onKeyDown={event => {
          if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            send();
          }
          if (event.key === "Escape") S.asking.value = null;
        }}
      />
      <div class="asking-foot">
        <span class="said error">{error}</span>
        <button type="button" onClick={() => (S.asking.value = null)}>
          Cancel
        </button>
        <button type="button" class="primary" disabled={!text.trim()} onClick={send}>
          Ask
        </button>
      </div>
    </div>
  );
}

function LineRow({path, line, lines}: {path: string; line: Line; lines: Line[]}) {
  const asking = S.asking.value;
  const to = S.scrolledTo.value;
  const target = to?.path === path && line.new !== null && line.new === to.line;
  const chosen = asking?.path === path && line.new !== null && line.new >= asking.from && line.new <= asking.to;
  return (
    <tr
      class={`line ${line.kind}`}
      data-new={line.new ?? undefined}
      data-target={target || undefined}
      data-chosen={chosen || undefined}
      onClick={event => {
        if ((event.target as Element).closest("button") || line.new === null) return;
        const sheet = S.sheetOf(path);
        if (!sheet) return;
        S.reviewing.value = sheet.design;
        whenReady(`review:${sheet.design}`, view => {
          const path = view.instanceAt(sheet.label, line.new!);
          if (path) {
            S.picked.value = {design: sheet.design, kind: "instance", id: path};
            view.select("instances", path);
          }
        });
      }}
    >
      <td class="no">{line.old ?? ""}</td>
      <td class="no">{line.new ?? ""}</td>
      <td class="gutter">
        {line.new !== null && S.sheetOf(path) ? (
          <button
            type="button"
            class="ask-line"
            title="Ask about this line; Shift-click to take every line from the one chosen"
            aria-label={`Ask about line ${line.new}`}
            onClick={event => {
              const n = line.new!;
              const from = event.shiftKey && asking?.path === path ? Math.min(asking.from, n) : n;
              const last = event.shiftKey && asking?.path === path ? Math.max(asking.to, n) : n;
              const text = lines
                .filter(one => one.new !== null && one.new >= from && one.new <= last)
                .map(one => one.text)
                .join("\n");
              S.asking.value = {path, from, to: last, text};
            }}
          >
            +
          </button>
        ) : null}
      </td>
      <td class="code">
        <span class="sign">{line.kind === "added" ? "+" : line.kind === "removed" ? "−" : " "}</span>
        {line.text}
      </td>
    </tr>
  );
}

function FileDiff({file}: {file: S.FileChange}) {
  const all = hunks(file.patch);
  const lines = all.flatMap(one => one.lines);
  const asking = S.asking.value;
  return (
    <article class="file-diff" data-path={file.path} id={`diff:${file.path}`}>
      <header class="file-head">
        <span class="file-status" data-status={file.status}>
          {STATUS[file.status]}
        </span>
        <span class="file-name">{file.from ? `${file.from} → ${file.path}` : file.path}</span>
        <span class="file-counts">
          <span class="added">+{file.additions}</span> <span class="removed">−{file.deletions}</span>
        </span>
      </header>
      {file.binary ? <p class="empty">A binary file: no lines to show.</p> : null}
      <table class="hunks">
        {all.map(hunk => (
          <tbody key={hunk.header}>
            <tr class="hunk-head">
              <td colSpan={3} />
              <td>{hunk.section || hunk.header}</td>
            </tr>
            {hunk.lines.map((line, n) => {
              const row = <LineRow key={n} path={file.path} line={line} lines={lines} />;
              // The question is written under the last line it is about.
              return asking?.path === file.path && line.new === asking.to ? (
                <>
                  {row}
                  <tr class="asking-row">
                    <td colSpan={4}>
                      <Asking path={file.path} />
                    </td>
                  </tr>
                </>
              ) : (
                row
              );
            })}
          </tbody>
        ))}
      </table>
    </article>
  );
}

function Sheets() {
  const files = S.changes.value?.files ?? [];
  const pane = useRef<HTMLElement>(null);
  const to = S.scrolledTo.value;
  useEffect(() => {
    if (!to || !pane.current) return;
    const file = pane.current.querySelector(`[id="diff:${CSS.escape(to.path)}"]`);
    const line = to.line ? file?.querySelector(`tr[data-new="${to.line}"]`) : null;
    (line ?? file)?.scrollIntoView({block: line ? "center" : "start", behavior: "smooth"});
  }, [to?.path, to?.line]);
  return (
    <section class="changes-code" ref={pane} aria-label="Sheets">
      {files.map(file => (
        <FileDiff key={file.path} file={file} />
      ))}
      {files.length ? null : <p class="empty">No file differs.</p>}
    </section>
  );
}

// --- The drawing -------------------------------------------------------------------
function Drawing() {
  const changed = S.designs.value.filter(one => one.changes?.records || one.state === "failed");
  const shown = S.reviewing.value ?? changed[0]?.name ?? S.design.value;
  useEffect(() => {
    if (!S.reviewing.value && shown) S.reviewing.value = shown;
  }, [shown]);
  const tabs = changed.some(one => one.name === shown)
    ? changed
    : [...changed, ...S.designs.value.filter(one => one.name === shown)];
  return (
    <section class="changes-visual" aria-label="Drawing">
      <div class="pane-head tabs" role="tablist">
        {tabs.map(one => (
          <button
            key={one.name}
            type="button"
            role="tab"
            class="env-tab"
            aria-selected={one.name === shown}
            data-state={one.state}
            onClick={() => {
              S.reviewing.value = one.name;
            }}
          >
            <span class="state-mark" data-state={one.state} data-changed={!!one.changes?.records || undefined} />
            {one.name}
          </button>
        ))}
      </div>
      <Frames
        active={shown ? `review:${shown}` : null}
        src={key => `/designs/${encodeURIComponent(key.slice("review:".length))}/`}
        title={key => `${key.slice("review:".length)}, its changes`}
      />
    </section>
  );
}

export function ChangesEnvironment() {
  return (
    <section class="env changes" data-env="changes">
      <ChangeList />
      <Sheets />
      <Drawing />
    </section>
  );
}
