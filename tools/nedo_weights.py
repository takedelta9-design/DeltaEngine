# Packs the released NeDO network (Neural Deformable Optimizer, Zhou et al. 2026, Apache 2.0, https://github.com/zhojyu/nedo) into
# assets/cloth/nedo.bin: "NEDO", width, then every tensor as little-endian f32 in the order of ORDER (matrices row by row, out x in).
#   python -I tools/nedo_weights.py path/to/checkpoints/2026-12-08.pt
import struct, sys
import torch

ORDER = ["input_encoder.0", "input_encoder.2", "blocks.0.norm1", "blocks.0.projection", "blocks.0.norm2", "blocks.0.mlp.0", "blocks.0.mlp.2",
         "output_norm", "direction_head.0", "direction_head.2", "scale_head.0", "scale_head.2"]
ck = torch.load(sys.argv[1], map_location="cpu", weights_only=True)
print({k: (type(v).__name__ if not hasattr(v, "shape") else tuple(v.shape)) for k, v in ck.items()} if len(ck) < 12 else len(ck))
sd = ck
for k in ("model", "network", "state_dict", "model_state_dict"):
    if isinstance(sd, dict) and k in sd and isinstance(sd[k], dict):
        sd = sd[k]
sd = {k.removeprefix("module.").removeprefix("_orig_mod."): v for k, v in sd.items()}
for k, v in sd.items():
    print(k, tuple(v.shape))
out = bytearray(b"NEDO") + struct.pack("<I", sd["input_encoder.0.weight"].shape[0])
n = 0
for name in ORDER:
    for part in ("weight", "bias"):
        t = sd[name + "." + part].float().contiguous().flatten()
        n += t.numel()
        out += t.numpy().astype("<f4").tobytes()
open("assets/cloth/nedo.bin", "wb").write(out)
print(n, "weights ->", "assets/cloth/nedo.bin", len(out), "bytes")
