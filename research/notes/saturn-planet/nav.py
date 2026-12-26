import json,numpy as np
from geom import *
from scipy.ndimage import map_coordinates,gaussian_filter
from scipy.optimize import least_squares
G=json.load(open(S+'geom.json'))
def clean(d):
    d=np.where(np.isfinite(d)&(np.abs(d)<5),d,0); return d
def norm(p): return p/np.linalg.norm(p,axis=-1,keepdims=True)
def fit(g,verbose=False):
    lab,d=vicar(S+'cal/'+g['obs']+'/'+g['file']); d=clean(d); N=d.shape[0]
    P=limb(g,1440)
    n=norm(P/np.array([A*A,A*A,B*B])); mu0=n@np.array(g['sun'])
    # skip limb near ring plane and unlit
    sc=np.array(g['sc'])
    x,y,z=project(g,P)
    # direction outward in image
    x2,y2,_=project(g,P*1.02)
    ux,uy=x2-x,y2-y; l=np.hypot(ux,uy); ux/=l; uy/=l
    lat=np.degrees(np.arcsin(n[:,2]))
    ok=(mu0>.25)&(x>25)&(x<N-26)&(y>25)&(y<N-26)&(np.abs(lat)>14)
    if ok.sum()<20: return None
    s=np.arange(-20,20.01,.25)
    X=x[ok][:,None]+ux[ok][:,None]*s; Y=y[ok][:,None]+uy[ok][:,None]*s
    pr=map_coordinates(d,[Y,X],order=1)
    inside=np.median(pr[:,:30],1)
    # half-light radius offset
    off=np.full(ok.sum(),np.nan)
    for i,p in enumerate(pr):
        if inside[i]<.05: continue
        base=np.median(p[-20:]);h=base+(np.median(p[:20])-base)*.35
        k=np.where((p[:-1]>h)&(p[1:]<=h))[0]
        if len(k): j=k[-1]; off[i]=s[j]+.25*(p[j]-h)/(p[j]-p[j+1])
    m=np.isfinite(off); 
    if m.sum()<20: return None
    a=np.c_[ux[ok][m],uy[ok][m],np.ones(m.sum())]; o=off[m]
    w=np.ones(len(o))
    span=np.degrees(np.ptp(np.unwrap(np.arctan2(uy[ok][m],ux[ok][m]))))
    use=a[:,:2] 
    for _ in range(15):
        c,*_=np.linalg.lstsq(use*w[:,None],o*w,rcond=None); r=o-use@c; q=1.4826*np.median(np.abs(r))+.05; w=1/np.sqrt(1+(r/(2*q))**2)
    c3,*_=np.linalg.lstsq(a*w[:,None],o*w,rcond=None)
    return dict(dx=c[0],dy=c[1],rms=q,n=int(m.sum()),span=span,c3=c3)
if __name__=='__main__':
    for k,g in G.items():
        r=fit(g)
        if r: print(g['obs'][4:14],k[:11],g['filter'],g['size'],f"dx {r['dx']:.2f} dy {r['dy']:.2f} rms {r['rms']:.2f} n {r['n']} span {r['span']:.0f} | with radius {np.round(r['c3'],2)}")
        else: print(g['obs'][4:14],k[:11],g['filter'],g['size'],'no limb')
