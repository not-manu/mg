#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
work="$root/.tmp/shots"
out="$root/docs/shots"
mg="$root/target/release/mg"
winid="$work/winid"
title=mgshot
t() { tmux -L mgshot "$@"; }
now() { perl -MTime::HiRes=time -e 'printf "%.3f", time'; }

rm -rf "$work/raw"
mkdir -p "$work/raw" "$out"
cargo build --release -q --manifest-path "$root/Cargo.toml"
swiftc -O -o "$winid" "$root/scripts/shots/winid.swift"
sh "$root/scripts/shots/fixture.sh" "$work/dirty/ratatui"
sh "$root/scripts/shots/fixture.sh" "$work/clean/ratatui" clean

open_mg() {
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
    --command="tmux -L mgshot -f /dev/null new-session -s s -c '$1' '$mg' \; set -g status off"
  i=0
  until id=$("$winid" "$title"); do
    i=$((i + 1))
    [ $i -lt 100 ] || { echo "ghostty window never showed up" >&2; exit 1; }
    sleep 0.1
  done
  sleep 2
}

close_mg() {
  t kill-server 2>/dev/null || true
  sleep 1
}

keys() {
  for k in "$@"; do
    t send-keys -t s "$k"
    sleep 0.15
  done
  sleep 1
}

pixels() {
  size=$(magick identify -format "%w %h" "$1")
  echo "$size $2" | perl -ne '/(\d+) (\d+) (\d+):(\d+):(\d+):(\d+)/ and printf "%dx%d+%d+%d", $5 * $1 / 150, $6 * $2 / 40, $3 * $1 / 150, $4 * $2 / 40'
}

still() {
  name="$1"; crop="$2"; repo="$3"; shift 3
  open_mg "$repo"
  [ $# -gt 0 ] && keys "$@"
  screencapture -x -o -l "$id" "$work/full.png"
  close_mg
  magick "$work/full.png" -crop "$(pixels "$work/full.png" "$crop")" +repage "$work/raw/$name.png"
  rm "$work/full.png"
}

animated() {
  name="$1"; crop="$2"; repo="$3"; seconds="$4"
  frames="$work/raw/$name-frames"
  mkdir -p "$frames"
  open_mg "$repo"
  start=$(now)
  n=0
  while perl -e "exit(!($(now) - $start < $seconds))"; do
    n=$((n + 1))
    screencapture -x -o -l "$id" "$frames/$(printf %04d $n).png"
    sleep 0.05
  done
  geometry=$(pixels "$frames/0001.png" "$crop")
  fps=$(perl -e "printf '%.3f', $n / ($(now) - $start)")
  close_mg
  ffmpeg -loglevel error -threads 1 -y -framerate "$fps" -i "$frames/%04d.png" \
    -filter_complex "[0:v]crop=$(echo "$geometry" | perl -ne '/(\d+)x(\d+)\+(\d+)\+(\d+)/ and print "$1:$2:$3:$4"'),split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none" \
    "$work/raw/$name.gif"
  rm -rf "$frames"
}

still status 0:0:150:40 "$work/dirty/ratatui" g g
still graph 46:0:104:24 "$work/dirty/ratatui" 2 g g
still commit 46:0:104:22 "$work/dirty/ratatui" 3 g g j j j j j j j j
animated clean 75:11:40:15 "$work/clean/ratatui" 4.6

for f in "$work"/raw/*.png "$work"/raw/*.gif; do
  base=$(basename "$f")
  name=${base%.*}
  ext=${base##*.}
  hash=$(shasum -a 256 "$f" | cut -c1-8)
  rm -f "$out/$name"-*."$ext"
  mv "$f" "$out/$name-$hash.$ext"
  perl -pi -e "s#docs/shots/$name-[0-9a-f]+\\.$ext#docs/shots/$name-$hash.$ext#g" "$root/README.md"
  echo "docs/shots/$name-$hash.$ext"
done
