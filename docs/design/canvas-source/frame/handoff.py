"""Writes docs/design/tokens.json and docs/DESIGN_SYSTEM.md from the source that draws the canvas."""
from final import *
R=pathlib.Path(__file__).resolve().parents[3]
def L(h): f=lambda x:x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4; return sum(k*f(int(h[i:i+2],16)/255) for k,i in zip((.2126,.7152,.0722),(1,3,5)))
def cr(a,b): x,y=sorted((L(a),L(b)),reverse=True); return round((x+.05)/(y+.05),1)
FIX=dict([('black',('#000000','The bar and every panel')),('tile',(TL_,'Groups and metrics inside a panel')),('control',('#1E1F22','Search field, switches that are off, slider tracks')),('track',('#303137','Thin level tracks')),('off',('#3A3C42','Focus switch when off')),('pill',('#5B5D63','Other workspaces')),('text',('#FFFFFF','Primary text and glyphs')),('text-secondary',(DIM,'Second lines, group names')),('text-muted',(FNT,'Times, placeholders')),('on-light',('#0A0B0C','Glyphs on a lit surface')),('warning',(WARN,'A level that stayed high, an app that needs attention'))])
ROLE=dict(glow='Light: active key, lit switches, slider fill, workspace pill',edge='1 px edge of the active window',win='Window ground',bar='Window title bar and sidebar',ink='Window text',dim='Window second text',acc='Accent in windows and Terminal',str='Second accent in Terminal')
TY=[('caption',12,16,500,0,'Times, switch labels'),('small',13,18,500,0,'Second lines, tooltips, app names in the launcher'),('body',14,20,550,-.006,'Titles in notifications and settings, the clock (600)'),('field',17,22,400,-.01,'Search field'),('empty',22,28,600,-.02,'Empty states'),('title',26,31,600,-.027,'Dates, metrics, settings titles')]
SZ=dict(compact=dict(h='below 800',bar=48,key=(42,38),icon=26),regular=dict(h='800 to 1299',bar=56,key=(48,44),icon=30),large=dict(h='1300 and above',bar=64,key=(56,52),icon=36))
nk=len(SET)+2; keysw=nk*48+(nk-1)*6; side=(BW-keysw)//2; assert BW==keysw+2*side
PN=dict(launcher=dict(width='same as the bar, at least 640',height=364,grows='up, out of the whole bar',radius=24),quickSettings=dict(width=360,height=QH,grows='out of the bottom right corner',radius=28),notifications=dict(width=400,height=f'content, {EH} when empty',grows='out of the bottom left corner',radius=28),tray=dict(width=176,height=TH,grows='up, above the arrow',radius=24),monitor=dict(width=356,height=MH,grows='up, above its key',radius=24),toast=dict(width=380,height=80,grows='down, from the middle of the top edge',radius=26))
MO=[('light',180,'The light moves to another key; a switch changes'),('grow',340,'A panel grows or settles back'),('rise',300,'Tray and monitor'),('bar',240,'The bar gets longer or shorter'),('fade',160,'Contents of a panel'),('hover',120,'Key and row highlight, tooltip'),('window',360,'Windows being arranged'),('workspace',420,'Moving to another workspace'),('scene',500,'Everything when the scene changes')]
J_=dict(name='Frame',version='1.0.0',units='px at 96 DPI; multiply by the monitor scale',color={k:v[0] for k,v in FIX.items()},
 key=dict(gradient=[['#2A2C30',0],['#1D1F22',.6],['#18191C',1]],hover=[['#34363B',0],['#26282C',1]],topLine='rgba(255,255,255,.20)'),
 scene={k:dict(name=s['n'],mode='light' if k in('sky','dune') else 'dark',wallpaper=f'wallpapers/{k}.jpg',halo=s['g2'],separator=s['line'],**{r:s[r] for r in ROLE}) for k,s in SC.items()},
 type=dict(family='Inter',axes=['opsz','wght'],fallback=['Segoe UI Variable Text','Segoe UI'],tabularFigures=True,styles={n:dict(size=s,line=l,weight=w,trackingEm=t) for n,s,l,w,t,_ in TY}),
 bar=dict(sizes={k:dict(effectiveHeight=v['h'],height=v['bar'],key=list(v['key']),icon=v['icon']) for k,v in SZ.items()},keyRadius=11,keyGap=6,sideGroup=194,sideGroupMvp=72,sideInner=9,sidePadding=13,radius=24,joint=22,growPerKey=54,minSideWidth=side),
 light=dict(ringWidth=1.25,haloBlur=13,haloSpread=1.5,running=dict(width=28,height=1.2,falloff=3,offset=1)),hairline=dict(width=.8,color='rgba(255,255,255,.34)'),
 panel={k:{a:b for a,b in v.items() if a!='grows'} for k,v in PN.items()},cornerShape=dict(kind='superellipse',css=1.35,exponent=round(2**1.35,2)),panelJoint=22,radius=dict(tile=16,group=18,field=16,slider=16,switchTile=15,row=12,tooltip=9,window=18),
 window=dict(gap=14,edge=1),motion=dict(easing=[.22,1,.36,1],duration={n:d for n,d,_ in MO}),timing=dict(tooltipDelay=400,toast=6000,monitorSample=2000,doubleClickGuard=400,launchTimeout=8000,busyAfter=120000,busyAbove=85),
 taskbarGuard=dict(height=2))
