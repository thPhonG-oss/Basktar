import numpy as np, sys
from PIL import Image
def smooth(a,b,x): t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)
def ramp(v,stops):
    xs=[s[0] for s in stops]; return np.stack([np.interp(v,xs,[int(s[1][i:i+2],16)/255 for s in stops]) for i in (1,3,5)],-1)
def sheets(W,H,n,ang,bend,warp,phase,edge,power,seed=0,fan=0.0):
    """Overlapping curved sheets. Returns light on the sheet 0..1 and the fold index."""
    y,x=np.mgrid[0:H,0:W].astype(np.float32); x=(x-W/2)/H; y=(y-H/2)/H
    c,s=np.cos(ang),np.sin(ang); u=x*c+y*s; w=-x*s+y*c
    u=u*(1+fan*w)+bend*w*w+warp*np.sin(2.3*w+phase)+warp*.45*np.sin(4.1*w-1.7*u+phase*2)
    q=u*n; k=np.floor(q); t=q-k
    j=np.sin(k*12.9898+seed)*43758.5453; j=j-np.floor(j)
    light=(t**power)*(.62+.38*j)
    light*=smooth(0,edge,t)*.85+.15                      # contact shadow where the next sheet covers
    crest=np.exp(-((1-t)/.018)**2)*.55*(.5+.5*j)         # thin lit rim
    return light,crest,k,x,y,w
def finish(img,path,W,H,grain=.010):
    rng=np.random.default_rng(3); img=img+rng.normal(0,grain,img.shape[:2])[...,None]
    im=Image.fromarray((np.clip(img,0,1)*255+.5).astype(np.uint8)); im=im.resize((W,H),Image.LANCZOS); im.save(path,quality=90,subsampling=0); print(path,im.size)
def make(name,W=2560,H=1440,S=1.5):
    w,h=int(W*S),int(H*S)
    if name=='sky':      # one hue, like a blue anodised body in daylight
        L,C,k,x,y,v=sheets(w,h,2.9,-.62,.50,.12,.6,.16,.95,1.0,.30); g=smooth(-.9,.7,x*.6-y)
        a=np.clip(L*.70+g*.38,0,1); img=ramp(a,[(0,'#3B7398'),(.25,'#5F9ABD'),(.48,'#8DBDD6'),(.70,'#BFDCE9'),(.88,'#E4F1F6'),(1,'#FAFDFE')])
        img+=C[...,None]*np.array([.55,.6,.62])
    elif name=='ember':  # graphite with one warm light
        L,C,k,x,y,v=sheets(w,h,3.4,.86,-.50,.13,2.1,.13,1.7,4.0,-.25); g=np.exp(-(((x-.42)/.62)**2+((y+.10)/.46)**2))
        a=np.clip(L*(.22+.95*g),0,1); img=ramp(a,[(0,'#08090B'),(.14,'#15171B'),(.32,'#3A2A26'),(.52,'#8E4A2C'),(.74,'#E58A4A'),(.90,'#FFC98C'),(1,'#FFF0D8')])
        img+=(C*(.10+.9*g))[...,None]*np.array([.75,.55,.38]); img+=(L*.10*(1-g))[...,None]*np.array([.55,.62,.75])
    elif name=='dune':   # warm silver, quiet
        L,C,k,x,y,v=sheets(w,h,3.0,1.18,.42,.16,.2,.16,.95,7.0,.22); g=smooth(-.7,.7,-y+.25*x)
        a=np.clip(L*.72+g*.36,0,1); img=ramp(a,[(0,'#4E4A47'),(.25,'#8C8580'),(.5,'#C0B9B2'),(.74,'#E3DDD6'),(1,'#FBF8F4')])
        img+=C[...,None]*np.array([.42,.40,.38])
    elif name=='tide':   # deep green-blue night
        L,C,k,x,y,v=sheets(w,h,3.8,-1.05,.62,.12,3.4,.12,1.5,9.0,.3); g=np.exp(-(((x+.35)/.8)**2+((y-.05)/.6)**2))
        a=np.clip(L*(.30+.85*g),0,1); img=ramp(a,[(0,'#03110F'),(.18,'#07231F'),(.40,'#0F4F48'),(.62,'#2E8F80'),(.82,'#8FD3BE'),(1,'#EAFBF0')])
        img+=(C*(.2+.8*g))[...,None]*np.array([.45,.6,.52])
    finish(img,f'img/{name}.jpg',W,H)
if __name__=='__main__':
    for n in sys.argv[1:]: make(n)
