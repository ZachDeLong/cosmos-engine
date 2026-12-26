# numbers of our stills, and a sheet: before, now, real. cmp.py BEFORE NOW
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from gr import *; from film_inv import light; from PIL import Image,ImageDraw,ImageFont
b,n=sys.argv[1:3]; A=lambda d,f:np.asarray(Image.open(f'shots/{d}/{f}.png').convert('RGB'))
for d in (b,n):
    q=light(A(d,'quiet')); m=np.median(q); print(d,'light of the usual place %.3f'%m); show('quiet '+d,q,.371); r=light(A(d,'near-a'))/m; show('region '+d,r,.371); print('   region mean over quiet median %.2f'%r.mean(), 'peaks', [round(float((light(A(d,f))/m).mean()/r.mean()),2) for f in ('near-e','near-l')])
    for f in ('disc-a','usual','calm'):
        a=light(A(d,f)); H=a.shape[0]; R=H/2*np.tan(np.arcsin(695.7/2695.7))/np.tan(np.radians(37.3/2)); y,x=np.mgrid[:H,:H]-(H-1)/2.; v=a[x*x+y*y<(.8*R)**2]; mm=np.median(v)
        print('   %-7s med %.3f mean/med %.2f p '%(f,mm,v.mean()/mm),' '.join('%.2f'%z for z in np.percentile(v/mm,[1,5,10,25,75,90,95,99,99.9])),'>3x %.3f >6x %.4f >10x %.4f'%((v>3*mm).mean(),(v>6*mm).mean(),(v>10*mm).mean()))
print('real very     1.55  0.30 0.40 0.48 0.66 1.69 2.96 4.51 9.44 18.90  .098 .0297 .0083'); print('real usual    1.20  0.40 0.51 0.58 0.74 1.37 1.86 2.31 4.43 14.84  .024 .0056 .0021'); print('real quiet    1.15  0.40 0.49 0.57 0.73 1.37 1.83 2.24 3.65 6.58  .019 .0015 .0002')
