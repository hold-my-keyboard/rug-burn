"""Puts the levels of the mix on the faders of every project, a colour and a limiter on the master, and copies the projects."""
import os as _os
HERE=_os.path.dirname(_os.path.abspath(__file__))+'/'; ROOT=_os.path.abspath(HERE+'../../..')+'/'
import json, glob, shutil, os, sys, numpy as np
from song_lib import *
from load_song import eq, comp
G=json.load(open('gains.json')); OUT=ROOT+'music/match/'; os.makedirs(OUT,exist_ok=True)
# The two halves of the song are never heard together, so a common offset keeps the loudest one below the ceiling.
OFF=-8
for file,name in (('song_doc.json','song'),('doc_last_minute.json','last_minute'),('doc_count_in.json','count_in'),('doc_drum_roll.json','drum_roll'),('doc_endings.json','endings')):
    S=json.load(open(file)); doc,T=S['doc'],S['tracks']
    ops=[dict(tool='sound_manage_track',input=dict(action='set_volume',track_id=t,volume_db=round(float(np.clip(G[n]-6+OFF,-60,24)),1))) for n,t in T.items() if n in G]
    have=json.dumps(call('sound_inspect_project',{'document_id':doc},raw=True))
    if '"glue"' not in S and 'master' not in S:
        for c,q in (eq(('peak',50,2,1.2),('peak',250,-1.5,1.2),('peak',2100,-2.5,1.1),('peak',4000,-3,.9)),comp(-19,2.2,20,160),('limiter',dict(CeilingDb=-1.5,ReleaseMs=80,LookaheadMs=2,InputGainDb=0))): ops.append(dict(tool='sound_manage_fx',input=dict(action='add',target='master',catalog_id=c,params=q)))
        S['master']=True; json.dump(S,open(file,'w'))
    # Whoever opens the song hears the whole band; the calm half waits muted.
    if name=='song': ops+=[dict(tool='sound_manage_track',input=dict(action='set_mute',track_id=t,enabled=n.startswith('Calm'))) for n,t in T.items()]
    edit(doc,ops); call('faber_save',{'document_id':doc})
    f=[p for p in glob.glob(W+'/Inbox/*/*.composition.json') if json.load(open(p)).get('document_id')==doc]; assert len(f)==1,(name,f); shutil.copy(f[0],OUT+name+'.composition.json'); print(name,os.path.basename(f[0]),os.path.getsize(OUT+name+'.composition.json'))
