<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="">

# Clipekho

**Your clipboard history, encrypted and kept on your own computer.**

macOS and Windows · free and open source

<br>

<img src="docs/demo.gif" width="880" alt="Browsing clips, previewing them, searching and switching to cards">

</div>

## Features

**History**
- Text, links, colors, images and files
- Search every word you type, and filter by type
- Pin clips, or sort them into your own lists
- Add a title, edit the text, save a clip to a file, and undo a delete

**Pasting**
- Paste straight into the app you were using, or only copy
- Original or plain text
- Quick paste: hold a key and press 1 to 9
- Paste the newest clip as plain text from any app

**Looks**
- List or card layout, with a condensed option
- Preview pane for text, images and Markdown or code files
- File type icons, image thumbnails and source app icons
- Light, dark or system theme, in your system accent color
- Adjustable font size, interface size and panel size
- Smooth motion that respects the reduce-motion setting

**Window**
- Opens at the screen center, top, bottom, near the cursor or where you left it
- Keep it on top, or let it close when you click elsewhere
- Recordable shortcuts, a menu bar or taskbar icon, and start at login

**Control**
- Never save from chosen apps, file patterns, types, text, patterns or clipboard formats
- Skip private, temporary, blank, very short or very large clips
- Keep history by age and by count, or clear a date range
- Pause capture, or empty the system clipboard
- Export and import settings
- Signed updates from GitHub releases, automatic unless you turn that off

## Privacy

- The only network use is the update check against GitHub. No account, sync or telemetry.
- Every record is encrypted with XChaCha20-Poly1305. The key stays in the macOS Keychain or Windows Credential Manager.
- Clips that password managers mark private are skipped.
- Detected keys, tokens and card numbers are masked, then deleted after 10 minutes by default.

It does not protect against malware running as your user, and nobody has audited it. See [SECURITY.md](SECURITY.md) to report a problem.

## Install

Get the latest version from [Releases](https://github.com/enizvk/clipekho/releases/latest):

- **macOS 13 or later** (Apple Silicon and Intel): the `.dmg` file.
- **Windows x64:** the `-setup.exe` file. Not tried on a real machine yet.

The builds are not signed by Apple or Microsoft, so your system warns you or blocks the first start. Some antivirus tools may flag the app. On macOS, direct paste needs Accessibility access, and macOS may ask for Keychain access again after an update. The Windows shortcut is <kbd>Shift</kbd><kbd>Ctrl</kbd><kbd>V</kbd>.

### Build from source

You need [Rust](https://rustup.rs), Node.js 24 and Yarn, plus the Xcode Command Line Tools on macOS or the C++ Build Tools and WebView2 on Windows.

```bash
yarn install
yarn tauri build
```

The app lands in `target/release/bundle`.

## Development

```bash
yarn tauri dev
yarn test
cargo test --workspace
```

`crates/core` holds storage, encryption and rules. `crates/platform` talks to each system. `src-tauri` is the app shell and `src` the React interface.

Bug reports, ideas and pull requests are welcome.

## Releasing

Set the same version in `src-tauri/tauri.conf.json` and `Cargo.toml`, then push a `v` tag such as `v0.1.0`. The release workflow builds macOS and Windows and creates a draft release. Publish the draft to offer the update.

It needs the update signing key in the repository secret `TAURI_SIGNING_PRIVATE_KEY`.

## Support

If Clipekho is useful to you, you can [sponsor its development](https://github.com/sponsors/enizvk).

## License

[GPL-3.0](LICENSE). You can use, change and share it. If you distribute a changed version, publish its source under the same license.

Copyright (c) 2026 Eniz Karadzha.
