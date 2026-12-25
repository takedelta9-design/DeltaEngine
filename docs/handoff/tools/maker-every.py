# every.py <before> <after>: the years in which fewer fronts are open after than before, in all and by trade
import sys,io,contextlib
a=sys.argv; sys.argv=['x',a[1],a[2]]
with contextlib.redirect_stdout(io.StringIO()): exec(open('(cloud only)/city/work-maker/shops.py').read())
T={}
for y in range(1735,2027):
    c=[]
    for k,p,f,t,yr in R:
        day=min((y-1727)*365,yr*365)-1; up=(p==0)&(f<=day)&(t>day)
        c.append([int((up&(k==v)).sum()) for v in K.values()])
    for i,n in enumerate(list(K)+['ALL']):
        x,z=[(sum(q) if n=='ALL' else q[i]) for q in c]
        T.setdefault(n,[]).append((y,x,z))
for n,l in T.items():
    less=[q for q in l if q[2]<q[1]]
    print(n,'fewer in',len(less),'of',len(l),'years; first',less[:1],'worst',max(less,key=lambda q:q[1]-q[2],default=None),'since 1850:',sum(q[0]>=1850 for q in less))
