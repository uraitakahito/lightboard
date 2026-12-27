# lightboard の image。build の段で、画面（wasm）・それを埋め込んだ静的な binary・許しの文の一覧を作り、動かす段は空の image に
# binary 1 つと /licenses（配る時に添える許しの文）だけを置く。data は持たない（volume も付けない）。
# build の段の Rust の版は rust-toolchain.toml と合わせる（合わないと、build の中で別の版を取りに行く）。
# image は、Docker の公式の image の写し（Amazon の ECR Public）から取る。Docker Hub は、CI の runner の共用の login が断られると、
# code と関わりなく build が落ちる。digest は Docker Hub の物と同じ。
# CI と release は、ECR Public が断ったら同じ digest を mirror.gcr.io から取る（ci/pull-image.sh --build-args）。版を上げたら、docker buildx imagetools inspect mirror.gcr.io/library/rust@<digest> が同じ digest を返すかも見る。
FROM public.ecr.aws/docker/library/rust:1.100.0-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS build
RUN apk add --no-cache bash curl musl-dev
# cargo-about（第三者の許しの文の一覧を作る道具）の release の binary。digest を確かめてから置く。
# 版を上げる時は、版と 2 つの digest（release の *.sha256 の字）を一緒に替える。
RUN set -eu; arch="$(uname -m)"; \
    case "$arch" in \
      aarch64) sum=eb4d9ff6ebd2518152a8308729431a04b3836e71d2bd5ead7aea69f91a71162e ;; \
      x86_64) sum=3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4 ;; \
      *) echo "cargo-about の digest が無い arch: $arch" >&2; exit 1 ;; \
    esac; \
    name="cargo-about-0.9.3-$arch-unknown-linux-musl"; \
    curl -fsSLo /tmp/cargo-about.tar.gz "https://github.com/EmbarkStudios/cargo-about/releases/download/0.9.3/$name.tar.gz"; \
    echo "$sum  /tmp/cargo-about.tar.gz" | sha256sum -c -; \
    tar -xzf /tmp/cargo-about.tar.gz -C /usr/local/bin --strip-components=1 "$name/cargo-about"; \
    rm /tmp/cargo-about.tar.gz
WORKDIR /src
COPY . .
# 画面を wasm にして、server が埋め込む置き場（crates/server/web/）に置く。wasm の target は rust-toolchain.toml が入れる。
RUN ci/build-web.sh
# 許しの文: 第三者の crate の一覧（cargo-about。about.toml・about.hbs）を、画面の分と server の分で 1 つずつ。画面の分は、
# ブラウザに配る物の許しの文なので、server にも埋め込む（/static/licenses.txt）。だから server の build より先に作る。
# ほかに、Rust の std とその依存（toolchain が持つ COPYRIGHT-library.html）・static に入る musl libc（licenses/musl-COPYRIGHT）・
# LICENSE も authors も持たない crate の著作権の行（licenses/third-party-holders.txt）・lightboard 自身の LICENSE と NOTICE（画面に出す
# GitHub の印の元と商標の断り。画面に配る物なので、/static/licenses.txt の頭にも置く）。
# static に入る musl libc は、Rust の self-contained の musl（Rust の版で決まる。今は 1.2.5）で、この段の image（Alpine）の musl は
# link されない。Rust の版を替える時は、その版の musl の版を見て、替わっていれば licenses/musl-COPYRIGHT を替える。
# cargo about generate は、許しの式を読めない crate・about.toml の clarify の checksum と違う file があれば --fail で落ちる。
# 落ちた時の直し方は ci/check-licenses.sh の頭。--frozen（offline）にするため、先に cargo fetch で全ての target の crate を取る。
RUN cargo fetch --locked && mkdir /licenses \
 && cargo about generate --frozen --fail -c about.toml --target wasm32-unknown-unknown -m crates/app/Cargo.toml \
      -o /licenses/lightboard-app.third-party.txt about.hbs \
 && cargo about generate --frozen --fail -c about.toml -m crates/server/Cargo.toml \
      -o /licenses/lightboard-server.third-party.txt about.hbs \
 && cat NOTICE /licenses/lightboard-app.third-party.txt > crates/server/web/licenses.txt \
 && cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" /licenses/rust-std-COPYRIGHT.html \
 && cp licenses/musl-COPYRIGHT licenses/third-party-holders.txt /licenses/ \
 && cp LICENSE /licenses/lightboard-LICENSE \
 && cp NOTICE /licenses/lightboard-NOTICE
RUN cargo build --release --locked -p lightboard

FROM scratch
COPY --from=build /src/target/release/lightboard-server /lightboard-server
COPY --from=build /licenses /licenses
# 聞く先（LIGHTBOARD_CASTLIST_URL など）は、動かす時に渡す（crates/server/src/config.rs の頭の表）。
ENV LIGHTBOARD_LISTEN=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["/lightboard-server"]
