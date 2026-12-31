"""final.py: mixes the match song and its small pieces from the tracks Faber rendered, writes the files of the game."""
import os as _os
HERE=_os.path.dirname(_os.path.abspath(__file__))+'/'; ROOT=_os.path.abspath(HERE+'../../..')+'/'
import sys, json, subprocess, os, numpy as np, matchsong, pieces
from mix import *; from gains import TARGET
OUT=ROOT+'assets/songs/'
def matched(y,ref=None,most=4.5,share=.8):
    """Bends the colour of a mix towards that of a rock record, smoothly. Gives the curve, too."""
    if ref is None:
        d=np.clip((np.array(list(GOAL.values()))-thirds(y))*share,-most,most); ref=np.convolve(np.pad(d,1,mode='edge'),[.25,.5,.25],'valid')
    n=dsp._fast_size(y.shape[1]+48000); f=np.fft.rfftfreq(n,1/48000); g=10**(np.interp(np.log(np.maximum(f,20)),np.log(BANDS),ref)/20); g[f<28]*=(f[f<28]/28)**2
    return np.fft.irfft(np.fft.rfft(y,n,axis=1)*g,n,axis=1)[:,:y.shape[1]],ref
def sum_up(s,G,names): return sum(s[n]*dsp.gain(G[n]) for n in names if n in s)
def endless(y,loud,ref=None):
    """Colour, one compressor over everybody, a soft ceiling. The end runs into the beginning."""
    pre=96000; y=np.concatenate([y[:,-pre:],y,y[:,:pre]],axis=1); y=y*dsp.gain(-16-dsp.loudness_steady(y)); y,ref=matched(y,ref); y=y*dsp.gain(-16-dsp.loudness_steady(y))
    y=glue(y,-19,2.2); y=y*dsp.gain(loud-dsp.loudness_steady(y)); y=np.stack([np.tanh(c*1.05)/1.05 for c in y])
    y=np.stack([c for c in y]); top=np.abs(y).max(); y=y*min(1,.84/top); return y[:,pre:-pre],ref
def once(y,loud,ref,seconds=None,fade=1.4,peak=.84):
    y,_=matched(np.concatenate([y,np.zeros((2,24000))],axis=1),ref); y=y[:,:-24000]; y=glue(y*dsp.gain(-16-dsp.loudness_steady(y)),-19,2.2); y=y*dsp.gain(loud-dsp.loudness_steady(y)); y=np.stack([np.tanh(c*1.05)/1.05 for c in y]); y=y*min(1,peak/np.abs(y).max())
    if seconds: y=dsp.fade_out(y[:,:int(seconds*48000)],fade)
    return y
def main():
    s=stems(matchsong)|stems(matchsong,'stems_calm'); L=table(s,matchsong); G={n:TARGET[n]-L[n] for n in s}; json.dump(G,open('gains.json','w'))
    HOT=[n for n in s if not n.startswith('Calm')]; CALM=[n for n in s if n.startswith('Calm')]
    r={}; r['match_hot'],ref=endless(sum_up(s,G,HOT),-15); r['match_calm'],_=endless(sum_up(s,G,CALM),-16)
    lm=pieces.last_minute(); t=stems(lm,'stems_last_minute')
    if t: table(t,lm); r['last_minute'],_=endless(sum_up(t,G,HOT),-15)
    for k,loud in (('count_in',-14),('drum_roll',-14)):
        q=stems(pieces.PIECES[k][1](),'stems_'+k)
        if q: r[k]=dsp.fade_out(once(sum_up(q,G,HOT),loud,ref),.012)
    m=pieces.endings(); q=stems(m,'stems_endings'); B=240/138*48000
    if q:
        y=sum_up(q,G,HOT)
        for k,a,sec in (('victory',0,7.4),('defeat',6,7.8),('draw',12,7.0)): r[k]=once(y[:,int(a*B):int(a*B)+int((sec+.1)*48000)],-14,ref,sec)
    os.makedirs('song/final',exist_ok=True)
    goal=np.array(list(GOAL.values())); print('Hz          '+''.join(f'{b:>6}' for b in BANDS))
    for k,x in r.items():
        x=x.astype(np.float32); np.save(f'song/final/{k}.npy',x); subprocess.run(['ffmpeg','-v','error','-y','-f','f32le','-ar','48000','-ac','2','-i','-',f'song/final/{k}.wav'],input=x.T.tobytes())
        print(f'{k:12}'+''.join(f'{d:6.1f}' for d in thirds(x)-goal)+f'   {x.shape[1]/48000:.3f} s  {float(dsp.loudness_steady(x)):.1f} LUFS  peak {20*np.log10(np.abs(x).max()):.1f}')
if __name__=='__main__': main()
