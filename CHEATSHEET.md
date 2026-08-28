# Herdr + Helix Markdown Cheat Sheet

This is the small set of commands worth learning first. `Ctrl-b, x` means: press
`Ctrl-b`, release it, and then press `x`.

## A practical writing setup

1. Open this project with `herdr`.
2. Run `hx .` in a pane.
3. In Helix, press `Space f`, type part of a filename, and press `Enter`.
4. Press `i` to write, `Esc` to stop inserting, and `:w Enter` to save.
5. Use a second Herdr pane for commands or a Markdown preview.

Your Helix configuration already soft-wraps long lines at the window edge. The
extra screen rows are still one line in the Markdown file.

## Herdr: workspaces, tabs, and panes

Herdr keeps terminal processes alive when you detach. A **workspace** is normally
a project, a **tab** is a layout within it, and a **pane** is one terminal.

The whole interface is clickable: click a pane or tab to focus it, drag borders
to resize, and right-click for pane actions.

| Action | Key |
|---|---|
| Show all current shortcuts | `Ctrl-b, ?` |
| Split right | `Ctrl-b, v` |
| Split down | `Ctrl-b, -` |
| Focus pane left/down/up/right | `Ctrl-b, h/j/k/l` |
| Cycle panes | `Ctrl-b, Tab` |
| Zoom/unzoom current pane | `Ctrl-b, z` |
| Close current pane | `Ctrl-b, x` |
| New tab | `Ctrl-b, c` |
| Previous/next tab | `Ctrl-b, p/n` |
| Switch directly to tab 1–9 | `Ctrl-b, 1` … `Ctrl-b, 9` |
| Workspace picker | `Ctrl-b, w` |
| Open navigation UI | `Ctrl-b, g` |
| Toggle sidebar | `Ctrl-b, b` |
| Detach, leaving everything running | `Ctrl-b, q` |

From an ordinary shell, `herdr` attaches again. `herdr server stop` actually
stops the persistent session.

### Suggested two-pane layout

- Left pane: `hx .` for writing.
- Right pane: shell commands, Git, or a preview such as `glow README.md` if
  `glow` is installed.

## Helix: the mental model

Helix is modal and selection-first:

- **Normal mode** navigates and selects text.
- **Insert mode** types text.
- **Select mode** extends selections.

Press `Esc` whenever you are unsure; it returns to normal mode. Commands such as
`d`, `c`, and `y` act on the current selection.

## Writing and editing

| Action | Key |
|---|---|
| Insert before / after selection | `i` / `a` |
| Insert at first non-blank / end of line | `I` / `A` |
| Open a new line below / above | `o` / `O` |
| Return to normal mode | `Esc` |
| Select current line | `x` |
| Delete / change selection | `d` / `c` |
| Copy (yank) / paste after | `y` / `p` |
| Undo / redo | `u` / `U` |
| Save | `:w Enter` |
| Save and quit | `:wq Enter` |
| Quit | `:q Enter` |
| Force quit without saving | `:q! Enter` |
| Hard-wrap selected prose | `:reflow Enter` |

`y` copies into a Helix register. Use `Space y` to copy a selection to the
system clipboard and `Space p` to paste from it.

## Moving through text

| Action | Key |
|---|---|
| Left/down/up/right | `h/j/k/l` or arrow keys |
| Next / previous word | `w` / `b` |
| End of word | `e` |
| Start / end of line | `g h` / `g l` |
| Start / end of file | `g g` / `g e` |
| Page down / up | `Ctrl-d` / `Ctrl-u` |
| Search | `/`, type query, `Enter` |
| Next / previous search match | `n` / `N` |
| Go to line | `:<line-number> Enter` |

Example: `:42 Enter` jumps to line 42.

## Opening and moving between files

| Action | Key |
|---|---|
| Open file picker | `Space f` |
| Open buffer picker | `Space b` |
| Open a path directly | `:open path/to/file.md Enter` |
| Close current buffer | `:buffer-close Enter` |

In a picker, type to filter, use `Up`/`Down` (or `Ctrl-p`/`Ctrl-n`) to select,
then:

- `Enter` opens the file normally.
- `Ctrl-s` opens it in a horizontal split.
- `Ctrl-v` opens it in a vertical split.
- `Esc` closes the picker.

To move among editor splits, press `Ctrl-w`, then `h`, `j`, `k`, or `l`.

### Fast route between Herdr and Helix

- Different project/task: use Herdr's workspace picker with `Ctrl-b, w`.
- Different terminal in the same layout: use `Ctrl-b, h/j/k/l`.
- Different editor file: use Helix's `Space f`.
- A file already open in Helix: use `Space b`.
- Different Helix split: use `Ctrl-w, h/j/k/l`.

## Markdown essentials

````markdown
# Heading 1
## Heading 2

Paragraph text with **bold**, *italic*, and `inline code`.

- Bullet item
- Another item

1. Numbered item
2. Another item

[link text](https://example.com)
![image description](path/to/image.png)

> Block quote

```text
code block
```
````

Use a blank line between paragraphs. For a deliberate Markdown line break
without starting a new paragraph, end the source line with two spaces or `\`.

Helix has syntax highlighting but no built-in rendered Markdown preview. Run a
previewer in another Herdr pane or use a browser-based preview tool.

## When stuck

- Helix tutorial: `:tutor Enter`
- Helix command completion: type `:` and start typing a command.
- Herdr shortcut overlay: `Ctrl-b, ?`
- Herdr documentation: <https://herdr.dev/docs/>
- Helix documentation: <https://docs.helix-editor.com/>
