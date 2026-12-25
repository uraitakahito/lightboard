#!/usr/bin/env bash
# 出した版の上流の image（ci/upstream.env）から、server の binary を取り出して folder に置く。
# ブラウザの試験（e2e/）が、それぞれを一時の DB で起こして、lightboard の相手にする（CI の job e2e）。
# どの image も、arm64 の Linux の静的な binary を 1 つ（/<名>-server）持つので、同じ種類の runner でだけ動く。
# ほかの OS・CPU（macOS など）では、上流の同じ版の tag を build した binary を、同じ名で folder に置く。
# 使い方: ci/upstream-binaries.sh <置く folder>
set -euo pipefail

out=${1:?使い方: ci/upstream-binaries.sh <置く folder>}
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=ci/upstream.env
. "$here/upstream.env"

mkdir -p "$out"
id=
trap '[ -z "$id" ] || docker rm -f "$id" >/dev/null' EXIT
take() {
  local name=$1 image=$2
  id=$(docker create "$image")
  docker cp "$id:/$name-server" "$out/$name-server"
  docker rm "$id" >/dev/null
  id=
  echo "取り出した: $out/$name-server"
}
take castlist "$CASTLIST_IMAGE"
take artifact-shelf "$ARTIFACT_SHELF_IMAGE"
take message-records "$MESSAGE_RECORDS_IMAGE"
take four-keys "$FOUR_KEYS_IMAGE"
