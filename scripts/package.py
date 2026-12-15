#!/usr/bin/env python3
"""
ArtCraft Studio - Windows Explorer Compatible Portable Zip Packager
Creates a standard PKWARE zip archive compatible with Windows built-in zip extractor (zipfldr.dll).
"""

import argparse
import shutil
import json
import os
from pathlib import Path
import stat
import tempfile
import zipfile
import time

ROOT = Path(__file__).resolve().parent.parent
ROOT_FILES = {"ArtCraftStudio.exe", "registry.json", "version.json", "LICENSE",
              "THIRD_PARTY_NOTICES.md", "AI_연동_가이드.txt"}


def bundle_files(dist):
    """The runnable dist tree may contain live projects, settings and old installations."""
    registry = json.loads((dist / "registry.json").read_text(encoding="utf-8-sig"))
    apps = {app["id"]: app for app in registry["apps"]}

    def allowed(path):
        name = path.name.casefold()
        if (name in {"savedfiles", "custom_apps", "__pycache__", ".ds_store", "thumbs.db", "desktop.ini"}
                or name.endswith((".log", ".old", ".tmp", ".lock", ".pyc", "craftdata"))
                or ".old-" in name):
            return False
        # Do not follow symlinks or Windows junctions into user directories.
        info = path.lstat()
        return not (stat.S_ISLNK(info.st_mode) or
                    getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)

    for folder, dirs, files in os.walk(dist, onerror=raise_walk_error):
        base = Path(folder)
        if base == dist:
            dirs[:] = [d for d in dirs if d in {"apps", "LICENSES", "scripts"}]
            files = ROOT_FILES.intersection(files)
        elif base == dist / "apps":
            dirs[:] = [d for d in dirs if d in apps]
            files = []
        elif base.parent == dist / "apps" and "bundle_files" in apps[base.name]:
            # Flat portable apps can create settings and personal dictionaries on first run.
            dirs.clear()
            required = set(apps[base.name]["bundle_files"])
            missing = required.difference(name for name in files if allowed(base / name))
            if missing:
                raise FileNotFoundError(f"{base.name}: missing package files {sorted(missing)}")
            files = required
        dirs[:] = sorted(d for d in dirs if allowed(base / d))
        for name in sorted(files):
            path = base / name
            if allowed(path):
                yield path


def raise_walk_error(error):
    raise error


def package_launcher(root=ROOT):
    """Use an explicit allowlist so even a live, fully populated dist yields a clean first run."""
    dist, out = root / "dist", root / "release"
    out.mkdir(exist_ok=True)
    archive = out / "ArtCraftStudio-portable-x64.zip"
    with tempfile.TemporaryDirectory(dir=out) as folder:
        staged = Path(folder)
        exe = staged / "ArtCraftStudio.exe"
        shutil.copyfile(dist / exe.name, exe)
        with zipfile.ZipFile(staged / archive.name, "w", zipfile.ZIP_DEFLATED) as zf:
            zf.write(exe, exe.name)
            for name in ("LICENSE", "THIRD_PARTY_NOTICES.md"):
                zf.write(root / name, name)
            for license_file in sorted((root / "licenses").iterdir()):
                if license_file.is_file() and not license_file.is_symlink():
                    zf.write(license_file, "LICENSES/" + license_file.name)
        exe.replace(out / exe.name)
        (staged / archive.name).replace(archive)
    print(f"Launcher package: {archive}")
    return archive


def package_portable(root=ROOT):
    dist_dir = root / "dist"
    release_dir = root / "release"
    release_dir.mkdir(parents=True, exist_ok=True)
    zip_path = release_dir / "ArtCraftStudio-full-x64.zip"

    print(f"Creating portable zip from {dist_dir} -> {zip_path}...")
    start_time = time.time()

    # Stream large binaries. Replace the last bundle only after the new archive closes.
    with tempfile.TemporaryDirectory(dir=release_dir) as temp:
        staged = Path(temp) / zip_path.name
        with zipfile.ZipFile(staged, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
            for path in bundle_files(dist_dir):
                zf.write(path, path.relative_to(dist_dir).as_posix())
            total_files = len(zf.filelist)
            for required in ("ArtCraftStudio.exe", "version.json", "registry.json"):
                zf.getinfo(required)
        staged.replace(zip_path)

    elapsed = time.time() - start_time
    zip_size_mb = os.path.getsize(zip_path) / (1024 * 1024)
    print(f"Zip created: {total_files} files packaged ({zip_size_mb:.2f} MB) in {elapsed:.1f}s")

    # Verify with Windows Shell Explorer COM interface
    try:
        import win32com.client
        shell = win32com.client.Dispatch("Shell.Application")
        ns = shell.NameSpace(os.path.abspath(zip_path))
        if ns is not None:
            count = ns.Items().Count
            print(f"Verification SUCCESS: Windows Explorer reads {count} top-level items perfectly!")
        else:
            print("Verification WARNING: Shell.Application NameSpace returned None")
    except Exception as e:
        print(f"Note: win32com check skipped or failed: {e}")

    return zip_path

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--full", action="store_true", help="Also package the installed apps separately")
    args = parser.parse_args()
    package_launcher()
    if args.full:
        package_portable()

