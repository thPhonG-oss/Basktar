from frame import *
c=json.load(open(P/'canvas.json',encoding='utf-8'))
c['pages']=[{'id':'frame','name':'Frame'}]+[p for p in c['pages'] if p['id']!='frame']
for p in c['pages']:
    if p['id']=='mb': p['name']='MacBook study'
nb={}
def add(n,x,y,**k): t,w,hh=SIZE[n]; nb[n+'.dc.html']={'x':x,'y':y,'w':w,'h':hh,'title':t,'page':'frame',**k}
add('Fr-Live',0,0,is_interactive=True); add('Fr-Mix',2000,0); add('Fr-Scenes',0,1220); add('Fr-Grow',2000,1220); add('Fr-Linux',0,2760)
c['boards']={**nb,**{k:v for k,v in c['boards'].items() if k not in nb}}; c['order']=list(c['boards']); c['launch']={'view':'canvas','page':'frame'}
c['notes']['fr_t']={'x':0,'y':-300,'text':'Frame: MacBook meets Linux','kind':'title1','maxW':3920,'page':'frame'}
c['notes']['fr_1']={'x':-480,'y':0,'w':400,'text':'Press Play. Click the keys, open search, switch workspaces, and try the four scenes in quick settings (click the clock).','fill':'green','size':'m','page':'frame'}
(P/'canvas.json').write_text(json.dumps(c,ensure_ascii=False,indent=1),encoding='utf-8')
for n in FR: t,w,hh=SIZE[n]; s=(P/f'{n}.dc.html').read_text(encoding='utf-8'); assert f'height: {hh}px' in s and f'"height": {hh}' in s,n; print(n,w,hh)
