import datetime as dt,sys,os
root=sys.argv[1]
jobs=[('active',dt.datetime(2011,2,14,12),24,4),('usual',dt.datetime(2010,10,25,0),24,4),('quiet',dt.datetime(2010,8,24,0),24,4),
      ('active',dt.datetime(2011,2,14,16),2,2),('usual',dt.datetime(2010,10,25,10),2,2),('quiet',dt.datetime(2010,8,24,10),2,2),
      ('erupt',dt.datetime(2012,8,31,17),8,2)]
seen=set()
for name,s,h,c in jobs:
    os.makedirs(f'{root}/{name}',exist_ok=True)
    for m in range(0,h*60+1,c):
        t=s+dt.timedelta(minutes=m)
        for w in ('0304','0171'):
            f=f'AIA{t:%Y%m%d_%H%M}_{w}.fits'
            if (name,f) in seen or os.path.exists(f'{root}/{name}/{f}'): continue
            seen.add((name,f))
            print(f'url = "https://jsoc1.stanford.edu/data/aia/synoptic/{t:%Y/%m/%d}/H{t:%H}00/{f}"\noutput = "{root}/{name}/{f}"')
