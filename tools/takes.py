# Takes for picking up and putting down, at every height, with one hand or both, on the skeleton of motion.bin.
#   python tools/takes.py                    writes assets/moves/takes.bin, which src/motion.rs reads after motion.bin
#   python tools/takes.py --sheet x.png      draws them as stick figures; --tell: where the hand is, picture by picture
# "cmu": the CMU Graphics Lab Motion Capture Database (free for anything), a few of its files in ../animations/cmu_takes;
# "ual": Quaternius Universal Animation Library (CC0). Every take is there for the right hand, and with "_m" for the left one.
import os, struct, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import numpy as np
import bags as G
import moves as M
from moves import B, base, chain, mirror
from glb import turn

G.CLIPS = os.path.join(HERE, "..", "..", "animations", "cmu_takes")
# name in the engine, where from, the picture in which the hand has it, the hand it was recorded with (2: both)
TAKES = [
    ("take_tip", "cmu:64_26@50-116", 30, 1),     # something small from the ground, one leg goes up behind
    ("take_bend", "cmu:69_68@59-110", 26, 1),    # half a squat, one hand
    ("take_stoop", "cmu:137_27@153-207", 28, 1), # the same by somebody else, a foot in front
    ("take_case", "cmu:143_10@28-58", 16, 0),    # by a handle, heavy
    ("take_seat", "ual:Chest_Open", 17, 0),      # as high as a seat
    ("take_table", "ual:PickUp_Table", 9, 0),
    ("take_shelf", "ual:Interact@0-52", 24, 0),
    ("take_knees", "cmu:115_06@10-40", 15, 2),    # a crate, lifted with the legs
    ("take_waist", "cmu:115_05@24-56", 17, 2),   # and with the back, when it is light
    ("take_table2", "cmu:79_25@100-132", 12, 2),
]


def made():
    out = []
    for name, src, low, hand in TAKES:
        c = G.get(src)
        n = len(c[2])
        c = G.fixed(c, max(low - 4, 0), min(low + 5, n))
        c = (c[0] - c[0][:1],) + c[1:]
        # straight ahead is where the hips face, in the middle of the room
        if hand == 0:
            c = mirror(c)
        out += [(name, c), (name + "_m", mirror(c))]
    return out


def tell():
    for name, c in made():
        if name.endswith("_m"):
            continue
        g, p = chain(*c[:3])
        way = c[0][0, 2]
        f, s = np.array([np.sin(way), 0, np.cos(way)]), np.array([np.cos(way), 0, -np.sin(way)])
        print("%s: %d pictures" % (name, len(c[2])))
        for i in range(0, len(c[2]), max(1, len(c[2]) // 14)):
            h = lambda b: p[i, B[b]] - p[i, 0]
            r, l = h("RightHand"), h("LeftHand")
            print("  %3d hips %.2f  right hand up %.2f ahead %.2f left %.2f   left hand up %.2f ahead %.2f left %.2f  feet up %.2f %.2f ahead %.2f %.2f" % (
                i, p[i, 0, 1], p[i, B["RightHand"], 1], r @ f, r @ s, p[i, B["LeftHand"], 1], l @ f, l @ s, p[i, B["LeftFoot"], 1], p[i, B["RightFoot"], 1], h("LeftFoot") @ f, h("RightFoot") @ f))


def write():
    out = made()
    names = "\n".join("%s|%d" % (n, len(c[2])) for n, c in out).encode()
    names += b" " * (-len(names) % 4)
    path = os.path.join(HERE, "..", "assets", "moves", "takes.bin")
    with open(path, "wb") as f:
        f.write(b"MOTN" + struct.pack("<4I", len(out), sum(len(c[2]) for _, c in out), 25, len(names)) + names)
        f.write(base.up.astype("<i4").tobytes() + base.off.astype("<f4").tobytes())
        for i in (0, 1):
            f.write(np.concatenate([c[i] for _, c in out]).astype("<f4").tobytes())
        f.write(np.round(np.concatenate([c[2] for _, c in out]) * 32767).astype("<i2").tobytes())
        f.write(np.concatenate([c[3] for _, c in out]).astype("u1").tobytes())
    print("%d takes, %.2f MB" % (len(out), os.path.getsize(path) / 1e6))


if __name__ == "__main__":
    if "--tell" in sys.argv:
        tell()
    elif "--sheet" in sys.argv:
        all = dict(made())
        M.get = lambda n: all[n]
        M.sheet(sys.argv[sys.argv.index("--sheet") + 1], [n for n in all if not n.endswith("_m")], 16)
    else:
        write()
