# how Saturn's light falls towards its edge and its night, in Cassini's three colours
from mapit import *
import warnings; warnings.simplefilter('ignore')
G=json.load(open(S+'geom2.json')); hours(G)
import sys
def sample(k,step=6):
    g=G[k]; d=clean(vicar(S+'cal/'+g['obs']+'/'+k)[1]); N=g['size']
    Y,X=np.mgrid[4:N-4:step,4:N-4:step].astype(float); q=ground(g,X,Y,*g['fit'][:2])
    ds=gaussian_filter(d,1.5)[4:N-4:step,4:N-4:step]
    ok=q['hit']&~q['ring']; return np.c_[q['lat'][ok],q['mu'][ok],q['mu0'][ok],ds[ok]]
good=lambda g:abs(g['fit'][0])<4 and abs(g['fit'][1])<4
