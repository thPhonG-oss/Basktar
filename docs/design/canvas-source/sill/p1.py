from core import *
def scene(w,h,inner,bg,pb=14): return f'<div style="position: relative; width: {w}px; height: {h}px; overflow: hidden; background: {bg}">{inner[0]}<div style="position: absolute; left: 0; right: 0; bottom: {pb}px; display: flex; justify-content: center">{inner[1]}</div></div>'
def direction(name,title,claim,scn,facts,theme='day',ink='#1A2320',soft='#46534D',ground='#F3F6F0',head='',body=UI,rule='rgba(26,35,32,.2)'):
    f=''.join(f'<div style="border-top: 1px solid {rule}; padding-top: 10px"><h3 style="margin: 0 0 4px; font-size: 15px; font-weight: 600">{a}</h3><p style="margin: 0; color: {soft}">{b}</p></div>' for a,b in facts)
    page(name,title,f'''<div class="{theme}" style="width: 1440px; height: 900px; box-sizing: border-box; background: {ground}; color: {ink}; font-family: {body}; font-size: 14.5px; line-height: 1.5">
{scn}
<div style="padding: 40px 64px 0"><h1 style="margin: 0 0 6px; font-size: 40px; line-height: 1.15; font-weight: 600; {head}">{title}</h1><p style="margin: 0 0 26px; max-width: 900px; text-wrap: pretty; font-size: 17px; color: {soft}">{claim}</p>
<div style="display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 26px 28px">{f}</div></div>
</div>''',1440,900)
# ---- 1 Sill
direction('Dir-Sill','Bậu cửa','Taskbar là bậu cửa sổ: nơi đặt những món đồ dùng hằng ngày và đón nắng mỗi sáng. Nắng rọi vào món nào thì đó là món đang dùng.',
 scene(1440,460,(wall('d1',w=1440,h=460,x0=900),bar(APPS,EXTRA)),'#CFDACF'),[
 ('Tính cách','Điềm tĩnh, có hơi ấm. Giống góc bàn cạnh cửa sổ, không giống bảng điều khiển.'),
 ('Tham chiếu','Khung cửa có nan chia, bậu đá, vệt nắng trên tường vôi, chữ khắc đá.'),
 ('Màu','Vôi xanh xám và đá. Chỉ một màu rực là nắng, và nắng luôn có nghĩa "đang".'),
 ('Chữ','Commissioner. Nét thường cho giao diện, nét loe cho giờ và tiêu đề.'),
 ('Vật liệu','Ba ô kính đứng trên một bậu đặc 4 px. Panel là mặt đá đặc, không blur.'),
 ('Bố cục','Ô trái: ở đâu, lúc nào. Ô giữa: ứng dụng. Ô phải: hệ thống.'),
 ('Icon','Icon app để nguyên, đứng chân trên bậu. Glyph hệ thống nét 1,5, cắt vuông.'),
 ('Chuyển động','Nắng trượt từ app này sang app kia. Panel mọc lên từ bậu.'),
 ('Điểm mạnh','Dáng riêng, nghĩa rõ. Trạng thái nằm trên bậu đặc nên đọc được trên mọi hình nền.'),
 ('Điểm yếu','Ý tưởng nắng dễ bị làm quá. Phải giữ đúng một nguồn sáng.')],head=FLARE)
# ---- 2 Typeline
ink='#1C1F2A'; hl='#C9DCF2'
def w(t,s): 
    st={'pin':'font-weight: 350; color: #6A6E7C','run':'font-weight: 500','act':'font-weight: 760; padding: 0 10px; background: '+hl,'min':'font-weight: 500; font-style: normal; text-decoration: line-through; text-decoration-thickness: 1px; color: #50545F'}[s]
    return f'<button style="border: 0; background: none; padding: 0; cursor: default; line-height: 44px; {st}">{t}</button>'
