"""Loads the song and the last minute one after the other, then renders both side by side."""
import json, shutil, importlib, pieces, load_song, notes_in, matchsong
from song_lib import *
from concurrent.futures import ThreadPoolExecutor
def load(title,m,file):
    doc,T=load_song.make(title,m,file); print(title,notes_in.write_piece(m,doc,T)[:60],flush=True); return doc
lm=pieces.last_minute()
jobs=[(load('Rug Burn - Match Song v7',matchsong,'song_doc.json'),matchsong,'stems_try',True),(load('Rug Burn - Last Minute',lm,'doc_last_minute.json'),lm,'stems_last_minute',True)]
def render(j):
    doc,m,where,loop=j; shutil.rmtree(W+'/Exports/'+where,ignore_errors=True)
    return call('sound_transport_and_export',dict(action='export_stems',document_id=doc,format='wav24',path='Exports/'+where,start_bar=1,bar_count=m.BARS,seamless_loop=loop))[:80]
with ThreadPoolExecutor(2) as p:
    for r in p.map(render,jobs): print(r,flush=True)
