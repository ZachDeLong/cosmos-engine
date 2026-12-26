# numbers of the ground: histogram and contrast over size. light (over its median) on a grid of px Mm
import numpy as np
from scipy.ndimage import gaussian_filter as G
SIZES=(3,5,10,20,40,80)
def stats(I,px):
    m=np.median(I); q=np.percentile(I/m,[1,5,10,25,75,90,95,99,99.9])
    L=np.log(np.maximum(I/m,.02)); b=[];sk=[]
    for s in SIZES:
        sg=s/px/ (2*np.pi)*1.2   # band of waves about s Mm long
        d=G(L,sg/1.4)-G(L,sg*1.4); b.append(d.std()); sk.append(((d-d.mean())**3).mean()/d.std()**3)
    # how drawn out things are at 6 Mm: 0 round, 1 threads
    g=G(L,1.2/px); gy,gx=np.gradient(g); w=4/px; a,c,e=G(gx*gx,w),G(gy*gy,w),G(gx*gy,w); an=np.sqrt((a-c)**2+4*e*e)/(a+c+1e-9)
    return q,np.array(b),np.array(sk),float(np.median(an)),L.std()
def show(n,I,px):
    q,b,sk,an,sd=stats(I,px); print(f'{n:16s} mean {I.mean()/np.median(I):.2f} p1..99.9',' '.join('%.2f'%v for v in q),'| band',' '.join('%.3f'%v for v in b),'| skew',' '.join('%+.1f'%v for v in sk),'| threads %.2f sd %.2f'%(an,sd))
def nasa(I,med,lo=.138,hi=13.8):
    i=np.arange(256); lut=np.stack([np.clip(256/175*i,0,255),np.clip((i-120)*256/135,0,255),np.clip((i-190)*256/65,0,255)],1).astype(np.uint8)
    return lut[(np.clip(np.log(np.maximum(I/med,1e-6)/lo)/np.log(hi/lo),0,1)*255).astype(np.uint8)]
