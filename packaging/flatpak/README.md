# Flatpak (desktop GUI)

Build the Linux GUI as a Flatpak bundle with `flatpak-builder`.

## Prerequisites

```bash
flatpak install flathub org.gnome.Platform//47 org.gnome.Sdk//47 \
  org.freedesktop.Sdk.Extension.rust-stable//24.08
```

## Cargo sources

Flatpak builds are offline, so every crate in `vault-native/Cargo.lock` is
declared as an archive source in `cargo-sources.json`. Regenerate it whenever
the lockfile changes:

```bash
python3 packaging/flatpak/generate-cargo-sources.py
```

`cargo-config.toml` points Cargo at the unpacked `cargo/vendor` directory.

## Build and run

```bash
flatpak-builder --force-clean --user --install build-dir \
  packaging/flatpak/com.librecrate.app.yml
flatpak run com.librecrate.app
```

## Notes

- The manifest builds the `v0.7.0` tag; update `tag:` (or switch to a commit)
  for later releases.
- File dialogs and opening documents rely on desktop portals
  (`GTK_USE_PORTAL=1`). If a host lacks portals, add `--filesystem=home` to
  `finish-args` locally.
- This manifest is not exercised by CI; it needs a machine with the Flatpak
  runtime to verify.
