"""Parse animal tables from docs/LIVING_WORLD.md and generate src/beasts/kinds.rs.

Run from anywhere:
    python worldsim/gen_kinds.py
"""
from pathlib import Path
import re

LIVING_WORLD_MD = Path(__file__).resolve().parent.parent / "docs" / "LIVING_WORLD.md"
OUT_RS = Path(__file__).resolve().parent / "src" / "beasts" / "kinds.rs"

BIOMES = [
    ("COAST", "coast"),
    ("MOUNTAIN", "mountain"),
    ("TUNDRA", "tundra"),
    ("COLDWOOD", "coldwood"),
    ("WOOD", "wood"),
    ("OPEN", "open"),
    ("DRY", "dry"),
    ("DESERT", "desert"),
    ("HOTWOOD", "hotwood"),
    ("RIVER", "river"),
]
BIOME_BIT = {key: 1 << i for i, (_, key) in enumerate(BIOMES)}
BIOME_BIT["any"] = 1 << 15

WORD_TO_BIOME = {
    "cold woods": "coldwood",
    "bogs": "coldwood",
    "woods": "wood",
    "meadows": "open",
    "fields": "open",
    "tundra": "tundra",
    "mountains": "mountain",
    "moor": "mountain",
    "rivers": "river",
    "lakes": "river",
    "ponds": "river",
    "wet meadows": "river",
    "coast": "coast",
    "harbours": "coast",
    "dunes": "coast",
    "everywhere": "any",
    "desert": "desert",
    "dry grassland": "dry",
    "hot forest": "hotwood",
    "hot rivers": "river",
    "warm land": "any",
    "hedges": "open",
    "gardens": "open",
    "barns": "open",
    "roofs": "open",
    "farms": "open",
    "villages": "open",
    "pastures": "open",
    "hills": "open",
    "yards": "open",
    "stables": "open",
    "homes": "open",
    "towns": "open",
    "houses": "open",
    "hives": "open",
    "soil": "any",
    "damp land": "river",
    "sea": "coast",
}

# The folder with the model: library_animals/<file> for animals, library/birds/<file> for birds. "" where there is none (yet)
NO_MODEL = {"insects", "earthworms", "snails", "wild bees", "honeybees"}
OTHER_NAME = {"fox": "red_fox", "frogs": "frog"}


# One of the count stands for so many of them, where there are too many for 16 bits
EACH = {"insects": 1000, "earthworms": 1000, "wild bees": 1000, "honeybees": 1000}


def model(name: str) -> str:
    return "" if name in NO_MODEL else OTHER_NAME.get(name, name.replace(" ", "_"))


GRASS_FOODS = {"grass", "dry grass", "hay", "lichen", "water plants", "crops", "roots"}
LEAF_FOODS = {"young trees", "bark", "leaves", "fruit", "nuts", "acorns", "berries", "seeds", "nectar", "mushrooms"}


