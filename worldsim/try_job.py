#!/usr/bin/env python3
"""Tries the card of a job: lives the 300 years with it and says what is off. docs/JOBS.md explains cards.

  python3 worldsim/try_job.py <job> --world <folder of a world> [--cards <folder>] [--bin <worldsim>] [--keep <folder>] [--tales 14]

The world itself is only read. Ends with 1 when something has to be changed."""
import argparse, json, os, pathlib, re, shutil, subprocess, sys, tempfile

here = pathlib.Path(__file__).resolve().parent
a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
a.add_argument("job")
a.add_argument("--world", required=True)
a.add_argument("--cards", default=here / "jobs")
a.add_argument("--bin", default=here / "target/release" / ("worldsim.exe" if os.name == "nt" else "worldsim"))
a.add_argument("--library", default=here.parent / "library")
a.add_argument("--keep", help="where to leave the people of this try, to look around in")
a.add_argument("--tales", default="14")
a = a.parse_args()
roster = {j["job"]: j for j in json.loads((here.parent / "docs/jobs/roster.json").read_text(encoding="utf-8"))}
if a.job not in roster:
    sys.exit(f"{a.job} is not in docs/jobs/roster.json")
mine = roster[a.job]
wrong, look = [], []

# the card by itself
path = pathlib.Path(a.cards) / (mine["file"] + ".json")
card = json.loads(path.read_text(encoding="utf-8"))
if sorted(card.get("titles", [])) != sorted(mine["titles"]):
    wrong.append(f"titles have to be {mine['titles']}")
works = {w.get("id") for w in card.get("works", [])}
wrong += [f"the roster promises the others `{w}`, and it is not there" for w in mine["works"] if w not in works]
effects = [e for w in card.get("works", []) for k in ("done", "bad", "undone") for e in w.get(k, [])] + [e for d in card.get("dangers", []) for e in d.get("then", [])]
asked = {e["need"] for e in effects if "need" in e}
def others(job):  # what a finished card has beyond what the roster promises
    f = pathlib.Path(a.cards) / (roster.get(job, {}).get("file", "?") + ".json")
    return {w.get("id") for w in json.loads(f.read_text(encoding="utf-8")).get("works", [])} if f.exists() else set()
for n in sorted(asked):
    job, _, work = n.partition("/")
    if work not in roster.get(job, {}).get("works", []) and not (job == a.job and work in works) and work not in others(job):
        wrong.append(f"`need`: {n} is not in the roster" + (f"; {job} has {roster[job]['works']}" if job in roster else ""))
wrong += [f"`near`: there is no job {n}" for n in card.get("near", []) + [n for w in card.get("works", []) for n in w.get("near", [])] if n not in roster]
if not {n.partition("/")[0] for n in asked} - {a.job}:
    look.append("it asks for no other job: where would its accidents and failures lead?")
if len(card.get("works", [])) > 6 or len(card.get("dangers", [])) > 5:
    wrong.append("at most 6 works and 5 dangers")

