#!/usr/bin/env bash
# この本（docs/）を作る: 日本語（docs/src/）を docs/book/ に、英語（docs/en/）を docs/book/en/ に。
# 作る前と後に、次を見る（どれかが外れると 1 で終わる）:
#   - 2 冊の章の file の名が揃っているか（片方にだけ在る章を作らない）
#   - 章の中の相対の link が、同じ冊の中の在る file を指すか（src の外の file は site に写らないので、絶対の URL で書く）
#   - 本の中の絵（src・en の下の png・webp・jpg・gif）が重すぎないか（1 枚 150 KiB・合わせて 1 MiB まで）
#   - mdbook が警告を出さないか（閉じていない HTML の tag は、site で字が消える）
#   - 英語の本の本文と目次（en/SUMMARY.md）に、日本語が残っていないか（本文でわざと残す字は <span lang="ja">…</span> で囲む）
# 要る道具（PATH に）: mdbook・perl。版は .github/workflows/docs.yml の env。
# 使い方: ci/docs-build.sh（CI の docs.yml も、push の前の確かめ（.claude/roles/config.jsonc）も同じ）
set -euo pipefail
cd "$(dirname "$0")/../docs"

# 2 冊の章の file の名。
ja=$(cd src && find . -name '*.md' | sort)
en=$(cd en && find . -name '*.md' | sort)
if [ "$ja" != "$en" ]; then
  echo "日本語（docs/src）と英語（docs/en）で、章の file の名が揃っていない:" >&2
  diff <(printf '%s\n' "$ja") <(printf '%s\n' "$en") >&2 || true
  exit 1
fi

# 章の中の相対の link。コードの塊の中は見ない。
if ! perl -CSD -0777 -e '
  my $bad = 0;
  for my $file (@ARGV) {
    open my $fh, "<", $file or die "$file: $!";
    local $/; my $text = <$fh>;
    $text =~ s/^```.*?^```//gms;
    (my $dir = $file) =~ s{/[^/]+$}{};
    while ($text =~ /\]\(([^)\s]+)\)/g) {
      my $to = $1;
      next if $to =~ /^[a-z][a-z0-9+.-]*:/i || $to =~ /^#/;
      (my $path = $to) =~ s/#.*//;
      if ($path =~ m{(^|/)\.\.(/|$)} || !-e "$dir/$path") { print STDERR "$file: $to\n"; $bad = 1 }
    }
  }
  exit $bad;' src/*.md en/*.md; then
  echo "上の link は、同じ冊の中の在る file を指していない（src の外の file は https://github.com/uraitakahito/lightboard/blob/main/… の形で書く）。" >&2
  exit 1
fi

# mdbook を流し、警告（閉じていない HTML の tag など。site では字が消える）が出たら落とす。
build() {
  local log
  log=$(mdbook build "$@" 2>&1) || { printf '%s\n' "$log" >&2; exit 1; }
  printf '%s\n' "$log"
  if printf '%s\n' "$log" | grep -q ' WARN '; then
    echo "mdbook が警告を出した（上の WARN の行）。山かっこの字は \`…\` で囲む。" >&2
    exit 1
  fi
}

# 画面の写しの大きさ（バイト。site は版ごとに出し直すので、大きい絵は毎回効く）。上限を上げる時は、先に縮め方（e2e/tests/docs.shots.ts の WebP の質）を見る。
max_one=$((150 * 1024))
max_all=$((1024 * 1024))
total=0
# 見るのは本の中の絵みな（ci/docs-shots.sh が撮る images/ の写しと、手で撮って置いた物）。
for image in $(find src en -type f \( -name '*.png' -o -name '*.webp' -o -name '*.jpg' -o -name '*.gif' \) | sort); do
  size=$(wc -c < "$image" | tr -d ' ')
  total=$((total + size))
  if [ "$size" -gt "$max_one" ]; then
    echo "本の中の絵が大きい: ${image}（${size} バイト。1 枚 ${max_one} まで）" >&2
    exit 1
  fi
done
if [ "$total" -gt "$max_all" ]; then
  echo "本の中の絵が、合わせて大きい（${total} バイト。合わせて ${max_all} まで）" >&2
  exit 1
fi

rm -rf book
# 日本語は site の root に出る。先に作る（mdbook build は、出す先の folder を空にしてから書く）。
build
# 英語は /en/ に出る。同じ設定の src・言葉・site の URL だけを替える。
MDBOOK_BOOK__SRC=en MDBOOK_BOOK__LANGUAGE=en \
  MDBOOK_BOOK__DESCRIPTION="A server that shows the records of AI coding agents in the browser" \
  MDBOOK_OUTPUT__HTML__SITE_URL=/lightboard/en/ \
  build -d book/en

# 英語の本の本文と目次に、日本語が残っていないか。
if perl -CSD -0777 -ne '
    next unless m{<main>(.*?)</main>}s;
    (my $text = $1) =~ s{<span lang="ja">.*?</span>}{}gs;
    $text =~ s/<[^>]+>//g;
    for (split /\n/, $text) { if (/[\p{Hiragana}\p{Katakana}\p{Han}]/) { print "$ARGV: $_\n"; $n = 1 } }
    END { exit !$n }' book/en/*.html ||
  perl -CSD -ne 'if (/[\p{Hiragana}\p{Katakana}\p{Han}]/) { print "$ARGV: $_"; $n = 1 } END { exit !$n }' en/SUMMARY.md; then
  echo "英語の本に、日本語が残っている（上の行）。訳すか、わざと残す字は <span lang=\"ja\">…</span> で囲む。" >&2
  exit 1
fi
echo "docs/book に作った（日本語: docs/book/・英語: docs/book/en/）"
