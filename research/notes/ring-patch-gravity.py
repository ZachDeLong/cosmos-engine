# Plain dots from above: pic.py positions.txt size out.png
import sys, numpy as np
from PIL import Image, ImageDraw
p=np.loadtxt(sys.argv[1]); size=float(sys.argv[2])
W=1400; k=4; s=W*k/size
im=Image.new('L',(W*k,W*k),0); d=ImageDraw.Draw(im)
x=(p[:,0]/size%1)*W*k; y=(1-(p[:,1]/size%1))*W*k
for a,b in zip(x,y):
    for ox in (-W*k,0,W*k):
        for oy in (-W*k,0,W*k):
            u,v=a+ox,b+oy
            if -s<u<W*k+s and -s<v<W*k+s: d.ellipse((u-s,v-s,u+s,v+s),fill=255)
im.resize((W,W),Image.LANCZOS).save(sys.argv[3])
