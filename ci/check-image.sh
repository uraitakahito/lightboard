#!/usr/bin/env bash
# 出す image に、入ってよい物だけが入っているかを見る。1 つでも違えば exit 1（release は push しない）。
#   1. 中身の一覧: layer を取り出し、file の一覧が ci/image-contents.txt と同じ。/licenses の許しの文の一覧は
#      ci/check-licenses.sh が見る（著作権の主の記しが落ちた crate が無いか）
#   2. 設定: 環境変数・label・Entrypoint・port などが、下の決まりと同じ
#   3. 秘密の走査: binary の中の字（ci/scan-binary.sh）と、source（gitleaks）
# 使い方: ci/check-image.sh <image> [source の folder（既定は repo の一番上）]
set -euo pipefail

image=${1:?使い方: ci/check-image.sh <image> [source の folder]}
here=$(cd "$(dirname "$0")" && pwd)
source_dir=${2:-$(dirname "$here")}

# 決まり。名前や設定を変える時は、ここと ci/image-contents.txt を一緒に直す。
BIN=lightboard-server
WANT_ENV='["LIGHTBOARD_LISTEN=0.0.0.0:8080"]'
DEFAULT_PATH='PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin'
WANT_LAYERS=2

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
ng() {
  echo "NG: $*" >&2
  fail=1
}
say() {
  echo "$*"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then echo "$*" >>"$GITHUB_STEP_SUMMARY"; fi
}

# --- 1. 中身の一覧 ---
mkdir "$work/save" "$work/rootfs"
docker save "$image" | tar -x -C "$work/save"
mapfile -t layers < <(jq -r '.[0].Layers[]' "$work/save/manifest.json")
[ "${#layers[@]}" -eq "$WANT_LAYERS" ] || ng "layer が ${#layers[@]} 枚（決まりは $WANT_LAYERS 枚）"
for layer in "${layers[@]}"; do tar -xf "$work/save/$layer" -C "$work/rootfs"; done
(cd "$work/rootfs" && find . -mindepth 1 -printf '%y %p\n' | LC_ALL=C sort -k2) >"$work/contents.txt"
say "### image の中身（$image）"
say '```'
say "$(cat "$work/contents.txt")"
say '```'
diff -u "$here/image-contents.txt" "$work/contents.txt" || ng "中身が ci/image-contents.txt と違う"
"$here/check-licenses.sh" "$work/rootfs/licenses" || ng "許しの文の一覧の確かめに落ちた"
# GitHub の mark の SVG は配らない（一覧の行の印は、塗った濃さの絵 github-mark.alpha だけを入れる。NOTICE）。image の file の
# 一覧は上で見ているので、binary に埋めうる source の SVG を見る: 画面の icon のほかに SVG が在れば落とす。
if files=$(git -C "$source_dir" ls-files); then
  svgs=$(grep -i '\.svg$' <<<"$files" | grep -vxF crates/server/web-src/icon.svg || true)
  [ -z "$svgs" ] || ng "source に icon.svg のほかの SVG が在る（GitHub の mark は配らない）: $svgs"
  # 現況の図の看板のモデル（.glb・.gltf）も配らない（使う人が置き、LIGHTBOARD_SIGN_MODEL_FILE で名指す）。試験は code で byte を作る。
  models=$(grep -iE '\.(glb|gltf)$' <<<"$files" || true)
  [ -z "$models" ] || ng "source にモデルの file が在る（モデルは配らない）: $models"
else
  ng "source の file の一覧を git で読めない（${source_dir}）。SVG とモデルの見張りを飛ばさない"
fi

# --- 2. 設定 ---
config=$(docker inspect --format '{{json .Config}}' "$image")
say "### image の設定"
say '```json'
say "$(jq '{Env, Labels, Entrypoint, Cmd, ExposedPorts, Volumes, User, WorkingDir}' <<<"$config")"
say '```'
check() {
  local name=$1 want=$2 got
  got=$(jq -c "$3" <<<"$config")
  [ "$got" = "$want" ] || ng "$name: $got（決まりは $want）"
}
check 環境変数 "$WANT_ENV" '[.Env[]? | select(startswith("PATH=") | not)] | sort'
check PATH '[]' "[.Env[]? | select(startswith(\"PATH=\")) | select(. != \"$DEFAULT_PATH\")]"
check label '[]' '[(.Labels // {}) | keys[] | select(IN("org.opencontainers.image.source", "org.opencontainers.image.version", "org.opencontainers.image.revision") | not)]'
check Entrypoint "[\"/$BIN\"]" '.Entrypoint'
check Cmd '[]' '.Cmd // []'
check port '["8080/tcp"]' '(.ExposedPorts // {}) | keys'
check volume '[]' '(.Volumes // {}) | keys'
check user '""' '.User // ""'

# --- 3. 秘密の走査 ---
# binary の中の字は ci/scan-binary.sh が見る。
"$here/scan-binary.sh" "$work/rootfs/$BIN" "$work/rootfs/licenses/lightboard-app.third-party.txt" || ng "binary の走査に落ちた"
if command -v gitleaks >/dev/null; then
  gitleaks dir --no-banner --redact "$source_dir" || ng "gitleaks が source で見つけた"
else
  ng "gitleaks が無い（走査を飛ばさない）"
fi

if [ "$fail" -ne 0 ]; then
  echo "image の確かめに落ちた。この image は出さない。" >&2
  exit 1
fi
say "image の確かめ: 通った"