tl=f'<div style="width: 1320px; height: 44px; display: flex; align-items: center; gap: 26px; box-sizing: border-box; padding: 0 20px; background: #FAFAF7; border-top: 2px solid {ink}; color: {ink}; font-family: {UI}; font-size: 16px; white-space: nowrap">{w("File Explorer","run")}{w("Firefox<sup style=%sfont-size: 10px; line-height: 0%s> 2</sup>"%(chr(34),chr(34)),"run")}{w("Visual Studio Code","act")}{w("Terminal","run")}{w("Notepad","pin")}{w("SumatraPDF","min")}<span style="flex: 1"></span><span style="font-size: 14px">Wi-Fi tốt, pin 64%</span><span style="font-weight: 760; font-size: 20px; font-feature-settings: \'tnum\'">09:41</span></div>'
lines=''.join(f'<path d="M0 {y}H1440"></path>' for y in range(38,460,38))
direction('Dir-Typeline','Dòng chữ','Không icon, không hộp. Taskbar là một dòng chữ được sắp cẩn thận: chữ đậm là app đang dùng, chữ nhạt là app chưa mở.',
 scene(1440,460,(f'<svg aria-hidden="true" width="1440" height="460" style="position: absolute; left: 0; top: 0"><g stroke="#C4CEDB" stroke-width="1">{lines}</g></svg><div style="position: absolute; left: 60px; top: 60px; font-family: {UI}; font-size: 168px; line-height: 1; font-weight: 760; letter-spacing: -.04em; color: #B9C6D6">thứ Ba</div>',tl),'#D7DFE8',28),[
 ('Tính cách','Trí thức, thẳng thắn, hơi lạnh. Giống trang báo hoặc vở ghi chép.'),
 ('Tham chiếu','Mục lục sách, bảng giờ tàu, thanh trạng thái dạng chữ của cộng đồng Linux.'),
 ('Màu','Giấy, mực, và một màu bút nhớ xanh nhạt cho mục đang dùng.'),
 ('Chữ','Chữ là toàn bộ giao diện. Trạng thái thể hiện bằng độ đậm.'),
 ('Vật liệu','Giấy đục, một đường kẻ 2 px. Không kính, không bóng.'),
 ('Bố cục','Một dòng chạy ngang. Trái là app, phải là tình trạng máy viết thành câu.'),
 ('Icon','Gần như không có.'),
 ('Chuyển động','Độ đậm chuyển trong 120 ms. Không gì di chuyển.'),
 ('Điểm mạnh','Khác biệt nhất, nhẹ nhất, chữ rất đẹp.'),
 ('Điểm yếu','Hết chỗ sau 7 đến 8 app. Đọc tên chậm hơn nhận icon. Trái yêu cầu bề mặt gợi kính.')],ink=ink,soft='#4B4F5C',ground='#FAFAF7',head='letter-spacing: -.03em; font-weight: 760',rule='rgba(28,31,42,.25)')
# ---- 3 Keybed
def key(inner,wd=52,on=False,lamp=False,face='#ECE9E1'):
    sh='inset 0 2px 3px rgba(40,34,28,.35), inset 0 0 0 1px rgba(40,34,28,.25)' if on else '0 3px 0 #A8A396, 0 4px 5px rgba(40,34,28,.35), inset 0 1px 0 #FFFFFF'
    lm=f'<span style="position: absolute; left: 50%; top: 5px; width: 8px; height: 3px; margin-left: -4px; background: {"#D4502E" if lamp else "#C6C1B4"}"></span>'
    return f'<button style="position: relative; width: {wd}px; height: 48px; padding: 6px 0 0; border: 0; border-radius: 5px; display: flex; align-items: center; justify-content: center; gap: 8px; background: {"#D8D4C8" if on else face}; box-shadow: {sh}; transform: translateY({3 if on else 0}px); cursor: default; font-weight: 600">{lm}{inner}</button>'
