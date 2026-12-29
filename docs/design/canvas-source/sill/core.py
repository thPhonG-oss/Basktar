import json, pathlib, re, base64
ROOT=pathlib.Path(__file__).parent; P=ROOT/'project'
BLOB=dict(files='7f045b6edfc86d74102b59bae1cc5526',firefox='f79ca075975ab9f42f5ac58d52d573bb',code='e6225334962becf500885354d723394d',terminal='8e953683c63ec8c65ad269541ef14d0b',pdf='8820da4805249fd978d0b9a9d98d17d9',registry='87e1f69652149df1bbe0f54b40c73474',notepad='b5f249031a3e818df1cd5f1307f25e46',taskmgr='b25487d94d66512e560eb0109e8db351',charmap='cf2a31368ec614d67b847235305f79c1',control='7cd40243642cc0eb8bc1da2e9b32e433',remote='f958756525055493e62525de75c3d121',magnify='af0e466ac3d739c665f060e38be6b473',osk='8fff1c0cc00228910b60df03a638c9f8',cmd='4561988b52ca0fa2d7f699d5cb79c171')
NAME=dict(files='File Explorer',firefox='Firefox',code='Visual Studio Code',terminal='Terminal',pdf='SumatraPDF',registry='Registry Editor',notepad='Notepad',taskmgr='Task Manager',charmap='Character Map',control='Control Panel',remote='Remote Desktop',magnify='Magnifier',osk='On-Screen Keyboard',cmd='Command Prompt')
# ---------------------------------------------------------------- tokens: the one source
COLOR={ # name: (day, dusk, use)
'bg':('#DDE4DB','#1A2320','Nền cửa sổ, nền mặc định của desktop'),
'surface':('#F3F6F0','#28332F','Mặt đá: menu, panel, cửa sổ'),
'surface-raised':('#FCFDFA','#33403B','Ô nhập, hàng nổi trên panel'),
'glass':('rgba(243,246,240,.86)','rgba(40,51,47,.88)','Ô kính, chỉ dùng cho taskbar'),
'sill':('#24302C','#0E1513','Bậu đặc ở đáy mọi bề mặt'),
'on-sill':('#EEF2EA','#EEF2EA','Chữ trên sill, tooltip'),
'text':('#1A2320','#EEF2EA','Chữ chính'),
'text-secondary':('#46534D','#BDC8C0','Chữ phụ'),
'text-muted':('#5B6861','#A6B2A9','Ghi chú, nhãn'),
'border':('rgba(26,35,32,.20)','rgba(238,242,234,.18)','Viền bề mặt và ô nhập'),
'separator':('rgba(26,35,32,.11)','rgba(238,242,234,.10)','Đường chia bên trong'),
'accent':('#2B6650','#A5D6BB','Nút chính, liên kết, thanh trượt'),
'on-accent':('#FFFFFF','#13201B','Chữ trên accent'),
'hover':('rgba(26,35,32,.07)','rgba(238,242,234,.08)','Lớp phủ khi rê chuột'),
'pressed':('rgba(26,35,32,.13)','rgba(238,242,234,.15)','Lớp phủ khi nhấn'),
'sun':('#F6CF5F','#F6CF5F','Nắng: đang dùng, đang bật'),
'sun-wash':('#FAE4A0','#6B6136','Mảng nắng trên bề mặt'),
'alert':('#F2A168','#F2A168','Vạch chú ý, chỉ nằm trên sill'),
'on-sun':('#1A2320','#1A2320','Chữ và glyph trên sun'),
'focus':('#1A2320','#FFF3C9','Vòng focus bàn phím'),
'success':('#23704A','#7FCF9C','Thành công, đang sạc'),
'warning':('#97460A','#F2A168','Cảnh báo, app cần chú ý'),
'error':('#AE3129','#F39186','Lỗi, hành động xoá'),
'disabled':('#8B9690','#66736C','Chữ và glyph bị tắt'),
}
SP=[2,4,8,12,16,24,32]
RAD={'r-pane':3,'r-control':6,'r-surface':14}
SHADOW={'rest':'0 1px 2px rgba(14,21,19,.16)','raised':'0 8px 20px rgba(14,21,19,.20)','lifted':'0 18px 44px rgba(14,21,19,.28)'}
LIGHT={ # hour: name, from, rim colour, peak %, shadow dx dy, patch polygon
'morning':('Sáng','05:00 đến 10:00','#FFF6D6',16,8,10,'polygon(26% 0,100% 0,74% 100%,0 100%)'),
'noon':('Trưa','10:00 đến 15:00','#FFFFFF',50,0,12,'polygon(8% 0,92% 0,92% 100%,8% 100%)'),
'evening':('Chiều','15:00 đến 19:00','#FFE0A6',84,-8,10,'polygon(0 0,74% 0,100% 100%,26% 100%)'),
'night':('Tối','19:00 đến 05:00','#F3DDAE',50,0,6,'polygon(16% 0,84% 0,100% 100%,0 100%)')}
EASE={'ease-out':'cubic-bezier(.16,1,.3,1)','ease-move':'cubic-bezier(.2,0,0,1)','ease-in':'cubic-bezier(.4,0,1,1)'}
DUR={'instant':80,'quick':120,'base':180,'open':220,'close':150,'daylight':1200}
def cssvars(i): return ';'.join(f'--{k}:{v[i]}' for k,v in COLOR.items())
FLINK='<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Commissioner:FLAR,VOLM,wght@0..100,0..100,100..900&amp;display=swap">'
UI="Commissioner, 'Segoe UI Variable Text', 'Segoe UI', sans-serif"
FLARE="font-variation-settings: 'FLAR' 100, 'VOLM' 60"
CSS=f''':root,.day{{{cssvars(0)}}}
.dusk{{{cssvars(1)}}}
body{{margin:0}}
a{{color:var(--accent)}}a:hover{{color:var(--text)}}
button,input{{font:inherit;color:inherit;letter-spacing:inherit}}
.t{{border-collapse:separate;border-spacing:0;overflow:clip;font-variant-numeric:tabular-nums}}
.t tbody tr:last-child th,.t tbody tr:last-child td{{border-bottom:0 !important}}
'''
TITLES={}
FIT=json.loads((ROOT/'fit.json').read_text()) if (ROOT/'fit.json').exists() else {}
def page(name,title,body,w,h,css='',props=None,js='return {};',state=''):
    if name in FIT: body=body.replace(f'height: {h}px',f'height: {FIT[name]}px',1); h=FIT[name]
    pr=dict(props or {}); pr['$preview']={'width':w,'height':h}; TITLES[name]=(title,w,h)
    (P/f'{name}.dc.html').write_text(f'''<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
{FLINK}
<style>
{CSS}{css}</style>
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{json.dumps(pr,ensure_ascii=False)}'>
class Component extends DCLogic {{
{state}renderVals() {{
{js}
}}
}}
</script>
</body>
</html>
''',encoding='utf-8',newline='\n')
v=lambda k:f'var(--{k})'
# ---------------------------------------------------------------- glyphs, 20 grid, 1.5 stroke, square cut; (outline, area that lights up)
G={
'wifi':('<path d="M2.6 8.4a10.4 10.4 0 0 1 14.8 0M5.6 11.5a6.2 6.2 0 0 1 8.8 0"></path><rect x="8.9" y="14" width="2.2" height="2.2" fill="currentColor" stroke="none"></rect>',''),
'bluetooth':('<path d="M5.8 6.4l8.2 7.2-4 3.4V3l4 3.4-8.2 7.2"></path>',''),
'volume':('<path d="M2.8 7.8h3.4L10.3 4.2v11.6L6.2 12.2H2.8z"></path><path d="M13 7.2a4 4 0 0 1 0 5.6M15.4 4.9a7.2 7.2 0 0 1 0 10.2"></path>',''),
'sun':('<rect x="7" y="7" width="6" height="6"></rect><path d="M10 1.8v2.4M10 15.8v2.4M1.8 10h2.4M15.8 10h2.4M4.2 4.2l1.7 1.7M14.1 14.1l1.7 1.7M15.8 4.2l-1.7 1.7M5.9 14.1l-1.7 1.7"></path>',''),
'battery':('<rect x="1.8" y="6" width="14" height="8"></rect><path d="M18.2 8.6v2.8"></path>','<rect x="3.6" y="7.8" width="7" height="4.4" fill="currentColor" stroke="none"></rect>'),
'moon':('<path d="M16.2 12.4A6.9 6.9 0 0 1 7.6 3.8a6.9 6.9 0 1 0 8.6 8.6z"></path>',''),
'display':('<rect x="2" y="3.6" width="16" height="10.4"></rect><path d="M6.4 17h7.2"></path>',''),
'leaf':('<path d="M4.6 15.4C3.4 8.6 8 4 16.4 3.6c.2 8.4-4.6 13-11.8 11.8zM3 17.2c2.4-4 5-6.6 8.2-8.4"></path>',''),
'search':('<circle cx="8.6" cy="8.6" r="5.4"></circle><path d="M12.8 12.8l4.4 4.4"></path>',''),
'sliders':('<path d="M2.4 6h7.4M14.6 6h3M2.4 14h2.8M10 14h7.6"></path><rect x="10" y="3.8" width="4.4" height="4.4"></rect><rect x="5.4" y="11.8" width="4.4" height="4.4"></rect>',''),
'close':('<path d="M5 5l10 10M15 5L5 15"></path>',''),
'up':('<path d="M4.6 12.4L10 7l5.4 5.4"></path>',''),'down':('<path d="M4.6 7.6L10 13l5.4-5.4"></path>',''),'right':('<path d="M7.6 4.6L13 10l-5.4 5.4"></path>',''),'left':('<path d="M12.4 4.6L7 10l5.4 5.4"></path>',''),
'pin':('<path d="M6.8 2.8h6.4v6l2.2 3.4H4.6l2.2-3.4zM10 12.4v5.2"></path>',''),
'bell':('<path d="M4.8 13.6V9a5.2 5.2 0 0 1 10.4 0v4.6l1.6 1.6H3.2zM8 18h4"></path>',''),
'cpu':('<rect x="4.6" y="4.6" width="10.8" height="10.8"></rect><rect x="8" y="8" width="4" height="4"></rect><path d="M7.4 1.8v2.4M12.6 1.8v2.4M7.4 15.8v2.4M12.6 15.8v2.4M1.8 7.4h2.4M1.8 12.6h2.4M15.8 7.4h2.4M15.8 12.6h2.4"></path>',''),
'memory':('<rect x="1.8" y="5.4" width="16.4" height="7.6"></rect><path d="M5.6 8v2.4M10 8v2.4M14.4 8v2.4M4.4 13.4v2.4M15.6 13.4v2.4"></path>',''),
'network':('<path d="M6.2 3v12.4M2.8 12l3.4 3.4L9.6 12M13.8 17V4.6M10.4 8l3.4-3.4L17.2 8"></path>',''),
'panes':('<rect x="2.6" y="2.6" width="14.8" height="14.8"></rect><path d="M10 2.6v14.8M2.6 10h14.8"></path>',''),
'check':('<path d="M3.8 10.4l4.2 4.2 8.2-9"></path>',''),
'plus':('<path d="M10 3.6v12.8M3.6 10h12.8"></path>',''),
'half':('<rect x="2.8" y="2.8" width="14.4" height="14.4"></rect><path d="M10 2.8h7.2v14.4H10z" fill="currentColor" stroke="none"></path>',''),
'dock':('<rect x="2" y="3.4" width="16" height="13.2"></rect><path d="M5.4 13.4h9.2" stroke-width="2.6"></path>',''),
'info':('<rect x="2.8" y="2.8" width="14.4" height="14.4"></rect><path d="M10 9v5M10 5.8v1.4"></path>',''),
'alert':('<path d="M10 2.8l8 14H2zM10 8v4.2M10 13.6v1.4"></path>',''),
'more':('<path d="M4 10h.02M10 10h.02M16 10h.02" stroke-width="2.6"></path>',''),
'mail':('<rect x="2" y="4.4" width="16" height="11.2"></rect><path d="M2.4 5l7.6 6 7.6-6"></path>',''),
'download':('<path d="M10 2.8v10M5.6 8.6l4.4 4.4 4.4-4.4M3.4 17h13.2"></path>',''),
}
def g(n,s=20,c='currentColor',x=''): o,l=G[n]; return f'<svg aria-hidden="true" width="{s}" height="{s}" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter" style="display: block; flex: none; color: {c}; {x}">{o}{l}</svg>'
def icon(k,s=28,x=''): return f'<img src="/_blob/{BLOB[k]}" alt="" width="{s}" height="{s}" style="display: block; object-fit: contain; object-position: 50% 100%; {x}">'
# ---------------------------------------------------------------- wallpaper: daylight through a window onto a plaster wall
def wall(uid,theme='day',hour='morning',w=1920,h=1080,x0=None):
    wallc,patch,op={'day':('#CFDACF','#FBF1C9',.92),'dusk':('#1F2B27','#A6925A',.34)}[theme]
    if hour=='evening': patch,op=('#FFDFA0',.85) if theme=='day' else ('#C08A4A',.36)
    if hour=='noon': patch='#FFFDF0' if theme=='day' else patch
    k={'morning':-.42,'noon':0,'evening':.42,'night':-.2}[hour]; cx=x0 if x0 is not None else w*.60; pw,ph=h*.19,h*.235; gx,gy=h*.022,h*.024
    pan=''
    for r in range(3):
        for c in range(3):
            X=cx+(c-1.5)*(pw+gx); Y=h*.09+r*(ph+gy); s=lambda px,py:f'{px+k*(py-h*.09):.0f} {py:.0f}'
            pan+=f'<path d="M{s(X,Y)}L{s(X+pw,Y)}L{s(X+pw,Y+ph)}L{s(X,Y+ph)}Z"></path>'
    lx,ly=cx+(k*h*.5)+h*.05,h*.60
    leaf=lambda a,b,r,l:f'<path d="M0 0C{l*.25:.0f} {-l*.2:.0f} {l*.75:.0f} {-l*.2:.0f} {l:.0f} 0C{l*.75:.0f} {l*.16:.0f} {l*.25:.0f} {l*.16:.0f} 0 0Z" transform="translate({a:.0f} {b:.0f}) rotate({r})"></path>'
    u=h/1080; stem=''.join(leaf(lx+dx*u,ly+dy*u,r,l*u) for dx,dy,r,l in [(0,0,-24,190),(-8,-40,-152,170),(12,-86,-46,176),(-2,-130,-128,150),(16,-176,-62,140),(6,-206,-104,120),(4,40,-6,150),(-10,30,-172,140)])
    sh={'day':'#9DB0A2','dusk':'#141D1A'}[theme]
    return f'''<svg aria-hidden="true" viewBox="0 0 {w} {h}" preserveAspectRatio="xMidYMax slice" style="position: absolute; left: 0; top: 0; width: 100%; height: 100%; display: block"><defs><filter id="b{uid}" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur stdDeviation="{5*u:.1f}"></feGaussianBlur></filter><filter id="c{uid}" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="{9*u:.1f}"></feGaussianBlur></filter><clipPath id="p{uid}">{pan}</clipPath></defs><rect width="{w}" height="{h}" fill="{wallc}"></rect><g fill="{patch}" opacity="{op}" filter="url(#b{uid})">{pan}</g><g clip-path="url(#p{uid})"><g fill="{sh}" opacity="{.55 if theme=="day" else .7}" filter="url(#c{uid})">{stem}<path d="M{lx-4*u:.0f} {ly+400*u:.0f}Q{lx+18*u:.0f} {ly+60*u:.0f} {lx+8*u:.0f} {ly-220*u:.0f}L{lx+12*u:.0f} {ly-220*u:.0f}Q{lx+26*u:.0f} {ly+60*u:.0f} {lx+6*u:.0f} {ly+400*u:.0f}Z"></path></g></g></svg>'''
