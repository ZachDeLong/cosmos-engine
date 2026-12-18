"""Offline numerical check only. Run with Python, numpy and scipy."""
import os
for key in ['OPENBLAS_NUM_THREADS','MKL_NUM_THREADS','OMP_NUM_THREADS']: os.environ[key]='1'
import numpy as np
from scipy.integrate import solve_ivp
from scipy.interpolate import RectBivariateSpline
import sys, csv
from pathlib import Path
if os.name=='nt':
    import ctypes
    ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(),0x4000)
mu=float(sys.argv[1])
omega=np.sqrt(1+mu)
period=2*np.pi/omega
times=np.arange(1,21 if mu==1e-5 else 11)*period
rng=np.random.default_rng(731719)
def grid(n,m):
    return np.meshgrid(np.linspace(.55,.85,n),np.arange(m)*2*np.pi/m,indexing='ij')
R,A=grid(129,64)
rtest=np.sqrt(rng.uniform(.55**2,.85**2,12288))
atest=rng.uniform(0,2*np.pi,12288)
r=np.r_[R.ravel(),rtest]
a=np.r_[A.ravel(),atest]
def solve(r,a,tol):
    x,y=r*np.cos(a),r*np.sin(a)
    u,v=-y*r**-1.5,x*r**-1.5
    def rhs(t,s):
        x,y,u,v=s.reshape(4,-1)
        X,Y=np.cos(omega*t),np.sin(omega*t)
        d,e=X-x,Y-y
        g=(x*x+y*y)**-1.5
        h=mu*(d*d+e*e)**-1.5
        return np.concatenate([u,v,-g*x+h*d-mu*X,-g*y+h*e-mu*Y])
    s=solve_ivp(rhs,[0,times[-1]],np.concatenate([x,y,u,v]),method='DOP853',rtol=tol,atol=tol*.01,t_eval=times)
    assert s.success
    x,y,u,v=s.y.reshape(4,-1,len(times))
    return (x+1j*y).T
pos=solve(r,a,1e-12)
fine=solve(rtest[:256],atest[:256],3e-14)
print('refinement max relative',np.max(abs(fine-pos[:,R.size:R.size+256])/rtest[:256]))

def predict(data,step,sa):
    b=data[:R.size].reshape(R.shape)[::step,::sa]
    x=(rtest-.55)*(len(b)-1)/.3
    y=atest*b.shape[1]/(2*np.pi)
    def weights(u,hi):
        i=np.floor(u).astype(int)-1
        if hi: i=i.clip(0,hi-4)
        d=u-i
        w=np.array([-(d-1)*(d-2)*(d-3)/6,d*(d-2)*(d-3)/2,-d*(d-1)*(d-3)/2,d*(d-1)*(d-2)/6])
        return i,w
    i,w=weights(x,len(b))
    j,v=weights(y,0)
    return sum(w[k]*v[l]*b[i+k,(j+l)%b.shape[1]] for k in range(4) for l in range(4))

# First 8192 labels are the blind audit, final 4096 form a disjoint probe pool.
errors=[]
for t,z in zip(times,pos):
    rot=np.exp(1j*(a+t*r**-1.5))
    est=(rtest+predict((z-rot*r)/rot,1,1))*rot[R.size:]
    errors.append(abs(est-z[R.size:])/rtest)
E=np.array(errors)
audit=E[:,:8192]
pool=E[:,8192:]
q=np.quantile(audit,.99,axis=1)
fail=q>=.001
print('mass',mu,'blind p99, percent',np.round(100*q,4))
print('first observed miss', np.flatnonzero(fail)[0]+1 if fail.any() else 'none')
tag='light' if mu==1e-5 else 'heavy'
out=Path(__file__).parent
np.savez_compressed(out/(tag+'.npz'),errors=E,mass=mu,initial_radius=rtest,initial_angle=atest)
rng=np.random.default_rng(7521)
trials=1000
with open(out/(tag+'.csv'),'w',newline='') as f:
    rows=csv.writer(f)
    rows.writerow(['period','blind_p99_fraction','blind_exceedance_fraction','n','rule','fraction_alerted','fraction_alerted_by_period'])
    for n in [64,256,512]:
        ix=np.array([rng.choice(pool.shape[1],n,replace=False) for _ in range(trials)])
        obs=pool[:,ix]
        for rule,alert in [('p99',np.quantile(obs,.99,axis=2)>=.001),('any',obs.max(axis=2)>=.001),('early',np.quantile(obs,.99,axis=2)>=.00075)]:
            seen=np.maximum.accumulate(alert,axis=0)
            first=np.flatnonzero(fail)[0] if fail.any() else len(times)
            print(n,rule,'alert by first failure',seen[first].mean() if first<len(times) else None,'alerted earlier',seen[first-1].mean() if first else None, 'median first alert',np.median(np.where(seen.any(axis=0),1+seen.argmax(axis=0),len(times)+1)))
            for i in range(len(times)):
                rows.writerow([i+1,q[i],(audit[i]>=.001).mean(),n,rule,alert[i].mean(),seen[i].mean()])
