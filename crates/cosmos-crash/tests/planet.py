# Independent 1D check: hydrostatic planets of Tillotson iron and rock on an isentrope.
import numpy as np
from scipy.integrate import solve_ivp
from scipy.optimize import brentq
G=6.6743e-11; ME=5.972e24; RE=6.371e6
MAT={ # rho0,a,b,A,B,u0,alpha,beta,uiv,ucv,cv
'olivine':(3500,.5,1.4,1.31e11,4.9e10,5.5e8,5,5,4.5e6,1.5e7,790.),
'basalt':(2700,.5,1.5,2.67e10,2.67e10,4.87e8,5,5,4.72e6,1.82e7,790.),
'granite':(2700,.5,1.3,1.8e10,1.8e10,1.6e7,5,5,3.5e6,1.8e7,790.),
'iron':(7860,.5,1.5,1.28e11,1.05e11,9.5e6,5,5,1.42e6,8.45e6,449.)}
def P(m,r,u):
    r0,a,b,A,B,u0,al,be,ui,uc,_=MAT[m]; e=r/r0; mu=e-1; w=u/(u0*e*e)+1
    pc=(a+b/w)*r*u+A*mu+B*mu*mu
    if r>=r0 or u<=ui: return pc
    x=1/e-1
    pe=a*r*u+(b*r*u/w+A*mu*np.exp(-be*x))*np.exp(-al*x*x)
    if u>=uc: return pe
    return (pe*(u-ui)+pc*(uc-u))/(uc-ui)
def dP(m,r,u):
    hr=r*1e-5; hu=max(u,1e4)*1e-4
    return (P(m,r+hr,u)-P(m,r-hr,u))/(2*hr),(P(m,r,u+hu)-P(m,r,u-hu))/(2*hu)
def planet(M,fe,Ts,rock):
    # integrate outwards from the middle in (r) with state rho,u,m ; shoot on central rho, and core entropy fixed so that T is continuous
    def run(rc,uc):
        def f(mat):
            def g(r,y):
                rho,u,m=y
                pr,pu=dP(mat,rho,u); c2=pr+P(mat,rho,u)/rho**2*pu
                gr=-G*m/r**2 if r>1 else 0
                d=rho*gr/c2
                return [d,P(mat,rho,u)/rho**2*d,4*np.pi*r*r*rho]
            return g
        ev=lambda r,y:y[2]-fe*M
        ev.terminal=True
        s=solve_ivp(f('iron'),(1.,2e7),[rc,uc,0],events=ev,rtol=1e-7,max_step=5e4)
        r,(rho,u,m)=s.t[-1],s.y[:,-1]; p=P('iron',rho,u)
        return s,r,rho,u,m,p
    r0=MAT[rock][0]; us=MAT[rock][-1]*Ts
    # the surface: P=0 at u=us -> rho_s
    rs=brentq(lambda r:P(rock,r,us),.5*r0,1.2*r0) 
    # rock isentrope: u(rho)
    rr=np.linspace(rs,4*r0,20000); uu=[us]
    for k in range(len(rr)-1):
        h=rr[k+1]-rr[k]; k1=P(rock,rr[k],uu[-1])/rr[k]**2; q=uu[-1]+.5*h*k1; rm=rr[k]+.5*h
        uu.append(uu[-1]+h*P(rock,rm,q)/rm**2)
    uu=np.array(uu); pp=np.array([P(rock,a,b) for a,b in zip(rr,uu)])
    # iron isentrope through P=0 at the same T
    ui=MAT['iron'][-1]*Ts; ri=brentq(lambda r:P('iron',r,ui),.5*7860,1.2*7860)
    r2=np.linspace(ri,3*7860,20000); u2=[ui]
    for k in range(len(r2)-1):
        h=r2[k+1]-r2[k]; k1=P('iron',r2[k],u2[-1])/r2[k]**2; q=u2[-1]+.5*h*k1; rm=r2[k]+.5*h
        u2.append(u2[-1]+h*P('iron',rm,q)/rm**2)
    u2=np.array(u2); p2=np.array([P('iron',a,b) for a,b in zip(r2,u2)])
    def out(pc,full=False):
        def g1(r,y):
            rho=np.interp(y[0],p2,r2) if y[1]<fe*M else np.interp(y[0],pp,rr)
            return [-G*y[1]/r**2*rho if r>1 else 0,4*np.pi*r*r*rho]
        ev=lambda r,y:y[0]; ev.terminal=True
        s=solve_ivp(g1,(1.,3e7),[pc,0],events=ev,rtol=1e-6,max_step=2e4)
        return s if full else s.y[1,-1]-M
    pc=brentq(out,2e10,2e12,rtol=1e-6)
    s=out(pc,True); k=np.searchsorted(s.y[1],fe*M)
    pcmb=s.y[0,k]
    print(rock,M/ME,'R',s.t[-1]/RE,'Rcore',s.t[k]/RE,'rho_c',np.interp(pc,p2,r2),'Pc GPa',pc/1e9,'cmb P',pcmb/1e9,'iron',np.interp(pcmb,p2,r2),'rock',np.interp(pcmb,pp,rr),'surface rho',rs, 'u cmb',np.interp(pcmb,pp,uu),'uc',np.interp(pc,p2,u2))
    return s
for rock in ['olivine','basalt','granite']:
    for M in (.887,.133): planet(M*ME,.3,1000,rock)
