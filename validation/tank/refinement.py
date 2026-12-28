"""Compare the same physical probe on three serial OpenCFD grids.

Usage: python3 validation/tank/refinement.py target/column-{base,half,fine}
Uses only the 40 common non-initial output times. A cell probe can report a
neighbouring centre. Interpolate U and reduced pressure to the requested point.
"""
import csv
import math
from pathlib import Path
import sys


def internal(file, count):
    data = file.read_text().split("internalField",1)[1].split(";",1)[0]
    rows = data.split("(",1)[1].rsplit(")",1)[0].strip().splitlines()
    if len(rows) != count:
        raise ValueError(f"Expected serial, ungraded ASCII block in {file}")
    return rows


def probe(folder, nx, ny):
    rows = [internal(folder / key, nx*ny) for key in ("p_rgh", "U")]
    x = 2.0*nx/8 - .5
    y = (1-.51)*ny/1.5 - .5
    result = [0.,0.,0.]
    for i in (int(x),int(x)+1):
        for j in (int(y),int(y)+1):
            index = i+nx*j
            weight = (1-abs(i-x))*(1-abs(j-y))
            u, _, w = map(float, rows[1][index].strip("() ").split())
            for k, v in enumerate((float(rows[0][index]),u,w)):
                result[k] += weight*v
    return result


def analyze(root, nx, ny):
    with (root/"gauge.csv").open() as file:
        gauges = list(csv.reader(file))[1:]
    k = math.pi/8
    omega = math.sqrt(9.81*k*math.tanh(k))
    tally = [[0.]*3 for _ in range(2)]
    times = sorted((float(f.name), f) for f in root.iterdir() if f.name[:1].isdigit() and f.name!="0")
    if len(times)!=40:
        raise ValueError("Expected 40 stored output times")
    for t, folder in times:
        row = min(gauges,key=lambda a:abs(t-float(a[0])))
        if abs(t-float(row[0]))>1e-8:
            raise ValueError("unmatched gauge timestamp")
        speed = .05*omega*math.sin(omega*t)/math.sinh(k)
        airy = (1025*9.81*.05*math.cos(2*k)*math.cos(omega*t)*math.cosh(.49*k)/math.cosh(k),
                speed*math.sin(2*k)*math.cosh(.49*k), -speed*math.cos(2*k)*math.sinh(.49*k))
        for errors,actual in zip(tally,(list(map(float,row[1:4])),probe(folder,nx,ny))):
            for j in range(3):
                errors[j]+=(actual[j]-airy[j])**2
    for method,errs in zip(("cell","bilinear"),tally):
        yield [f"{nx}x{ny}",len(gauges),method,*(f"{math.sqrt(e/40):.9f}" for e in errs)]

out=csv.writer(sys.stdout,lineterminator="\n")
out.writerow(["mesh","steps","sample","pressure_rms_pa","east_rms_m_s","up_rms_m_s"])
for dims,root in zip(((80,30),(80,30),(160,60)),sys.argv[1:],strict=True):
    out.writerows(analyze(Path(root),*dims))