# ---------------------------------------------------------------- taskbar
def marker(st,lift=0):
    base='position: absolute; bottom: -4px; '
    seg=lambda w,l,h=4,c='sun',o=1:f'<span style="{base}left: {l}px; width: {w}px; height: {h}px; background: {v(c)}; opacity: {o}"></span>'
    return {'':'','run':seg(10,17),'active':seg(28,8),'multi':seg(7,13)+seg(7,24),'multi-active':seg(18,8)+seg(7,29),'min':seg(10,17,2,'sun',.75),'alert':seg(28,8,4,'alert')}[st]
def cell(k,st='',hover=False,pressed=False,focus=False,hour='morning',W=44,H=52,I=28,op=1,attrs='',extra=''):
    act=st.endswith('active'); bg=''
    if act: bg=f'<span style="position: absolute; left: 0; top: 0; width: 100%; height: 100%; background: {v("sun-wash")}; clip-path: {LIGHT[hour][6]}"></span>'
    if hover or pressed: bg+=f'<span style="position: absolute; left: 2px; top: 4px; right: 2px; bottom: 4px; border-radius: 6px; background: {v("pressed" if pressed else "hover")}"></span>'
    ring=f'<span style="position: absolute; left: 2px; top: 4px; right: 2px; bottom: 4px; border-radius: 6px; border: 2px solid {v("focus")}"></span>' if focus else ''
    say=NAME[k]+{'':'','run':', đang chạy','active':', đang dùng','multi':', 2 cửa sổ','multi-active':', đang dùng, 2 cửa sổ','min':', đã thu nhỏ','alert':', cần chú ý'}[st]
    dy=1 if pressed else 0
    return f'<button aria-label="{say}" {attrs}style="position: relative; width: {W}px; height: {H}px; padding: 0; border: 0; background: none; cursor: default">{bg}{ring}<span style="position: absolute; left: {(W-24)//2}px; bottom: 7px; width: 24px; height: 4px; background: radial-gradient(ellipse at center, rgba(14,21,19,.34), transparent 70%); opacity: {op}"></span>{icon(k,I,f"position: absolute; left: {(W-I)//2}px; bottom: {9-dy}px; opacity: {op}")}{marker(st)}{extra}</button>'