(R/'design/tokens.json').write_text(json.dumps(J_,ensure_ascii=False,indent=2)+'\n',encoding='utf-8',newline='\n')
tb=lambda hd_,rows:'| '+' | '.join(hd_)+' |\n|'+' --- |'*len(hd_)+'\n'+'\n'.join('| '+' | '.join(str(c) for c in r)+' |' for r in rows)
bad=[(k,a,b,cr(SC[k][a],SC[k][b])) for k in SC for a,b,m in(('ink','win',4.5),('dim','win',4.5),('dim','bar',4.5),('acc','win',4.5),('str','win',4.5),('edge','win',3)) if cr(SC[k][a],SC[k][b])<m]; assert not bad,bad
MD=f'''# Design system: Frame

Status: approved direction, 2026-12-29. This is the implementation spec for the product called Frame. A working prototype and every screen are on the [design canvas](https://claude.ai/artifact/CspiFWAbm3z9jURbToQwRd) (private), page "Frame". Machine-readable values are in [design/tokens.json](design/tokens.json). Both files are written by `design/canvas-source/frame/handoff.py` from the source that draws the canvas. Change values there, not here.

![Frame drawn natively on Windows](design/frame-native.png)

## Idea

A black bar of backlit keys that sits on the bottom edge of the screen, so it reads as part of the machine. Panels do not pop up. The black grows where you clicked and settles back.

1. **Light means "now".** Light marks the app in front, what is switched on and where you are. Nothing else glows.
2. **One black shape.** The bar and its panels are pure black, joined to the screen edge by curved corners.
3. **Even keys.** Every app sits on the same key. Icons keep their own colours and shapes.
4. **One scene.** Wallpaper, light, active window edge and Terminal colours change together.
5. **Screen space is not decoration.** Nothing takes room unless it does a job.
6. **Quiet at rest.** No looping animation. No repainting until something changes.

## Units

Pixels at 96 DPI, multiplied by the monitor's scale. Round positions and sizes to whole physical pixels, except font sizes and the {J_['light']['ringWidth']} px ring.

## Colour

### Fixed

The same in every scene.

{tb(['Token','Value','Use'],[(f'`{k}`',f'`{a}`',b) for k,(a,b) in FIX.items()])}

Contrast: secondary text is {cr(DIM,'#000000')}:1 on black and {cr(DIM,'#1E1F22')}:1 on `control`. Muted text is {cr(FNT,'#000000')}:1 and {cr(FNT,'#1E1F22')}:1. `warning` is {cr(WARN,TL_)}:1 on `tile`.

A key is a vertical gradient: `#2A2C30`, `#1D1F22` at 60%, `#18191C`, with a 0.5 px top line of white at 20%. Hover: `#34363B` to `#26282C`.

### Scenes

{tb(['Token']+[s['n'] for s in SC.values()]+['Use'],[['Mode']+['light' if k in('sky','dune') else 'dark' for k in SC]+[''],*[[f'`{r}`']+[f'`{s[r]}`' for s in SC.values()]+[u] for r,u in ROLE.items()],['`halo`']+[f'`{s["g2"]}`' for s in SC.values()]+['Soft light around the active key'],['`separator`']+[f'`{s["line"]}`' for s in SC.values()]+['Lines and quiet fills in windows']])}

Wallpapers: `design/wallpapers/sky.jpg`, `dune.jpg`, `tide.jpg`, `ember.jpg`, 2560 × 1440.

Contrast on the window ground:

{tb(['Pair']+[s['n'] for s in SC.values()],[[n]+[f"{cr(s[a],s[b_])}:1" for s in SC.values()] for n,a,b_ in(('Text','ink','win'),('Second text','dim','win'),('Accent','acc','win'),('Second accent','str','win'),('Active edge','edge','win'))])}

The first scene is Ember when Windows is dark and Sky when it is light. After that the user's choice stays, unless "Follow Windows light and dark" is on.

A scene change sets the wallpaper, the light, the edge of the active window and, if the user allows it, a Windows Terminal colour scheme. Other apps are never restyled.

## Type

Inter, one variable font file, bundled (OFL). Use the `opsz` axis, and tabular figures for every number that changes. Fall back to Segoe UI Variable Text, then Segoe UI, at the same sizes.

{tb(['Style','Size / line','Weight','Tracking','Use'],[(f'`{n}`',f'{s} / {l}',w,f'{t} em' if t else '0',u) for n,s,l,w,t,u in TY])}

Six sizes only. Weights are 400, 500, 550 and 600.

## The bar

Left to right:

1. **Left group,** 194 wide: clock, a dot when something is new, workspace pills.
2. **Keys:** search, pinned apps in fixed order, running apps that are not pinned, oldest first, then the system monitor key if it is on.
3. **Right group,** 194 wide: tray arrow, then one button for Wi-Fi, volume and battery.

The two side groups are the same width, so the keys are always centred. Until pills, tray and status button exist, both are 72 wide (clock, battery) and the bar is 188 wide plus its keys. The bar is {2*side} wide plus its keys: {nk} keys make {BW}, and each further key adds 54.

{tb(['Size','Effective screen height','Bar','Key','Icon'],[(k.capitalize(),v['h'],v['bar'],f"{v['key'][0]} × {v['key'][1]}",v['icon']) for k,v in SZ.items()])}

Effective height is physical height divided by Windows scale. The size is chosen for each monitor unless the user fixes it. Only Regular is drawn; Compact and Large are proposals to check in Phase 1.

- Bar corners: top 24, bottom none. Curved joints of 22 where it meets the screen edge.
- Keys: radius 11, gap 6, centred in the bar's height.
- Corners are slightly squarer than a circle: a superellipse with |x|^n + |y|^n = 1 and n = 2^1.35, about 2.55, inside the corner radius (CSS `superellipse(1.35)`). This applies to every rounded surface that uses the radius tokens, but not to the joints, which are plain quarter circles.
- A hairline of {J_['hairline']['width']} px, white at 34%, follows the outline of every black shape. It keeps panels visible over dark windows.
- The bar reserves its own height at the bottom of the screen, so maximized windows stop at it. It reserves nothing on the other sides.

### Light

{tb(['State','What it looks like'],[('Pinned, closed','A plain key'),('Running','A strip of `glow` just under the key, 28 × 1.2, fading over 3 px'),('Active','A 1.25 px ring of `glow` around the key, with a `halo` of blur 13 and spread 1.5'),('Hover','The lighter key gradient; a tooltip after 400 ms'),('Pressed','The key moves down 1'),('Keyboard focus','A 2 px white outline, 3 px outside the key'),('Several windows *','Two short strips, 10 wide, 4 apart'),('Minimized *','The running strip at 45%'),('Needs attention *','The running strip in `warning`. It never blinks.'),('Cannot open *','Icon at 40%; the tooltip says why')])}

States marked * are rules, not yet drawn.

There is one ring for the whole bar. It slides from key to key; keys never move. If it has to travel more than four keys, fade it instead.

### Icons

Ask the shell for the icon at the size needed and centre it on the key. Never recolour, mask or enlarge it. An app without an icon shows the first letter of its name, 14 / 600.

### Workspace pills

8 high, 4 radius, 6 apart. The current one is 28 wide in `glow`, the others 8 wide in `pill`. Up to four pills; with more, show the number instead.

### When space runs out

The bar may use the width of the screen minus 48. Then, in this order: fold unpinned apps into a `+n` key; replace the pills with a number; hide the battery percentage. Keys and type never shrink.

## Panels

{tb(['Panel','Opened by','Grows','Width','Height','Radius'],[(n,o_,PN[k]['grows'],PN[k]['width'],PN[k]['height'],PN[k]['radius']) for n,o_,k in(('Launcher','Search key','launcher'),('Quick settings','Status button','quickSettings'),('Notifications','Clock','notifications'),('Tray','Arrow','tray'),('System monitor','Its key','monitor'),('Notification','A new message','toast'))])}

Rules for all of them:

- One at a time. Opening one closes the other. A click outside or Esc closes it, and focus returns to the key that opened it.
- Corners that touch the screen edge are square, the others rounded. Where the panel meets an edge or the bar, use a 22 joint.
- The side it grows from never moves. Height follows the content, up to 70% of the effective screen height, then the inside scrolls.
- No shadow and no dimming of the desktop.
- `control` is the ground of anything you can press. `tile` groups things you read.

**Name.** 13 / 18 / 500 on black, padding 5 × 11, radius 9, 8 above the bar, centred on the key. Appears after 400 ms, and at once when the mouse moves on to the next key. Hidden while a menu is open.

**App menu.** 248 wide, rises above the key on a right click. Rows are 38 high, radius 12, `body`, with an 18 px glyph; the one under the mouse gets `control`. In this order: New window; Pin to the bar or Unpin from the bar; a line; Close window or Close all *n* windows. An app that is not running has no Close. One that hangs says "Not responding" on top and offers Force close in `warning` instead.

**Window list.** 320 wide, rises above the key when an app with several windows is clicked. One row per window, last used first, title cut with an ellipsis. A dot of `glow` marks the one in front; minimized ones are `text-secondary` and say so. Pointing at a row shows a close button. At most ten rows, then it scrolls.

**Launcher.** Six columns of icons at 52, names in `small`. One row stands on the field, two fill the panel. Search field at the bottom, 50 high, radius 16, already focused, with a caret that does not blink. Without a text it shows the apps used last, then the others by name. The arrow keys walk the grid, and a click or Enter opens. An app that runs is brought forward instead of started again. An icon in black ink alone is drawn white. At most 12 results. The first is highlighted and opens with Enter. A name whose word starts with the text ranks above one that merely contains it. Nothing found: "No app by that name".

**Quick settings.** Four switches, 56 × 52, radius 15; lit ones use `glow` with an `on-light` glyph. Two sliders, 48 high, radius 16, filled with `glow`. A row of scenes, 40 × 30. Something that is missing keeps its place, dimmed, and says why.

**Notifications.** The day and date, a Clear button, then one tile per app, newest first, at most three messages each. The Focus switch is at the bottom. Empty: "Nothing waiting". The clock shows a dot for new messages, never a number.

**Notification.** One at a time for 6 s; pointing at it stops the clock. A new one replaces the old. A click opens the app. With Focus on, nothing drops; the dot still appears.

**Tray.** Three columns, 48 × 44, icons at 24. Dragging an icon to the bar keeps it visible.

**System monitor.** The key shows two levels, 7 × 24: CPU and memory. The panel shows CPU, memory, network and battery as large numbers with a 5 px level. Sampled every 2 s, and only while the key is visible. A level turns `warning` after two minutes above 85%. No graphs. With the key off, nothing is measured.

**Settings.** An ordinary window, 880 × 600, in the scene's window colours, with a 220 sidebar. Five pages: Appearance, Bar, Displays, Shortcuts, About. At most seven rows a page, 66 high. Changes apply at once; there is no Save button.

## Windows

- The active window gets a 1 px edge in `edge`. Windows allows no more than that, so there is no glow.
- Tile leaves 14 between windows and around them. Windows that cannot be resized, or whose minimum size does not fit, are left alone.
- Frame never draws title bars or content for other apps.

## Motion

One curve for everything: ({', '.join(str(x) for x in J_['motion']['easing'])}).

{tb(['Token','ms','Use'],MO)}

- Commands run when the mouse button is released. Animation never delays them.
- Any animation can be interrupted, and turns back from where it is.
- Panels grow by animating a clip. Do not animate window size, blur or shadows.
- With reduced motion: nothing moves or grows; panels and light fade in 80 ms.

## Input

{tb(['Action','Result'],[('Left click on an app','Closed: launch. Running: bring forward. Active with one window: minimize. Several windows: show the window list.'),('Double click','Counts as one. A second click within 400 ms is ignored.'),('Middle click, Shift + click','New window'),('Right click','App menu'),('Wheel on an app','Step through its windows'),('Drag a key','Starts after 6 px. Reorders pinned apps. Dropping a running app among them pins it. Others move only after the drop.'),('Drag a file onto a key','Hold 500 ms to bring the app forward; drop to open the file with it'),('Launch','The running light appears at once. If no window opens within 8 s, it fades.')])}

{tb(['Key','Result'],[('Alt + Space','Launcher. Windows uses it for the window menu, so ask before taking it.'),('Alt + B','Focus the bar, on the active app; arrow keys move'),('Alt + A','Quick settings'),('Alt + N','Notifications'),('Alt + T','Tile windows'),('Enter, Space','Press the focused key'),('Shift + F10, Menu','App menu'),('Shift + Enter','New window'),('Delete','Dismiss the focused notification'),('Esc','Close the panel. In a search field with text, clear it first.')])}

Every glyph button has a name for screen readers. App keys announce name and state, such as "Firefox, running".

## The Windows taskbar

Frame turns on auto-hide for it at start and restores the old setting on exit. It asks once, on first run. An invisible 2 px strip on the bottom edge stops the hidden taskbar from waking under the mouse. Details in [TECHNICAL_DECISIONS.md](TECHNICAL_DECISIONS.md#td-7-screen-space).

## Several monitors

One bar per monitor. Side groups and panels appear on the primary one only; the others show keys alone. The keys of such a bar keep {J_["bar"]["sidePadding"]} to each end. An app shows on the monitor that holds its window; pinned apps show on all. The light under a key says that the app runs, wherever that is; the ring is only on the bar of the monitor with the window in front. A key means the windows on its own monitor, or the others if there are none. When a display changes, close any panel, hide the bar, wait 300 ms, and show it in its new place.

## Special cases

{tb(['When','Then'],[('High contrast is on','Use the system colours, a 2 px outline on every shape, and Highlight for light. Scenes are off.'),('Energy saver is on','Stop the monitor key and scene fades. The rest costs nothing at rest.'),('An app is full screen','Hide the bar and the edge strip. Shortcuts still work.'),('There is no battery','Leave out the battery glyph, number and metric'),('An app hangs','Its light turns `warning`; the menu offers Force close'),('The user sets their own wallpaper','Keep it. The scene still sets light, edges and Terminal.'),('Icons are still loading','Show empty keys at once and fill them in')])}

## Not drawn yet

These follow the rules above, but need a drawing before they are built:

- Displays and About pages in Settings.
- Compact and Large sizes.
- The states marked * under Light.

## To check natively

Proven in the Phase 0 spike: the bar, joints, growing by clip, the sliding light, the 1 px edge, gaps, reserved space, auto-hide. Proven in Phase 1: superellipse corners, the hairline at rest, Inter as a variable font (no measurable memory cost), full-screen detection, the Windows key while Frame runs. Proven in Phase 2a: the ring, its halo and the running light, following real windows.

Still to prove: the hairline while a panel grows, setting the wallpaper with a fade, Terminal colours, and reading other apps' tray icons and notifications.
'''
(R/'DESIGN_SYSTEM.md').write_text(MD,encoding='utf-8',newline='\n'); print(len(MD.split()),'words; side',side,'keys',nk)