knob='<span style="position: relative; width: 44px; height: 44px; border-radius: 50%; background: #3A3E40; box-shadow: 0 3px 5px rgba(40,34,28,.45), inset 0 1px 0 #6B7072"><span style="position: absolute; left: 21px; top: 4px; width: 3px; height: 13px; background: #ECE9E1; transform-origin: 1.5px 18px; transform: rotate(42deg)"></span></span>'
kb=f'<div style="display: flex; align-items: center; gap: 7px; padding: 9px 12px 13px; border-radius: 8px; background: #CFCABD; box-shadow: 0 16px 34px rgba(20,24,22,.45), inset 0 1px 0 #E9E5DA, inset 0 -3px 0 #ADA798; color: #2B2D2E; font-family: {UI}; font-size: 13px">'+''.join(key(icon(k,26),on=o,lamp=l) for k,o,l in [('files',0,1),('firefox',0,1),('code',1,1),('terminal',0,1),('notepad',0,0),('pdf',0,1)])+f'<span style="width: 10px"></span>{knob}<span style="width: 6px"></span>{key(g("wifi",18),44,lamp=1)}{key(g("moon",18),44)}<span style="width: 6px"></span><span style="height: 44px; display: flex; align-items: center; padding: 0 12px; border-radius: 4px; background: #2E3A33; color: #CFE3C4; font-size: 21px; font-weight: 500; letter-spacing: .04em; font-feature-settings: \'tnum\'; box-shadow: inset 0 2px 4px rgba(0,0,0,.5)">09:41</span></div>'
direction('Dir-Keybed','Bàn phím đàn','Taskbar là một khí cụ thật: phím bấm lún xuống, đèn báo nhỏ, núm vặn âm lượng. Mọi thao tác đều có cảm giác tay.',
 scene(1440,460,('<svg aria-hidden="true" width="1440" height="460" style="position: absolute; left: 0; top: 0"><rect width="1440" height="460" fill="#51655A"></rect><rect y="330" width="1440" height="130" fill="#43554B"></rect><circle cx="1090" cy="190" r="118" fill="#5E7467"></circle><circle cx="1090" cy="190" r="66" fill="#51655A"></circle><rect x="180" y="96" width="420" height="188" fill="#5E7467"></rect><path d="M200 116H580M200 136H580M200 156H580M200 176H580M200 196H580M200 216H580M200 236H580M200 256H580" stroke="#51655A" stroke-width="6"></path></svg>',kb),'#51655A',26),[
 ('Tính cách','Khéo tay, vui, chắc chắn. Giống máy nghe nhạc để bàn.'),
 ('Tham chiếu','Ampli, bàn trộn âm, phím đàn điện, thiết bị gia dụng thập niên 70.'),
 ('Màu','Men ngà, than chì, và đèn báo đỏ cam.'),
 ('Chữ','Nhãn ngắn trên phím. Giờ nằm trong một ô hiển thị riêng.'),
 ('Vật liệu','Men đục, cạnh vát, bóng cứng. Không trong suốt.'),
 ('Bố cục','Dãy phím app, núm vặn, phím hệ thống, đồng hồ.'),
 ('Icon','Icon in trên mặt phím, đèn báo ở mép trên.'),
 ('Chuyển động','Phím lún 3 px trong 60 ms, nhả ra 120 ms.'),
 ('Điểm mạnh','Phản hồi rõ nhất, dễ nhớ.'),
 ('Điểm yếu','Gần với giả vật liệu, dễ lỗi thời. Nặng mắt khi nhìn cả ngày. Khó mở rộng sang launcher.')],ink='#2B2D2E',soft='#55534C',ground='#ECE9E1',head='font-weight: 700; letter-spacing: -.02em',rule='rgba(43,45,46,.25)')
# ---- compare
page('Dir-Compare','So sánh và lựa chọn',board(1440,640,'Chọn Bậu cửa','Đây là hướng duy nhất vừa gợi kính, vừa có dáng riêng, vừa mở rộng được ra mọi bề mặt mà không đổi tính cách.',
 table([('Tiêu chí từ brief',30,'left'),('Bậu cửa',26,'left'),('Dòng chữ',22,'left'),('Bàn phím đàn',22,'left')],[
 ('Khiến người ta muốn mở máy mỗi sáng','Mạnh: ánh sáng đổi theo giờ','Vừa','Vừa'),
 ('Không giống Dock, không giống taskbar Windows','Đạt: khung cửa, bậu đặc, góc không đều','Đạt','Đạt'),
 ('Bề mặt gợi kính','Đạt, chỉ ở taskbar','Không','Không'),
 ('Dùng nhiều năm không chán','Đạt: tĩnh, một màu nhấn','Đạt','Rủi ro'),
 ('Mở rộng sang launcher, panel, cài đặt','Dễ: mọi thứ đứng trên một bậu','Khó khi thiếu icon','Khó, nặng'),
 ('Chi phí khi chạy nền','Thấp: ba ô kính nhỏ, không animation liên tục','Thấp nhất','Thấp')])
 +f'<p style="margin: 0; max-width: 980px">Bậu cửa mượn hai điều từ hai hướng còn lại. Từ Dòng chữ: giờ được sắp như một tiêu đề, và tên app luôn viết đầy đủ. Từ Bàn phím đàn: khi nhấn, icon lún xuống đúng 1 px.</p>'),1440,640)
if __name__=='__main__': preview(['Dir-Sill','Dir-Typeline','Dir-Keybed','Dir-Compare'],'v2a')
