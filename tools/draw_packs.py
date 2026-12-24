"""Draws the Grumble sprite packs. Usage: python3 draw.py OUT_DIR"""
import math, re, sys, os, tempfile, tomllib, zipfile
from PIL import Image, ImageDraw, ImageFilter, ImageChops, ImageFont
S=8; N=128; OUT=256           # draw at 1024, save at 256
GX,GY=64,84                   # body centre when standing; ground is y=118
INK=(38,34,46,255); TAU=math.tau
s,c=math.sin,math.cos

# name: (frames, fps, loops)
ANIMS={'idle':(8,6,1),'walk':(8,12,1),'climb':(8,10,1),'nap':(8,4,1),'fall':(4,12,1),
 'tumble':(8,16,1),'land':(4,8,0),'held':(6,8,1),'steal':(8,16,1),
 'bored':(8,5,1),'sleepy':(8,4,1),'angry':(6,12,1),'happy':(8,12,1),
 'sit':(8,5,1),'dance':(8,9,1),'cover':(4,8,1),
 'watch':(12,6,1),'game':(8,10,1),'laptop':(8,8,1),'juggle':(12,14,1),'eat':(6,7,1)}

def pose(a,i,n):
    p=_pose(a,i,n); p['front']=a not in('walk','climb','steal'); return p
def _pose(a,i,n):
    t=i/n; w=t*TAU
    # hands: from shoulder, in arm lengths. feet: x and lift, in leg lengths.
    p=dict(x=0,y=0,rot=0,lean=0,sq=0,hl=(-.35,.85),hr=(.35,.85),fl=(-.3,0),fr=(.3,0),
           eyes='open',mouth='frown',brow=1,ear=0,extra=[],lie=0,wide=0)
    if a=='idle':
        p.update(sq=.03*s(w),ear=.1*s(w),eyes='shut' if i==6 else 'open')
    elif a=='walk':
        p.update(y=-1.5*abs(s(w)),lean=3,ear=.25*s(2*w),hl=(-.55*c(w),.75),hr=(.55*c(w),.75),
          fl=(.55*c(w),.3*max(0,-s(w))),fr=(-.55*c(w),.3*max(0,s(w))))
    elif a=='climb':
        k=.22*s(w)
        p.update(x=8,lean=4,hl=(.93,-.2-k),hr=(.93,-.2+k),fl=(.75,.45-k),fr=(.75,.45+k),y=-2*abs(s(w)),mouth='grit',ear=.15*s(w))
    elif a=='nap':
        p.update(lie=1,sq=.05*s(w),eyes='shut',mouth='o' if i>4 else 'flat',brow=0,ear=-.5,extra=[('z',t),('z',(t+.5)%1)])
    elif a=='fall':
        p.update(eyes='wide',mouth='yell',brow=0,ear=.9+.2*s(w),hl=(-.85,-.4+.3*s(w)),hr=(.85,-.4-.3*s(w)),
          fl=(-.5,.25+.15*s(w)),fr=(.5,.25-.15*s(w)))
    elif a=='tumble':
        p.update(eyes='dizzy',mouth='yell',brow=0,ear=.3,hl=(-.9,-.1),hr=(.9,-.1),fl=(-.6,.2),fr=(.6,.2))
    elif a=='land':
        q=[.32,.2,.08,0][i]
        p.update(sq=-q,y=q*20,eyes='dizzy',mouth='grit',ear=-q*2,hl=(-.9,.3+q),hr=(.9,.3+q),fl=(-.7,0),fr=(.7,0),wide=1,extra=[('puff',i/4)])
    elif a=='held':
        p.update(y=-6,rot=9*s(w),eyes='open',mouth='yell' if i%3==0 else 'grit',brow=2,ear=.35,hl=(-.72,-.66),hr=(.72,-.66),
          fl=(-.25+.35*s(w),-.0),fr=(.25+.35*s(w+.6),0))
    elif a=='steal':
        p.update(y=-3*abs(s(w)),lean=6,eyes='happy',mouth='grin',brow=2,ear=.3*s(2*w)-.3,hl=(-.72,-.62),hr=(.85,-.5),
          fl=(.8*c(w),.5*max(0,-s(w))),fr=(-.8*c(w),.5*max(0,s(w))))
    elif a=='bored':
        p.update(eyes='half',mouth='flat',brow=0,lean=-2,ear=-.45,hr=(.35,.85),fr=(.4,.14 if i%4<2 else 0),
          extra=[('dots',i)])
    elif a=='sleepy':
        p.update(lean=4*s(w),sq=-.05+.03*s(w),eyes='shut' if i in(3,4,5) else 'half',mouth='yell' if i in(3,4,5) else 'flat',brow=0,ear=-.7,
          hr=(.75,-.5) if i in(3,4,5) else (.3,.9))
    elif a=='angry':
        p.update(x=1.5*(-1)**i,eyes='open',mouth='grit',brow=3,ear=.6,sq=.04*(-1)**i,hl=(-.6,.45),hr=(.6,.45),
          fl=(-.45,0),fr=(.45,.35 if i%3==1 else 0),extra=[('steam',t)],red=1)
    elif a=='happy':
        j=abs(s(w)); p.update(y=-16*j,sq=.1*j-.05,eyes='happy',mouth='grin',brow=0,ear=.8*c(w),hl=(-.8,-.5-.2*c(w)),hr=(.8,-.5+.2*c(w)),
          fl=(-.4,.25*j),fr=(.4,.25*j),extra=[('spark',t)])
    elif a=='sit':
        p.update(sit=1,sq=.03*s(w),eyes='shut' if i==5 else 'open',mouth='flat',ear=-.2+.15*s(w),hl=(-.55,.8),hr=(.55,.8),swing=s(w))
    elif a=='dance':
        k=s(w); p.update(x=3*k,lean=5*k,y=-3*abs(c(w)),eyes='happy',mouth='grin',brow=0,ear=.5*k,hl=(-.8,-.45*k),hr=(.8,.45*k),
          fl=(-.4,.25*max(0,k)),fr=(.4,.25*max(0,-k)),extra=[('note',t),('note',(t+.5)%1)],red=0)
    elif a=='cover':
        p.update(x=.8*(-1)**i,lean=0,sq=-.06,eyes='shut',mouth='grit',brow=3,ear=-.8,hl=(-.62,-.72),hr=(.62,-.72),fl=(-.35,0),fr=(.35,0),cover=1)
    elif a=='watch':      # popcorn: hand goes from the bucket to his mouth
        up=i%6 in(2,3); p.update(sit=1,sq=.02*s(w),eyes='wide' if i in(8,9) else 'open',mouth='o' if up else 'flat',brow=0,ear=.2*s(w),
          hl=(-.2,.8),hr=(.5,-.3) if up else (.75,.55),swing=s(w),extra=[('popcorn',i)])
    elif a=='game':
        k=(-1)**i; p.update(sit=1,x=.7*k,lean=2*s(w),sq=.03*s(2*w),eyes='open',mouth='grit' if i<5 else 'grin',brow=2,ear=.3*s(2*w),
          hl=(.3,.65),hr=(.65,.6),swing=s(w),extra=[('pad',i)])
    elif a=='laptop':
        p.update(sit=1,sq=.02*s(w),eyes='half' if i==6 else 'open',mouth='flat',brow=1,ear=-.1+.1*s(w),lean=3,
          hl=(.5,.7+.12*(i%2)),hr=(.85,.6+.12*((i+1)%2)),swing=0,extra=[('laptop',i)])
    elif a=='juggle':
        p.update(eyes='wide',mouth='o',brow=0,ear=.2*s(3*w),y=-1.5*abs(s(3*w)),hl=(-.85,.2+.2*s(3*w)),hr=(.85,.2-.2*s(3*w)),fl=(-.35,0),fr=(.35,0),extra=[('balls',t)])
    elif a=='eat':        # his hand is at his mouth, the app puts the snack there
        p.update(eat=1,sq=.05*(-1)**i,eyes='happy' if i%3 else 'open',mouth='o' if i%2 else 'grin',brow=0,ear=.25*(-1)**i,hl=(-.35,.8))
    return p

