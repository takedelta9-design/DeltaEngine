# shops.py <world>...: businesses with a front on the street that are open in the city, by trade, at the end of each year; side by side
import sys,numpy as np,re
src=open('(cloud only)/city/maker/worldsim/src/people/trades.rs').read()
K={}
for n in ['SHOP','BAKER','INN','DOCTOR','CHEMIST']:
    m=re.search(r'const '+n+r': usize = (\d+)',src); K[n]=int(m.group(1))
def read(w):
    d=np.fromfile(w+'/people.bin',dtype='<u4'); n=lambda i:int(d[i])
    at=16+n(9)//4+11*n(3)+9*n(4)+5*n(6)+5*n(7)+n(8); f=n(10)
    c=lambda i:d[at+i*f:at+(i+1)*f]
    return c(0)&255,c(2),c(3).astype('i8'),c(4).astype('i8'),n(2)
R=[read(w) for w in sys.argv[1:]]
print(K)
Y=[1800,1850,1870,1890,1900,1910,1920,1930,1940,1950,1960,1970,1980,1990,2000,2010,2020,2026]
for y in Y:
    o=[]
    for k,p,a,b,yr in R:
        day=min((y-1727)*365,yr*365)-1   # the last evening before that year
        up=(p==0)&(a<=day)&((b>day))
        l=[int((up&(k==v)).sum()) for v in K.values()]
        o.append(f"{l} {sum(l)}")
    print(y,' | '.join(o))
