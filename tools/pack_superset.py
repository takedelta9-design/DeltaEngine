"""Stitch existing treeworld v1 FBXs + retargeted external mocap datasets into MOTN binary packs.

Usage:
  python tools/pack_superset.py --out assets/humans/motion_commercial.bin --commercial-only
  python tools/pack_superset.py --out assets/humans/motion_superset.bin

Sources:
  [Commercial-safe]
    - Existing v1 FBXs (d:/Dev/Test/animations/v1/**/*.fbx)
    - 100STYLE skeleton GLBs (CC BY 4.0 — credit: Ian Mason)
    - CMU MoCap BVHs (Public Domain / Unrestricted)
  [Non-commercial / prototyping only — skipped by --commercial-only]
    - Bandai Namco Research Motion Dataset 1 & 2, feminine clips (CC BY-NC 4.0)
    - Ubisoft LAFAN1 BVHs (CC BY-NC-ND 4.0)
"""
import argparse, glob, json, os, struct, sys, time
from multiprocessing import Pool
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import retarget_ext as R

BASE_MOTION = os.path.join(HERE, "..", "assets", "humans", "motion.bin")
EXT_ROOT = os.path.join(HERE, "..", "..", "animations_ext")
FPS = 30


def load_existing_motn(path=BASE_MOTION):
    """Load already-packed base v1 clips from assets/humans/motion.bin (exact, lossless)."""
    with open(path, "rb") as f:
        assert f.read(4) == b"MOTN"
        nc, nf, nb, nt = struct.unpack("<4I", f.read(16))
        assert nb == 25
        names_raw = f.read(nt).decode().strip().splitlines()
        up = np.frombuffer(f.read(nb * 4), "<i4").copy()
        off = np.frombuffer(f.read(nb * 12), "<f4").reshape(nb, 3).copy()
        root = np.frombuffer(f.read(nf * 12), "<f4").reshape(nf, 3).copy()
        hip = np.frombuffer(f.read(nf * 12), "<f4").reshape(nf, 3).copy()
        q = np.frombuffer(f.read(nf * nb * 8), "<i2").reshape(nf, nb, 4).copy()
        foot = np.frombuffer(f.read(nf), "u1").copy()
    clips = []
    at = 0
    for line in names_raw:
        nm, k = line.split("|"); k = int(k)
        clips.append((nm, root[at:at + k], hip[at:at + k], q[at:at + k], foot[at:at + k], "v1_base"))
        at += k
    return up, off, clips


def trim_clip(clip, max_fr):
    if max_fr <= 0 or len(clip[1]) <= max_fr:
        return clip
    name, root, hip, q, foot = clip
    # Take the middle segment (skips T-pose/warmup at very start of long mocap takes)
    start = (len(root) - max_fr) // 4
    end = start + max_fr
    return name, root[start:end], hip[start:end], q[start:end], foot[start:end]


def quantize_q(q_f32):
    """(N, 25, 4) float32 unit quats -> int16 xyzw * 32767 (sign continuous already)."""
    q = np.clip(q_f32, -1.0, 1.0)
    return np.round(q * 32767.0).astype("<i2")


def _worker(job):
    kind, path, name, max_fr, anchor, tag = job
    try:
        if kind == "100style":
            c = R.retarget_100style(path, name)
        elif kind == "cmu":
            c = R.retarget_cmu(path, name, anchor_mode=anchor)
        elif kind == "bandai":
            c = R.retarget_bandai(path, name)
        elif kind == "lafan1":
            c = R.retarget_lafan1(path, name, anchor_mode=anchor)
        else:
            return None
        if c is None or len(c[1]) < 20:
            return None
        c = trim_clip(c, max_fr)
        nm, root, hip, q, foot = c
        # Guard against pathological mocap spikes (broken AMC/BVH frames)
        if np.abs(hip[:, 1]).max() > 6.0:
            return None
        spd = np.linalg.norm(np.diff(root[:, :2], axis=0), axis=1) * FPS
        if spd.max() > 25.0:
            return None
        return (nm, root.astype("<f4"), hip.astype("<f4"), quantize_q(q), foot.astype("u1"), tag)
    except Exception as e:
        print(f"  WARN failed {name}: {e}", flush=True)
        return None


