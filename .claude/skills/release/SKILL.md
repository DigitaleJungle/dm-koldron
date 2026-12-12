---
name: release
description: Publish a GitHub Release, either of the user's last local Koldron build (checked to be newer than the last published release) or of a Koldron addon (zipped from its version tag). Use when the user asks to release, publish or ship the latest build or an addon. Never builds the app, bumps versions, commits or creates tags.
---

# Release: publish the last local build, or an addon

**App or addon?** An addon release is asked for by name ("release local-pdfs", "release the LegendKeeper addon") or from inside an addon's folder (`addon.json` at its root). Addon sources are Git repos in the dev data folder: `%APPDATA%\be.digitalejungle.koldron.dev\addons\<id>\`. Otherwise it's the app: follow **App release**.

Both publish **without asking**, once every check passes: a failed check stops with the reason, and nothing is published. Never create commits or tags (`/commit` has already pushed the version tag) and never overwrite or replace an existing release.

## App release

The user builds and signs the installer themselves (`npm run tauri build`). This only checks the versions and publishes. Never build, never ask for or touch the signing key or its password.

### 1. Check versions (one shell call)

- **Last release:** `gh release view --json tagName -q .tagName` (the latest published release; none yet is fine). A network or auth error is not "no release": stop on it.
- **Last local build:** the newest installer in `src-tauri/target/release/bundle/nsis/` (and `msi/` if present). Take its version `X.Y.Z` from the file name.
- Stop, saying why, unless all hold:
  - `X.Y.Z` is higher than the last release;
  - tag `vX.Y.Z` exists on the remote (`git ls-remote --tags origin vX.Y.Z`);
  - the installer was written after the tag's commit (`git log -1 --format=%cI vX.Y.Z`), so it was built after `/commit`;
  - the working tree is clean and `git diff --quiet vX.Y.Z HEAD -- src src-tauri/src src-tauri/Cargo.toml src-tauri/tauri.conf.json package.json package-lock.json` passes, so the build holds only the tag's source;
  - a non-empty `.sig` sits beside the installer (otherwise it was built without the signing key and updates won't work).

### 2. Publish

1. **Notes:** from `git show vX.Y.Z:CHANGELOG.md`, take every version section after the last release up to `X.Y.Z`, and merge them into **Added**, **Changed** and **Fixed**, newest first, keeping every entry.
2. **Publish:** write the notes to a UTF-8 temp file and run `gh release create vX.Y.Z --draft --verify-tag --title "Koldron vX.Y.Z" --notes-file <file> <installer>`. Then write `latest.json` (UTF-8): `{"version":"X.Y.Z","notes":"<one-line intro>","pub_date":"<RFC 3339 now>","platforms":{"windows-x86_64":{"signature":"<.sig file contents>","url":"<the installer's url from gh release view vX.Y.Z --json assets>"}}}`, upload it with `gh release upload vX.Y.Z latest.json`, and publish with `gh release edit vX.Y.Z --draft=false`. Upload only the installer and `latest.json`; never the `.sig`.
3. **Report:** the release URL, the version, the installer file name and build time, and the notes. If a step fails, say what state the draft is in; don't retry with a new tag.

## Addon release

Run every command in the addon's folder. Koldron's **Update** button installs the release's first `.zip` (`addons/addons.md` → Updates), so the zip must be exactly the tagged addon.

### 1. Check (one shell call)

- **Version:** `X.Y.Z` is `version` in `addon.json`; `id`, `name`, `github` and `minApp` come from it too.
- **Last release:** `gh release view --json tagName -q .tagName` (none yet is fine; a network or auth error is not "no release": stop on it).
- Stop, saying why, unless all hold:
  - `github` in `addon.json` is the `origin` repository;
  - `X.Y.Z` is higher than the last release;
  - tag `vX.Y.Z` exists on the remote (`git ls-remote --tags origin vX.Y.Z`);
  - the working tree is clean and `git diff --quiet vX.Y.Z HEAD` passes.

### 2. Zip

1. `git archive --format=zip -o <scratchpad>/<id>-X.Y.Z.zip vX.Y.Z -- . ":(exclude).gitignore" ":(exclude)PLAN.md"`: the tag's tracked files, at the top of the zip.
2. **Verify:** list the zip; `addon.json` sits at its top with this `id` and `version` `X.Y.Z`, and it holds no `node_modules/` or `.git/`. Otherwise stop.

### 3. Publish

1. **Notes** (UTF-8 temp file), in the style of earlier releases:
   - First line: `<name> addon for DM's Koldron. **Needs Koldron N or later.** Install: Settings → Addons → Install addon… and pick the zip, or use the Update button in Settings → Addons.` `N` is `minApp`, else the newest "needs Koldron N" in the commit messages being released; drop that sentence if there is neither.
   - Then **Added**, **Changed** and **Fixed**: user-facing entries written from every commit since the last release (`git log <last tag>..vX.Y.Z`, subjects and bodies), newest first, omitting empty sections.
2. **Publish:** `gh release create vX.Y.Z --verify-tag --title "<name> vX.Y.Z" --notes-file <file> <zip>`. Then check with `gh release view vX.Y.Z --json isDraft,assets` that it's published with the zip.
3. **Report:** the release URL, the version and the notes. If a step fails, say what state the release is in; don't retry with a new tag.
