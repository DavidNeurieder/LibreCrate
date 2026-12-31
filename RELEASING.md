# Releasing LibreCrate

This document covers how to cut a new release of LibreCrate across all targets.

## Pre-release checklist

1. All tests pass (`./gradlew connectedDebugAndroidTest`, `cargo test --workspace`)
2. Version numbers are bumped in:
   - `vault-native/core/Cargo.toml`
   - `vault-native/cli/Cargo.toml`
   - `vault-native/gui/Cargo.toml`
   - `app/build.gradle.kts` (`versionCode` + `versionName`)
3. `CHANGELOG.md` is updated with the new version
4. `F-DROID.md` recipe is updated with the new version/commit
5. `fastlane/metadata/android/en-US/changelogs/<versionCode>.txt` exists
6. Data-integrity gates pass (see `specification/data-integrity-tests.md`):
   - `cd vault-native && cargo test -p vault-native && cargo test -p librecrate`
     is green on the pinned toolchain — this covers the legacy-fixture guard, the
     encryption/tamper regressions, the backup/restore round trips, the migration
     tests, the malformed-import suite and the fuzz-seed corpus replay.
   - `cargo test -p vault-native -- --ignored --list` lists **only**
     `generate_data_integrity_fixtures`. CI enforces this; a skipped regression is
     a missing guarantee.
   - `git status --porcelain vault-native/core/tests/fixtures` is empty. Frozen
     fixtures are never regenerated to make a failing test pass.
   - If the container format, KDF defaults or SQLite schema changed this cycle,
     new frozen fixtures for the **previous** format were minted *before* the
     writer changed (procedure in
     `vault-native/core/tests/fixtures/data-integrity/README.md`).
   - Nightly fuzzing (`.github/workflows/nightly.yml`) has been green for ≥7 days,
     or every crash reproducer has been promoted into `fuzz/seeds/<target>/` and
     fixed.
   - `./gradlew connectedDebugAndroidTest` passes on the AVD (record device/API).

## Step 1: Tag the release

```bash
git tag -a v0.5.5 -m "Release v0.5.5"
git push origin v0.5.5
```

## Step 2: Build and sign Android APK

### First-time setup: create keystore

```bash
keytool -genkeypair -v \
  -keystore release.keystore \
  -alias librecrate \
  -keyalg RSA \
  -keysize 2048 \
  -validity 10000 \
  -storepass <your-store-password> \
  -keypass <your-key-password> \
  -dname "CN=Your Name, OU=Your Org, O=Your Org, L=City, ST=State, C=US"
```

Store `release.keystore` securely. It is gitignored. **Do not lose it** —
Android requires the same signing key for all updates.

### Get signing fingerprint for F-Droid

After the first signed release, get the SHA-256 fingerprint:

```bash
apksigner verify --print-certs app-release.apk | grep SHA-256
```

Put the lowercase hex fingerprint into `F-DROID.md` as
`AllowedAPKSigningKeys`.

### Build and sign

```bash
# 1. Build unsigned release APK
./gradlew assembleRelease

# 2. Sign manually with apksigner
apksigner sign \
  --ks release.keystore \
  --alias librecrate \
  --out app-release.apk \
  app/build/outputs/apk/release/app-release-unsigned.apk

# 3. Verify signature
apksigner verify --print-certs app-release.apk
```

The signed APK is at `app-release.apk` in the repo root.

### Reproducible Android build

Release APKs must be reproducible so F-Droid can verify them. Build from a
**clean** work tree at the tagged commit with:

- JDK 17
- Gradle 8.7 via `./gradlew` (never a system Gradle)
- Android NDK `28.2.13676358` (pinned in `gradle.properties`)
- Rust `1.94.0` and the targets from `vault-native/rust-toolchain.toml`

`SOURCE_DATE_EPOCH` is taken from the commit timestamp automatically. Do not
export it yourself unless you are reproducing an older artifact:
`LIBRECRATE_SOURCE_DATE_EPOCH` overrides it.

Verify a build before publishing:

