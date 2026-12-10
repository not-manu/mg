#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
work="$root/.tmp/shots"
out="$root/docs/shots"
mg="$root/target/release/mg"
frames="$work/frames"
repo="$work/dirty/ratatui"
cols=150
rows=40
t() { tmux -L mgshot "$@"; }
now() { perl -MTime::HiRes=time -e 'printf "%.3f", time'; }

rm -rf "$frames" "$work/stop"
mkdir -p "$frames" "$out"
cargo build --release -q --manifest-path "$root/Cargo.toml"
sh "$root/scripts/shots/fixture.sh" "$repo"

t kill-server 2>/dev/null || true
printf 'set -g status off\n' > "$work/tmux.conf"
t -f "$work/tmux.conf" new-session -d -s s -x "$cols" -y "$rows" -c "$repo" \
  "env PATH='$root/scripts/shots/bin:$PATH' '$mg'"
sleep 1.5
t send-keys -t s g g
sleep 0.5

(
  n=0
  while [ ! -f "$work/stop" ]; do
    n=$((n + 1))
    f="$frames/$(printf %05d $n)"
    t capture-pane -e -N -p -t s > "$f"
    echo "$(now) $f" >> "$frames/times"
    sleep 0.05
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
type_text() {
  printf '%s' "$1" | perl -ne 'print "$_\n" for split //' | while IFS= read -r ch; do
    t send-keys -t s -l "$ch"
    sleep 0.08
  done
}

sleep 1.5
press 0.6 j j j j
sleep 0.8
press 0.6 /
type_text "tabs"
sleep 0.8
press 1.2 Enter
press 1.4 n n
press 1.2 Escape
press 1.5 2
press 0.6 j j
sleep 0.6
press 3 3
press 1.8 j j
press 0.3 j
press 2.5 j
press 2.5 4
press 0.3 j j j j
press 2.5 j
press 1.2 1
press 1.5 a
press 1 c
type_text "docs: notes, tabs and rename"
sleep 0.8
press 1 Enter
sleep 5

touch "$work/stop"
wait "$recorder"
t kill-server 2>/dev/null || true

uv run -q --with pillow --with fonttools "$root/scripts/shots/render.py" "$frames" "$cols" "$rows"

ffmpeg -loglevel error -threads 1 -y -f concat -safe 0 -i "$frames/list" \
  -filter_complex "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none" \
  -fps_mode vfr "$work/demo.gif"

hash=$(shasum -a 256 "$work/demo.gif" | cut -c1-8)
rm -f "$out"/demo-*.gif
mv "$work/demo.gif" "$out/demo-$hash.gif"
perl -pi -e "s#docs/shots/demo-[0-9a-f]+\\.gif#docs/shots/demo-$hash.gif#g" "$root/README.md"
rm -rf "$frames" "$work/stop"
echo "docs/shots/demo-$hash.gif"
