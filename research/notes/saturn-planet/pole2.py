# centre the poles on their own rings, and lay the pictures of August 2008 on those of May by them
from pole import *
from PIL import Image
def mosaic_(ks,pos_,pole,t0,turn,p):
    num=np.zeros((2*PR,2*PR),np.float32); den=num.copy()
    for l,ok,mu,mu0 in p.map(pic,[(k,*pos_[k],pole,t0,turn) for k in ks]):
        e,w=eddy(l,ok,40); w=(w*(mu*np.clip(mu0*3,0,1))**2).astype(np.float32); num+=e.astype(np.float32)*w; den+=w
    return np.where(den>1e-3,num/np.maximum(den,1e-3),0),den
def rings(E,den,cx=0,cy=0,rmax=700):
    r=np.hypot(xx-cx,yy-cy); i=r.astype(int); m=(den>1e-3)&(i<rmax)
    s=np.bincount(i[m],E[m],rmax)/np.maximum(np.bincount(i[m],minlength=rmax),1); n=np.bincount(i[m],minlength=rmax)
    s=np.where(n>60,s,0); return s,r
def center(E,den,rmin,rmax):
    c=np.zeros(2)
    for _ in range(12):
        s,_r=rings(E,den,*c); R=np.interp(np.hypot(xx-c[0],yy-c[1]),np.arange(700)+.5,s); m=(den>1e-3)&(np.hypot(xx,yy)<rmax)&(np.hypot(xx,yy)>rmin)
        sl=(slice(PR-rmax,PR+rmax),)*2
        di,dj,pk=shift(E[sl],m[sl],R[sl],np.ones_like(m)[sl],12); c+=np.array([dj,di])*.8
        if np.hypot(di,dj)<.05: break
    return c,pk
if __name__=='__main__':
    out={}
    with P(2) as p:
        # north
        pn={k:np.array(v) for k,v in json.load(open(S+'pos_pole_n.json')).items()}; kn=[k for k in sorted(pn) if np.hypot(*pn[k])>0]
        t0=np.mean([G[k]['hour'] for k in kn]); E,d=mosaic_(kn,pn,1,t0,still,p); c,pk=center(E,d,0,170); print('north eye at',c.round(2),'match',round(float(pk),2))
        for k in kn: pn[k]=pn[k]-jac(G[k],1,*pn[k])@(-c)
        E,d=mosaic_(kn,pn,1,t0,still,p); print('  then',center(E,d,0,170)[0].round(2)); out['north']={k:pn[k].tolist() for k in kn}; Image.fromarray((np.clip(.5+E*8,0,1)*255).astype('u1')).save(S+'../out/pole_n2.png')
        ps={k:np.array(v) for k,v in json.load(open(S+'pos_pole_s.json')).items()}; ks=sorted(ps); t0=np.mean([G[k]['hour'] for k in ks]); E,d=mosaic_(ks,ps,-1,t0,wind,p)
        c,pk=center(E,d,0,300); print('south eye at',c.round(2),'match',round(float(pk),2))
        for k in ks: ps[k]=ps[k]-jac(G[k],-1,*ps[k])@(-c)
        E,d=mosaic_(ks,ps,-1,t0,wind,p); print('  then',center(E,d,0,300)[0].round(2)); out['south']={k:ps[k].tolist() for k in ks}; Image.fromarray((np.clip(.5+E*8,0,1)*255).astype('u1')).save(S+'../out/pole_s2.png')
        s,_=rings(E,d); R=np.interp(np.hypot(xx,yy),np.arange(700)+.5,s).astype(np.float32); np.save(S+'rings_s.npy',s)
        k2=sorted(k for k in G if G[k]['obs']=='ISS_082SA_SPOLECAM001' and G[k]['filter']=='RED'); pos_={k:np.array(json.load(open(S+'pos_pole-1.json'))[k]) for k in k2}; t2=np.mean([G[k]['hour'] for k in k2])
        for it in range(7):
            for k,(l,ok,mu,mu0) in zip(k2,p.map(pic,[(k,*pos_[k],-1,t2,wind) for k in k2])):
                e,w=eddy(l,ok,40); ys,xs=np.where(w); sl=(slice(ys.min(),ys.max()+1),slice(xs.min(),xs.max()+1))
                di,dj,pk=shift(R[sl],np.ones_like(w)[sl],e[sl],w[sl],40 if it<2 else 15); st=-jac(G[k],-1,*pos_[k])@np.array([dj,di]); pos_[k]=pos_[k]+st*.8
                if it==6: print('  august',k[:11],pos_[k].round(2),'last step',st.round(2),'match %.2f'%pk)
        E2,d2=mosaic_(k2,pos_,-1,t2,wind,p); out['august']={k:pos_[k].tolist() for k in k2}
        t=1-np.minimum(d/.02,1); w=d2*t*t*.3; F=np.where(d+w>1e-4,(E*d+E2*w)/np.maximum(d+w,1e-4),0); Image.fromarray((np.clip(.5+F*8,0,1)*255).astype('u1')).save(S+'../out/pole_s3.png')
    json.dump(out,open(S+'pos_poles.json','w'))
