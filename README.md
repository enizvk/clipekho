<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="">

# Clipekho

**A private clipboard history. Encrypted, and it never leaves your computer.**

macOS and Windows · no account, no tracking · free and open source

<br>

<img src="docs/demo.gif" width="880" alt="Browsing clips, previewing them, searching and switching to cards">

</div>

> [!NOTE]
> Clipekho is in beta, and only tested on macOS so far. The Windows version builds and passes its automated tests, but nobody has tried it on a real Windows computer yet. If you do, please [report what you find](https://github.com/enizvk/clipekho/issues).

## Private by default

- **Your clips stay on your computer.** There is no account, no sync, no tracking and no ads.
- **Every clip is encrypted** with XChaCha20-Poly1305. The key stays in the macOS Keychain or Windows Credential Manager.
- **Secrets are hidden for you.** Common keys, tokens and card numbers are replaced with dots, then deleted after 10 minutes unless you change that.
- **Password managers are respected.** Clips they mark as private are skipped, or for some of them saved masked.
- **Long text can be opened in your editor.** This writes an unencrypted temporary copy that only your account can read. Clipekho deletes it when it quits.
- **Hidden during screen sharing.** Clipekho also stays out of recordings and screenshots. You can turn this off. Your system may not stop every app. On a Mac, the menu bar icon is crossed out while you share, and red if others can see Clipekho.
- **Text in images is read on your computer** by macOS or Windows. Known secrets are left out before it is stored.
- **One network use:** checking GitHub for updates and downloading them. You can set it to run only when you ask.
- **Open source,** so you can check all of this yourself.

What it can't do: it does not protect against malware running as your user, and nobody has audited it. Only known secret formats are detected. In very long text, only the first 1 MB is searched. See [SECURITY.md](SECURITY.md) to report a problem.

## Features

**Privacy controls**
- Choose for each kind of secret: save it, mask it, or never save it
- Turn on more formats, such as passwords in links, request headers and service tokens
- Pick how long hidden clips are kept, from 1 minute to 1 day, or never save them
- Reveal a hidden clip only when you click, and hide it again when you leave the window
- Paste safely: known secrets are replaced with labels such as `[API KEY]`, and you can check the text first
- Never save from chosen apps, file patterns, types, text, patterns or clipboard formats
- Skip private, temporary, blank, very short or very large clips
- Pause capture, or empty the system clipboard

**History**
- Text, links, colors, images and files
- Search that forgives typos, and filters by type
- Find screenshots and image files by the text in them, and copy that text
- Pin clips, or sort them into your own lists
- Add a title, edit the text, save a clip to a file, and undo a delete
- Keep history by age and by count, or clear a date range

**Pasting and files**
- Paste straight into the app you were using, or only copy
- Original or plain text, also for the newest clip from any app
- Quick paste: hold a key and press 1 to 9
- Open copied files with any app, or reveal them in Finder or Explorer

**Looks**
- List or card layout, with a condensed option
- Preview pane for text, images and Markdown or code files
- File type icons, image thumbnails and source app icons
- Light, dark or system theme, in your system accent color
- Frosted glass panel with adjustable opacity
- Your choice of font, with adjustable font size, interface size and panel size
- Smooth motion that respects the reduce-motion setting

**Window and settings**
- Opens where you left it, near the cursor, or at the screen center, top or bottom
- Keep it on top, or let it close when you click elsewhere
- Recordable shortcuts, a menu bar or taskbar icon, and start at login
- Export and import settings, without your clips
- Signed updates from GitHub releases, automatic on macOS unless you turn that off. Windows tells you first.

## Install

Get the latest version from [Releases](https://github.com/enizvk/clipekho/releases/latest):

- **macOS 13 or later** (Apple Silicon and Intel): the `.dmg` file.
- **Windows x64:** the `-setup.exe` file. Not tested on a real computer yet.

The builds are not signed by Apple or Microsoft, so your system warns you or blocks the first start. Some antivirus tools may flag the app. On macOS, direct paste needs Accessibility access, and macOS may ask for Keychain access again after an update. The Windows shortcut is <kbd>Shift</kbd><kbd>Ctrl</kbd><kbd>V</kbd>.

### Report a problem

1. Turn on **Settings > General > Keep a log**, then make the problem happen again.
2. Click **Save a copy…** and turn the log off.
3. Open an [issue](https://github.com/enizvk/clipekho/issues) and attach the file.

The log is off by default and stays on your computer. It holds what happened and when, the type and rough size of a clip, and a few of your settings. It never holds clips, passwords, searches, file names or app names.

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
yarn format
yarn test
cargo test --workspace
```

`crates/core` holds storage, encryption and rules. `crates/platform` talks to each system. `src-tauri` is the app shell and `src` the React interface.

Bug reports, ideas and pull requests are welcome.

## Releasing

Set the same version in `src-tauri/tauri.conf.json` and `Cargo.toml`, then push a `v` tag such as `v1.0.0-beta.1`. The release workflow builds macOS and Windows and creates a draft release. Publish the draft to offer the update.

It needs the update signing key in the repository secret `TAURI_SIGNING_PRIVATE_KEY`.

## Support

If Clipekho is useful to you, you can [sponsor its development](https://github.com/sponsors/enizvk).

## License

[GPL-3.0](LICENSE). You can use, change and share it. If you distribute a changed version, publish its source under the same license.