# Where the eating hand goes for each pack (from the shoulder, in arm lengths), and where that is in the picture.
EAT={'stickman':((.64,-.36),(16,-34)),'migood':((.3,-.3),(14,-13)),'template':((.3,-.3),(14,-13)),'grumble':((-.05,.23),(16,2)),'toast':((-.5,.7),(14,11)),'ghost':((-.12,.4),(15,-2))}
FAVORITE={'grumble':'cookie','migood':'pizza','stickman':'strawberry','toast':'noodles','ghost':'broccoli'}

class Cv:
    def __init__(z): z.im=Image.new('RGBA',(N*S,N*S)); z.d=ImageDraw.Draw(z.im); z.f=lambda q:q
    def line(z,pts,w,col,out=0):
        P=[z.f(q) for q in pts]; D=[]
        for a,b in zip(P,P[1:]):
            k=max(1,int(math.dist(a,b)*2)); D+=[(a[0]+(b[0]-a[0])*j/k,a[1]+(b[1]-a[1])*j/k) for j in range(k+1)]
        for ww,cc in ([(w+2*out,INK)] if out else [])+[(w,col)]:
            for x,y in D: z.d.ellipse([(x-ww/2)*S,(y-ww/2)*S,(x+ww/2)*S,(y+ww/2)*S],fill=cc)
    def poly(z,pts,col,out=0):
        P=[z.f(q) for q in pts]
        if out:
            g=z.f; z.f=lambda q:q; z.line(P+[P[0]],2*out,INK); z.f=g
        z.d.polygon([(x*S,y*S) for x,y in P],fill=col)
    def shade(z,pts,col,dx,dy):
        """Tint the edge of a shape on the side away from (dx,dy)."""
        P=[z.f(q) for q in pts]; a=Image.new('L',z.im.size); b=Image.new('L',z.im.size)
        ImageDraw.Draw(a).polygon([(x*S,y*S) for x,y in P],fill=255); ImageDraw.Draw(b).polygon([((x+dx)*S,(y+dy)*S) for x,y in P],fill=255)
        z.im.paste(col,(0,0),ImageChops.subtract(a,b)); z.d=ImageDraw.Draw(z.im)
    def ell(z,x,y,rx,ry,col,out=0): z.poly([(x+rx*c(k*TAU/60),y+ry*s(k*TAU/60)) for k in range(60)],col,out)

def crown(v,p,x,y):
    """Remember where a hat sits: the middle of its brim, and how far the head is tilted."""
    a,b=v.f((x,y)),v.f((x+1,y)); p['hat']=(a[0],a[1],math.degrees(math.atan2(b[1]-a[1],b[0]-a[0])))

def arc(x,y,rx,ry,a,b): return [(x+rx*c(math.radians(a+(b-a)*k/14)),y+ry*s(math.radians(a+(b-a)*k/14))) for k in range(15)]
def limb(a,b,L,bend):
    dx,dy=b[0]-a[0],b[1]-a[1]; d=math.hypot(dx,dy) or .01
    if d>L*.99: b=(a[0]+dx/d*L*.99,a[1]+dy/d*L*.99); d=L*.99; dx,dy=b[0]-a[0],b[1]-a[1]
    h=math.sqrt(max(0,(L/2)**2-(d/2)**2))*bend; m=((a[0]+b[0])/2-dy/d*h,(a[1]+b[1])/2+dx/d*h)
    return [tuple((1-u)**2*a[k]+2*u*(1-u)*(m[k]*1.6-(a[k]+b[k])*.3)+u*u*b[k] for k in(0,1)) for u in[j/12 for j in range(13)]]

def face(v,p,x,y,g,ink,gre):
    e=p['eyes']; ex=g*.95
    for sd in(-1,1):
        X=x+sd*ex; r=g*.62
        if e=='shut': v.line(arc(X,y-1,r*.8,r*.5,10,170),1.7,ink)
        elif e=='happy': v.line(arc(X,y+1.5,r*.8,r*.9,195,345),1.9,ink)
        elif e=='dizzy': v.line([(X-r*.6,y-r*.6),(X+r*.6,y+r*.6)],1.7,ink); v.line([(X-r*.6,y+r*.6),(X+r*.6,y-r*.6)],1.7,ink)
        else:
            big=1.2 if e=='wide' else 1
            if gre:
                R=r*big*(1.12 if sd<0 else .95)
                v.ell(X,y,R,R,p.get('eyec',(255,226,122,255)),1.1); v.ell(X+R*.25,y+R*.1,R*.42,R*.5,INK); v.ell(X+R*.12,y-R*.12,R*.15,R*.15,(255,255,255,255))
                if e=='half': v.poly([(X-R-.6,y-R-.6),(X+R+.6,y-R-.6),(X+R+.6,y),(X-R-.6,y)],p['skin']); v.line([(X-R,y),(X+R,y)],1.4,INK)
            else:
                if e=='half': v.line([(X-r*.7,y-.5),(X+r*.7,y-.5)],1.7,ink); v.ell(X+.6,y+1,r*.35,r*.4,ink)
                else: v.ell(X+.5,y,r*.42*big,r*.62*big,ink)
        b=p['brow']
        if b and e!='shut' or b>1:
            v.line([(X-sd*r*.95,y-r*1.0+b*.35),(X+sd*r*.95,y-r*1.25-b*.75)],2.0 if gre else 1.6,ink)
    m=p['mouth']; my=y+g*1.25; mx=x+.6; w=g*.75
    if m=='flat': v.line([(mx-w*.8,my),(mx+w*.8,my)],1.6,ink)
    elif m=='frown': v.line(arc(mx,my+w*.6,w,w*.7,200,340),1.7,ink)
    elif m=='o': v.ell(mx,my,1.8,2,ink)
    elif m=='yell': v.ell(mx,my+1,w*.75,w*.75,(120,40,52,255),1)
    elif m=='grit': v.poly([(mx-w,my-1.8),(mx+w,my-1.8),(mx+w,my+2.2),(mx-w,my+2.2)],(255,255,255,255),.9); [v.line([(mx+k*w*.5,my-1.8),(mx+k*w*.5,my+2.2)],.8,ink) for k in(-1,0,1)]
    elif m=='grin': v.poly(arc(mx,my-1.5,w*1.2,w*1.2,0,180),(120,40,52,255),1)
    if gre and m in('flat','frown','grin','o'):   # his one snaggle tooth
        tx=mx+w*.55; ty=my-.6 if m!='grin' else my-1.4; up=-1 if m!='grin' else 1
        v.poly([(tx-1.7,ty),(tx+1.7,ty),(tx+.2,ty+4*up)],(255,252,240,255),.7)

