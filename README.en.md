# lightboard

[日本語](README.md) ・ **Docs: https://uraitakahito.github.io/lightboard/en/**

A server that shows the records of [castlist](https://github.com/uraitakahito/castlist), [artifact-shelf](https://github.com/uraitakahito/artifact-shelf), [pagetray](https://github.com/uraitakahito/pagetray), [four-keys](https://github.com/uraitakahito/four-keys) and [actions-stopwatch](https://github.com/uraitakahito/actions-stopwatch) in the browser. It is a rewrite of [callboard](https://github.com/uraitakahito/callboard) in Rust, WebAssembly and [egui](https://github.com/emilk/egui).

The screens are Home, Board, Network, Usage, Four Keys, Pages, Messages, the task list and the thread of one task. They keep callboard's paths (Board is new), and callboard's former URLs redirect to the current ones. Changes are listed in [CHANGELOG.md](CHANGELOG.md) (Japanese).

## Run

Released images are at `ghcr.io/uraitakahito/lightboard:v<version>` (arm64). Inside the container it listens on 8080.

```sh
docker run --rm -p 127.0.0.1:18810:8080 \
  -e LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
  -e LIGHTBOARD_PAGETRAY_URL=http://<host>:<port> \
  -e LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  ghcr.io/uraitakahito/lightboard:v<version>
```

It stores no data, and only answers requests whose Host is `127.0.0.1` or `localhost`.

## Docs

| Chapter | Contents |
|---|---|
| [Running](https://uraitakahito.github.io/lightboard/en/run.html) | Starting (also from source), settings, checking that it works, upgrading, troubleshooting |
| [Screens](https://uraitakahito.github.io/lightboard/en/screens.html) | Each screen's path and parameters, getting around, reading the numbers |
| [Development](https://uraitakahito.github.io/lightboard/en/development.html) | The crates, checks, building an image locally, dependency advisories, editing the docs |
| [Releasing](https://uraitakahito.github.io/lightboard/en/release.html) | How to release, and what to do when it fails |

The docs are written in `docs/` (Japanese in `docs/src/`, English in `docs/en/`) and built with mdBook. The site is published with each release tag, so it describes the released version.

## License

[MIT](LICENSE). The GitHub mark shown on the board is a trademark of GitHub, Inc., and this license does not apply to it ([NOTICE](NOTICE)).
