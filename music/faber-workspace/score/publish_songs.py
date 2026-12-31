"""Writes the finished pieces into assets/songs and its manifest."""
import os as _os
HERE=_os.path.dirname(_os.path.abspath(__file__))+'/'; ROOT=_os.path.abspath(HERE+'../../..')+'/'
import re, sys, numpy as np
from pathlib import Path
sys.path.insert(0,ROOT+'tools/audio'); import dsp, vorbis
A=ROOT+'assets/songs/'
MODEL='CC0 sample packs, notes by Claude Opus 5.6'
SONGS=[('music/match_hot','match_hot','match_hot',48,'song','big beat rock for a deathmatch of toy cars, the whole band'),('music/match_calm','match_calm','match_calm',48,'song','the same song, drums, bass and a muted guitar'),
 ('music/last_minute','last_minute','last_minute',32,'last_minute','the match song faster and a tone higher'),('music/countdown','count_in','count_in',0,'count_in','three, two, one, for the whole band'),
 ('music/drum_roll','drum_roll','drum_roll',0,'drum_roll','one bar of drums into the last minute'),('music/victory','victory','victory',0,'endings','the hook, and up into E major'),('music/defeat','defeat','defeat',0,'endings','four steps down'),('music/draw','draw','draw',0,'endings','two blows and an open chord')]
rows=[]
for name,file,key,bars,source,prompt in SONGS:
    x=np.load(f'song/final/{key}.npy'); vorbis.write(Path(A+file+'.ogg'),np.ascontiguousarray(x),48000,6); y=dsp.load(A+file+'.ogg')
    assert y.shape==x.shape,(file,x.shape,y.shape)
    n=x.shape[1]; rows.append(f'''    (name: "{name}", group: Music, loop: {'true' if bars else 'false'}, level: 0.0, takes: [
        (file: "{file}.ogg", seconds: {n/48000:.6f}, frames: {n}, channels: 2, loudness: {float(dsp.loudness_steady(y)):.2f}, peak: {20*np.log10(np.abs(y).max()):.2f}, {f'bars: {bars}, ' if bars else ''}maker: "Faber Studio", model: "{MODEL}", date: "2026-12-30", generation: "music/match/{source}.composition.json", prompt: "{prompt}"),
    ]),
''')
s=open(A+'manifest.ron').read(); 
for name,*_ in SONGS: s=re.sub(r'    \(name: "'+re.escape(name)+r'".*?\n    \]\),\n','',s,flags=re.S)
s=s.rstrip(); assert s.endswith(']'); open(A+'manifest.ron','w').write(s[:-1].rstrip()+'\n'+''.join(rows)+']\n'); print(''.join(rows))