def build_jobs(commercial_only=False, max_100=900, max_lafan=3000):
    jobs = []

    # 1) 100STYLE (CC BY 4.0)
    m100_path = os.path.join(EXT_ROOT, "100style", "manifest.json")
    if os.path.exists(m100_path):
        for r in json.load(open(m100_path)):
            p = os.path.join(EXT_ROOT, "100style", r["file"])
            if not os.path.exists(p):
                continue
            st, mv = r["style"], r["movement"]
            # Tag semantic prefix so motion.rs can classify cleanly
            if st in ("Crouched", "OnToesCrouched", "BentKnees", "BentForward", "OnToesBentForward"):
                pfx = "100style_crouch"
            elif st in ("TwoFootJump", "LeftHop", "RightHop", "Skip"):
                pfx = "100style_jump"
            else:
                pfx = "100style_style"
            # Keep jumps/hops slightly longer; trim long repetitive loops
            cap = max_100 if max_100 > 0 else 0
            if mv == "ID":
                cap = min(cap, 360) if cap > 0 else 360
            jobs.append(("100style", p, f"{pfx}_{st}_{mv}", cap, "p2", "100style"))

    # 2) CMU MoCap (Public Domain)
    mcmu_path = os.path.join(EXT_ROOT, "cmu", "manifest.json")
    if os.path.exists(mcmu_path):
        for r in json.load(open(mcmu_path)):
            p = os.path.join(EXT_ROOT, "cmu", r["file"])
            if not os.path.exists(p):
                continue
            cat = r["category"]
            anchor = "start" if ("climb" in cat or "stairs" in cat) else "p2"
            jobs.append(("cmu", p, f"cmu_{cat}_{r['id']}", 0, anchor, f"cmu_{cat}"))

    if not commercial_only:
        # 3) Bandai Namco feminine clips (CC BY-NC 4.0)
        b_root = os.path.join(EXT_ROOT, "bandai_raw", "dataset")
        if os.path.isdir(b_root):
            for p in sorted(glob.glob(os.path.join(b_root, "**", "*feminine*.bvh"), recursive=True)):
                bn = os.path.basename(p)[:-4]
                if "dataset-1_" in bn:
                    nm = "bandai1_" + bn.replace("dataset-1_", "")
                else:
                    nm = "bandai2_" + bn.replace("dataset-2_", "")
                # Skip pure hand-wave duplicates beyond first 12? Actually keep all locomotion + waves!
                jobs.append(("bandai", p, nm, 0, "p2", "bandai_feminine"))

        # 4) Ubisoft LAFAN1 (CC BY-NC-ND 4.0)
        l_root = os.path.join(EXT_ROOT, "lafan1")
        if os.path.isdir(l_root):
            for p in sorted(glob.glob(os.path.join(l_root, "*.bvh"))):
                bn = os.path.basename(p)[:-4]
                bl = bn.lower()
                # Skip gun aiming & combat to keep database focused on locomotion & acrobatics
                if bl.startswith(("aiming", "fight", "push1")):
                    continue
                if bl.startswith("ground"):
                    cat, cap, anc = "crawl", 0, "p2"
                elif bl.startswith("jumps"):
                    cat, cap, anc = "jump", 0, "p2"
                elif bl.startswith(("fallandgetup", "pushandfall")):
                    cat, cap, anc = "getup", 0, "p2"
                elif bl.startswith("pushandstumble"):
                    cat, cap, anc = "stumble", 0, "p2"
                elif bl.startswith("obstacles"):
                    cat, cap, anc = "obstacle", max_lafan, "p2"
                elif bl.startswith("dance"):
                    cat, cap, anc = "style", 1800, "p2"
                elif bl.startswith(("run", "sprint")):
                    cat, cap, anc = "loco", max_lafan, "p2"
                else:
                    cat, cap, anc = "loco", max_lafan, "p2"
                jobs.append(("lafan1", p, f"lafan1_{cat}_{bn}", cap, anc, f"lafan1_{cat}"))

    return jobs


