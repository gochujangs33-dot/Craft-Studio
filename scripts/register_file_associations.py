r"""
Register Windows per-user (HKCU\Software\Classes) file associations for ArtCraft Studio apps.
- Registers ProgIDs (ArtCraft.<app_id>) pointing to dist/apps/<app_id>/<app_id>.exe "%1"
- Sets default association ONLY for unclaimed extensions (no existing UserChoice or HKCR default),
  while adding OpenWithProgids for safe sharing on existing system-owned formats (.pdf, .stl, .hwp, .png, .jpg, etc.).
- Never touches .exe / .bin / .txt defaults.
- Run with --unregister to remove all ArtCraft.* ProgIDs and associations cleanly.
"""

import argparse
import ctypes
import json
import sys
import winreg
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST_APPS = ROOT / "dist" / "apps"
REGISTRY_PATH = ROOT / "registry.json"

# Extensions where we never register even OpenWith or never hijack default
SKIP_COMPLETELY = {"exe", "bin"}
# Extensions that should only go into OpenWithProgids (never override existing default)
OPEN_WITH_ONLY = {
    "png", "jpg", "jpeg", "webp", "tif", "tiff", "bmp", "gif",
    "mp4", "mov", "mkv", "avi", "webm", "m4v",
    "wav", "mp3", "flac", "ogg", "aif", "aiff",
    "txt", "md", "pdf", "hwp", "hwpx", "stl", "step", "stp", "obj", "xmp",
}

# Friendly display names for ProgIDs
APP_LABELS = {
    "photocraft": "PhotoCraft",
    "vectorcraft": "VectorCraft",
    "filmcraft": "FilmCraft",
    "lightcraft": "LightCraft",
    "pdfcraft": "PDFCraft",
    "effectcraft": "EffectCraft",
    "designcraft": "DesignCraft",
    "figcraft": "FigCraft",
    "texturecraft": "TextureCraft",
    "materialcraft": "MaterialCraft",
    "wordcraft": "WordCraft",
    "soundcraft": "SoundCraft",
    "deckcraft": "DeckCraft",
    "cadcraft": "CADCraft",
    "gridcraft": "GridCraft",
    "craft-anything": "Craft Anything",
    "solidcraft": "SolidCraft",
    "hop": "HopCraft",
    "cutcraft": "CutCraft",
}


def has_existing_default(dot_ext: str) -> bool:
    try:
        with winreg.OpenKey(
            winreg.HKEY_CURRENT_USER,
            rf"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{dot_ext}\UserChoice",
        ) as k:
            val, _ = winreg.QueryValueEx(k, "ProgId")
            if val:
                return True
    except FileNotFoundError:
        pass
    try:
        with winreg.OpenKey(winreg.HKEY_CLASSES_ROOT, dot_ext) as k:
            val, _ = winreg.QueryValueEx(k, "")
            if val and not str(val).startswith("ArtCraft."):
                return True
    except FileNotFoundError:
        pass
    except OSError:
        pass
    return False


def notify_shell():
    SHCNE_ASSOCCHANGED = 0x08000000
    SHCNF_IDLIST = 0x0000
    ctypes.windll.shell32.SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None)


def register_all():
    reg = json.loads(REGISTRY_PATH.read_text(encoding="utf-8"))
    set_default = []
    open_with_only = []

    for app in reg["apps"]:
        aid = app["id"]
        exe = DIST_APPS / aid / f"{aid}.exe"
        if not exe.exists():
            continue

        label = APP_LABELS.get(aid, aid)
        prog_id = f"ArtCraft.{aid}"

        # Create HKCU\Software\Classes\ArtCraft.<aid>
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\{prog_id}") as k:
            winreg.SetValueEx(k, "", 0, winreg.REG_SZ, f"{label} Document")
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\{prog_id}\DefaultIcon") as k:
            winreg.SetValueEx(k, "", 0, winreg.REG_SZ, f'"{exe}",0')
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\{prog_id}\shell\open\command") as k:
            winreg.SetValueEx(k, "", 0, winreg.REG_SZ, f'"{exe}" "%1"')

        exts = list(app.get("extensions", []))
        if aid == "solidcraft" and "sc" not in exts:
            exts.append("sc")

        for ext in exts:
            ext_l = ext.lower().lstrip(".")
            if ext_l in SKIP_COMPLETELY:
                continue
            dot_ext = f".{ext_l}"

            # Always add to OpenWithProgids
            with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\{dot_ext}\OpenWithProgids") as k:
                winreg.SetValueEx(k, prog_id, 0, winreg.REG_NONE, b"")

            if ext_l in OPEN_WITH_ONLY or has_existing_default(dot_ext):
                open_with_only.append((dot_ext, label))
            else:
                with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\{dot_ext}") as k:
                    winreg.SetValueEx(k, "", 0, winreg.REG_SZ, prog_id)
                set_default.append((dot_ext, label))

    notify_shell()
    print(f"Registered default double-click for {len(set_default)} extensions:")
    for ext, lbl in set_default:
        print(f"  {ext:14s} -> {lbl}")
    print(f"\nAdded OpenWith entry (kept existing Windows default) for {len(open_with_only)} extensions:")
    for ext, lbl in open_with_only:
        print(f"  {ext:14s} -> {lbl}")


def delete_tree_hkcu(subkey: str):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, subkey, 0, winreg.KEY_ALL_ACCESS) as k:
            while True:
                try:
                    child = winreg.EnumKey(k, 0)
                    delete_tree_hkcu(f"{subkey}\\{child}")
                except OSError:
                    break
        winreg.DeleteKey(winreg.HKEY_CURRENT_USER, subkey)
    except FileNotFoundError:
        pass


def unregister_all():
    reg = json.loads(REGISTRY_PATH.read_text(encoding="utf-8"))
    for app in reg["apps"]:
        aid = app["id"]
        prog_id = f"ArtCraft.{aid}"
        delete_tree_hkcu(rf"Software\Classes\{prog_id}")
        exts = list(app.get("extensions", []))
        if aid == "solidcraft" and "sc" not in exts:
            exts.append("sc")
        for ext in exts:
            dot_ext = f".{ext.lower().lstrip('.')}"
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\{dot_ext}", 0, winreg.KEY_ALL_ACCESS) as k:
                    val, _ = winreg.QueryValueEx(k, "")
                    if val == prog_id:
                        winreg.DeleteValue(k, "")
            except OSError:
                pass
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\{dot_ext}\OpenWithProgids", 0, winreg.KEY_ALL_ACCESS) as k:
                    winreg.DeleteValue(k, prog_id)
            except OSError:
                pass
    notify_shell()
    print("Unregistered all ArtCraft file associations.")


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--unregister", action="store_true")
    args = p.parse_args()
    if args.unregister:
        unregister_all()
    else:
        register_all()
