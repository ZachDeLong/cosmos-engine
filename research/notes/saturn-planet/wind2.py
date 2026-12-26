from reg import *
from winds import wind
from concurrent.futures import ProcessPoolExecutor as P
G=json.load(open(S+'geom2.json')); hours(G); pos=json.load(open(S+'pos_all.json'))
def pair(a):
    k1,k2=a; g1,g2=G[k1],G[k2]
    H1,W1=layer(g1,*pos[k1]); H2,W2=layer(g2,*pos[k2]); lat,lon=grid(ST); out=[]
    dt=g2['hour']-g1['hour']
    for r in range(80,1720,8):
        for c in range(0,3600,150):
            cc=np.arange(c,c+320)%3600; sl=np.ix_(range(r,r+24),cc)
            if (np.minimum(W1[sl],W2[sl])>.05).mean()<.7: continue
            di,dj,pk=shift(H1[sl],W1[sl]>.05,H2[sl],W2[sl]>.05,60)
            if pk>.4 and abs(di)<5: out.append((lat[r+12],-dj*ST/dt,-di*ST,pk,dt))
    return k1[:11],k2[:11],dt,out
if __name__=='__main__':
    ks=sorted(k for k in pos if G[k]['filter']=='RED' and np.hypot(*pos[k])<7)
    J=[(a,b) for i,a in enumerate(ks) for b in ks[i+1:] if .8<G[b]['hour']-G[a]['hour']<2.2]
    res=[]
    with P(2) as p:
        for a,b,dt,o in p.map(pair,J):
            if o: o=np.array(o); res.append(np.c_[o,np.full(len(o),int(a[1:])>1.6e9)])
    R=np.concatenate(res); np.save(S+'wind2.npy',R); print(len(J),len(R))
    for la in np.arange(78,-79,-1.5):
        m=np.abs(R[:,0]-la)<.9; a=R[m&(R[:,5]==0),1]; b=R[m&(R[:,5]==1),1]
        f=lambda v:'%4d %.3f~%.3f'%(len(v),np.median(v),np.median(abs(v-np.median(v)))) if len(v)>3 else '   -        '
        print('%6.1f'%la,f(a),'|',f(b),'| used %.2f'%wind(la))
