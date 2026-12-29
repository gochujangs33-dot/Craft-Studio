"""Fetch manifest-pinned Windows portable archives into dist/apps."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import shutil
import tempfile
import urllib.error
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent.parent


def packages(root):
    registry = json.loads((root / "registry.json").read_text(encoding="utf-8-sig"))
    versions = json.loads((root / "version.json").read_text(encoding="utf-8-sig"))["apps"]
    for app in registry["apps"]:
        key = app["id"]
        # In-process editions install presets embedded in the launcher.
        if key in {"aicraft", "cinemacraft", "cardcraft"}:
            continue
        info = versions[key]
        # Installer-based apps and web shortcuts use the launcher instead.
        if info["asset"].endswith("-windows-x64-portable.zip"):
            yield key, app["repo"], info["version"], info["asset"]


def download(repo, version, name, path):
    for tag in ("v" + version, version):
        request = urllib.request.Request(
            f"{repo}/releases/download/{tag}/{name}", headers={"User-Agent": "ArtCraftStudio"}
        )
        try:
            with urllib.request.urlopen(request, timeout=180) as response, path.open("wb") as out:
                shutil.copyfileobj(response, out, 1024 * 1024)
            return
        except urllib.error.HTTPError as exc:
            if exc.code != 404 or tag == version:
                raise


def install(item, root=ROOT, *, mirror=False, keep_cache=False):
    key, repo, version, name = item
    if not key or not key.replace("-", "").replace("_", "").isalnum() or Path(name).name != name:
        raise ValueError("Invalid package name")
    targets = [root / "dist" / "apps" / key]
    if mirror:
        targets.append(root / "apps" / key)
    pending = []
    for dest in targets:
        stamp = dest / ".version"
        binary = dest / (key + ".exe")
        if not (stamp.is_file() and stamp.read_text(encoding="utf-8-sig").strip() == version
                and binary.is_file() and binary.stat().st_size):
            pending.append(dest)
    if not pending:
        return

    cache = root / ".cache" / "downloads"
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=cache) as work:
        staged = Path(work) / name
        cached = cache / name
        archive = cached if cached.is_file() and zipfile.is_zipfile(cached) else staged
        if archive == staged:
            download(repo, version, name, staged)
        extracted = Path(work) / "expanded"
        with zipfile.ZipFile(archive) as package:
            package.extractall(extracted)
        children = list(extracted.iterdir())
        source = children[0] if len(children) == 1 and children[0].is_dir() else extracted
        binary = source / (key + ".exe")
        if not binary.is_file() or binary.stat().st_size == 0:
            raise ValueError(f"Missing executable for {key}")
        if keep_cache and archive == staged:
            staged.replace(cached)
        for dest in pending:
            shutil.copytree(source, dest, dirs_exist_ok=True)
            (dest / ".version").write_text(version, encoding="utf-8")
            print(f"Installed {key} {version} in {dest}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mirror", action="store_true", help="Also copy apps to the development apps folder")
    parser.add_argument("--keep-cache", action="store_true", help="Retain newly downloaded ZIPs")
    args = parser.parse_args()
    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(install, item, **vars(args)) for item in packages(ROOT)]
        for job in jobs:
            job.result()


if __name__ == "__main__":
    main()
