import sys,os,glob,subprocess,datetime as dt,numpy as np; sys.path.insert(0,'tools'); import film_inv as F
from PIL import Image,ImageDraw,ImageFont
P=640;W,H=2*P,2*P+190; f=lambda s:ImageFont.truetype('C:/Windows/Fonts/segoeui.ttf',s)
L=[l.split(',') for l in open('out/real8/light.csv')]; w=[dt.datetime.strptime(l[0],'%Y%m%d_%H%M') for l in L]; rt=np.array([(x-dt.datetime(2011,2,14,20)).total_seconds()/60 for x in w]); rv=np.array([float(l[1]) for l in L]); rv/=np.median(rv)
xs=np.exp(np.linspace(np.log(.003),np.log(3000),6000)); ys=np.maximum.accumulate(F.shown(xs,.68*.08).sum(1))
D=sorted(glob.glob('shots/day2/dim-*.png')); ov=np.array([np.exp(np.interp(np.asarray(Image.open(p).convert('RGB')).astype(float).sum(2),ys,np.log(xs))).mean() for p in D]); ot=np.arange(len(D))*480/len(D); ov/=np.median(ov)
np.savez('g/eight.npz',rt=rt,rv=rv,ot=ot,ov=ov); print('range real %.2f ours %.2f'%(rv.max()/rv.min(),ov.max()/ov.min()),'within 10%% real %.2f ours %.2f'%((abs(rv-1)<.1).mean(),(abs(ov-1)<.1).mean()))
def rd(p):
    q=subprocess.Popen(['ffmpeg','-v','error','-i',p,'-vf',f'scale={P}:{P}:flags=lanczos','-f','rawvideo','-pix_fmt','rgb24','-'],stdout=subprocess.PIPE)
    while True:
        b=q.stdout.read(P*P*3)
        if len(b)<P*P*3: return
        yield np.frombuffer(b,np.uint8).reshape(P,P,3)
x0,x1,y0,y1=60,W-20,2*P+26,H-28; mx=np.log(max(rv.max(),ov.max())*1.1); X=lambda m:x0+m/480*(x1-x0); Y=lambda v:y1-(np.log(v)-np.log(.7))/(mx-np.log(.7))*(y1-y0)
ev=[l.split(',') for l in open('l-eight.txt') if l[0].isdigit()]
def chart(d,t):
    for v in (1,2,4,8):
        if np.log(v)<mx: d.line((x0,Y(v),x1,Y(v)),fill=(50,50,50)); d.text((30,Y(v)-9),f'x{v}',fill=(150,150,150),font=f(13))
    for h in range(9): d.text((X(h*60)-6,y1+4),f'{h} h',fill=(150,150,150),font=f(13))
    for e in ev:
        m=float(e[0])+float(e[8])-3840
        if 0<=m<480: big=e[5][0] in 'MX'; d.line((X(m),y1-(26 if big else 12),X(m),y1),fill=(255,90,60) if big else (150,110,60),width=2)
    for tt,vv,c in((rt,rv,(120,190,255)),(ot,ov,(255,170,60))):
        k=tt<=t; q=[(X(a),Y(b)) for a,b in zip(tt[k],vv[k])]
        if len(q)>1: d.line(q,fill=c,width=2)
    d.text((x0+4,2*P+4),'Light of the region: real',fill=(120,190,255),font=f(15)); d.text((x0+190,2*P+4),'ours',fill=(255,170,60),font=f(15)); d.text((x0+240,2*P+4),'marks below: our flares of class C and more, M and X longer, on the whole side that is seen',fill=(170,140,100),font=f(13))
cache={}
def pic(n,k):
    p=f'out/real8/{n}-{k:03d}.png'
    if p not in cache:
        if len(cache)>8: cache.pop(next(iter(cache)))
        cache[p]=np.asarray(Image.open(p).convert('RGB').resize((P,P),Image.LANCZOS)).astype(np.float32)
    return cache[p]
out=subprocess.Popen(['ffmpeg','-v','error','-y','-f','rawvideo','-pix_fmt','rgb24','-s',f'{W}x{H}','-r','12','-i','-','-c:v','libx264','-crf',sys.argv[1],'-preset','slow','-threads','4','-pix_fmt','yuv420p','out/eight-hours.mp4'],stdin=subprocess.PIPE); n=0
for a,b in zip(rd('shots/day2/disc8.mp4'),rd('shots/day2/near.mp4')):
    t=n*16/12; k=int(np.clip(np.searchsorted(rt,t,side='right')-1,0,len(rt)-2)); g=np.clip((t-rt[k])/(rt[k+1]-rt[k]),0,1); im=np.zeros((H,W,3),np.uint8)
    im[:P,P:]=a; im[P:2*P,P:]=b
    for r,m in((0,'disc'),(P,'near')): im[r:r+P,:P]=pic(m,k)*(1-g)+pic(m,k+1)*g
    G=Image.fromarray(im); d=ImageDraw.Draw(G); d.text((10,6),'NASA SDO, 304 Å, 14 February 2011, from 20:00',fill='white',font=f(16)); d.text((P+10,6),'Cosmos Engine, Very active',fill='white',font=f(16)); d.text((W-80,P-28),f'{int(t//60)}:{int(t%60):02d}',fill='white',font=f(18)); chart(d,t)
    if n%30==0: G.save(f'out/e8-{n:03d}.png')
    out.stdin.write(G.tobytes()); n+=1
out.stdin.close(); out.wait(); print(n,os.path.getsize('out/eight-hours.mp4')/1e6)