# the 300 years with it, in a folder of its own
top = pathlib.Path(a.keep) if a.keep else pathlib.Path(tempfile.mkdtemp(prefix="job-"))
try:
    (top / "bin/run").mkdir(parents=True, exist_ok=True)
    def there(src, to):
        if to.is_symlink() or to.exists():
            return
        try:
            os.symlink(pathlib.Path(src).resolve(), to, target_is_directory=pathlib.Path(src).is_dir())
        except OSError:
            (shutil.copytree if pathlib.Path(src).is_dir() else shutil.copyfile)(src, to)
    world = pathlib.Path(a.world)
    for f in ("height.bin", "river.bin", "climate.bin", "trees.bin", "rock.bin", "world.json" if (world / "world.json").exists() else "world.part"):
        there(world / f, top / f)
    there(a.library, top / "bin/library")
    env = dict(os.environ, JOBS=str(pathlib.Path(a.cards).resolve()))
    tool = str(pathlib.Path(a.bin).resolve())
    run = subprocess.run([tool, "people", str(top.resolve())], cwd=top / "bin/run", env=env, capture_output=True, text=True)
    out = [l for l in run.stdout.replace("\r", "\n").split("\n") if not re.match(r"^\s*[\d.]+ %\s+\d+ s\s*$", l)]
    if run.returncode:
        sys.exit("\n".join(wrong) + "\n" + run.stderr.strip()[-6000:] + "\n" + "\n".join(out)[-1500:])
    text = "\n".join(out)
    alive = int(re.search(r"people ever, (\d+) alive", text)[1])
    if "everything fits together" not in text:
        wrong.append("the world does not fit together any more: " + next((l for l in out if l.startswith("WRONG")), "?")[:400])
    if not 46_000 <= alive <= 56_000:
        wrong.append(f"{alive} people live at the end; it should be 46,000 to 56,000")
    at = next(i for i, l in enumerate(out) if l.startswith(a.job + ": "))
    part = [out[at]] + [l for l in out[at + 1:next(i for i in range(at + 1, len(out)) if not out[i].startswith("  "))]]
    people, busy = map(float, re.search(r": (\d+) people, busy (\d+) %", part[0]).groups())
    years = re.search(r"\(year (\d+) to (\d+)\)", part[0]).groups()
    if people < 1:
        wrong.append("nobody ever does it: see its titles")
    elif busy < 8 or busy > 97:
        look.append(f"busy {busy:.0f} % of their days: {'they hardly have anything to do; days or rates are too small' if busy < 50 else 'nobody else gets through; days or rates are too large'}")
    cases = dead = 0
    for l in part[1:]:
        if l.startswith("  ="):
            continue
        n = float(re.search(r"([\d.]+) a year", l)[1])
        dead += float(re.search(r"([\d.]+) dead a year", l)[1])
        if l.startswith("  !"):
            continue
        cases += n
        undone = float(re.search(r"([\d.]+) % not", l)[1])
        name = l[2:26].strip()
        if n >= 5 and undone > 60 and people >= 1:
            look.append(f"{name}: {undone:.0f} % are not done. Too long to do, too short a wait, too dear, or meant so?")
        rate = next((w.get("rate") for w in card["works"] if w["id"] == name), 1)
        if n < 1 and people >= 1 and rate:
            look.append(f"{name}: {n} a year in the whole land, nobody will meet it (years {years[0]} to {years[1]})")
    # does what makes it likelier ever happen? The report knows which values there are
    real = {m[1]: list(map(float, m[2].split())) for m in (re.match(r"  # (\S+)((?:\s+-?[\d.]+)+)$", l) for l in out) if m}
    for k, w in set(re.findall(r'"(place\.job|person\.is|who\.is|worker\.is|other\.is)/([^"]+)"', json.dumps(card))):
        if w not in roster:
            wrong.append(f"`{k}/{w}`: there is no such job in the roster")
    if card.get("grows") and card["grows"][0] not in roster:
        wrong.append(f"`grows`: there is no job {card['grows'][0]}")
    for part_of in card.get("works", []) + card.get("dangers", []):
        for t in [t for k in ("more", "risk_more", "days_more", "costs_more") for t in part_of.get(k, [])] + [t for k in ("done", "bad", "undone", "then") for e in part_of.get(k, []) for t in e.get("more", [])]:
            v = real.get(re.sub(r"^(who|other|worker)\.(?!skill|years)", "person.", t["if"]))
            # a year of failed harvests need not be among the last ones, and who is reached can be a child
            if not v or t["if"].startswith(("place.sick", "place.harvest", "who.age", "other.age")):
                continue
            at = lambda x: min(1, max(0, (x - t["from"]) / (t["to"] - t["from"]))) if t["to"] != t["from"] else 1
            if abs(at(v[4]) - at(v[0])) < 0.15:
                look.append(f"{part_of['id']}: {t['if']} from {t['from']} to {t['to']} hardly ever changes anything; of 100 the lowest is {v[0]:g}, the middle {v[2]:g}, the 90th {v[3]:g}, the highest {v[4]:g}")
    if cases > 12_000:
        wrong.append(f"{cases:.0f} cases a year; at most 12,000. What happens daily is one case for a week, a season or a year")
    if dead > 12:
        wrong.append(f"{dead:.1f} die of it a year. In the whole land about 550 die a year of everything")
    print("\n".join(part))
    print(next((l for l in out if l.startswith("of all grown-ups")), ""))
    print(f"{alive} people live at the end\n")
    print(subprocess.run([tool, "tell", str(top.resolve()), "job", a.job, a.tales], env=env, capture_output=True, text=True).stdout)
    print("to be changed:\n  " + "\n  ".join(wrong) if wrong else "nothing that has to be changed")
    if look:
        print("to look at:\n  " + "\n  ".join(look))
finally:
    if not a.keep:
        shutil.rmtree(top, ignore_errors=True)
sys.exit(1 if wrong else 0)
