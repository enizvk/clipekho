<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="">

# Clipekho

**A private clipboard history. Encrypted, and it never leaves your computer.**

macOS and Windows · free and open source

**[Website](https://soft.eniz.eu/clipekho/)** · [Download](https://github.com/enizvk/clipekho/releases/latest)

<img src="docs/demo.gif" width="880" alt="Browsing clips, previewing them, searching and switching to cards">

</div>

> [!NOTE]
> Clipekho is in beta.

- Every clip is encrypted. No account, sync, tracking or ads.
- Common secrets are hidden and then deleted. Clipekho is hidden during screen sharing on a best-effort basis.
- Search, lists, pins, type filters and text search inside images.
- It goes online only to check for and download updates.

It does not protect against malware running as your user, and nobody has audited it. See [SECURITY.md](SECURITY.md). All features and demos are on the [website](https://soft.eniz.eu/clipekho/).

## Install

Get the latest version from [Releases](https://github.com/enizvk/clipekho/releases/latest):

- **macOS 13 or later** (Apple Silicon and Intel): the `.dmg` file.
- **Windows x64:** the `-setup.exe` file.

On macOS you can also install or update with one command, which gets no warning. Apple has not checked the app, so [read the script](scripts/install-mac.sh) first.

```bash
curl -fsSL https://raw.githubusercontent.com/enizvk/clipekho/main/scripts/install-mac.sh | bash
```

The builds are not signed by Apple or Microsoft, so your system warns you or blocks the first start. On macOS, direct paste needs Accessibility access. The Windows shortcut is <kbd>Shift</kbd><kbd>Ctrl</kbd><kbd>V</kbd>.

To report a problem, turn on **Settings > General > Keep a log**, repeat the problem, click **Save a copy…** and attach the file to an [issue](https://github.com/enizvk/clipekho/issues). The log never holds clips, passwords, searches, file names or app names.

## Build from source

You need [Rust](https://rustup.rs), Node.js 24 and Yarn, plus the Xcode Command Line Tools on macOS or the C++ Build Tools and WebView2 on Windows.

```bash
yarn install
yarn tauri build
```

The app lands in `target/release/bundle`.

## Development

```bash
yarn tauri dev
yarn format
yarn test
cargo test --workspace
```

`crates/core` holds storage, encryption and rules. `crates/platform` talks to each system. `src-tauri` is the app shell and `src` the React interface.

Bug reports, ideas and pull requests are welcome.

## Releasing

Set the same version in `src-tauri/tauri.conf.json` and `Cargo.toml`, then push a `v` tag such as `v1.0.0-beta.1`. The release workflow builds macOS and Windows and creates a draft release. Publish the draft to offer the update.

It needs the update signing key in the repository secret `TAURI_SIGNING_PRIVATE_KEY`.

To keep Accessibility access across updates, make a signing certificate once with `scripts/signing-cert.sh ~/clipekho-signing`. Add its two files as the secrets `MAC_SIGN_P12` and `MAC_SIGN_PASSWORD`, and back up the folder.

## License

[GPL-3.0](LICENSE).
