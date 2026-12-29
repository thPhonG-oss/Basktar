from core import *
sub=v('text-secondary')
ST=['','hover','pressed','focus','disabled']
def matrix(theme):
    rows=[('Nút chính',[btn('Áp dụng','primary',s) for s in ST]+['']),('Nút phụ',[btn('Huỷ','secondary',s) for s in ST]+['']),('Nút lặng',[btn('Xem thêm','quiet',s) for s in ST]+['']),('Nút icon',[ibtn('sliders','Cài đặt',s) for s in ST]+[ibtn('sliders','Cài đặt',on=True)]),
    ('Công tắc',[toggle(False,s) for s in ST]+[toggle(True)]),('Công tắc đang bật',[toggle(True,s) for s in ST]+['']),('Ô đánh dấu',[check(False),f'<span style="border-radius: 3px; background: {v("hover")}; display: inline-flex">{check(False)}</span>',f'<span style="border-radius: 3px; background: {v("pressed")}; display: inline-flex">{check(False)}</span>',f'<span style="display: inline-flex; border-radius: 3px; outline: 2px solid {v("focus")}; outline-offset: 2px">{check(False)}</span>',f'<span style="opacity: .5; display: inline-flex">{check(False)}</span>',check(True)]),
    ('Thanh trượt',[slider(60,s,w='130px') for s in ST]+['']),('Ô nhập',[field(t,s,ph=p,x='width: 150px') for t,s,p in (('Tên máy','',True),('Tên máy','hover',True),('','',False),('Máy ở nhà','focus',False),('Tên máy','disabled',True))]+['']),('Ô tìm',[field('Tìm ứng dụng',s,ph=True,gl='search',x='width: 150px') for s in ('','hover','','focus','disabled')]+['']),
    ('Dropdown',[dropdown('Cân bằng',s) for s in ST]+['']),('Đoạn chọn',[seg(['Nhỏ','Vừa'],0,s) for s in ST]+['']),('Mục menu',[f'<div style="width: 150px">{mi("Ghim","pin",st=s)}</div>' for s in ST]+[''])]
    rows=[(a,b) for a,b in rows]
    fix={'Ô nhập':2,'Ô tìm':2}
    H=''.join(f'<div style="font-size: 13px; font-weight: 600; color: {sub}">{t}</div>' for t in ('','Mặc định','Rê chuột','Nhấn','Focus','Tắt','Đang chọn'))
    B=''.join(f'<div style="font-weight: 600">{a}</div>'+''.join(f'<div>{"<span style=%scolor: var(--text-muted)%s>như focus</span>"%(chr(34),chr(34)) if fix.get(a)==i else c}</div>' for i,c in enumerate(b)) for a,b in rows)
    return f'<div style="display: grid; grid-template-columns: 1.15fr repeat(6, minmax(0, 1fr)); gap: 20px 14px; align-items: center">{H}{B}</div>'
