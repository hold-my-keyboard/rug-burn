"""Talks to Faber for the match song: its own session and document in the workspace of the repository."""
import os as _os
HERE=_os.path.dirname(_os.path.abspath(__file__))+'/'; ROOT=_os.path.abspath(HERE+'../../..')+'/'
import json, subprocess, os, re, time
W=ROOT+'music/faber-workspace'; SESSION=os.environ.get('RB_SESSION','rb_matchsong')
os.environ['PATH']=os.path.expanduser('~/.local/bin')+':'+os.environ['PATH']
def call(tool,args,raw=False,images=None):
    c=['faber','tool','call',tool,json.dumps(args),'-w',W,'--session',SESSION,'--json']+(['--save-images',images] if images else [])
    p=subprocess.run(c,capture_output=True,text=True)
    try: d=json.loads(p.stdout)
    except ValueError: raise RuntimeError(tool+': '+(p.stdout+p.stderr)[-900:])
    text='\n'.join(x.get('text','') for x in d.get('content',[]))
    if d.get('isError'): raise RuntimeError(tool+': '+text[:1500])
    return d if raw else text
def revision(doc):
    return int(re.search(r'[Rr]evision[ `:]*(\d+)',call('sound_score_view',{'document_id':doc})).group(1))
def edit(doc,ops):
    d=call('sound_edit',{'document_id':doc,'intent_id':f'm{time.time()}','expected_revision':revision(doc),'operations':ops,'preview_only':False},raw=True)
    return d