```bash
# 1. Build twice from a clean tree and compare the unsigned APKs
rm -rf /tmp/librecrate-cargo-target
./gradlew clean assembleRelease
cp app/build/outputs/apk/release/app-release-unsigned.apk /tmp/local-1.apk
rm -rf /tmp/librecrate-cargo-target
./gradlew clean assembleRelease
scripts/compare_apks.sh \
  /tmp/local-1.apk \
  app/build/outputs/apk/release/app-release-unsigned.apk

# 2. Inspect the native library for machine-specific paths
unzip -p app/build/outputs/apk/release/app-release-unsigned.apk \
  lib/arm64-v8a/libvault_native.so > /tmp/libvault_native.so
strings /tmp/libvault_native.so | grep -E 'built on:|compiler:|ENGINESDIR|MODULESDIR'

# 3. Confirm the Gradle version recorded in the APK
grep buildSystemVersion \
  app/build/kotlinToolingMetadata/kotlin-tooling-metadata.json
```

The `compiler:`/`ENGINESDIR`/`MODULESDIR` lines must not contain absolute
paths, and the metadata must say `"8.7"`. Compare against an F-Droid build with
`scripts/compare_apks.sh`; differences are reported per file.

## Step 3: Build desktop binaries

The tag workflow (Step 4) builds the Linux x86_64, Windows x86_64, and macOS
arm64 packages automatically. The commands below are for local/manual builds or
additional targets.

### Option A: Tarball (recommended)

```bash
packaging/release.sh --arch x86_64-unknown-linux-gnu
```

Output: `out/releases/librecrate-linux-x86_64.tar.gz`

### Option B: AppImage

```bash
packaging/appimage/build-appimage.sh
```

Output: `out/appimage/LibreCrate-GUI-x86_64.AppImage`

### Option C: Cross-compile for aarch64

```bash
packaging/release.sh --arch aarch64-unknown-linux-gnu
```

### Option D: Windows portable zip + installer

On Windows (or using the `rust-gui-windows` CI artifact):

```powershell
cd vault-native
cargo build --release -p librecrate-gui -p librecrate
cd ..
.\packaging\windows\package-windows.ps1 `
  -GuiExe vault-native\target\release\librecrate-gui.exe `
  -CliExe vault-native\target\release\librecrate.exe `
  -Version 0.8.0
```

Outputs `out/releases/librecrate-windows-x86_64.zip` and
`out/releases/librecrate-0.8.0-setup.exe` (NSIS installer, requires `makensis`).

### Option E: macOS

On macOS (or via the `rust-gui-macos` CI artifact):

```sh
cd vault-native
cargo build --release -p librecrate-gui -p librecrate
```

The binaries land in `vault-native/target/release/`. Package them into a zip
for now; a signed `.pkg` will be added before the next release.

## Step 4: Create GitHub Release

Pushing the version tag (Step 1) automatically triggers
`.github/workflows/release.yml`, which:

1. Validates that the tag version matches `vault-native/{core,cli,gui}/Cargo.toml`
   and extracts the matching `## <version>` section from `CHANGELOG.md` as release notes
2. Creates a **draft** GitHub Release for the tag
3. Builds and attaches the desktop GUI packages:
   - `librecrate-linux-x86_64.tar.gz`
   - `librecrate-windows-x86_64.zip` and `librecrate-<version>-setup.exe`
   - `librecrate-macos-aarch64.zip`

Android APK signing is still manual (Step 2). Once the workflow's `verify` job
is green, go to the draft release for the tag, attach `app-release.apk`, review
the notes and assets, then click **Publish release**.

## Step 5: F-Droid

F-Droid auto-detects new tags via `UpdateCheckMode: Tags` in the metadata.
When you push a new tag:

1. F-Droid detects the new version
2. Builds from source using the recipe in `F-DROID.md`
3. Downloads your signed APK from the GitHub Release
4. Verifies the builds match byte-for-byte
5. If they match, publishes your signed APK
6. If they don't match, publishes F-Droid's own build

No manual action needed unless the build fails. Check
https://gitlab.com/fdroid/fdroiddata/-/merge_requests for new MRs.

## Version numbering

- Android uses `versionCode` (integer, incremented per release) and `versionName`
  (semantic version string)
- Rust crates use semantic versioning (`0.4.0`)
- All targets share the same version string — bump them in sync
