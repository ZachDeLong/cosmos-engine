# Where does a steady thin disc become unstable under its own weight (Toomre's Q = 1)?
# Goodman 2003 (astro-ph/0201001), eqs. 1, 2, 4, 5 with gas and radiation pressure together.
from math import pi,sqrt,log,exp
G,c,k,mh,sb=6.674e-8,2.998e10,1.3807e-16,1.6726e-24,5.6704e-5; a=4*sb/c; Msun=1.989e33
def Q(M,l,eta,al,b,r,kap=.4,mu=.6):       # r in GM/c^2
    m=M*Msun; R=r*G*m/c**2; W=sqrt(G*m/R**3); Md=4*pi*G*m*l/(kap*c*eta)
    Te4=3*G*m*Md/(8*pi*sb*R**3)
    def end(T):                             # what is left over for a middle temperature T
        S=2*T**4/(kap*Te4)                  # eq. 4
        A=k*T/(mu*mh); B=a*T**4/3*2/S/W     # cs^2 = A + p_rad/rho, rho = S W/(2 cs)
        cs=(B+sqrt(B*B+4*A))/2
        be=A/cs**2
        return 3*pi*al*be**b*cs*cs*S/W-Md,cs,S,be
    lo,hi=1e1,1e9
    for _ in range(200):
        mid=sqrt(lo*hi)
        if end(mid)[0]>0: hi=mid
        else: lo=mid
    _,cs,S,be=end(lo); return cs*W/(pi*G*S),be,cs/W/R,lo,Te4**.25
def edge(*p):
    lo,hi=1.5,1e6
    if Q(*p,lo)[0]<1: return lo
    for _ in range(100):
        m=sqrt(lo*hi)
        if Q(*p,m)[0]>1: lo=m
        else: hi=m
    return lo
print("check Goodman eq 9, M=1e8 l=1 eta=.1 alpha=.3 b=0: 4200 printed, here %.0f"%edge(1e8,1,.1,.3,0))
print("check Goodman eq 9, M=1e9 l=.1 eta=.1 alpha=.3 b=0: %.0f printed, here %.0f"%(4200*(.01/10)**(2/9),edge(1e9,.1,.1,.3,0)))
for M,l in((1e8,.01),(1e8,.1)):
    print("check King eq 4 (gas only), M=%g l=%g: %.0f printed, here b=1 %.0f"%(M,l,3e16*l**(-8/27)*(M/1e8)**(1/27)/(1.4766e5*M),edge(M,l,.1,.1,1)))
for n,M,l,eta in(("giant",4e10,.01,.0572),("giant, spin .9",4e10,.01,.156),("quasar of the game",1e9,.1,.104),("giant, 1e10",1e10,.01,.0572),("giant, 1e10, .003",1e10,.003,.0572)):
    print(n,"King %.0f"%(3e16*(eta/.1)**(8/27)*l**(-8/27)*(M/1e8)**(1/27)/(1.4766e5*M)))
    for b in(0,1):
        for al in(.01,.1,.3):
            e=edge(M,l,eta,al,b); q=Q(M,l,eta,al,b,e)
            print("   viscosity by %s pressure, alpha %.2f: Q=1 at %4.0f GM/c2; gas share of pressure %.2f, h/r %.4f, middle %.0f K, surface %.0f K; Q at 23.5: %.2g, at 90: %.2g, at 200: %.2g"%(("all","gas")[b],al,e,q[1],q[2],q[3],q[4],*[Q(M,l,eta,al,b,x)[0] for x in(23.5,90,200)]))
