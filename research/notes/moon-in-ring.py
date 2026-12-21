# Exploratory: moon placed on a circular orbit inside the ring. WH16 (f64) vs RK4 at 64 substeps.
import numpy as np, sys
TAU=2*np.pi; DT=TAU*0.55**1.5/16
def drift(r,v,dt):
    R=np.hypot(*r); ia=2/R-(v**2).sum(0); ok=ia>0
    a=1/np.where(ok,ia,1); n=a**-1.5; ec=1-R/a; es=(r*v).sum(0)/(n*a*a); M=n*dt; E=M.copy()
    for _ in range(30):
        s,c=np.sin(E),np.cos(E); E=E-(E-ec*s+es*(1-c)-M)/(1-ec*c+es*s)
    s,c=np.sin(E),np.cos(E); R1=a*(1-ec*c+es*s)
    f=1-a/R*(1-c); g=dt-(E-s)/n; fd=-np.sqrt(a)*s/(R1*R); gd=1-a/R1*(1-c)
    nr,nv=f*r+g*v,fd*r+gd*v; nr[:,~ok]=np.nan; nv[:,~ok]=np.nan; return nr,nv
def run(am,m,T,N,seed=1,sub=64):
    rng=np.random.default_rng(seed); rad=np.sqrt(rng.uniform(.55**2,.85**2,N)); th=rng.uniform(0,TAU,N)
    r0=np.array([rad*np.cos(th),rad*np.sin(th)]); v0=np.array([-np.sin(th),np.cos(th)])/np.sqrt(rad)
    nm=np.sqrt((1+m)/am**3); mp=lambda t: am*np.array([[np.cos(nm*t)],[np.sin(nm*t)]])
    def acc(r,t):
        q=mp(t); d=q-r; return m*(d/((d**2).sum(0))**1.5-q/am**3)
    full=lambda r,t: -r/((r**2).sum(0))**1.5+acc(r,t)
    rh=am*(m/3)**(1/3); steps=int(T*TAU/DT); rw,vw=r0.copy(),v0.copy(); rr,vr=r0.copy(),v0.copy()
    mw=np.full(N,9.); mr=np.full(N,9.); h=DT/sub
    seg=lambda a,b:(lambda e:(lambda s:np.hypot(*(a+s*e)))(np.clip(-(a*e).sum(0)/np.maximum((e**2).sum(0),1e-300),0,1)))(b-a)
    with np.errstate(all='ignore'):
     for k in range(steps):
        t=k*DT; p=mp(t)-rw
        vw=vw+acc(rw,t)*DT/2; rw,vw=drift(rw,vw,DT); vw=vw+acc(rw,t+DT)*DT/2
        mw=np.fmin(mw,seg(p,mp(t+DT)-rw))
        for j in range(sub):
            s=t+j*h; k1v=full(rr,s);k1r=vr; k2v=full(rr+h/2*k1r,s+h/2);k2r=vr+h/2*k1v; k3v=full(rr+h/2*k2r,s+h/2);k3r=vr+h/2*k2v; k4v=full(rr+h*k3r,s+h);k4r=vr+h*k3v
            rr=rr+h/6*(k1r+2*k2r+2*k3r+k4r); vr=vr+h/6*(k1v+2*k2v+2*k3v+k4v); mr=np.fmin(mr,np.hypot(*(mp(s+h)-rr)))
    el=lambda r,v:1/(2/np.hypot(*r)-(v**2).sum(0))
    return rh,rad,mw/rh,mr/rh,el(rw,vw),el(rr,vr),np.hypot(*(rw-rr))/rad,rw,rr
if __name__=="__main__":
    for am,m in [(1.,1e-5),(.9,1e-5),(.7,1e-5),(.7,1e-6),(.7,1e-4),(.45,1e-5)]:
        for T in (3,20):
            rh,rad,mw,mr,aw,ar,dp,_,_=run(am,m,T,3000); da=np.abs(aw-ar); sc=np.abs(ar-rad)
            print(f"\nmoon a={am} m={m:g} r_H={rh:.4f} T={T} (2pi units)")
            for lo,hi in [(0,.3),(.3,1),(1,2),(2,3),(3,5),(5,99)]:
                s=(mw>=lo)&(mw<hi)
                if s.sum(): print(f"  WH closest {lo:>3}-{hi:<3} r_H n={s.sum():4d} |da| med {np.nanmedian(da[s]):.1e} p95 {np.nanpercentile(da[s],95):.1e}  real move med {np.nanmedian(sc[s]):.1e} p95 {np.nanpercentile(sc[s],95):.1e} pos err med {np.nanmedian(dp[s]):.1e} nan {np.isnan(aw[s]).sum()}")
            for R in (1,2,3): 
                a,b=mw<R,mr<R; print(f"  inside {R} r_H: WH {a.mean():.3f} ref {b.mean():.3f} disagree {(a!=b).mean():.4f}")
            sys.stdout.flush()
