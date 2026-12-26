from work import WORK
import glob,sys
from geom import vicar
from ground import clean
import numpy as np
from PIL import Image
S=WORK
from scipy.ndimage import gaussian_filter
F=sorted(glob.glob(S+'dl/cal/ISS_008SA_NEAR0PHA00*/N*.IMG'))+sorted(glob.glob(S+'dl/cal/ISS_054SA_EUVFUV001/N*.IMG'))[::6]
T=[]
for f in F:
    l,d=vicar(f); d=clean(d); N=d.shape[0]
    lo=gaussian_filter(d,60*N/1024); r=np.where(lo>.02,d/np.maximum(lo,.02)-1,0)
    s=np.std(r[N//4:3*N//4,N//4:3*N//4]); print(f[-30:],d.shape,'mean %.3f'%np.median(d),'rms of detail %.4f'%s)
    a=(np.clip(.5+r*8,0,1)*255).astype('u1'); T.append(np.array(Image.fromarray(a).resize((640,640),Image.LANCZOS)))
while len(T)%4: T.append(T[-1]*0)
Image.fromarray(np.vstack([np.hstack(T[i:i+4]) for i in range(0,len(T),4)])).save(S+'out/nac.png')
