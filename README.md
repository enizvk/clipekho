# Clipekho

A clipboard manager for macOS and Windows. It keeps your history encrypted on your own computer and sends nothing over the network.

Clipekho is **free for personal use**. Companies and paid work need a commercial license. The source is public, but the project is **not open source**. See [LICENSE.md](LICENSE.md).

## Status

Version 0.1. Build it from source, because there are no downloads yet.

- **macOS 13 or later:** the only system it has run on.
- **Windows:** the code type checks, but nobody has run it yet.

## Features

- History of text, links, colors, images and files, with search and type filters
- List and card layouts, with a preview pane
- Pinned clips and your own lists
- Paste as original or as plain text
- Exclusion rules by app, content and file type
- Keep limits by age and count, and clearing by date range
- Settings import and export

## Privacy and security

- Every stored record is encrypted with XChaCha20-Poly1305. The key lives in the macOS Keychain or the Windows Credential Manager.
- Clips marked private by password managers are not saved.
- Detected keys, tokens and card numbers are masked and deleted after 10 minutes. In Settings you can keep them for an hour, or never save them.
- Clip content is shown as text only. It never runs as HTML.

It does **not** protect you from malware that runs as your user, or from someone who reads the app's memory. Nobody has audited it. To report a problem, see [SECURITY.md](SECURITY.md).

## Build

You need [Rust](https://rustup.rs) (stable), Node.js 24 and Yarn. On macOS, also install the Xcode Command Line Tools. On Windows, install the Microsoft C++ Build Tools and WebView2.

```bash
yarn install
```

```bash
yarn tauri build
```

The app appears under `target/release/bundle`. The build is not signed with a developer certificate, so macOS asks for Keychain access again after each rebuild.

## Use

- **Shift+Cmd+V** (Shift+Ctrl+V on Windows) opens the panel.
- **Enter** pastes the selected clip, and **Space** shows a preview.
- Hold **Cmd** or **Ctrl** to see more shortcuts.

On macOS, direct paste needs Accessibility access. Without it, Clipekho copies the clip and you paste it yourself.

## Development

```bash
yarn tauri dev
```

```bash
yarn test
```

```bash
cargo test --workspace
```

| Folder | Content |
| --- | --- |
| `crates/core` | encryption, storage, history and privacy rules |
| `crates/platform` | clipboard, paste and key storage for each system |
| `src-tauri` | windows, tray, shortcuts and commands |
| `src` | the interface, in React and TypeScript |

Bug reports and ideas are welcome as issues. Ask before you write a pull request.