def stick_nap(v,p):
    b=p['sq']*30; v.f=lambda q:q
    v.line([(48,110),(80,114-b*.3)],4.2,INK); v.line(limb((80,114),(113,115),36,1),4.2,INK); v.line([(80,114),(110,115),(112,110)],4.2,INK)
    v.line([(52,111),(62,103-b),(72,112)],4.2,INK)
    v.ell(34,101,14.5,14.5,(255,255,255,255),3.4); face(v,p,35.5,100,6.2,INK,0); crown(v,p,34,90)

def stick(v,p):
    if p['lie']: return stick_nap(v,p)
    o=(GX+p['x'],GY+p['y']); rot=p['rot']; col=INK; W=4.2
    k=1+p['sq']
    ca,sa=c(math.radians(rot)),s(math.radians(rot))
    if p.get('sit'): o=(o[0],GY+29)
    v.f=lambda q:(o[0]+q[0]*ca-q[1]*sa,o[1]+q[0]*sa+q[1]*ca)
    l=p['lean']; g=34-(p['y'] if p['wide'] else 0); sh=(l*.8,-25*k); hip=(0,0)
    A,L=25,35
    fr=p['front']
    if p.get('sit'):
        o=(o[0],GY+29)
        for x in(-1,1): e=(x*9+p['swing']*1.5+12,3.2); v.line(limb(hip,e,24,-1),W,col); v.line([e,(e[0]+4,e[1]-1)],W,col)
    else:
     for f,b in((p['fl'],1 if fr else -1),(p['fr'],-1)): 
        q=(f[0]*L*.6,g-f[1]*L); v.line(limb(hip,q,L+1,b),W,col); v.line([q,(q[0]+4.5,q[1])],W,col)
    v.line(limb(sh,(sh[0]+p['hl'][0]*A,sh[1]+p['hl'][1]*A),A,-1 if fr and p['hl'][1]<0 else 1),W,col)
    v.line([hip,(l*.5,-15*k),(l,-31*k)],W,col)
    h=(l*1.4,-44*k); v.ell(h[0],h[1],14.5,14.5,(255,238,232,255) if p.get('red') else (255,255,255,255),3.4)
    face(v,p,h[0]+2.5,h[1]-1.5,6.2,INK,0); crown(v,p,h[0],h[1]-11)
    v.line(limb(sh,(sh[0]+p['hr'][0]*A,sh[1]+p['hr'][1]*A),A,(1 if p['hr'][1]<0 else -1) if fr else 1),W,col)

def gremlin(v,p):
    sk=(214,112,96,255) if p.get('red') else (92,150,146,255); p['skin']=sk
    dk=(168,78,70,255) if p.get('red') else (62,112,114,255); belly=(238,226,196,255); hot=(240,128,56,255)
    o=(GX+p['x'],GY+p['y']); ca,sa=c(math.radians(p['rot'])),s(math.radians(p['rot']))
    lie=p['lie']; sit=p.get('sit'); k=1+p['sq']-(.26 if lie else 0); wd=1/math.sqrt(k)
    if lie: o=(64,96)
    if sit: o=(64,92)
    v.f=lambda q:(o[0]+q[0]*ca-q[1]*sa,o[1]+q[0]*sa+q[1]*ca)
    l=p['lean']; g=(22 if lie else 34)-(p['y'] if p['wide'] else 0); O=1.7
    # tail
    sw=p['ear']*5
    T=[(-14*wd,14),(-26,18),(-34,8+sw),(-31,-3+sw)] if not lie else [(-18,12),(-32,18),(-40,14),(-36,8)]
    B=[tuple((1-u)**3*T[0][z]+3*u*(1-u)**2*T[1][z]+3*u*u*(1-u)*T[2][z]+u**3*T[3][z] for z in(0,1)) for u in[j/16 for j in range(17)]]
    v.line(B,4,sk,O); e=B[-1]; v.poly([(e[0]-5,e[1]+1),(e[0]-3,e[1]-9),(e[0],e[1]-5),(e[0]+4,e[1]-9),(e[0]+4,e[1]+2)],hot,O)
    A,L=22,19; shy=-3*k
    def leg(sd,f):
        a=(sd*9*wd,16*k); q=(a[0]+f[0]*16,g-3-f[1]*18)
        if sit: a=(sd*10,17); q=(sd*15+4,22+p['swing']*sd*.8)
        v.line([a,q],7,dk if sd<0 else sk,O); v.ell(q[0]+2.5,q[1]+.3,6.5,3.6,dk if sd<0 else sk,O)
    def arm(sd,h):
        a=(sd*17*wd+l*.4,shy); q=(a[0]+h[0]*A,a[1]+h[1]*A); P=limb(a,q,A,-1 if (sd<0)==(h[1]<0) else 1); v.line(P,5.5,dk if sd<0 else sk,O); b=P[-1]
        for dx,dy in((-2.4,1.5),(0,2.4),(2.4,1.5)):
            m=-1 if h[1]<0 else 1; v.line([b,(b[0]+dx,b[1]+dy*m)],2.6,dk if sd<0 else sk)
    if not lie:
        leg(-1,p['fl'])
        if not p.get('cover'): arm(-1,p['hl'])
    # ears: left stands up, right one has a floppy tip and a bite out of it
    top=-24*k; er=p['ear']
    v.poly([(-10*wd+l,top-8),(-27+l,top-15-er*9),(-44+l*.6,top-10-er*17),(-31+l*.6,top+2-er*4),(-17*wd+l,top+8)],sk,O)
    v.poly([(-16*wd+l,top-4),(-28+l,top-10-er*9),(-38+l*.6,top-8-er*14),(-28+l,top-1-er*4),(-18*wd+l,top+3)],(232,160,140,255))
    v.poly([(10*wd+l,top-8),(26+l,top-17-er*9),(38+l*.6,top-11-er*13),(43+l*.6,top+4-er*5),(35+l*.6,top-1-er*8),(31+l*.6,top+2-er*6),(28+l*.6,top-2-er*5),(25+l*.6,top+3-er*3),(17*wd+l,top+8)],sk,O)
    v.poly([(16*wd+l,top-4),(27+l,top-11-er*9),(34+l*.6,top-7-er*10),(26+l*.6,top-2-er*4),(18*wd+l,top+3)],(232,160,140,255))
    # hair tuft
    v.poly([(-7+l,top-9),(-9+l*1.6,top-19-er*2),(-2+l*1.3,top-14),(2+l*1.8,top-23-er*2),(5+l*1.2,top-14),(11+l*1.6,top-17),(8+l,top-8)],hot,O)
    # pear body
    pts=[]
    for j in range(72):
        a=j*TAU/72; y=s(a); r=21+3.5*y; pts.append((r*wd*c(a)*(1 if abs(c(a))>.0 else 1)+l*(.5-.5*y),(y*30-6)*k*1.0+(0)))
    v.poly(pts,sk,O); v.shade(pts,dk,4,-3); v.shade(pts,(128,184,176,255) if not p.get('red') else (232,142,122,255),-2.2,2.2); v.ell(2+l*.1,11*k,14*wd,10.5*k,belly)
    for sd in(-1,1): v.ell(l*.9+3+sd*14.5,-7*k,3.4,2,(232,140,124,255))
    for q in((-13,-20),(-16,-15),(-11,-15)): v.ell(q[0]+l*.8,(q[1]-8)*k,1.1,1.1,dk)
    if not lie: leg(1,p['fr'])
    face(v,p,l*.9+3,-16*k,8.6,INK,1); crown(v,p,l,-32*k)
    if lie: v.ell(-9,20,6,3.4,sk,O); v.ell(13,20,6,3.4,sk,O)
    else:
        arm(1,p['hr'])
        if p.get('cover'): arm(-1,p['hl'])

