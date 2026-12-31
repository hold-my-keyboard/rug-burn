"""The match song, note by note. 138 BPM, E minor, 48 bars of 4/4 in six parts of eight: riff, horns, tune, stomp, break,
climb. One hook runs through all of it: three notes up, three notes down, first on the twangy guitar, then on the horns.
Steps are sixteenths, sixteen to a bar. The calm tracks play the same bars, bare."""
import random, math
BPM=138; BARS=48
N={'C':0,'C#':1,'Db':1,'D':2,'D#':3,'Eb':3,'E':4,'F':5,'F#':6,'Gb':6,'G':7,'G#':8,'Ab':8,'A':9,'A#':10,'Bb':10,'B':11}
def p(s): return s if isinstance(s,int) else 12*(int(s[-1])+1)+N[s[:-1]]
class Part:
    """Notes of one player: (pitch, start beat, beats, velocity), and what the hands do to them: pitch bends. A player is
    a little late or early as a habit (`late`), wanders slowly (`drift`) and misses a little every time (`loose`)."""
    def __init__(s,seed,loose=.010,vel=8,late=0.,drift=.012,swing=.045):
        s.n=[]; s.bend=[]; s.r=random.Random(seed); s.loose=loose; s.vel=vel; s.late=late; s.swing=swing
        d=random.Random(seed*7+1); w=0; s.w=[]
        for _ in range(4*64+8): w=.75*w+d.gauss(0,drift*.66); s.w.append(w)
    def time(s,bar,step):
        b=(bar*16+step)/4; k=int(b); f=b-k; wander=s.w[k]*(1-f)+s.w[k+1]*f
        return max(0.,b+(s.swing if int(step)%2==1 else 0)+s.late+(wander if b>.01 else 0)+s.r.gauss(0,s.loose))
    def put(s,bar,step,pitches,length,vel,t=None):
        t=s.time(bar,step) if t is None else t
        for q in (pitches if isinstance(pitches,(list,tuple)) else [pitches]):
            s.n.append([p(q),round(t,4),round(max(.06,length/4*.95),4),max(1,min(127,round(vel+s.r.gauss(0,s.vel))))])
        return t
    def line(s,bar,notes,vel=100,up=0,short=1.,chord=()):
        for x in notes:
            st,q,l=x[:3]; q=p(q)+up; s.put(bar,st,[q]+[q+c for c in chord],l*short,vel+(x[3] if len(x)>3 else 0))
    def vibrato(s,t,beats,cents=28,hz=5.4,after=.55):
        """Begins to shake once the note stands."""
        b=t+after
        while b<t+beats-.05:
            grow=min(1,(b-t-after)/.6); s.bend.append((b,cents*grow*math.sin(2*math.pi*hz*(b-t)*60/BPM))); b+=.05
        s.bend.append((t+beats-.02,0))
    def scoop(s,t,cents=-100,beats=.16):
        for k in range(6): s.bend.append((max(0,t-.01)+beats*k/5,cents*(1-k/5)**1.5))
    def fall(s,t,beats,cents=-200,since=.45):
        for k in range(8): s.bend.append((t+beats*(since+(.97-since)*k/7),cents*(k/7)**1.6))
        s.bend.append((t+beats+.03,0))
    def dip(s,t,cents=-120,beats=.5):
        """The whammy bar: down and back."""
        for k in range(9): s.bend.append((t+beats*k/8,cents*math.sin(math.pi*k/8)))

