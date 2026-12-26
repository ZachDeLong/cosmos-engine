from work import WORK
from ground import *
from scipy.optimize import least_squares
import json,warnings; warnings.simplefilter('ignore')
import shlib
S=WORK
def ph(g): sc=np.array(g['sc']); return np.degrees(np.arccos(sc@np.array(g['sun'])/np.linalg.norm(sc)))
def pts(g,d,dx,dy,st=6):
    N=g['size']; Y,X=np.mgrid[8:N-8:st,8:N-8:st].astype(float); q=ground(g,X,Y,dx,dy); ds=gaussian_filter(d,.6)[8:N-8:st,8:N-8:st]
    ok=q['hit']&~q['ring']&(q['mu']>.06)&(q['mu0']>.05)&(ds>.003)&((q['lat']<-9)|(q['lat']>16)|True)
    return np.c_[q['lat'],q['mu'],q['mu0'],ds][ok] if False else np.stack([q['lat'][ok],q['mu'][ok],q['mu0'][ok],ds[ok]])
def fit(R,step=3):
    lat,mu,m0,v=R; b=((lat+90)/step).astype(int); n=np.bincount(b,minlength=60)
    B=lambda p:p[0]*np.log(2*mu*m0/(mu+m0))-np.log(mu)
    def res(p):
        r=np.log(v)-B(p); m=np.bincount(b,r,60)/np.maximum(n,1); return (r-m[b])
    s=least_squares(res,[1.4],loss='soft_l1',f_scale=.03); r=np.log(v)-B(s.x); m=np.bincount(b,r,60)/np.maximum(n,1); m[n<40]=np.nan
    return s.x[0],1.4826*np.median(np.abs(res(s.x))),m
if __name__=='__main__':
    H=json.load(open(S+'dl/geom-hi.json'))
    rd=shlib.read if hasattr(shlib,'read') else None
    base={}
    for f in ('RED','GRN','BL1'):
        ks=[k for k in shlib.G if shlib.G[k]['obs']=='ISS_065SA_1X2WPH20001' and shlib.G[k]['filter']==f and shlib.good(shlib.G[k])][::4]
        R=np.concatenate([shlib.sample(k,10) for k in ks]).T; R=R[:,(R[1]>.06)&(R[2]>.05)]; b,s,m=fit(R); base[f]=m; print(f,'16 deg: B %.3f scatter %.3f'%(b,s),flush=True)
    for k,g in sorted(H.items(),key=lambda x:(x[1]['filter'],ph(x[1]))):
        d=clean(shlib.vicar(S+'dl/cal/'+g['obs']+'/'+g['file'].split('/')[-1])[1]); dx,dy,s,n,cov=navigate(g,d); R=pts(g,d,dx,dy)
        b,s,m=fit(R); r=m-base[g['filter']]; ok=np.isfinite(r); L=np.arange(60)*3-88.5
        print(g['filter'],'%5.1f deg size %d nav %.2f %.2f: B %.3f scatter %.3f ln S vs 16: all %.3f'%(ph(g),g['size'],dx,dy,b,s,np.nanmedian(r)),'north %.2f eq %.2f south %.2f'%tuple(np.nanmedian(r[(L>a)&(L<c)]) for a,c in ((20,60),(-9,9),(-60,-12))),'mu0 span %.2f-%.2f n %d'%(R[2].min(),R[2].max(),R.shape[1]),flush=True)
