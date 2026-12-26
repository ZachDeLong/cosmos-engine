import glob,re,sys,datetime as dt,numpy as np
def load(folder):
    out=[]
    for f in sorted(glob.glob(folder+'/goes-xrs-report_*.txt')):
        for l in open(f,errors='replace'):
            m=re.match(r'^\d{5}(\d\d)(\d\d)(\d\d)\s+(\d{4})\s+(\d{4})\s+(\d{4})',l)
            if not m: continue
            y,mo,d=int(m[1]),int(m[2]),int(m[3]); y+=1900 if y>60 else 2000
            c=re.search(r'\s([ABCMX])\s*(\d+)\s',l[28:])
            if not c: continue
            try:
                day=dt.datetime(y,mo,d); t=[day+dt.timedelta(minutes=int(x[:2])*60+int(x[2:])) for x in (m[4],m[5],m[6])]
            except ValueError: continue
            b,e,p=t
            if p<b: p+=dt.timedelta(days=1)
            if e<p: e+=dt.timedelta(days=1)
            n=float(c[2]); n=n/10
            flux={'A':1e-8,'B':1e-7,'C':1e-6,'M':1e-5,'X':1e-4}[c[1]]*n
            tail=l.rstrip().split()
            ar=int(tail[-1]) if re.fullmatch(r'\d{5}',tail[-1]) else 0
            out.append((b,p,e,flux,ar,c[1]))
    return sorted(out)