def pane(inner,l=False,r=False,x=''): return f'<div style="position: relative; display: flex; align-items: stretch; height: 52px; border-radius: {14 if l else 3}px {14 if r else 3}px 0 0; background: {v("glass")}; backdrop-filter: blur(20px) saturate(1.25); {x}">{inner}</div>'
def wsmark(n=4,cur=0,s=10): return f'<span aria-hidden="true" style="display: grid; grid-template-columns: repeat(2, {s}px); gap: 2px">'+''.join(f'<span style="width: {s}px; height: {s}px; background: {v("sun") if i==cur else v("pressed")}; box-shadow: inset 0 0 0 1px {v("text") if i==cur else v("border")}"></span>' for i in range(n))+'</span>'
def clock(t='09:41',d='Thứ Ba, 29/12'): return f'<span style="display: block; text-align: left; white-space: nowrap"><span style="display: block; font-size: 20px; line-height: 22px; font-weight: 600; {FLARE}; font-feature-settings: \'tnum\'">{t}</span><span style="display: block; font-size: 11.5px; line-height: 15px; color: {v("text-secondary")}">{d}</span></span>'
TB=f'position: relative; display: flex; align-items: center; border: 0; background: none; cursor: default'
def ghost(on=False): return f'<span style="position: absolute; left: 2px; top: 4px; right: 2px; bottom: 4px; border-radius: 6px; background: {v("pressed")}"></span>' if on else ''
def groove(): return f'<span aria-hidden="true" style="align-self: center; width: 1px; height: 24px; margin: 0 6px; background: {v("border")}"></span>'
def bar(apps,extra=(),hour='morning',opened='',hover=None,ctx=True,date=True,bell=True,batt='64%',inner=None):
    A=''.join(cell(k,s,hour=hour,hover=(hover==k)) for k,s in apps); E=''.join(cell(k,s,hour=hour,hover=(hover==k)) for k,s in extra)
    c=pane(f'<button aria-label="Desktop 1 trên 4" style="{TB}; width: 44px; justify-content: center; padding: 0">{ghost(opened=="ws")}{wsmark()}</button><button aria-label="9 giờ 41, thứ Ba 29 tháng 12" style="{TB}; padding: 0 16px 0 4px">{clock() if date else clock(d="").replace("line-height: 15px","line-height: 0")}</button>',l=True) if ctx else ''
    m=pane(f'<span style="width: 6px"></span><button aria-label="Tìm và mở ứng dụng" style="{TB}; width: 44px; justify-content: center; padding: 0">{ghost(opened=="launcher")}{g("search",20,x="position: relative")}</button>{groove()}{A}{groove() if E else ""}{E}<span style="width: 6px"></span>')
    s=pane(f'<span style="width: 4px"></span><button aria-label="Biểu tượng khay ẩn" style="{TB}; width: 34px; justify-content: center; padding: 0">{ghost(opened=="tray")}{g("up",16,x="position: relative")}</button><button aria-label="Wi-Fi, âm lượng, pin {batt}" style="{TB}; gap: 10px; padding: 0 10px; font-size: 13px; font-weight: 500">{ghost(opened=="quick")}{g("wifi",18,x="position: relative")}{g("volume",18,x="position: relative")}<span style="position: relative; display: flex; align-items: center; gap: 5px">{g("battery",18)}{batt}</span></button><button aria-label="Thông báo, 3 tin mới" style="{TB}; width: 42px; justify-content: center; padding: 0">{ghost(opened=="bell")}{g("bell",18,x="position: relative")}{"<span style=%sposition: absolute; right: 10px; top: 16px; width: 7px; height: 7px; background: var(--sun); box-shadow: 0 0 0 1.5px var(--text)%s></span>"%(chr(34),chr(34)) if bell else ""}</button>{"" if ctx else f"<button aria-label='9 giờ 41' style='{TB}; padding: 0 10px 0 4px'><span style='font-size: 17px; font-weight: 600'>09:41</span></button>"}<span style="width: 6px"></span>',r=True)
    return barshell(c+m+s,hour)