# What the tables of LIVING_WORLD.md do not say, and what the balance was tuned with. Everything else comes from there.
#   dens   how many a square kilometre of good land has room for (then as many are born as die, if nobody hunts them)
#   cold, hot  the mean temperature of a year it lives in
#   group  how many go together
#   plant  the share of its food that grows; the rest is meat of some kind
#   hardy  0..1: how little snow or drought matters to it
#   yloss, aloss  the share that dies in the first year, and in every year after it, without hunger, hunters or age
#   birth  the day of the year on which most young come, -1: all year round
#   leave  the age in days at which the young go away; km: about how far; fem: the share of the females who do
#   game   how much people are after it
#   skill  how often an attack on something big works; big: the heaviest it can take, in kg
#   step   patches it goes between two meals; reach: the land it shares with others is this many tiles of 4 km around it
TUNE_COLS = "dens cold hot group plant hardy yloss aloss birth leave km fem game skill big step reach".split()
TUNE = {
    "red deer":      (1.10, -4, 17, 14, 1.00, .55, .28, .04, 150,  700, 12, .15, 1.0, 0, 0, 2, 1),
    "roe deer":      (1.55, -2, 17,  2, 1.00, .50, .38, .07, 145,  380,  8, .60, 1.0, 0, 0, 1, 1),
    "moose":         (0.50, -10, 6,  1, 1.00, .62, .30, .05, 150,  450, 25, .50, 1.0, 0, 0, 2, 2),
    "reindeer":      (1.30, -15, 0, 40, 1.00, .76, .30, .05, 150,  600, 40, .15, 0.8, 0, 0, 3, 2),
    "wild boar":     (0.65,  1, 19,  8, 0.85, .52, .60, .10, 100,  400, 12, .20, 1.0, 0, 0, 2, 1),
    "ibex":          (1.20, -8, 16, 12, 1.00, .58, .30, .04, 150,  900, 10, .10, 0.7, 0, 0, 1, 1),
    "beaver":        (1.40, -8, 17,  5, 1.00, .66, .45, .07, 135,  650, 15, .90, 1.3, 0, 0, 1, 1),
    "badger":        (0.45,  0, 18,  5, 0.45, .66, .50, .10,  60,  500,  6, .50, .25, 0, 0, 1, 1),
    "otter":         (0.45, -6, 20,  1, 0.00, .50, .40, .09,  -1,  400, 25, .70, 0.8, 0, 0, 2, 2),
    "fox":           (0.22, -16, 22, 2, 0.20, .50, .60, .20,  95,  300, 20, .70, 0.6, 0, 0, 2, 2),
    "wolf":          (.017, -18, 18, 6, 0.00, .50, .50, .10, 125,  650, 60, .60, 1.1, .16, 500, 3, 3),
    "lynx":          (.016, -8, 16,  1, 0.00, .50, .35, .06, 150,  330, 50, .70, 0.9, .32,  90, 3, 3),
    "brown bear":    (.022, -9, 16,  1, 0.80, .50, .35, .04,  25,  700, 50, .40, 0.9, .12, 250, 3, 3),
    "seal":          (3.00, -20, 14, 16, 0.00, .50, .30, .05, 290, 900, 40, .30, 0.7, 0, 0, 2, 2),
    "camel":         (0.35,  8, 31, 10, 1.00, .75, .25, .03,  40, 1200, 40, .10, 0.3, 0, 0, 3, 2),
    "gazelle":       (3.20, 13, 31, 20, 1.00, .55, .35, .08,  -1,  400, 15, .15, 1.0, 0, 0, 2, 1),
    "zebra":         (2.60, 15, 31, 12, 1.00, .50, .30, .05,  -1,  800, 25, .30, 0.7, 0, 0, 3, 2),
    "elephant":      (0.10, 17, 31, 10, 1.00, .60, .20, .015, -1, 4500, 40, .05, 0.8, 0, 0, 3, 3),
    "lion":          (.035, 14, 31,  6, 0.00, .50, .26, .05,  -1, 1000, 60, .30, 1.1, .34, 700, 3, 3),
    "monkey":        (0.50, 18, 31, 15, 0.90, .60, .30, .05,  -1, 1400,  6, .20, .35, 0, 0, 1, 1),
    "crocodile":     (0.90, 19, 31,  1, 0.00, .50, .70, .04, 200, 1500, 15, .50, 0.6, .08, 350, 1, 1),
    "raven":         (0.11, -14, 18, 2, 0.35, .60, .50, .10, 110,  300, 25, .90, 0.3, 0, 0, 4, 2),
    "barn owl":      (0.35,  2, 20,  2, 0.00, .50, .60, .25, 140,  120, 20, .90, .03, 0, 0, 3, 2),
    "grey heron":    (0.60,  1, 22,  6, 0.00, .50, .60, .15, 130,  250, 30, .90, 0.2, 0, 0, 4, 2),
    "white stork":   (0.25,  4, 19,  2, 0.00, .50, .50, .10, 140,  800, 30, .90, .02, 0, 0, 4, 2),
    "golden eagle":  (.060, -12, 14, 2, 0.00, .50, .50, .06, 140,  800, 60, .90, 0.6, .10,  15, 6, 3),
    "scarlet macaw": (0.25, 19, 31,  2, 1.00, .70, .40, .05,  -1,  900, 10, .90, 0.2, 0, 0, 3, 1),
    "cattle":        (0, -99, 99, 12, 1, .9, .08, .02, 100, 0, 0, 0, 0, 0, 0, 1, 1),
    "sheep":         (0, -99, 99, 30, 1, .9, .10, .03,  80, 0, 0, 0, 0, 0, 0, 1, 1),
    "goat":          (0, -99, 99, 10, 1, .9, .10, .03,  80, 0, 0, 0, 0, 0, 0, 1, 1),
    "pig":           (0, -99, 99,  6, 1, .9, .15, .03,  -1, 0, 0, 0, 0, 0, 0, 1, 1),
    "horse":         (0, -99, 99,  4, 1, .9, .08, .02, 120, 0, 0, 0, 0, 0, 0, 1, 1),
    "dog":           (0, -99, 99,  1, 1, .9, .15, .04,  -1, 0, 0, 0, 0, 0, 0, 1, 1),
    "cat":           (0, -99, 99,  1, 1, .9, .20, .05,  -1, 0, 0, 0, 0, 0, 0, 1, 1),
}
# Of the eggs or young of these most are gone within days: so many are left of a litter when it counts
LEFT = {"crocodile": 4.0}
# Farm animals for every person, in the years 1, 100, 200 and 300
HEADS = {"cattle": (.45, .35, .28, .20), "sheep": (.90, .70, .45, .25), "goat": (.50, .30, .15, .08), "pig": (.40, .35, .30, .20),
         "horse": (.12, .15, .12, .04), "dog": (.12, .10, .09, .09), "cat": (.08, .10, .10, .11)}
