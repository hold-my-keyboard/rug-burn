"""The small pieces around the match song, for the same band: the last minute (the best of the song, faster and a tone
higher), the drums before it, the count-in, and three endings."""
import matchsong as M
from matchsong import Part, p, K,S,RIM,HAT,HATO,CRASH,CHOKE,CHINA,RIDE,BELL,T1,T2,T3,T4_, steps, HANDS
HOT=[n for n in M.PARTS if not n.startswith('Calm')]
KIT={'Kick':(K,),'Snare':(S,RIM,M.EDGE,M.STICK),'Second Snare':None,'Toms':(T1,T2,T3,T4_),'Hats':(HAT,HATO,M.CHICK),'Cymbals':(CRASH,CHOKE,CHINA,RIDE,BELL),'Drum Room':(K,S,T1,T2,T3,T4_)}
def kit(d):
    """The notes of one drummer for every microphone."""
    for n in d.n: n[1]=round(max(0,n[1]+HANDS.get(n[0],0)),4)
    r={}
    for name,keys in KIT.items():
        q=Part(1)
        if keys is None: q.n=[[38]+n[1:] for n in d.n if n[0]==S and n[3]>=88]
        elif name=='Drum Room': q.n=[[{T1:48,T2:48,T3:41,T4_:41}.get(n[0],n[0])]+n[1:] for n in d.n if n[0] in keys]
        else: q.n=[list(n) for n in d.n if n[0] in keys]
        r[name]=q
    return r
class Piece:
    LOOP=False
    def __init__(s,bpm,bars,players,sections=None,loop=False):
        s.BPM=bpm; s.BARS=bars; s.SECTIONS=sections or {'Start':0}; s.LOOP=loop
        s.PARTS={n:(M.PARTS[n][0],(lambda q: lambda: q)(players[n])) for n in M.PARTS if n in players and players[n].n}

# ---- the last minute: 154 beats a minute, F sharp minor ----
PLAN=[8,9,10,11,12,13,14,15, 16,17,18,19,20,21,22,23, 28,29,30,31,28,29,30,31, 40,41,42,43,44,45,46,47]
def moved(part,up=0,top=127):
    q=Part(1)
    for i,b in enumerate(PLAN):
        for n in part.n:
            if b*4-.06<=n[1]<b*4+3.94:
                k=n[0]+up; k=k-12 if k>top else k; q.n.append([k,round(max(0,n[1]+(i-b)*4),4),n[2],n[3]])
        q.bend+=[(t+(i-b)*4,c) for t,c in part.bend if b*4-.06<=t<b*4+3.94]
    q.bend.sort(); return q
def chase():
    d=Part(207,.005,6,0,.006)
    for i in range(32):
        s,k=divmod(i,8)
        if i in (15,31): continue
        if s in (0,2):   # the song's beat with more feet
            steps(d,i,K,('x.xx..x.x.x...x.','x..x..x.x.xx....')[k%2],114); steps(d,i,S,'....X..o.o..X..o',112)
            for st in range(16):
                if st%2==0 or st in (3,11): d.put(i,st,HATO if st==14 and k%2 else HAT,1.5 if st==14 else 1,66+(14 if st%4==0 else -20 if st%2 else 0))
        else:            # twice as fast
            steps(d,i,K,('x...x..xx...x...','x...x...x..xx...')[k%2],114); steps(d,i,S,'..X...X...X...X.' if k!=7 else '..X...X.X.X.X.XX',98+k)
            for st in range(0,16,2): d.put(i,st,RIDE if s==1 else HAT,1.5,58+(12 if st%4==0 else 0))
        if k==7: [d.put(i,st,q,1,v) for st,q,v in ((12,T1,104),(13,T1,86),(14,T3,110),(15,T4_,114))]
    for i,v in ((0,86),(4,66),(8,84),(12,66),(16,86),(20,70),(24,82),(28,72)): d.put(i,0,CRASH,4,v)
    steps(d,15,K,'x..x..x.x..x....',114); steps(d,15,S,'....X...X..X..xX',112); d.put(15,11,CHOKE,1,104)
    d.n+=[[n[0],round(n[1]+(31-47)*4,4),n[2],n[3]] for n in M.drums().n if n[1]>=47*4-.06]
    return d
