# the light of the brightest region over a day, ours beside the real one, on one ruler
import numpy as np,gc
from scipy.signal import find_peaks
from scipy.ndimage import uniform_filter
MM=1.6*695.7/699; out={}
def region(S):
    m=S[::6].mean(0); k=int(130/MM); u=uniform_filter(m,2*k+1,mode='constant'); i,j=np.unravel_index(u.argmax(),u.shape); return i,j,k
def curve(p,c=None):
    z=np.load(p); T,S,d=z['T'],z['S'],z['disc']; g=d>0.93*np.median(d); T,S,d=T[g],S[g],d[g]; T=T-T[0]
    keep=np.round(T)%4==0; T,S,d=T[keep],S[keep],d[keep]
    if c is None: i,j,k=region(S)
    else: N=S.shape[1]; i,j=[int((v+.8)/1.6*(N-1)) for v in c[::-1]]; k=int(130/MM)
    B=S[:,max(0,i-k):i+k+1,max(0,j-k):j+k+1]; r=B.mean((1,2)); l=np.log(np.maximum(uniform_filter(B,(0,3,3)),.01))
    jump=np.array([(abs(l[a]-l[a-1])>np.log(1.25)).mean() for a in range(1,len(l))]); return T,r,d,jump,(i,j)
def peaks(q,h=.06):
    base=np.array([np.percentile(q[max(0,a-15):a+16],20) for a in range(len(q))]); return find_peaks(q/base-1,height=h,prominence=h*.8,distance=2)[0],base
for n,p,c in(('real quiet','quiet304.npz',(.41,-.45)),('real ordinary','usual304.npz',(.01,.34)),('real very active','active304.npz',(.26,-.31)),('ours quiet','g/d-quiet.npz',None),('ours usual','g/d-usual.npz',None),('ours very','g/d-very.npz',None),('old usual','n-usual.npz',None),('old very','n-very.npz',None)):
    T,r,d,j,at=curve(p,c); q=r/np.median(r); e=d/np.median(d); a,_=peaks(q); b,_=peaks(e,.02); h=T[-1]/60
    rng=lambda v,m:np.median([v[(T>=t)&(T<t+m)].max()/v[(T>=t)&(T<t+m)].min() for t in np.arange(0,T[-1]-m+1,30)]) if m<T[-1] else v.max()/v.min()
    print('%-17s region %s | range 1/6/24 h %.2f %.2f %.2f | disc %.2f %.2f %.2f | within 10%% %.2f, over +30%% %.3f | peaks >=6%% %d, >=15%% %d, >=50%% %d a day; disc >=2%% %d | step to step (4 min) sd region %.4f disc %.4f | restless share median %.3f'%(n,at,rng(q,60),rng(q,360),q.max()/q.min(),rng(e,60),rng(e,360),e.max()/e.min(),(abs(q-1)<.1).mean(),(q>1.3).mean(),len(a),len(peaks(q,.15)[0]),len(peaks(q,.5)[0]),len(b),np.std(np.diff(np.log(q))),np.std(np.diff(np.log(e))),np.median(j)),flush=True)
    out[n+' T']=T; out[n]=q; out[n+' disc']=e; gc.collect()
np.savez('g/day-curves',**out)
