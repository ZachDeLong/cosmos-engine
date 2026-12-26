# every other picture of the main sequence onto the aligned red ones; then the 2010 sequence among itself
from align import *
def onto(ks,start,ref_ks,pos,t0,rounds,mp,pool,tag):
    La=list(pool.map(L,[(k,*pos[k],t0,True) for k in ref_ks]))
    den=sum(w for _,w in La); num=sum(h*w for h,w in La); ref=np.where(den>.03,num/np.maximum(den,.03),0).astype('f4'); wr=np.minimum(den,1).astype('f4')
    p={k:np.array(start[k],float) for k in ks}; last={}
    for it in range(rounds):
        for k,r in pool.map(off,[(k,*p[k],t0,ref,wr,mp,30) for k in ks]):
            if r is None: last[k]=None; continue
            p[k]+=r[0]*.85; last[k]=r
    for k in ks: print(tag,k[:11],G[k]['filter'],np.round(p[k],2),None if last[k] is None else (np.round(last[k][0],2),np.round(last[k][1],2),last[k][2],round(last[k][3],2)))
    return {k:p[k] for k in ks if last[k] is not None}
if __name__=='__main__':
    pos={k:np.array(v) for k,v in json.load(open(S+'pos_red.json')).items()}
    out=dict(pos)
    obs='ISS_065SA_1X2WPH20001'; ks=sorted(k for k in G if G[k]['obs']==obs); red=sorted(pos); t0=G['W1587647629_1_CALIB.IMG']['hour']
    north=[k for k in red if pos[k][1]<-.9 or G[k]['fit'][0]>1.5]; south=[k for k in red if k not in north]
    with P(2) as p:
        for f in ('GRN','BL1','RED'):
            for refs,name in ((north,'N'),(south,'S')):
                kk=[k for k in ks if G[k]['filter']==f and k not in pos and min(abs(G[k]['hour']-G[r]['hour']) for r in refs)<4/60]
                if not kk: continue
                st={k:min(refs,key=lambda r:abs(G[r]['hour']-G[k]['hour'])) for k in kk}
                st={k:pos[v] for k,v in st.items()}
                out.update(onto(kk,st,refs,pos,t0,3,.3,p,name))
        # 2010
        obs='ISS_130SA_GLOBDYN002'; kr=sorted(k for k in G if G[k]['obs']==obs and G[k]['filter']=='RED'); t1=np.mean([G[k]['hour'] for k in kr])
        a=align(kr,{k:(.6,.5) for k in kr},t1,6,mp=.25,pool=p); out.update(a)
        for f in ('GRN','BL1'):
            kk=sorted(k for k in G if G[k]['obs']==obs and G[k]['filter']==f)
            out.update(onto(kk,{k:(.7,.7) for k in kk},kr,a,t1,3,.25,p,'2010'))
    json.dump({k:np.asarray(v).tolist() for k,v in out.items()},open(S+'pos_all.json','w'))
