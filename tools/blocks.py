"""Pictures packed the way a graphics card reads them: BC7 (mode 6, opaque colour) and BC5 (two channels). a: rows x columns x channels, bytes."""
import numpy as np


def blocks(a):
    h, w, c = a.shape
    return a.reshape(h // 4, 4, w // 4, 4, c).transpose(0, 2, 1, 3, 4).reshape(-1, 16, c)


W16 = np.array([0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64], np.int32)


def bc7(a):
    """mode 6: two end colours of 7 bits and a shared lowest one, sixteen steps between them; opaque, so that lowest bit is always set"""
    out = []
    B = blocks(a).astype(np.float32)
    for s in range(0, len(B), 1 << 16):
        b = B[s:s + (1 << 16)]
        m = b.mean(1, keepdims=True)
        d = b - m
        cov = np.einsum("nic,nid->ncd", d, d)
        v = cov.sum(2) + 1e-3
        for _ in range(6):
            v = np.einsum("ncd,nd->nc", cov, v)
            v /= np.linalg.norm(v, axis=1, keepdims=True) + 1e-9
        t = np.einsum("nic,nc->ni", d, v)
        e0, e1 = m[:, 0] + v * t.min(1, keepdims=True), m[:, 0] + v * t.max(1, keepdims=True)
        best = None
        for step in range(3):
            q0, q1 = [((e - 1) / 2 + 0.5).clip(0, 127).astype(np.int32) for e in (e0, e1)]
            c0, c1 = (q0 * 2 + 1)[:, None], (q1 * 2 + 1)[:, None]
            pal = ((64 - W16)[None, :, None] * c0 + W16[None, :, None] * c1 + 32) >> 6
            err = ((b[:, :, None] - pal[:, None].astype(np.float32)) ** 2).sum(3)
            ix = err.argmin(2)
            tot = np.take_along_axis(err, ix[..., None], 2)[..., 0].sum(1)
            if best is None:
                best = [q0, q1, ix, tot]
            else:
                k = tot < best[3]
                for i, x in enumerate((q0, q1, ix, tot)):
                    best[i][k] = x[k]
            # the two ends that fit these steps best
            w = W16[ix] / 64.0
            aa, ab, bb = ((1 - w) ** 2).sum(1), (w * (1 - w)).sum(1), (w ** 2).sum(1)
            x0, x1 = np.einsum("ni,nic->nc", 1 - w, b), np.einsum("ni,nic->nc", w, b)
            det = aa * bb - ab * ab
            ok = det > 1e-4
            k = np.where(ok, det, 1)[:, None]
            e0 = np.where(ok[:, None], (bb[:, None] * x0 - ab[:, None] * x1) / k, e0)
            e1 = np.where(ok[:, None], (aa[:, None] * x1 - ab[:, None] * x0) / k, e1)
        q0, q1, ix, _ = best
        flip = ix[:, 0] > 7  # the first step has one bit less
        q0[flip], q1[flip] = q1[flip].copy(), q0[flip].copy()
        ix[flip] = 15 - ix[flip]
        lo, hi = np.full(len(b), 1 << 6, np.uint64), np.zeros(len(b), np.uint64)
        at = 7

        def put(x, n):
            nonlocal at, lo, hi
            x = x.astype(np.uint64)
            if at < 64:
                lo |= x << np.uint64(at)
                if at + n > 64:
                    hi |= x >> np.uint64(64 - at)
            else:
                hi |= x << np.uint64(at - 64)
            at += n
        for c in range(3):
            put(q0[:, c], 7)
            put(q1[:, c], 7)
        full = np.full(len(b), 127)
        put(full, 7); put(full, 7)
        one = np.ones(len(b), np.int64)
        put(one, 1); put(one, 1)
        put(ix[:, 0], 3)
        for i in range(1, 16):
            put(ix[:, i], 4)
        assert at == 128
        out.append(np.stack([lo, hi], 1).astype("<u8").tobytes())
    return b"".join(out)


def bc4(x):
    """eight steps between the highest and the lowest value"""
    x = x.astype(np.int32)
    hi, lo = x.max(1), x.min(1)
    same = hi == lo
    hi = np.where(same & (hi < 255), hi + 1, hi)
    lo = np.where(same & (x.min(1) == 255), 254, lo)
    t = ((x - lo[:, None]) * 14 + (hi - lo)[:, None]) // (2 * (hi - lo)[:, None])  # 0 lowest .. 7 highest
    code = np.where(t == 7, 0, np.where(t == 0, 1, 8 - t)).astype(np.uint64)
    v = hi.astype(np.uint64) | (lo.astype(np.uint64) << np.uint64(8))
    for i in range(16):
        v |= code[:, i] << np.uint64(16 + 3 * i)
    return v


def bc5(a):
    b = blocks(a)
    return np.stack([bc4(b[:, :, 0]), bc4(b[:, :, 1])], 1).astype("<u8").tobytes()
