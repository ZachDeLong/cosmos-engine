# mosaic: clouds (E) and the brightness of each latitude (Z), for each colour
from mapit import *
from winds import wind
import sys,warnings; warnings.simplefilter('ignore')
from concurrent.futures import ProcessPoolExecutor as P
ST=.05
G=json.load(open(S+'geom2.json')); hours(G); pos=json.load(open(S+'pos_all.json'))
# Barkstrom's exponent by colour at 16 and 64 degrees, from shade2.py
BK=dict(RED=(1.597,1.441),GRN=(1.547,1.385),BL1=(1.36,1.232))
def law(mu,mu0,f,ph):
    b=np.interp(ph,(16.,64.),BK[f]); m,m0=np.maximum(mu,.02),np.maximum(mu0,.005)
    return (m*m0/(m+m0))**b/m
def phase(g): 
    sc=np.array(g['sc']); return np.degrees(np.arccos(sc@np.array(g['sun'])/np.linalg.norm(sc)))
def clean2(d):
    # single hot pixels and gaps
    from scipy.ndimage import median_filter
    m=median_filter(d,5); bad=np.abs(d-m)>.12*np.abs(m)+.01
    return np.where(bad,m,d)
def box(ok,w):
    return gaussian_filter1d(ok.astype(np.float32),w,axis=1,mode='wrap')
def one(a):
    k,t0,latr=a; g=G[k]; d=clean2(clean(vicar(S+'cal/'+g['obs']+'/'+k)[1])).astype(np.float32); f=g['filter']
    rows,v,mu,mu0,ok=tomap(g,d,ST,*pos[k],order=3,wind=wind,t0=t0,latr=latr)
    ok&=(mu>.22)&(mu0>.10)&(v>.005)
    l=np.where(ok,np.log(np.maximum(v,1e-3)/law(mu,mu0,f,phase(g))),0).astype(np.float32)
    # along each row: what is wider than some 12 degrees is light, not cloud
    w=ok*np.clip((mu-.2)*3,0,1)*np.clip((mu0-.08)*4,0,1); s=12/ST
    lo=gaussian_filter1d(l*w,s,axis=1,mode='wrap')/np.maximum(gaussian_filter1d(w,s,axis=1,mode='wrap'),1e-4)
    # a straight line fits better than a level at the ends
    e=np.where(ok,l-lo,0)
    n=ok.sum(1); good=n>25/ST
    # soft weight that goes to nothing at the picture's edges and near the shadow
    di=gaussian_filter1d(gaussian_filter1d(ok.astype(np.float32),2/ST,axis=1,mode='wrap'),.4/ST,axis=0)
    ww=np.where(ok,np.clip((di-.55)/.4,0,1)**2*(mu*mu0)**1.5,0)*good[:,None]
    # level of the row from the middle of the picture
    m=ok&(mu>.45)&(mu0>.35); zz=(l*m).sum(1)/np.maximum(m.sum(1),1); zw=m.sum(1)
    return k,rows,e.astype(np.float32),ww.astype(np.float32),zz,zw
def build(keys,t0,latr,pool):
    H,Wd=int(180/ST),int(360/ST); num=np.zeros((H,Wd),np.float32); den=num.copy(); Zs=[]
    for k,rows,e,w,zz,zw in pool.map(one,[(k,t0,latr) for k in keys]):
        num[rows]+=e*w; den[rows]+=w; z=np.full(H,np.nan); z[rows]=np.where(zw>10/ST,zz,np.nan); Zs.append(z)
    E=np.where(den>1e-4,num/np.maximum(den,1e-4),0); Zs=np.array(Zs)
    # each picture's own level: against the mean of all
    off=np.zeros(len(Zs))
    for _ in range(20):
        m=np.nanmedian(Zs-off[:,None],0); off=np.nan_to_num(np.nanmedian(Zs-m,1)); off-=off.mean()
    Z=np.nanmean(Zs-off[:,None],0)
    return E,den,Z
if __name__=='__main__':
    ok=lambda k:np.hypot(*pos[k])<7
    with P(2) as p:
        for tag,o in (('08','ISS_065SA_1X2WPH20001'),('10','ISS_130SA_GLOBDYN002')):
            for f in ('RED','GRN','BL1'):
                ks=sorted(k for k in pos if G[k]['obs']==o and G[k]['filter']==f and ok(k)); t0=G['W1587647629_1_CALIB.IMG']['hour'] if tag=='08' else np.mean([G[k]['hour'] for k in ks])
                E,den,Z=build(ks,t0,(-85,85),p); np.savez(S+f'mos_{tag}_{f}.npz',E=E,den=den,Z=Z); print(tag,f,len(ks),(den>1e-3).mean().round(3),flush=True)
