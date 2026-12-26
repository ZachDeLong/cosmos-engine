# light in the B ring's shadow against the sky beside the planet, 23 April 2008
from ground import *
import shlib; from shlib import S,G,vicar,clean
rows={f:[] for f in('RED','GRN','BL1')}
for k in sorted(G):
    g=G[k]
    if g['obs']!='ISS_065SA_1X2WPH20001' or not shlib.good(g): continue
    d=clean(vicar(S+'cal/'+g['obs']+'/'+k)[1]); N=g['size']; Y,X=np.mgrid[4:N-4:4,4:N-4:4].astype(float); q=ground(g,X,Y,*g['fit'][:2]); D=d[4:N-4:4,4:N-4:4]
    e=np.array(g['sc']); s=np.array(g['sun']); v=q['v']; p=e+v*np.nan_to_num(q['t'])[...,None]; ts=-p[...,2]/s[2]; h=p[...,:2]+s[:2]*ts[...,None]; r=np.hypot(h[...,0],h[...,1])
    b=q['hit']&(ts>0)&(r>105000)&(r<113000)&(q['mu']>.3)&(q['mu0']>.3)&~q['front']
    # sky near the edge: rays that pass 300 to 3000 km over it, not through the ring
    ed,vd=e*D3,v*D3; tm=-(vd*ed).sum(-1)/(vd*vd).sum(-1); miss=np.linalg.norm(ed+vd*tm[...,None],axis=-1); tr=-e[2]/v[...,2]; hh=e[:2]+v[...,:2]*tr[...,None]; rr=np.hypot(hh[...,0],hh[...,1])
    sky=(miss>1.02)&(miss<1.08)&~((tr>0)&(rr>60000)&(rr<145000))
    lit=q['hit']&~q['ring']&(np.abs(q['lat'])<18)&(q['mu']>.5)&(q['mu0']>.5)
    if b.sum()>60 and sky.sum()>60 and lit.sum()>60: rows[g['filter']].append((np.median(D[b]),np.median(D[sky]),np.median(D[lit]),(q['mu0'][b]).mean()))
for f,r in rows.items():
    r=np.array(r); print(f,len(r),'shadow/lit %.4f sky/lit %.4f'%(np.median(r[:,0]/r[:,2]),np.median(r[:,1]/r[:,2])),'spread',np.percentile((r[:,0]-r[:,1])/r[:,2],[10,50,90]).round(4))
