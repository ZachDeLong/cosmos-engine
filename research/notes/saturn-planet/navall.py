import json,sys
from ground import *
from concurrent.futures import ProcessPoolExecutor as P
def one(k):
    g=GG[k]; _,d=vicar(S+'cal/'+g['obs']+'/'+k)
    try: r=navigate(g,clean(d))
    except Exception as e: return k,None,str(e)
    return k,r,''
GG=json.load(open(S+'geom.json'))
if __name__=='__main__':
    ks=[k for k in GG if GG[k]['obs'] in sys.argv[1:]]
    with P(2) as p:
        for k,r,e in p.map(one,ks):
            g=GG[k]
            if r: print(g['obs'][4:12],k[:11],g['filter'],f"dx {r[0]:6.2f} dy {r[1]:6.2f} res {r[2]:.4f} n {r[3]} err {r[4].round(3)}"); g['fit']=[float(r[0]),float(r[1]),float(r[2]),int(r[3])]
            else: print(k,e)
    json.dump(GG,open(S+'geom2.json','w'))
