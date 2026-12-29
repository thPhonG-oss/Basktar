from glass import *
c=json.load(open(P/'canvas.json',encoding='utf-8')); b=c['boards']
t,w,hh=SIZE['Fr-Native']; n={'Fr-Native.dc.html':{'x':0,'y':4290,'w':w,'h':hh,'title':t,'page':'frame'}}
c['boards']={**n,**{k:v for k,v in b.items() if k!='Fr-Native.dc.html'}}; c['order']=[k for k in c['boards'] if k!='Fr-Native.dc.html']+['Fr-Native.dc.html']
c['boards']['Fr-Live.dc.html']['title']='Black, live (chosen)'
c['notes']['fr_1']['text']='Black is the chosen version. Press Play, click the keys, open search, switch workspaces, and try the four scenes (click the clock). Glass is kept for reference.'
(P/'canvas.json').write_text(json.dumps(c,ensure_ascii=False,indent=1),encoding='utf-8'); print(len(c['boards']),hh)
