import json, shutil, sys, pieces, load_song, notes_in
from song_lib import *
for k in sys.argv[1:]:
    title,f=pieces.PIECES[k]; m=f(); doc,T=load_song.make(title,m,f'doc_{k}.json'); notes_in.write_piece(m,doc,T); shutil.rmtree(W+f'/Exports/stems_{k}',ignore_errors=True)
    print(k,call('sound_transport_and_export',dict(action='export_stems',document_id=doc,format='wav24',path=f'Exports/stems_{k}',start_bar=1,bar_count=m.BARS,seamless_loop=m.LOOP))[:90],flush=True)
