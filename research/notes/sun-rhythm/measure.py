"""How much a day of SDO pictures changes. Pictures of 1024 x 1024 (2.4 arcseconds a pixel), brought to one rotation."""
import sys,glob,os,datetime as dt,warnings,numpy as np
from astropy.io import fits
from scipy.ndimage import map_coordinates,uniform_filter
warnings.filterwarnings('ignore')
N=700; EDGE=0.80
def read(f):
    h=fits.open(f); h=h[1] if len(h)>1 else h[0]; H=h.header; d=h.data.astype(np.float32)
    ex=H.get('EXPTIME') or 0
    if ex<=0.01 or not np.isfinite(d).any(): return None
    return np.nan_to_num(d)/ex,H
def omega(lat): s=np.sin(lat)**2; return np.radians(14.44-1.51*s-2.6*s*s-0.986)/86400   # as seen from the Earth, for a second
def grid(b0):
    y,x=np.mgrid[-EDGE:EDGE:N*1j,-EDGE:EDGE:N*1j]; r2=x*x+y*y; ok=r2<EDGE**2; z=np.sqrt(np.clip(1-r2,0,1))
    yy=y*np.cos(b0)+z*np.sin(b0); zz=-y*np.sin(b0)+z*np.cos(b0); lat=np.arcsin(np.clip(yy,-1,1)); lon=np.arctan2(x,zz)
    return ok,lat,lon
def at(img,H,lat,lon,b0):
    x=np.cos(lat)*np.sin(lon); yy=np.sin(lat); zz=np.cos(lat)*np.cos(lon)
    y=yy*np.cos(b0)-zz*np.sin(b0); R=H['RSUN_OBS']/H['CDELT1']
    return map_coordinates(img,[H['CRPIX2']-1+y*R,H['CRPIX1']-1+x*R],order=1)
def when(f): b=os.path.basename(f); return dt.datetime.strptime(b[3:16],'%Y%m%d_%H%M')
if __name__=='__main__':
    folder,wave,b0,out=sys.argv[1],sys.argv[2],np.radians(float(sys.argv[3])),sys.argv[4]
    files=sorted(glob.glob(f'{folder}/AIA*_{wave}.fits')); t0=when(files[len(files)//2]); ok,lat,lon=grid(b0)
    T=[];S=[];disc=[]
    for f in files:
        try: r=read(f)
        except Exception as e: print('bad',f,e); continue
        if r is None: continue
        img,H=r; s=(when(f)-t0).total_seconds()
        yy,xx=np.mgrid[:img.shape[0],:img.shape[1]]; R=H['RSUN_OBS']/H['CDELT1']
        disc.append(img[(yy-H['CRPIX2']+1)**2+(xx-H['CRPIX1']+1)**2<(1.25*R)**2].sum())
        m=at(img,H,lat,lon+omega(lat)*s,b0); m[~ok]=0; S.append(m.astype(np.float32)); T.append((when(f)-dt.datetime(2010,1,1)).total_seconds()/60)
    np.savez(out,T=np.array(T),S=np.array(S),disc=np.array(disc)); print(out,len(T),np.percentile(disc,[0,50,100]))
