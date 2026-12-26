from pole2 import *
if __name__=='__main__':
    out=json.load(open(S+'pos_poles.json')); s=np.load(S+'rings_s.npy'); R=np.interp(np.hypot(xx,yy),np.arange(700)+.5,gaussian_filter1d(s,1.5)).astype(np.float32)
    k2=sorted(k for k in G if G[k]['obs']=='ISS_082SA_SPOLECAM001' and G[k]['filter']=='RED'); st0={k:np.array(json.load(open(S+'pos_pole-1.json'))[k]) for k in k2}; pos_={k:v.copy() for k,v in st0.items()}; t2=np.mean([G[k]['hour'] for k in k2])
    with P(2) as p:
        for it in range(6):
            for k,(l,ok,mu,mu0) in zip(k2,p.map(pic,[(k,*pos_[k],-1,t2,wind) for k in k2])):
                e,w=eddy(l,ok,40); e=np.where(w,gaussian_filter(e,2.5),0); ys,xs=np.where(w); sl=(slice(ys.min(),ys.max()+1),slice(xs.min(),xs.max()+1))
                di,dj,pk=shift(R[sl],np.ones_like(w)[sl],e[sl],w[sl],9); st=-jac(G[k],-1,*pos_[k])@np.array([dj,di])
                pos_[k]=pos_[k]+st*.7; pos_[k]=st0[k]+np.clip(pos_[k]-st0[k],-8,8)
                if it==5: print('  august',k[:11],st0[k].round(1),pos_[k].round(2),'last step',st.round(2),'match %.2f'%pk,flush=True)
        ks=sorted(out['south']); t0=np.mean([G[k]['hour'] for k in ks]); E,d=mosaic_(ks,{k:np.array(out['south'][k]) for k in ks},-1,t0,wind,p)
        E2,d2=mosaic_(k2,pos_,-1,t2,wind,p); out['august']={k:pos_[k].tolist() for k in k2}
        t=1-np.minimum(d/.02,1); w=d2*t*t*.3; F=np.where(d+w>1e-4,(E*d+E2*w)/np.maximum(d+w,1e-4),0); Image.fromarray(np.hstack([(np.clip(.5+F*8,0,1)*255).astype('u1')[::2,::2],(np.clip(.5+E2*8,0,1)*255).astype('u1')[::2,::2]])).save(S+'../out/pole_s3.png')
    json.dump(out,open(S+'pos_poles.json','w'))
