"""load_song.py NAME [module]: makes the document of a piece in Faber: instruments, effects, places."""
import os as _os
HERE=_os.path.dirname(_os.path.abspath(__file__))+'/'; ROOT=_os.path.abspath(HERE+'../../..')+'/'
import sys, json, re, importlib
from song_lib import *
D=HERE+'song_doc.json'
def eq(*bands,out=0):
    """(shape, Hz, dB, Q): hp, lp, peak, low, high."""
    S=dict(lp=0,hp=1,peak=4,low=5,high=6); r={'OutputGainDb':out}
    for i,(s,f,g,q) in enumerate(bands,1): r|={f'Band{i}Enabled':1,f'Band{i}Shape':S[s],f'Band{i}FrequencyHz':f,f'Band{i}GainDb':g,f'Band{i}Q':q}
    return ('equalizer',r)
room=lambda mix,r=0: ('stage_hall',dict(Room=r,Mix=mix,PreDelayMs=8))
plate=lambda mix,s=1.3,damp=5000: ('plate_reverb',dict(Mix=mix,DecaySeconds=s,DampingHz=damp,BandwidthHz=8000,PreDelayMs=14,Modulation=.4))
comp=lambda th,ra,at,re_,mix=1,mk=0: ('compressor',dict(ThresholdDb=th,RatioToOne=ra,AttackMs=at,ReleaseMs=re_,Mix=mix,MakeupDb=mk))
amp=lambda model,gain,out,bass=.5,mid=.5,treble=.5,pres=.45,mix=1: ('amp_simulator',dict(Model=model,GainDb=gain,OutputDb=out,Bass=bass,Middle=mid,Treble=treble,Presence=pres,Mix=mix))
BRUTAL='pack://jester-dyne.brutal-cab-irs@1.0.0/Impulses/48kHz/'; NAVE='pack://basilica.nave-cab-irs@1.0.0/'
cab=lambda ir,mix=1: ('cabinet_simulator',dict(Mix=mix),ir)
tape=lambda d=.45,m=.6: ('tape_saturation',dict(Drive=d,Saturation=.5,Mix=m))
BASS=[('ducker',dict(ThresholdDb=-30,AmountDb=-4.5,AttackMs=2,ReleaseMs=90),None,'Kick'),comp(-22,4,10,90),amp(1,24,-10,.6,.62,.42,.35,.6),cab(NAVE+'modelled_8x10_cone.wav'),eq(('hp',34,0,.7),('peak',85,2.5,1),('peak',260,-2.5,1),('peak',900,2.5,1),('lp',4800,0,.7))]
BRS=[eq(('hp',140,0,.7),('peak',700,2,.8),('peak',2900,-4,.8),('high',6500,-5,.7)),tape(.6,.7),comp(-24,2.5,15,120),room(.26)]
STR=[eq(('hp',150,0,.7),('peak',420,1.5,.8),('peak',3000,-2,1),('high',8000,-3,.7)),plate(.22,1.7)]
CHOP=[amp(0,12,-6,.5,.55,.5,.42),cab(NAVE+'modelled_1x12_combo_cone.wav'),eq(('hp',210,0,.7),('peak',900,2,1),('peak',2500,-3,1),('lp',6000,0,.7)),room(.14)]
TWANG=[amp(0,23,-8,.6,.62,.5,.4),cab(NAVE+'modelled_2x12_alnico_cone.wav'),eq(('hp',120,0,.7),('peak',420,3.5,.8),('peak',2300,-4,1.1),('lp',6500,0,.7)),('tremolo',dict(RateHz=6.9,Depth=.2)),('delay',dict(DelayMs=109,Feedback=.16,DampingHz=3500,Mix=.15,Mode=2)),('spring_reverb',dict(Mix=.27,DecaySeconds=2.2,Drip=.3))]
FX={'Kick':[eq(('hp',32,0,.7),('peak',62,4,1.3),('peak',340,-5,1),('peak',3600,3.5,.9)),comp(-20,4,14,80),tape(.5,.5)],
    'Snare':[eq(('hp',120,0,.7),('peak',205,3,1.2),('peak',700,-2,1),('peak',4200,2.5,.8),('high',9000,-2,.7)),comp(-20,4,9,90,.8,3),('distortion',dict(Kind=1,DriveDb=8,OutputDb=-5,Mix=.25)),room(.14)],
    'Second Snare':[eq(('hp',150,0,.7),('peak',200,3,1),('high',7000,-3,.7)),comp(-20,4,8,90),room(.3)],
    'Toms':[eq(('hp',55,0,.7),('peak',105,3,1),('peak',420,-4,1),('peak',4000,2,1)),comp(-20,3,12,110),room(.18)],
    'Hats':[eq(('hp',380,0,.7),('peak',4000,-2,1),('high',8500,-4,.7)),room(.08)],'Cymbals':[eq(('hp',300,0,.7),('peak',3300,-3,.9),('high',8000,-4,.7)),room(.1)],
    'Drum Room':[eq(('hp',45,0,.7),('peak',380,-4,.9),('lp',7500,0,.7)),comp(-38,10,2,140,1,14),tape(.6,.7)],
    'Bass':BASS,'Guitar Left':[amp(1,16,-14,.52,.62,.48,.4),cab(BRUTAL+'3_Kitten_Slayer.wav'),eq(('hp',85,0,.7),('peak',240,-2.5,1),('peak',2800,-2,1),('lp',6500,0,.7)),room(.07)],
    'Guitar Right':[amp(3,13,-14,.5,.62,.46,.38),cab(BRUTAL+'8_Big_Bubba.wav'),eq(('hp',85,0,.7),('peak',260,-3,1),('peak',2400,-2.5,1),('lp',6300,0,.7)),room(.07)],
    'Lead Guitar':[amp(1,25,-14,.5,.66,.46,.4),cab(BRUTAL+'4_Kaiju_Tamer.wav'),eq(('hp',150,0,.7),('peak',750,2.5,.9),('peak',3000,-3,1),('lp',6200,0,.7)),('delay',dict(DelayMs=217,Feedback=.18,DampingHz=2800,Mix=.13,Mode=2)),plate(.13,1.4)],
    'Spy Guitar':TWANG,'Chops':CHOP,'Trumpets':BRS,'Trombones':BRS,'Held Trumpet':BRS,'Horns':[eq(('hp',90,0,.7),('peak',500,1.5,.8),('peak',2600,1,1),('high',7000,-3,.7)),tape(.4,.5),plate(.24,1.8)],
    'Violins':STR,'Cellos':STR,'String Section':STR,'Low Strings':STR,'Tremolo':STR,'Timpani':[eq(('hp',38,0,.7),('peak',90,3,1),('peak',260,-3,1)),room(.2,1)],
    'Calm Drums':[('transient_shaper',dict(AttackDb=3,SustainDb=1)),comp(-20,3,15,80,.5,2),eq(('peak',62,3,1.2),('peak',350,-4,1),('peak',4000,1.5,1),('high',8000,-5,.7)),room(.16)],'Calm Bass':[comp(-24,4,10,90),amp(1,24,-10,.62,.6,.4,.32,.65),cab(NAVE+'modelled_1x15_vintage.wav',.7),eq(('hp',34,0,.7),('peak',80,3,1),('peak',250,-2,1),('peak',1600,-4,.8),('lp',4200,0,.7))],'Calm Chugs':[amp(1,16,-14,.52,.6,.46,.38),cab(BRUTAL+'3_Kitten_Slayer.wav'),eq(('hp',85,0,.7),('peak',240,-2.5,1),('peak',2800,-2,1),('lp',6000,0,.7)),room(.12)],'Calm Room':[eq(('hp',45,0,.7),('peak',380,-4,.9),('lp',7500,0,.7)),comp(-38,10,2,140,1,14),tape(.6,.7)],'Calm Guitar':CHOP,'Calm Twang':TWANG}
