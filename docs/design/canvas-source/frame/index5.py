from final import *
c=json.load(open(P/'canvas.json',encoding='utf-8')); b=c['boards']
def put(n,t,x,y,**k): _,w,hh=SIZE[n]; return n+'.dc.html',{'x':x,'y':y,'w':w,'h':hh,'title':t,'page':'frame',**k}
nb=dict([put('Fr-Live','Frame, live',0,0,is_interactive=True),put('Fr-Panels','Notifications, tray and monitor',2000,0),put('Fr-Settings','Settings',4000,0),
put('Fr-Scenes','Four scenes',0,1220),put('Fr-Grow','One shape that grows',4000,1860),put('Fr-Mix','What comes from where',2000,2270)])
nat=dict(b['Fr-Native.dc.html'],x=0,y=2760); lin=dict(b['Fr-Linux.dc.html'],x=2000,y=3420)
nb.update({'Fr-Native.dc.html':nat,'Fr-Linux.dc.html':lin})
G_={'Fr-Compare.dc.html':(0,0),'Gl-Live.dc.html':(2000,0),'Gl-Scenes.dc.html':(0,1860),'Gl-Grow.dc.html':(2000,1860)}
for k,(x,y) in G_.items(): nb[k]={**b[k],'x':x,'y':y,'page':'glass'}
c['boards']={**nb,**{k:v for k,v in b.items() if k not in nb}}; c['order']=list(c['boards'])
c['pages']=[p for p in c['pages'] if p['id']!='glass']; i=[p['id'] for p in c['pages']].index('frame'); c['pages'].insert(i+1,{'id':'glass','name':'Frame in glass (not chosen)'})
c['notes']['fr_t'].update(text='Frame',maxW=5920); c['notes']['fr_1'].update(text='Press Play. Try the clock, the arrow, the monitor key at the end of the bar, search, and the four scenes in quick settings.')
c['notes']['gl_t']={'x':0,'y':-300,'text':'Frame in glass, kept for reference','kind':'title1','maxW':3920,'page':'glass'}
L=[(k,v) for k,v in c['boards'].items() if v['page'] in('frame','glass')]
for a_,(f,a) in enumerate(L):
    for g_,d_ in L[a_+1:]: assert a['page']!=d_['page'] or not(a['x']<d_['x']+d_['w'] and d_['x']<a['x']+a['w'] and a['y']<d_['y']+d_['h'] and d_['y']<a['y']+a['h']),(f,g_)
(P/'canvas.json').write_text(json.dumps(c,ensure_ascii=False,indent=1),encoding='utf-8'); print([p['name'] for p in c['pages']][:4],len(c['boards']))
