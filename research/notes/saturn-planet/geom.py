from work import WORK
import spiceypy as sp, numpy as np, glob, re, json, os
S=WORK+'dl/'
def load():
    for f in glob.glob(S+'spice/*'):
        if f.endswith('17082_17087ra.bc'): pass
        sp.furnsh(f)
A,B=60268.0,54364.0
def vicar(path):
    b=open(path,'rb').read()
    n=int(re.match(rb'LBLSIZE=(\d+)',b)[1]); lab=b[:n].decode('latin1')
    N=int(re.search(r' NL=(\d+)',lab)[1])
    d=np.frombuffer(b[n:n+N*N*4],'<f4').reshape(N,N)
    return lab,d.astype(np.float64)
def geometry(path):
    lab,_=vicar(path)
    t=re.search(r"IMAGE_MID_TIME='([^']+?)Z?'",lab)[1]
    et=sp.str2et(t)
    pos,lt=sp.spkpos('CASSINI',et,'IAU_SATURN','LT+S','SATURN')  # not what we want exactly
    # Saturn as seen: vector sc->saturn in J2000, light time corrected
    v,lt=sp.spkpos('SATURN',et,'J2000','LT+S','CASSINI')
    M=sp.pxform('J2000','IAU_SATURN',et-lt)
    sc=-M@v
    s,_=sp.spkpos('SUN',et-lt,'IAU_SATURN','LT+S','SATURN')
    s=s/np.linalg.norm(s)
    cam='CASSINI_ISS_WAC' if '/W' in path.replace('\\','/') else 'CASSINI_ISS_NAC'
    R=sp.pxform('J2000',cam,et)@M.T   # IAU_SATURN(t-lt) -> camera
    f=re.search(r"FILTER_NAME=\('([^']+)','([^']+)'\)",lab)
    fil=f[1] if f[2].startswith('CL') else f[2]
    return dict(file=os.path.basename(path),time=t,filter=fil,sc=sc.tolist(),sun=s.tolist(),R=R.tolist(),nac=cam.endswith('NAC'),size=int(re.search(r' NL=(\d+)',lab)[1]))
FOC,EPS=200.7761,60.89e-6
def project(g,P,dx=0.,dy=0.,roll=0.,nac=False):
    """points in body frame (km) -> sample,line (0-based pixel centres)"""
    q=(np.asarray(P)-np.array(g['sc']))@np.array(g['R']).T
    foc,eps=(2002.703,8.28e-6) if g.get('nac') else (FOC,EPS)
    x,y=q[...,0]/q[...,2]*foc,q[...,1]/q[...,2]*foc
    k=1+eps*(x*x+y*y)
    x,y=x*k,y*k
    c,s=np.cos(roll),np.sin(roll); x,y=c*x-s*y,s*x+c*y
    b=1024//g.get('size',1024)
    f=lambda u:(-u/0.012+512)/b-.5
    return f(x)+dx, f(y)+dy, q[...,2]
def limb(g,n=720):
    # limb of the ellipsoid seen from sc
    sc=np.array(g['sc']); D=np.array([1/A,1/A,1/B]); e=sc*D; r=np.linalg.norm(e); u=e/r
    a=np.cross(u,[0,0,1.]); a/=np.linalg.norm(a); b=np.cross(u,a)
    t=np.linspace(0,2*np.pi,n,endpoint=False)[:,None]
    p=u/r+np.sqrt(1-1/r**2)*(a*np.cos(t)+b*np.sin(t))
    return p/D
if __name__=='__main__':
    load(); import sys
    out={}
    for d in sys.argv[1:]:
        for p in sorted(glob.glob(S+'cal/'+d+'/*.IMG')):
            g=geometry(p); g['obs']=d; out[g['file']]=g
    json.dump(out,open(S+'geom.json','w'))
    for g in list(out.values())[:3]: print(g['file'],g['time'],g['filter'],np.linalg.norm(g['sc']))
