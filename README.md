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