page('Cp-Controls','Điều khiển, theme Ngày',board(1440,1100,'Điều khiển','Trạng thái luôn theo cùng một luật: rê chuột phủ 7%, nhấn phủ 13% và lún 1 px, focus là vòng 2 px, đang chọn là nắng.',matrix('day')),1440,1100)
page('Cp-Controls-Dusk','Điều khiển, theme Nhá nhem',board(1440,1100,'Điều khiển lúc nhá nhem','Cùng hình dáng, cùng luật. Chỉ giá trị token đổi.',matrix('dusk'),theme='dusk'),1440,1100)
def surfaces():
    m=menu([mi('Firefox',ic='firefox',st='hover'),mi('Cửa sổ mới','plus'),hr(),mi('Bỏ ghim','pin',st='focus'),mi('Đóng 2 cửa sổ','close',danger=True)],228)
    dd=f'<div style="display: flex; flex-direction: column; gap: 4px; align-items: flex-start">{dropdown("Cân bằng","pressed","width: 190px")}{menu([mi("Tiết kiệm pin"),mi("Cân bằng","check",st="hover"),mi("Hiệu năng cao",st="disabled")],190)}</div>'
    po=slab(f'<div style="padding: 14px 16px 12px"><div style="font-weight: 600; margin-bottom: 2px">Pin 64%</div><div style="color: {sub}; margin-bottom: 12px">Còn khoảng 3 giờ 10 phút</div>{btn("Mở cài đặt pin","secondary")}</div>',228,shadow='raised')
    no=slab(f'<div style="padding: 12px">{note("firefox","Firefox","vừa xong","Đã tải xong","bao-cao-quy-4.pdf, 2,4 MB",btn("Mở","secondary")+btn("Mở thư mục","quiet"))}</div>',340)
    pn=slab(f'<div style="padding: 12px 14px 14px">{sec("Hôm nay",link("Xoá hết"))}<div style="padding: 8px 0 10px">Nội dung panel, lề 12 đến 14.</div>{hr("margin: 0 0 8px")}{sec("Hôm qua")}<div style="padding-top: 8px">Đường chia nằm trong lề, không chạm mép.</div></div>',300,shadow='raised')
    stt=''.join(f'<span style="display: inline-flex; align-items: center; gap: 7px">{dot(k)}{t}</span>' for k,t in (('on','Đang bật'),('off','Đang tắt'),('ok','Đã kết nối'),('warn','Pin yếu'),('err','Mất kết nối')))
    L=lambda t,c:f'<div><div style="margin-bottom: 10px; font-size: 13px; font-weight: 600; color: {sub}">{t}</div>{c}</div>'
    return f'''<div style="display: flex; flex-direction: column; gap: 28px"><div style="display: flex; gap: 40px; align-items: flex-start">{L("Tooltip",tip("Firefox","2 cửa sổ")+"<br><br>"+tip("Terminal"))}{L("Status",f"<div style=%sdisplay: flex; flex-direction: column; gap: 6px; font-size: 13.5px%s>{stt}</div>"%(chr(34),chr(34)))}{L("Popover",po)}</div><div style="display: flex; gap: 32px; align-items: flex-start">{L("Context menu",m)}{L("Dropdown đang mở",dd)}</div><div>{L("Thông báo",no)}</div><div>{L("Panel, tiêu đề nhóm, đường chia",pn)}</div></div>'''
