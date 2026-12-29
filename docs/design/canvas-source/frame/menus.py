"""Tooltip, app menu and window list: what rises above one key."""
from final import *
KX=lambda i:240+54*i                     # centre of key i inside the bar: 0 search, 1 files, 2 firefox, 3 code, 4 terminal
ON_BAR=lambda i:960-BW//2+KX(i)          # the same on the desktop
SHUT=bump(78,176,0,0,TRAY)
def over(sc,i,w,height,body,on):
    d=desk(sc,windows=False,on=on); assert d.count(SHUT)==1
    return d.replace(SHUT,bump(BW-KX(i)-w//2,w,height,1,body)+SHUT)
def item(gl,t,hot=False,c='#FFF',act=''): return f'<div role="menuitem" style="display: flex; align-items: center; gap: 12px; height: 38px; padding: 0 12px; border-radius: 12px; {SQ}background: {"#1E1F22" if hot else "transparent"}; color: {c}; font-size: 14px; font-weight: 550; white-space: nowrap"><span style="color: {DIM if c=="#FFF" else c}; display: flex">{g(gl,18)}</span><span style="flex: 1">{t}</span>{act}</div>'
LINE=f'<div style="height: 1px; margin: 6px 12px; background: #303137"></div>'
def menu(rows): return f'<div role="menu" style="padding: 12px 12px 10px">{"".join(rows)}</div>'
def wrow(t,state='',hot=False):
    dot=f'<span style="width: 7px; height: 7px; border-radius: 50%; flex: none; background: {"var(--glow)" if state=="front" else "transparent"}"></span>'
    end=f'<span style="color: {DIM}; display: flex">{g("close",16)}</span>' if hot else f'<span style="font-size: 12px; font-weight: 500; color: {FNT}">Minimized</span>' if state=='min' else ''
    return f'<div role="menuitem" style="display: flex; align-items: center; gap: 10px; height: 38px; padding: 0 12px; border-radius: 12px; {SQ}background: {"#1E1F22" if hot else "transparent"}; color: {DIM if state=="min" else "#FFF"}; font-size: 14px; font-weight: 550">{dot}<span style="flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{t}</span>{end}</div>'
def tip(sc,i,t,on):
    d=desk(sc,windows=False,on=on); assert d.count(SHUT)==1
    return d.replace(SHUT,f'<div style="position: absolute; left: {KX(i)}px; bottom: 64px; transform: translateX(-50%); padding: 5px 11px 6px; border-radius: 9px; {SQ}background: #000; color: #FFF; font-size: 13px; line-height: 18px; font-weight: 500; white-space: nowrap">{t}</div>'+SHUT)
app=menu([item('plus','New window'),item('pin','Unpin from the bar',hot=True),LINE,item('close','Close all 3 windows')])
hang=menu([f'<div style="padding: 4px 12px 8px; font-size: 13px; line-height: 18px; font-weight: 500; color: {DIM}">Not responding</div>',item('pin','Unpin from the bar'),LINE,item('close','Force close',c=WARN)])
wins=menu([wrow('Release notes','front'),wrow('Hyprland wiki, tiling and gaps',hot=True),wrow('Inbox','min')])
A=lambda x,i,z=1.25:crs(x,ON_BAR(i),1080,864,400,z)
sheet('Fr-Menus','Above a key','A name, a menu, a list of windows. The last two rise out of the bar right where the key is, and only one is open at a time.','<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 40px 32px">'
 +cell(A(tip('ember',2,'Firefox','code'),2),'Name','After the mouse rests on a key for 400 ms. Moving to the next key shows its name at once.')
 +cell(A(over('sky',2,248,155,app,'code'),2),'App menu','Right click. The same few commands for every app, in the same order.')
 +cell(A(over('tide',2,320,136,wins,'firefox'),2),'Windows','A click on an app with several windows. The light marks the one in front. Pointing at a row offers to close it.')
 +cell(A(over('dune',2,248,143,hang,'code'),2),'When an app hangs','The menu says so and offers the one thing that helps.')+'</div>',1290)
snap('Fr-Menus')
if __name__=='__main__': preview(['Fr-Menus'],'v3menus')
