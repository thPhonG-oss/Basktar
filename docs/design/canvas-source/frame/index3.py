from glass import *
c=json.load(open(P/'canvas.json',encoding='utf-8')); b=c['boards']
def put(n,t,x,y,**k): _,w,hh=SIZE[n]; return n+'.dc.html',{'x':x,'y':y,'w':w,'h':hh,'title':t,'page':'frame',**k}
nb=dict([put('Fr-Live','Black, live',0,0,is_interactive=True),put('Gl-Live','Glass, live',2000,0,is_interactive=True),put('Fr-Compare','Black or glass',4000,0),
put('Fr-Scenes','Black, four scenes',0,1220),put('Gl-Scenes','Glass, four scenes',2000,1220),put('Fr-Grow','Black, at work',0,2760),put('Gl-Grow','Glass, at work',2000,2760),put('Fr-Mix','What comes from where',4000,1860),put('Fr-Linux','What Linux desktops do better',4000,3010)])
c['boards']={**nb,**{k:v for k,v in b.items() if k not in nb}}; c['order']=list(c['boards'])
c['notes']['fr_t']={**c['notes']['fr_t'],'text':'Frame, in black and in glass','maxW':5920}
c['notes']['fr_1']['text']='Press Play on either desktop. Click the keys, open search, switch workspaces, and try the four scenes in quick settings (click the clock).'
L=[(k,v) for k,v in nb.items()]
for i,(f,a) in enumerate(L):
    for g_,d_ in L[i+1:]:
        assert not(a['x']<d_['x']+d_['w'] and d_['x']<a['x']+a['w'] and a['y']<d_['y']+d_['h'] and d_['y']<a['y']+a['h']),(f,g_)
(P/'canvas.json').write_text(json.dumps(c,ensure_ascii=False,indent=1),encoding='utf-8'); print(len(c['boards']))