def barshell(inner,hour='morning'):
    n,_,rc,pk,dx,dy,_p=LIGHT[hour]
    return f'''<div style="position: relative; display: inline-flex; gap: 3px; height: 56px; box-sizing: border-box; padding-bottom: 4px; color: {v("text")}; font-family: {UI}"><span aria-hidden="true" style="position: absolute; left: 0; top: 0; right: 0; bottom: 0; border-radius: 14px 14px 3px 3px; box-shadow: {dx}px {dy}px 28px rgba(14,21,19,.26), 0 1px 3px rgba(14,21,19,.20)"></span><span aria-hidden="true" style="position: absolute; left: 0; right: 0; bottom: 0; height: 4px; border-radius: 0 0 3px 3px; background: {v("sill")}"></span>{inner}<span aria-hidden="true" style="position: absolute; left: 10px; right: 10px; top: 0; height: 1px; pointer-events: none; background: linear-gradient(90deg, rgba(255,255,255,.35), {rc} {pk}%, rgba(255,255,255,.35))"></span></div>'''
APPS=[('files','run'),('firefox','multi'),('code','active'),('terminal','run'),('notepad',''),('pdf','min')]
EXTRA=[('taskmgr','run')]
# ---------------------------------------------------------------- surfaces that stand on a sill
def slab(inner,w,x='',shadow='lifted',lip=True): return f'<div style="position: relative; width: {w}px; box-sizing: border-box; border-radius: 14px 14px 3px 3px; background: {v("surface")}; color: {v("text")}; font-family: {UI}; font-size: 13.5px; line-height: 20px; box-shadow: {SHADOW[shadow]}, 0 0 0 1px {v("border")}; {"padding-bottom: 4px; " if lip else ""}{x}">{inner}'+(f'<span aria-hidden="true" style="position: absolute; left: 0; right: 0; bottom: 0; height: 4px; border-radius: 0 0 3px 3px; background: {v("sill")}"></span>' if lip else '')+'</div>'
# ---------------------------------------------------------------- controls. st: '', hover, pressed, focus, disabled
def ov(st): return f'background-image: linear-gradient({v(st)}, {v(st)}); ' if st in ('hover','pressed') else ''
def ring(st): return f'outline: 2px solid {v("focus")}; outline-offset: 2px; ' if st=='focus' else ''
def btn(t,kind='primary',st='',x=''):
    d=st=='disabled'
    look={'primary':f'background-color: {v("accent")}; color: {v("on-accent")}; border: 1px solid transparent','secondary':f'background-color: {v("surface-raised")}; color: {v("text")}; border: 1px solid {v("border")}','quiet':f'background-color: transparent; color: {v("text")}; border: 1px solid transparent','danger':f'background-color: transparent; color: {v("error")}; border: 1px solid {v("border")}'}[kind]
    if d: look=f'background-color: {v("hover")}; color: {v("disabled")}; border: 1px solid transparent'
    return f'<button {"disabled " if d else ""}style="height: 32px; padding: 0 14px; border-radius: 6px; font-size: 13.5px; font-weight: 600; white-space: nowrap; cursor: default; {look}; {ov(st)}{ring(st)}{"transform: translateY(1px); " if st=="pressed" else ""}{x}">{t}</button>'
