# Clipit

Clipit is a macOS menu-bar clipboard companion built with Rust and Tauri. Click
its menu-bar icon to browse, search, repin, and recopy your recent text and image
clips.

## Contributors

- [Erick Odhiambo](https://github.com/erickonguka)
- Anzar KE

Source code: [github.com/erickonguka/clipit---MacOS-clipboard](https://github.com/erickonguka/clipit---MacOS-clipboard)

## Run locally

Requirements: macOS 12+, Rust, Node.js, and Xcode Command Line Tools.

```sh
npm install
npm run dev
```

To create a macOS app and DMG:

```sh
npm run build
```

Clipit checks for clipboard changes while it is running. It keeps the ten most
recent unpinned clips and any pinned clips in the app's local macOS
application-data folder. Clipboard contents are not sent over the network.
Choosing a clip puts it back on the system clipboard; paste it normally with
**⌘V**. To capture a screenshot, hold **Control** while using a macOS screenshot
shortcut so the image is copied to the clipboard.

Use the menu-bar icon to open or quit Clipit. **⌘F** searches the current view.
Use the sun/moon button to switch between light and dark appearance; Clipit
remembers your choice.

## Updating

Clipit checks GitHub Releases when it starts and periodically while running. When
a newer signed version is available, choose **Install update** in the prompt.
The update check contacts GitHub for the current app version and platform; it
does not upload clipboard contents.

The updater signing key is stored locally at `~/.tauri/clipit.key`; never commit
or share that private file. To publish from GitHub Actions, add its contents as
the repository Actions secret `TAURI_SIGNING_PRIVATE_KEY`. The workflow also
uses GitHub's automatically provided `GITHUB_TOKEN`.

Updater signatures verify downloaded releases, but do not replace Apple Developer
ID signing or notarization. Until those are configured, macOS may show a
Gatekeeper warning when someone first installs a release.

To prepare a release, update all project version files together, commit and push
the changes, then push the matching version tag:

```sh
npm run version:set -- 0.2.0
git add package.json package-lock.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
git commit -m "Release v0.2.0"
git push origin main
git tag v0.2.0
git push origin v0.2.0
```

The release workflow builds Intel and Apple Silicon macOS packages, creates a
GitHub Release with the signed updater bundles and update manifest, and makes
the version available to existing installations.
