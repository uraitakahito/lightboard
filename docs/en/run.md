# Running and checking

[日本語](../src/run.md)

lightboard stores nothing. It asks the upstream servers and turns their answers into screens, so stopping it loses nothing. It is meant to be reachable on `127.0.0.1` only and has no sign-in; requests whose Host is not `127.0.0.1` or `localhost` are refused.

## Settings

Settings are environment variables, read once at startup. If one is malformed, the reason is logged and the server does not start.

| Name | Meaning | Default |
|---|---|---|
| `LIGHTBOARD_LISTEN` | Address to listen on | `0.0.0.0:8080` |
| `LIGHTBOARD_CASTLIST_URL` | castlist (sessions and usage) | none (required) |
| `LIGHTBOARD_PAGETRAY_URL` | pagetray (messages) | none (required) |
| `LIGHTBOARD_ARTIFACT_SHELF_URL` | artifact-shelf (pages and files) | none (required) |
| `LIGHTBOARD_FOUR_KEYS_URL` | four-keys (the four DORA metrics) | none (Four Keys shows the name of this setting) |
| `LIGHTBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch (CI waiting and run times) | none (no CI on Network and Board) |
| `LIGHTBOARD_ARTIFACT_SHELF_LINK_URL` | Where the browser opens page bodies and files | `http://127.0.0.1:8801` |
| `LIGHTBOARD_HEPTASCOPE_LINK_URL` | Where the top bar opens heptascope | `http://127.0.0.1:8804` |
| `LIGHTBOARD_AUTHZDESK_LINK_URL` | Where the top bar opens authzdesk | `http://127.0.0.1:8805` |
| `LIGHTBOARD_EXCHANGES_SINCE` | When the sender of messages started to record what each reply answers (RFC 3339). Earlier requests never count as waiting | none (every request counts) |

- Every URL must have the form `http://<host>:<port>`.
- **Upstream URLs and link URLs are different things.** lightboard itself connects to the upstream URLs; inside a container, `127.0.0.1` is the container, so use a container name on the same network or the name of the host. Link URLs are opened by a person's browser.
- Names and values match callboard's `CALLBOARD_…`, so you can copy them and change the prefix.

The upstream versions each release needs are in the 「上流」 line of its section in the [CHANGELOG](../../CHANGELOG.md).

## Check

The commands to start it are in the [README](../../README.en.md#run). `<port>` below is the port you published.

1. `curl -s http://127.0.0.1:<port>/healthz` returns `{"status":"ok","version":"<version>",…}`. This only says that lightboard is alive; it does not ask the upstreams.
2. Open `http://127.0.0.1:<port>/`. Under "Upstreams", Home shows the version of each upstream it can reach and the reason for each one it cannot. Without a browser: `curl -s http://127.0.0.1:<port>/api/home`.
3. Make sure it is not open to the LAN: `lsof -nP -iTCP:<port> -sTCP:LISTEN` must list `127.0.0.1:<port>` only. If you see `*:<port>`, `127.0.0.1:` is missing from `-p`.

**Screen URLs return 200 even when an upstream is down or a parameter is wrong**, because the screen loads first and shows the reason itself. To monitor by status code, use `/healthz` for lightboard, `/api/usage` for castlist, `/api/messages` for pagetray and `/api/pages` for artifact-shelf (503 when the upstream cannot be reached). `/api/home`, `/api/board` and `/api/four-keys` return 200 even then, with the reason in the body.

## Troubleshooting

The log goes to stdout only (`docker logs <name>`). It has the start and stop lines, why an upstream could not be asked, and refused requests. It has no line per request and never includes the body of an upstream's answer. Messages are in Japanese; the field names below are not.

| What you see | Where to look |
|---|---|
| It does not start | The last `lightboard: …` line names the environment variable and what is wrong with it. If it names none, `LIGHTBOARD_LISTEN` is malformed or the port is already in use |
| A screen says it cannot ask or reach an upstream | The `上流に聞けない` line: `upstream=` is which one, `api=` is the address, `error=` is the reason (name not found, wrong port, status returned). The start line shows the configured addresses (`castlist=…`) |
| 403 | The `refused` line. `reason="host"`: Host is not `127.0.0.1` or `localhost`. `reason="origin"`: a write from a page in a browser. `reason="screen"`: a file upload that did not come from this screen |
| The screen stays blank | Whether the browser supports WebAssembly and WebGPU or WebGL2. The reason is in the browser console |
| The screen is still the old version after an upgrade | A screen that was already open keeps running the old version until you reload it |
| No waiting text and no "Working right now" | castlist is older than 6.2.0. Everything else works |
