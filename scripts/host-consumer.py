"""Print pinned Cargo dependencies or verify them from an independent workspace."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
PATCHES = MANIFEST["patch"]["crates-io"]
HOST = "aingle_wasmer_host"


def fragment(url, rev, omit=None):
    def source(path):
        if url:
            return f'{{ git = "{url}", rev = "{rev}" }}'
        return f'{{ path = {json.dumps((ROOT / path).as_posix())} }}'

    lines = ["[dependencies]", f'{HOST} = {source("crates/host")}', "", "[patch.crates-io]"]
    for name, patch in PATCHES.items():
        if name != omit:
            lines.append(f'{name} = {source(patch["path"])}')
    return "\n".join(lines)


def check(directory, url, rev):
    def manifest(omit=None):
        package = """[package]
name = "host-consumer"
version = "0.1.0"
edition = "2021"
publish = false

[workspace]
"""
        (directory / "Cargo.toml").write_text(package + fragment(url, rev, omit), encoding="utf-8")

    (directory / "src").mkdir()
    shutil.copyfile(ROOT / "scripts/host-consumer.rs", directory / "src/main.rs")
    manifest()
    subprocess.run(["cargo", "generate-lockfile"], cwd=directory, check=True)
    lock = tomllib.loads((directory / "Cargo.lock").read_text(encoding="utf-8"))
    expected = f"git+{url}?rev={rev}#{rev}" if url else None
    resolved = {p["name"] for p in lock["package"] if p.get("source") == expected}
    missing = {HOST, *PATCHES} - resolved
    if missing:
        raise SystemExit(f"Wrong source or unused host patches: {sorted(missing)}")
    subprocess.run(["cargo", "audit", "--deny", "warnings"], cwd=directory, check=True)
    subprocess.run(["cargo", "run", "--locked"], cwd=directory, check=True)

    # An unrelated resolution failure must not make a negative test pass.
    for name in PATCHES:
        manifest(omit=name)
        result = subprocess.run(
            ["cargo", "generate-lockfile", "--offline"], cwd=directory, capture_output=True, text=True
        )
        if result.returncode == 0 or "aingle-host-patches" not in result.stderr:
            raise SystemExit(f"Expected a missing patch error for {name}: {result.stderr}")
        print(f"Rejected missing patch: {name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="test the local Git HEAD")
    mode.add_argument("--check-paths", action="store_true", help="test the working tree")
    args = parser.parse_args()
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    if args.check or args.check_paths:
        with tempfile.TemporaryDirectory(prefix="host-consumer-") as temp:
            check(Path(temp), ROOT.as_uri() if args.check else None, revision)
    else:
        print(fragment(MANIFEST["workspace"]["package"]["repository"], revision))
