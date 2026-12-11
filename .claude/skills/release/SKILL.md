---
name: release
description: Publish the user's last local Koldron build as a GitHub Release, after checking that it is newer than the last published release. Use when the user asks to release, publish or ship the latest build. Never builds, bumps versions, commits or creates tags.
---

# Release: publish the last local build

The user builds and signs the installer themselves (`npm run tauri build`), and `/commit` has already pushed the version tag. This skill only checks the versions and publishes. Never build, never ask for or touch the signing key or its password, never create commits or tags.

## 1. Check versions (one shell call)

- **Last release:** `gh release view --json tagName -q .tagName` (the latest published release; none yet is fine). A network or auth error is not "no release": stop on it.
- **Last local build:** the newest installer in `src-tauri/target/release/bundle/nsis/` (and `msi/` if present). Take its version `X.Y.Z` from the file name.
- Stop, saying why, unless all hold:
  - `X.Y.Z` is higher than the last release;
  - tag `vX.Y.Z` exists on the remote (`git ls-remote --tags origin vX.Y.Z`);
  - the installer was written after the tag's commit (`git log -1 --format=%cI vX.Y.Z`), so it was built after `/commit`;
  - the working tree is clean and `git diff --quiet vX.Y.Z HEAD -- src src-tauri/src src-tauri/Cargo.toml src-tauri/tauri.conf.json package.json package-lock.json` passes, so the build holds only the tag's source;
  - a non-empty `.sig` sits beside the installer (otherwise it was built without the signing key and updates won't work).

## 2. Create the release

1. **Notes:** from `git show vX.Y.Z:CHANGELOG.md`, take every version section after the last release up to `X.Y.Z`, and merge them into **Added**, **Changed** and **Fixed**, newest first, keeping every entry.
2. **Confirm:** show the version, the installer file name and build time, and the notes. Wait for the user's yes: a release is public.
3. **Publish:** write the notes to a UTF-8 temp file and run `gh release create vX.Y.Z --draft --verify-tag --title "Koldron vX.Y.Z" --notes-file <file> <installer>`. Then write `latest.json` (UTF-8): `{"version":"X.Y.Z","notes":"<one-line intro>","pub_date":"<RFC 3339 now>","platforms":{"windows-x86_64":{"signature":"<.sig file contents>","url":"<the installer's url from gh release view vX.Y.Z --json assets>"}}}`, upload it with `gh release upload vX.Y.Z latest.json`, and publish with `gh release edit vX.Y.Z --draft=false`. Upload only the installer and `latest.json`; never the `.sig`.
4. **Report:** the release URL and version. If a step fails, say what state the draft is in; don't retry with a new tag and never overwrite an existing release.