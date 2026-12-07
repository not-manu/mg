### mg (manu's git-tui)

A git TUI written in Rust that opens instantly.

<img src="docs/shots/status-9eaed34e.png" alt="mg showing the file tree, branches and commit graph next to a staged diff" width="100%">

#### Commits

Each commit opens with who and when, a bar per file showing what changed, then the full diff.

<img src="docs/shots/commit-01e7c789.png" alt="a commit header with per-file stat bars above its diff" width="69%">

#### Branches

The branch view draws the graph with authors, coauthors, files touched and lines changed. It keeps loading as you scroll.

<img src="docs/shots/graph-72ee769b.png" alt="branch graph with authors, coauthors, file counts and change bars" width="69%">

#### Clean

Nothing to commit? A cat naps until you change something.

<img src="docs/shots/clean-a5f37d33.gif" alt="an ascii cat sleeping on a clean working tree" width="27%">

#### Try it

```sh
bunx @not-manu/mg@latest
```

#### Install

```sh
bun add -g @not-manu/mg
```

or without node:

```sh
curl -LsSf https://github.com/not-manu/mg/releases/latest/download/mg-installer.sh | sh
```

Then run `mg` in any repo. Update with `bun update -g @not-manu/mg` or by rerunning the curl line.

#### Why

LAZY GIT IS SLOW AS FUCK!!!!!!!!!!!!!!!!!!!!!!!!!!!!1111
