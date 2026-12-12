/* An agent's message, which it writes in Markdown, read as far as a
 * thread needs: paragraphs, lists, fenced code, headings, and inline code,
 * bold and links. What it does not read stays as written, never as HTML. */
import type {ComponentChildren} from "preact";

function inline(text: string): ComponentChildren[] {
  const out: ComponentChildren[] = [];
  const pattern = /(`[^`]+`)|(\*\*[^*]+\*\*)|\[([^\]]+)\]\(((?:https?:\/\/|t3-thread:\/\/v2\/)[^)\s]+)\)/g;
  let at = 0;
  for (const match of text.matchAll(pattern)) {
    if (match.index > at) out.push(text.slice(at, match.index));
    if (match[1]) out.push(<code>{match[1].slice(1, -1)}</code>);
    else if (match[2]) out.push(<strong>{match[2].slice(2, -2)}</strong>);
    else
      out.push(
        <a href={match[4]} target="_blank" rel="noopener noreferrer">
          {match[3]}
        </a>,
      );
    at = match.index + match[0].length;
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}

export function Markdown({text}: {text: string}) {
  const blocks: ComponentChildren[] = [];
  const lines = text.replace(/\r/g, "").split("\n");
  for (let i = 0; i < lines.length; ) {
    const line = lines[i];
    if (line.startsWith("```")) {
      const code: string[] = [];
      for (i++; i < lines.length && !lines[i].startsWith("```"); i++) code.push(lines[i]);
      i++;
      blocks.push(<pre>{code.join("\n")}</pre>);
    } else if (/^\s*([-*]|\d+\.)\s+/.test(line)) {
      const ordered = /^\s*\d+\./.test(line);
      const items: string[] = [];
      for (; i < lines.length && /^\s*([-*]|\d+\.)\s+/.test(lines[i]); i++) {
        let item = lines[i].replace(/^\s*([-*]|\d+\.)\s+/, "");
        // A list item continues on the indented lines after it.
        for (; i + 1 < lines.length && /^\s{2,}\S/.test(lines[i + 1]); i++) item += ` ${lines[i + 1].trim()}`;
        items.push(item);
      }
      const children = items.map(item => <li>{inline(item)}</li>);
      blocks.push(ordered ? <ol>{children}</ol> : <ul>{children}</ul>);
    } else if (/^#{1,4}\s/.test(line)) {
      blocks.push(<h4>{inline(line.replace(/^#+\s/, ""))}</h4>);
      i++;
    } else if (line.trim() === "") {
      i++;
    } else {
      const paragraph: string[] = [];
      for (
        ;
        i < lines.length &&
        lines[i].trim() !== "" &&
        !lines[i].startsWith("```") &&
        !/^\s*([-*]|\d+\.)\s+/.test(lines[i]) &&
        !/^#{1,4}\s/.test(lines[i]);
        i++
      )
        paragraph.push(lines[i]);
      blocks.push(<p>{inline(paragraph.join(" "))}</p>);
    }
  }
  return <div class="markdown">{blocks}</div>;
}
