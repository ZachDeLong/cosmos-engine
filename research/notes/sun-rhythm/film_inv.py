# our camera: light of the ground (1 = usual) to a shown pixel, and back by its red+green+blue
import numpy as np
RED=2.6
st=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
def shown(x,expo=.68):
    x=np.asarray(x,float); c=x[...,None]*np.array([RED,.09,.004])*expo
    red=np.maximum(c[...,0],1e-4); u=red/(RED*expo); gold=red*np.minimum(.012+.092*u**1.05,.52)
    c=np.stack([c[...,0],np.maximum(c[...,1],gold),np.maximum(c[...,2],gold*np.minimum(.010*u,.4))],-1)
    red=np.maximum(c[...,0],1e-4)
    c=np.stack([c[...,0],c[...,1]+(1-np.minimum(c[...,1]/red,1))*.2*red*st(1,14,red),c[...,2]+(1-np.minimum(c[...,2]/red,1))*.24*red*st(4,34,red)],-1)
    def cu(x): k=1+.5*x; y=1-1/(k*k); return y*(y+.02)/(y+.075)
    l=c@np.array([.2126,.7152,.0722]); kept=c*(cu(l)/np.maximum(l,1e-6))[...,None]; k=(.62*(1-st(1.2,9,l)))[...,None]
    m=np.clip(cu(c)*(1-k)+kept*k,0,1)
    return np.where(m<.0031308,12.92*m,1.055*m**(1/2.4)-.055)*255
xs=np.exp(np.linspace(np.log(.003),np.log(300),4000)); ys=np.maximum.accumulate(shown(xs).sum(1))
def light(rgb,share=.16,wide=None):
    s=rgb.astype(float).sum(-1); return np.exp(np.interp(s,ys,np.log(xs)))
if __name__=='__main__':
    for x in (.05,.1,.2,.3,.5,.7,1,1.5,2,3,5,10,20,40): print(x,shown(x).round(),shown(x).sum().round())
