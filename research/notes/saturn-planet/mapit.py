import json,numpy as np
from ground import *
from scipy.ndimage import map_coordinates,gaussian_filter,gaussian_filter1d,uniform_filter1d
def grid(step): 
    lat=90-(np.arange(int(180/step))+.5)*step; lon=(np.arange(int(360/step))+.5)*step
    return lat,lon
def tomap(g,d,step,dx,dy,order=1,wind=None,t0=None,latr=(-90,90)):
    """image -> lat/lon map: value, mu, mu0, good. wind: function lat-> deg/hour drift east; t0: hours"""
    lat,lon=grid(step); rows=np.where((lat>latr[0])&(lat<latr[1]))[0]
    la=np.radians(lat[rows])[:,None]; 
    lo=np.radians(lon)[None,:]
    if wind is not None: lo=lo+np.radians(wind(lat[rows]))[:,None]*(g['hour']-t0)
    n=np.stack([np.cos(la)*np.cos(lo),np.cos(la)*np.sin(lo),np.broadcast_to(np.sin(la),np.broadcast_shapes(la.shape,lo.shape))],-1)
    q=np.array([A*A,A*A,B*B]); P=n*q; P/=np.sqrt((n*n*q).sum(-1))[...,None]
    e=np.array(g['sc']); s=np.array(g['sun'])
    v=e-P; v/=np.linalg.norm(v,axis=-1,keepdims=True)
    mu=(n*v).sum(-1); mu0=(n*s).sum(-1)
    x,y,_=project(g,P,dx,dy)
    N=g['size']; ok=(mu>.12)&(mu0>.03)&(x>3)&(x<N-4)&(y>3)&(y<N-4)
    # ring in front, ring's shadow
    vv=-v; tr=-e[2]/np.where(np.abs(vv[...,2])<1e-9,1e-9,vv[...,2]); q2=e[:2]+vv[...,:2]*tr[...,None]; r=np.hypot(q2[...,0],q2[...,1])
    dist=np.linalg.norm(e-P,axis=-1)
    ok&=~((tr>0)&(tr<dist)&(r>70000)&(r<141500))
    ts=-P[...,2]/s[2]; q2=P[...,:2]+s[:2]*ts[...,None]; r=np.hypot(q2[...,0],q2[...,1])
    ok&=~((ts>0)&(r>70500)&(r<141500))
    val=np.zeros(mu.shape,np.float32); val[ok]=map_coordinates(d,[y[ok],x[ok]],order=order)
    return rows,val,mu.astype(np.float32),mu0.astype(np.float32),ok
def zonal_flat(val,mu,mu0,ok,k):
    m=np.where(ok,np.maximum(mu0,.02)**k*np.maximum(mu,.05)**(k-1),1)
    return np.where(ok,val/m,np.nan)
def hours(G):
    import datetime
    for g in G.values():
        y=g['time']; t=datetime.datetime.strptime(y[:4]+y[5:],'%Y%jT%H:%M:%S.%f'); g['hour']=(t-datetime.datetime(2008,1,1)).total_seconds()/3600
