import json, pathlib, re, sys
sys.path.insert(0,str(pathlib.Path(__file__).parent.parent/'sill'))
from core import G
ROOT=pathlib.Path(__file__).parent; P=ROOT/'project'; P.mkdir(exist_ok=True); SHOTS=pathlib.Path('D:/Development/projects/Basktar/prototypes/phase0/shots')
W=dict(sky='928148f9c24d0c7476aa858fd2010244',ember='74d3c0c20d318b5db972050bf15f83f2',dune='75d9343017ede5316b90f286bca93d64',tide='82fdd49e4984dfddef24f4dd2f83f451')
I=dict(files='9a66a9f2fd08b5f6c3c3a5a83707dc2b',firefox='90c03c07826cc22f82d695a714c9f2be',code='f3957fcbee5f6ed9166c0f12f1858cee',terminal='9386a9110aec0943fb7289ff9f20be02',notepad='c515b78aebd25c45e6803549e152cdd1',calculator='8d4dd90b4f4f1eede0f2e55104fade02',settings='3c57332960eac0ee73fde9e0009c62e4',store='3c41a7771c9d2de66d8089c0f3060087',clock='789b8425c56274c53eeade025b87b485',camera='50077725498ffbeaadb1d9f51ab93216',media='a4ffb3c08ea542ee5d227ab6d22fb136',edge='0b99a005bdfc5b6e97bc0623eb6655a6',snip='9181dfde8ac953945a4d925478831e6d',taskmgr='c0ec0d037683b2a7e16ad1d90bb3b22f')
N=dict(files='File Explorer',firefox='Firefox',code='Visual Studio Code',terminal='Terminal',notepad='Notepad',calculator='Calculator',settings='Settings',store='Microsoft Store',clock='Clock',camera='Camera',media='Media Player',edge='Microsoft Edge',snip='Snipping Tool',taskmgr='Task Manager')
T=dict(files='Documents',firefox='Release notes',code='main.rs, basktar',terminal='cargo build',notepad='Ideas.txt',media='Late Morning, side A',settings='Display')
SET=['files','firefox','code','terminal','notepad','media','settings']; RUN={'files','firefox','code','terminal','media'}
LINK='<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:opsz,wght@14..32,400..700&amp;display=swap">'
FF="Inter, 'Segoe UI Variable Text', 'Segoe UI', sans-serif"
SIZE={}
def page(name,title,body,w,h,css='',js='return {};',state='',props=None):
    SIZE[name]=(title,w,h); pr=dict(props or {}); pr['$preview']={'width':w,'height':h}
    (P/f'{name}.dc.html').write_text(f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
{LINK}
<style>
body{{margin:0}}
a{{color:#0a63c9}}a:hover{{color:#084b99}}
button{{font:inherit;color:inherit;letter-spacing:inherit;border:0;background:none;padding:0;cursor:default}}
button:focus-visible{{outline:2px solid #fff;outline-offset:3px;border-radius:12px}}
{css}</style>
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{json.dumps(pr)}'>
class Component extends DCLogic {{
{state}renderVals() {{
{js}
}}
}}
</script>
</body>
</html>
''',encoding='utf-8',newline='\n')
def g(n,s=18,x='',sw=1.6): o,l=G[n]; return f'<svg aria-hidden="true" width="{s}" height="{s}" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round" style="display: block; flex: none; {x}">{o}{l}</svg>'
def ic(k,s,x=''): return f'<img src="/_blob/{I[k]}" alt="" width="{s}" height="{s}" style="display: block; object-fit: contain; {x}">'
def wp(k,x=''): return f'<img src="/_blob/{W[k]}" alt="" style="position: absolute; left: 0; top: 0; width: 100%; height: 100%; object-fit: cover; {x}">'
SQ='corner-shape: superellipse(1.35); '
# ============================================================ A. UNIBODY
FIN=dict(sky=dict(a='#E3EEF4',b='#C2D7E3',c='#A9C3D2',ink='#10242F',sub='#2C4756',pad='rgba(255,255,255,.30)'),
 silver=dict(a='#F4F2EF',b='#DDD9D4',c='#C6C1BB',ink='#23201D',sub='#4A4641',pad='rgba(255,255,255,.42)'),
 pine=dict(a='#3E6E64',b='#2A524A',c='#1E3F39',ink='#EAF7F2',sub='#B9D6CD',pad='rgba(255,255,255,.10)'),
 graphite=dict(a='#5A5B60',b='#3E3F44',c='#2C2D31',ink='#F4F4F5',sub='#C6C7CB',pad='rgba(255,255,255,.09)'))
def metal(f): return f"background: linear-gradient(180deg, {FIN[f]['a']} 0%, {FIN[f]['b']} 46%, {FIN[f]['c']} 100%); color: {FIN[f]['ink']}"
def edge(dark): return f"box-shadow: 0 0 0 .5px rgba(0,0,0,.45), inset 0 1px 0 rgba(255,255,255,{.28 if dark else .95}), inset 0 0 0 1px rgba(255,255,255,{.05 if dark else .22}), inset 0 -1px 1px rgba(0,0,0,{.35 if dark else .16}), 0 2px 5px rgba(0,0,0,.22), 0 22px 44px -6px rgba(0,0,0,.42)"
isd=lambda f:f in('pine','graphite')
def etch(f): return '' if isd(f) else 'text-shadow: 0 1px 0 rgba(255,255,255,.55); '
def well(inner,f,r=14,p=4,gap=4,x=''): return f'<div style="display: flex; gap: {gap}px; padding: {p}px; border-radius: {r}px; {SQ}background: #08090A; box-shadow: inset 0 1px 3px #000, inset 0 0 0 .5px #000, 0 1px 0 rgba(255,255,255,{.16 if isd(f) else .75}); {x}">{inner}</div>'
KEY='background: linear-gradient(180deg, #2B2D31 0%, #1E2023 60%, #191B1D 100%)'
def keyfx(st): 
    b='inset 0 .5px 0 rgba(255,255,255,.22), inset 0 -.5px 0 rgba(0,0,0,.5)'
    return {'on':b+', 0 0 0 1px rgba(255,255,255,.80), 0 0 9px 1.5px rgba(255,255,255,.62)','run':b+', 0 0 0 .5px rgba(0,0,0,.8), 0 3px 3px -1px rgba(255,255,255,.95), 0 2px 1px -1px #FFFFFF','':b+', 0 0 0 .5px rgba(0,0,0,.8)'}[st]
def key(k,st='',w=48,h=44,s=30): return f'<button aria-label="{N[k]}" style="width: {w}px; height: {h}px; border-radius: 10px; {SQ}display: flex; align-items: center; justify-content: center; {KEY}; box-shadow: {keyfx(st)}">{ic(k,s)}</button>'
def ubar(f,mid,h=64):
    ff=FIN[f]
    return f'''<div style="display: inline-flex; align-items: center; height: {h}px; box-sizing: border-box; padding: 6px; border-radius: 20px; {SQ}{metal(f)}; {edge(isd(f))}; font-family: {FF}">
<button aria-label="9:41, Tuesday December 29" style="padding: 0 20px 0 16px; text-align: left; {etch(f)}white-space: nowrap"><span style="display: block; font-size: 17px; line-height: 20px; font-weight: 600; letter-spacing: -.015em; font-feature-settings: 'tnum'">9:41</span><span style="display: block; font-size: 11.5px; line-height: 15px; color: {ff['sub']}">Tue, Dec 29</span></button>
{well(mid,f)}
<div style="display: flex; align-items: center; gap: 14px; padding: 0 16px 0 18px">{g('wifi',18)}{g('volume',18)}<span style="display: flex; align-items: center; gap: 6px; font-size: 13px; font-weight: 550; {etch(f)}">{g('battery',20)}64%</span>{g('bell',18)}</div></div>'''
def st(k,on='code'): return 'on' if k==on else 'run' if k in RUN else ''
def upanel(f):
    ff=FIN[f]
    def ck(gl,t,s,on): return f'<button aria-pressed="{str(on).lower()}" style="flex: 1; height: 72px; border-radius: 11px; {SQ}{KEY}; box-shadow: {keyfx("on" if on else "")}; color: {"#FFFFFF" if on else "#9A9CA1"}; padding: 11px 12px; display: flex; flex-direction: column; justify-content: space-between; align-items: flex-start; text-align: left">{g(gl,20)}<span style="font-size: 12.5px; line-height: 15px; font-weight: 550; white-space: nowrap">{t}</span></button>'
    pad=lambda gl,p,l:f'<div role="img" aria-label="{l} {p}%" style="position: relative; height: 46px; border-radius: 13px; {SQ}overflow: hidden; background: {ff["pad"]}; box-shadow: inset 0 0 0 1px rgba(0,0,0,{.35 if isd(f) else .17}), 0 1px 0 rgba(255,255,255,{.10 if isd(f) else .6})"><span style="position: absolute; left: 0; top: 0; bottom: 0; width: {p}%; background: rgba(255,255,255,{.20 if isd(f) else .62}); box-shadow: 1px 0 0 rgba(0,0,0,.16)"></span><span style="position: absolute; left: 14px; top: 14px">{g(gl,18)}</span><span style="position: absolute; right: 14px; top: 13px; font-size: 13px; line-height: 20px; font-weight: 550; font-feature-settings: \'tnum\'">{p}</span></div>'
    return f'''<div style="width: 344px; box-sizing: border-box; padding: 10px; border-radius: 26px; {SQ}{metal(f)}; {edge(isd(f))}; font-family: {FF}; display: flex; flex-direction: column; gap: 10px">
{well(f'<div style="display: flex; gap: 5px">{ck("wifi","Studio 5G",0,True)}{ck("bluetooth","Bluetooth",0,True)}{ck("moon","Focus",0,False)}</div><div style="display: flex; gap: 5px">{ck("half","Dark",0,False)}{ck("display","Extend",0,True)}{ck("leaf","Low power",0,False)}</div>',f,17,5,5,"flex-direction: column")}
{pad("sun",72,"Brightness")}{pad("volume",45,"Volume")}
<div style="display: flex; align-items: center; justify-content: space-between; padding: 2px 8px 4px; font-size: 13px; {etch(f)}"><span style="font-weight: 600">64%</span><span style="color: {ff['sub']}">3 hr 10 min left</span></div></div>'''
# ============================================================ B. LENS
def ring(r,a=.85): return f'<span aria-hidden="true" style="position: absolute; left: 0; top: 0; right: 0; bottom: 0; border-radius: {r}px; {SQ}padding: 1.25px; pointer-events: none; background: linear-gradient(155deg, rgba(255,255,255,{a}) 0%, rgba(255,255,255,.22) 28%, rgba(255,255,255,.06) 52%, rgba(255,255,255,.20) 78%, rgba(255,255,255,{a*.7:.2f}) 100%); -webkit-mask: linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0); mask: linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0)"></span>'
def lens(inner,r,x='',tint='rgba(16,18,22,.42)'): return f'<div style="position: relative; border-radius: {r}px; {SQ}background: linear-gradient(180deg, rgba(255,255,255,.13), rgba(255,255,255,.03) 45%, rgba(255,255,255,.07)), {tint}; backdrop-filter: blur(22px) saturate(1.7) brightness(1.06); box-shadow: inset 0 1px 14px rgba(255,255,255,.10), 0 1px 2px rgba(0,0,0,.30), 0 24px 54px -8px rgba(0,0,0,.55); color: #FFFFFF; font-family: {FF}; {x}">{inner}{ring(r)}</div>'
def lbar(mid,name='Visual Studio Code',title='main.rs, basktar',tint='rgba(16,18,22,.42)'): return lens(f'''<div style="display: grid; grid-template-columns: 300px auto 300px; align-items: center; height: 72px"><div style="padding-left: 26px; white-space: nowrap"><span style="display: block; font-size: 15px; line-height: 19px; font-weight: 600; letter-spacing: -.01em">{name}</span><span style="display: block; font-size: 12.5px; line-height: 17px; color: rgba(255,255,255,.78)">{title}</span></div><div style="display: flex; gap: 10px; align-items: center">{mid}</div><div style="display: flex; align-items: center; justify-content: flex-end; gap: 16px; padding-right: 26px; font-size: 14px; font-weight: 550; font-feature-settings: 'tnum'">{g('wifi',18)}{g('volume',18)}{g('battery',20)}<span>9:41</span></div></div>''',26,'display: inline-block',tint)
def licon(k,on='code',s=44): 
    a=k==on; r=k in RUN
    return f'<button aria-label="{N[k]}" style="position: relative; width: 56px; height: 72px; display: flex; align-items: center; justify-content: center"><span aria-hidden="true" style="position: absolute; left: -28px; right: -28px; bottom: 0; height: 66px; background: radial-gradient(ellipse 46% 88% at 50% 100%, rgba(255,255,255,.46), rgba(255,255,255,.17) 42%, rgba(255,255,255,.04) 74%, transparent 100%); opacity: {1 if a else 0}"></span>{ic(k,s,"position: relative; filter: drop-shadow(0 3px 5px rgba(0,0,0,.35))")}<span aria-hidden="true" style="position: absolute; bottom: 5px; left: 50%; width: {18 if a else 4}px; height: 3.5px; margin-left: {-9 if a else -2}px; border-radius: 2px; background: #FFFFFF; opacity: {1 if a else .72 if r else 0}"></span></button>'
def llaunch():
    grid=''.join(f'<div style="display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 14px 4px 12px; border-radius: 16px; {SQ}background: {"rgba(255,255,255,.16)" if i==0 else "transparent"}; font-size: 12.5px; line-height: 16px; white-space: nowrap">{ic(k,56,"filter: drop-shadow(0 4px 8px rgba(0,0,0,.35))")}{N[k]}</div>' for i,k in enumerate(['code','firefox','files','terminal','notepad','calculator','clock','store','camera','settings']))
    return lens(f'<div style="padding: 18px 20px 20px"><div style="display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 6px">{grid}</div><div style="display: flex; align-items: center; gap: 12px; height: 52px; margin-top: 14px; padding: 0 18px; border-radius: 16px; {SQ}background: rgba(255,255,255,.13); font-size: 18px; letter-spacing: -.01em; color: rgba(255,255,255,.82)">{g("search",20)}Search apps</div></div>',30,'width: 720px')
# ============================================================ C. BEZEL
def concave(side,s=20): return f'<span aria-hidden="true" style="position: absolute; bottom: 0; {side}: -{s-.5}px; width: {s}px; height: {s}px; background: radial-gradient(circle at {"0 0" if side=="left" else "100% 0"}, transparent {s-.5}px, #000 {s}px)"></span>'
def bicon(k,on='code'):
    a=k==on; return f'<button aria-label="{N[k]}" style="position: relative; width: 52px; height: 48px; border-radius: 15px; {SQ}display: flex; align-items: center; justify-content: center; background: {"rgba(255,255,255,.17)" if a else "transparent"}">{ic(k,34)}<span aria-hidden="true" style="position: absolute; bottom: 1px; left: 50%; width: 4px; height: 4px; margin-left: -2px; border-radius: 50%; background: #FFFFFF; opacity: {.0 if a else .62 if k in RUN else 0}"></span></button>'
def bbar(mid,opened=''): return f'''<div style="position: relative; display: inline-flex; align-items: center; height: 62px; background: #000; color: #FFF; border-radius: 26px {0 if opened else 26}px 0 0; {SQ}font-family: {FF}">{concave("left")}{concave("right")}<span style="padding: 0 22px 0 26px; font-size: 20px; font-weight: 600; letter-spacing: -.02em; font-feature-settings: 'tnum'">9:41</span><div style="display: flex; gap: 4px">{mid}</div><div style="display: flex; align-items: center; gap: 15px; padding: 0 26px 0 24px; font-size: 13.5px; font-weight: 550">{g('wifi',18)}{g('volume',18)}<span style="display: flex; gap: 6px; align-items: center">{g('battery',20)}64%</span></div>{opened}</div>'''
def bpanel():
    c=lambda gl,t,on:f'<div style="display: flex; flex-direction: column; align-items: center; gap: 9px; font-size: 12px; color: {"#FFF" if on else "#A5A6AB"}"><button aria-label="{t}" aria-pressed="{str(on).lower()}" style="width: 58px; height: 58px; border-radius: 50%; display: flex; align-items: center; justify-content: center; background: {"#FFFFFF" if on else "#232427"}; color: {"#000" if on else "#FFF"}">{g(gl,23)}</button>{t}</div>'
    s=lambda gl,p,l:f'<div role="img" aria-label="{l} {p}%" style="position: relative; height: 50px; border-radius: 17px; {SQ}overflow: hidden; background: #232427"><span style="position: absolute; left: 0; top: 0; bottom: 0; width: {p}%; background: #FFFFFF"></span><span style="position: absolute; left: 16px; top: 15px; color: #000">{g(gl,20)}</span></div>'
    return f'<div style="position: absolute; right: 0; bottom: 61px; width: 372px; box-sizing: border-box; padding: 26px 24px 8px; background: #000; border-radius: 34px 34px 0 0; {SQ}"><span aria-hidden="true" style="position: absolute; left: -25.5px; bottom: 0; width: 26px; height: 26px; background: radial-gradient(circle at 0 0, transparent 25.5px, #000 26px)"></span><div style="display: flex; justify-content: space-between; margin-bottom: 22px">{c("wifi","Studio 5G",True)}{c("bluetooth","Bluetooth",True)}{c("moon","Focus",False)}{c("half","Dark",False)}</div><div style="display: flex; flex-direction: column; gap: 10px">{s("sun",72,"Brightness")}{s("volume",45,"Volume")}</div></div>'
def screen(bg,inner,w=1920,h=1080,r=0): return f'<div style="position: relative; width: {w}px; height: {h}px; overflow: hidden; background: #111; border-radius: {r}px">{wp(bg)}{inner}</div>'
def at(x,c): return f'<div style="position: absolute; {x}">{c}</div>'
def center(b,c): return at(f'left: 0; right: 0; bottom: {b}px; display: flex; justify-content: center',c)
def preview(names,out):
    h=''; js=(ROOT.parent/'sill/shim.js').read_text()
    for n in names:
        s=(P/f'{n}.dc.html').read_text(encoding='utf-8'); css=re.search(r'<style>(.*?)</style>',s,re.S)[1]; body=re.search(r'</helmet>(.*?)</x-dc>',s,re.S)[1]; cl=re.search(r'data-props=.*?>\n(.*?)</script>',s,re.S)[1]; i=n.replace('-','_')
        h+=f'<style>{css}</style><template id="t{i}">{body}</template><div class="fr" id="{i}" style="width:{SIZE[n][1]}px;margin-bottom:24px"></div>'; js+=f'B.{i}=mount(document.getElementById("{i}"),document.getElementById("t{i}").content,({cl.strip()}),{{}});'
    d='<!doctype html><meta charset="utf-8">'+LINK+'<body>'+h+'<script>'+js+'</script>'
    for k,b in I.items(): d=d.replace('/_blob/'+b,f'icons256/{k}.png')
    for k,b in W.items(): d=d.replace('/_blob/'+b,f'wall/{k}.jpg')
    (SHOTS/f'{out}.html').write_text(d,encoding='utf-8')
