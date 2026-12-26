import sys,os,glob; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import numpy as np; from PIL import Image; import film_inv as F
xs=np.exp(np.linspace(np.log(.003),np.log(3000),6000)); ys=np.maximum.accumulate(F.shown(xs,.68*.08).sum(1))
d=sys.argv[1]; L=[]
for k,f in enumerate(sorted(glob.glob(d+'/dim-*.png'))): a=np.asarray(Image.open(f).convert('RGB')).astype(float).sum(2); L.append((-10+k,float(np.exp(np.interp(a,ys,np.log(xs))).mean())))
L=np.array(L); np.savetxt(d+'/light70.csv',L,delimiter=','); n=len(glob.glob(d+'/near-*.png')); t=np.linspace(-10,60,n); np.savetxt(d+'/light.csv',np.c_[t,np.interp(t,L[:,0],L[:,1])],delimiter=',')
r=L[:,1]/np.median(L[:9,1]); print('mean before %.2f'%np.median(L[:9,1])); print('min :',L[::4,0].astype(int)); print('ours:',r.round(2)[::4]); R=np.loadtxt('out/x2/light.csv',delimiter=',',usecols=1); print('real, every 4 min from its start:',(R/np.median(R[:4])).round(2)[::2])
