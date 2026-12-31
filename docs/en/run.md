# Running

lightboard stores nothing. It asks the upstream servers and turns their answers into screens, so stopping it loses nothing. It is meant to be reachable on `127.0.0.1` only and has no sign-in; requests whose Host is not `127.0.0.1` or `localhost` are refused.

## Start

Released images are at `ghcr.io/uraitakahito/lightboard:v<version>` (arm64; each [release](https://github.com/uraitakahito/lightboard/releases) lists its digest). Inside the container it listens on 8080. For `<host>:<port>`, give the running upstream servers (see "Settings" below).

```sh
docker run --rm -p 127.0.0.1:18810:8080 \
  -e LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
  -e LIGHTBOARD_MESSAGE_RECORDS_URL=http://<host>:<port> \
  -e LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  ghcr.io/uraitakahito/lightboard:v<version>
```

Always write `127.0.0.1:` in `-p`; without it the port is open to the LAN.

To run from source you need Rust (the version is in `rust-toolchain.toml`), `curl` and `bash`.

```sh
ci/build-web.sh   # builds the screens to wasm in crates/server/web/, which the server embeds
LIGHTBOARD_LISTEN=127.0.0.1:18810 \
LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
LIGHTBOARD_MESSAGE_RECORDS_URL=http://<host>:<port> \
LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  cargo run --release -p lightboard
```

## Settings

Settings are environment variables, read once at startup. If one is malformed, the reason is logged and the server does not start.

| Name | Meaning | Default |
|---|---|---|
| `LIGHTBOARD_LISTEN` | Address to listen on | `0.0.0.0:8080` |
| `LIGHTBOARD_CASTLIST_URL` | castlist (sessions and usage) | none (required) |
| `LIGHTBOARD_MESSAGE_RECORDS_URL` | message-records (messages) | none (required) |
| `LIGHTBOARD_ARTIFACT_SHELF_URL` | artifact-shelf (pages and files) | none (required) |
| `LIGHTBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch (CI waiting and run times) | none (no CI on Timeline and Board) |
| `LIGHTBOARD_ARTIFACT_SHELF_LINK_URL` | Where the browser opens page bodies and files | `http://127.0.0.1:8801` |
| `LIGHTBOARD_HEPTASCOPE_LINK_URL` | Where the top bar opens heptascope | `http://127.0.0.1:8804` |
| `LIGHTBOARD_AUTHZDESK_LINK_URL` | Where the top bar opens authzdesk | `http://127.0.0.1:8805` |
| `LIGHTBOARD_STOPWATCH_VIEW_LINK_URL` | Where the top bar opens stopwatch-view (the screen of CI waits and durations). Without it, the link is not shown | None (optional) |
| `LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL` | Where the top bar opens four-keys-view (the screen of the four key development metrics). The former Four Keys screen (`/four-keys/`) also redirects here. Without it, the link is not shown and there is no redirect | None (optional) |
| `LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL` | Where the top bar and the session panel of the timeline open token-usage-view (the usage screen). The top bar reads "Usage ↗"; the panel opens that session (`/?session=<session id>`). The former Usage screen URL (`/usage/`) is sent here too. Without it, the links are not shown and nothing is sent | None (optional) |
| `LIGHTBOARD_LOCAL_ISSUES_VIEW_LINK_URL` | Where the top bar opens local-issues-view (the screen of the links between issues). The top bar reads "Issue links ↗". Without it, the link is not shown | None (optional) |
| `LIGHTBOARD_MACHINE_METRICS_VIEW_LINK_URL` | Where the top bar opens machine-metrics-view (the screen of the load figures of the machine). Without it, the link is not shown | None (optional) |
| `LIGHTBOARD_EXCHANGES_SINCE` | When the sender of messages started to record what each reply answers (RFC 3339). Earlier requests never count as waiting | none (every request counts) |
| `LIGHTBOARD_GITHUB_MARK_FILE` | The path of the GitHub mark (SVG) drawn on the board's mark sign (see "The GitHub mark" below). Read once at start | none (no mark sign) |
| `LIGHTBOARD_MODEL_FILE` | The path of the model (a glTF `.glb`) to place on the board (see "The model" below). Read once at start | none (no model is drawn) |
| `LIGHTBOARD_DIRECTOR_PROJECT` | For older rows (a TPM with role `tpm` on top): the project on top (its TPM seat is the Director). Whoever has roster's role `director` is read as the Director without this setting (see the organization on the board in Screens). The last part of the folder (e.g. `hq`; split at `/`, not at `-`) or the whole folder path; letters, digits, `.`, `_`, `-` and `/` only. When it matches more than one project, no Director is placed | none (no organization tier) |

- Every URL must have the form `http://<host>:<port>`.
- **Upstream URLs and link URLs are different things.** lightboard itself connects to the upstream URLs; inside a container, `127.0.0.1` is the container, so use a container name on the same network or the name of the host. Link URLs are opened by a person's browser.
- Names and values match callboard's `CALLBOARD_…`, so you can copy them and change the prefix.

### The GitHub mark

The "mark sign" above the GitHub plinth on the board draws the GitHub mark (the Invertocat) in white on a dark plate. The mark is a trademark of GitHub, Inc., and its use follows [GitHub's logo guidelines](https://brand.github.com/foundations/logo). **lightboard does not distribute the mark file for the sign** (it is in neither the repository nor the image; the small mark shown next to rows that open GitHub is a separate one that ships in the screen, as the [NOTICE](https://github.com/uraitakahito/lightboard/blob/main/NOTICE) says). To show the sign, put the mark SVG that GitHub distributes ([`icons/mark-github-24.svg`](https://github.com/primer/octicons/blob/main/icons/mark-github-24.svg) from GitHub's [Octicons](https://github.com/primer/octicons); the 16 one is read too) on your machine and name its path in `LIGHTBOARD_GITHUB_MARK_FILE` (in a container, mount the folder that holds the file read-only and give the path inside).

- It is read once at start. Restart after replacing the file.
- Only a regular file of up to 64 KiB is read. Path commands M, L, H, V, C, S, A and Z (upper or lower case, including arc flags packed as `01`), the transform `scale(n)` only, and the fill rule only as a `fill-rule` attribute of `evenodd` or `nonzero` (nonzero when not written) are read, and the screen fills with the same rule (anything else would change the shape, so it is not read; neither is a rule written in `style`, or rules that differ between paths). A file with a transform on a tag other than a path (such as `g`), or with a tag that can hold shapes that are not shown (`defs`, `clipPath`, `mask`, `symbol`, `pattern`, `use`), is not read either.
- When it cannot be read, the start log gets one line that starts with `github-mark=<path>:` and gives the reason (in Japanese), and no sign is drawn (the server keeps running). When it is read: `github-mark=<path> outlines=<count> points=<count>`.
- The screen gets only the outline points and the fill rule, from `GET /api/github-mark` (`null` when unset or unreadable, so that the screen's console shows no 404 where the mark is not used).

### The model

A setting for placing one 3D model (a binary glTF, `.glb`, exported from Blender or the like) on the board as an ornament. It draws the shape, its colours and materials, and its motion (how it looks is under "The ornament on the board" in [Screens](screens.md)). **lightboard does not distribute a model file** (it is in neither the repository nor the image). Put a `.glb` on your machine and name its path in `LIGHTBOARD_MODEL_FILE` (in a container, mount the folder that holds the file read-only and give the path inside).

- It is read once at start. Restart after replacing the file.
- Only a regular file of up to 8 MiB is read. The server looks only at the header (the `glTF` magic and version 2) and does not check the contents. The text form (`.gltf`) is not read.
- When it cannot be read, the start log gets one line that starts with `model=<path>:` and gives the reason (in Japanese), and the server keeps running. When it is read: `model=<path> bytes=<size>`.
- The screen reads the contents. It reads only the bytes inside the `.glb` and draws only triangles. The limits are 50,000 triangles in total, 8 million values read in total (positions, normals, texture coordinates, bones, indices and motion), 256 changes of material, 16 images and 32 levels of nested nodes.
- Materials are read in glTF's metallic-roughness form: base colour, metallic and roughness, normal map, emission (with the strength extension `KHR_materials_emissive_strength`) and cutout. Images may be PNG or JPEG and are scaled down when a side is over 1024. A translucent material is drawn as a cutout at half opacity. A material without a cutout ignores the image's alpha, but the browser loses the colour and values where alpha is 0 when it decodes the image, so they become 0 there (a base colour comes out black; metallic-roughness and normal maps are affected too; export an image without alpha to keep them). A shape whose UV map cannot be read gets no image. An image that uses a second UV map is not used. Other extensions are ignored. The note gives the reason for a translucent material, an unused image and an ignored extension. Vertex colours and occlusion maps are not read, and the note does not mention them.
- Motion is read from the bones of a skin and from the translation, rotation and scale of single parts (nodes). Only the first animation is played, from start to end over and over (cut into 30 frames per second and blended in between). The limits are 64 bones and moving parts together, and 10 seconds. Past a limit, or when its form cannot be read, the shape is drawn still and the note gives the reason. A vertex follows up to 4 bones. Shape keys are not used.
- Buffers and images that point outside the `.glb` (another file or a `data:` URI), shapes other than triangles (points, lines), shapes that cannot be read, shapes past the limits, and a node with more than one parent from its second visit on are not read, and a one-line note where the ornament stands gives the reason. When nothing can be drawn, the note gives the reason too.
- The screen gets the bytes as they are, from `GET /api/model` (`Content-Type: model/gltf-binary`; like every `/api/` answer it is not cached, so the screen reads it again each time it opens). When unset or unreadable the answer is a 204 with no body (so that the screen's console shows no 404 where no model is used).
- If the listen address is open beyond the host, anyone who can open the screen can download the model file as it is. Place only a model you may distribute.
- Do not put a screenshot that shows the model in a public place (the manual, a pull request, an issue) until the model's owner says you may. The manual's screenshots are taken where no model is placed.

The upstream versions each release needs are in the <span lang="ja">「上流」</span> (upstream) line of its section in the [CHANGELOG](https://github.com/uraitakahito/lightboard/blob/main/CHANGELOG.md) (Japanese).

## Check

The commands to start it are in "[Start](#start)" above. `<port>` below is the port you published.

1. `curl -s http://127.0.0.1:<port>/healthz` returns `{"status":"ok","version":"<version>",…}`. This only says that lightboard is alive; it does not ask the upstreams.
2. Open `http://127.0.0.1:<port>/`. Under "Upstreams", Home shows the version of each upstream it can reach and the reason for each one it cannot. Without a browser: `curl -s http://127.0.0.1:<port>/api/home`. Right after an upstream (castlist, artifact-shelf, message-records and so on) is restarted, until its name is in DNS with the new IP (it can take over a minute), Home shows that upstream as unreachable (`upstream-unreachable`, `Name does not resolve`) and its API (`/api/pages` and so on) returns 503. Check again after the name lookup in the upstream's own "Check" steps passes.
3. Make sure it is not open to the LAN: `lsof -nP -iTCP:<port> -sTCP:LISTEN` must list `127.0.0.1:<port>` only. If you see `*:<port>`, `127.0.0.1:` is missing from `-p`.

**Screen URLs return 200 even when an upstream is down or a parameter is wrong**, because the screen loads first and shows the reason itself. To monitor by status code, use these lightboard paths: `/healthz` for lightboard itself, `/api/network/lanes` for the upstream castlist, `/api/messages` for message-records and `/api/pages` for artifact-shelf (503 when lightboard cannot reach that upstream; they are not the upstream's own ports. To check castlist's own port directly, use castlist's `GET /healthz`). `/api/home` and `/api/board` return 200 even then, with the reason in the body.

## Upgrade

It stores no data, so stop and remove the old container and start the new version with the same environment variables. Rolling back is the same with the old version.

1. In the [CHANGELOG](https://github.com/uraitakahito/lightboard/blob/main/CHANGELOG.md), check the sections between the two versions for changes to the upstream versions it needs and to the environment variables.
2. Note the old container's name, port and environment (`docker inspect <name>`), stop and remove it, and start the new one with only `v<version>` changed. Adding the digest from the release (`v<version>@sha256:<digest>`) makes sure you run exactly what was released.
3. Check that `version` in `/healthz` is the new one. Screens that are already open switch when you reload them.

## Troubleshooting

The log goes to stdout only (`docker logs <name>`). It has the start and stop lines, why an upstream could not be asked, and refused requests. It has no line per request and never includes the body of an upstream's answer. Messages are in Japanese; the field names below are not.

| What you see | Where to look |
|---|---|
| It does not start | The last `lightboard: …` line names the environment variable and what is wrong with it. If it names none, `LIGHTBOARD_LISTEN` is malformed or the port is already in use |
| A screen says it cannot ask or reach an upstream | The <span lang="ja">`上流に聞けない`</span> ("cannot ask the upstream") line: `upstream=` is which one, `api=` is the address, `error=` is the reason (name not found, wrong port, status returned). The start line shows the configured addresses (`castlist=…`) |
| 403 | The `refused` line. `reason="host"`: Host is not `127.0.0.1` or `localhost`. `reason="origin"`: a write from a page in a browser. `reason="screen"`: a file upload that did not come from this screen |
| The screen stays blank | Whether the browser supports WebAssembly and WebGPU or WebGL2. The reason is in the browser console |
| The screen is still the old version after an upgrade | A screen that was already open keeps running the old version until you reload it |
| No waiting text and no "Working right now" | castlist is older than 6.2.0. Everything else works |
| CI of a shared task (roster key `local-12`, branch starting with the Jira key) is not tied to the member holding it | castlist is older than 7.3.0, or the session has no name written outside (`externalKey`; it was created before castlist was upgraded or before that name was set, and the next session will be tied). See whether the row in castlist's `GET /api/sessions` has `externalKey` |
