import numpy as np, json
from geom import *
from scipy.ndimage import gaussian_filter
D3=np.array([1/A,1/A,1/B])
def rays(g,X,Y,dx=0,dy=0):
    b=1024//g['size']; foc,eps=(2002.703,8.28e-6) if g.get('nac') else (FOC,EPS)
    x=-(((X-dx)+.5)*b-512)*.012; y=-(((Y-dy)+.5)*b-512)*.012
    xu,yu=x,y
    for _ in range(4):
        k=1+eps*(xu*xu+yu*yu); xu,yu=x/k,y/k
    v=np.stack([xu,yu,np.full_like(xu,foc)],-1); v/=np.linalg.norm(v,axis=-1,keepdims=True)
    return v@np.array(g['R'])
def ground(g,X,Y,dx=0,dy=0):
    v=rays(g,X,Y,dx,dy); e=np.array(g['sc']); s=np.array(g['sun'])
    ed,vd=e*D3,v*D3
    a=(vd*vd).sum(-1); b=(vd*ed).sum(-1); c=(ed*ed).sum()-1
    disc=b*b-a*c; hit=disc>0
    t=(-b-np.sqrt(np.where(hit,disc,0)))/a
    p=e+v*t[...,None]
    n=p*D3*D3; n/=np.linalg.norm(n,axis=-1,keepdims=True)
    mu=-(n*v).sum(-1); mu0=(n*s).sum(-1)
    lat=np.degrees(np.arcsin(n[...,2])); lon=np.degrees(np.arctan2(n[...,1],n[...,0]))
    # rings in front of planet
    tr=-e[2]/v[...,2]; q=e[:2]+v[...,:2]*tr[...,None]; r=np.hypot(q[...,0],q[...,1])
    front=(tr>0)&(tr<t)&(r>66000)&(r<142000)
    ts=-p[...,2]/s[2]; q=p[...,:2]+s[:2]*ts[...,None]; r=np.hypot(q[...,0],q[...,1])
    shade=(ts>0)&(r>66000)&(r<142000)
    return dict(hit=hit,lat=lat,lon=lon,mu=np.where(hit,mu,0),mu0=np.where(hit,mu0,0),ring=front|shade,front=front,shade=shade,v=v,t=t)
KF=dict(RED=.8,GRN=.72,BL1=.6,CB2=.9)
def clean(d): return np.where(np.isfinite(d)&(np.abs(d)<5),d,0)
def model(G_,k): 
    return np.where(G_['hit']&(G_['mu0']>0),np.maximum(G_['mu0'],1e-4)**k*np.maximum(G_['mu'],.02)**(k-1),0)
def navigate(g,d,start=(0,0),step=2,iters=8,verbose=False):
    k=KF[g['filter']]; N=g['size']; Y,X=np.mgrid[4:N-4:step,4:N-4:step].astype(float)
    ds=gaussian_filter(d,.7)[4:N-4:step,4:N-4:step]
    dx,dy=start; hist=[]
    def res(dx,dy,z=None):
        G_=ground(g,X,Y,dx,dy); m=model(G_,k)
        if z is None:
            # zonal brightness from the image
            use=G_['hit']&~G_['ring']&(G_['mu']>.25)&(G_['mu0']>.12)&(ds>.01)
            bins=np.arange(-90,90.1,1.); c=.5*(bins[1:]+bins[:-1]); idx=np.digitize(G_['lat'][use],bins)-1
            r=ds[use]/m[use]; z=np.full(180,np.nan)
            o=np.argsort(idx); si=idx[o]; sr=r[o]
            for b in np.unique(si):
                q=sr[np.searchsorted(si,b):np.searchsorted(si,b,'right')]
                if len(q)>15: z[b]=np.median(q)
            ok=np.isfinite(z); z=np.interp(c,c[ok],z[ok]); z=(c,z)
        mm=m*np.interp(G_['lat'],*z)
        w=~G_['ring']
        # soften ring mask by excluding neighbours is enough at step 2
        return ds-mm,w,z
    for it in range(iters):
        r,w,z=res(dx,dy)
        h=.5
        rx,_,_=res(dx+h,dy,z); rx2,_,_=res(dx-h,dy,z); ry,_,_=res(dx,dy+h,z); ry2,_,_=res(dx,dy-h,z)
        jx=(rx-rx2)/(2*h); jy=(ry-ry2)/(2*h)
        m=w&(np.hypot(jx,jy)>.002)
        s=1.4826*np.median(np.abs(r[m]))+1e-4; W=1/(1+(r[m]/(3*s))**2)
        Jm=np.c_[jx[m],jy[m]]; H=(Jm*W[:,None]).T@Jm; b=(Jm*W[:,None]).T@r[m]
        st=-np.linalg.solve(H,b); st=np.clip(st,-4,4); dx+=st[0]; dy+=st[1]; hist.append((dx,dy,s))
        if np.hypot(*st)<.01: break
    cov=np.linalg.inv(H)*s*s
    return dx,dy,s,m.sum(),np.sqrt(np.diag(cov))
if __name__=='__main__':
    import sys
    from concurrent.futures import ProcessPoolExecutor as P
