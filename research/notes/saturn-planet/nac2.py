from work import WORK
import glob
from geom import vicar
from ground import clean
import numpy as np
from scipy.ndimage import gaussian_filter,rotate
S=WORK
P=[]
for f in sorted(glob.glob(S+'dl/cal/ISS_008SA_NEAR0PHA00*/N*.IMG')):
    d=clean(vicar(f)[1])[20:-20,20:-20]; r=d/gaussian_filter(d,40)-1; r=r[60:-60,60:-60]
    # direction of the streaks: where the power across is greatest
    n=r.shape[0]; w=np.hanning(n)[:,None]*np.hanning(n); F=np.abs(np.fft.fftshift(np.fft.fft2(r*w)))**2/(w**2).sum()/n**2*1.
    ky,kx=np.mgrid[-(n//2):n-n//2,-(n//2):n-n//2]/n; k=np.hypot(kx,ky); a=np.degrees(np.arctan2(ky,kx))%180
    noise=np.median(F[k>.42]); 
    ang=np.array([F[(k>.015)&(k<.12)&(np.abs((a-t+90)%180-90)<4)].mean() for t in range(180)]); t0=ang.argmax()
    # power in bands of wavelength (20 km a pixel), along and across
    da=np.abs((a-t0+90)%180-90); out=[]
    for l1,l2 in ((800,400),(400,200),(200,140),(140,100),(100,70),(70,50)):
        m=(k>20/l1)&(k<=20/l2); out.append('%d-%d: rms %.2f%% half within %d deg'%(l1,l2,100*np.sqrt(max((F[m]-noise).sum(),0)),np.interp(.5,np.cumsum((F[m]-noise)[np.argsort(da[m])])/((F[m]-noise).sum()),np.sort(da[m]))))
    print(f[-22:-12],'streaks at',t0,'noise rms %.2f%%'%(100*np.sqrt(noise*n*n)),' | '.join(out))