# ---- three more: a chibi Migood (cat ears, headphones), a burnt toast, a ghost ----
def rig(v,p,stand=0):
    rot=p['rot']; o=(GX+p['x'],GY+p['y']); 
    if p.get('sit'): o=(o[0],GY+stand)
    ca,sa=c(math.radians(rot)),s(math.radians(rot))
    v.f=lambda q:(o[0]+q[0]*ca-q[1]*sa,o[1]+q[0]*sa+q[1]*ca)
def arm_b(sd,h,front): 
    if front: return (1 if sd<0 else -1)*(-1 if h[1]<0 else 1)
    return 1

def migood(v,p):
    HAIR=(44,40,48,255); SH=(74,68,82,255); SKIN=(250,206,150,255) if not p.get('red') else (246,160,128,255); SHD=(230,176,122,255) if not p.get('red') else (222,124,100,255)
    TOP=(66,64,72,255); TOPD=(48,46,54,255); PANT=(160,54,48,255); PANTD=(126,40,38,255); PINK=(248,132,190,255); PH=(52,64,84,255); PHB=(86,124,168,255)
    O=1.6; l=p['lean']; k=1+p['sq']; lie=p['lie']
    rig(v,p,14)
    if lie: v.f=lambda q:q
    g=34-(p['y'] if p['wide'] else 0); fr=p['front']; sit=p.get('sit')
    def leg(f,sd):
        a=(sd*4.5,12*k)
        if sit: q=(sd*7+13+p['swing']*sd,17.5); 
        else: q=(a[0]+f[0]*22,g-3-f[1]*20)
        P=limb(a,q,21,(1 if sd<0 else -1) if fr else -1); col=PANT if sd>0 else PANTD
        v.line(P,7.4,col,O); v.ell(P[-1][0]+2.2,P[-1][1]+.6,5.6,3.4,col,O)
    def arm(h,sd):
        a=(sd*8+l*.5,-6*k); q=(a[0]+h[0]*18,a[1]+h[1]*18); P=limb(a,q,18,arm_b(sd,h,fr)); col=TOP if sd>0 else TOPD
        v.line(P,5.8,col,O); v.ell(*P[-1],3.9,3.9,SKIN if sd>0 else SHD,O)
    def head(x,y,tilt=0):
        e=p['ear']; R=21
        for sd in(-1,1):   # cat ears
            T=(x+sd*(17+2*e*sd*0),y-31-e*4); v.poly([(x+sd*5,y-17),(T[0]+sd*(1-e*1.5),T[1]+4),(x+sd*20,y-9)],HAIR,O); v.poly([(x+sd*9.5,y-18),(T[0]+sd*(-.5-e*1.5),T[1]+9),(x+sd*17,y-12)],PINK)
        H=[(x+R*1.04*c(q*TAU/60),y+R*.96*s(q*TAU/60)) for q in range(60)]; v.poly(H,HAIR,O)
        F=[(x+1.5+R*.9*c(q*TAU/60)*(1-.12*max(0,s(q*TAU/60))),y+3+R*.86*s(q*TAU/60)) for q in range(60)]; v.poly(F,SKIN); v.shade(F,SHD,2.6,-2.2)
        v.line(F[0:31],1.6,INK)
        v.poly([(x-R*.98,y+7),(x-R*1.0,y-7),(x-13,y-18),(x+3,y-20.5),(x+16,y-15),(x+R*1.02,y-3),(x+R*.98,y+8),(x+17.5,y+3),(x+16,y-5),(x+9,y-9.5),(x+6.5,y-4),(x+3,y-9.5),(x-6,y-6.5),(x-13,y-2.5),(x-16,y+3)],HAIR)
        v.line([(x-10,y-14),(x-2,y-17),(x+5,y-16.5)],2,SH)
        for sd in(-1,1): v.ell(x+2+sd*13,y+9.5,3.2,1.9,(244,150,124,255))
        q=dict(p); face(v,q,x+2.5,y+2.8,7.4,INK,0); crown(v,p,x,y-17)
        if p['mouth'] in('flat','frown','grin'): v.poly([(x+5.6,y+11.4),(x+8.6,y+11.2),(x+7,y+14.2)],(255,255,255,255),.6)
    def phones(x,y):
        for sd in(-1,1): v.ell(x+sd*13.5,y,8.2,6.6,PH,O); v.ell(x+sd*15,y-.4,4.9,4.5,PHB,.7); v.line([(x+sd*15-1.6,y-2),(x+sd*15+.2,y-2.8)],1.2,(190,214,240,255))
    if lie:
        b=p['sq']*30; v.line([(92,110),(108,112),(114,106)],3.4,HAIR,1.2)
        v.line([(66,111),(92,112)],8,PANT,O); v.ell(94,112,5,4,PANT,O); v.ell(58,108-b*.4,14,9+b*.4,TOP,O); phones(42,107); head(36,93); v.line([(58,108),(68,112)],5.4,TOP,O); v.ell(70,112.5,3.6,3.6,SKIN,O); return
    sw=p['ear']*5; T=[(-5,13*k),(-16,17),(-24,10+sw),(-22,0+sw)] ; v.line([tuple((1-u)**3*T[0][z]+3*u*(1-u)**2*T[1][z]+3*u*u*(1-u)*T[2][z]+u**3*T[3][z] for z in(0,1)) for u in[j/14 for j in range(15)]],3.4,HAIR,1.3)
    leg(p['fl'],-1)
    if not p.get('cover'): arm(p['hl'],-1)
    B=[(-8.5+l*.5,-9*k),(8.5+l*.5,-9*k),(10,15*k),(-10,15*k)]; v.poly(B,TOP,O); v.shade(B,TOPD,3,-1); v.poly([(-10,11*k),(10,11*k),(10,16*k),(-10,16*k)],PANT)
    leg(p['fr'],1); hx,hy=l*1.3,-29*k
    phones(l*.7,-9*k); up=p['hr'][1]<0 and not p.get('eat')
    if up: arm(p['hr'],1)
    head(hx,hy)
    if not up or p.get('cover'): arm(p['hr'],1)
    if p.get('cover'): arm(p['hl'],-1)