def last_minute():
    r={n:moved(M.PARTS[n][1](),2,46 if n=='Bass' else 127) for n in HOT if n not in KIT}
    v=r['Violins']=moved(M.strings(),2)
    # Bows that never rest: sixteenths on two notes of the chord, all the way.
    s=Part(291,.006,5,0,.004,.02)
    for i in list(range(0,6))+list(range(8,15))+list(range(16,24)):
        root={0:6,1:6,2:6,3:6,4:11,5:11,8:11,9:11,10:2,11:4,12:11,13:11,14:2}.get(i,(6,9,6,2)[i%4] if i>=16 else 6); a=60+root if root>=7 else 72+root
        for st in range(16): s.put(i,st,a+(0,7,3 if root not in (2,4,9) else 4,7)[st%4],.8,64+(14 if st%4==0 else 0)+(i%8)*1.5)
    v.n+=s.n; r|=kit(chase()); return Piece(154,32,r,{'Horns':0,'Tune':8,'Stomp':16,'Climb':24},True)
def drum_roll():
    d=Part(208,.004,4,0,0); t=Part(295,.004,3,0,0); v=Part(292,0,3,0,0); g=Part(212,0,3,0,0)
    for st in range(16): d.put(0,st,S,1,58+st*4+(8 if st%4==0 else 0)); t.put(0,st,'F#2',1,52+st*4.4)
    for st in (0,4,8,10,12,13,14,15): d.put(0,st,K,1,100+st)
    for st,k in ((12,T1),(13,T2),(14,T3),(15,T4_)): d.put(0,st,k,1,112)
    for k in range(16): v.put(0,k,p('F#4')+k,.9,76+k*3)
    d.put(0,0,CRASH,3,80); return Piece(154,1,kit(d)|{'Timpani':t,'Violins':v})
def count_in():
    """120 beats a minute, so that three, two, one fall on a beat each. The game skips the first half second."""
    d=Part(209,.003,4,0,0); t=Part(296,.003,3,0,0); v=Part(293,0,3,0,0); g,h,b=Part(213,.003,4,0,0),Part(214,.003,4,.004,0),Part(233,.003,4,0,0); tr,tb=Part(250,.003,4,0,0),Part(251,.003,4,.004,0); ld=Part(266,.003,3,0,0)
    for i,(bar,st,q) in enumerate(((0,8,'B4'),(1,0,'D5'),(1,8,'E5'))):
        for x in (g,h): x.put(bar,st,['E2','B2','E3'],2.6,108+4*i)
        at=ld.put(bar,st,q,2.8,108+4*i); ld.scoop(at,-200,.12)
        b.put(bar,st,'E1',2.6,110+3*i); t.put(bar,st,'E2',3,108+5*i); d.put(bar,st,K,1,116); d.put(bar,st,T4_,1,104+5*i); d.put(bar,st,CHOKE,1,84+8*i)
        u=M.UNDER[q]; tr.put(bar,st,[p(q),p(u[1])],1.7,106+5*i); tb.put(bar,st,[p(u[0]),p(u[0])-12],1.7,106+5*i)
    for k in range(28):
        bar,st=divmod(k+4,16)
        if st not in (0,8): d.put(bar,st,S,1,34+k*2.3+(8 if st%4==0 else 0)); v.put(bar,st,p('E4')+(0,7,3,7)[st%4]+(0 if k<12 else 3 if k<20 else 7),.8,40+k*2.6)
    for st,k in ((12,T1),(13,T1),(14,T2),(15,T3)): d.put(1,st,k,1,108+st-12); d.put(1,st,K,1,106)
    for st,q in ((12,'G2'),(13,'A2'),(14,'Bb2'),(15,'B2')):
        for x in (g,h): x.put(1,st,[p(q),p(q)+7],.8,106)
        b.put(1,st,p(q)-12,.9,108)
    return Piece(120,2,kit(d)|{'Timpani':t,'Violins':v,'Guitar Left':g,'Guitar Right':h,'Bass':b,'Trumpets':tr,'Trombones':tb,'Lead Guitar':ld})
