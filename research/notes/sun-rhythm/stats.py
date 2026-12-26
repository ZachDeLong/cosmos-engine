import sys,numpy as np
from scipy.ndimage import uniform_filter,label,median_filter
MM=1.6*695.7/699
def win(x,T,h):
    # median and 90% of max/min over windows of h hours
    a=[]
    for t in np.arange(T[0],T[-1]-h*60+1,max(10,h*10)):
        y=x[(T>=t)&(T<=t+h*60)]; a.append(y.max()/y.min())
    return '%.2f..%.2f'%(np.median(a),np.percentile(a,90)) if a else '-'
for n in sys.argv[1:]:
    z=np.load(n+'.npz'); T,S,disc=z['T'],z['S'],z['disc']; med=np.median(S,0); N=S.shape[1]
    y,x=np.mgrid[-.8:.8:N*1j,-.8:.8:N*1j]; ok=x*x+y*y<.76**2
    w=int(130/MM); sm=uniform_filter(np.where(ok,med,0),2*w+1); c=np.unravel_index(np.argmax(np.where(x*x+y*y<.62**2,sm,0)),sm.shape)
    print('==',n,'T span h',(T[-1]-T[0])/60,'region centre (R)',x[c].round(2),y[c].round(2),'%d Mm box'%(2*w*MM))
    b=(slice(None),slice(max(c[0]-w,0),c[0]+w+1),slice(max(c[1]-w,0),c[1]+w+1)); reg=S[b].mean((1,2)); base=np.percentile(S[b],10)
    print('disc max/min  1h %s 6h %s 24h %.2f sd %.3f'%(win(disc,T,1),win(disc,T,6),disc.max()/disc.min(),np.std(np.log(disc))))
    print('region        1h %s 6h %s 24h %.2f sd %.3f'%(win(reg,T,1),win(reg,T,6),reg.max()/reg.min(),np.std(np.log(reg))))
    # small patches 8 Mm
    k=5; P=S[:, :N//k*k,:N//k*k].reshape(len(S),N//k,k,N//k,k).mean((2,4)); okp=ok[k//2::k,k//2::k][:N//k,:N//k]
    rp=np.zeros_like(okp); rp[max(c[0]-w,0)//k:(c[0]+w)//k,max(c[1]-w,0)//k:(c[1]+w)//k]=1; bright=np.median(P,0); hi=rp&okp&(bright>np.percentile(bright[rp&okp],70)); q=okp&~rp
    for nm,mk in(('bright patches of region',hi),('elsewhere',q)):
        X=P[:,mk]; out=[]
        for h in(1,6,24):
            a=[]
            for t in np.arange(T[0],T[-1]-h*60+1,h*30 if h<24 else 1e9):
                s=X[(T>=t)&(T<=t+h*60)]; a.append(np.log(np.maximum(s.max(0),1e-3)/np.maximum(s.min(0),1e-3)))
            a=np.exp(np.concatenate(a)); out.append('%dh x%.2f (90%% x%.2f)'%(h,np.median(a),np.percentile(a,90)))
        print(' 8 Mm patches, max/min,',nm,'; '.join(out))
    # change at lags
    L=np.log(np.maximum(uniform_filter(S,(0,3,3)),1e-2)); H=L-np.stack([uniform_filter(l,39) for l in L])
    r=np.zeros_like(ok); r[max(c[0]-w,0):c[0]+w+1,max(c[1]-w,0):c[1]+w+1]=1
    for nm,mk in(('region',ok&r),('elsewhere',ok&~r)):
        for lag in(2,4,20,60,240,720):
            i=[(a,np.argmin(abs(T-T[a]-lag))) for a in range(0,len(T),7)]; i=[p for p in i if abs(T[p[1]]-T[p[0]]-lag)<.6]
            if not i: continue
            d=np.array([[(abs(L[b_][mk]-L[a][mk])>np.log(f)).mean() for f in(1.1,1.25,1.5,2)]+[np.corrcoef(H[a][mk],H[b_][mk])[0,1]] for a,b_ in i])
            print('  %-9s lag %3d min: changed >10%% %.2f >25%% %.3f >50%% %.3f x2 %.4f  likeness %.2f'%((nm,lag)+tuple(d.mean(0))))
    # brightenings: patches over 1.4 x their own median of +-1.5 h
    even=np.r_[True,np.diff(T)>3.5]; E=P[np.round(T-T[0])%4==0]; md=np.stack([np.median(E[max(0,i-22):i+23],0) for i in range(len(E))])
    for f in(1.4,2.0):
        on=(E/np.maximum(md,1e-3)>f)&okp; lab,m=label(on,np.ones((3,3,3))); 
        if m==0: continue
        from scipy.ndimage import find_objects
        o=find_objects(lab); life=np.array([(s[0].stop-s[0].start)*4 for s in o]); hrs=(T[-1]-T[0])/60
        print('  brightenings > x%.1f: share of area %.4f, %.0f an hour on this %.0f%% of the disc, life q50 %d q90 %d min, those over 4 min: %.0f/h q50 %d'%(f,on[:,okp].mean(),m/hrs,100*.76**2,np.median(life),np.percentile(life,90),(life>4).sum()/hrs,np.median(life[life>4])))