page('Cp-Surfaces','Bề mặt nổi',f'''<div style="width: 1440px; height: 1160px; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); font-family: {UI}; font-size: 15px; line-height: 1.55"><div class="day" style="padding: 64px 56px 64px 72px; background: {v("bg")}; color: {v("text")}"><h1 style="margin: 0 0 8px; font-size: 38px; line-height: 1.15; font-weight: 600; {FLARE}">Bề mặt nổi</h1><p style="margin: 0 0 30px; color: {sub}">Mọi thứ mở ra đều là một phiến đá đứng trên bậu.</p>{surfaces()}</div><div class="dusk" style="padding: 64px 72px 64px 56px; background: {v("bg")}; color: {v("text")}"><h2 style="margin: 0 0 8px; font-size: 38px; line-height: 1.15; font-weight: 600; {FLARE}">Nhá nhem</h2><p style="margin: 0 0 30px; color: {sub}">Tooltip giữ nguyên màu ở cả hai theme.</p>{surfaces()}</div></div>''',1440,1160)
SPEC=[('TaskbarContainer','cao 56 (kính 52, bậu 4)','14 14 3 3','glass','Một thanh cho mỗi màn hình. Rộng theo nội dung, không kéo hết màn hình.'),
('TaskbarModule','cao 52, cách nhau 3','ngoài 14, trong 3','glass','Tối đa bốn ô: ngữ cảnh, ứng dụng, hệ thống, theo dõi.'),
('AppIcon','ô 44 × 52, icon 28','lớp phủ 6','trong suốt','Lớp phủ rê chuột thụt vào 2 ngang, 4 dọc.'),
('RunningIndicator','10 × 4, trên bậu','0','sun','Hai cửa sổ trở lên: hai đoạn 7, cách 4. Thu nhỏ: 10 × 2, 75%.'),
('ActiveIndicator','28 × 4, trên bậu','0','sun và sun-wash','Kèm mảng nắng xiên phủ hết ô.'),
('Tooltip','lề 5 10 6','3','sill','Hiện sau 400 ms, cách taskbar 8. Ô kế bên hiện ngay.'),
('ContextMenu','rộng 200 đến 320, mục cao 32','14 14 3 3','surface','Lề 6. Tối đa 8 mục. Hành động xoá nằm cuối.'),
('Popover','rộng 200 đến 320','14 14 3 3','surface','Một chủ đề, nhiều nhất một nút.'),
('Dropdown','cao 32, lề 12 và 8','6','surface-raised','Danh sách mở ra rộng bằng nút.'),
('Toggle','40 × 22, chốt 15','6 và 3','sill và sun khi bật','Có tác dụng ngay. Không dùng khi cần bấm Áp dụng.'),
('Slider','rãnh 6, chốt 10 × 20','3','accent','Vùng bấm cao 22. Rê chuột thì chốt rộng 12.'),
('SearchField, InputField','cao 36, lề 12','6','surface-raised','Glyph 18 ở trái. Lỗi: viền error 2 px và một dòng giải thích.'),
('IconButton','32 × 32, glyph 18','6','trong suốt','Luôn có tooltip.'),
('Button','cao 32, lề 14','6','accent hoặc surface-raised','Mỗi bề mặt nhiều nhất một nút chính.'),
('Notification','rộng 340, lề 12','14 14 3 3','surface','Icon 24, tiêu đề 1 dòng, nội dung 2 dòng.'),
('StatusIndicator','9 × 9 vuông','0','sun, success, warning, error','Luôn đi kèm chữ.'),
('SectionHeader','cao 20, chữ 13/600','','text-secondary','Hành động ở bên phải, dạng liên kết.'),
('Divider','1 px, thụt 10','','separator','Dùng khi khoảng trống không đủ tách nhóm.'),
('PanelContainer','rộng 340 đến 640, lề 12','14 14 3 3','surface','Cách taskbar 8, thẳng mép với ô đã mở nó.')]
page('Cp-Specs','Quy cách component',board(1440,1160,'Quy cách component','Đơn vị là pixel ở 96 DPI. Bo góc ghi theo thứ tự trên trái, trên phải, dưới phải, dưới trái.',table([('Component',19,'left'),('Kích thước',21,'left'),('Bo góc',13,'left'),('Nền',16,'left'),('Cách dùng',31,'left')],SPEC,13.5,'8px 14px 8px 0')),1440,1160)
# ============================ taskbar
W6='<span style="width: 6px"></span>'
def crop(inner,cap,txt,h=150,theme='day',uid='x',hour='morning'): return f'<div><div class="{theme}" style="position: relative; height: {h}px; border-radius: 14px 14px 3px 3px; overflow: hidden">{wall(uid,theme=theme,hour=hour,w=900,h=520,x0=520)}{inner}</div><h3 style="margin: 12px 0 2px; font-size: 15px; font-weight: 600">{cap}</h3><p style="margin: 0; font-size: 14px; color: {sub}">{txt}</p></div>'
def mini(cells,over='',bottom=26): return f'<div style="position: absolute; left: 0; right: 0; bottom: {bottom}px; display: flex; justify-content: center">{barshell(pane(W6+cells+W6,l=True,r=True))}</div>{over}'
c3=lambda st,**k:cell('files','')+cell('firefox',st,**k)+cell('terminal','')
at=lambda inner,b=92,x='left: 50%; transform: translateX(-50%)':f'<div style="position: absolute; {x}; bottom: {b}px">{inner}</div>'
states=[(mini(c3('')),'Nghỉ','Đã ghim, chưa mở. Bậu trống.'),(mini(c3('',hover=True),at(tip('Firefox'),90)),'Rê chuột, tooltip','Lớp phủ 120 ms. Tooltip sau 400 ms.'),(mini(c3('',pressed=True)),'Nhấn','Icon lún 1 px, lớp phủ đậm hơn.'),(mini(c3('run')),'Đang chạy','Vạch nắng 10 px trên bậu.'),
(mini(c3('active')),'Đang dùng','Mảng nắng và vạch 28 px.'),(mini(c3('multi')),'Nhiều cửa sổ','Hai đoạn ngắn, dù có bao nhiêu cửa sổ.'),(mini(c3('multi-active')),'Đang dùng, nhiều cửa sổ','Đoạn dài là cửa sổ đang dùng.'),(mini(c3('min')),'Đã thu nhỏ','Vạch mỏng một nửa, mờ hơn.'),
(mini(c3('alert')),'Cần chú ý','Vạch cam đứng yên, không nhấp nháy.'),(mini(c3('run',focus=True),at(tip('Firefox','Đang chạy'),90)),'Focus bàn phím','Vòng 2 px, tooltip hiện ngay.'),(mini(cell('files','')+cell('firefox','',op=.4)+cell('terminal','')),'Không mở được','Icon 40%. Tooltip nói lý do.'),(mini(c3('active',hover=True)),'Rê lên app đang dùng','Lớp phủ chồng lên nắng.')]
page('Tb-States','Trạng thái của ứng dụng',board(1440,1100,'Trạng thái của ứng dụng','Vạch luôn nằm trên bậu đặc, nên không phụ thuộc hình nền. Mỗi trạng thái khác nhau ở độ dài hoặc bề dày, không chỉ ở màu.',grid(4,[crop(a,b,c,uid=f's{i}') for i,(a,b,c) in enumerate(states)],'28px 28px')),1440,1100)
# context menu, group popover, drag, dusk
grp=slab(f'<div style="padding: 6px">{mi("Hộp thư đến, 3 thư mới",ic="firefox",st="hover")}{mi("Tài liệu Commissioner",ic="firefox")}</div>',280,shadow='raised')
cm=menu([mi('Firefox',ic='firefox'),mi('Cửa sổ mới','plus',st='hover'),hr(),mi('Bỏ ghim khỏi taskbar','pin'),mi('Đóng 2 cửa sổ','close',danger=True)],248)
drag=mini(cell('files','run')+cell('terminal','')+f'<span style="position: relative; width: 44px; height: 52px"><span style="position: absolute; left: 21px; top: 8px; bottom: 8px; width: 2px; background: {v("text")}"></span></span>'+cell('pdf','run'),at(icon('firefox',28,'opacity: .9'),70,'left: 53%'),bottom=26)
page('Tb-Menus','Menu, nhóm cửa sổ, kéo thả',board(1440,760,'Khi taskbar mở ra','Thứ mở ra đứng ngay trên taskbar, cách 8 px, canh giữa theo icon đã mở nó và không tràn khỏi màn hình.',grid(3,[crop(mini(c3('multi-active',pressed=False,hover=True),at(cm,90)),'Menu chuột phải','Mở ngay khi nhả chuột. Phím Menu hoặc Shift+F10 cũng mở.',330,uid='k1'),crop(mini(c3('multi',hover=True),at(grp,90)),'Chọn cửa sổ','Bấm vào app có nhiều cửa sổ. Danh sách chữ, không ảnh xem trước.',330,uid='k2'),crop(drag,'Kéo để sắp xếp','Icon theo con trỏ, vạch 2 px chỉ chỗ thả. Các icon khác đứng yên cho tới khi thả.',330,uid='k3')],'28px')),1440,760)
# anatomy, 1.9x
s=1.9; full=bar(APPS,EXTRA); dim=v('accent')
def hd(x1,x2,y,t,below=False,w=None):
    w=w or max(x2-x1,96); cx=(x1+x2)/2
    return f'<div style="position: absolute; left: {x1}px; top: {y}px; width: {x2-x1}px; height: 9px; border: 1.5px solid {dim}; border-{"top" if below else "bottom"}: 0; box-sizing: border-box"></div><div style="position: absolute; left: {cx-w/2}px; width: {w}px; top: {y+12 if below else y-24}px; text-align: center; font-size: 13.5px; line-height: 20px; font-weight: 600">{t}</div>'
