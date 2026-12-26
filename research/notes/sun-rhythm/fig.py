import numpy as np, datetime as dt, matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
from PIL import Image
MM=1.6*695.7/699
def eve(*days):
    T=[];X=[]
    for d in days:
        o=(dt.datetime.strptime(d,'%Y%m%d')-dt.datetime(2010,1,1)).total_seconds()/60
        for l in open(f'data/eve/{d}.txt'):
            p=l.split()
            if len(p)>15 and p[0].isdigit() and len(p[0])==4 and '.' in p[1]: T.append(o+int(p[0][:2])*60+int(p[0][2:])); X.append([float(p[i]) for i in(1,5,7)])
    X=np.array(X); X[X<=0]=np.nan; from scipy.ndimage import median_filter; m=median_filter(np.nan_to_num(X[:,0]),9); X[(X[:,0]>3*m)|(X[:,0]<m/3)]=np.nan; return np.array(T),X
E={'quiet':eve('20100824'),'usual':eve('20101025'),'active':eve('20110214','20110215')}
cen={'quiet':(.41,-.45),'usual':(.01,.34),'active':(.26,-.31)}
fig,ax=plt.subplots(3,1,figsize=(11,9),constrained_layout=True)
sheet=[]
for a,n in zip(ax,('quiet','usual','active')):
    for w,c in(('304','#c0392b'),('171','#b8860b')):
        z=np.load(f'{n}{w}.npz'); T,S,disc=z['T'],z['S'],z['disc']; g=disc>.93*np.median(disc); T,S,disc=T[g],S[g],disc[g]; N=S.shape[1]; i,j=[int((v+.8)/1.6*(N-1)) for v in cen[n][::-1]]; k=int(130/MM)
        r=S[:,i-k:i+k+1,max(j-k,0):j+k+1].mean((1,2)); h=(T-T[0])/60
        a.plot(h,r/np.median(r),color=c,lw=1.6,label=f'region, {w} Å'); a.plot(h,disc/np.median(disc),color=c,lw=.9,ls=':',label=f'whole disc, {w} Å')
        if w=='304' or n=='active':
            g=np.log(np.maximum(S[:,i-k:i+k+1,max(j-k,0):j+k+1],1e-2)); lo,hi=np.percentile(g[len(g)//2],[3,99.6])
            t=[np.clip((g[int(q*(len(g)-1))]-lo)/(hi-lo),0,1)[::-1] for q in np.linspace(0,1,7)]; t=[np.pad(x,((0,2),(0,2+164-x.shape[1] if x.shape[1]<164 else 2))) [:165,:165] for x in t]
            sheet.append(np.hstack(t))
        # peaks
        if n=='active': 
            for t0,t1 in((280,360),(810,900)): m=(T-T[0]>=t0)&(T-T[0]<t1); print(w,'peak at',(T[m][np.argmax(r[m])]-T[0]),'x%.2f'%(r[m].max()/r[m][0]), 'min after', r[m].min()/r[m][0])
    t,X=E[n]; m=(t>=T[0])&(t<=T[-1]); b=a.twinx(); b.semilogy((t[m]-T[0])/60,X[m,0],color='#555',lw=.8); b.set_ylim(1e-8,1e-2); b.set_ylabel('X-rays, model from EVE, W/m²',color='#555')
    if n=='active':
        for t0,t1 in((280,360),(810,900)): q=(t-T[0]>=t0)&(t-T[0]<t1); print('X-ray peak at',t[q][np.nanargmax(X[q,0])]-T[0],np.nanmax(X[q,0]))
    a.set_title({'quiet':'24 August 2010: quiet','usual':'25 October 2010: region 11117, eight small flares','active':'14 February 2011, 12:00, to the 15th: region 11158, up to X2.2'}[n],loc='left'); a.set_ylabel('light / its median'); a.grid(alpha=.25)
    if n=='active': a.set_yscale('log'); a.set_yticks([.7,1,1.5,2,3,4],['0.7','1','1.5','2','3','4']); a.yaxis.set_minor_formatter(matplotlib.ticker.NullFormatter())
ax[0].legend(ncol=4,fontsize=8); ax[2].set_xlabel('hours'); fig.savefig('real-curves.png',dpi=110)
Image.fromarray((np.vstack([s[:, :min(x.shape[1] for x in sheet)] for s in sheet])*255).astype(np.uint8)).save('sheet.png')
