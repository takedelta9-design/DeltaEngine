# see.py <city.bin>: what the tests do not ask about
import struct,sys,math
from collections import Counter,defaultdict
b=open(sys.argv[1],'rb').read(); n=len(b)//4; WW=struct.unpack('<%dI'%n,b); FF=struct.unpack('<%df'%n,b); i=1
def w():
    global i; i+=1; return WW[i-1]
def f():
    global i; i+=1; return FF[i-1]
def p(): return (f(),f())
ZONE='Core Offices Shops OldTown Flats Terraces Villas Works Harbour Campus Green'.split()
CLASS='Motorway Avenue Street Lane Footway'.split()
BUILD='Tower Office Flats Mixed Terrace Villa Shop Market Mall Hotel School Hospital Civic Station Works Storage CarPark Worship Leisure'.split()
GROUND='Park Square Water Rail Sport Empty'.split()
NO=0xffffffff
name,year=w(),w()
names=[''.join(chr(w()) for _ in range(w())) for _ in range(w())]
D=[(w(),w(),p()) for _ in range(w())]
N=[(p(),w()) for _ in range(w())]
ST=[]
for _ in range(w()):
    c,nm,a,bb,l0,l1,pk=[w() for _ in range(7)]; h,pv=f(),f(); ST.append(dict(c=c,n=nm,a=a,b=bb,l=(l0,l1),h=h,p=pv,line=[p() for _ in range(w())]))
L=[]
for _ in range(w()):
    v=[w() for _ in range(7)]; at,half,yard=p(),p(),p(); way,high=p(); L.append(dict(build=v[0],d=v[1],s=v[2],no=v[3],st=v[4],year=v[5],key=v[6],at=at,half=half,yard=yard,way=way,high=high))
U=[]
for _ in range(w()):
    l,x,h,fi=w(),w(),w(),w(); U.append((l,x&255,x>>8&255,x>>16&255,h,fi))
A=[(w(),w(),[p() for _ in range(w())]) for _ in range(w())]
nm=lambda k: names[k] if k<len(names) else '-'
print(names[name],year,len(L),'buildings',len(U),'units',len(ST),'streets')
def segd(q,a,b):
    dx,dy=b[0]-a[0],b[1]-a[1]; t=max(0,min(1,((q[0]-a[0])*dx+(q[1]-a[1])*dy)/max(dx*dx+dy*dy,1e-6))); return math.hypot(q[0]-a[0]-dx*t,q[1]-a[1]-dy*t)
def lined(q,l): return min(segd(q,l[k],l[k+1]) for k in range(len(l)-1))
def pt(l,u,v,h='half'):
    c,s=math.cos(l['way']),math.sin(l['way']); u*=l[h][0]; v*=l[h][1]; return (l['at'][0]+c*u-s*v,l['at'][1]+s*u+c*v)
def corners(l,h='half'): return [pt(l,u,v,h) for u,v in((-1,-1),(1,-1),(1,1),(-1,1))]
def inside(q,e):
    o=False;j=len(e)-1
    for k in range(len(e)):
        if (e[k][1]>q[1])!=(e[j][1]>q[1]) and q[0]<(e[j][0]-e[k][0])*(q[1]-e[k][1])/(e[j][1]-e[k][1])+e[k][0]: o=not o
        j=k
    return o
# 1 doors
gaps=[];wrong=[];moto=0
for k,l in enumerate(L):
    s=ST[l['s']]; door=pt(l,0,1); g=lined(door,s['line'])-s['h']-s['p']; back=lined(pt(l,0,-1),s['line'])-s['h']-s['p']
    gaps.append((g,k))
    if back<g: wrong.append(k)
    if s['c']==0: moto+=1