page('Tb-Anatomy','Cấu tạo taskbar',board(1440,900,'Cấu tạo taskbar','Đọc từ trái sang phải như một câu: tôi đang ở đâu, tôi đang làm gì, máy đang thế nào.',f'''<div style="position: relative; height: 280px; border-radius: 14px 14px 3px 3px; overflow: hidden">{wall("an",w=1296,h=560,x0=760)}<div data-bar="1" style="position: absolute; left: 0; right: 0; bottom: 60px; display: flex; justify-content: center"><div style="transform: scale(1.6); transform-origin: 50% 100%">{full}</div></div></div>
{grid(3,[fact("Ô ngữ cảnh","Bốn ô nhỏ là các desktop ảo, ô có nắng là desktop đang đứng. Bấm vào để xem tất cả. Giờ và ngày: bấm vào để mở lịch."),fact("Ô ứng dụng","Nút tìm mở launcher. Tiếp theo là app đã ghim, thứ tự cố định. Sau vạch chia là app đang chạy nhưng chưa ghim, cũ trước mới sau."),fact("Ô hệ thống","Khay ẩn, cụm Wi-Fi, âm lượng, pin (một nút, mở cài đặt nhanh), và chuông thông báo.")],"24px 40px")}
{table([("Phần",24,"left"),("Rộng",20,"left"),("Cao",12,"left"),("Khoảng cách",44,"left")],[("Toàn thanh","theo nội dung, tối thiểu 480","56","cách mép dưới 10, canh giữa màn hình"),("Ô ngữ cảnh","khoảng 132","52","nút desktop 44, nút giờ lề 4 và 16"),("Ô ứng dụng","12 + 44 mỗi icon","52","lề 6 hai bên, vạch chia 1 × 24, lề 6"),("Ô hệ thống","khoảng 210","52","khay 34, cụm trạng thái lề 10 và cách 10, chuông 42"),("Bậu","hết thanh","4","liền một mạch dưới cả ba ô")],14)}'''),1440,900)
# interaction table
IX=[('Bấm trái','App chưa mở: mở. Đang chạy: đưa lên trước. Đang dùng, một cửa sổ: thu nhỏ. Nhiều cửa sổ: hiện danh sách chọn.','Lệnh chạy khi nhả chuột'),
('Bấm đúp','Coi như một lần bấm. Lần thứ hai trong 400 ms bị bỏ qua, để không vừa mở vừa thu nhỏ.','Không có hiệu ứng riêng'),
('Bấm giữa, Shift + bấm trái','Mở thêm một cửa sổ mới.','Vạch đổi thành hai đoạn, 180 ms'),
('Bấm phải','Mở menu của app. Bấm phải vào chỗ trống: menu của taskbar.','Mở 220 ms, đóng 150 ms'),
('Rê chuột','Lớp phủ. Dừng 400 ms thì hiện tooltip. Đã có tooltip mở thì ô kế bên hiện ngay.','120 ms, vào và ra như nhau'),
('Lăn chuột','Trên app nhiều cửa sổ: chuyển qua từng cửa sổ. Trên cụm hệ thống: chỉnh âm lượng 2% mỗi nấc.','Không hiệu ứng, chỉ đổi số'),
('Kéo icon','Bắt đầu sau 6 px. Chỉ sắp xếp trong nhóm đã ghim. Kéo app đang chạy vào nhóm đã ghim là ghim nó.','Thả xong, các icon trượt 180 ms'),
('Kéo tệp lên icon','Giữ 500 ms thì đưa app lên trước để thả vào cửa sổ. Thả thẳng lên icon: mở tệp bằng app đó.','Lớp phủ nhấn'),
('Mở app','Vạch 10 px hiện ngay khi bấm, trước cả khi cửa sổ xuất hiện. Sau 8 giây không có cửa sổ thì vạch mất.','Mờ dần 120 ms'),
('Chuyển app','Mảng nắng trượt từ icon cũ sang icon mới. Khoảng cách xa hơn 4 icon thì mờ đi rồi hiện lại, không trượt.','180 ms, ease-move'),
('Thu nhỏ, khôi phục','Windows tự vẽ hiệu ứng cửa sổ. Taskbar chỉ đổi vạch.','180 ms')]
page('Tb-Interaction','Tương tác trên taskbar',board(1440,900,'Tương tác trên taskbar','Giữ thói quen của người dùng Windows. Chỉ thêm chỗ nào giúp nhanh hơn.',table([('Thao tác',18,'left'),('Kết quả',54,'left'),('Phản hồi',28,'left')],IX,14.5,'10px 18px 10px 0')),1440,900)
# displays
def screen(w,h,sc,cap,barw,k): 
    W=300; H=W*h/w; bw=W*barw*sc/w
    return f'<div><div style="position: relative; width: {W}px; height: {H:.0f}px; border-radius: 3px; overflow: hidden; box-shadow: 0 0 0 3px {v("sill")}">{wall("sc"+k,w=960,h=540,x0=560)}<span style="position: absolute; left: {(W-bw)/2:.1f}px; bottom: {W*10*sc/w:.1f}px; width: {bw:.1f}px; height: {W*56*sc/w:.1f}px; border-radius: 3px 3px 1px 1px; background: {v("surface")}; border-bottom: 2px solid {v("sill")}; box-sizing: border-box"></span></div><p style="margin: 12px 0 0"><b>{w} × {h}, {int(sc*100)}%</b><br><span style="color: {sub}">{cap}</span></p></div>'