def write_motn(out_path, up, off, clips):
    names_str = "\n".join(f"{c[0]}|{len(c[1])}" for c in clips).encode("utf-8")
    names_str += b" " * (-len(names_str) % 4)
    nf = sum(len(c[1]) for c in clips)
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    with open(out_path, "wb") as f:
        f.write(b"MOTN" + struct.pack("<4I", len(clips), nf, 25, len(names_str)) + names_str)
        f.write(up.astype("<i4").tobytes())
        f.write(off.astype("<f4").tobytes())
        f.write(np.concatenate([c[1] for c in clips]).astype("<f4").tobytes())
        f.write(np.concatenate([c[2] for c in clips]).astype("<f4").tobytes())
        f.write(np.concatenate([c[3] for c in clips]).astype("<i2").tobytes())
        f.write(np.concatenate([c[4] for c in clips]).astype("u1").tobytes())
    return nf, os.path.getsize(out_path)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--commercial-only", action="store_true")
    ap.add_argument("--max-100style-fr", type=int, default=900, help="0 = full length")
    ap.add_argument("--max-lafan-fr", type=int, default=3000, help="0 = full length")
    ap.add_argument("--workers", type=int, default=min(8, max(2, (os.cpu_count() or 4) // 2)))
    ap.add_argument("--manifest", default="")
    args = ap.parse_args()

    t0 = time.time()
    up, off, base_clips = load_existing_motn()
    print(f"Loaded base v1: {len(base_clips)} clips, {sum(len(c[1]) for c in base_clips):,} frames")

    jobs = build_jobs(args.commercial_only, args.max_100style_fr, args.max_lafan_fr)
    print(f"Retargeting {len(jobs)} external clips (commercial_only={args.commercial_only}, workers={args.workers})...")
    ext_clips = []
    skipped = 0
    with Pool(args.workers) as pool:
        for i, res in enumerate(pool.imap_unordered(_worker, jobs, chunksize=4), 1):
            if res is None:
                skipped += 1
            else:
                ext_clips.append(res)
            if i % 100 == 0 or i == len(jobs):
                print(f"  progress {i}/{len(jobs)}  ok={len(ext_clips)} skipped={skipped}  ({time.time()-t0:.1f}s)", flush=True)

    ext_clips.sort(key=lambda c: c[0])
    all_clips = base_clips + ext_clips
    # Sanity check unique names
    seen = set()
    dedup = []
    for c in all_clips:
        nm = c[0]
        if nm in seen:
            k = 2
            while f"{nm}_{k}" in seen:
                k += 1
            nm = f"{nm}_{k}"
            c = (nm,) + c[1:]
        seen.add(nm)
        dedup.append(c)

    nf, sz = write_motn(args.out, up, off, dedup)
    by_tag = {}
    for c in dedup:
        t = c[5]
        by_tag[t] = [by_tag.get(t, [0, 0])[0] + 1, by_tag.get(t, [0, 0])[1] + len(c[1])]
    print(f"\nWrote {args.out}: {len(dedup)} clips, {nf:,} frames ({nf/FPS/60:.1f} min), {sz/1e6:.1f} MB in {time.time()-t0:.1f}s")
    print("Breakdown by category:")
    for t, (nc, frames) in sorted(by_tag.items()):
        print(f"  {t:24s} {nc:4d} clips  {frames:7,} fr  ({frames/FPS/60:5.1f} min)")

    if args.manifest:
        with open(args.manifest, "w", encoding="utf-8") as f:
            json.dump({
                "out": args.out,
                "commercial_only": args.commercial_only,
                "clips": len(dedup),
                "frames": nf,
                "bytes": sz,
                "breakdown": {t: {"clips": v[0], "frames": v[1]} for t, v in sorted(by_tag.items())},
            }, f, indent=2)


if __name__ == "__main__":
    main()