def ibtn(gl,lab,st='',on=False,s=18): return f'<button aria-label="{lab}" {"disabled " if st=="disabled" else ""}style="width: 32px; height: 32px; padding: 0; display: inline-flex; align-items: center; justify-content: center; border: 0; border-radius: 6px; cursor: default; background-color: {v("sun-wash") if on else "transparent"}; color: {v("disabled") if st=="disabled" else v("text")}; {ov(st)}{ring(st)}">{g(gl,s)}</button>'
def toggle(on,st='',lab='Bật tắt'):
    d=st=='disabled'; bc=v('disabled') if d else v('text-muted')
    if on: box=f'background-color: {v("disabled") if d else v("sill")}; border: 1.5px solid {v("disabled") if d else v("sill")}; '; kn=f'right: 2px; background: {v("surface") if d else v("sun")}'
    else: box=f'background-color: transparent; border: 1.5px solid {bc}; '; kn=f'left: 2px; background: {bc}'
    return f'<button role="switch" aria-checked="{str(on).lower()}" aria-label="{lab}" {"disabled " if d else ""}style="position: relative; width: 40px; height: 22px; padding: 0; box-sizing: border-box; border-radius: 6px; cursor: default; flex: none; {box}{ov(st)}{ring(st)}"><span style="position: absolute; top: 2px; {kn}; width: {18 if st=="pressed" else 15}px; height: 15px; border-radius: 3px"></span></button>'