# ---- the riff, written for a guitar; the bass plays it an octave lower ----
R1=[(0,'E2',3,14),(3,'E2',1,-18),(6,'E3',2,8),(8,'D3',2,4),(10,'B2',1,-6),(11,'A2',2,4),(13,'G2',1,-10),(14,'A2',2,-2)]
R2=[(0,'E2',3,12),(3,'E2',1,-18),(6,'G2',2,2),(8,'A2',1,-2),(9,'Bb2',1,6),(10,'B2',2,8),(12,'D3',1,4),(13,'B2',1,-6),(14,'A2',1,-6),(15,'G2',1,-10)]
T4=[(0,'E2',3,12),(3,'E2',1,-18),(6,'E3',2,8),(8,'D3',2,4),(10,'B2',2,4),(12,'Bb2',1,2),(13,'A2',1,-4),(14,'G2',1,-4),(15,'F#2',1,-8)]
# The call: half a bar, and the other half belongs to whoever answers.
C1=[(0,'E2',3,14),(3,'E2',1,-18),(4,'G2',1,2),(6,'A2',2,8)]
C2=[(0,'E2',3,12),(3,'E2',1,-18),(4,'G2',1,2),(6,'Bb2',1,8),(7,'A2',1,0)]
TB=[(0,'B2',3,12),(3,'B2',1,-16),(4,'D#3',2,4),(6,'F#3',2,6),(8,'A3',2,10),(10,'F#3',1,0),(11,'D#3',1,-2),(12,'B2',1,2),(13,'A2',1,-4),(14,'G2',1,-2),(15,'F#2',1,-4)]
CALLS=[(C1,0),(C2,0),(C1,0),(C2,0),(C1,5),(C2,5),(C1,0)]            # bars 9-15, the horns answer
LIFT=[('A2','m'),('A2','m'),('C3','M'),('D3','M'),('A2','m'),('A2','m'),('C3','M'),('B2','7')]
STOMP=[[('E2',0,6),('D3',6,2),('B2',8,3),('Bb2',11,1),('A2',12,4)],[('G2',0,6),('A2',6,2),('E2',8,6)],[('E2',0,6),('D3',6,2),('B2',8,3),('Bb2',11,1),('A2',12,4)],[('C3',0,6),('D3',6,2),('B2',8,7)]]
CLIMB=[(C1,0),(C2,0),(C1,3),(C2,3),(C1,5),(C2,5)]
F1=[(0,'E1',2,14),(3,'E1',1,-14),(6,'G1',1,2),(7,'A1',1,4),(10,'B1',1,4),(11,'D2',1,2),(12,'E2',2,8),(15,'D2',1,-6)]
F2=[(0,'E1',2,14),(3,'E1',1,-14),(6,'G1',1,2),(7,'A1',1,4),(9,'Bb1',1,4),(10,'A1',1,-2),(11,'G1',2,2),(14,'E1',1,-6)]
F3=[(0,'E1',2,14),(3,'E2',1,4),(6,'D2',1,2),(7,'E2',1,4),(10,'B1',1,2),(11,'Bb1',1,4),(12,'A1',1,0),(13,'G1',2,0)]