gaps.sort(); print('door to the pavement of its street: median %.1f, 95%% %.1f, most'%(gaps[len(gaps)//2][0],gaps[int(len(gaps)*.95)][0]),[(round(g,1),k,BUILD[L[k]['build']]) for g,k in gaps[-6:]],'; back to the street:',len(wrong),'; on the motorway:',moto)
# 2 something between the door and the street
cell=defaultdict(list)
for k,l in enumerate(L):
    r=math.hypot(*l['half']); 
    for x in range(int((l['at'][0]-r)//40),int((l['at'][0]+r)//40)+1):
        for y in range(int((l['at'][1]-r)//40),int((l['at'][1]+r)//40)+1): cell[x,y].append(k)
def at(q,not_=None):
    for k in cell.get((int(q[0]//40),int(q[1]//40)),[]):
        if k!=not_:
            l=L[k];dx,dy=q[0]-l['at'][0],q[1]-l['at'][1];c,s=math.cos(l['way']),math.sin(l['way'])
            if abs(dx*c+dy*s)<l['half'][0] and abs(-dx*s+dy*c)<l['half'][1]: return k
hid=[]
for g,k in gaps:
    if g<1.5: continue
    l=L[k];s,c=math.sin(l['way']),math.cos(l['way']);d=pt(l,0,1)
    t=0.5
    while t<g:
        o=at((d[0]-s*t,d[1]+c*t),k)
        if o is not None: hid.append((k,o,BUILD[l['build']],round(g)));break
        t+=1
print('straight ahead of the door stands another building before the street:',len(hid),hid[:6],Counter(h[2] for h in hid))
# 3 units
byl=defaultdict(list)
for u in U: byl[u[0]].append(u)
no=Counter(BUILD[l['build']] for k,l in enumerate(L) if k not in byl); print('buildings without a room for anybody:',dict(no))
emp=Counter();old=[]
for k,l in enumerate(L):
    if k in byl and all(u[4]==NO and u[5]==NO for u in byl[k]): emp[BUILD[l['build']]]+=1
tot=Counter(BUILD[l['build']] for l in L); print('stand empty altogether:',{k:'%d of %d'%(v,tot[k]) for k,v in emp.items()})
em=Counter();al=Counter()
for u in U:
    k=BUILD[L[u[0]]['build']]; al[k]+=1; em[k]+=u[4]==NO and u[5]==NO
print('empty units:',{k:'%d of %d'%(em[k],al[k]) for k in al})
hs=Counter(u[4] for u in U if u[4]!=NO); print('homes with more than one unit:',sum(v>1 for v in hs.values()))
fl=defaultdict(set)
for u in U:
    if u[5]!=NO: fl[u[5]].add(u[0])
print('businesses in more than one building:',Counter(len(v) for v in fl.values()))
slot=Counter((u[0],u[1],u[2]) for u in U); print('two units in one place:',sum(v>1 for v in slot.values()))
gap=0
for k,us in byl.items():
    fs=set(u[1] for u in us)
    if len(fs)<L[k]['st']: gap+=1
print('buildings with storeys nobody can rent:',gap,Counter(BUILD[L[k]['build']] for k,us in byl.items() if len(set(u[1] for u in us))<L[k]['st']))
# 4 districts, streets without houses
dc=Counter(l['d'] for l in L); print('districts without a house:',sum(k not in dc for k in range(len(D))),'of',len(D),[ (nm(D[k][1]),ZONE[D[k][0]]) for k in range(len(D)) if k not in dc][:12])
dn=Counter(d[1] for d in D); print('district names twice:',[(nm(k),v) for k,v in dn.items() if v>1])
sc=Counter(l['s'] for l in L); 
ln=lambda s: sum(math.dist(s['line'][k],s['line'][k+1]) for k in range(len(s['line'])-1))
bare=defaultdict(float);allk=defaultdict(float)
for k,s in enumerate(ST):
    allk[CLASS[s['c']]]+=ln(s)/1000
    near=any(True for q in [s['line'][j] for j in range(len(s['line']))] for x in range(int(q[0]//40)-1,int(q[0]//40)+2) for y in range(int(q[1]//40)-1,int(q[1]//40)+2) if cell.get((x,y)))
    if k not in sc and not near: bare[CLASS[s['c']]]+=ln(s)/1000
print('km of street with no house at or near it:',{k:'%.1f of %.1f'%(bare[k],allk[k]) for k in allk})
# 5 names
comp=defaultdict(list)
for k,s in enumerate(ST): comp[s['n']].append(k)
tw=[]
for n_,ks in comp.items():
    par={k:k for k in ks}
    def r(x):
        while par[x]!=x: x=par[x]
        return x
    byn={}
    for k in ks:
        for q in (ST[k]['a'],ST[k]['b']):
            if q in byn: par[r(k)]=r(byn[q])
            byn[q]=k
    g=defaultdict(list)
    for k in ks: g[r(k)].append(k)
    if len(g)>1:
        cs=[N[ST[v[0]]['a']][0] for v in g.values()]; tw.append((round(max(math.dist(a,b) for a in cs for b in cs)),nm(n_),len(g)))
tw.sort(reverse=True); print('street names in several pieces that do not touch:',len(tw),'of',len(comp),tw[:8])
num=Counter((ST[l['s']]['n'],l['no']) for l in L); d=[(nm(k[0]),k[1],v) for k,v in num.items() if v>1]; print('two houses with one address:',len(d),d[:6])
# 6 grounds
on=Counter();ex=[]
for g,nn,e in A:
    x0,x1,y0,y1=min(q[0] for q in e),max(q[0] for q in e),min(q[1] for q in e),max(q[1] for q in e)
    for k,l in enumerate(L):
        if x0-60<l['at'][0]<x1+60 and y0-60<l['at'][1]<y1+60 and any(inside(q,e) for q in corners(l)+[l['at']]): on[GROUND[g],BUILD[l['build']]]+=1; ex.append((GROUND[g],k,BUILD[l['build']]))
print('areas:',Counter(GROUND[a[0]] for a in A),'; buildings on them:',dict(on),ex[:8])
sa=Counter()
for g,nn,e in A:
    for k,s in enumerate(ST):
        if any(inside(q,e) for a,b_ in zip(s['line'],s['line'][1:]) for q in [((a[0]*(1-t)+b_[0]*t),(a[1]*(1-t)+b_[1]*t)) for t in (.1,.3,.5,.7,.9)]): sa[GROUND[g],CLASS[s['c']]]+=1
print('streets on them:',dict(sa))
# 7 streets twice
pr=Counter(tuple(sorted((s['a'],s['b']))) for s in ST); print('streets between the same two crossings:',sum(v>1 for v in pr.values()),'; loops:',sum(a==b_ for a,b_ in pr))
side=[]
sg=defaultdict(set)
for k,s in enumerate(ST):
    for a,b_ in zip(s['line'],s['line'][1:]):
        m=max(1,int(math.dist(a,b_)//10))
        for j in range(m+1):
            q=(a[0]+(b_[0]-a[0])*j/m,a[1]+(b_[1]-a[1])*j/m); sg[int(q[0]//30),int(q[1]//30)].add(k)
seen=set()
for k,s in enumerate(ST):
    if s['c']==0: continue
    L_=ln(s); hit=Counter()
    pts=[]
    for a,b_ in zip(s['line'],s['line'][1:]):
        m=max(1,int(math.dist(a,b_)//8)); pts+=[(a[0]+(b_[0]-a[0])*(j+.5)/m,a[1]+(b_[1]-a[1])*(j+.5)/m) for j in range(m)]
    for q in pts:
        c=set().union(*[sg.get((int(q[0]//30)+x,int(q[1]//30)+y),set()) for x in(-1,0,1) for y in(-1,0,1)])
        for o in c:
            if o>k and ST[o]['c']!=0 and lined(q,ST[o]['line'])<s['h']+s['p']+ST[o]['h']+ST[o]['p']+3: hit[o]+=1
    for o,v in hit.items():
        if v*8>60 and v>=.5*len(pts): side.append((k,o,v*8,CLASS[s['c']],CLASS[ST[o]['c']]))
print('streets that run side by side with nothing between:',len(side),side[:6])
# 8 yards
bad=0;yy=[]
def sat(a,b_):
    for s1,s2 in((a,b_),(b_,a)):
        for k in range(4):
            nx,ny=s1[(k+1)%4][1]-s1[k][1],-(s1[(k+1)%4][0]-s1[k][0]);l_=math.hypot(nx,ny) or 1
            pa=[(q[0]*nx+q[1]*ny)/l_ for q in s1];pb=[(q[0]*nx+q[1]*ny)/l_ for q in s2]
            if max(pa)<min(pb)+.5 or max(pb)<min(pa)+.5: return False
    return True
yc=defaultdict(list)
for k,l in enumerate(L):
    r=math.hypot(*l['yard'])
    for x in range(int((l['at'][0]-r)//60),int((l['at'][0]+r)//60)+1):
        for y in range(int((l['at'][1]-r)//60),int((l['at'][1]+r)//60)+1): yc[x,y].append(k)
ps=set((a,b_) for v in yc.values() for a in v for b_ in v if a<b_)
yb=[(a,b_) for a,b_ in ps if sat(corners(L[a],'yard'),corners(L[b_]))or sat(corners(L[b_],'yard'),corners(L[a]))]
print('a building on the ground of another:',len(yb),[(a,BUILD[L[a]['build']],b_,BUILD[L[b_]['build']]) for a,b_ in yb[:6]])
print('years built:',sorted(Counter(l['year']//25*25 for l in L).items()))
big=[(round(4*l['half'][0]*l['half'][1]*l['st']/max(1,len(byl[k]))),BUILD[l['build']],len(byl[k]),k) for k,l in enumerate(L) if k in byl]; big.sort(); print('square metres for a unit, least and most:',big[:4],big[-6:])
print('--- empties')
for b_ in ('Shop','Mixed','Market','Office','Tower','Hotel','Mall'):
    e=Counter();a=Counter();yr=Counter();ya=Counter()
    for u in U:
        l=L[u[0]]
        if BUILD[l['build']]!=b_: continue
        fl='ground' if u[1]==0 else 'above'
        k=fl+(' firm' if u[5]!=NO else ' home' if u[4]!=NO else ' empty'); a[k]+=1
        ya[l['year']//25*25]+=1; yr[l['year']//25*25]+=u[4]==NO and u[5]==NO
    print(b_,dict(a),'empty by year built:',{k:'%d/%d'%(yr[k],ya[k]) for k in sorted(ya)})
far=0;tl=0
for s in ST:
    if s['c']==0: continue
    for a,b_ in zip(s['line'],s['line'][1:]):
        m=max(1,int(math.dist(a,b_)//20))
        for j in range(m):
            q=(a[0]+(b_[0]-a[0])*(j+.5)/m,a[1]+(b_[1]-a[1])*(j+.5)/m); dl=math.dist(a,b_)/m; tl+=dl
            if not any(cell.get((int(q[0]//40)+x,int(q[1]//40)+y)) for x in(-1,0,1) for y in(-1,0,1)): far+=dl
print('street with no house within some 50 m: %.1f of %.1f km'%(far/1000,tl/1000))
zs=Counter();ze=Counter()
for u in U:
    z=ZONE[D[L[u[0]]['d']][0]]; zs[z]+=1; ze[z]+=u[4]==NO and u[5]==NO
print('empty by part of the city:',{k:'%d/%d'%(ze[k],zs[k]) for k in zs})
