import numpy as np
from scipy.ndimage import uniform_filter,median_filter
from scipy.signal import find_peaks
MM=1.6*695.7/699; cen={'quiet':(.41,-.45),'usual':(.01,.34),'active':(.26,-.31)}
for n in('quiet','usual','active'):
    D={}
    for w in('304','171'):
        z=np.load(f'{n}{w}.npz'); T,S,d=z['T'],z['S'],z['disc']; g=d>0.93*np.median(d); T,S=T[g],S[g]; N=S.shape[1]; i,j=[int((v+.8)/1.6*(N-1)) for v in cen[n][::-1]]; k=int(130/MM)
        B=S[:,i-k:i+k+1,max(j-k,0):j+k+1]; keep=np.round(T-T[0])%4==0; D[w]=(T[keep]-T[0],B[keep]); r=B[keep].mean((1,2)); t=T[keep]-T[0]
        q=r/np.median(r); print(n,w,'time within 5%% of median %.2f, within 10%% %.2f, over +10%% %.3f, over +30%% %.3f'%((abs(q-1)<.05).mean(),(abs(q-1)<.1).mean(),(q>1.1).mean(),(q>1.3).mean()))
        base=np.array([np.percentile(q[max(0,a-15):a+16],20) for a in range(len(q))]); p,_=find_peaks(q/base-1,height=.06,prominence=.05,distance=2)
        for a in p:
            h=q[a]-base[a]; l=a
            while l>0 and q[l]>base[a]+.1*h: l-=1
            m=a
            while m<len(q)-1 and q[m]>base[a]+.5*h: m+=1
            e=a
            while e<len(q)-1 and q[e]>base[a]+.2*h: e+=1
            print('   %s peak at %5.1f h +%3.0f%% rise %d half after %d, to a fifth after %d min'%(w,t[a]/60,100*h/base[a],t[a]-t[l],t[m]-t[a],t[e]-t[a]))
    # restlessness before a flare, and what the flare leaves behind
    t,B=D['304']; L=np.log(np.maximum(uniform_filter(B,(0,3,3)),.01)); rest=np.r_[np.nan,[np.mean(abs(L[a]-L[a-1])>np.log(1.25)) for a in range(1,len(L))]]
    if n=='active':
        for h in(5.4,7.45,13.8,16.5):
            a=np.argmin(abs(t-h*60)); f=lambda x,y:np.nanmean(rest[a+x//4:a+y//4]); print('  flare',h,'restless share, 120-60 before %.4f, 60-30 %.4f, 30-6 %.4f, after 60-120 %.4f; median %.4f'%(f(-120,-60),f(-60,-30),f(-30,-6),f(60,120),np.nanmedian(rest)))
        t,B=D['171']; H=np.log(np.maximum(uniform_filter(B,(0,3,3)),.01)); H=H-np.stack([uniform_filter(x,39) for x in H]); lag=30
        c=np.array([np.corrcoef(H[a].ravel(),H[a+lag].ravel())[0,1] for a in range(len(H)-lag)]); dim=np.array([(uniform_filter(B[a+lag],3)<.7*uniform_filter(B[a],3)).mean() for a in range(len(B)-lag)])
        for h in(4.9,13.3): a=np.argmin(abs(t-h*60)); print('  171 likeness over the flare at',h,'%.2f'%c[a],'median of all 2 h steps %.2f'%np.median(c),'share of region dimmed by 30%%: %.3f, median %.3f'%(dim[a],np.median(dim)))
