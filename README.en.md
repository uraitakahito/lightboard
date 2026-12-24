# lightboard

[日本語](README.md)

A server that shows the records of [castlist](https://github.com/uraitakahito/castlist), [artifact-shelf](https://github.com/uraitakahito/artifact-shelf), [pagetray](https://github.com/uraitakahito/pagetray), [four-keys](https://github.com/uraitakahito/four-keys) and [actions-stopwatch](https://github.com/uraitakahito/actions-stopwatch) in the browser. It is a rewrite of [callboard](https://github.com/uraitakahito/callboard) in Rust, WebAssembly and [egui](https://github.com/emilk/egui).

The screens are Home, Board, Network, Usage, Four Keys, Pages, Messages, the task list and the thread of one task ([what each one shows](docs/en/screens.md)). They keep callboard's paths (Board is new), and callboard's former URLs redirect to the current ones. Changes are listed in [CHANGELOG.md](CHANGELOG.md) (Japanese).

## Run

You need Rust (the version is in `rust-toolchain.toml`), `curl` and `bash`.

```sh
ci/build-web.sh   # builds the screens to wasm in crates/server/web/, which the server embeds
LIGHTBOARD_LISTEN=127.0.0.1:18810 \
LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
LIGHTBOARD_PAGETRAY_URL=http://<host>:<port> \
LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  cargo run --release -p lightboard
```

Released images are at `ghcr.io/uraitakahito/lightboard:v<version>` (arm64). Inside the container it listens on 8080.

```sh
docker run --rm -p 127.0.0.1:18810:8080 \
  -e LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
  -e LIGHTBOARD_PAGETRAY_URL=http://<host>:<port> \
  -e LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  ghcr.io/uraitakahito/lightboard:v<version>
```

The settings, how to check that it works and where to look when it does not are in [docs/en/run.md](docs/en/run.md). It stores no data, and only answers requests whose Host is `127.0.0.1` or `localhost`.

### Upgrade

Stop and remove the old container, then start the new version with the same environment variables. Rolling back is the same with the old version.

1. In [CHANGELOG.md](CHANGELOG.md), check the sections between the two versions for changes to the upstream versions it needs (「上流」) and to the environment variables.
2. Note the old container's name, port and environment (`docker inspect <name>`), stop and remove it, and start the new one with only `v<version>` changed. Adding the digest from the [release](https://github.com/uraitakahito/lightboard/releases) (`v<version>@sha256:<digest>`) makes sure you run exactly what was released.
3. Check that `version` in `/healthz` is the new one. Screens that are already open switch when you reload them.

## Development

The layout of the crates, how to build an image locally and how to release are described in Japanese in [README.md](README.md#作り) and [docs/src/release.md](docs/src/release.md). CI (`.github/workflows/ci.yml`) runs the same commands you can run locally: `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked --workspace`.
