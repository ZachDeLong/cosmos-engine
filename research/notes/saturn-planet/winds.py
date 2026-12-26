from work import WORK
import numpy as np
S=WORK+'dl/'
def profile():
    R=np.load(S+'wind2.npy'); L=[];V=[]
    for la in np.arange(73.5,-70,-1.5):
        m=(np.abs(R[:,0]-la)<.9); a=R[m&(R[:,5]==0),1]; b=R[m&(R[:,5]==1),1]
        if len(a)>5: v=np.median(a)
        elif 3<la<16 and len(b)>8: v=np.median(b)
        else: continue
        L.append(la);V.append(v)
    L=np.array(L)[::-1];V=np.array(V)[::-1]
    V=np.convolve(np.r_[V[0],V,V[-1]],[.2,.6,.2],'valid')
    # not measured here: the poles, where winds are of polar vortices; seen from outside they turn slowly
    L=np.r_[-90,-80,L,80,90]; V=np.r_[0,0,V,0,0]
    return L,V
_L,_V=profile()
def wind(lat): return np.interp(lat,_L,_V)
if __name__=='__main__':
    for a,b in zip(_L,_V): print(f'{a:.1f}:{b:.3f}',end=' ')
