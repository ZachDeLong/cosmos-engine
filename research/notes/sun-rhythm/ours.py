# the light of our loops as above.rs and sun_extreme.rs have it: number of a bundle 0..1, sine squared
import numpy as np
r=np.random.default_rng(1); t=np.arange(0,1440,4.)
for many in(12,24,52,104):
    a=[];p=[]
    for k in range(200):
        n=r.random(many); b=r.random(many)**2+.1; x=np.sin(.5*t[:,None]*(.10+.12*n)+n*40); L=.22+.95*x*x; s=(L*b).sum(1); s/=np.median(s)
        w=lambda h:np.median([s[i:i+h*15+1].max()/s[i:i+h*15+1].min() for i in range(0,len(t)-h*15,15)]); a.append((w(1),w(6),s.max()/s.min(),(abs(s-1)<.1).mean()))
    print(many,'bundles: region x in 1 h %.2f, 6 h %.2f, 24 h %.2f, within 10%% %.2f'%tuple(np.median(a,0)))
n=r.random(4000);x=np.sin(.5*t[:,None]*(.10+.12*n)+n*40);L=.22+.95*x*x
for h in(1,6,24): m=h*15+(h<24); print('one bundle, max/min in',h,'h: %.2f'%np.median(L[:m].max(0)/L[:m].min(0)))
for lag in(4,20,60): k=lag//4; d=abs(np.log(L[k:]/L[:-k])); print('one bundle lag',lag,'share changed >25%% %.2f, x2 %.2f'%((d>np.log(1.25)).mean(),(d>np.log(2)).mean()))