EX2=[('taskmgr','run'),('charmap','run')]
over=''.join(f'<div style="display: flex; align-items: center; gap: 24px"><div style="width: 300px; flex: none"><b>{t}</b><br><span style="color: {sub}">{d}</span></div><div>{b}</div></div>' for t,d,b in [
('Đủ chỗ','Hiện tất cả',bar(APPS,EX2)),
('Bước 1','Ẩn dòng ngày',bar(APPS,EX2,date=False)),
('Bước 2','App chưa ghim gộp vào ô +2',bar(APPS,(),date=False).replace('<span style="width: 6px"></span></div><div',f'<button aria-label="2 ứng dụng khác" style="{TB}; width: 44px; justify-content: center; font-size: 13px; font-weight: 600; padding: 0">+2</button><span style="width: 6px"></span></div><div',1)),
('Bước 3','Ẩn ô ngữ cảnh, giờ dời sang ô hệ thống',bar(APPS,(),ctx=False))])
page('Tb-Displays','Màn hình và tỉ lệ',board(1440,1240,'Màn hình và tỉ lệ','Không phóng to theo độ phân giải. Kích thước tính theo chiều cao hữu dụng: pixel thật chia cho tỉ lệ hiển thị của Windows.',grid(4,[screen(1920,1080,1.25,'Laptop của bạn: hữu dụng 864. Cỡ vừa.',738,'a'),screen(1920,1080,1,'Hữu dụng 1080. Cỡ vừa.',738,'b'),screen(2560,1440,1,'Hữu dụng 1440. Cỡ lớn.',844,'c'),screen(3840,2160,1.5,'Hữu dụng 1440. Cỡ lớn.',844,'d')],'24px')
+table([('Cỡ',14,'left'),('Khi chiều cao hữu dụng',22,'left'),('Thanh',10,'left'),('Ô icon',10,'left'),('Icon',9,'left'),('Bậu',8,'left'),('Giờ',10,'left'),('Đổi theo màn hình',17,'left')],[('Gọn','dưới 800','48','40','24','4','18/20','tự động'),('Vừa','800 đến 1299','56','44','28','4','20/22','tự động, mặc định'),('Lớn','từ 1300','64','52','32','5','23/26','tự động')],14)
+f'<section>{h2("Khi hết chỗ, theo đúng thứ tự này")}<div style="display: flex; flex-direction: column; gap: 14px">{over}</div></section>'
+grid(3,[fact('Cố định','Cỡ chữ, icon, bo góc, độ dày viền, khoảng cách tới mép. Tỉ lệ Windows đã lo phần phóng to.'),fact('Co giãn','Chiều rộng thanh, số app hiện ra. Thanh không vượt quá chiều rộng màn hình trừ 48.'),fact('Nhiều màn hình','Mỗi màn hình một thanh. Ô hệ thống chỉ có ở màn hình chính. App hiện trên thanh của màn hình chứa cửa sổ đó, app đã ghim hiện ở mọi thanh.')],'24px 40px')),1440,1240)
L=['Cp-Controls','Cp-Controls-Dusk','Cp-Surfaces','Cp-Specs','Tb-Anatomy','Tb-States','Tb-Menus','Tb-Interaction','Tb-Displays']
if __name__=='__main__': preview(L,'v2c')
