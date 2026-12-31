import os as _os
HERE=_os.path.dirname(_os.path.abspath(__file__))+'/'; ROOT=_os.path.abspath(HERE+'../../..')+'/'
import sys, glob, importlib, numpy as np
sys.path.insert(0,ROOT+'tools/audio'); import dsp
from concurrent.futures import ThreadPoolExecutor
R=ROOT+'music/faber-workspace/Exports/'
def stems(m,where='stems_try'):
    """The tracks of a piece by the names of their players. A track without a sound has no file."""
    found={n:glob.glob(f"{R}{where}/[0-9][0-9]_{n.lower().replace(' ','_')}.wav") for n in m.PARTS}
    names=[n for n in found if found[n]]
    with ThreadPoolExecutor(8) as p: return dict(zip(names,p.map(lambda n: healed(dsp.load(found[n][0])) if getattr(m,'LOOP',True) else dsp.load(found[n][0]),names)))
def healed(x,n=960):
    """What still rings at the end of a loop rings on into its beginning: Faber cuts it off there, which clicks."""
    t=np.arange(n)/n; on=2*x[:,-1:]-x[:,-2:-n-2:-1]; x=x.copy(); x[:,:n]+=(on-x[:,:1])*(.5+.5*np.cos(np.pi*t)); return x
KW=[((1.53512486,-2.69169619,1.19839281),(1,-1.69065929,.73248077)),((1,-2,1),(1,-1.99004745,.99007225))]
def weighted(x): return dsp.filtered(x,KW)
def heard(x,share=90):
    """Loudness while it plays: what the loud 400 ms windows reach."""
    e=(weighted(np.atleast_2d(x))**2).sum(axis=0); n=19200; c=np.concatenate([[0],np.cumsum(e)]); w=(c[n:]-c[:-n])[::4800]/n
    w=w[w>w.max()*1e-3]; return -0.691+10*np.log10(np.percentile(w,share)+1e-12)
def _row(job):
    n,x,B,E=job; r=[]
    for a,b in zip(E,E[1:]):
        y=x[:,int(a*B):int(b*B)]; r.append(dsp.loudness_steady(y) if y.size and np.abs(y).max()>1e-3 else float('nan'))
    k=1<<22; f=np.abs(np.fft.rfft(x.mean(axis=0),k))**2; q=np.fft.rfftfreq(k,1/48000); return n,r,heard(x),float((f*q).sum()/f.sum())
def table(st,m):
    """Prints how loud every player is in every part, and gives how loud each is while playing."""
    B=240/m.BPM*48000; print(f"{'':15}"+''.join(f'{s:>8}' for s in m.SECTIONS)+'    heard  centre Hz')
    E=list(m.SECTIONS.values())+[m.BARS]
    from multiprocessing import get_context
    with get_context('fork').Pool(10) as p: rows=p.map(_row,[(n,x,B,E) for n,x in st.items()],chunksize=1)
    for n,r,h,c in rows: print(f'{n:15}'+''.join(f'{v:8.1f}' for v in r)+f'{h:9.1f}   {c:6.0f}')
    return {n:h for n,r,h,c in rows}
BANDS=[40,50,63,80,100,125,160,200,250,315,400,500,630,800,1000,1250,1600,2000,2500,3150,4000,5000,6300,8000,10000,12500,16000]
GOAL=dict(zip(BANDS,[1,4.5,6.5,7,6.5,6,5,4,3,2.4,2,1.6,1,.5,0,-.8,-1.8,-3,-4.4,-5.8,-7.2,-8.8,-10.6,-12.6,-15,-18,-23]))  # a rock record, thirds of an octave
def thirds(x):
    n=16384; w=np.hanning(n); k=x.shape[1]//(n//2)-1; pw=0
    for i in range(k): pw=pw+(np.abs(np.fft.rfft(x[:,i*n//2:i*n//2+n]*w,axis=1))**2).sum(axis=0)
    f=np.fft.rfftfreq(n,1/48000); v=np.array([10*np.log10(pw[(f>=c/2**(1/6))&(f<c*2**(1/6))].sum()+1e-15) for c in BANDS]); return v-v[10:18].mean()
def bell(hz,db,q): return dsp.peaking(hz,db,q)
def shelf(hz,db,high=True): return dsp.shelf(hz,db,high)
def glue(x,th=-16,ratio=2.,at=.02,re=.16):
    """Presses the whole band together a little."""
    e=np.sqrt((weighted(x)**2).mean(axis=0)+1e-12)[::48]; g=np.zeros(len(e)); y=0; aa,rr=np.exp(-.001/at),np.exp(-.001/re)
    for i,v in enumerate(20*np.log10(e)):
        t=max(0,(v-th)*(1-1/ratio)); k=aa if t>y else rr; y=k*y+(1-k)*t; g[i]=y
    return x*10**(-np.interp(np.arange(x.shape[1]),np.arange(len(g))*48,g)/20)
def mix(st,gains,parts=None,master=()):
    y=sum(st[n]*dsp.gain(g) for n,g in gains.items() if parts is None or n in parts)
    y=y*dsp.gain(-14-dsp.loudness_steady(y))
    y=np.concatenate([y[:,-96000:],y],axis=1)
    if master: y=dsp.filtered(y,sum(master,[]))
    y=glue(y)[:,96000:]; y=y*dsp.gain(-13.5-dsp.loudness_steady(y)); return np.stack([np.tanh(c*.9)/.9 for c in y])
