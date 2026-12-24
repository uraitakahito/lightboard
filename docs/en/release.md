# Releasing

The image is `ghcr.io/uraitakahito/lightboard:v<version>`. Only the release workflow ([`.github/workflows/release.yml`](https://github.com/uraitakahito/lightboard/blob/main/.github/workflows/release.yml)) builds and pushes it; it is never pushed from a local machine (a local build can pick up uncommitted files and home directory paths).

The repository is public, so a pushed image can be pulled by anyone from the start. The only time people can look at what goes in is before the tag is pushed, so review PRs that loosen the checks (`ci/check-image.sh`, `ci/smoke-image.sh`) carefully before merging them.

1. Open a PR that bumps the version. It changes three things: `version` in `[workspace.package]` of `Cargo.toml`, `Cargo.lock` (`cargo update --workspace --offline`), and `## Unreleased` in `CHANGELOG.md`, renamed to `## <version>`. The section states the upstream versions it needs and whether running it has changed.
2. After merging, tag the resulting commit on main. Before tagging, check that `ci/check-release-version.sh v<version>` passes.
   ```sh
   git fetch origin && git tag v<version> origin/main && git push origin v<version>
   ```
3. The workflow builds the image and checks its contents, its configuration, a secret scan and that it runs. Only when all of these pass does it push that same checked image and write the digest and the list of contents into the release. If the tag is the newest version that is not an rc (`v<version>-rc.<n>`), it also tags the image `latest`.
4. Check that the digest appears in the release.
5. The same tag push makes the docs workflow (`.github/workflows/docs.yml`) publish this book to GitHub Pages (https://uraitakahito.github.io/lightboard/). Check that it is out. rc tags publish too, so the site then describes the rc until the next release. To publish main's docs without a release, start the workflow by hand on main (`gh workflow run docs.yml --ref main`).

## When it fails

- Never re-push a tag that has been released (the digest would change). Fix the problem and release the next version.
- The checks (job `check`) failed: nothing has been pushed.
- Job `push` failed because it could not ask whether an image with the same tag exists: nothing has been pushed yet. Once the registry is back, rerun only the failed jobs (`gh run rerun <run id> --failed`).
- On the first release, the registry answered "cannot tell" instead of "not found": if that is because the package does not exist yet, rerunning will not help. Read the registry's answer in the job log, fix `ci/check-image-absent.sh` and release the next version.
- Job `push` failed after pushing the image: do not rerun it (it will always fail with "already exists"). If no release was created, run `gh release create` by hand with the digest from the log.
- Only job `latest` failed: rerun it in the same way. Until then, `latest` points at the previous version.
- Only the docs (jobs `docs` and `deploy`) failed: the image and the release are unaffected. Publish that version's docs again with `gh workflow run docs.yml --ref v<version>` (`--ref main` would publish main's docs, which may be newer than the tag).
- Something that must not be public was released: delete that version on the package's page on GitHub. If it is a secret, rotate it at once (anyone who pulled it still has it).

## One-time settings

The repository has these settings (without them the docs are not published).

| Setting | Where | Without it |
|---|---|---|
| Publish GitHub Pages from GitHub Actions | Settings → Pages → Build and deployment → set Source to "GitHub Actions" | Job `deploy` of the docs workflow fails |
| Allow deploys to the `github-pages` environment from main and tags `v*` | Settings → Environments → `github-pages` → Deployment branches and tags | Job `deploy` started by a tag push is refused by the environment's rules |