# Counted kinds: how many a patch of 256 m has room for where it is best (in `each`), the temperatures, how fast they multiply in a year,
# and how many live with every person and at every farm
SMALL = {
    "hare": (4, -15, 18, 1.2, 0, 0), "rabbit": (40, 4, 21, 2.5, 0, 0), "squirrel": (20, -9, 19, 1.4, 0, 0), "mouse": (900, -10, 25, 6, 0, 0),
    "rat": (2, 3, 30, 5, .8, 25), "hedgehog": (3, 3, 19, .9, 0, 0), "snake": (6, 9, 32, .6, 0, 0), "frogs": (300, 1, 32, 3, 0, 0),
    "fish": (500, -30, 40, 2.5, 0, 0), "shellfish": (3000, -30, 40, 2, 0, 0), "insects": (4000, -9, 40, 12, 0, 0), "earthworms": (3000, 0, 32, 2, 0, 0),
    "snails": (2000, 1, 32, 3, 0, 0), "wild bees": (50, 1, 32, 4, 0, 0), "robin": (16, 0, 18, 1.8, 0, 0), "barn swallow": (.4, 1, 24, 1.8, .05, 5),
    "mallard": (10, -5, 21, 1.4, 0, 0), "herring gull": (25, -12, 19, .8, 0, 0), "chicken": (0, -99, 99, 5, 1.0, 50), "goose": (0, -99, 99, 3, .15, 10),
    "honeybees": (0, 0, 40, 3, .3, 20),
}


# Mountain hares are hares as well
ALSO_IN = {"hare": BIOME_BIT["mountain"] | BIOME_BIT["tundra"]}


def split_csv(s: str):
    return [x.strip() for x in s.split(",") if x.strip()]


def parse_tables(text: str):
    tables = {}
    title = ""
    rows = None
    head = None
    for line in text.splitlines() + [""]:
        if line.startswith("#"):
            title = line.lstrip("# ").split(" (")[0].strip()
        if line.startswith("|"):
            cells = [x.strip() for x in line.strip().strip("|").split("|")]
            if rows is None:
                rows, head = [], cells
            elif not set(line.strip()) <= set("|- "):
                rows.append(dict(zip(head, cells)))
        elif rows is not None:
            tables[title] = rows
            rows = None
            head = None
    return tables


def biome_mask(lives_in: str) -> int:
    bits = 0
    for w in split_csv(lives_in):
        key = WORD_TO_BIOME.get(w)
        if key is None:
            raise ValueError(f"Unknown habitat word {w!r} in {lives_in!r}")
        bits |= BIOME_BIT[key]
    return bits if bits else BIOME_BIT["any"]


