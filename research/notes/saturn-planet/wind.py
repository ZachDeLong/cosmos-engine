from reg import *
from concurrent.futures import ProcessPoolExecutor as P
G=json.load(open(S+'geom2.json')); hours(G)
ks=sorted(k for k in G if G[k]['obs']=='ISS_065SA_1X2WPH20001' and G[k]['filter']=='RED')
N=[k for k in ks if G[k]['fit'][1]<-.9]; So=[k for k in ks if G[k]['fit'][1]>=-.9]
So=[k for i,k in enumerate(So) if i%2==1]
def pair(a):
    k1,k2,lag=a; g1,g2=G[k1],G[k2]
    H1,W1=layer(g1,*g1['fit'][:2]); H2,W2=layer(g2,*g2['fit'][:2]); lat,lon=grid(ST); out=[]
    dt=g2['hour']-g1['hour']
    for r in range(100,1700,10):
        for c in range(0,3600,150):
            cc=np.arange(c,c+300)%3600; sl=np.ix_(range(r,r+30),cc)
            if (np.minimum(W1[sl],W2[sl])>.05).mean()<.7: continue
            di,dj,pk=shift(H1[sl],W1[sl]>.05,H2[sl],W2[sl]>.05,40)
            if pk>.35 and abs(di)<8: out.append((lat[r+15],-dj*ST/dt,-di*ST,pk))
    return k1[:11],k2[:11],dt,out
if __name__=='__main__':
    print(len(N),len(So))
    J=[(L[i],L[i+1],1) for L in (N,So) for i in range(len(L)-1)]
    res=[]
    with P(2) as p:
        for a,b,dt,o in p.map(pair,J):
            o=np.array(o); print(a,b,round(dt,2),len(o),'lat shift',np.median(o[:,2]).round(3) if len(o) else '')
            if len(o): res.append(np.c_[o,np.full(len(o),len(res))])
    np.save(S+'wind.npy',np.concatenate(res))
    R=np.concatenate(res)
    for la in range(75,-80,-2):
        m=np.abs(R[:,0]-la)<1.01
        if m.sum()>3: 
            v=R[m,1]; w=np.median(v); ms=w/3600*np.pi/180*np.cos(np.radians(la))*60268e3*1.0
            print(la,m.sum(),'deg/h %.3f'%w,'mad %.3f'%np.median(np.abs(v-w)),'m/s %.0f'%ms)
