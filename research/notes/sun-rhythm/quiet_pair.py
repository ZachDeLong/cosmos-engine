# an hour of the quiet ground: life of ours, and a film of real beside ours. quiet_pair.py DIR OUT
import sys,os,glob,subprocess; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from gr import *; from film_inv import light,shown; from PIL import Image,ImageDraw,ImageFont; import life
f=sorted(glob.glob(sys.argv[1]+'/q-*.png')); S=[light(np.asarray(Image.open(x).convert('RGB'))).astype(np.float32) for x in f[::3]]; T=np.arange(len(S))*.6
m=np.median(S[0]); print('usual place %.3f'%m); show('ours',S[0],.435); print('life of ours after .6 1.2 2.4 5 10 20 40 59'); life.life(S,T,.435); print('real:'); print(open('g/life_real.txt').read())
z=np.load('g/quiet_real.npz'); R,TR=z['S'],z['T']; F=ImageFont.truetype('C:/Windows/Fonts/segoeui.ttf',22)
def film(name,pace,fps=24):
    p=subprocess.Popen(['ffmpeg','-v','error','-y','-f','rawvideo','-pix_fmt','rgb24','-s','1536x808','-r',str(fps),'-i','-','-c:v','libx264','-crf','23','-preset','slow','-threads','2','-pix_fmt','yuv420p',name],stdin=subprocess.PIPE)
    n=int(60/pace*fps)
    for k in range(n):
        t=k*pace/fps; i=np.searchsorted(TR,t,'right')-1; i=min(max(i,0),len(TR)-2); a=min((t-TR[i])/(TR[i+1]-TR[i]),1); r=R[i]*(1-a)+R[i+1]*a
        im=Image.new('RGB',(1536,808)); im.paste(Image.fromarray(np.uint8(shown(r*m))),(0,40)); im.paste(Image.open(f[min(int(round(t/.2)),len(f)-1)]).convert('RGB'),(768,40)); d=ImageDraw.Draw(im)
        d.text((10,6),'NASA SDO, 304 Å, 25 October 2010, in our colours',font=F,fill=(220,220,220)); d.text((778,6),'Ours',font=F,fill=(220,220,220)); d.text((1400,6),'%d min'%t,font=F,fill=(220,220,220)); p.stdin.write(np.asarray(im).tobytes())
    p.stdin.close(); p.wait()
film(sys.argv[2]+'-3.mp4',3); film(sys.argv[2]+'-8.mp4',8)
