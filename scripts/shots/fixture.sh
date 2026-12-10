#!/bin/sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
r="$1"
base=9ecdde77b658b899a447c076c264f9011df2d8a6
[ -d "$r/.git" ] || git clone -q https://github.com/ratatui/ratatui "$r"
g() { git -C "$r" "$@"; }
when=$(( $(date +%s) - 40 * 3600 ))
as() {
  name="$1"; email="$2"; shift 2
  when=$((when + 3 * 3600))
  GIT_AUTHOR_DATE="@$when" GIT_COMMITTER_DATE="@$when" git -C "$r" -c user.name="$name" -c user.email="$email" "$@"
}
edit() { perl -0pi -e "$2" "$r/$1"; }

g checkout -q -f main
g reset -q --hard "$base"
g clean -qfd
for b in $(g for-each-ref --format='%(refname:short)' refs/heads); do
  [ "$b" = main ] || g branch -q -D "$b"
done
g update-ref refs/remotes/origin/main "$base"
g branch -q --set-upstream-to=origin/main main

g switch -q -c feat/rounded-gauges
edit ratatui-widgets/src/gauge.rs 's/(pub struct Gauge<\x27a> \{)/\/\/\/ Rounded corners are drawn when the block has rounded borders.\n$1/'
as "Ada Park" ada@example.com commit -qam "gauge: rounded corners"
edit ratatui-widgets/src/gauge.rs 's/(pub struct LineGauge<\x27a> \{)/\/\/\/ Line gauges share the rounded style.\n$1/'
as "Ada Park" ada@example.com commit -qam "gauge: line gauge follows rounded style"
cat "$here/rounded.rs" >> "$r/ratatui-widgets/src/gauge.rs"
perl -0pi -e 'my $n = 0; s/^    \/\/\/[^\n]*\n/$n++ < 14 ? "" : $&/gme' "$r/ratatui-widgets/src/gauge.rs"
edit ratatui-widgets/src/block.rs 's/(pub struct Block<\x27a> \{)/\/\/\/ Rounded borders pair with rounded gauges.\n\/\/\/\n\/\/\/ ```\n\/\/\/ use ratatui::widgets::{Block, BorderType, Gauge};\n\/\/\/ let gauge = Gauge::default().block(Block::bordered().border_type(BorderType::Rounded));\n\/\/\/ ```\n$1/'
edit ratatui-widgets/src/canvas.rs 's/(\n)/$1\/\/ rounded corners: see gauge tests for rendering expectations\n/'
as "Ada Park" ada@example.com commit -qam "gauge: render rounded corners and add tests"

g switch -q main
g switch -q -c fix/scrollbar-overflow
edit ratatui-widgets/src/scrollbar.rs 's/(\n)/$1\/\/ clamp the thumb so it never overflows the track\n/'
as "Sam Rivera" sam@example.com commit -qam "scrollbar: clamp thumb to track"

g switch -q main
g switch -q -c docs/widget-gallery
edit ratatui-widgets/src/clear.rs 's/(pub struct Clear;)/\/\/\/ See the gallery for a popup example.\n$1/'
as "Lee Chen" lee@example.com commit -qam "docs: link clear widget to gallery"
edit ratatui-widgets/src/fill.rs 's/(pub struct Fill)/\/\/\/ Fills the area with a single repeated symbol.\n$1/'
as "Lee Chen" lee@example.com commit -qam "docs: describe fill widget"

g switch -q main
as "Manu" manu@example.com merge -q --no-ff fix/scrollbar-overflow -m "Merge branch 'fix/scrollbar-overflow'"
g switch -q docs/widget-gallery
edit ratatui-widgets/src/borders.rs 's/(\n)/$1\/\/ borders: gallery screenshots use plain and rounded sets\n/'
as "Lee Chen" lee@example.com commit -qam "docs: borders gallery notes"
g switch -q main
as "Manu" manu@example.com merge -q --no-ff feat/rounded-gauges -m "Merge branch 'feat/rounded-gauges'"
as "Manu" manu@example.com merge -q --no-ff docs/widget-gallery -m "Merge branch 'docs/widget-gallery'"
edit ratatui-widgets/src/chart.rs 's/(\n)/$1\/\/ chart: legend sits above rounded gauges now\n/'
as "Manu" manu@example.com commit -qam "chart: move legend above gauges"
g tag -f v0.30.0 HEAD~2 >/dev/null
g update-ref refs/shots/ci HEAD
g update-ref refs/remotes/origin/main HEAD
g config user.name Manu
g config user.email manu@example.com
rm -rf "$r/.git/mg-ci" "$r/.git/mg-ci-jobs"

[ "${2:-}" = clean ] && exit 0

g mv ratatui-widgets/src/clear.rs ratatui-widgets/src/clear_area.rs
edit ratatui-widgets/src/paragraph.rs 's/(\n)/$1\/\/ TODO: cache wrapped lines between frames\n/'
edit ratatui-widgets/src/tabs.rs 's/(\n)/$1\/\/ tabs: highlight follows the active panel\n/'
g add ratatui-widgets/src/tabs.rs
edit ratatui-widgets/src/tabs.rs 's/(\/\/ tabs: highlight follows the active panel\n)/$1\/\/ tabs: divider is configurable\n/'
edit ratatui-widgets/src/sparkline.rs 's/(\n)/$1\/\/ sparkline: bars can be inverted\n/'
g add ratatui-widgets/src/sparkline.rs
printf '# Notes\n\n- try the new gauge corners in the demo\n- profile canvas map rendering\n' > "$r/NOTES.md"
