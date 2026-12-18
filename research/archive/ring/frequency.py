"""Offline numerical check only. Run with Python, numpy and scipy."""
import os
for key in ['OPENBLAS_NUM_THREADS','MKL_NUM_THREADS','OMP_NUM_THREADS']: os.environ[key]='1'
import numpy as np
from scipy.integrate import solve_ivp
from scipy.interpolate import RectBivariateSpline
import sys
mu=float(sys.argv[1])
omega=np.sqrt(1+mu)
period=2*np.pi/omega
times=np.array([10,25] if mu==1e-5 else [10,25])*period
rng=np.random.default_rng(20261217)
def grid(n,m):
    return np.meshgrid(np.linspace(.55**-1.5,.85**-1.5,n)**(-2/3),np.arange(m)*2*np.pi/m,indexing='ij')
R,A=grid(257,32)
rtest=np.sqrt(rng.uniform(.55**2,.85**2,4096))
atest=rng.uniform(0,2*np.pi,4096)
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
    x=(rtest**-1.5-.55**-1.5)*(len(b)-1)/(.85**-1.5-.55**-1.5)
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
print('periods nodes method p99_relative max_relative RMS_error_over_RMS_moon_signal p99_radial_error_over_r')
for t,z in zip(times,pos):
    rot=np.exp(1j*(a+t*r**-1.5))
    free=rot*r
    actual=z[R.size:]
    signal=actual-free[R.size:]
    def report(count,name,estimate):
        err=abs(estimate-actual)/rtest
        print('%5.2f %5d %10s %.5g %.5g %.5g %.5g'%(t/period,count,name,np.quantile(err,.99),max(err),np.linalg.norm(estimate-actual)/np.linalg.norm(signal),np.quantile(abs(abs(estimate)-abs(actual))/rtest,.99)))
    report(0,'no_moon',free[R.size:])
    for step,sa in [(4,4),(2,2),(1,1)]:
        n=R[::step,::sa].size
        report(n,'residual',(rtest+predict((z-free)/rot,step,sa))*rot[R.size:])
        if step==1: report(n,'raw',predict(z,step,sa))
