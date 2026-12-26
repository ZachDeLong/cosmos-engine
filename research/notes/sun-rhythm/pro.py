# statistics of the flare list: size law, rise and decay, waiting, regions
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from flares import load
import numpy as np, collections, datetime as dt
F=load(sys.argv[1]); print('events',len(F),F[0][0],F[-1][0])
m=lambda a,b:(b-a).total_seconds()/60
for c in 'BCMX':
    x=[f for f in F if f[5]==c]; r=np.array([m(f[0],f[1]) for f in x]); d=np.array([m(f[1],f[2]) for f in x])
    print(c,len(x),'rise q',np.percentile(r,[10,25,50,75,90]),'half-decay q',np.percentile(d,[10,25,50,75,90]))
fl=np.array([f[3] for f in F])
for lo in(2e-6,1e-5):
    x=fl[fl>=lo]; print('power law above',lo,'alpha=%.2f +- %.2f n=%d'%(1+len(x)/np.log(x/(lo*.95)).sum(),(len(x)/np.log(x/(lo*.95)).sum())/np.sqrt(len(x)),len(x)))
by=collections.defaultdict(list)
for f in F:
    if f[4]>0: by[f[4]].append(f)
# regions: how many flares >=C1 in total, share of the best
n=np.array(sorted([sum(1 for f in v if f[3]>=1e-6) for v in by.values()],reverse=True))
print('regions',len(n),'C+ per region median',np.median(n),'top 10%% have %.0f%% of all C+'%(100*n[:len(n)//10].sum()/n.sum()))
# rate per year of C+ on whole disc
for y in(2000,2001,2002,2006,2008,2009,2010,2011,2012,2013,2014,2015,2016):
    x=[f for f in F if f[0].year==y]; print(y,'C+/day %.2f M+/day %.3f'%(sum(f[3]>=1e-6 for f in x)/365,sum(f[3]>=1e-5 for f in x)/365),end='; ')
print()
# waiting times in one region, C1+, for regions with >=10
W=[];B=[]
for v in by.values():
    t=sorted(f[1] for f in v if f[3]>=1e-6)
    if len(t)<12: continue
    w=np.array([m(a,b)/60 for a,b in zip(t,t[1:])]); W+=list(w); B.append((w.std()-w.mean())/(w.std()+w.mean()))
W=np.array(W); print('waiting in one region (h): n',len(W),'quantiles 10 25 50 75 90',np.percentile(W,[10,25,50,75,90]).round(2),'mean %.1f'%W.mean(),'burstiness median %.2f'%np.median(B))
print('share <1h %.2f <2h %.2f >12h %.2f'%((W<1).mean(),(W<2).mean(),(W>12).mean()))
# corr size and wait before
wb=[];s=[];wa=[]
for v in by.values():
    x=sorted((f[1],f[3]) for f in v if f[3]>=1e-6)
    if len(x)<12: continue
    med=np.median([m(a[0],b[0]) for a,b in zip(x,x[1:])])
    for a,b,c in zip(x,x[1:],x[2:]): wb.append(m(a[0],b[0])/med); wa.append(m(b[0],c[0])/med); s.append(b[1])
from scipy.stats import spearmanr
print('size vs wait before',spearmanr(wb,s),'after',spearmanr(wa,s))
# aftershocks: rate of C+ in same region in hour k after M+ relative to mean rate of region
R=np.zeros(24);Rb=np.zeros(24);E=0;Mean=0
for v in by.values():
    x=[f for f in v if f[3]>=1e-6]
    if len(x)<8: continue
    span=m(x[0][1],x[-1][1])/60+24; rate=len(x)/span
    for f in x:
        if f[3]<1e-5: continue
        E+=1; Mean+=rate
        for g in x:
            h=m(f[1],g[1])/60
            if 0<h<24: R[int(h)]+=1
            if -24<h<0: Rb[int(-h)]+=1
print('events M+',E,'mean rate per h %.3f'%(Mean/E)); print('after /mean',(R/Mean).round(2)); print('before/mean',(Rb/Mean).round(2))
# duty: share of time in which any C+ flare is between begin and end+same decay, for one region on days with >=3
# activity of a region day by day: distribution of C+ counts per day for regions with >=20
c=[]
for v in by.values():
    x=[f for f in v if f[3]>=1e-6]
    if len(x)<20: continue
    d0=x[0][0].date(); D=collections.Counter((f[0].date()-d0).days for f in x)
    n=(x[-1][0].date()-d0).days+1; y=np.array([D[i] for i in range(n)]); c.append((y.mean(),y.var()/y.mean(),(y==0).mean()))
c=np.array(c); print('regions >=20 C+: per day mean %.1f, Fano (var/mean) median %.2f, days with none %.2f'%(np.median(c[:,0]),np.median(c[:,1]),np.median(c[:,2])))
