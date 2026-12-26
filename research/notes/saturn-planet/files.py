from work import WORK
import json,urllib.request,os,sys
from concurrent.futures import ThreadPoolExecutor as P
S=WORK+'dl/'
O='https://opus.pds-rings.seti.org/opus/api/files/'
C=S+'opus/files.json'
db=json.load(open(C)) if os.path.exists(C) else {}
def urls(ids):
    need=[i for i in ids if i not in db]
    def one(i):
        for k in range(4):
            try:
                d=json.load(urllib.request.urlopen(O+i+'.json',timeout=60))['data'][i]; return i,{k:d[k] for k in('browse_medium','browse_full','coiss_calib') if k in d}
            except Exception as e: err=e
        return i,None
    with P(2) as p:
        for i,d in p.map(one,need):
            if d: db[i]=d
    json.dump(db,open(C,'w'))
    return {i:db.get(i) for i in ids}
def get(url,to):
    if os.path.exists(to) and os.path.getsize(to)>0: return to
    for k in range(5):
        try:
            b=urllib.request.urlopen(url,timeout=120).read(); open(to+'.part','wb').write(b); os.replace(to+'.part',to); return to
        except Exception as e: err=e
    print('failed',url,err); return None
def fetch(ids,kind,folder):
    os.makedirs(folder,exist_ok=True)
    u=urls(ids)
    jobs=[(d[kind][0],folder+'/'+d[kind][0].split('/')[-1]) for d in u.values() if d and kind in d]
    with P(6) as p: return list(p.map(lambda j:get(*j),jobs))
