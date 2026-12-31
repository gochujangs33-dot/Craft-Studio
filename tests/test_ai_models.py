"""No weights, GPU or network needed. Exercise the production downloader with local data."""

import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import io

AI = Path(__file__).resolve().parents[1] / "launcher" / "ai"
spec = importlib.util.spec_from_file_location("worker", AI / "runtime.py")
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)


class Reply(io.BytesIO):
    status = 200


class DownloadTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.content = b"verified asset"
        self.model = dict(
            id="test",
            revision="abc",
            repo="test/test",
            files=[
                dict(
                    path="vae/model.safetensors",
                    size=len(self.content),
                    digest=hashlib.sha256(self.content).hexdigest(),
                )
            ],
        )

    def test_allowlist_and_sizes(self):
        models = json.loads((AI / "models.json").read_text())
        self.assertEqual(
            [m["repo"] for m in models],
            ["Wan-AI/Wan2.2-TI2V-5B-Diffusers", "Wan-AI/Wan2.1-VACE-1.3B-diffusers"],
        )
        for model, total in zip(models, [34201418400, 19037105642]):
            self.assertEqual(sum(f["size"] for f in model["files"]), total)
            self.assertRegex(model["revision"], "^[a-f0-9]{40}$")
            for f in model["files"]:
                self.assertTrue(f["path"].endswith((".json", ".safetensors", ".model")))
                self.assertNotIn("..", f["path"])
                self.assertIn(len(f["digest"]), (40, 64))

    def test_resume_then_repair(self):
        dest = self.root / "test" / "vae"
        dest.mkdir(parents=True)
        part = dest / "model.safetensors.partial"
        part.write_bytes(self.content[:3])
        response = Reply(self.content[3:])
        response.status = 206
        response.headers = {"Content-Range": "bytes 3-13/14"}
        with patch.object(
            worker.urllib.request, "urlopen", return_value=response
        ) as get:
            worker.install(self.root, self.model)
            self.assertEqual(get.call_args.args[0].headers["Range"], "bytes=3-")
            worker.install(self.root, self.model)
            self.assertEqual(get.call_count, 1)
        self.assertFalse(part.exists())
        marker = dest.parent / ".verified"
        self.assertEqual(marker.read_text(), "abc")
        (dest / "model.safetensors").write_bytes(b"broken")
        with patch.object(
            worker.urllib.request,
            "urlopen",
            return_value=Reply(b"x" * len(self.content)),
        ):
            with self.assertRaises(ValueError):
                worker.install(self.root, self.model)
        self.assertFalse(marker.exists())

    def test_low_space_and_traversal(self):
        with (
            patch.object(worker.shutil, "disk_usage") as space,
            patch.object(worker.urllib.request, "urlopen") as get,
        ):
            space.return_value.free = 0
            with self.assertRaises(OSError):
                worker.install(self.root, self.model)
            get.assert_not_called()
        with self.assertRaises(ValueError):
            worker.checked_path(self.root, "../other")

    def test_invalid_inputs_fail_before_loading_a_model_or_writing_output(self):
        output = self.root / "clip.mp4"
        output.write_bytes(b"existing")
        with self.assertRaises(FileExistsError):
            worker.render(self.root, self.model, {"output": str(output)})
        with self.assertRaises(ValueError):
            worker.render(self.root, {"id": "wan1"}, {"mask": "mask.mp4"})
        with self.assertRaises(FileNotFoundError):
            worker.render(
                self.root, self.model, {"image": str(self.root / "missing.png")}
            )
        self.assertEqual(output.read_bytes(), b"existing")

    def test_complete_partial_is_promoted_even_on_full_disk(self):
        folder = self.root / "test" / "vae"
        folder.mkdir(parents=True)
        (folder / "model.safetensors.partial").write_bytes(self.content)
        with (
            patch.object(worker.shutil, "disk_usage") as disk,
            patch.object(worker.urllib.request, "urlopen") as get,
        ):
            disk.return_value.free = 0
            worker.install(self.root, self.model)
            get.assert_not_called()
        self.assertEqual((folder / "model.safetensors").read_bytes(), self.content)

    def test_share_verified_weight_before_space_check_and_repair_independently(self):
        relative = self.model["files"][0]["path"]
        source = self.root / "other" / relative
        source.parent.mkdir(parents=True)
        source.write_bytes(self.content)
        with (
            patch.object(worker.shutil, "disk_usage") as disk,
            patch.object(worker.urllib.request, "urlopen") as get,
        ):
            disk.return_value.free = 0
            worker.install(self.root, self.model, reuse={relative: "other"})
            get.assert_not_called()
        dest = self.root / "test" / relative
        self.assertTrue(source.samefile(dest))
        repaired = dict(
            self.model["files"][0],
            digest=hashlib.sha256(b"new asset").hexdigest(),
            size=9,
        )
        with patch.object(
            worker.urllib.request, "urlopen", return_value=Reply(b"new asset")
        ):
            worker.install(self.root, dict(self.model, files=[repaired]))
        self.assertEqual(source.read_bytes(), self.content)
        self.assertEqual(dest.read_bytes(), b"new asset")

    def test_invalid_peer_or_unsupported_link_falls_back_to_download(self):
        relative = self.model["files"][0]["path"]
        source = self.root / "other" / relative
        source.parent.mkdir(parents=True)
        for i, data in enumerate([b"x" * len(self.content), self.content]):
            source.write_bytes(data)
            name = "test%d" % i
            with (
                patch.object(
                    worker.os, "link", side_effect=OSError("unsupported")
                ) as link,
                patch.object(
                    worker.urllib.request, "urlopen", return_value=Reply(self.content)
                ) as get,
            ):
                worker.install(
                    self.root, dict(self.model, id=name), reuse={relative: "other"}
                )
                self.assertEqual(link.call_count, i)
                get.assert_called_once()
            self.assertEqual(source.read_bytes(), data)
            self.assertEqual((self.root / name / relative).read_bytes(), self.content)

    def test_ignored_range_checks_space_before_restarting(self):
        path = self.root / "model.safetensors"
        partial = path.with_suffix(".safetensors.partial")
        partial.write_bytes(self.content[:4])
        with (
            patch.object(worker.shutil, "disk_usage") as disk,
            patch.object(
                worker.urllib.request, "urlopen", return_value=Reply(self.content)
            ),
        ):
            disk.return_value.free = 0
            with self.assertRaises(OSError):
                worker.fetch(
                    "https://example.org/model",
                    path,
                    self.model["files"][0],
                    lambda n: None,
                )
        self.assertEqual(partial.read_bytes(), self.content[:4])
