from hero import *
c=json.load(open(ROOT.parent/'v2/project/canvas.json',encoding='utf-8'))
EN={'v2desk':'Sill: live desktop','v2kham':'Sill: exploration','v2nhan':'Sill: identity','v2nen':'Sill: foundations','v2comp':'Sill: components','v2task':'Sill: taskbar','v2mat':'Sill: surfaces','v2spec':'Sill: specs','kientruc':'System architecture','huong':'First round: directions','system':'First round: design system'}
c['pages']=[{'id':'mb','name':'MacBook study'}]+[{'id':p['id'],'name':EN[p['id']]} for p in sorted((q for q in c['pages'] if q['id']!='mb'),key=lambda p:p['id']!='kientruc')]
nb={}
def add(n,x,y,**k): t,w,h=SIZE[n]; nb[n+'.dc.html']={'x':x,'y':y,'w':w,'h':h,'title':t,'page':'mb',**k}
add('Mb-Research',0,0); y=1180
for a,b in (('Mb-Unibody','Mb-Unibody-Finishes'),('Mb-Lens','Mb-Lens-Close'),('Mb-Bezel','Mb-Bezel-Close')): add(a,0,y,is_interactive=True); add(b,2000,y); y+=1220
c['boards']={**nb,**c['boards']}; c['order']=list(c['boards']); c['launch']={'view':'canvas','page':'mb'}; c['title']='Personal Shell: desktop design'
c['notes']['mb_t']={'x':0,'y':-300,'text':'Learning from the MacBook','kind':'title1','maxW':3920,'page':'mb'}
S=lambda y,t,f:{'x':-480,'y':y,'w':400,'text':t,'fill':f,'size':'m','page':'mb'}
c['notes']['mb_1']=S(1180,'Unibody (recommended). A bar machined from one piece of metal, with a keyboard set into it. Backlight shows what is active. No blur, so it is also the lightest to run.','green')
c['notes']['mb_2']=S(2400,'Lens. Thick clear glass. Names the app in front on the left. Closest to macOS, and needs the most care on bright wallpapers.','gray')
c['notes']['mb_3']=S(3620,'Bezel. A black shape that grows out of the screen edge. Boldest and simplest. It is attached, not floating.','gray')
(P/'canvas.json').write_text(json.dumps(c,ensure_ascii=False,indent=1),encoding='utf-8')
for n,(t,w,h) in SIZE.items(): s=(P/f'{n}.dc.html').read_text(encoding='utf-8'); assert f'height: {h}px' in s and f'"height": {h}' in s,n
print(len(nb),[p['name'] for p in c['pages']])