def endings():
    """Bar 1 on: won. Bar 7 on: lost. Bar 13 on: nobody won."""
    d=Part(210,.005,5,0,0); t=Part(297,.005,3,0,0); g,h=Part(215,.005,4,0,0),Part(216,.007,4,.008,0); b=Part(235,.005,4,.004,0); tr,tb,he,ho=Part(252,.005,4,0,0),Part(253,.006,4,.004,0),Part(254,.006,4,0,0),Part(255,.008,4,0,0); w=Part(261,.006,4,.004,0); ld=Part(267,.006,4,0,0); v=Part(294,.006,4,0,0)
    def chord(bar,st,q,l,vel=108):
        for x in (g,h): x.put(bar,st,[p(q),p(q)+7,p(q)+12],l*.97,vel)
        b.put(bar,st,p(q)-12 if p(q)-12>=28 else p(q),l*.97,110)
    # Won: the hook, and then up over D and A into E major.
    for bar,st,q,l in ((0,0,'E2',2),(0,4,'E2',2),(0,6,'G2',2),(0,8,'A2',5),(0,14,'B2',2),(1,0,'D3',4),(1,4,'A2',4),(1,8,'E2',22)): chord(bar,st,q,l)
    for bar,st,q,l,u in ((0,4,'B4',2,0),(0,6,'D5',2,0),(0,8,'E5',5,0),(0,14,'E5',2,0)): tr.put(bar,st,[p(q),p(M.UNDER[q][1])],min(l,1.7),112); tb.put(bar,st,[p(M.UNDER[q][0]),p(M.UNDER[q][0])-12],min(l,1.7),110); he.put(bar,st,p(q),l,96)
    for bar,st,a,c,e,l in ((1,0,'F#5','D5','A4',4),(1,4,'A5','E5','C#5',4),(1,8,'B5','G#5','E5',20)): tr.put(bar,st,[a,c],1.7,116); he.put(bar,st,[a,c] if l>4 else a,l,104); tb.put(bar,st,[e,p(e)-12],1.7,112); ho.put(bar,st,[p(e)-12 if p(e)>65 else e,p(c)-12],l,104); v.put(bar,st,[a,c],1.6,110)
    for bar,st,q,l in ((0,4,'B4',2),(0,6,'D5',2),(0,8,'E5',5),(0,14,'E5',2),(1,0,'F#5',4),(1,4,'A5',4),(1,8,'B5',20)):
        at=ld.put(bar,st,q,l,112)
        if l>=4: ld.scoop(at,-200,.15); ld.vibrato(at,l/4*.9,48,5.8,.3)
    for k,q in enumerate(('E3','G#3','B3','E4','G#4','B4')): w.put(1,10+k,q,22-k,96+k*2)
    steps(d,0,K,'x...x.x.x.....x.',118); steps(d,0,S,'....X.....o.XoXX',112); steps(d,1,K,'x...x...x.......',120); steps(d,1,S,'X...X...X.......',114)
    for st,k,x in ((2,T1,104),(3,T1,90),(6,T2,108),(7,T3,110)): d.put(1,st,k,1,x)
    for bar,st in ((0,0),(0,8),(1,0),(1,8)): d.put(bar,st,CRASH,4,92); t.put(bar,st,{(1,0):'D3',}.get((bar,st),'E2'),3,112)
    for st in range(9,16): t.put(1,st,'E2',1,104-(st-9)*7)
    for st,k,x in ((8,S,100),(9,S,70),(10,T1,104),(11,T1,86),(12,T2,108),(13,T3,104),(14,T4_,112)): d.put(2,st,k,1,x)
    chord(3,0,'E2',2,118); tr.put(3,0,['B5','G#5'],1.6,120); tb.put(3,0,['E4','E3'],1.6,118); d.put(3,0,K,1,124); d.put(3,0,S,1,118); d.put(3,0,CRASH,6,100); t.put(3,0,'E2',6,120); ho.put(3,0,['E4','B3'],1.6,112)
    # Lost: down the four steps, and the bar goes all the way.
    for i,(q,m,c) in enumerate((('E3','B4','G4'),('D3','A4','F#4'),('C3','G4','E4'),('B2','F#4','D#4'))):
        bar,st=divmod(i*8,16); bar+=6; chord(bar,st,q,7.6,104-3*i); at=w.put(bar,st,p(m)-12,7.4,108-2*i); w.scoop(at,-150,.16); w.vibrato(at,1.8,38,5.4,.4); ho.put(bar,st,[p(m)-12,p(c)-12],7.6,98-3*i)
        d.put(bar,st,K,1,116); d.put(bar,(st+4)%16,S,1,108-3*i); t.put(bar,st,{'E3':'E3','D3':'D3','C3':'C3','B2':'B2'}[q],5,104); [d.put(bar,st+k,HATO if k%4==0 else HAT,2,62) for k in (0,2,4,6)]
    d.put(6,0,CRASH,5,84); chord(8,0,'E2',22,108)
    for x in (g,h): x.fall(32.,5.2,-200,.45)
    at=w.put(8,0,'E3',20,108); w.vibrato(at,2.6,40,5.2,.4); w.fall(at,4.6,-200,.62); ho.put(8,0,['G3','B3'],14,96); tb.put(8,0,['E3','B2'],1.7,108); d.put(8,0,K,1,120); d.put(8,0,CRASH,6,84); d.put(8,0,T4_,1,112); t.put(8,0,'E2',8,116)
    # Nobody won: two blows, and a chord that does not say how it ends.
    for st,q,l in ((0,'E2',2),(3,'G2',2),(6,'A2',2)): chord(12,st,q,l,110); d.put(12,st,K,1,116); d.put(12,st,S,1,104); tr.put(12,st,[p('B4')+(0,3,5)[st//3],p('G4')+(0,3,5)[st//3]],1.5,108); tb.put(12,st,[p('E4')+(0,3,5)[st//3]],1.5,108)
    d.put(12,8,CHINA,3,66); d.put(12,8,K,1,118); t.put(12,8,'E2',8,112); b.put(12,8,'E1',22,106)
    tr.put(12,8,['F#5','D#5'],1.7,104); he.put(12,8,['F#5','D#5'],16,84); ho.put(12,8,['G4','B3'],18,92); tb.put(12,8,['B3','E3'],1.7,100)
    for k,q in enumerate(('E3','B3','D#4','G4','B4','F#4')): w.put(12,8+2*k,q,20-2*k,100-2*k)
    return Piece(138,17,kit(d)|{'Timpani':t,'Guitar Left':g,'Guitar Right':h,'Bass':b,'Trumpets':tr,'Trombones':tb,'Held Trumpet':he,'Horns':ho,'Spy Guitar':w,'Lead Guitar':ld,'Violins':v},{'Won':0,'Lost':6,'Draw':12})
PIECES={'last_minute':('Rug Burn - Last Minute',last_minute),'drum_roll':('Rug Burn - Drum Roll',drum_roll),'count_in':('Rug Burn - Count-in',count_in),'endings':('Rug Burn - Endings',endings)}
if __name__=='__main__':
    for k,(t,f) in PIECES.items():
        q=f(); print('==',k,q.BPM,q.BARS)
        for n,(r,g) in q.PARTS.items():
            x=g().n; print(f'  {n:15}{len(x):5} notes, {min(a[0] for a in x)}..{max(a[0] for a in x)}, beats {min(a[1] for a in x):.1f}..{max(a[1] for a in x):.1f}, vel {min(a[3] for a in x)}..{max(a[3] for a in x)}, bends {len(g().bend)}')
