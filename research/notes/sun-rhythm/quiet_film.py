# the real quiet ground for an hour, one place followed as the Sun turns, frames in light over the median
import sys,os,glob,datetime as dt; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from gr import *; from PIL import Image; from scipy.ndimage import map_coordinates; from astropy.io import fits; Image.MAX_IMAGE_PIXELS=None
f=sorted(glob.glob('data/hv/usual/*.jp2')); when=lambda x:dt.datetime.strptime(x[-21:-4],'%Y-%m-%d_%H%M%S')
R=1610.;N=768;px=.43;c=(np.arange(N)-N/2+.5)*px/695.7; b0=np.radians(5.0)
h=fits.open('data/aia/usual/AIA20101025_1000_0304.fits')[-1]; d=h.data/h.header['EXPTIME']
a=np.asarray(Image.open(f[0])).astype(np.float32)[::-1]; b=a.reshape(1024,4,1024,4).mean((1,3)); y,x=np.mgrid[:1024,:1024]; ok=(x-511.5)**2+(y-511.5)**2<(.9*402)**2
q=np.linspace(.05,99.95,300); u,k=np.unique(np.percentile(b[ok],q),return_index=True); v=np.log(np.percentile(d[ok],q)[k]); med=np.median(d[(x-511.5)**2+(y-511.5)**2<(.8*402)**2])
X,Y=np.meshgrid(c,c[::-1]); lat=np.radians(-9.)+Y; out=[];T=[]
for g in f:
    t=(when(g)-when(f[0])).total_seconds()
    if t>3650: break
    lon=np.radians(2.)+X/np.cos(lat)+np.radians(13.45-.0)/86400*(t-1800)
    xx=np.cos(lat)*np.sin(lon); yy=np.sin(lat)*np.cos(b0)-np.cos(lat)*np.cos(lon)*np.sin(b0)
    a=np.asarray(Image.open(g)).astype(np.float32)[::-1]; m=map_coordinates(a,[2047.5+yy*R,2047.5+xx*R],order=1)
    out.append(np.exp(np.interp(m,u,v)).astype(np.float32)/med); T.append(t/60)
np.savez('g/quiet_real.npz',S=np.array(out),T=np.array(T)); print(len(T),T[-1]); show('real hour 0',out[0],px); Image.fromarray(nasa(out[0],1)).save('g/qr.png')
