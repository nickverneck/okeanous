"""Render the 0.1 m transect from ./dev surf > target/surf.csv."""
from pathlib import Path
import sys
import matplotlib
matplotlib.use("Agg")
from matplotlib import pyplot as plt
import numpy as np

data = np.loadtxt(sys.argv[1], delimiter=",", skiprows=1).reshape(2,400,520,9)
assert np.isfinite(data).all()
assert np.all(data[:,:,:,5] >= 0)
assert np.all(data[0,:,:,7:] == 0)
assert np.all(np.diff(data[1,:,0,8]) >= 0)
x, bed = data[1,0,:,3:5].T
t = data[1,:,0,2]
h, nu = data[1,:,:,5], data[1,:,:,7]
surface = np.ma.masked_where(h < .001, bed+h)
assert nu.max()>0 and surface.mask[:,-1].all()
plt.rcParams.update({"font.family":"DejaVu Sans","font.size":10,"axes.spines.top":False,
                     "axes.spines.right":False,"axes.titleweight":"bold","axes.titlepad":9,
                     "axes.labelcolor":"#354951","text.color":"#142f3c","axes.edgecolor":"#758b94",
                     "xtick.color":"#354951","ytick.color":"#354951"})
fig, (top, profile, energy) = plt.subplots(3,1,figsize=(11,9),layout="constrained",
                                         height_ratios=[2,1.1,1])
top.set_facecolor("#f3ede3")
plot = top.pcolormesh(x,t,100*surface,shading="nearest",cmap="RdBu_r",vmin=-20,vmax=20)
fig.colorbar(plot,ax=top,label="Surface elevation (cm)",shrink=.9)
j,i = np.where(nu>0)
top.scatter(x[i],t[j],s=4,color="#ffbf00",edgecolor="#5c4206",lw=.22,label="Active mixing")
top.axvline(41,color="#866a48",ls="--",lw=1,label="Initial shoreline")
top.set(xlabel="Distance from inlet (m)",ylabel="Time (s)",xlim=(0,52),ylim=(0,40))
top.legend(loc="upper left",framealpha=.95,ncols=2,markerscale=3)
top.set_title("Two incident waves over a 1 in 25 beach    /    0.10 m grid",loc="left")
idx = np.argmin(abs(t-25.))
profile.fill_between(x,bed,-1.1,color="#e3d6c4")
profile.fill_between(x,bed,surface[idx],color="#8dd0db")
profile.plot(x,surface[idx],color="#075670",lw=1.7,label="With mixing")
other = data[0,idx,:,5]
profile.plot(x,np.ma.masked_where(other<.001,bed+other),color="#ae4022",lw=1.3,ls="--",label="Without mixing")
profile.plot(x,bed,color="#977b53",lw=1)
profile.set(xlim=(28,44),ylim=(-.55,.24),xlabel="Distance from inlet (m)",ylabel="Elevation (m)")
profile.set_title("Wave front at 25 s    /    vertical scale exaggerated",loc="left")
profile.legend(loc="lower right",ncols=2)
energy.fill_between(t,data[1,:,0,8],color="#a8d9cb")
energy.plot(t,data[1,:,0,8],color="#136450",lw=2)
energy.set(xlim=(0,40),ylim=(0,None),xlabel="Time (s)",ylabel="Energy removed (J/m)")
energy.set_title("Cumulative energy removed by the experimental mixing model",loc="left")
fig.savefig(Path(__file__).with_name("surf.png"),dpi=120)
