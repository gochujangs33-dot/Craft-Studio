import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
import zipfile

from scripts.package import package_portable, package_launcher


class PortablePackageTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.dist = self.root / "dist"
        self.dist.mkdir()
        self.files = {
            "registry.json": json.dumps({"apps": [{"id": "photocraft"}]}),
            "version.json": "{}",
            "ArtCraftStudio.exe": "launcher",
            "LICENSES/photocraft-NOTICE": "notice",
            "apps/photocraft/photocraft.exe": "binary",
            "apps/photocraft/.version": "1.0",
            "apps/photocraft/models/model.onnx": "model",
        }
        for name, content in self.files.items():
            self.write(name, content)

    def write(self, name, content):
        path = self.dist / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")

    def test_launcher_package_ignores_live_apps_and_user_data(self):
        (self.root / "licenses").mkdir()
        (self.root / "licenses/app-LICENSE").write_text("notice")
        for name in ("LICENSE", "THIRD_PARTY_NOTICES.md"):
            (self.root / name).write_text("project")
        self.write("SavedFiles/private.psd", "private")
        self.write("custom_apps/editor/editor.exe", "mod")
        with zipfile.ZipFile(package_launcher(self.root)) as archive:
            self.assertEqual(set(archive.namelist()), {
                "ArtCraftStudio.exe", "LICENSE", "THIRD_PARTY_NOTICES.md", "LICENSES/app-LICENSE"
            })
            self.assertEqual(archive.read("ArtCraftStudio.exe"), b"launcher")
        self.assertTrue((self.dist / "apps/photocraft/photocraft.exe").exists())

    def test_only_distribution_files_are_included(self):
        private = [
            "SavedFiles/PhotoCraft/project.psd", "custom_apps/photocraft/photocraft.exe",
            "apps/photocraft/PhotoCraftData/config.toml", "apps/photocraft/photocraft.exe.old-123",
            "apps/photocraft.old-update/photocraft.exe", "apps/unregistered/run.exe",
            "apps/photocraft/SavedFiles/private.txt", "ArtCraftStudio.app/Contents/MacOS/studio",
            "scripts/__pycache__/package.pyc", ".mcp.json", "notes.txt",
        ]
        for name in private:
            self.write(name, "private")
        with zipfile.ZipFile(package_portable(self.root)) as archive:
            self.assertEqual(set(archive.namelist()), self.files.keys())
            self.assertIsNone(archive.testzip())
        for name in private:
            self.assertEqual((self.dist / name).read_text(), "private")

    def test_failed_packaging_preserves_previous_zip(self):
        previous = package_portable(self.root)
        before = previous.read_bytes()
        (self.dist / "ArtCraftStudio.exe").unlink()
        with self.assertRaises(KeyError):
            package_portable(self.root)
        self.assertEqual(previous.read_bytes(), before)

    def test_portable_apps_exclude_runtime_files_and_require_licenses(self):
        app = {"id": "subtitleedit", "bundle_files": ["SubtitleEdit.exe", "LICENSE"]}
        self.write("registry.json", json.dumps({"apps": [app]}))
        self.write("apps/subtitleedit/SubtitleEdit.exe", "app")
        self.write("apps/subtitleedit/Settings.json", "preferences")
        self.write("apps/subtitleedit/Dictionaries/custom.xml", "words")
        with self.assertRaises(FileNotFoundError):
            package_portable(self.root)
        self.write("apps/subtitleedit/LICENSE", "license")
        with zipfile.ZipFile(package_portable(self.root)) as archive:
            self.assertEqual({n for n in archive.namelist() if n.startswith("apps/")},
                             {"apps/subtitleedit/SubtitleEdit.exe", "apps/subtitleedit/LICENSE"})