def toast(v,p):
    CR=(122,70,38,255); BR=(236,186,116,255) if not p.get('red') else (240,140,104,255); DK=(204,146,82,255) if not p.get('red') else (212,102,76,255); BURN=(96,62,46,255)
    O=1.7; l=p['lean']; k=1+p['sq']; lie=p['lie']; rig(v,p,10); g=34-(p['y'] if p['wide'] else 0); sit=p.get('sit'); fr=p['front']
    if lie: v.f=lambda q:(64+q[0],97+q[1]); k*=.86; g=21
    def leg(f,sd):
        a=(sd*10,16*k); q=(a[0]+f[0]*18,g-1.6-f[1]*16)
        if sit: q=(sd*10+14+p['swing']*sd,22)
        if lie: q=(sd*10+9,19.5)
        P=limb(a,q,17,-1); v.line(P,3.8,INK); e=P[-1]; v.ell(e[0]+2.6,e[1],4.8,2.9,(206,60,56,255),1.3)
    def arm(h,sd):
        a=(sd*24+l*.3,-2*k); q=(a[0]+h[0]*19*(1 if abs(h[0])>.5 else .9),a[1]+h[1]*19); v.line(limb(a,q,19,arm_b(sd,h,fr)),3.8,INK); 
    ln=lambda y:l*(.5-.5*y/24)
    def slab(m,dx=0):
        P=[]
        for a0,b0 in((180,360),):   # two top bumps, then a square bottom
            P+=arc(-11,-19,13.5-m,11-m,165,300)+arc(11,-19,13.5-m,11-m,240,375)
        P+=[(23-m,-13),(22-m,18-m),(18-m,21-m),(-18+m,21-m),(-22+m,18-m),(-23+m,-13)]
        return [(x+dx+ln(y),y*k) for x,y in P]
    leg(p['fl'],-1)
    if not p.get('cover'): arm(p['hl'],-1)
    v.poly(slab(0,-3),CR,O); v.poly(slab(0),CR,O); v.poly(slab(3.4),BR); v.shade(slab(3.4),DK,2.6,-2.2)
    for x,y,rr in((-14,-22,4.5),(-8,-24,3.6),(14,14,4.2),(10,17,3),(-15,12,2)): v.ell(x+ln(y),y*k,rr,rr*.75,BURN)
    b=p['ear']; v.poly([(l-6,-25*k),(l+5,-27*k),(l+7,-20*k),(l+1.5,-16*k+b),(l-5,-19*k)],(255,226,96,255),1.3); v.line([(l-2,-24*k),(l+2,-24.6*k)],1.4,(255,250,210,255))
    for sd in(-1,1): v.ell(l*.7+2+sd*13.5,3*k,3,1.8,(226,120,88,255))
    face(v,p,l*.7+2,-5*k,8,INK,0); crown(v,p,l,-26*k); leg(p['fr'],1)
    if lie: return
    arm(p['hr'],1)
    if p.get('cover'): arm(p['hl'],-1)

def ghost(v,p):
    W=(236,232,252,255) if not p.get('red') else (252,176,164,255); D=(196,188,232,255) if not p.get('red') else (230,132,124,255); HOT=(142,112,220,255)
    O=1.7; l=p['lean']; k=1+p['sq']; lie=p['lie']; rig(v,p,12); fl=p['fl'][0]*4
    if lie: v.f=lambda q:(64+q[0],96+q[1]); k*=.72
    bob=0 if p['wide'] or lie or p.get('sit') else -3+1.5*s(p['ear']*3)
    def arm(h,sd):
        a=(sd*17+l*.4,-4*k+bob); q=(a[0]+h[0]*17,a[1]+h[1]*17); P=limb(a,q,17,arm_b(sd,h,1)); v.line(P,6.6,W if sd>0 else D,O)
    if not lie and not p.get('cover'): arm(p['hl'],-1)
    P=[]
    for q in range(31):
        a=math.pi+q/30*math.pi; P.append((22*c(a)+l,(-12+24*s(a))*k+bob))
    bot=22 if lie or p.get('sit') else 27
    for q in range(25):
        u=q/24; P.append((25-50*u+(-l*.8 if not lie else 0)*1.0,(bot/k*1.0 if lie else bot)*k-(3.6*abs(s(u*math.pi*4+fl))) +bob))
    v.poly(P,W,O); v.shade(P,D,4.5,-2.5)
    v.poly([(l-4,-34*k+bob),(l+2,-46*k+bob-p['ear']*3),(l+4,-39*k+bob),(l+10,-43*k+bob),(l+7,-33*k+bob)],HOT,1.4)
    for sd in(-1,1): v.ell(l*.9+3+sd*13,-7*k+bob,3.2,1.9,(240,150,190,255))
    face(v,p,l*.9+3,-15*k+bob,8,INK,0); crown(v,p,l,-32*k+bob)
    if p['mouth'] in('flat','frown','grin'): x=l*.9+7.4; y=-5.4*k+bob; v.poly([(x-1.6,y),(x+1.6,y),(x,y+3.4)],(255,255,255,255),.7)
    if lie: return
    arm(p['hr'],1)
    if p.get('cover'): arm(p['hl'],-1)

