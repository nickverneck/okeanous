"""Generate deterministic headless fixtures in a new directory. No network access."""
import csv
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def command(*args):
    return subprocess.check_output(args, text=True).strip()


def export(root, name, *args):
    path = root / name
    with path.open("xb") as out:
        subprocess.run(["./dev", *args], stdout=out, check=True)
    with path.open() as src:
        rows = csv.reader(src)
        columns = next(rows)
        size = sum(1 for _ in rows)
    return dict(columns=columns, rows=size, command=["./dev", *args],
                sha256=hashlib.sha256(path.read_bytes()).hexdigest())


def generate(root):
    root.mkdir(parents=True, exist_ok=False)
    manifest = {
        "revision": command("git", "rev-parse", "HEAD"),
        "modified_sources": bool(command("git", "status", "--porcelain", "--", "crates", "Cargo.*", "dev", "scripts")),
        "compiler": command("rustc", "-vV"),
        "profile": "release",
        "reference": "f64 local SI, X east, Y up, Z south, t in seconds",
        "density_kg_m3": 1025, "gravity_m_s2": 9.81,
        "files": {},
    }
    files = manifest["files"]
    volume = files["column.csv"] = export(root, "column.csv", "volume", "csv")
    volume.update(model="linear JONSWAP with Wheeler stretching", depth_m=24,
                  current_xz_m_s=[0.35, -0.1], levels_m=[0, .25, .5, 1, 2, 4, 8, 16, 24],
                  n=64, gamma=3.3, bands=[
                      dict(seed=42, Hs_m=1, Tp_s=5, length_m=128, toward_xz=[0, 1]),
                      dict(seed=43, Hs_m=.65, Tp_s=8, length_m=256, toward_xz=[1, 0])])
    wake = files["wake.csv"] = export(root, "wake.csv", "wake")
    wake.update(model="periodic shallow water", depth_m=1, grid=[192,128], dx_m=.25,
                load_mass_kg=240, lift_s=3, body_dt_s=.05, loads=[
                    dict(start_xz_m=[-8,-3], velocity_xz_m_s=[5,.8], radius_m=1.5, peak_pa=600),
                    dict(start_xz_m=[7,3], velocity_xz_m_s=[-4,-.6], radius_m=1.75, peak_pa=450)])
    if (volume["rows"],wake["rows"]) != (50568,49152):
        raise ValueError("Unexpected dataset size")
    (root/"manifest.json").write_text(json.dumps(manifest,indent=2)+"\n")
    print(root/"manifest.json")


if __name__ == "__main__":
    generate(Path(sys.argv[1]))
