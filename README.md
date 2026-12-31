# LibreCrate — offline document vault


[<img src="https://fdroid.gitlab.io/artwork/badge/get-it-on.png"
     alt="Get it on F-Droid"
     height="60">](https://f-droid.org/en/packages/com.librecrate.app/)

**Version 0.8.0** · 

Encrypted document vault for Android, Linux, macOS, and Windows — stores, views, organizes, and searches PDFs, EPUBs, PKPass files, comic archives (CBZ), images, and personal notes. All documents are encrypted at rest with optional password protection and zero network access.

## Platforms

| Platform | UI | Status |
|----------|-----|--------|
| Android | Jetpack Compose | Stable |
| Desktop (Linux/macOS/Windows) | Iced (Rust) | Stable |
| CLI (Linux/macOS/Windows) | Terminal with interactive REPL | Stable |
| Android Kotlin → Rust bridge | UniFFI | Stable |

## Features

- **Six document types**: PDF, EPUB, PKPass (Apple Wallet passes), CBZ comics, Images, and Markdown notes
- **Encryption at rest**: AES-256-GCM per-file encryption; master key wrapped via Argon2id + AES-256 Key Wrap (RFC 3394)
- **Optional password**: Even with the device unlocked, content can't be read without the password
- **Automatic idle locking**: configurable inactivity timeout (15 minutes by default; 5/10/15/30/60 minutes or off) with a 60-second warning, optional lock on screen off/suspend, active-reading pause (with a 4-hour cap), and manual "Lock now"
- **No network**: Zero internet permission — your documents never leave the device
- **Library view**: Grid/list, type filter, favorites, sort options, and reading-progress indicators
- **Reading position**: Remembers last page for PDFs and comics, last location for EPUBs; shows "Page X of Y" / "% read" on cards
- **Full-text search**: FTS5 search across title, author, description, and extracted document text, with highlighted snippets
- **In-document search**: find text within a PDF or EPUB while reading
- **Import**: Share intents (single or multiple) and SAF file picker (bulk import)
- **Thumbnails**: generated automatically for PDFs, EPUBs, PKPass files, comics, and images — including documents restored from older backups that did not include one
- **Backup**: Single encrypted `.librecrate-backup` file via SAF, verified by your password; importing merges into an existing library, preserves thumbnails stored in the backup, and recreates any that are missing
- **Cross-platform backup**: Backups created on Android can be restored on desktop and vice versa
- **F-Droid only**: No Google Play Services, Firebase, Crashlytics, or AdMob

### Desktop GUI

- **Iced-based native UI** with vault creation, unlock, document library, and settings
- **Multi-file import**: Drag-and-drop or file picker for bulk document import
- **Collections & Tags**: Organize documents into collections and tag them
- **Backup/Restore**: Export and import encrypted backups from the GUI; imports merge into the existing library and recreate missing thumbnails
- **Password change**: Change vault password from the settings screen
- **Settings**: Theme selection, vault info, and security options including automatic locking, timeout, reading pause, suspend lock, and "Lock now"
- **Fullscreen reading mode**: `F11` / the viewer Fullscreen button enter an immersive document view (navbar, toolbar, and side panels hidden) with a small auto-hiding HUD; `Escape` leaves it first, and the reading position, zoom, and open panels are restored afterwards

### CLI

- **Interactive REPL**: Launch `librecrate` with no arguments for a persistent shell session — enter vault and password once, then run commands
- **One-shot mode**: `librecrate <command> <vault_dir> -p <password>` for scripting and automation
- **Commands**: `init`, `import`, `list`, `open`, `delete`, `search`, `backup`, `restore`
- **Readline support**: Command history (up/down arrows), line editing, ctrl-c/ctrl-d
- **Tab completion**: Command names auto-complete

### Android Viewers

- **PDF** (MuPDF): paginated scroll, pinch-to-zoom/pan, fit modes (width/page/actual), night mode, last-page memory
- **EPUB** (Readium 2): reflowable reader, table of contents, reader settings (font family/size, line height, margins), reading progress, rename/favorite/delete
- **Fullscreen reading mode**: PDF/EPUB viewers have a single **Fullscreen** overflow-menu toggle with a transient auto-hiding HUD (2.5 s inactivity, re-shown on tap) and `BackHandler` priority in fullscreen; system bars/cutouts are hidden and restored, and the reading position is preserved
- **Comics** (CBZ): thumbnail grid + full-page reader, zoom/pan, last-page memory
- **Apple Wallet pass** (PKPass): pass fields, themed colors, logo/strip images, barcode display (ZXing)
- **Images**: full-screen Coil viewer with zoom/pan and an info overlay
- **Notes**: Markdown editor with live preview, formatting toolbar, word/character count, and debounced autosave

## Built with

| Library | Purpose |
|---------|---------|
| [Jetpack Compose](https://developer.android.com/jetpack/compose) | Android UI framework |
| [Iced](https://iced.rs/) | Desktop GUI framework (Rust) |
| [Clap](https://docs.rs/clap) | CLI argument parsing |
| [Rustyline](https://docs.rs/rustyline) | Interactive REPL (line editing, history) |
| [Coil](https://coil-kt.github.io/coil/) | Image loading (Android) |
| [MuPDF](https://mupdf.com/) | PDF rendering |
| [Readium](https://readium.org/) | EPUB reader toolkit |
| [ZXing](https://github.com/zxing/zxing) | Barcode display |
| [CommonMark](https://github.com/commonmark/commonmark-java) | Markdown parsing |
| [Apache Commons Compress](https://commons.apache.org/proper/commons-compress/) | Comic archive (CBZ) extraction |
| [Argon2id](https://en.wikipedia.org/wiki/Argon2) + [AES-256-GCM](https://en.wikipedia.org/wiki/Galois/Counter_Mode) (Rust) | Encryption at rest |
| [SQLCipher](https://www.zetetic.net/sqlcipher/) (Rust via `rusqlite`) | Encrypted database |
| [UniFFI](https://mozilla.github.io/uniffi-rs/) | Kotlin–Rust bridge |

## Security

| Layer | Mechanism |
|-------|-----------|
| Key derivation | Argon2id (19 MiB memory, 2 iterations, 2 parallelism) |
| Key wrapping | AES-256 Key Wrap (RFC 3394) |
| File encryption | AES-256-GCM (12-byte IV, 128-bit tag) |
| Password mode | Master key wrapped with password-derived key; device key deleted |
| Device-key mode | Master key wrapped with per-device AES key (no password) |
| Lock | Automatic idle lock (15 min default, configurable) + manual lock; clears in-memory master key, SQLCipher connection, and sensitive UI/viewer state; requires password re-entry |
| Backup | Encrypted Zip bundle with wrapped master key + DB + files |

## Project Structure

```
librecrate/
├── vault-native/
│   ├── core/          vault-native: shared Rust library (crypto, DB, merge, backup)
│   ├── cli/           librecrate CLI (interactive REPL + one-shot commands)
│   └── gui/           librecrate-gui (Iced desktop application)
├── app/               Android application
├── gradle/            Gradle build scripts
└── fastlane/          F-Droid metadata and screenshots
```

## Building

### Android

```sh
git clone https://github.com/DavidNeurieder/librecrate
cd librecrate
./gradlew assembleDebug
```

APK at `app/build/outputs/apk/debug/app-debug.apk`.

Requires Android SDK 36 (`compileSdk`). Set `ANDROID_HOME` or create `local.properties`:

```
sdk.dir=/path/to/Android/Sdk
```

The Rust native library (`vault-native`) is auto-built by Gradle via UniFFI — no manual steps needed. Install the Rust toolchain if missing:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Desktop CLI and GUI

```sh
cd vault-native

# Build CLI
cargo build --release --package librecrate
# → target/release/librecrate (or librecrate.exe on Windows)

# Build GUI
cargo build --release --package librecrate-gui
# → target/release/librecrate-gui (or librecrate-gui.exe on Windows)
```

### Windows

Download either the portable zip (`librecrate-windows-x86_64.zip`) or the
installer (`librecrate-<version>-setup.exe`) from GitHub Releases:

- **Installer**: per-user install into `%LOCALAPPDATA%\Programs\LibreCrate` — no
  administrator rights required. Adds Start Menu and Desktop shortcuts, an
  entry in Add/Remove Programs, and (optionally) LibreCrate in the Windows
  "Open with" menu for supported documents without changing your default app.
- **Portable zip**: unpack and run `librecrate-gui.exe` directly.

Vaults default to `%LOCALAPPDATA%\librecrate\vault` and config to
`%APPDATA%\librecrate\config.toml`. Drag-and-drop, native file dialogs, and
backups compatible with Linux/macOS/Android are supported. Binaries are
unsigned, so Windows SmartScreen may show a first-run warning.

To build and package locally on Windows (requires Rust 1.94.0, Strawberry Perl,
and NASM for vendored OpenSSL):

```powershell
cd vault-native
cargo build --release -p librecrate-gui -p librecrate
cd ..
.\packaging\windows\package-windows.ps1 `
  -GuiExe vault-native\target\release\librecrate-gui.exe `
  -CliExe vault-native\target\release\librecrate.exe `
  -Version 0.8.0
```

### macOS

Build with the Apple target (no extra system packages; Perl is preinstalled on
GitHub macOS runners):

```sh
cd vault-native
cargo build --release -p librecrate-gui -p librecrate
```

The binary lands in `target/release/librecrate-gui`. Vaults default to
`~/Library/Application Support/librecrate/vault` and config to
`~/Library/Application Support/librecrate/config.toml`. No installer exists yet;
a portable zip and a signed `.pkg` will be added before the next release.

## Testing

### Android

```sh
# Unit tests (JUnit 4 + MockK + Robolectric + Turbine)
./gradlew testDebugUnitTest

# Instrumented tests (AndroidJUnit4 + Compose Test)
./gradlew connectedDebugAndroidTest
```

- 120+ unit tests
- 47+ instrumented tests

### Desktop (CLI + GUI + Core)

```sh
cd vault-native
cargo test --workspace
```

- 226+ tests (CLI integration, GUI unit, core unit, e2e)

## CLI Usage

```sh
# Show available commands
librecrate

# Launch interactive REPL (vault defaults to current directory)
librecrate repl ~/my-vault -p "mypassword"
# librecrate> list
# librecrate> import ~/file.pdf
# librecrate> search algorithm
# librecrate> backup -o ~/backup.librecrate-backup
# librecrate> quit

# One-shot mode (for scripts/automation)
librecrate init ~/my-vault -p "mypassword" --from ~/Documents
librecrate import ~/my-vault -p "mypassword" ~/file.pdf ~/file.epub
librecrate list ~/my-vault -p "mypassword"
librecrate search ~/my-vault -p "mypassword" "search term"
librecrate backup ~/my-vault -p "mypassword" -o ~/backup.librecrate-backup
librecrate restore ~/my-vault -p "mypassword" ~/backup.librecrate-backup
```

## Known Limitations (current build)

- **Desktop suspend detection is best-effort** — OS sleep is inferred from a missed-tick gap; Android uses foreground/screen-off lifecycle callbacks.
- **Barcodes are display-only** — passes show barcodes; there is no camera scanning.
- **FTS after merge restore** — full-text search may not work immediately after restoring a backup via merge.

## Screenshots

<img src="fastlane/metadata/android/en-US/images/phoneScreenshots/1.png" width="180" alt="Screenshot 1"> <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/2.png" width="180" alt="Screenshot 2"> <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/3.png" width="180" alt="Screenshot 3"> <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/4.png" width="180" alt="Screenshot 4"> <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/5.png" width="180" alt="Screenshot 5"> <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/6.png" width="180" alt="Screenshot 6"> <img src="fastlane/metadata/android/en-US/images/phoneScreenshots/7.png" width="180" alt="Screenshot 7"> 

## AllowedAPKSigningKeys to verify Releases:

SHA-256: 11f860ee7ac19b8d992a52bf114a491f9b8b598091b7a5e94ce775b50e6e69fa

## License

AGPL-3.0-only. See [LICENSE](LICENSE) for details.
