from mapit import *
import sys,warnings; warnings.simplefilter('ignore')
ST=.1
def hp(f,ok,sm=.8,big=12,eddy=False):
    f=np.where(ok,f,np.nan)
    if eddy: f=f/np.nanmedian(f,1)[:,None]-1
    a=np.nan_to_num(f); w=np.isfinite(f).astype(float)
    big_=(big,big*2)
    lo=gaussian_filter(a,big_,mode=('nearest','wrap'))/np.maximum(gaussian_filter(w,big_,mode=('nearest','wrap')),1e-3)
    h=np.where(w>0,a-lo,0)
    if not eddy: h=h/np.maximum(lo,1e-3)
    h=gaussian_filter(h,sm,mode=('nearest','wrap'))
    er=gaussian_filter(w,big*.35,mode=('nearest','wrap'))>.93
    return np.where(er,h,0),er
def layer(g,dx,dy,eddy=True,wind=None,t0=None,latr=(-90,90)):
    _,d=vicar(S+'cal/'+g['obs']+'/'+g['file']); d=clean(d)
    rows,v,mu,mu0,ok=tomap(g,d,ST,dx,dy,wind=wind,t0=t0,latr=latr); ok&=(mu>.2)&(mu0>.06)
    f=zonal_flat(v,mu,mu0,ok,KF[g['filter']])
    h,er=hp(f,ok,eddy=eddy)
    H=np.zeros((1800,3600),np.float32); W=H*0; M=H*0
    H[rows]=h; W[rows]=er*np.clip((mu-.15)*2,0,1)*np.clip((mu0-.05)*4,0,1); 
    return H,W
def shift(a,wa,b,wb,maxs=25):
    """shift (dlat rows, dlon cols) of b against a, normalised masked correlation"""
    f=np.fft.rfft2; n=a.shape; sh=(max(n[0]*2,n[0]+2*maxs+2),n[1]*2)
    F=lambda x:np.fft.rfft2(x,sh)
    w=np.minimum(1,1)
    A=F(a*wa); Bc=np.conj(F(b*wb)); num=np.fft.irfft2(A*Bc,sh)
    da=np.fft.irfft2(F(a*a*wa)*np.conj(F(wb)),sh); db=np.fft.irfft2(F(wa)*np.conj(F(b*b*wb)),sh)
    c=num/np.sqrt(np.maximum(da,1e-12)*np.maximum(db,1e-12))
    ov=np.fft.irfft2(F(wa*1.)*np.conj(F(wb*1.)),sh); c=np.where(ov>.4*ov.max(),c,-1)
    c=np.roll(c,(maxs,maxs),(0,1))[:2*maxs+1,:2*maxs+1]
    i,j=np.unravel_index(np.argmax(c),c.shape); pk=c[i,j]
    if 0<i<2*maxs and 0<j<2*maxs:
        q=lambda m,z,p:.5*(m-p)/(m-2*z+p)
        di,dj=q(c[i-1,j],c[i,j],c[i+1,j]),q(c[i,j-1],c[i,j],c[i,j+1]); i=i+di; j=j+dj
    return i-maxs,j-maxs,pk
def windows(W1,W2,dlat=160,dlon=400,minfrac=.6):
    out=[]
    for r in range(0,1800-dlat+1,dlat//2):
        for c in range(0,3600,dlon//2):
            cc=np.arange(c,c+dlon)%3600
            if (np.minimum(W1[r:r+dlat][:,cc],W2[r:r+dlat][:,cc])>.05).mean()>minfrac: out.append((r,cc))
    return out
def offsets(Ha,Wa,Hb,Wb,g,dx,dy,dlat=160,dlon=400,minpk=.25,maxs=25):
    """what (dx,dy) image shift of g makes its layer b fit a"""
    lat,lon=grid(ST); rowsM=[];rhs=[];ws=[];info=[]
    for r,cc in windows(Wa,Wb,dlat,dlon):
        sl=np.ix_(range(r,r+dlat),cc)
        di,dj,pk=shift(Ha[sl],Wa[sl]>.05,Hb[sl],Wb[sl]>.05,maxs)
        if pk<minpk or abs(di)>maxs-1 or abs(dj)>maxs-1: continue
        la=lat[r+dlat//2]; lo=lon[cc[dlon//2]]
        # b must move by (di,dj) cells: place at (la,lo) in b's map is truly at (la - di*ST, lo + dj*ST)
        def xy(la,lo):
            la,lo=np.radians(la),np.radians(lo); n=np.array([np.cos(la)*np.cos(lo),np.cos(la)*np.sin(lo),np.sin(la)]); q=np.array([A*A,A*A,B*B]); P=n*q/np.sqrt((n*n*q).sum()); x,y,_=project(g,P[None]); return np.array([x[0],y[0]])
        ddx,ddy=xy(la,lo)-xy(la-di*ST,lo+dj*ST)
        rowsM.append((ddx,ddy)); ws.append(pk); info.append((la,lo,di,dj,pk))
    if len(rowsM)<1: return None
    r=np.array(rowsM); w=np.array(ws)**2
    m=np.array([np.median(r[:,0]),np.median(r[:,1])])
    for _ in range(10):
        q=np.hypot(*(r-m).T); ww=w/(1+(q/1.)**2); m=(r*ww[:,None]).sum(0)/ww.sum()
    return m,np.sqrt(((r-m)**2*ww[:,None]).sum(0)/ww.sum()),len(r),np.array(info)
