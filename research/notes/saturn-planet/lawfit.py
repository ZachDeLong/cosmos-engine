import numpy as np
ph=np.array([16,64,99.6,120.1,134,141.9])
B=dict(r=[1.606,1.441,1.352,1.286,1.2125,1.196],g=[1.559,1.385,1.320,1.233,1.1715,1.122],b=[1.379,1.232,1.197,1.140,1.0655,1.045])
F=dict(r=[0,-.185,-.287,-.281,-.219,-.15],g=[0,-.230,-.273,-.256,-.183,-.092],b=[0,-.221,-.246,-.191,-.097,0.0])
P={'r':(.22,.57),'g':(.30,.70),'b':(.40,.85)}
a=ph/180
for c in 'rgb':
    p=np.polyfit(a,B[c],2); r=np.polyval(p,a)-B[c]; print(c,'B  const %.3f, %.3f, %.3f'%tuple(p[::-1]),'miss',np.abs(r).max().round(3),'at 0/180: %.2f %.2f'%(np.polyval(p,0),np.polyval(p,1)))
    x=np.r_[a,150/180,1]; y=np.r_[F[c],P[c]]; w=np.r_[np.ones(6),.15,.1]; p=np.polyfit(x,y,4,w=w); r=np.polyval(p,a)-F[c]; p0=p.copy(); print('   f const',p[::-1].round(3),'miss',np.abs(r).max().round(3),'at 0,30,150,180:',np.polyval(p,[0,1/6,150/180,1]).round(2))
print('--- with phase 0 held at +0.035')
for c in 'rgb':
    x=np.r_[0,a,150/180,1]; y=np.r_[.035,F[c],P[c]]; w=np.r_[.6,np.ones(6),.12,.08]; p=np.polyfit(x,y,4,w=w); r=np.polyval(p,a)-F[c]; print(c,'f',', '.join('%.3f'%v for v in p[::-1]),'miss',np.abs(r).max().round(3),'at 0,16,30,45,64,80,150,180:',np.polyval(p,np.array([0,16,30,45,64,80,150,180])/180).round(2))
