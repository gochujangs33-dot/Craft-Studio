"""ArtCraft local worker. The parent supplies the embedded, revision-pinned catalog."""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path

BLOCK = 4 * 1024 * 1024
RUNTIME = [
    "diffusers==0.37.1",
    "transformers==4.57.6",
    "accelerate==1.12.0",
    "sentencepiece>=0.2,<0.3",
    "protobuf>=5,<7",
    "imageio[ffmpeg]>=2.37,<3",
    "ftfy>=6,<7",
    "opencv-python-headless>=4.10,<5",
]


def verify(path, record):
    if not path.is_file() or path.stat().st_size != record["size"]:
        return False
    digest = record["digest"]
    # HF provides SHA-256 for LFS and Git blob IDs for the small configuration files.
    h = (
        hashlib.sha256()
        if len(digest) == 64
        else hashlib.sha1(("blob %d\0" % record["size"]).encode())
    )
    with path.open("rb") as src:
        for block in iter(lambda: src.read(BLOCK), b""):
            h.update(block)
    return h.hexdigest() == digest


def checked_path(root, relative):
    path = root / relative
    if not path.resolve().is_relative_to(root.resolve()) or path.is_symlink():
        raise ValueError("Unsafe model destination")
    return path


def fetch(url, path, record, progress):
    partial = checked_path(path.parent, path.name + ".partial")
    offset = partial.stat().st_size if partial.is_file() else 0
    if offset >= record["size"]:
        if verify(partial, record):
            partial.replace(path)
            return
        partial.unlink()
        offset = 0
    headers = {"Range": "bytes=%d-" % offset} if offset else {}
    with urllib.request.urlopen(
        urllib.request.Request(url, headers=headers), timeout=90
    ) as response:
        if response.status == 200:
            offset = 0
        elif response.status != 206 or not response.headers.get(
            "Content-Range", ""
        ).startswith("bytes %d-" % offset):
            raise ValueError("Unexpected range response")
        with partial.open("ab" if offset else "wb") as dst:
            while chunk := response.read(BLOCK):
                offset += len(chunk)
                if offset > record["size"]:
                    raise ValueError("Unexpected model file size")
                dst.write(chunk)
                progress(offset)
    if not verify(partial, record):
        if offset == record["size"]:
            partial.unlink()
        raise ValueError("Incomplete download or checksum mismatch: " + path.name)
    partial.replace(path)


def install(root, model, source="https://huggingface.co"):
    folder = checked_path(root, model["id"])
    folder.mkdir(exist_ok=True)
    stamp = checked_path(folder, ".verified")
    stamp.unlink(missing_ok=True)
    files = model["files"]
    total = sum(f["size"] for f in files)
    done = 0
    missing = []
    for f in files:
        path = checked_path(folder, f["path"])
        if verify(path, f):
            done += f["size"]
        else:
            partial = checked_path(folder, f["path"] + ".partial")
            count = partial.stat().st_size if partial.is_file() else 0
            missing.append(
                (path, f, f["size"] - count if count < f["size"] else f["size"])
            )
    need = sum(item[2] for item in missing)
    if need and shutil.disk_usage(root).free < need + 256_000_000:
        raise OSError(
            "Insufficient free space / 저장 공간 부족 (%.2f GB + 256 MB)" % (need / 1e9)
        )
    for path, f, _ in missing:
        path.parent.mkdir(parents=True, exist_ok=True)
        url = f"{source}/{model['repo']}/resolve/{model['revision']}/{f['path']}"

        def progress(n):
            print("PROGRESS", (done + n) / total, f["path"], flush=True)

        fetch(url, path, f, progress)
        done += f["size"]
    stamp.write_text(model["revision"], encoding="ascii")


def setup(root):
    import venv

    dest = checked_path(root, "runtime")
    py = dest / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    (dest / ".ready").unlink(missing_ok=True)
    if not py.exists():
        venv.EnvBuilder(with_pip=True).create(dest)

    def pip(*args):
        subprocess.run(
            [
                str(py),
                "-I",
                "-m",
                "pip",
                "install",
                "--no-input",
                "--disable-pip-version-check",
                "--only-binary=:all:",
                *args,
            ],
            check=True,
        )

    cuda = os.name == "nt" and shutil.which("nvidia-smi")
    index = ["--index-url", "https://download.pytorch.org/whl/cu128"] if cuda else []
    pip("torch==2.8.0", "torchvision==0.23.0", *index)
    pip(*RUNTIME)
    subprocess.run(
        [
            str(py),
            "-I",
            "-c",
            "from diffusers import WanPipeline, WanImageToVideoPipeline, WanVACEPipeline",
        ],
        check=True,
    )
    (dest / ".ready").write_text("1", encoding="ascii")


