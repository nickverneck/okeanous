"""Plot the headless volume and wake fixtures. Requires NumPy and Matplotlib."""
from pathlib import Path
import sys
import matplotlib
matplotlib.use("Agg")
from matplotlib import pyplot as plt
import numpy as np

column = np.loadtxt(sys.argv[1], delimiter=",", skiprows=1).reshape(8,129,49,13)
wake = np.loadtxt(sys.argv[2], delimiter=",", skiprows=1).reshape(2,128,192,6)
assert np.isfinite(column).all() and np.isfinite(wake).all()
assert np.all(column[:,:,0,11]==0) and np.all(column[:,:,-1,[6,9]]==0)
assert np.allclose(column[:,:,:,11]-column[:,:,:,12],-1025*9.81*column[:,:,:,2])

plt.rcParams.update({"font.family":"DejaVu Sans","font.size":10,"axes.spines.top":False,
                     "axes.spines.right":False,"axes.titleweight":"bold","axes.titlepad":10,
                     "axes.labelcolor":"#354951","text.color":"#142f3c","axes.edgecolor":"#758b94",
                     "xtick.color":"#354951","ytick.color":"#354951"})
fig=plt.figure(figsize=(12,8.8), layout="constrained")
top,bottom=fig.subfigures(2,1,height_ratios=[1.12,1.])
ax=top.subplots()
x,y=column[0,:,:,1],column[0,:,:,2]
max_p=np.ceil(abs(column[0,:,:,12]).max()/1000)
plot=ax.contourf(x,y,column[0,:,:,12]/1000,np.linspace(-max_p,max_p,81),cmap="RdBu_r")
top.colorbar(plot,ax=ax,label="Wave pressure (kPa)",ticks=np.linspace(-max_p,max_p,5),shrink=.86)
ax.plot(x[:,0],y[:,0],color="#113b52",linewidth=1.5)
s=np.s_[2::5,2::6]
arrows=ax.quiver(x[s],y[s],column[0,:,:,5][s]-.35,column[0,:,:,6][s],
                 angles="xy",scale_units="xy",scale=.36,width=.0018,color="#173e4a")
ax.quiverkey(arrows,.80,.91,.5,"0.5 m/s orbital flow",coordinates="axes",labelpos="E")
ax.set(xlabel="East (m)",ylabel="Elevation (m)",ylim=(-24,5),xlim=(-32,32))
ax.set_title("Spectral water column    /    two cascades at 0 s",loc="left")
axes=bottom.subplots(1,2,sharey=True)
for a,frame,name in zip(axes,wake,["At load removal   ·   3.0 s","Free propagation   ·   4.5 s"]):
    img=a.pcolormesh(frame[:,:,1],frame[:,:,2],frame[:,:,3]*1000,shading="nearest",
                     cmap="RdBu_r",vmin=-30,vmax=30)
    a.set_aspect("equal")
    a.set_title(name,loc="left")
    a.set_xlabel("East (m)")
axes[0].set_ylabel("South (m)")
bottom.colorbar(img,ax=axes,label="Surface elevation (mm)",extend="both",shrink=.82)
fig.savefig(Path(sys.argv[3]),dpi=145)