PAN={'Guitar Left':-.9,'Guitar Right':.9,'Spy Guitar':-.14,'Lead Guitar':.16,'Low Strings':.3,'Chops':.45,'Trumpets':-.22,'Trombones':.3,'Held Trumpet':-.12,'Horns':.12,'Violins':-.45,'Cellos':.42,'String Section':-.25,'Tremolo':.2,'Timpani':-.1,'Hats':.28,'Cymbals':-.22,'Second Snare':.03,'Calm Guitar':.35,'Calm Twang':-.2,'Calm Chugs':-.4}
def batches(ops,size=95000):
    part=[]
    for o in ops:
        if len(json.dumps(part+[o]))>size: yield part; part=[]
        part.append(o)
    if part: yield part
def make(title,m,file=D):
    r=call('sound_manage_documents',{'action':'create','kind':'composition','name':title,'bpm':m.BPM,'key':'E minor','force_new':True}); doc=re.search(r'id=([0-9a-f-]{36})',r).group(1); json.dump({'doc':doc},open(file,'w'))
    ops=[dict(tool='sound_transport_and_export',input=dict(action='setup_song',bpm=m.BPM,key='E minor',markers=[dict(name=n,beat=b*4) for n,b in m.SECTIONS.items()]))]
    for i,(name,(rig,f)) in enumerate(m.PARTS.items()):
        if rig.startswith('pack://'): ops.append({'tool':'sound_set_instrument','as':f't{i}','input':dict(kind='sfz',sfz_path=rig,name=name)})
        else: ops.append({'tool':'sound_apply_rig','as':f't{i}','input':dict(rig_id=rig,name=name,pan=PAN.get(name,0),volume_db=-6)})
    r=edit(doc,ops)['details']; tr=[r['bindings'][f't{i}'] for i in range(len(m.PARTS))]; T=dict(zip(m.PARTS,tr))
    old=[(o['id'],f) for o in r['operations'] if o.get('fx_ids') for f in o['fx_ids']]
    ops=[dict(tool='sound_manage_fx',input=dict(action='remove',target=t,fx_id=f)) for t,f in old]
    for name,t in T.items():
        if m.PARTS[name][0].startswith('pack://'): ops+=[dict(tool='sound_manage_track',input=dict(action='set_volume',track_id=t,volume_db=-6)),dict(tool='sound_manage_track',input=dict(action='set_pan',track_id=t,pan=PAN.get(name,0)))]
        for k,fx in enumerate(FX[name]):
            tag=f'{t}_{k}'.replace('-','_'); ops.append({'tool':'sound_manage_fx','as':tag,'input':dict(action='add',target=t,catalog_id=fx[0],params=fx[1])})
    names=edit(doc,ops)['details']['bindings']
    for name,t in T.items():
        for k,fx in enumerate(FX[name]):
            i=names[f'{t}_{k}'.replace('-','_')]
            if len(fx)>2 and fx[2]: call('sound_manage_fx',dict(action='set_data',document_id=doc,target=t,fx_id=i,asset_path=fx[2]))
            if len(fx)>3 and fx[3] in T: call('sound_manage_fx',dict(action='set_sidechain',document_id=doc,target=t,fx_id=i,sidechain_track_id=T[fx[3]]))
    json.dump({'doc':doc,'tracks':T},open(file,'w')); return doc,T
if __name__=='__main__': print(make(sys.argv[1],importlib.import_module(sys.argv[2] if len(sys.argv)>2 else 'matchsong')))