def render(root, model, job, *, test_size=None):
    os.environ.update(
        HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1"
    )
    import torch
    from diffusers import WanPipeline, WanImageToVideoPipeline, WanVACEPipeline
    from diffusers.utils import export_to_video
    from PIL import Image, ImageOps

    folder = root / model["id"]
    if (folder / ".verified").read_text() != model["revision"]:
        raise ValueError("Model requires verification")
    for f in model["files"]:
        if not verify(checked_path(folder, f["path"]), f):
            raise ValueError("Check model files: " + f["path"])
    device = (
        "cuda"
        if torch.cuda.is_available()
        else "mps"
        if torch.backends.mps.is_available()
        else "cpu"
    )
    dtype = (
        torch.float32
        if device == "cpu"
        else torch.bfloat16
        if device == "cuda" and torch.cuda.is_bf16_supported()
        else torch.float16
    )
    image = job.get("image")
    kwargs = {}
    frames, steps = (5, 2) if test_size else (49, 30)
    if test_size:
        device, dtype = "cpu", torch.float32
    if model["id"] == "wan1":
        cls = WanVACEPipeline
        width, height = test_size or (832, 480)
        fps = 16
        if job.get("video"):

            def read(path):
                import imageio.v3 as iio
                from itertools import islice

                return [
                    ImageOps.fit(Image.fromarray(a).convert("RGB"), (width, height))
                    for a in islice(iio.imiter(path, plugin="FFMPEG"), frames)
                ]

            clip = read(job["video"])
            frames = (len(clip) - 1) // 4 * 4 + 1
            if frames < 5:
                raise ValueError("Video requires 5+ frames")
            kwargs["video"] = clip[:frames]
            if job.get("mask"):
                masks = read(job["mask"])
                if len(masks) < frames:
                    raise ValueError("Mask video is too short")
                kwargs["mask"] = masks[:frames]
        if image:
            kwargs["reference_images"] = [Image.open(image).convert("RGB")]
    else:
        width, height = test_size or (1280, 704)
        fps = 24
        cls = WanImageToVideoPipeline if image else WanPipeline
        if image:
            kwargs["image"] = ImageOps.fit(
                Image.open(image).convert("RGB"), (width, height)
            )
    pipe = cls.from_pretrained(
        str(folder), torch_dtype=dtype, local_files_only=True, use_safetensors=True
    )
    pipe.vae.enable_tiling()
    if device == "cuda":
        pipe.enable_model_cpu_offload()
    else:
        pipe.to(device)

    def progress(pipe, step, t, state):
        print("PROGRESS", (step + 1) / steps, device, flush=True)
        return state

    result = pipe(
        prompt=job["prompt"],
        height=height,
        width=width,
        num_frames=frames,
        num_inference_steps=steps,
        callback_on_step_end=progress,
        **kwargs,
    )
    export_to_video(result.frames[0], job["output"], fps=fps)


def main():
    job = json.load(sys.stdin)
    root = Path(job["root"])
    if not root.is_absolute() or not root.parent.is_dir() or root.is_symlink():
        raise OSError("Check storage location")
    root.mkdir(exist_ok=True)
    cache = checked_path(root, "cache")
    cache.mkdir(exist_ok=True)
    os.environ.update(
        TMPDIR=str(cache),
        TMP=str(cache),
        TEMP=str(cache),
        PIP_CACHE_DIR=str(cache / "pip"),
        HF_HOME=str(cache / "hf"),
        TORCH_HOME=str(cache / "torch"),
    )
    if job["action"] == "setup":
        setup(root)
    elif job["action"] == "install":
        install(root, job["model"])
    elif job["action"] == "render":
        render(root, job["model"], job)


if __name__ == "__main__":
    main()
