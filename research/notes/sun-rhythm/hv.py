# one hour of 304 pictures every 36 s from Helioviewer, for changes within a minute. One at a time.
import urllib.request,json,sys,os,datetime as dt,time
out,start,mins,src=sys.argv[1],dt.datetime.fromisoformat(sys.argv[2]),int(sys.argv[3]),sys.argv[4]
os.makedirs(out,exist_ok=True); seen=set(); t=start
while t<start+dt.timedelta(minutes=mins):
    u=f'https://api.helioviewer.org/v2/getClosestImage/?date={t:%Y-%m-%dT%H:%M:%SZ}&sourceId={src}'
    j=json.load(urllib.request.urlopen(u,timeout=40)); i=j['id']; t+=dt.timedelta(seconds=36)
    if i in seen: continue
    seen.add(i); f=f"{out}/{j['date'].replace(' ','_').replace(':','')}.jp2"
    if os.path.exists(f): continue
    open(f,'wb').write(urllib.request.urlopen(f'https://api.helioviewer.org/v2/getJP2Image/?id={i}',timeout=60).read()); time.sleep(.3)
print(len(seen))