def slider(val,st='',lab='Mức',w='100%'):
    d=st=='disabled'; th=12 if st in('hover','pressed') else 10
    return f'<span role="img" aria-label="{lab} {val}%" style="position: relative; display: block; width: {w}; height: 22px"><span style="position: absolute; left: 0; right: 0; top: 8px; height: 6px; border-radius: 3px; background: {v("pressed")}"></span><span style="position: absolute; left: 0; width: {val}%; top: 8px; height: 6px; border-radius: 3px; background: {v("disabled") if d else v("accent")}"></span><span style="position: absolute; left: calc({val}% - {th//2}px); top: 1px; width: {th}px; height: 20px; border-radius: 3px; background: {v("disabled") if d else v("text")}; box-shadow: 0 0 0 2px {v("surface")}; {ring(st)}"></span></span>'
def field(txt,st='',ph=False,gl=None,trail='',lab='Ô nhập',h=36,x=''):
    d=st=='disabled'; bd={'hover':'text-muted','focus':'focus','error':'error'}.get(st,'border'); bw=2 if st in('focus','error') else 1
    col=v('disabled') if d else v('text-muted') if ph else v('text')
    caret=f'<span style="width: 1.5px; height: 17px; background: {v("text")}; margin-left: 1px"></span>' if st=='focus' else ''
    return f'<div style="display: flex; align-items: center; gap: 8px; height: {h}px; box-sizing: border-box; padding: 0 {12-bw}px; border-radius: 6px; background: {v("surface-raised") if not d else v("hover")}; border: {bw}px solid {v(bd)}; color: {col}; font-size: 13.5px; {x}">{g(gl,18,x="opacity: .8") if gl else ""}<span style="display: flex; align-items: center; flex: 1; min-width: 0; white-space: nowrap">{caret if ph else ""}{txt}{"" if ph else caret}</span>{trail}</div>'
