# Reads what `review_moves` (src/review.rs) wrote and says what is wrong with each movement, in numbers.
#   python tools/dev/review.py <folder> [part of a name]              one line for each film
#   python tools/dev/review.py <folder> <name> --sheet out.png        the same film as stick figures
import sys, glob, os
import numpy as np
NAMES = "root spine03 spine01 neck01 head clavicle.L upperarm01.L lowerarm01.L wrist.L finger3-1.L clavicle.R upperarm01.R lowerarm01.R wrist.R finger3-1.R upperleg01.L lowerleg01.L foot.L toe3-1.L upperleg01.R lowerleg01.R foot.R toe3-1.R spine05".split()
B = {n: i for i, n in enumerate(NAMES)}
FPS = 60.0
class Film:
    def __init__(s, p):
        s.name = os.path.basename(p)[:-4]
        L = [l.rstrip("\n").split("|") for l in open(p, encoding="utf8")]
        n = len(NAMES)
        s.t = np.array([float(l[0]) for l in L]); s.t -= s.t[0]
        s.doing, s.state, s.clip, s.body = ([l[k] for l in L] for k in (1, 2, 3, 4))
        s.ground = np.array([float(l[5]) for l in L])
        a = np.array([[[float(x) for x in c.split()] for c in l[6:6 + n]] for l in L])
        s.p, s.q = a[:, :, :3], a[:, :, 3:]
        s.place = [l[6 + n] for l in L]
        i = np.array([[float(x) for x in l[7 + n].split()] for l in L])
        s.ip, s.iq = i[:, :3], i[:, 3:]
        d = np.array([[float(x) for x in l[8 + n].split()] for l in L])
        s.angle, s.lever, s.held = d.T
        s.down = np.array([[int(x) for x in l[9 + n].split()] for l in L])
        s.grips = np.array([[float(x) for x in l[10 + n].split()] for l in L]).reshape(-1, 2, 3)
    def j(s, n): return s.p[:, B[n]]
    @property
    def hips(s): return (s.j("upperleg01.L") + s.j("upperleg01.R")) / 2
def speed(p): return np.r_[0, np.linalg.norm(np.diff(p, axis=0), axis=1) * FPS]
def accel(p):
    a = np.linalg.norm(np.diff(p, 2, axis=0), axis=1) * FPS * FPS
    return np.r_[0, a, 0]
def spin(q):
    d = np.abs(np.sum(q[1:] * q[:-1], axis=1)).clip(0, 1)
    return np.r_[0, np.degrees(2 * np.arccos(d)) * FPS]
def peak(v, t): k = int(np.argmax(v)); return v[k], t[k]
def tell(f):
    t, h = f.t, f.hips
    o = []
    v = speed(h); a = accel(h)
    o.append("hips %.1f m/s, jolt %3.0f m/s2 @%.2f" % (v.max(), *peak(a, t)))
    for k, s in (("L", "left"), ("R", "right")):
        w = f.j("wrist." + k) - h
        o.append("%s hand %.1f m/s @%.2f, jolt %4.0f @%.2f, turns %4.0f deg/s @%.2f" % (s, *peak(speed(w), t), *peak(accel(w), t), *peak(spin(f.q[:, B["wrist." + k]]), t)))
        e = f.j("lowerarm01." + k) - h
        o.append("elbow %.1f m/s @%.2f" % peak(speed(e), t))
    o.append("head jolt %3.0f @%.2f, turns %3.0f deg/s @%.2f" % (*peak(accel(f.j("head") - h), t), *peak(spin(f.q[:, B["head"]]), t)))
    sl = [0, 0]
    for k, s in enumerate("LR"):
        p = f.j("toe3-1." + s)
        m = (f.down[1:, k] & f.down[:-1, k]) == 1
        sl[k] = (np.linalg.norm(np.diff(p[:, [0, 2]], axis=0), axis=1) * m).sum() * 100
    o.append("feet slide %.0f/%.0f cm" % tuple(sl))
    if any(p != "-" for p in f.place):
        rel = f.ip - h
        o.append("thing: most in a picture %.0f cm @%.2f, turns %4.0f deg/s @%.2f, places %s" % (peak(speed(rel), t)[0] / FPS * 100, peak(speed(rel), t)[1], *peak(spin(f.iq), t), "".join(p + ("@%.2f " % t[k]) for k, p in enumerate(f.place) if k == 0 or f.place[k - 1] != p)))
    if np.abs(f.angle).max() > 0:
        o.append("door %.0f deg, fastest %.0f deg/s @%.2f, held %.2f s" % (np.degrees(np.abs(f.angle).max()), *peak(np.r_[0, np.abs(np.degrees(np.diff(f.angle))) * FPS], t), f.held.sum() / FPS))
    return o
