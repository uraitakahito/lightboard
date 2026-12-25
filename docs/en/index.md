# lightboard

lightboard is a server that shows, in the browser, the records of work that AI coding agents (Claude Code, Codex CLI) carry out together. It keeps no records itself: it asks the servers that hold them (the upstreams) and turns their answers into screens.

| Upstream | What it shows |
|---|---|
| [castlist](https://github.com/uraitakahito/castlist) | Sessions and token usage |
| [message-records](https://github.com/uraitakahito/message-records) (formerly pagetray) | Messages between the agents |
| [artifact-shelf](https://github.com/uraitakahito/artifact-shelf) | Pages such as briefs, proposals and results, and their files |
| [four-keys](https://github.com/uraitakahito/four-keys) | The four key metrics of delivery, such as deployment frequency (optional) |
| [actions-stopwatch](https://github.com/uraitakahito/actions-stopwatch) | CI queue and run times (optional) |

The screens are written in Rust with [egui](https://github.com/emilk/egui) and served to the browser as WebAssembly. It is a rewrite of [callboard](https://github.com/uraitakahito/callboard) and keeps callboard's paths.

![The Board screen. A 3D view with the TPM in the middle, the CEO above and a sphere for each task's member around them, with messages in flight and lines for open requests. A grid floor, tier discs, shadows and dotted drop lines to the floor show how high each tier is. Lists of open requests on the left, what is happening now on the right, and panels for members, CI and finished work below](images/board.webp)

<small>The Board screen (taken with made-up records)</small>

## What it does

- **Board**: the members present, messages in flight, open requests, idle times and CI, on one screen with a 3D view and lists.
- **Network**: the sessions of each task in a 3D view, with a panel for the one you select.
- **Usage and Four Keys**: cost and tokens by model, role and task, and the four key metrics.
- **Pages, Messages and tasks**: filter the records and read them in full.

What each screen shows is in "[Screens](screens.md)".

## Try it

Start a released image with the upstream URLs (`<version>` is one from the [releases](https://github.com/uraitakahito/lightboard/releases)).

```sh
docker run --rm -p 127.0.0.1:18810:8080 \
  -e LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
  -e LIGHTBOARD_MESSAGE_RECORDS_URL=http://<host>:<port> \
  -e LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  ghcr.io/uraitakahito/lightboard:v<version>
```

Open `http://127.0.0.1:18810/` in the browser. The Home screen shows whether each upstream is reachable. All the settings, running from source and where to look when something is wrong are in "[Running](run.md)".

- It stores no data, so stopping it loses nothing.
- It is meant to be reachable on `127.0.0.1` only and has no sign-in (requests whose Host is not `127.0.0.1` or `localhost` are refused).

## Chapters

| Chapter | Contents |
|---|---|
| [Running](run.md) | Starting, settings, checking that it works, upgrading, troubleshooting |
| [Screens](screens.md) | Each screen's path and parameters, getting around, reading the numbers, words |
| [Development](development.md) | The crates, checks, building an image locally, dependency advisories, editing this book |
| [Releasing](release.md) | How to release, and what to do when it fails |

Changes are listed in the [CHANGELOG](https://github.com/uraitakahito/lightboard/blob/main/CHANGELOG.md) (Japanese). The license is [MIT](https://github.com/uraitakahito/lightboard/blob/main/LICENSE). The GitHub mark shown on the board is a trademark of GitHub, Inc., and the license does not apply to it ([NOTICE](https://github.com/uraitakahito/lightboard/blob/main/NOTICE)).
