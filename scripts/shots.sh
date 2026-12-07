#!/bin/sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
work="$root/.tmp/shots"
out="$root/docs/shots"
mg="$root/target/release/mg"
mkdir -p "$work/tapes" "$work/raw" "$out"

cargo build --release -q --manifest-path "$root/Cargo.toml"
sh "$root/scripts/shots/fixture.sh" "$work/dirty/ratatui"
sh "$root/scripts/shots/fixture.sh" "$work/clean/ratatui" clean

theme='{"name":"flexoki","background":"#100F0F","foreground":"#CECDC3","cursor":"#100F0F","selection":"#403E3C","black":"#100F0F","red":"#D14D41","green":"#879A39","yellow":"#D0A215","blue":"#4385BE","magenta":"#CE5D97","purple":"#CE5D97","cyan":"#3AA99F","white":"#CECDC3","brightBlack":"#575653","brightRed":"#D14D41","brightGreen":"#879A39","brightYellow":"#D0A215","brightBlue":"#4385BE","brightMagenta":"#CE5D97","brightPurple":"#CE5D97","brightCyan":"#3AA99F","brightWhite":"#FFFCF0"}'

tape() {
  name="$1"; repo="$2"; output="$3"; keys="$4"; tail="$5"
  file="$work/tapes/$name.tape"
  {
    echo "Output \"$output\""
    echo 'Set Shell "bash"'
    echo 'Set FontFamily "Berkeley Mono"'
    echo 'Set FontSize 26'
    echo 'Set LineHeight 1.25'
    echo 'Set Width 2600'
    echo 'Set Height 1460'
    echo 'Set Padding 24'
    echo 'Set Framerate 20'
    echo 'Set TypingSpeed 0'
    echo "Set Theme $theme"
    echo 'Hide'
    echo "Type \"cd '$repo' && clear && '$mg'\""
    echo 'Enter'
    echo 'Sleep 2s'
    printf '%s\n' "$keys"
    echo 'Sleep 1s'
    printf '%s\n' "$tail"
  } > "$file"
  vhs -q "$file"
}

still() {
  for try in 1 2 3; do
    tape "$1" "$2" "$work/raw/$1.gif" "$3" "Show
Sleep 0.3s
Screenshot \"$work/raw/$1.png\""
    [ -s "$work/raw/$1.png" ] && break
  done
  [ -s "$work/raw/$1.png" ] || { echo "no $1.png" >&2; exit 1; }
  rm -f "$work/raw/$1.gif"
}

still status "$work/dirty/ratatui" ''
still branches "$work/dirty/ratatui" 'Type "2"'
still commits "$work/dirty/ratatui" 'Type "3"
Type "jjjjjjjj"'
tape clean "$work/clean/ratatui" "$work/raw/clean.gif" '' 'Show
Sleep 4.6s'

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
