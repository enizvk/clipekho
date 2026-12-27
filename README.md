<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="">

# Clipekho

**Your clipboard history, encrypted and kept on your own computer.**

macOS and Windows · free for personal use

<br>

<img src="docs/demo.gif" width="880" alt="Browsing clips, previewing them, searching and switching to cards">

</div>

## Features

**Find it fast.** Press <kbd>⇧</kbd><kbd>⌘</kbd><kbd>V</kbd>, start typing, press <kbd>Enter</kbd>. Search and type filters cover text, links, colors, images and files.

**Two layouts.** A compact list with a preview pane, or a row of cards.

<div align="center">
<img src="docs/cards.png" width="960" alt="Clipekho card view">
</div>

**Keep what matters.** Pin clips, sort them into your own lists, and paste as original or plain text.

**Decide what is never saved.** Exclude apps, content or file types, and set how long history stays.

<div align="center">
<img src="docs/settings.png" width="640" alt="Exclusion settings">
</div>

## Privacy

- No network access. No account, sync or telemetry.
- Every record is encrypted with XChaCha20-Poly1305. The key stays in the macOS Keychain or Windows Credential Manager.
- Clips that password managers mark private are skipped.
- Detected keys, tokens and card numbers are masked, then deleted after 10 minutes by default.

It does not protect against malware running as your user, and nobody has audited it. See [SECURITY.md](SECURITY.md) to report a problem.

## Install

There are no downloads yet, so build it from source. You need [Rust](https://rustup.rs), Node.js 24 and Yarn, plus the Xcode Command Line Tools on macOS or the C++ Build Tools and WebView2 on Windows.

```bash
yarn install
yarn tauri build
```

The app lands in `target/release/bundle`.

- **macOS 13 or later.** Direct paste needs Accessibility access. The build is unsigned, so macOS asks for Keychain access again after each rebuild.
- **Windows.** Not tried on a real machine yet. The shortcut is <kbd>Shift</kbd><kbd>Ctrl</kbd><kbd>V</kbd>.

## Development

```bash
yarn tauri dev
yarn test
cargo test --workspace
```

`crates/core` holds storage, encryption and rules. `crates/platform` talks to each system. `src-tauri` is the app shell and `src` the React interface.

Bug reports and ideas are welcome as issues. Please ask before writing a pull request.

## License

Free for personal use. Companies and paid work need a commercial license: open an issue titled "Commercial license". The source is public, but this is not open source. See [LICENSE.md](LICENSE.md).