def dummy(v,p):
    # The template guy. His left side is blue and his right side is orange, so you can always tell them apart.
    G=(222,226,234,255) if not p.get('red') else (248,176,160,255); D=(178,186,202,255) if not p.get('red') else (222,128,112,255); BLUE=(104,160,236,255); ORG=(248,164,84,255)
    O=1.6; l=p['lean']; k=1+p['sq']; lie=p['lie']; rig(v,p,14); g=34-(p['y'] if p['wide'] else 0); fr=p['front']; sit=p.get('sit')
    if lie: v.f=lambda q:q
    def leg(f,sd):
        a=(sd*4.5,12*k); q=(sd*7+13+p['swing']*sd,17.5) if sit else (a[0]+f[0]*22,g-3-f[1]*20)
        P=limb(a,q,21,(1 if sd<0 else -1) if fr else -1); col=ORG if sd>0 else BLUE; v.line(P,7.4,col,O); v.ell(P[-1][0]+2.2,P[-1][1]+.6,5.6,3.4,col,O)
    def arm(h,sd):
        a=(sd*8+l*.5,-6*k); P=limb(a,(a[0]+h[0]*18,a[1]+h[1]*18),18,arm_b(sd,h,fr)); col=ORG if sd>0 else BLUE; v.line(P,5.8,col,O); v.ell(*P[-1],3.9,3.9,col,O)
    def head(x,y):
        H=[(x+21*c(q*TAU/60),y+20*s(q*TAU/60)) for q in range(60)]; v.poly(H,G,O); v.shade(H,D,3,-2.6); face(v,dict(p),x+2.5,y+2,7.4,INK,0); crown(v,p,x,y-16)
    if lie:
        b=p['sq']*30; v.line([(66,111),(92,112)],8,ORG,O); v.ell(94,112,5,4,ORG,O); v.ell(58,108-b*.4,14,9+b*.4,G,O); head(36,93); v.line([(58,108),(68,112)],5.4,ORG,O); return
    leg(p['fl'],-1)
    if not p.get('cover'): arm(p['hl'],-1)
    B=[(-8.5+l*.5,-9*k),(8.5+l*.5,-9*k),(10,16*k),(-10,16*k)]; v.poly(B,G,O); v.shade(B,D,3,-1); leg(p['fr'],1)
    up=p['hr'][1]<0 and not p.get('eat')
    if up: arm(p['hr'],1)
    head(l*1.3,-27*k)
    if not up or p.get('cover'): arm(p['hr'],1)
    if p.get('cover'): arm(p['hl'],-1)

PACKS={'grumble':(gremlin,'Grumble',1),'migood':(migood,'Migood',0),'stickman':(stick,'Sticky',0),'toast':(toast,'Burnt Toast',1),'ghost':(ghost,'Wisp',1)}
TEMPLATE={'template':(dummy,'Template Guy',0)}

def extras(v,p,g):
    v.f=lambda q:q
    for k,t in p['extra']:
        if k=='z':
            z=2.5+3.5*t; x,y=(38 if not g else 86)+10*t*(1 if g else -1)+3*s(t*9),72-36*t
            v.line([(x-z,y-z),(x+z,y-z),(x-z,y+z),(x+z,y+z)],2.2,(96,110,200,255))
        elif k=='popcorn':
            v.poly([(76,97),(98,97),(95,117),(79,117)],(250,246,238,255),1.5)
            for x in(79.5,86,92.5): v.poly([(x-1.6,97.8),(x+1.6,97.8),(x+1.3-(x-87)*.12,116.4),(x-1.3-(x-87)*.12,116.4)],(222,70,62,255))
            for x,y in((79,95),(84,92.5),(90,93),(95,95.5),(87,95.5)): v.ell(x,y,3.2,2.8,(255,240,190,255),1)
            if t%6 in(1,2): v.ell(88+3*(t%6),86-6*(t%6),2.4,2.1,(255,240,190,255),1)
        elif k=='pad':
            y=99+(t%2)*.8; v.ell(78,y+3,5,5.5,(70,74,96,255),1.4); v.ell(98,y+3,5,5.5,(70,74,96,255),1.4); v.poly([(77,y-4),(99,y-4),(100,y+3),(76,y+3)],(70,74,96,255)); v.line([(77,y-4.6),(99,y-4.6)],1.4,INK)
            v.line([(79,y),(84,y)],1.6,(235,235,245,255)); v.line([(81.5,y-2.5),(81.5,y+2.5)],1.6,(235,235,245,255))
            v.ell(93,y+1.4,1.5,1.5,(90,200,120,255) if t%4<2 else (250,250,250,255)); v.ell(96.5,y-1.4,1.5,1.5,(238,88,80,255) if t%4>1 else (250,250,250,255))
        elif k=='laptop':
            v.poly([(80,113),(104,113),(107,118),(77,118)],(176,182,200,255),1.4); v.poly([(102,113),(110,94),(114,95),(106,114)],(120,126,150,255),1.4)
            v.line([(100.6,111.5),(107.6,95)],1.8,(120,220,255,255) if t%4 else (190,240,255,255))
            for j in range(3): v.line([(83+6*j+(t%2),115.4),(86+6*j+(t%2),115.4)],1.3,INK)
        elif k=='balls':
            for j,col in enumerate(((238,88,80,255),(250,196,60,255),(96,160,240,255))):
                u=(t+j/3)%1*2; f=u%1; d=1 if u<1 else -1; v.ell(64+d*(f*56-28),80-4*f*(1-f)*62,4.4,4.4,col,1.4)
        elif k=='note':
            sd=1 if (p['extra'].index((k,t))) else -1; x,y=64+sd*(44+4*s(t*TAU)),66-38*t; col=(150,96,214,255)
            v.ell(x,y,3.4,2.7,col); v.line([(x+2.8,y),(x+2.8,y-10),(x+7,y-7.5)],1.8,col)
        elif k=='dots':
            for j in range(t//2%4): v.ell(92+7*j,(24 if g else 26),2.1,2.1,INK)
        elif k=='steam':
            for sd in(-1,1): v.line(arc(64+sd*(24+8*t),(34 if not g else 32)-8*t,4,4,0,300),2,(214,72,60,255))
        elif k=='spark':
            for j in range(3):
                x,y=[(22,44),(106,38),(98,86)][j]; r=2+3*abs(s((t+j/3)*TAU/2)); v.line([(x-r,y),(x+r,y)],1.8,(240,176,40,255)); v.line([(x,y-r),(x,y+r)],1.8,(240,176,40,255))
        elif k=='puff':
            for sd in(-1,1): v.ell(64+sd*(30+22*t),115-4*t,5*(1-t)+1,4*(1-t)+1,(196,190,184,255))

def paint(kind,a,i):
    p=pose(a,i,ANIMS[a][0]); v=Cv()
    if a=='eat': p['hr']=EAT[kind][0]
    fn,_,g=(PACKS|TEMPLATE)[kind]; fn(v,p); return v,p,g
def heads(job):
    """The `hat` line for one move: [from the left, from the top, tilt] for every picture."""
    kind,a=job; k=OUT/N; H=[paint(kind,a,i)[1]['hat'] for i in range(ANIMS[a][0])]
    return 'hat = ['+', '.join(f'[{x*k:.0f}, {y*k:.0f}, {round(d)}]' for x,y,d in H)+']'

def frame(kind,a,i):
    v,p,g=paint(kind,a,i); extras(v,p,g)
    im=v.im.resize((OUT,OUT),Image.LANCZOS)
    al=im.getchannel('A').filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(.7))   # light edge, so he shows on dark screens
    h=Image.new('RGBA',im.size,(255,255,255,0)); h.putalpha(al); h.alpha_composite(im)
    return h.quantize(128,method=Image.Quantize.FASTOCTREE,dither=Image.Dither.NONE)

