from work import WORK
import json,hashlib,os,sys
import numpy as np
from mapit import hours
from winds import _L,_V,wind
S=WORK+'dl/'
W='crates/cosmos-viewer/examples/natural/'
G=json.load(open(S+'geom2.json')); hours(G); pos=json.load(open(S+'pos_all.json'))
rows=[]
def add(tag,k,p):
    g=G[k]; f=S+'cal/'+g['obs']+'/'+k; h=hashlib.sha256(open(f,'rb').read()).hexdigest()
    n=[g['hour']]; t=['%.4f'%g['hour']]+['%.2f'%x for x in g['sc']]+['%.7f'%x for x in g['sun']]+['%.9f'%x for r in g['R'] for x in r]+['%.2f'%x for x in p]
    rows.append(' '.join([tag,g['obs']+'/'+k,h,g['filter'],str(g['size'])]+t))
for k in sorted(pos):
    o=G[k]['obs']; p=pos[k]
    if np.hypot(*p)>7 or p==[.7,.7]: continue
    if '065SA' in o: add('2008',k,p)
    elif '130SA' in o: add('2010',k,p)
P=S+'pos_poles.json'
if os.path.exists(P):
    for tag,d in json.load(open(P)).items():
        for k in sorted(d): add(tag,k,d[k])
head='''# Cassini's pictures that Saturn's clouds are made from (cassini.rs), all from NASA's
# Planetary Data System, https://pds-rings.seti.org, calibrated by it (CISSCAL).
# Set, file, SHA-256, filter, pixels, hours from the start of 2008; then in Saturn's own
# axes (IAU): the spacecraft in km, the way to the Sun, the camera's three axes; and how
# many pixels aside the picture lies from where these put it.
'''
open(W+'saturn-pictures.txt','w',newline='\n').write(head+'\n'.join(rows)+'\n'); print(len(rows),'pictures')
la=-69+1.5*np.arange(96); v=wind(la); t=''
for i in range(0,96,8): t+='    '+', '.join('%.3f'%x for x in v[i:i+8])+',\n'
p=W+'cassini.rs'; s=open(p,encoding='utf8').read()
a=s.index('const WINDS: [f32; 96] = [')+len('const WINDS: [f32; 96] = [\n'); b=s.index('];',a); s=s[:a]+t+s[b:]; open(p,'w',encoding='utf8',newline='\n').write(s)
