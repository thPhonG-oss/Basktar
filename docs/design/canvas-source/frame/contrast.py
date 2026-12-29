from PIL import Image, ImageFilter
import numpy as np
from glass import SC,GL
import re
def lin(a): a=a/255; return np.where(a<=.04045,a/12.92,((a+.055)/1.055)**2.4)
def L(a): return lin(a)@np.array([.2126,.7152,.0722])
def col(s): 
    if s[0]=='#': return np.array([int(s[i:i+2],16) for i in(1,3,5)],float),1.
    v=[float(x) for x in re.findall(r'[\d.]+',s)]; return np.array(v[:3]),v[3]
for k in SC:
    im=Image.open(f'img/{k}.jpg').resize((1920,1080)).filter(ImageFilter.GaussianBlur(20)); a=np.asarray(im,float)
    out=[]
    for nm,(x0,x1,y0,y1) in {'status':(1170,1376,1010,1050),'whole bar':(520,1400,996,1064),'quick panel':(1030,1400,700,986)}.items():
        z=a[y0:y1,x0:x1]; g=z.mean(-1,keepdims=True); z=np.clip(g+(z-g)*1.7,0,255); t,al=col(GL[k]['gk']); z=z*(1-al)+t*al
        for n in('gi','gd'):
            c,ca=col(GL[k][n]); f=z*(1-ca)+c*ca; A,B=L(f),L(z); r=(np.maximum(A,B)+.05)/(np.minimum(A,B)+.05); out.append(f'{nm} {n} {r.min():.1f}')
    print(k,out)
