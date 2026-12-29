import json,pathlib,all as _a
from core import TITLES,P
cur=json.load(open('canvas_live.json',encoding='utf-8'))
G=[('v2desk','Desktop chạy thử','Bậu cửa đón nắng',[['Desktop'],['Family-Day','Family-Dusk']]),
('v2kham','1. Khám phá','Ba hướng, chọn một',[['Dir-Sill','Dir-Typeline'],['Dir-Keybed','Dir-Compare']]),
('v2nhan','2. Nhận diện','Nhận diện',[['Id-Philosophy','Id-Mood'],['Id-Light','Id-Icons']]),
('v2nen','3. Nền tảng','Nền tảng thiết kế',[['Fd-Color','Fd-Type'],['Fd-Geometry','Fd-Material'],['Fd-Motion']]),
('v2comp','4. Component','Thư viện component',[['Cp-Controls','Cp-Controls-Dusk'],['Cp-Surfaces','Cp-Specs']]),
('v2task','5. Taskbar','Taskbar',[['Tb-Anatomy','Tb-States'],['Tb-Menus','Tb-Interaction'],['Tb-Displays']]),
('v2mat','6. Các bề mặt','Các bề mặt mở ra từ taskbar',[['Sf-Launcher','Sf-Quick'],['Sf-Tray','Sf-Monitor'],['Sf-Settings','Sf-Settings-More']]),
('v2spec','7. Đặc tả và bàn giao','Đặc tả và bàn giao',[['Sp-Behavior','Sp-Keyboard'],['Sp-Edge','Ho-Tokens'],['Ho-Structure']])]
ren={'huong':'Cũ: ba hướng kính','system':'Cũ: design system kính'}
for p in cur['pages']: p['name']=ren.get(p['id'],p['name'])
old={p['id']:p for p in cur['pages'] if not p['id'].startswith('v2')}
cur['pages']=[{'id':a,'name':b} for a,b,_,_ in G]+[old[k] for k in ('kientruc','huong','system')]
nb={}
for pid,_,t,rows in G:
    y=0; mw=0
    for r in rows:
        x=0
        for n in r:
            ti,w,h=TITLES[n]; e={'x':x,'y':y,'w':w,'h':h,'title':ti,'page':pid}
            if n=='Desktop': e['is_interactive']=True
            nb[n+'.dc.html']=e; x+=w+80
        mw=max(mw,x-80); y+=max(TITLES[n][2] for n in r)+140
    cur['notes']['tt_'+pid]={'x':0,'y':-300,'text':t,'kind':'title1','maxW':mw,'page':pid}
cur['notes']['huongdan']={'x':2000,'y':0,'w':420,'text':'Bấm Play để dùng thử. Bấm trái, bấm phải lên icon. Mở nút tìm, cụm Wi-Fi, chuông. Đổi giờ và theme trong Tweaks.','fill':'green','size':'m','page':'v2desk'}
cur['notes']['tongthe']={'x':4000,'y':TITLES['Desktop'][2]+140,'w':420,'text':'Hai bảng dưới mở mọi thứ cùng lúc chỉ để soát nhất quán. Khi dùng thật, mỗi lúc chỉ mở một panel, thẳng mép với taskbar.','fill':'gray','size':'m','page':'v2desk'}
cur['notes']['chot']['text']='Bản cũ, đã thay bằng hướng Bậu cửa. Giữ lại để tham khảo.'
cur['boards']={**nb,**{k:x for k,x in cur['boards'].items() if k not in nb}}; cur['boards']['Main.dc.html']['title']='Rim light'
cur['order']=list(cur['boards']); cur['launch']={'view':'canvas','page':'v2desk'}
(P/'canvas.json').write_text(json.dumps(cur,ensure_ascii=False,indent=1),encoding='utf-8')
L=list(cur['boards'].items())
for i,(f,a) in enumerate(L):
    for g,c in L[i+1:]:
        if a['page']==c['page'] and a['x']<c['x']+c['w'] and c['x']<a['x']+a['w'] and a['y']<c['y']+c['h'] and c['y']<a['y']+a['h']: print('OVERLAP',f,g)
import re
for n,(t,w,h) in TITLES.items():
    s=(P/f'{n}.dc.html').read_text(encoding='utf-8'); assert f'"width": {w}, "height": {h}' in s,n; assert f'width: {w}px; height: {h}px' in s,(n,'root')
print(len(nb),'boards ok')
