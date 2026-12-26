from winds import _L,_V,wind
import numpy as np
from scipy.optimize import least_squares
la=np.arange(-69,74,1.5); v=wind(la)
c=[(4,21,1.3),(-10.5,8,.35),(33,5,.25),(47.2,2.6,.6),(62.5,4.6,.46),(-32.5,3.6,.35),(-48.8,2.4,.7),(-60.5,2.8,.74),(72,3,-.4)]
f=lambda p:sum(p[3*i+2]*np.exp(-((la-p[3*i])/p[3*i+1])**2) for i in range(len(p)//3))
s=least_squares(lambda p:f(p)-v,np.ravel(c)); p=s.x.reshape(-1,3)
print(np.round(p,3).tolist(),'rms',np.std(s.fun).round(3),'worst',abs(s.fun).max().round(3))
d=np.gradient(v,la); print('shear deg/h per deg: rms',d.std().round(3),'max',abs(d).max().round(3))