def dropdown(t,st='',x=''): return f'<button {"disabled " if st=="disabled" else ""}style="display: inline-flex; align-items: center; justify-content: space-between; gap: 10px; height: 32px; padding: 0 8px 0 12px; border-radius: 6px; border: 1px solid {v("border")}; background-color: {v("surface-raised")}; color: {v("disabled") if st=="disabled" else v("text")}; font-size: 13.5px; white-space: nowrap; cursor: default; {ov(st)}{ring(st)}{x}">{t}{g("down",14)}</button>'
def seg(items,cur,st=''): return f'<div style="display: inline-flex; gap: 2px; padding: 2px; border-radius: 6px; border: 1px solid {v("border")}; {ring(st)}">'+''.join(f'<button aria-pressed="{str(i==cur).lower()}" style="height: 26px; padding: 0 12px; border: 0; border-radius: 4px; font-size: 13px; font-weight: {600 if i==cur else 450}; white-space: nowrap; cursor: default; background-color: {v("sun-wash") if i==cur else "transparent"}; color: {v("disabled") if st=="disabled" else v("text")}; {ov(st) if i==1 and i!=cur else ""}">{t}</button>' for i,t in enumerate(items))+'</div>'
def check(on): return f'<span style="display: inline-flex; width: 18px; height: 18px; box-sizing: border-box; border-radius: 3px; align-items: center; justify-content: center; flex: none; {"background: "+v("sill")+"; color: "+v("sun") if on else "border: 1.5px solid "+v("text-muted")}">{g("check",14) if on else ""}</span>'
def tip(t,sub='',x=''): return f'<span style="display: inline-block; padding: 5px 10px 6px; border-radius: 3px; background: {v("sill")}; color: {v("on-sill")}; font-family: {UI}; font-size: 12.5px; line-height: 17px; font-weight: 500; white-space: nowrap; box-shadow: 0 0 0 1px rgba(238,242,234,.14), {SHADOW["raised"]}; {x}">{t}{"<br><span style=%sfont-weight: 400; opacity: .78%s>"%(chr(34),chr(34))+sub+"</span>" if sub else ""}</span>'
def mi(t,gl=None,key='',st='',danger=False,ic=None): return f'<button style="display: flex; align-items: center; gap: 10px; width: 100%; height: 32px; padding: 0 10px; border: 0; border-radius: 6px; text-align: left; font-size: 13.5px; cursor: default; background-color: transparent; color: {v("disabled") if st=="disabled" else v("error") if danger else v("text")}; {ov(st)}{"box-shadow: inset 0 0 0 2px "+v("focus")+"; " if st=="focus" else ""}">{icon(ic,18) if ic else g(gl,16) if gl else "<span style=%swidth: 16px%s></span>"%(chr(34),chr(34))}<span style="flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{t}</span>{"<span style=%sfont-size: 12px; color: var(--text-muted)%s>"%(chr(34),chr(34))+key+"</span>" if key else ""}</button>'
def hr(x='margin: 4px 10px'): return f'<div style="height: 1px; {x}; background: {v("separator")}"></div>'
def menu(items,w=248,x=''): return slab(f'<div style="padding: 6px">{"".join(items)}</div>',w,x,'raised')
def sec(t,act='',x=''): return f'<div style="display: flex; align-items: baseline; justify-content: space-between; gap: 12px; {x}"><span style="font-size: 13px; font-weight: 600; color: {v("text-secondary")}">{t}</span>{act}</div>'
def link(t): return f'<button style="border: 0; padding: 4px 0; background: none; font-size: 13px; font-weight: 600; color: {v("accent")}; cursor: default">{t}</button>'
def note(ic,app,when,title,body,acts='',close=True,x=''): return f'<div style="display: flex; gap: 12px; {x}">{icon(ic,24,"margin-top: 2px; flex: none")}<div style="flex: 1; min-width: 0"><div style="display: flex; gap: 8px; align-items: center; font-size: 12px; line-height: 16px; color: {v("text-muted")}"><span style="flex: 1">{app}, {when}</span></div><div style="font-weight: 600">{title}</div><div style="color: {v("text-secondary")}">{body}</div>{"<div style=%sdisplay: flex; gap: 8px; margin-top: 10px%s>"%(chr(34),chr(34))+acts+"</div>" if acts else ""}</div>{ibtn("close","Bỏ thông báo",s=14) if close else ""}</div>'
def dot(kind): 
    c={'on':('sun','text'),'ok':('success',None),'warn':('warning',None),'err':('error',None),'off':(None,'text-muted')}[kind]
    return f'<span style="display: inline-block; width: 9px; height: 9px; flex: none; {"background: "+v(c[0])+"; " if c[0] else ""}{"box-shadow: inset 0 0 0 1.5px "+v(c[1]) if c[1] else ""}"></span>'
