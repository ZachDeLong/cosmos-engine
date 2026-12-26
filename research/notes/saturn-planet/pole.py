# the two poles from close by, on a plane round the pole
from mosaic import *
from reg import shift
import sys
PS=.04; PR=800
yy,xx=np.mgrid[-PR:PR,-PR:PR]+.5
COL=np.hypot(xx,yy)*PS; ANG=np.arctan2(yy,xx)
def ll(pole): return np.radians(pole*(90-COL)),(ANG if pole>0 else -ANG)
def atll(g,d,la,lo,dx,dy,order=3):
    n=np.stack([np.cos(la)*np.cos(lo),np.cos(la)*np.sin(lo),np.sin(la)],-1)
    q=np.array([A*A,A*A,B*B]); P=n*q; P/=np.sqrt((n*n*q).sum(-1))[...,None]
    e=np.array(g['sc']); s=np.array(g['sun']); v=e-P; v/=np.linalg.norm(v,axis=-1,keepdims=True)
    mu=(n*v).sum(-1); mu0=(n*s).sum(-1); x,y,_=project(g,P,dx,dy); N=g['size']
    ok=(mu>.15)&(mu0>.06)&(x>4)&(x<N-5)&(y>4)&(y<N-5)
    vv=-v; tr=-e[2]/np.where(np.abs(vv[...,2])<1e-9,1e-9,vv[...,2]); q2=e[:2]+vv[...,:2]*tr[...,None]; r=np.hypot(q2[...,0],q2[...,1]); dist=np.linalg.norm(e-P,axis=-1)
    ok&=~((tr>0)&(tr<dist)&(r>70000)&(r<141500))
    val=np.zeros(mu.shape,np.float32); val[ok]=map_coordinates(d,[y[ok],x[ok]],order=order); return val,mu,mu0,ok
def pic(a):
    k,dx,dy,pole,t0,turn=a; g=G[k]; d=clean2(clean(vicar(S+'cal/'+g['obs']+'/'+k)[1])).astype(np.float32)
    la,lo=ll(pole); lat=np.degrees(la); lo=lo+np.radians(turn(lat))*(g['hour']-t0)
    v,mu,mu0,ok=atll(g,d,la,lo,dx,dy); ok&=v>.002
    l=np.where(ok,np.log(np.maximum(v,1e-3)/law(mu,mu0,g['filter'],phase(g))),0)
    return l.astype(np.float32),ok,mu.astype(np.float32),mu0.astype(np.float32)
def eddy(l,ok,s=30):
    w=ok.astype(np.float32); lo=gaussian_filter(l*w,s)/np.maximum(gaussian_filter(w,s),1e-3); e=np.where(ok,l-lo,0)
    return gaussian_filter(e,1.2)*(gaussian_filter(w,s/2)>.9), (gaussian_filter(w,s/2)>.9)
def jac(g,pole,dx,dy):
    # picture pixels for a step of one cell on the plane, at the middle of what is seen
    la,lo=ll(pole); i=slice(200,1400,50); L,O=la[i,i],lo[i,i]
    def xy(L,O):
        n=np.stack([np.cos(L)*np.cos(O),np.cos(L)*np.sin(O),np.sin(L)],-1); q=np.array([A*A,A*A,B*B]); P=n*q/np.sqrt((n*n*q).sum(-1))[...,None]; x,y,_=project(g,P,dx,dy); return x,y
    x0,y0=xy(la[800:801,800:801],lo[800:801,800:801]); xa,ya=xy(la[800:801,825:826],lo[800:801,825:826]); xb,yb=xy(la[825:826,800:801],lo[825:826,800:801])
    return np.array([[xa[0,0]-x0[0,0],xb[0,0]-x0[0,0]],[ya[0,0]-y0[0,0],yb[0,0]-y0[0,0]]])/25
def still(lat): return lat*0
def run(obs,pole,flt,pool,rounds=5,turn=still,start=None,every=1):
    ks=sorted(k for k in G if G[k]['obs']==obs and G[k]['filter']==flt)[::every]; t0=np.mean([G[k]['hour'] for k in ks]); pos={k:np.array(start[k] if start else [0.,0.],float) for k in ks}; first=np.mean(list(pos.values()),0)
    for it in range(rounds):
        P_=list(pool.map(pic,[(k,*pos[k],pole,t0,turn) for k in ks])); E=[eddy(p[0],p[1]) for p in P_]
        num=sum(e*w for e,w in E); den=sum(w.astype(np.float32) for _,w in E); mv={}
        for k,(e,w) in zip(ks,E):
            d=den-w; ref=np.where(d>0,(num-e*w)/np.maximum(d,1),0); both=(d>0)&w
            if both.sum()<40000: mv[k]=None; continue
            ys,xs=np.where(both); sl=(slice(ys.min(),ys.max()+1),slice(xs.min(),xs.max()+1))
            di,dj,pk=shift(ref[sl],(d>0)[sl],e[sl],w[sl],25 if it==0 else 10)
            J=jac(G[k],pole,*pos[k]); st=-J@np.array([dj,di]); mv[k]=(st,pk); pos[k]=pos[k]+st*.7
        ok=[k for k in ks if mv[k] is not None]; m=np.mean([pos[k] for k in ok],0)-first
        for k in ks: pos[k]=pos[k]-m if mv[k] is not None else pos[k]*0
        print(obs,flt,'round',it,'step %.2f'%np.mean([np.hypot(*mv[k][0]) for k in ok]),'match %.2f'%np.median([mv[k][1] for k in ok]),'alone',len(ks)-len(ok),flush=True)
    # where the pole is: rings of the mean picture should be even
    return ks,pos,t0
if __name__=='__main__':
    which=sys.argv[1]
    with P(2) as p:
        obs,pole,kw={'s':('ISS_068SA_POLEMAP001',-1,dict(turn=wind)),'n':('ISS_267SA_NPOLMAP002',1,dict(every=2))}[which]
        if which=='s': kw['start']={k:G[k]['fit'][:2] for k in G if G[k]['obs']==obs}
        ks,pos_,t0=run(obs,pole,'RED',p,**kw)
        for k in ks: print('  ',k[:11],pos_[k].round(2))
        json.dump({k:v.tolist() for k,v in pos_.items()},open(S+f'pos_pole_{which}.json','w'))
        num=den=0
        for k,(l,ok,mu,mu0) in zip(ks,p.map(pic,[(k,*pos_[k],pole,t0,kw.get('turn',still)) for k in ks])):
            e,w=eddy(l,ok,40); w=w*(mu*np.clip(mu0*3,0,1))**2; num=num+e*w; den=den+w
            print(k[:11],'cover %.2f'%ok.mean(),'phase %.0f'%phase(G[k]),'hour %.2f'%(G[k]['hour']-t0))
        from PIL import Image
        Image.fromarray((np.clip(.5+np.where(den>1e-3,num/np.maximum(den,1e-3),0)*8,0,1)*255).astype('u1')).save(S+f'../out/pole_{which}.png')
