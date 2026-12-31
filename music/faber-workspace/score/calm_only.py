"""Brings the calm tracks of the open song up to date and renders only them."""
import json, shutil, matchsong as m, load_song as L, notes_in
from song_lib import *
F='song_doc.json'; S=json.load(open(F)); doc,T=S['doc'],S['tracks']
names=[n for n in m.PARTS if n.startswith('Calm')]; new=[n for n in names if n not in T]
# New players, and the bass gets its new amplifier.
ops=[]
for i,n in enumerate(new):
    rig=m.PARTS[n][0]
    ops.append({'tool':'sound_set_instrument','as':f't{i}','input':dict(kind='sfz',sfz_path=rig,name=n)} if rig.startswith('pack://') else {'tool':'sound_apply_rig','as':f't{i}','input':dict(rig_id=rig,name=n,pan=L.PAN.get(n,0),volume_db=-6)})
if ops:
    r=edit(doc,ops)['details']; 
    for i,n in enumerate(new): T[n]=r['bindings'][f't{i}']
    old=[(o['id'],f) for o in r['operations'] if o.get('fx_ids') for f in o['fx_ids']]
    if old: edit(doc,[dict(tool='sound_manage_fx',input=dict(action='remove',target=t,fx_id=f)) for t,f in old])
fx=call('sound_inspect_project',{'document_id':doc,'detail':'full'},raw=True); tracks={t['id']:t for t in fx['details'].get('tracks',[])} if 'details' in fx else {}
again=[T['Calm Bass']]; have=[f['id'] for f in tracks.get(T['Calm Bass'],{}).get('fx',tracks.get(T['Calm Bass'],{}).get('fx_chain',[]))]
print('bass fx',have, list(tracks.get(T['Calm Bass'],{}))[:20])
ops=[dict(tool='sound_manage_fx',input=dict(action='remove',target=T['Calm Bass'],fx_id=f)) for f in have]; tag={}
for n in new+(['Calm Bass'] if have else []):
    if m.PARTS[n][0].startswith('pack://') and n in new: ops+=[dict(tool='sound_manage_track',input=dict(action='set_volume',track_id=T[n],volume_db=-6)),dict(tool='sound_manage_track',input=dict(action='set_pan',track_id=T[n],pan=L.PAN.get(n,0)))]
    for k,x in enumerate(L.FX[n]): tag[f'{T[n]}_{k}'.replace('-','_')]=(T[n],x); ops.append({'tool':'sound_manage_fx','as':f'{T[n]}_{k}'.replace('-','_'),'input':dict(action='add',target=T[n],catalog_id=x[0],params=x[1])})
b=edit(doc,ops)['details']['bindings']
for k,(t,x) in tag.items():
    if len(x)>2 and x[2]: call('sound_manage_fx',dict(action='set_data',document_id=doc,target=t,fx_id=b[k],asset_path=x[2]))
json.dump({'doc':doc,'tracks':T},open(F,'w')); print(notes_in.write_piece(m,doc,T,names)[:70])
shutil.rmtree(W+'/Exports/stems_try',ignore_errors=True); shutil.rmtree(W+'/Exports/stems_calm',ignore_errors=True)
print(call('sound_transport_and_export',dict(action='export_stems',document_id=doc,format='wav24',path='Exports/stems_try',start_bar=1,bar_count=m.BARS,seamless_loop=True))[:90])
