#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
work="$root/.tmp/shots"
out="$root/docs/shots"
mg="$root/target/release/mg"
winid="$work/winid"
frames="$work/frames"
title=mgshot
t() { tmux -L mgshot "$@"; }
now() { perl -MTime::HiRes=time -e 'printf "%.3f", time'; }

rm -rf "$frames" "$work/stop"
mkdir -p "$frames" "$out"
cargo build --release -q --manifest-path "$root/Cargo.toml"
swiftc -O -o "$winid" "$root/scripts/shots/winid.swift"
sh "$root/scripts/shots/fixture.sh" "$work/dirty/ratatui"

t kill-server 2>/dev/null || true
open -na /Applications/Ghostty.app --args \
  --title="$title" \
  --window-decoration=none \
  --window-width=150 \
  --window-height=40 \
  --custom-shader= \
  --window-padding-x=0 \
  --window-padding-y=0 \
  --quit-after-last-window-closed=true \
  --command="tmux -L mgshot -f /dev/null new-session -s s -c '$work/dirty/ratatui' '$mg' \; set -g status off"
i=0
until id=$("$winid" "$title"); do
  i=$((i + 1))
  [ $i -lt 100 ] || { echo "ghostty window never showed up" >&2; exit 1; }
  sleep 0.1
done
sleep 2
t send-keys -t s g g
sleep 0.5

(
  n=0
  while [ ! -f "$work/stop" ]; do
    n=$((n + 1))
    f="$frames/$(printf %04d $n).png"
    screencapture -x -o -l "$id" "$f"
    echo "$(now) $f" >> "$frames/times"
  done
) &
recorder=$!

press() {
  pause="$1"; shift
  for k in "$@"; do
    t send-keys -t s "$k"
    sleep "$pause"
  done
}

sleep 1.5
press 0.6 j j j
sleep 1
press 1.5 2
press 0.6 j j j
sleep 1
press 1.2 3
press 0.25 j j j j j j j j
sleep 2
press 1.5 Enter
press 0.6 j j
sleep 1
press 1.5 Escape
press 1.2 1
press 1.5 a
press 1 c
printf '%s' "docs: notes and tabs polish" | perl -ne 'print "$_\n" for split //' | while IFS= read -r ch; do
  t send-keys -t s -l "$ch"
  sleep 0.06
done
sleep 0.8
press 1 Enter
sleep 5

touch "$work/stop"
wait "$recorder"
t kill-server 2>/dev/null || true

perl -e '
  my @rows = map { [split] } grep { /\S/ } <STDIN>;
  for my $i (0 .. $#rows) {
    my $d = $i < $#rows ? $rows[$i + 1][0] - $rows[$i][0] : 1.5;
    print "file \x27$rows[$i][1]\x27\nduration ", $d / 2, "\n";
  }
  print "file \x27$rows[-1][1]\x27\n";
' < "$frames/times" > "$frames/list"

ffmpeg -loglevel error -threads 1 -y -f concat -safe 0 -i "$frames/list" \
  -filter_complex "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none" \
  -vsync vfr "$work/demo.gif"

hash=$(shasum -a 256 "$work/demo.gif" | cut -c1-8)
rm -f "$out"/demo-*.gif
mv "$work/demo.gif" "$out/demo-$hash.gif"
perl -pi -e "s#docs/shots/demo-[0-9a-f]+\\.gif#docs/shots/demo-$hash.gif#g" "$root/README.md"
rm -rf "$frames" "$work/stop"
echo "docs/shots/demo-$hash.gif"
