#!/usr/bin/env python3
"""Generate Flatpak cargo sources from a Cargo.lock file.

Usage:
    packaging/flatpak/generate-cargo-sources.py [--lock vault-native/Cargo.lock] [--output packaging/flatpak/cargo-sources.json]

Only registry dependencies are supported; if the lockfile contains git
dependencies, use flatpak-cargo-generator instead:
https://github.com/flatpak/flatpak-builder-tools/tree/master/cargo
"""

from __future__ import annotations

import argparse
import json
import pathlib
import tomllib


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--lock", default="vault-native/Cargo.lock")
    parser.add_argument("--output", default="packaging/flatpak/cargo-sources.json")
    args = parser.parse_args()

    lock_path = pathlib.Path(args.lock)
    with lock_path.open("rb") as handle:
        lock = tomllib.load(handle)

    sources = []
    for package in lock.get("package", []):
        source = package.get("source")
        if not source:
            continue
        if source.startswith("git+"):
            raise SystemExit(
                f"git dependency not supported: {package['name']} {package['version']}; "
                "use flatpak-cargo-generator"
            )
        if not source.startswith("registry+"):
            raise SystemExit(f"unsupported source for {package['name']}: {source}")
        name = package["name"]
        version = package["version"]
        sources.append(
            {
                "type": "archive",
                "archive-type": "tar-gzip",
                "url": f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
                "sha256": package["checksum"],
                "dest": f"cargo/vendor/{name}-{version}",
            }
        )

    output_path = pathlib.Path(args.output)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(json.dumps(sources, indent=2) + "\n")
    print(f"wrote {len(sources)} sources to {output_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