def guitar(right=False):
    g=Part(12 if right else 11,.010 if right else .008,7,.018 if right else .008)
    def riff(bar,r,up=0,v=100):
        for x in r: g.line(bar,[x],v,up,chord=(7,) if x[2]>=3 or r in (C1,C2) and x[0]==6 else ())
    for i,r in enumerate((R1,R2,R1,T4,C1,C2,C1)): riff(i,r)
    for i in (4,5,6):
        for st in (10,12,14): g.put(i,st,'E2',.8,74-(8 if st==14 else 0))
    # The band stops, the drummer answers; two blows bring everybody back.
    for st,q,l in ((0,'E2',2),(3,'G2',1),(4,'A2',2),(13,'A2',1),(14,'Bb2',1),(15,'B2',1)): g.put(7,st,[p(q),p(q)+7],l*.9,106)
    for i,(r,u) in enumerate(CALLS): riff(8+i,r,u,100)
    riff(15,TB)
    for i,(root,k) in enumerate(LIFT):   # both sides, wide open
        r=p(root)
        for st,l,v in ((0,5.4,8),(6,1.8,-2),(8,5.4,2),(14,1.8,-4)) if i<7 else ((0,7.4,8),): g.put(16+i,st,[r,r+7,r+12],l*.95,100+v)
    g.put(23,8,['B2','F#3'],1.5,100); g.put(23,11,['B2','F#3'],1,104)     # stop on the fourth beat
    for b0 in (24,28):
        for i in range(4):
            for q,st,l in STOMP[i]: g.put(b0+i,st,[p(q),p(q)+7]+([p(q)+12] if l>4 else []),l*.97,(110 if l>3 else 98)+(b0-24)//2)
    # The break belongs to the others: one long chord to end the stomp, chugs from the fifth bar on, more every bar.
    g.put(32,0,['E2','B2','E3'],7,104)
    for i in range(5,8):
        for st in range(0,16,2): g.put(32+i,st,('E2','G2','A2')[i-5],.9,(64 if st%4 else 78)+8*(i-5))
    for i,(r,up) in enumerate(CLIMB): riff(40+i,r,up,96+2*i)
    for st,q,l in ((0,'B2',3),(3,'B2',1),(4,'B2',2),(6,'D3',2),(8,'B2',2),(10,'B2',1),(11,'B2',1),(12,'D3',2),(14,'D#3',2)): g.put(46,st,[p(q),p(q)+7] if l>=2 else p(q),l*.9,104)
    t=g.put(47,0,['B2','F#3','B3'],6.5,116); g.fall(t,1.55,-200,.35)      # everything stops, the guitars dive
    for st,q in ((12,'B2'),(13,'D3'),(14,'D#3'),(15,'D#3')): g.put(47,st,[p(q),p(q)+7],.8,104+2*(st-12))
    return g

def bass():
    b=Part(31,.006,6,.014)
    for i,r in enumerate((R1,R2,R1,T4,C1,C2,C1)): b.line(i,r,104,-12)
    for i in (4,5,6): b.line(i,[(10,'E1',2,-4),(14,'G1',1,-4),(15,'F#1',1,-8)] if i!=5 else [(10,'E1',2,-4),(13,'D2',1,-6),(14,'B1',2,-4)],104)
    for st,q,l in ((0,'E1',2),(3,'G1',1),(4,'A1',2),(13,'A1',1),(14,'Bb1',1),(15,'B1',1)): b.put(7,st,q,l*.9,110)
    for i,(r,u) in enumerate(CALLS): b.line(8+i,r,106,u-12); b.line(8+i,[(10,'E1',2,-4),(14,'G1',1,-4),(15,'F#1',1,-8)] if i%2==0 else [(10,'E1',2,-4),(13,'D2',1,-6),(14,'B1',2,-4)],104,u)
    b.line(15,TB,106,-12)
    for i,(root,k) in enumerate(LIFT):   # eighths: legs, no fingers
        o=p(root)-12; third=4 if k in 'M7' else 3
        for st,q,v in ((0,o,10),(2,o,-8),(4,o,0),(6,o+7,2),(8,o,4),(10,o,-8),(12,o+third,0),(14,o+7,2)):
            if i<7 or st<8: b.put(16+i,st,q,1.7,96+v)
    b.put(23,8,'B1',1.5,108); b.put(23,11,'B1',1,108)
    for b0 in (24,28):
        for i in range(4):
            for q,st,l in STOMP[i]: b.put(b0+i,st,p(q)-12,l,112)
    for i,f in enumerate((F1,F2,F1,F3,F1,F2,F1,F2)): b.line(32+i,f,106+i,(0,0,0,0,0,0,3,5)[i])
    for i,(r,up) in enumerate(CLIMB): b.line(40+i,r,104+2*i,up-12); b.line(40+i,[(10,'E1',2,-4),(14,'G1',1,-4),(15,'F#1',1,-8)],104,up)
    for st,q,l in ((0,'B1',3),(3,'B1',1),(4,'B1',2),(6,'D2',2),(8,'B1',2),(10,'B1',1),(11,'A1',1),(12,'B1',2),(14,'D#2',2)): b.put(46,st,q,l,110)
    t=b.put(47,0,'B1',6,114); b.fall(t,1.45,-200,.35)
    for st,q in ((12,'B1'),(13,'D2'),(14,'D#2'),(15,'D#2')): b.put(47,st,q,.9,108)
    for bar in (8,16,24,32,40): b.scoop(b.time(bar,0),-200,.12)
    return b

K,S,EDGE,RIM,STICK,HAT,HATO,CHICK,CRASH,CHINA,RIDE,BELL,T1,T2,T3,T4_=36,38,39,40,37,42,46,44,49,57,51,53,47,45,43,41
FLAM=75; CHOKE=50
ACC={'X':16,'x':0,'o':-48,'-':-62}
HANDS={K:.000,S:.010,RIM:.010,HAT:-.006,HATO:-.006,RIDE:-.004,BELL:-.004}   # the snare lies back, the hat pushes
def steps(d,bar,key,pat,vel,length=1):
    for i,c in enumerate(pat):
        if c!='.': d.put(bar,i,key,length,vel+ACC[c])
def fill(d,bar,kind,v=0):
    F={'answer':((6,S,62),(7,S,104),(8,S,58),(9,S,50),(10,T1,106),(11,S,56),(12,T2,108),(13,T3,100),(14,T3,112),(15,T4_,116)),   # after the stop
       'roll':((8,S,84),(9,S,58),(10,S,94),(11,S,64),(12,T1,104),(13,T1,88),(14,T3,110),(15,T4_,114)),
       'push':((10,S,92),(11,S,54),(12,S,106),(13,S,58),(14,S,100),(15,S,112)),
       'break':((6,S,92),(7,S,50),(9,S,96),(10,K,108),(11,S,56),(12,S,110),(14,T3,104),(15,T4_,112))}
    for st,k,x in F[kind]: d.put(bar,st,k,1,x+v)
def drums(layer=False):
    """`layer`: only the backbeats and accents, for a second snare that gives the first one its body."""
    d=Part(7,.0055,6,0,.010)
    KA=['x..x..x...x.....','x..x..x.x.x...x.','x..x..x...x.....','x..x..x...x..x..']; SA=['....X..o.o..X..o','....X..o.o..X.o.','....X..o.o..X..o','....X.oo.o..X...']
    def beat(bar,i,kv=112,sv=108,hat=64,ride=False,half=False):
        steps(d,bar,K,KA[i%4][:8]+'........' if half else KA[i%4],kv); steps(d,bar,S,SA[i%4][:8]+'........' if half else SA[i%4],sv)
        for st in range(8 if half else 16):
            if st%2 and st not in ((7,) if i%2 else (11,)): continue
            o=st==14 and i%2==1 and not ride
            v=hat+(16 if st%4==0 else 0 if st%2==0 else -22)+(6 if o else 0)+(-8,0,5,-3)[(i*3+st//4)%4]
            d.put(bar,st,(BELL if st%8==0 else RIDE) if ride else HATO if o else HAT,1.8 if o else 1,v)
    for i in range(7): beat(i,i)
    for st in (0,3,4): d.put(7,st,K,1,114)
    d.put(7,4,S,1,116); d.put(7,0,CRASH,2,70); fill(d,7,'answer'); [d.put(7,st,K,1,108) for st in (10,13,14,15)]
    d.put(0,0,CRASH,5,108); d.put(0,0,CHINA,3,60); d.put(4,0,CRASH,4,60)
    for i in range(7): beat(8+i,i,114,110,66)
    steps(d,15,K,'x..x..x.x...x.x.',114); steps(d,15,S,'....X...........',110); [d.put(15,st,HAT,1,72) for st in (0,2,4,6)]; fill(d,15,'roll')
    d.put(8,0,CRASH,5,80); d.put(12,0,CRASH,4,66)
    for i in range(8):
        half=i==7
        steps(d,16+i,K,['x..x..x...x.....','x..x..x.x.x.....'][i%2] if not half else 'x..x..x.x..x....',112)
        steps(d,16+i,S,'....X..o....X..o' if not half else '....X...X..X....',110)
        for st in range(0,8 if half else 16,2): d.put(16+i,st,BELL if st%8==0 else RIDE,2,52+(12 if st%4==0 else 0))
    d.put(16,0,CRASH,5,84); d.put(20,0,CRASH,4,68); d.put(23,11,CRASH,2,92)
    for i in range(8):
        steps(d,24+i,K,['x.....x..x..x...','x.....x.x.......','x.....x..x..x...','x.....x.x.......'][i%4],120)
        steps(d,24+i,S,'...o....X..o...o',118)
        for st in range(0,16,4): d.put(24+i,st,HATO,3,(66 if st%8==0 else 58)+(4 if i>=4 else 0))
        if i%4==1: [d.put(24+i,st,k,1,v) for st,k,v in ((12,T2,102),(13,T2,80),(14,T3,108),(15,T4_,112))]
        if i==3: [d.put(27,st,k,1,v) for st,k,v in ((13,S,70),(14,S,96),(15,S,108))]
    d.put(24,0,CRASH,5,84); d.put(28,0,CRASH,5,80); [d.put(31,st,S,1,(54 if st%2 else 76)+(st-8)*5) for st in range(9,16)]
    KB=['x..x......x..x..','x..x...x..x.....']; SB=['....X..o.o..X..o','....X..o.oo.X.oo']
    for i in range(8):
        last=i in (3,7); more=max(0,i-3)
        steps(d,32+i,K,KB[i%2] if not last else 'x..x............',116); steps(d,32+i,S,SB[i%2] if not last else '....X...........',110)
        for st in range(16 if not last else 8):
            if st%2==0 or st in ((3,11) if i<4 else (3,7,11,15)): d.put(32+i,st,HATO if st==6 else HAT,1.6 if st==6 else 1,62+2*more+(14 if st%4==0 else -20 if st%2 else 0))
    fill(d,35,'push'); fill(d,39,'break'); [d.put(39,st,K,1,110) for st in (12,14)]; d.put(32,0,CRASH,5,78)
    for i in range(6): beat(40+i,i,112+i,108+i,66+2*i)
    d.put(40,0,CRASH,5,78); d.put(42,0,CRASH,4,68); d.put(44,0,CRASH,4,72)
    steps(d,46,K,'x..x..x...x.x...',118)
    for st in range(16): d.put(46,st,S,1,(50 if st%2 else 74)+st*2.4+(10 if st in (4,12) else 0))
    # The stop: one blow, a hand on the cymbals, then the drummer calls the band back.
    d.put(47,0,K,1,122); d.put(47,0,S,1,116); d.put(47,0,CRASH,4,96)
    for st,k,v in ((8,S,96),(9,S,56),(10,S,104),(11,K,108),(12,S,112),(12,K,112),(13,T1,104),(14,T3,112),(14,K,112),(15,T4_,118)): d.put(47,st,k,1,v)
    for n in d.n: n[1]=round(max(0,n[1]+HANDS.get(n[0],0)),4)
    if layer: d.n=[[38,t,l,v] for q,t,l,v in d.n if q==S and v>=88]
    return d
def only(*keys,names=None):
    """One microphone of the kit. `names`: what another kit calls the same drums."""
    def f():
        d=drums(); d.n=[[(names or {}).get(n[0],n[0])]+n[1:] for n in d.n if n[0] in keys]; return d
    return f

# ---- the hook and the tune ----
UP=[(8,'B4',1.3),(10,'D5',1.3),(12,'E5',3.2)]; DOWN=[(8,'E5',1.3),(10,'D5',1.3),(12,'B4',3)]; HIGH=[(8,'G5',1.3),(10,'E5',1.3),(12,'D5',1),(14,'B4',1.2)]
HOOK={8:(UP,0),9:(DOWN,0),10:(UP,0),11:(HIGH,0),12:(UP,5),13:(DOWN,5),14:(UP,0),40:(UP,0),41:(DOWN,0),42:(UP,3),43:(DOWN,3),44:(UP,5),45:(UP,5)}
UNDER={'B4':('E4','G4'),'D5':('F#4','A4'),'E5':('G4','B4'),'G5':('B4','D5')}
TUNE=[[(0,'E4',6),(6,'D4',2),(8,'C4',4),(12,'A3',4)],[(4,'C4',2),(6,'D4',2),(8,'E4',8)],[(0,'G4',6),(6,'E4',2),(8,'D4',4),(12,'C4',4)],[(0,'D4',6),(6,'E4',2),(8,'F#4',8)],
      [(0,'E4',6),(6,'D4',2),(8,'C4',4),(12,'A3',4)],[(4,'C4',2),(6,'D4',2),(8,'E4',4),(12,'G4',4)],[(0,'A4',4),(4,'G4',4),(8,'E4',4),(12,'G4',4)],[(0,'F#4',8),(8,'D#4',3),(11,'B3',1)]]
LICKS={33:[(9,'B3',1),(10,'D4',2),(12,'E4',4)],35:[(4,'G4',1),(5,'E4',1),(6,'D4',2),(8,'Bb3',1),(9,'A3',1),(10,'G3',2)],37:[(9,'B3',1),(10,'D4',2),(12,'E4',4)]}
def twang():
    """The spy guitar: a spring, a bar, a scoop into the long notes."""
    t=Part(61,.009,5,.012)
    def play(bar,notes,v,up=0):
        for st,q,l in notes:
            at=t.put(bar,st,[p(q)+up],l,v+(6 if st==0 else 0))
            if l>=6: t.scoop(at,-180,.18); t.vibrato(at,l/4*.7,38,5.6,.35); t.dip(at+l/4*.72,-110,l/4*.22)
            elif l>=3: t.scoop(at,-180,.16); t.vibrato(at,l/4*.95,42,5.8,.3)
            elif st%4==2: t.scoop(at,-100,.07)
    low=lambda m: [(st,p(q)-12,l) for st,q,l in m]
    play(4,low(UP),102); play(5,low(DOWN),100); play(6,[(8,'B3',1.3),(10,'D4',1),(11,'E4',1),(12,'G4',4)],106)
    for i,b in enumerate(TUNE): play(16+i,b,108)
    for b,l in LICKS.items(): play(b,l,102)
    for bar,(m,u) in HOOK.items(): play(bar,low(m),104,u)
    return t

THIRD={'E4':'G4','D4':'F#4','C4':'E4','A3':'C4','G4':'B4','F#4':'A4','D#4':'F#4','B3':'D#4','A4':'C5'}
def lead():
    """The guitar with the teeth: the hook with the horns behind it, the second voice of the tune, the hook in half time."""
    g=Part(67,.010,5,.006)
    def play(bar,notes,v,up=0):
        for st,q,l in notes:
            at=g.put(bar,st,p(q)+up,l*1.04,v+(5 if l>=3 else 0))
            if l>=6: g.scoop(at,-200,.2); g.vibrato(at,l/4*.92,46,5.7,.35)
            elif l>=3: g.scoop(at,-200,.15); g.vibrato(at,l/4*.7,50,6,.2); g.fall(at,l/4*1.02,-200,.72)
            elif st%4==2: g.scoop(at,-100,.06)
    for bar,(m,u) in HOOK.items(): play(bar,m,106,u)
    play(15,[(0,'D#5',3),(4,'F#5',3),(8,'A5',6)],110)
    for i in range(4,8): play(16+i,[(st,THIRD[q],l) for st,q,l in TUNE[i]],102)
    for bar,m in SLOW.items(): play(bar,m,104,-12)
    return g
SLOW={28:[(0,'B4',8),(8,'D5',8)],29:[(0,'E5',15)],30:[(0,'G5',8),(8,'E5',8)],31:[(0,'E5',6),(6,'D5',2),(8,'D#5',7)]}
def low_strings():
    """Cellos that sing: under the tune, and the hook in half time over the stomp."""
    c=Part(99,.012,3,-.03,.006,0)
    for i,(root,k) in enumerate(LIFT[4:]): c.put(20+i,0,[p(root)+12,p(root)+19],15.6 if i<3 else 11,88)
    for bar,m in SLOW.items():
        for st,q,l in m: c.put(bar,st,p(q)-12,l*1.06,104)
    return c
def stab(q,u): return [p(x)+u for x in UNDER[q]]
def trumpets():
    b=Part(50,.008,5,.004)
    for bar,(m,u) in HOOK.items():
        for st,q,l in m: b.put(bar,st,[p(q)+u,stab(q,u)[1]],min(l,1.6),(112 if l>2 else 102)+(4 if bar>11 else 0))
    for st,q in ((0,'D#5'),(4,'F#5'),(8,'A5')): b.put(15,st,[p(q),p(q)-3],1.5,110)
    for bar,q in ((0,'E5'),(16,'E5'),(24,'E5')): b.put(bar,0,[p(q),p(q)-5],1.5,108)
    for st in (8,11): b.put(23,st,['B4','D#5'],1.1,110)
    b.put(47,0,['A4','D5'],1.5,118)
    return b
def trombones():
    b=Part(51,.010,5,.010)
    for bar,(m,u) in HOOK.items():
        for st,q,l in m: b.put(bar,st,[stab(q,u)[0]] if stab(q,u)[0]<=70 else [stab(q,u)[0]-12],min(l,1.6),(110 if l>2 else 100)+(4 if bar>11 else 0))
    for st,q in ((0,'B3'),(4,'D#4'),(8,'F#4')): b.put(15,st,[p(q),p(q)-12],1.5,110)
    for bar,q in ((0,'E3'),(16,'A3'),(24,'E3')): b.put(bar,0,[p(q),p(q)+7],1.5,108)
    for st in (8,11): b.put(23,st,['B3','F#4'],1.1,110)
    b.put(47,0,['B2','D#4'],1.5,118)
    return b
def horns():
    """The horns that hold: the last note of the hook with its fall, and the hook in half time over the stomp."""
    h=Part(55,.010,4,.006)
    for bar,(m,u) in HOOK.items():
        for st,q,l in m:
            if l>=3: t=h.put(bar,st,p(q)+u,l,98); h.scoop(t,-120,.12); h.fall(t,l/4*.95,-190,.5)
    t=h.put(15,8,'A5',6.5,100); h.fall(t,1.55,-200,.55)
    return h
def big_horns():
    """French horns and trombones: slow and wide."""
    h=Part(57,.012,4,.0,.006)
    for bar,st,q,l,v in ((28,0,'B3',8,94),(28,8,'D4',8,98),(29,0,'E4',15,104),(30,0,'G4',8,106),(30,8,'E4',8,104),(31,0,'E4',6,106),(31,6,'D4',2,102),(31,8,'D#4',7,112)): h.put(bar,st,p(q),l,v)
    for i,(a,c) in enumerate((('E4','B3'),('E4','B3'),('D4','G3'),('D4','G3'),('E4','A3'),('E4','A3'))):
        if i>=2: h.put(40+i,0,[p(a),p(c)],7.6,84+4*i)
    h.put(46,0,['D#4','B3'],15,110)
    return h
def funk():
    f=Part(81,.010,9,.016); X9=['G#3','D4','G4']
    for i in range(8):
        for st in range(16):
            if st in (4,7,10): f.put(32+i,st,X9,.8 if st!=10 else 1.8,98-(6 if st==7 else 0))
            elif st in (2,6,12,13): f.put(32+i,st,['D4','G4'],.2,42+(10 if st%4==0 else 0))
    for b,u in ((0,0),(1,0),(2,0),(3,0)):
        for st in (4,12): f.put(b,st,[p('G3')+u,p('B3')+u,p('D4')+u],.8,88)
    return f
def strings(low=False):
    s=Part(91+low,.008,6,.0,.006); up=-12 if low else 0
    if low:
        for i,(root,k) in enumerate(LIFT[4:7]):
            for st in range(0,16,2): s.put(20+i,st,p(root)+(12 if st in (6,14) else 0),1.2,88+(8 if st%8==0 else 0))
        for b0 in (24,28):
            for i in range(4):
                for q,st,l in STOMP[i]:
                    for k in range(0,int(l),2): s.put(b0+i,st+k,p(q),1.4,104-(10 if k else 0))
    for st in range(16): s.put(14,st,p('E5')+up-(12 if low else 0),.8,60+st*2.4+(12 if st%4==0 else 0)); s.put(15,st,p('B4' if st<8 else 'D#5')+up,.8,84+st*2+(10 if st%4==0 else 0))
    U={40:'E4 G4 B4 G4 E4 G4 B4 D5',41:'E5 D5 B4 G4 E4 G4 B4 G4',42:'G4 B4 D5 B4 G4 B4 D5 F5',43:'G5 F5 D5 B4 G4 B4 D5 B4',44:'A4 C5 E5 C5 A4 C5 E5 G5',45:'A5 G5 E5 C5 A4 C5 E5 F#5'}
    for b,l in U.items():
        for k,q in enumerate(l.split()):
            for h in (0,1): s.put(b,k*2+h,p(q)+up,.85,72+(b-40)*5+(14 if h==0 else 0))
    for k,q in enumerate('B4 C5 C#5 D5 D#5 E5 F5 F#5 G5 G#5 A5 A#5 B5 A5 F#5 D#5'.split()): s.put(46,k,p(q)+up,.9,98+k*1.5)
    s.put(47,0,[p('B4')+up,p('F#5')+up] if not low else ['B2'],1.4,116)
    return s
def section():
    """The strings that sing: the second half of the tune an octave above the guitar, and long chords under the climb."""
    s=Part(97,.010,3,-.03,.006,0)
    for i in range(4,8):
        for st,q,l in TUNE[i]: s.put(16+i,st,p(q)+12,l*1.06 if not (i==7 and st>=8) else l*.8,92+2*i)
    for bar,m in SLOW.items():
        for st,q,l in m: s.put(bar,st,[p(q),p(q)+12] if p(q)+12<=84 else p(q),l*1.06,106)
    return s
def shiver():
    """Bows that tremble, louder and louder into the climb."""
    s=Part(98,.0,2,0,.0,0)
    for i,(a,b) in enumerate((('E4','B4'),('F4','B4'),('G4','D5'),('A4','D#5'))): s.put(36+i,0,[a,b],15.8 if i<3 else 12,58+16*i)
    return s
def timpani():
    t=Part(95,.006,4)
    for b0 in (24,28):
        for i in range(4):
            for q,st,l in STOMP[i]:
                if st in (0,8) or i%2==0 and st==12: t.put(b0+i,st,q,l,112 if st==0 else 100)
    t.put(7,14,'E2',1,92); t.put(7,15,'E2',1,104); t.put(0,0,'E2',4,112); t.put(8,0,'E2',4,112); t.put(16,0,'A2',4,108)
    for st in range(8,16): t.put(15,st,'B2',1,(48 if st%2 else 62)+(st-8)*7)
    t.put(23,14,'B2',1,104); t.put(23,15,'B2',1,112)
    for st in range(16): t.put(39,st,'B2',1,(34 if st%2 else 46)+st*4.4)
    for st in range(16): t.put(46,st,'B2',1,(38 if st%2 else 50)+st*4.2)
    t.put(47,0,'B2',4,118); t.put(47,14,'B2',1,104); t.put(47,15,'B2',1,114)
    return t

# ---- the bare groove: the same bars, chords and turns, for moments in which little happens ----
def calm_drums():
    d=Part(107,.006,6,.006,.010)
    for b in range(BARS):
        s,i=divmod(b,8)
        steps(d,b,K,['x..x..x...x.....','x..x....x.x.....','x..x..x...x..x..','x..x....x.x...x.'][i%4] if s!=3 else ['x.....x...x.....','x.....x.x.......'][i%2],104)
        steps(d,b,STICK,'....X.......X...' if s!=3 else '........X.......',94); steps(d,b,S,['.......o.o.....o','......o..o....o.','.......o..o....o','..o....o.o......'][i%4],82)
        for st in range(16):
            if st%2==0 or st in ((3,11) if i%2 else (7,15)): d.put(b,st,HATO if st==14 and i%4==3 else HAT,1.5 if st==14 else 1,50+(14 if st%4==0 else -18 if st%2 else 0)+(4 if s in (1,4) else 0))
        if i==7:
            F=[((12,S,60),(13,S,40),(14,T1,74),(15,T2,78)),((10,T1,66),(12,T2,74),(14,S,60),(15,S,72)),((12,T1,70),(13,S,44),(14,T2,78)),((8,S,58),(10,S,64),(12,T2,76),(13,T3,70),(14,T4_,82)),((11,S,50),(12,S,66),(14,T1,74),(15,T2,80)),((8,S,54),(9,S,40),(10,S,62),(11,S,46),(12,T1,74),(13,T1,60),(14,T2,82),(15,T3,86))][s]
            for st,k,v in F: d.put(b,st,k,1,v)
    for n in d.n: n[1]=round(max(0,n[1]+HANDS.get(n[0],0)),4)
    return d
KEYS=[0]*8+[u for r,u in CALLS]+[-5]+[5,5,8,10,5,5,8,7]+[0,3,0,8,0,3,0,8]+[0,0,0,0,0,0,3,5]+[u for r,u in CLIMB]+[7,7]
def calm_bass():
    b=Part(131,.007,6,.014)
    A=[(0,'E1',3,12),(6,'G1',1,0),(7,'A1',3,4),(12,'E1',2,-4),(14,'D2',1,0),(15,'B1',1,-4)]; B=[(0,'E1',3,12),(6,'Bb1',1,4),(7,'A1',3,2),(12,'G1',3,-2)]
    for bar in range(BARS):
        s,i=divmod(bar,8); u=KEYS[bar]; u=u+12 if u<0 else u
        if s==2:
            o=p(LIFT[i][0])-12
            for st,q,l,v in ((0,o,3,10),(3,o,1,-14),(6,o+7,2,0),(10,o,2,-2),(14,o+7 if LIFT[i][1]!='7' else o+4,2,-2)): b.put(bar,st,q,l,94+v)
        elif s==3:
            for q,st,l in STOMP[i%4]: b.put(bar,st,p(q)-12,l*.95,98)
        else: b.line(bar,A if i%2==0 else B,96,u if u<8 else u-12)
    return b
def calm_guitar():
    """Muted chops, and the hook now and then, played with the thumb."""
    t=Part(141,.012,8,.016)
    for b in range(BARS):
        u=KEYS[b]; u=u+12 if u<-3 else u; c=[p('B2')+u,p('E3')+u,p('G3')+u] if b not in (15,46,47,23) else [p('B2'),p('D#3'),p('A3')]
        for st,v in (((4,0),(10,-34),(12,-4)) if b%2==0 else ((4,-2),(7,-34),(12,0))): t.put(b,st,c if v>-10 else c[1:],1. if v>-10 else .25,80+v)
    return t
def calm_twang():
    t=Part(161,.010,4,.014)
    def play(bar,notes,v,up=0):
        for st,q,l in notes:
            at=t.put(bar,st,p(q)-12+up,l,v)
            if l>=3: t.scoop(at,-150,.16); t.vibrato(at,l/4*.95,34,5.4,.3)
    for bar,m,u in ((4,UP,0),(5,DOWN,0),(12,UP,5),(13,DOWN,5),(27,UP,0),(36,UP,0),(37,DOWN,0),(45,UP,5)): play(bar,m,88,u)
    return t

def calm_chugs():
    """One guitar with its hand on the strings, where the groove needs a push."""
    g=Part(171,.009,6,.012)
    for i,(root,k) in enumerate(LIFT):
        for st in range(0,16,2): g.put(16+i,st,p(root),.85,(86 if st in (0,6) else 68)-(6 if st%4 else 0)+i)
    for i in range(4):
        for q,st,l in STOMP[i]: g.put(28+i,st,[p(q),p(q)+7] if l>=2 else p(q),l*.95,90)
    for i,q in ((44,'A2'),(45,'A2'),(46,'B2'),(47,'B2')):
        for st in range(0,16 if i<47 else 12,2): g.put(i,st,q,.85,(82 if st in (0,6) else 66)+3*(i-44))
    return g
def calm_room():
    d=calm_drums(); d.n=[[{T1:48,T2:48,T3:41,T4_:41}.get(n[0],n[0])]+n[1:] for n in d.n if n[0] in (K,S,T1,T2,T3,T4_)]; return d

RUST='pack://karoryfer.big-rusty-drums@1.0.0/Programs/'; VIRT='pack://versilian.virtuosity-drums@1.0.0/Programs/'
BLUE='pack://karoryfer.black-and-blue-basses@1.0.0/Programs/03-babyblue_all.sfz'
PARTS={
 'Kick':(RUST+'03-kick.sfz',only(K)),'Snare':(RUST+'04-snare.sfz',only(S,RIM,EDGE,STICK,FLAM)),'Second Snare':('recorded_frankensnare',lambda:drums(True)),'Toms':(RUST+'05-toms.sfz',only(T1,T2,T3,T4_)),
 'Hats':(RUST+'06-hihat.sfz',only(HAT,HATO,CHICK)),'Cymbals':(RUST+'07-cymbals.sfz',only(CRASH,CHOKE,CHINA,RIDE,BELL)),'Drum Room':(VIRT+'07-room-mic.sfz',only(K,S,T1,T2,T3,T4_,names={T1:48,T2:48,T3:41,T4_:41})),
 'Bass':(BLUE,bass),'Guitar Left':('recorded_metal_guitar',guitar),'Guitar Right':('recorded_metal_guitar',lambda:guitar(True)),'Spy Guitar':('recorded_clean_guitar',twang),'Lead Guitar':('recorded_lead_guitar',lead),'Chops':('recorded_clean_guitar',funk),
 'Trumpets':('recorded_trumpet_staccato',trumpets),'Trombones':('recorded_trombone_staccato',trombones),'Held Trumpet':('recorded_trumpet',horns),'Horns':('recorded_french_horns',big_horns),
 'Violins':('recorded_violin_spiccato',strings),'Cellos':('recorded_cello_spiccato',lambda:strings(True)),'String Section':('recorded_violin_section',section),'Low Strings':('recorded_cello_section',low_strings),'Tremolo':('recorded_violin_section_tremolo',shiver),'Timpani':('recorded_timpani',timpani),
 'Calm Drums':('recorded_rusty_drums',calm_drums),'Calm Bass':(BLUE,calm_bass),'Calm Guitar':('recorded_clean_guitar',calm_guitar),'Calm Twang':('recorded_clean_guitar',calm_twang),'Calm Chugs':('recorded_metal_guitar',calm_chugs),'Calm Room':(VIRT+'07-room-mic.sfz',calm_room)}
SECTIONS={'Riff':0,'Horns':8,'Tune':16,'Stomp':24,'Break':32,'Climb':40}
if __name__=='__main__':
    for k,(r,f) in PARTS.items():
        q=f(); n=q.n; print(f'{k:14}{r[-30:]:32}{len(n):5} notes, {min(x[0] for x in n)}..{max(x[0] for x in n)}, last beat {max(x[1]+x[2] for x in n):.1f}, bends {len(q.bend)}')
