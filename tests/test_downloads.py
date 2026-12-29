import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

from scripts import fetch_all_updates as fetch


class DownloadTests(unittest.TestCase):
    item = ("editor", "https://github.com/example/editor", "1.2.3", "editor.zip")

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.app = self.root / "dist/apps/editor"
        self.cache = self.root / ".cache/downloads"

    @staticmethod
    def create_zip(repo, version, name, path):
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("release/editor.exe", "original")
            archive.writestr("release/LICENSE", "notice")

    def test_native_editions_never_fetch_upstream_releases(self):
        ids = {row[0] for row in fetch.packages(Path(__file__).resolve().parents[1])}
        self.assertIn("photocraft", ids)
        self.assertTrue(ids.isdisjoint({"aicraft", "cinemacraft", "cardcraft"}))

    def test_default_does_not_mirror_or_keep_archives(self):
        with patch.object(fetch, "download", side_effect=self.create_zip) as download:
            fetch.install(self.item, self.root)
            fetch.install(self.item, self.root)
            download.assert_called_once()
        self.assertEqual((self.app / ".version").read_text(), "1.2.3")
        self.assertFalse((self.root / "apps").exists())
        self.assertEqual(list(self.cache.iterdir()), [])

    def test_developer_mirror_and_cache_are_opt_in(self):
        with patch.object(fetch, "download", side_effect=self.create_zip) as download:
            fetch.install(self.item, self.root, keep_cache=True)
            fetch.install(self.item, self.root, mirror=True)
            download.assert_called_once()
        self.assertTrue((self.cache / "editor.zip").exists())
        self.assertEqual((self.root / "apps/editor/editor.exe").read_text(), "original")

    def test_corrupt_download_preserves_existing_install(self):
        self.app.mkdir(parents=True)
        (self.app / "editor.exe").write_text("previous")
        (self.app / ".version").write_text("1.0")
        with patch.object(fetch, "download", side_effect=lambda *args: args[-1].write_bytes(b"bad")):
            with self.assertRaises(zipfile.BadZipFile):
                fetch.install(self.item, self.root, keep_cache=True)
        self.assertEqual(list(self.cache.iterdir()), [])
        self.assertEqual((self.app / "editor.exe").read_text(), "previous")
        self.assertEqual((self.app / ".version").read_text(), "1.0")
