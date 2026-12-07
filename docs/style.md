# Style

mg should look like the rest of Manu's setup (nvim-lean, tmux, lazygit fork, eza,
starship): minimal, hacker-y, Flexoki, no icons. When in doubt, look at how those do
it in `~/.dotfiles/config`.

## Rules

- **No icons, no nerd-font glyphs.** Plain ASCII for meaning: `+ - > * ~ = ^ v @ ->`.
  The one exception is the scrollbar (below).
- **No frame lines.** No rounded or box borders around panels. Separate areas with
  spacing and background blocks, not lines. Lazygit runs with `border: hidden`; tmux
  pane separators are blank spaces.
- **No layout shift.** Fixed column widths, nothing reflows when data arrives, and the
  first frame is the full frame.
- **Readable contrast.** Text people need to read is never darker than `#878580`
  (tx2) on dark backgrounds. `#575653` (tx3) and below are for decoration only
  (track lines, separators), never for hints, counters or labels.
- **Lowercase UI text.** Hints, titles and labels are lowercase. Mode labels are the
  exception (see blocks).

## Palette (Flexoki dark)

Source of truth: `~/.dotfiles/config/nvim-lean/colors/flexoki.lua`.

| role                         | hex       |
| ---------------------------- | --------- |
| background (terminal)        | `#100F0F` |
| background in tmux popup     | `#161514` (nvim float bg; the tmux popup sets this) |
| modal / input bar            | `#1C1B1A` |
| selected line                | `#282726` |
| selected line, unfocused     | `#1C1B1A` |
| decoration (tracks, rules)   | `#403E3C` / `#343331` |
| text                         | `#CECDC3` |
| secondary text, hints        | `#878580` |
| active / focus accent        | `#4385BE` (blue) |
| search / attention           | `#DA702C` (orange) |

Draw on the terminal's default background (don't paint `#100F0F` over everything), so
mg inherits whatever the popup or terminal uses. Only paint backgrounds for blocks,
selection and modals.

## Red, yellow and green are reserved for git

Red, yellow and green mean git state everywhere (deleted/conflict, modified,
added/untracked), in nvim-tree, mini.diff, lazygit and starship. Nothing else may use
those hues, including file extension colors.

`src/theme.rs` currently breaks this: rust, javascript, html, svelte, swift, ruby,
vue, bash and zig use red/yellow/green brand colors, which makes those files look like
they have changes. Shift each to the closest allowed hue (orange, magenta, cyan, blue,
purple) or a Flexoki color. The full reasoning is in
`~/.dotfiles/config/nvim-lean/AGENTS.md`.

Keep the extension table in sync with `~/.dotfiles/config/nvim-lean/lua/ext.lua`, which
is the single source of truth (eza's theme is generated from it by
`~/.dotfiles/config/eza/generate.lua`). Generating mg's table from it, or at least
checking it in a test, beats copying it by hand.

## File names

- Color only the extension part of a name (`main.`**`rs`**), not the whole name. The
  name stays in the normal text color.
- Dotfiles (`.gitignore`, `.env`) are plain `#878580`.
- Directories: a gray `+` (collapsed) or blue `-` (expanded) before the name, like
  nvim-tree and eza; the name itself in blue with a blue trailing `/`.
- Git status as a single letter before or after the name: `M A D R ? U`, in the git
  colors. Renames as `old -> new`.

## Blocks

Colored background blocks with dark text (`#100F0F`) are the one "loud" element, used
sparingly for state:

- mode / context label, 3 uppercase letters, padded by one space: ` NOR `, ` INS `,
  ` CMD `. Blue for normal, green for insert, purple for visual, orange for replace,
  yellow for command (same as the nvim statusline).
- the tmux session name uses the same style (green `#879A39`, red while the prefix is
  held).

Leave two spaces between a block and the text after it.

## Lists and tabs

- Pointer for the selected row: `>` in orange, or just the `#282726` row background.
- Tabs (like the tmux window list): ` 1 name  `, inactive number `#575653` and name
  `#878580`; the active tab sits on a `#282726` block with its name in `#B7B5AC`. No
  orange, no bold white.
- Counters like `3 of 12` in `#878580`.

## Diffs

Match the delta setup used in lazygit (`~/.dotfiles/config/lazygit/config.yml`):

- line numbers `{old:>4} {new:>4}` in `#878580`, a blank gutter, no `│` separators
- hunk headers in `#878580`, no decoration
- file labels: modified none, added `+`, removed `-`, renamed `>`
- added / removed lines as subtle green / red backgrounds, with stronger
  backgrounds for the changed words

## Scrollbar

Manu likes the one in the fff picker in nvim: a 1-column track of thin `│` with a
thick `▊` thumb, both in the border color (`#403E3C`), only shown when the content
overflows.

## Spinner and status

- Spinner: `| / - \` at 80ms.
- Background work (fetch, push) shows as a short lowercase status in `#878580`, never
  a modal.

## Hints

One line at the bottom, lowercase `key action` pairs separated by two spaces, keys in
`#CECDC3` and actions in `#878580` (not `#575653`):

```
space stage  a all  tab diff  c commit  q quit
```
