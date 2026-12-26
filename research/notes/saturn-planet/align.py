from reg import *
from winds import wind
from concurrent.futures import ProcessPoolExecutor as P
G=json.load(open(S+'geom2.json')); hours(G)
def L(a):
    k,dx,dy,t0,eddy=a; H,W=layer(G[k],dx,dy,eddy=eddy,wind=wind,t0=t0); return H,W
def off(a):
    k,dx,dy,t0,ref,wref,mp,maxs=a; H,W=layer(G[k],dx,dy,wind=wind,t0=t0)
    r=offsets(ref,wref,H,W,G[k],dx,dy,minpk=mp,maxs=maxs)
    return k,r if r is None else (r[0],r[1],r[2],float(np.median(r[3][:,4])))
def align(ks,start,t0,rounds=4,mp=.3,pool=None):
    pos={k:np.array(start[k],float) for k in ks}
    for it in range(rounds):
        La=list(pool.map(L,[(k,*pos[k],t0,True) for k in ks]))
        num=sum(h*w for h,w in La); den=sum(w for _,w in La); jobs=[]
        for k,(h,w) in zip(ks,La):
            d=den-w; ref=np.where(d>.03,(num-h*w)/np.maximum(d,.03),0); jobs.append((k,*pos[k],t0,ref.astype('f4'),np.minimum(d,1).astype('f4'),mp,30))
        mv=[]
        for k,r in pool.map(off,jobs):
            if r is None: mv.append((k[:11],None)); continue
            st=np.clip(r[0],-3,3)*(.7 if it<rounds-1 else .7); pos[k]+=st; mv.append((k[:11],np.round(pos[k],2).tolist(),np.round(r[0],2).tolist(),np.round(r[1],2).tolist(),r[2],round(r[3],2)))
        m=np.mean([pos[k]-start[k] for k in ks],0)
        for k in ks: pos[k]-=m
        print('round',it,'mean step',np.mean([np.hypot(*x[2]) for x in mv if x[1] is not None]).round(3),'without',[x[0] for x in mv if x[1] is None])
    for x in mv: print('  ',x)
    return pos
if __name__=='__main__':
    obs='ISS_065SA_1X2WPH20001'; fits={}
    ks=sorted(k for k in G if G[k]['obs']==obs)
    red=[k for k in ks if G[k]['filter']=='RED']
    ep=[]
    for k in ks:
        if ep and G[k]['hour']-G[ep[-1][-1]]['hour']<4/60: ep[-1].append(k)
        else: ep.append([k])
    t0=G[red[len(red)//2]]['hour']
    north=[[k for k in e if G[k]['filter']=='RED'][-1] for e in ep if len(e)==3 and G[e[0]]['fit'][1]>-9 and G[[k for k in e if G[k]['filter']=='RED'][-1]]['fit'][1]<-.9]
    refs=[[k for k in e if G[k]['filter']=='RED'][-1] for e in ep]
    south=[k for k in refs if k not in north]
    print(len(ep),len(north),len(south))
    with P(2) as p:
        a=align(north,{k:(2.,-1.2) for k in north},t0,5,pool=p)
        b=align(south,{k:(0.,0.) for k in south},t0,5,pool=p)
    pos={**a,**b}
    json.dump({k:v.tolist() for k,v in pos.items()},open(S+'pos_red.json','w'))