# ---- snacks: 40 units wide, each with 0, 1 or 2 bites taken out ----
def snack(food,bites):
    v=Cv(); O=1.7
    if food=='cookie':
        v.ell(64,64,14,13.4,(214,150,88,255),O); v.shade([(64+14*c(k*TAU/40),64+13.4*s(k*TAU/40)) for k in range(40)],(184,118,62,255),2.4,-2.4)
        for x,y in((58,58),(68,56),(72,65),(62,68),(55,66),(68,73)): v.ell(x,y,2.3,2.1,(92,54,40,255))
    elif food=='pizza':
        T=[(50,55),(80,55),(65,80)]; v.poly(T,(250,204,92,255),O); v.line([(50,54),(80,54)],5.5,(206,134,66,255),O)
        for x,y in((58,61),(70,62),(65,70)): v.ell(x,y,3,2.8,(214,72,58,255),.6)
        v.line([(60,66),(60,69)],2.2,(250,204,92,255),.8)
    elif food=='noodles':
        for k in range(4 if not bites else 3-bites): v.line(arc(57+k*5,58,4.5,4 if not bites else 3,180,360),2.2,(250,214,120,255),.8)
        v.line([(71,47),(65,59)],1.8,(150,92,56,255),.7); v.line([(76,48),(69,59)],1.8,(150,92,56,255),.7)
        v.poly([(48,59),(80,59),(76,71),(71,76),(57,76),(52,71)],(214,70,62,255),O); v.line([(51.5,64.5),(76.5,64.5)],2,(255,240,220,255))
    elif food=='strawberry':
        P=[(64+13*c(q)*(1-.35*max(0,s(q))),65+14*s(q)) for q in [k*TAU/50 for k in range(50)]]; v.poly(P,(226,58,68,255),O); v.shade(P,(184,36,54,255),2.6,-2.2)
        for x,y in((58,62),(66,60),(71,66),(61,69),(67,73)): v.ell(x,y,.9,1.3,(255,226,140,255))
        v.poly([(54,54),(60,55),(64,48),(68,55),(74,54),(69,60),(64,57.5),(59,60)],(94,170,84,255),1.3)
    elif food=='broccoli':
        v.line([(64,66),(64,77)],8,(176,208,120,255),O); v.line([(64,68),(56,62)],4,(176,208,120,255),O); v.line([(64,68),(72,62)],4,(176,208,120,255),O)
        for x,y,r in((54,59,6.6),(74,59,6.6),(59,53,6.8),(69,53,6.8),(64,59,7)): v.ell(x,y,r,r,(74,146,72,255),O)
        for x,y in((58,51),(68,51),(53,58),(73,58),(63,57)): v.ell(x,y,2.2,1.7,(116,186,98,255))
    im=v.im
    if bites and food!='noodles':
        solid=im.getchannel('A'); hole=Image.new('L',im.size); rim=Image.new('L',im.size); dh,dr=ImageDraw.Draw(hole),ImageDraw.Draw(rim)
        spots=[(48,53,5.5),(50,61,5.5),(56,48,5.5)]+([(58,58,7),(62,50,6),(54,68,7),(62,64,5),(68,46,5)] if bites>1 else [])
        for x,y,r in spots:
            for d,q in((dh,r),(dr,r+1.7)): d.ellipse([(x-q)*S,(y-q)*S,(x+q)*S,(y+q)*S],fill=255)
        ink=Image.new('RGBA',im.size,INK); ink.putalpha(ImageChops.multiply(rim,solid)); im=Image.alpha_composite(im,ink); im.putalpha(ImageChops.subtract(im.getchannel('A'),hole))
    low=dict(cookie=79.5,pizza=82.2,noodles=78,strawberry=80,broccoli=82.8)[food]+1      # his snacks stand on the very bottom
    im=im.crop((44*S,int((low-40)*S),84*S,int((low-40)*S)+40*S)).resize((160,160),Image.LANCZOS)
    al=im.getchannel('A').filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(.7)); h=Image.new('RGBA',im.size,(255,255,255,0)); h.putalpha(al); h.alpha_composite(im); return h
FOODS=['cookie','pizza','noodles','strawberry','broccoli']

# ---- hats: 40 units wide, 40 tall. The middle of the brim is 32 down, and that spot sits on his head ----
def hat(name):
    v=Cv(); O=1.7
    if name=='party':
        T=[(54.5,71),(73.5,71),(65,46)]; v.poly(T,(250,196,60,255),O)
        for a,b,col in((.12,.32,(238,88,140,255)),(.5,.7,(96,170,240,255))):
            at=lambda q,u:(q[0]+(65-q[0])*u,q[1]+(46-q[1])*u); v.poly([at((54.5,71),a),at((73.5,71),a+.1),at((73.5,71),b+.1),at((54.5,71),b)],col)
        v.shade(T,(222,150,40,255),2,-1); v.line(arc(64,70.5,9.5,2.6,0,180),2.4,(255,255,255,255),.9); v.ell(65,45.5,3.6,3.5,(238,88,140,255),O)
    elif name=='santa':
        P=[(54,70),(56,59),(62,51),(70,49),(78,54),(81,61),(77,62),(73,58),(74,70)]; v.poly(P,(214,52,56,255),O); v.shade(P,(168,34,46,255),2.4,-1.6)
        v.line([(71,57),(73.4,60)],1.3,(168,34,46,255)); v.line([(54.5,71),(73.5,71)],6.4,(250,250,252,255),O); v.line([(55,73),(73,73)],1.8,(214,220,234,255)); v.ell(79.4,63,3.9,3.8,(250,250,252,255),O)
    elif name=='crown':
        P=[(54,73),(52,56),(58.5,62.5),(64,53),(69.5,62.5),(76,56),(74,73)]; v.poly(P,(250,200,64,255),O); v.shade(P,(218,154,40,255),2,-1.4)
        v.line([(56,70),(72,70)],1.6,(255,236,160,255))
        for x,y,col in((52,55.4,(238,88,80,255)),(64,52,(96,170,240,255)),(76,55.4,(238,88,80,255))): v.ell(x,y,2.1,2.1,col,1.2)
        v.ell(64,66,2.2,2.6,(172,92,220,255),.9)
    elif name=='tophat':
        P=[(56,71),(54.6,50),(73.4,50),(72,71)]; v.poly(P,(66,60,82,255),O); v.shade(P,(46,40,60,255),2.6,-1); v.poly([(55.8,63.6),(72.2,63.6),(72,69.4),(56,69.4)],(200,58,72,255))
        v.ell(64,71.6,14,2.7,(66,60,82,255),O); v.line([(58.4,53),(58.8,60)],1.7,(112,104,132,255))
    elif name=='wizard':
        P=[(54.5,71),(59,58),(62,49),(71,44.5),(75.5,49),(69.5,51),(70,59),(73.5,71)]; v.poly(P,(92,74,190,255),O); v.shade(P,(66,50,148,255),2.6,-1.4); v.line(arc(64,67.6,9.4,2.4,5,175),2.6,(250,200,64,255))
        for x,y,q in((63,60,2.8),(68,55,1.7),(68.6,63.6,1.6)): v.poly([(x+(q if j%2==0 else q*.42)*s(j*TAU/10),y-(q if j%2==0 else q*.42)*c(j*TAU/10)) for j in range(10)],(255,232,130,255))
        v.ell(64,72,16,3,(92,74,190,255),O); v.line(arc(64,71.4,13.5,2,200,250),1.2,(140,124,226,255))
    elif name=='propeller':
        D=[(64+11*c(math.radians(q)),71.5+15.5*s(math.radians(q))) for q in range(180,361,6)]; v.poly(D,(90,190,120,255),O)
        v.poly([(64,71.5)]+[(64+11*c(math.radians(q)),71.5+15.5*s(math.radians(q))) for q in range(180,241,6)],(238,88,80,255)); v.poly([(64,71.5)]+[(64+11*c(math.radians(q)),71.5+15.5*s(math.radians(q))) for q in range(300,361,6)],(96,170,240,255))
        v.line([(54,72),(74,72)],2.6,(250,196,60,255),1); v.line([(64,56),(64,50)],1.8,INK)
        for sd,col in((-1,(238,88,80,255)),(1,(250,196,60,255))): v.ell(64+sd*6.6,49.6-sd*.7,6.2,2.3,col,1.3)
        v.ell(64,49.8,1.8,1.8,(250,250,252,255),1)
    im=v.im.crop((44*S,40*S,84*S,80*S)).resize((160,160),Image.LANCZOS)
    al=im.getchannel('A').filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(.7)); h=Image.new('RGBA',im.size,(255,255,255,0)); h.putalpha(al); h.alpha_composite(im); return h