def sheet(f, out, n=16, t0=None, t1=None):
    import matplotlib; matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    a = 0 if t0 is None else np.searchsorted(f.t, t0); b = len(f.t) - 1 if t1 is None else min(np.searchsorted(f.t, t1), len(f.t) - 1)
    ks = np.linspace(a, b, n).astype(int)
    cols = 8; rows = (n + cols - 1) // cols
    fig, ax = plt.subplots(rows * 2, cols, figsize=(cols * 1.9, rows * 5.0))
    C = [["root", "spine05", "spine03", "spine01", "neck01", "head"]]
    limbs = [("L", "tab:blue"), ("R", "tab:red")]
    for i, k in enumerate(ks):
        r, c = divmod(i, cols)
        h = f.hips[k]
        z = f.p[k, B["upperleg01.L"]] - f.p[k, B["upperleg01.R"]]; z[1] = 0; z /= np.linalg.norm(z)  # to their left
        fw = np.cross(z, [0, 1, 0])
        for half, ax_x in ((0, fw), (1, -z)):
            x = ax[r * 2 + half, c]
            pr = lambda p: ((p - h) @ ax_x, p[1] - f.ground[k])
            line = lambda ns, col, w: x.plot(*zip(*[pr(f.p[k, B[m]]) for m in ns]), color=col, lw=w, solid_capstyle="round")
            line(C[0], "k", 2.5)
            for s, col in limbs:
                line(["spine01", "upperarm01." + s, "lowerarm01." + s, "wrist." + s, "finger3-1." + s], col, 1.8)
                line(["root", "upperleg01." + s, "lowerleg01." + s, "foot." + s, "toe3-1." + s], col, 1.8)
            hd = pr(f.p[k, B["head"]]); x.add_patch(plt.Circle((hd[0], hd[1] + 0.09), 0.10, fill=False, lw=1.5))
            if f.place[k] != "-": x.plot(*pr(f.ip[k]), "s", color="tab:green" if f.place[k] == "Hand" else "orange", ms=6)
            if abs(f.angle).max() > 0 or f.name.startswith("door"):
                for g in f.grips[k]:
                    if np.linalg.norm(g - h) < 2: x.plot(*pr(g), "x", color="purple", ms=5)
            x.axhline(0, color="0.6", lw=0.8); x.set_xlim(-0.95, 0.95); x.set_ylim(-0.1, 2.0); x.set_aspect("equal"); x.set_xticks([]); x.set_yticks([])
            if half == 0: x.set_title("%.2f s %s" % (f.t[k], f.doing[k]), fontsize=7)
    fig.suptitle("%s   (upper: from their right side, lower: from behind; green: the thing in the hand, orange: not)" % f.name, fontsize=9)
    fig.tight_layout(pad=0.4); fig.savefig(out, dpi=75); print("written", out)
if __name__ == "__main__":
    d = sys.argv[1]; part = sys.argv[2] if len(sys.argv) > 2 and not sys.argv[2].startswith("--") else ""
    if "--sheet" in sys.argv:
        i = sys.argv.index("--sheet"); r = [float(x) for x in sys.argv[i + 2:i + 4]]
        sheet(Film(f"{d}/{part}.txt"), sys.argv[i + 1], 16, *(r or [None, None]))
    else:
        for p in sorted(glob.glob(d + "/*.txt")):
            if part in os.path.basename(p):
                f = Film(p); print("\n%s  (%.1f s)" % (f.name, f.t[-1])); [print("   " + l) for l in tell(f)]
