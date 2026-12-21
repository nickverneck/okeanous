"""Recompute reference errors from two default StandingWave runs."""
import csv
import math
from pathlib import Path
import sys

def rows(path):
    with path.open() as stream:
        return [{k: float(v) for k,v in row.items()} for row in csv.DictReader(stream)]

def rms(values):
    return math.sqrt(sum(v*v for v in values)/len(values))

def check(path):
    # First standing mode, 5 cm amplitude with a reflecting wall at x=0.
    k, h, a, g, rho = math.pi/8, 1., .05, 9.81, 1025.
    w = math.sqrt(g*k*math.tanh(k*h))
    x, y = 2., -.51
    modal = rows(path/'comparison.csv')
    gauge = rows(path/'gauge.csv')
    if len(modal)!=41 or abs(modal[-1]['time_s']*w-2*math.pi)>1e-7 or abs(gauge[-1]['time_s']-modal[-1]['time_s'])>1e-7:
        raise ValueError('Incomplete standing tank')
    errors = {'p_rgh_pa':[], 'u_east_m_s':[], 'u_up_m_s':[]}
    for r in gauge:
        phase = w*r['time_s']
        c = math.cosh(k*(y+h))
        s = math.sinh(k*(y+h))
        speed = a*w*math.sin(phase)/math.sinh(k*h)
        theory = {
            'p_rgh_pa':rho*g*a*math.cos(k*x)*math.cos(phase)*c/math.cosh(k*h),
            'u_east_m_s':speed*math.sin(k*x)*c,
            'u_up_m_s':-speed*math.cos(k*x)*s,
        }
        for key in errors:
            errors[key].append(r[key]-theory[key])
    return [len(gauge),rms([r['vof_mode_m']-r['linear_mode_m'] for r in modal]),
            max(abs(r['volume_error_m3']) for r in modal),*(rms(v) for v in errors.values())]

out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['grid','probe_rows','mode_rms_m','max_volume_error_m3','reduced_rms_pa','east_rms_m_s','up_rms_m_s'])
for mesh,case in zip(['80x30','160x60'],sys.argv[1:],strict=True):
    out.writerow([mesh,*check(Path(case))])