HATS=['santa','party','crown','tophat','wizard','propeller']
HAT_SIZE={'stickman':80,'migood':80,'template':84,'grumble':84,'toast':84,'ghost':84}

def guide(where):
    """One picture with every move, its name, and the lines that matter."""
    font=ImageFont.load_default(26); small=ImageFont.load_default(17); W,H=270,320; g=Image.new('RGB',(W*7,H*3+70),(250,248,240)); d=ImageDraw.Draw(g)
    d.text((14,16),'Template Guy: every move he can do',INK,font)
    d.text((620,22),'red line = feet (238 down)     blue line = wall (190 across)     he always faces RIGHT     blue = left side, orange = right side',(90,86,100),small)
    for j,(a,(n,_,_)) in enumerate(ANIMS.items()):
        x,y=j%7*W+7,j//7*H+66; d.rectangle([x,y,x+255,y+255],fill=(255,255,255),outline=(200,196,188))
        if a=='climb': d.line([(x+190,y),(x+190,y+255)],(70,120,220),2)
        im=Image.open(f'{where}/{a}_{n//3+1}.png').convert('RGBA'); g.paste(im,(x,y),im); d.line([(x,y+238),(x+255,y+238)],(222,70,62),2)
        d.text((x+4,y+258),a,INK,font); d.text((x+4,y+288),f'{n} pictures',(120,116,130),small)
    g.quantize(128).save(f'{where}/GUIDE.png')

def template(pool,root):
    """docs/template-guy.zip: a plain guy to draw over, with a settings file full of comments."""
    here=os.path.join(root,'tools','template'); info=tomllib.load(open(f'{here}/pack.toml','rb'))
    assert {a:(m['frames'],m['fps'],m.get('loop',True)) for a,m in info['moves'].items()}=={a:(n,f,bool(lp)) for a,(n,f,lp) in ANIMS.items()}, 'tools/template/pack.toml does not match the pictures'
    with tempfile.TemporaryDirectory() as tmp:
        d=f'{tmp}/template'; os.makedirs(d); pool.map(one,[('template',a,tmp) for a in ANIMS]); guide(d)
        with zipfile.ZipFile(os.path.join(root,'docs','template-guy.zip'),'w',zipfile.ZIP_DEFLATED) as z:
            for src in sorted(os.listdir(here)):
                data=open(f'{here}/{src}','rb').read()
                if src=='pack.toml':      # the hat numbers are worked out here, so they always match the pictures
                    text=data.decode()
                    for a,line in zip(ANIMS,pool.map(heads,[('template',a) for a in ANIMS])): text=re.sub(rf'(?m)^(\[moves\.{a}\]\n(?:\w.*\n)*)',lambda m:m[1]+line+'\n',text)
                    assert all('hat' in m for m in tomllib.loads(text)['moves'].values()); data=text.encode()
                put(z,src,data)
            for src in sorted(os.listdir(d)): put(z,src,open(f'{d}/{src}','rb').read())
def put(z,name,data):         # no folder inside: Windows makes one when you extract it. A fixed date, so the zip only changes when something in it does
    i=zipfile.ZipInfo(name,(2026,1,1,0,0,0)); i.compress_type=zipfile.ZIP_DEFLATED; i.external_attr=0o644<<16; z.writestr(i,data)

def one(job):
    kind,a,out=job
    for i in range(ANIMS[a][0]): frame(kind,a,i).save(f'{out}/{kind}/{a}_{i+1}.png')

if __name__=='__main__':
    from multiprocessing import Pool
    out=sys.argv[1]
    d=os.path.join(out,'..','ui','snacks'); os.makedirs(d,exist_ok=True)
    for f in FOODS:
        for b in range(3): snack(f,b).save(f'{d}/{f}_{b}.png')
    d=os.path.join(out,'..','ui','hats'); os.makedirs(d,exist_ok=True)
    for h in HATS: hat(h).save(f'{d}/{h}.png')
    pool=Pool(); hats=dict(zip([(k,a) for k in PACKS for a in ANIMS],pool.map(heads,[(k,a) for k in PACKS for a in ANIMS])))
    for kind,(_,nm,_) in PACKS.items():
        d=os.path.join(out,kind); os.makedirs(d,exist_ok=True)
        T=[f'name = "{nm}"','author = "Grumble project"','size = 256      # every picture is this many pixels wide and tall','feet = 238      # how far down his feet are','wall = 190      # where his hands touch a wall when he climbs',f'hand = [{(GX+EAT[kind][1][0])*2}, {(GY+EAT[kind][1][1])*2}]      # where the snack is while he eats',f'favorite = "{FAVORITE[kind]}"',f'hat_size = {HAT_SIZE[kind]}      # how wide a hat picture is on his head','']
        for a,(n,fps,lp) in ANIMS.items(): T+=[f'[moves.{a}]',f'frames = {n}',f'fps = {fps}']+([] if lp else ['loop = false'])+[hats[kind,a]]+['']
        says=os.path.join(d,'says.toml')      # hand-written lines live next to the pictures
        if os.path.exists(says): T.append(open(says).read())
        open(f'{d}/pack.toml','w').write('\n'.join(T))
    with pool: pool.map(one,[(k,a,out) for k in PACKS for a in ANIMS]); template(pool,os.path.join(out,'..'))
