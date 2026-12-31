"""Exercise all three real Diffusers pipelines on tiny random weights, offline."""

import torch, tempfile
from pathlib import Path
from PIL import Image
from transformers import UMT5EncoderModel, UMT5Config, PreTrainedTokenizerFast
from tokenizers import Tokenizer, models
from diffusers import (
    AutoencoderKLWan,
    WanTransformer3DModel,
    WanVACETransformer3DModel,
    WanPipeline,
    WanVACEPipeline,
    FlowMatchEulerDiscreteScheduler,
)
import importlib.util

spec = importlib.util.spec_from_file_location("runtime", Path("launcher/ai/runtime.py"))
w = importlib.util.module_from_spec(spec)
spec.loader.exec_module(w)
torch.set_num_threads(2)
tokenizer = PreTrainedTokenizerFast(
    tokenizer_object=Tokenizer(
        models.WordLevel({"[PAD]": 0, "[UNK]": 1, "example": 2}, unk_token="[UNK]")
    ),
    pad_token="[PAD]",
    unk_token="[UNK]",
)
encoder = UMT5EncoderModel(
    UMT5Config(vocab_size=4, d_model=16, d_ff=16, num_layers=1, num_heads=2, d_kv=8)
)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    img = root / "in.png"
    Image.new("RGB", (48, 48), (178, 205, 100)).save(img)
    for key in ("wan5", "wan1"):
        folder = root / key
        vace = key == "wan1"
        cls = WanVACETransformer3DModel if vace else WanTransformer3DModel
        config = dict(
            num_attention_heads=2,
            attention_head_dim=16,
            num_layers=2,
            text_dim=16,
            freq_dim=16,
            ffn_dim=16,
        )
        if vace:
            config["vace_layers"] = [0]
        transformer = cls(**config)
        vae = AutoencoderKLWan(base_dim=8, dim_mult=[1, 2, 4, 4], num_res_blocks=1)
        pipeline = (WanVACEPipeline if vace else WanPipeline)(
            tokenizer=tokenizer,
            text_encoder=encoder,
            transformer=transformer,
            vae=vae,
            scheduler=FlowMatchEulerDiscreteScheduler(),
            **({} if vace else dict(expand_timesteps=True)),
        )
        pipeline.save_pretrained(str(folder))
        (folder / ".verified").write_text("qa")
        for i in range(2):
            job = dict(prompt="example", output=str(root / (key + str(i) + ".mp4")))
            if i:
                job["image"] = str(img)
            if vace:
                job.update(video=str(root / "wan50.mp4"), mask=str(root / "wan51.mp4"))
            params = dict(id=key, files=[], revision="qa")
            w.render(root, params, job, test_size=(32, 32))
            video = Path(job["output"])
            assert video.stat().st_size > 1000 and b"ftyp" in video.read_bytes()[:16]
            print("OK", key, i, video.stat().st_size, flush=True)
