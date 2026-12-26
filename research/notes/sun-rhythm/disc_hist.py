import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from gr import *; from astropy.io import fits; from PIL import Image
for f in sys.argv[1:]:
    h=fits.open(f)[-1]; d=h.data.astype(float)/h.header['EXPTIME']; r=h.header['RSUN_OBS']/h.header['CDELT1']; y,x=np.mgrid[:1024,:1024]; q=(x-h.header['CRPIX1']+1)**2+(y-h.header['CRPIX2']+1)**2; ok=q<(.8*r)**2; v=d[ok]; m=np.median(v)
    print(os.path.basename(f)[3:16],'median DN %.1f'%m,'mean/med %.2f'%(v.mean()/m),'p',' '.join('%.2f'%z for z in np.percentile(v/m,[1,5,10,25,75,90,95,99,99.9])),'area >3x %.3f >6x %.4f >10x %.4f'%((v>3*m).mean(),(v>6*m).mean(),(v>10*m).mean()))
    Image.fromarray(nasa(d,m)[::-1]).save('g/disc-%s.png'%os.path.basename(f)[3:16])
