# Development

## Layout

| Path | Contents |
|---|---|
| `crates/core` | The types of the answers between the screens and the server, and the calculations that turn records into numbers |
| `crates/server` | The server (axum) that asks the upstreams, answers in JSON and serves the screens. It does not compose the text shown on screen; it returns keys and values |
| `crates/app` | The screens (egui). Served to the browser as wasm; its tests run without a browser. The text is in Japanese and English in `crates/app/locales/` |
| `crates/*-client` | Clients generated from the upstreams' definitions (Smithy models). `ci/gen.sh` generates them; do not edit them by hand |
| `e2e` | Browser tests (Playwright). They start released versions of the upstreams with throwaway databases and check the screens in a real browser. How to run them is at the top of `e2e/playwright.config.ts` |
| `docs` | This book (mdBook). Japanese in `docs/src/`, English in `docs/en/` |

## Checks

CI (`.github/workflows/ci.yml`) runs the same commands you can run locally: `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked --workspace`. On Linux without a GPU, the 3D view tests need a Vulkan that renders on the CPU (`libvulkan1` and `mesa-vulkan-drivers`).

## Building an image locally

The image is empty apart from one binary and the license texts.

```sh
docker build -f Containerfile -t lightboard:local .   # container build works the same way
ci/smoke-image.sh lightboard:local                    # connects to real upstreams and checks that it works (for images built with docker build)
```

Released images are never built locally ("[Releasing](release.md)").

## Retaking the screenshots

The screenshots in this book (WebP files in `docs/src/images/` and `docs/en/images/`) are taken by CI with made-up records. Retake them when the screens change.

```sh
ci/docs-shots.sh   # starts the docs-shots workflow on main and, when it finishes, puts the Japanese and English shots into docs/src/images/ and docs/en/images/
```

- It runs the same setup as the e2e tests (released upstreams with throwaway databases, and lightboard from the same commit, opened in Chromium). The records are in `e2e/tests/shots.setup.ts` and the screens to take are in `e2e/tests/docs.shots.ts`.
- The script waits for the run with `roster watch run <run id>` when `roster` is installed (60 minutes at most), and with `gh run watch` otherwise. If the run does not pass, it stops without placing shots. With `roster`, the exit codes are those of `roster watch` (10 the run failed, 20 not finished yet, 1 cannot watch); with `gh`, the exit code is that of `gh run watch` (usually 1) whether the run failed or could not be watched. On 20, start `ci/docs-shots.sh --run <run id>` again to keep waiting and place the shots (for a comparison run, put the same `--set <set>` in front as when it was started; if the set and the run's shots do not match, it stops without placing them). It can take tens of minutes, so roster members start it in the background of Bash and look at the diff when they are woken up.
- PRs that change these files also run the workflow and keep the shots in the artifact `docs-shots`. `ci/docs-shots.sh --run <run id>` waits for such a run to finish and puts its shots in place.
- For a PR that changes the layout of the board, take comparison shots of before and after with the same made-up records: `ci/docs-shots.sh --set compare-5 <branch>` (5 teams) and `--set compare-8` (8 teams). They take two shots of the board (a 1600×900 window and a 900-wide window), put them in `target/docs-shots-<set>/`, and leave the docs shots alone.
- Before committing, open each image and check it: no local paths, real names, people's names or conversation text, and nothing broken.

## When a dependency advisory appears

The CI job `advisories` (`cargo deny check advisories`) checks the dependencies against security advisories ([RustSec](https://rustsec.org/)) on every PR and once a week. Advisories appear regardless of commits, so the job can turn red without any change of ours. `pnpm audit` in the same job checks the dependencies of the browser tests (`e2e/`). If that fails, upgrade to a fixed version in `e2e/` (versions are pinned, so use `pnpm update --latest <name>`).

1. Run `cargo deny check advisories` locally and read which crate, and which use of it, the advisory is about.
2. If a fixed version is out, upgrade with `cargo update -p <crate>` and merge that PR first. Versions published less than two days ago are not chosen (`.cargo/config.toml`). For an urgent advisory, read the version's contents and then name it (`CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <version>`).
3. If there is no fixed version and lightboard does not use the crate that way, add the advisory to `ignore` in `[advisories]` of `deny.toml` with its ID and a reason (why it does not apply, when to review it). Never ignore without a reason.
4. If there is no fixed version and lightboard does use it that way, remove or replace the crate.

## Editing this book

This book is built with [mdBook](https://rust-lang.github.io/mdBook/). The version is `MDBOOK_VERSION` in `.github/workflows/docs.yml` (install it locally with `cargo install mdbook --version <version> --locked`).

```sh
ci/docs-build.sh   # builds Japanese into docs/book/ and English into docs/book/en/, and checks the five points below
```

- Japanese (`docs/src/`) and English (`docs/en/`) use the same file names and are changed in the same PR. A chapter that exists in only one of them fails the build.
- Link from a chapter to files outside the book (the CHANGELOG, code and so on) with a URL of the form `https://github.com/uraitakahito/lightboard/blob/main/…` (relative links are not copied to the site). A relative link outside the book or to a missing file fails the build (anchors such as `#start` are not checked, so when you change a heading, fix the anchors that point to it).
- Images in the book (the retaken screenshots and any taken by hand) larger than 150 KiB each or 1 MiB in total fail the build (the site is published again with every release).
- A warning from mdbook fails the build. An unclosed HTML tag makes text disappear on the site, so wrap angle-bracket text such as `<name>` in `` ` ``.
- Japanese left in the body or the table of contents (`docs/en/SUMMARY.md`) of the English book fails the build. In the body, wrap text kept in Japanese on purpose (such as CHANGELOG section names) in `<span lang="ja">…</span>` (this does not help in the table of contents).
- Pushes to PRs and main only check that the book builds. The site is published when a release tag is pushed or when the workflow is started by hand ("[Releasing](release.md)").
