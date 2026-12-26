# Making a release

GitHub builds, tests and publishes everything. You change a number and push a tag.

## Once, when the repository is new

In the repository's **Settings** on GitHub:

- **Advanced Security:** turn on **Private vulnerability reporting**, which `SECURITY.md` relies on. It is only offered on public repositories.
- **Rules:** protect `main`, so that changes need the three CI checks to pass.

## Rehearse first

On GitHub, open **Actions**, choose **Release**, then **Run workflow**. This builds every download without publishing. When it finishes, the files are at the bottom of that run's page. Try them on a real computer.

## Release

1. In `Cargo.toml`, change `version`. It is written nowhere else.
2. In `CHANGELOG.md`, add a section headed `## ` and the same version. It becomes the release notes.
3. Update the lock file, then commit:

   ```sh
   cargo check
   git commit -am "Release 0.2.0"
   ```

4. Tag it and push both. The tag is the version with a `v` in front:

   ```sh
   git tag v0.2.0
   git push origin main v0.2.0
   ```

When the **Release** workflow finishes, the downloads are on the Releases page, and the links in the README point to them. **If any check or build fails, nothing is published.** Fix it, then move the tag:

```sh
git tag -f v0.2.0
git push -f origin v0.2.0
```

Never move the tag of a version that has been published. Release a new one instead.

## What is made

| System | Files |
|---|---|
| Windows | Installer and portable zip |
| Mac | One disk image for Apple and Intel |
| Linux, x64 and ARM | AppImage, `.deb`, `.rpm` |

Plus checksums and the licences of the packages inside.

## Signing

The downloads aren't signed, so Windows and macOS warn people. To fix that:

- **Windows, without any warning:** the Microsoft Store. Microsoft calls it [the most reliable way to avoid the warning](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation).
- **Windows, signed downloads:** a signature shows the maker's name, and lets trust carry over from one version to the next. New files still get a warning until enough people have downloaded them. Without a signature, every version starts again from nothing. [SignPath Foundation](https://signpath.org) signs open source projects free of charge. Read [its conditions](https://signpath.org/terms) before applying: SignPath is then named as the publisher, and the project needs a code signing policy.
- **Mac:** this needs a paid Apple developer account. Tauri explains [what to set up](https://v2.tauri.app/distribute/sign/macos/).

## Upkeep

- **The Windows installer's screens** are in `desktop/src-tauri/installer`. They replace pages in Tauri's own installer, so after updating Tauri, install and remove the app by hand once and look at each screen.
- **Linux builds use Ubuntu 22.04,** because Linux programs don't run on systems older than the one that built them. When GitHub retires it, change `ubuntu-22.04` in both workflows to the oldest one left, and the systems listed in `install.md`.
- **The website** is in `site`, as plain files with nothing to build. Pushing a change to `main` publishes it. Its download links always point to the newest release. The demo in `site/morse.js` copies the rules in `core/src`, so change both together.
- **Dependabot** suggests updates once a month. Merge them when the checks pass.
- **On a private repository,** builds use up a monthly allowance, and Mac time costs about ten times as much as Linux. On a public one they are free.
