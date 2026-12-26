from work import WORK
import csv,glob,collections
S=WORK+'dl/opus/'
def rows():
    seen={}
    for p in glob.glob(S+'*.csv'):
        for r in list(csv.reader(open(p,encoding='utf8')))[1:]:
            seen[r[0]]=r
    return sorted(seen.values(),key=lambda r:r[1])
if __name__=='__main__':
    R=rows(); print(len(R))
    g=collections.OrderedDict()
    for r in R:
        g.setdefault(r[4],[]).append(r)
    f=lambda x: float(x) if x not in('N/A','') else 0
    for k,v in g.items():
        import datetime
        t=[datetime.datetime.fromisoformat(r[1][:19]) for r in v]
        fil=collections.Counter((r[2][0]+':'+r[3]) for r in v)
        h=(t[-1]-t[0]).total_seconds()/3600
        print(f"{k:38s} {v[0][1][:16]} {h:6.1f}h n{len(v):4d} res {min(f(r[6]) for r in v):5.0f}-{max(f(r[6]) for r in v):4.0f} ph {f(v[0][8]):4.0f} lat {f(v[0][9]):5.0f} sun {f(v[0][10]):4.0f}",dict(fil))