def awake_mask(s: str) -> int:
    s = s.lower()
    if "always" in s:
        return (1 << 48) - 1
    if "night" in s:
        return sum(1 << k for k in range(48) if k >= 38 or k < 12)
    if "dawn" in s or "dusk" in s:
        return sum(1 << k for k in range(48) if 8 <= k < 18 or 32 <= k < 44)
    return sum(1 << k for k in range(48) if 12 <= k < 42)


def main():
    text = LIVING_WORLD_MD.read_text(encoding="utf-8")
    tables = parse_tables(text)

    beasts = []
    for tname in ("Wild animals", "Birds", "Farm animals"):
        for r in tables[tname]:
            beasts.append(r | {"_farm": tname == "Farm animals", "_bird": tname == "Birds"})

    one = [r for r in beasts if r["kept as"] == "one"]
    small = [r for r in beasts if r["kept as"] == "count"]
    oi = {r["animal"]: i for i, r in enumerate(one)}
    si = {r["animal"]: i for i, r in enumerate(small)}

    lines = []
    lines.append("// Generated by gen_kinds.py from docs/LIVING_WORLD.md. Do not edit by hand.")
    lines.append("#![allow(dead_code)]")
    lines.append("")
    lines.append(f"pub const NB: usize = {len(one)};")
    lines.append(f"pub const NS: usize = {len(small)};")
    lines.append("")
    for const_name, key in BIOMES:
        lines.append(f"pub const BIOME_{const_name}: u32 = 1 << {BIOMES.index((const_name, key))};")
    lines.append("pub const BIOME_ANY: u32 = 1 << 15;")
    lines.append(f"pub const FISH: usize = {si['fish']};")
    lines.append("")
    lines.append("// What the columns mean: gen_kinds.py")
    lines.append("#[derive(Clone, Copy)]")
    lines.append("pub struct Kind {")
    lines.append("    pub name: &'static str,")
    lines.append("    pub file: &'static str, // the folder of its model, \"\" if there is none")
    lines.append("    pub kg: f32,")
    lines.append("    pub first: i32,")
    lines.append("    pub carry: i32,")
    lines.append("    pub litter: f32,")
    lines.append("    pub per_year: f32,")
    lines.append("    pub life: i32,")
    lines.append("    pub needs_km2: f32,")
    lines.append("    pub range: i32,")
    lines.append("    pub awake: u64,")
    lines.append("    pub grass: bool,")
    lines.append("    pub leaf: bool,")
    lines.append("    pub carrion: bool,")
    lines.append("    pub prey: u64,")
    lines.append("    pub prey_small: u32,")
    lines.append("    pub biome: u32,")
    lines.append("    pub farm: bool,")
    lines.append("    pub bird: bool,")
    lines.append("    pub hibernates: bool,")
    lines.append("    pub south: bool, // away in winter")
    for c in TUNE_COLS:
        ty = "i32" if c in ("birth", "leave", "step", "reach", "group") else "f32"
        lines.append(f"    pub {c}: {ty},")
    lines.append("    pub need: f32, // kg of meat a day, if it ate nothing else")
    lines.append("    pub lasts: f32, // days it lives on what it has on its ribs")
    lines.append("    pub milk: i32, // days the young live on their mother")
    lines.append("    pub heads: [f32; 4], // on farms, for every person in the years 1, 100, 200 and 300")
    lines.append("}")
    lines.append("")
    lines.append("#[derive(Clone, Copy)]")
    lines.append("pub struct SmallKind {")
    lines.append("    pub name: &'static str,")
    lines.append("    pub file: &'static str, // the folder of its model, \"\" if there is none")
    lines.append("    pub each: u32, // one that is counted stands for so many")
    lines.append("    pub kg: f32,")
    lines.append("    pub litter: f32,")
    lines.append("    pub per_year: f32,")
    lines.append("    pub life: i32,")
    lines.append("    pub biome: u32,")
    lines.append("    pub farm: bool,")
    lines.append("    pub bird: bool,")
    for c in ("room", "cold", "hot", "grow", "person", "yard"):
        lines.append(f"    pub {c}: f32,")
    lines.append("}")
    lines.append("")

    lines.append("pub const KINDS: [Kind; NB] = [")
    for r in one:
        eats = set(split_csv(r["eats"]))
        name = r["animal"]
        kg = float(r["kg"])
        first = int(float(r["first young (months)"]) * 30.4)
        carry = int(float(r["carries (days)"]))
        litter = float(r["young at once"])
        per_year = float(r["times a year"])
        life = int(float(r["gets old (years)"]) * 365.0)
        needs = float(r["needs (km2)"])
        rng = max(1, min(16, int(round((needs ** 0.5) * 1000.0 / 256.0 / 2.0))))
        # packs and prides have as much land as all of them together need
        rng = {"wolf": 26, "lion": 25}.get(name, rng)
        awake = awake_mask(r["awake"])
        grass = bool(GRASS_FOODS & eats)
        leaf = bool(LEAF_FOODS & eats)
        carrion = "carrion" in eats
        prey = sum(1 << oi[x] for x in eats if x in oi)
        prey_small = sum(1 << si[x] for x in eats if x in si)
        biome = biome_mask(r["lives in"])
        farm = r["_farm"]
        bird = r["_bird"]
        hibernates = "sleeps in winter" in r["awake"].lower()
        tune = dict(zip(TUNE_COLS, TUNE[name]))
        litter = LEFT.get(name, litter)
        # what a warm body of this weight burns; a crocodile gets by with a tenth of it
        need = 0.085 * kg ** 0.75 * (0.12 if name == "crocodile" else 1.0)
        lasts = 10.0 * kg ** 0.25
        milk = int(min(200, max(40, first * 0.35)))
        south = "south" in r.get("winter", "")
        own = "".join(f"{c}: {float(tune[c]):.4}f32, " if c not in ("birth", "leave", "step", "reach", "group") else f"{c}: {int(tune[c])}, " for c in TUNE_COLS)
        heads = ", ".join(f"{v}f32" for v in HEADS.get(name, (0.0,) * 4))
        lines.append(
            f'    Kind {{ name: "{name}", file: "{model(name)}", kg: {kg:.4}f32, first: {first}, carry: {carry}, '
            f'litter: {litter:.3}f32, per_year: {per_year:.3}f32, life: {life}, needs_km2: {needs:.4}f32, '
            f'range: {rng}, awake: 0x{awake:012x}u64, grass: {str(grass).lower()}, leaf: {str(leaf).lower()}, '
            f'carrion: {str(carrion).lower()}, prey: 0x{prey:x}u64, prey_small: 0x{prey_small:x}u32, '
            f'biome: 0x{biome:x}u32, farm: {str(farm).lower()}, bird: {str(bird).lower()}, '
            f'hibernates: {str(hibernates).lower()}, south: {str(south).lower()}, {own}need: {need:.4}f32, lasts: {lasts:.4}f32, milk: {milk}, heads: [{heads}] }},'
        )
    lines.append("];")
    lines.append("")

    lines.append("pub const SMALL_KINDS: [SmallKind; NS] = [")
    for r in small:
        name = r["animal"]
        kg = float(r["kg"])
        litter = float(r["young at once"])
        per_year = float(r["times a year"])
        room, cold, hot, grow, person, yard = SMALL[name]
        life = max(30, int(float(r["gets old (years)"]) * 365.0))
        biome = biome_mask(r["lives in"]) | ALSO_IN.get(name, 0)
        farm = r["_farm"]
        bird = r["_bird"]
        lines.append(
            f'    SmallKind {{ name: "{name}", file: "{model(name)}", each: {EACH.get(name, 1)}, kg: {kg:.5}f32, litter: {litter:.1}f32, '
            f'per_year: {per_year:.2}f32, life: {life}, biome: 0x{biome:x}u32, '
            f'farm: {str(farm).lower()}, bird: {str(bird).lower()}, room: {float(room):.5}f32, cold: {float(cold):.4}f32, hot: {float(hot):.4}f32, grow: {float(grow):.4}f32, person: {float(person):.4}f32, yard: {float(yard):.4}f32 }},'
        )
    lines.append("];")
    lines.append("")

    OUT_RS.parent.mkdir(parents=True, exist_ok=True)
    with open(OUT_RS, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))
    print(f"Wrote {OUT_RS}: {len(one)} big kinds (NB), {len(small)} counted kinds (NS)")


if __name__ == "__main__":
    main()
