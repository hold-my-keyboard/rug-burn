"""notes_in.py [Track ...]: writes the notes of matchsong.py into the document, one clip for every eight bars."""
import os as _os
HERE=_os.path.dirname(_os.path.abspath(__file__))+'/'; ROOT=_os.path.abspath(HERE+'../../..')+'/'
import sys, json
from song_lib import *
import matchsong as m
def write_piece(m,doc,tracks,names=()):
    L=m.BARS*4; ops=[]
    for name,(rig,f) in m.PARTS.items():
        if names and name not in names: continue
        t=tracks[name]; q=f(); notes=[[n[0],(-(-n[1]//32)*32 if -n[1]%32<.05 and n[1]<L-.1 else n[1]),n[2],n[3]] for n in q.n if n[1]<L-.01]
        ops.append(dict(tool='sound_edit_midi',input=dict(action='clear_track_clips',track_id=t)))
        for s in range(-(-m.BARS//8)):
            a,b=s*32,min(s*32+32,L); part=[[n[0],round(n[1]-a,4),round(min(n[2],b-n[1]),4),n[3]] for n in notes if a<=n[1]<b]
            if not part: continue
            i=dict(action='create_clip',track_id=t,name=f'{name} {s+1}',start_beat=a,length_beats=b-a,notes=part)
            bends=sorted((round(x-a,3),max(-8192,min(8191,round(c/200*8191)))) for x,c in q.bend if a<=x<b)
            if bends: i['messages']=[dict(type='pitch-bend',beat=x,value=v) for x,v in bends]
            ops.append(dict(tool='sound_edit_midi',input=i))
    part=[]; r=None
    for o in ops+[None]:
        if o is None or len(json.dumps(part+[o]))>95000:
            if part: r=edit(doc,part)
            part=[]
        if o: part.append(o)
    return r['content'][0]['text'][:120]
if __name__=='__main__':
    S=json.load(open(HERE+'song_doc.json')); print(write_piece(m,S['doc'],S['tracks'],sys.argv[1:]))