# ---------------------------------------------------------------- document boards
def board(w,h,title,lead,inner,theme='day',gap=32): return f'''<div class="{theme}" style="width: {w}px; height: {h}px; box-sizing: border-box; padding: 64px 72px; display: flex; flex-direction: column; gap: {gap}px; background: {v("surface")}; color: {v("text")}; font-family: {UI}; font-size: 15px; line-height: 1.55">
<div><h1 style="margin: 0 0 8px; font-size: 38px; line-height: 1.15; font-weight: 600; letter-spacing: -.01em; {FLARE}">{title}</h1><p style="margin: 0; max-width: 940px; text-wrap: pretty; font-size: 16px; color: {v("text-secondary")}">{lead}</p></div>
{inner}
</div>'''
def h2(t,x=''): return f'<h2 style="margin: 0 0 12px; font-size: 19px; line-height: 1.3; font-weight: 600; {x}">{t}</h2>'
def fact(t,b): return f'<div><h3 style="margin: 0 0 4px; font-size: 15px; font-weight: 600">{t}</h3><p style="margin: 0; color: {v("text-secondary")}">{b}</p></div>'
def grid(n,items,gap='24px 40px'): return f'<div style="display: grid; grid-template-columns: repeat({n}, minmax(0, 1fr)); gap: {gap}">'+'\n'.join(items)+'</div>'
def table(cols,rows,fs=14,pad='9px 16px 9px 0'):
    H=''.join(f'<th scope="col" style="width: {w}%; text-align: {a}; vertical-align: bottom; padding: {pad}; font-weight: 600; border-bottom: 1.5px solid {v("text")}">{c}</th>' for c,w,a in cols); B=''
    for r in rows: B+='<tr>'+''.join(f'<{"th scope=%srow%s"%(chr(34),chr(34)) if i==0 else "td"} style="text-align: {cols[i][2]}; vertical-align: top; padding: {pad}; {"font-weight: 600; " if i==0 else ""}border-bottom: 1px solid {v("separator")}">{c or "<br>"}</{"th" if i==0 else "td"}>' for i,c in enumerate(r))+'</tr>\n'
    return f'<table class="t" style="width: 100%; font-size: {fs}px; line-height: 1.45"><thead><tr>{H}</tr></thead><tbody>\n{B}</tbody></table>'
# ---------------------------------------------------------------- checks and local preview
def lum(c): f=lambda x:x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4; return sum(k*f(x/255) for k,x in zip((.2126,.7152,.0722),c))
def rgb(s,on=(255,255,255)):
    if s[0]=='#': return tuple(int(s[i:i+2],16) for i in (1,3,5))
    a=[float(x) for x in re.findall(r'[\d.]+',s)]; return tuple(a[i]*a[3]+on[i]*(1-a[3]) for i in range(3))
def cr(a,b): x,y=sorted((lum(a),lum(b)),reverse=True); return (x+.05)/(y+.05)
def preview(names,out):
    ic='D:/Development/projects/Basktar/prototypes/phase0/shots/icons/'; h=''; js=(ROOT/'shim.js').read_text(encoding='utf-8')
    for n in names:
        s=(P/f'{n}.dc.html').read_text(encoding='utf-8')
        css=re.search(r'<style>(.*?)</style>',s,re.S)[1]; body=re.search(r'</helmet>(.*?)</x-dc>',s,re.S)[1]; cl=re.search(r'data-props=.*?>\n(.*?)</script>',s,re.S)[1]
        i=n.replace('-','_'); h+=f'<style>{css}</style><template id="t{i}">{body}</template><div class="fr" id="{i}" style="width:{TITLES[n][1] if n in TITLES else 1440}px;margin-bottom:24px"></div>'
        js+=f'B.{i}=mount(document.getElementById("{i}"),document.getElementById("t{i}").content,({cl.strip()}),{{}});'
    doc='<!doctype html><meta charset="utf-8">'+FLINK+'<body>'+h+'<script>'+js+'</script>'
    for k,b in BLOB.items(): doc=doc.replace('/_blob/'+b,'icons/'+k+'.png')
    pathlib.Path(f'D:/Development/projects/Basktar/prototypes/phase0/shots/{out}.html').write_text(doc,encoding='utf-8')
