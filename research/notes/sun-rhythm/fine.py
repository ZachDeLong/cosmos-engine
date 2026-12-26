import glob,numpy as np; from PIL import Image; Image.MAX_IMAGE_PIXELS=None
import datetime as dt; from scipy.ndimage import uniform_filter
f=sorted(glob.glob('data/hv/usual/*.jp2')); T=[];S=[]
for x in f[:40]:
    a=np.asarray(Image.open(x)).astype(np.float32); a=a.reshape(1024,4,1024,4).mean((1,3)); T.append(dt.datetime.strptime(x[-21:-4],'%Y-%m-%d_%H%M%S').timestamp()/60); S.append(a)
T=np.array(T);S=np.array(S); y,x=np.mgrid[:1024,:1024]; ok=(x-511.5)**2+(y-511.5)**2<(.76*402)**2
# shown brightness, 0..255 on NASA's own scale (logarithm); a factor k is ln k * c
for lag in(.6,1.2,2.4,5,10,20):
    d=[];c=[]
    for a in range(len(T)):
        b=np.argmin(abs(T-T[a]-lag))
        if abs(T[b]-T[a]-lag)>.35: continue
        D=abs(uniform_filter(S[b],3)-uniform_filter(S[a],3))[ok]; d.append([(D>v).mean() for v in(5,10,20,40)]); H=[S[k]-uniform_filter(S[k],39) for k in(a,b)]; c.append(np.corrcoef(H[0][ok],H[1][ok])[0,1])
    if d: print('lag',lag,'n',len(d),'share of disc whose shown brightness moves by >5,10,20,40 of 255',np.mean(d,0).round(4),'likeness %.3f'%np.mean(c))
