from core import *
R=pathlib.Path('D:/Development/projects/Basktar/docs')
USE={'bg':'Window ground, default desktop','surface':'Stone: menus, panels, windows','surface-raised':'Inputs and raised rows on a panel','glass':'Taskbar panes only','sill':'Solid base of every surface','on-sill':'Text on sill, tooltips','text':'Primary text','text-secondary':'Secondary text','text-muted':'Captions, labels','border':'Surface and input outlines','separator':'Inner dividers','accent':'Primary button, links, slider fill','on-accent':'Text on accent','hover':'Overlay on hover','pressed':'Overlay on press','sun':'In use or switched on','sun-wash':'Patch of light behind the active item','alert':'Attention mark, only on sill','on-sun':'Text and glyphs on sun','focus':'Keyboard focus ring','success':'Success, charging','warning':'Warning text and levels','error':'Errors, destructive actions','disabled':'Disabled text and glyphs'}
assert set(USE)==set(COLOR)
TY=[('display',34,40,600,-.01,True,False),('title',22,28,600,0,True,False),('clock',20,22,600,0,True,True),('metric',18,22,500,0,True,True),('body-strong',13.5,20,600,0,False,False),('body',13.5,20,400,0,False,False),('label',12.5,17,500,0,False,False),('caption',11.5,15,400,.005,False,False)]
poly=lambda s:[[float(x.strip('%'))/100 if x.endswith('%') else float(x) for x in p.split()] for p in s[8:-1].split(',')]
SIZES={'compact':dict(effectiveHeight='<800',bar=48,cell=40,icon=24,sill=4,clock=[18,20]),'standard':dict(effectiveHeight='800-1299',bar=56,cell=44,icon=28,sill=4,clock=[20,22]),'large':dict(effectiveHeight='>=1300',bar=64,cell=52,icon=32,sill=5,clock=[23,26])}
J={'name':'Sill','version':'0.1.0','units':'px at 96 DPI; multiply by monitor scale','color':{k:{'day':a,'dusk':b,'use':USE[k]} for k,(a,b,_) in COLOR.items()},
'type':{'family':'Commissioner','fallback':['Segoe UI Variable Text','Segoe UI'],'flare':{'FLAR':100,'VOLM':60},'styles':{n:{'size':s,'line':l,'weight':w,'trackingEm':t,'flare':f,'tabular':tn} for n,s,l,w,t,f,tn in TY}},
'space':{f'space-{i+1}':n for i,n in enumerate(SP)},'radius':{'pane':3,'control':6,'surface':14,'surfaceCorners':[14,14,3,3]},
'line':{'border':1,'divider':1,'dividerInset':10,'focus':2,'focusGap':2},'material':{'glass':{'color':'glass','blurSigma':20,'saturation':1.25,'fallback':'surface'},'stone':{'color':'surface'},'sill':{'color':'sill','height':4},'light':{'color':'sun-wash','clip':'daylight.patch'}},
'elevation':{'color':'#0E1513','rest':[{'x':0,'y':1,'blur':2,'alpha':.16}],'raised':[{'x':0,'y':8,'blur':20,'alpha':.20}],'lifted':[{'x':0,'y':18,'blur':44,'alpha':.28}],'taskbar':[{'x':'daylight.dx','y':'daylight.dy','blur':28,'alpha':.26},{'x':0,'y':1,'blur':3,'alpha':.20}]},
'daylight':{k:{'hours':h.replace(' đến ','-'),'rimColor':c,'rimPeak':p/100,'dx':dx,'dy':dy,'patch':poly(pg)} for k,(n,h,c,p,dx,dy,pg) in LIGHT.items()},
'motion':{'duration':DUR,'easing':{k:[float(x) for x in e[13:-1].split(',')] for k,e in EASE.items()}},'timing':{'tooltipDelay':400,'toast':6000,'fileHoverRaise':500,'doubleClickGuard':400,'launchTimeout':8000},
'taskbar':{'sizes':SIZES,'edgeOffset':10,'paneGap':3,'panelOffset':8,'marker':{'running':[10,4],'active':[28,4],'minimized':[10,2,.75],'multi':[[7,4],[7,4]],'multiActive':[[18,4],[7,4]],'gap':4}}}
(R/'design/tokens.json').write_text(json.dumps(J,ensure_ascii=False,indent=2),encoding='utf-8',newline='\n')
def tb(h,rows): return '| '+' | '.join(h)+' |\n|'+' --- |'*len(h)+'\n'+'\n'.join('| '+' | '.join(str(c) for c in r)+' |' for r in rows)
w=[cr(rgb(COLOR['text'][i]),rgb(COLOR['glass'][i],b)) for i in(0,1) for b in((255,)*3,(0,)*3)]
con=[(k,on,*(f"{cr(rgb(COLOR[k][i]),rgb(COLOR[on][i])):.1f}" for i in(0,1))) for k,on in (('text','surface'),('text-secondary','surface'),('text-muted','surface'),('text-muted','surface-raised'),('accent','surface'),('on-accent','accent'),('error','surface'),('warning','surface'),('text','sun-wash'),('sun','sill'),('alert','sill'))]
MD=f'''# Design system: Sill

Status: proposed 2026-12-29. This is the implementation spec. Pictures and a working prototype are on the [design canvas](https://claude.ai/artifact/CspiFWAbm3z9jURbToQwRd) (private, in Vietnamese). Machine-readable values are in [design/tokens.json](design/tokens.json), generated from the same source as the canvas. If they disagree, `tokens.json` wins.

This replaces the earlier Rim light proposal, kept in [design/visual-directions.html](design/visual-directions.html).

## Idea

The taskbar is a windowsill: a place for the things you use every day, where daylight falls on the one you are using. It has three glass panes standing on one solid sill.

1. **Light means "now".** The sun colour marks only what is in use or switched on. Never decoration.
2. **Everything stands on a sill.** Taskbar, menus, panels and windows share one shape: top corners 14, bottom corners 3, a solid 4 px base.
3. **Glass in one place.** Only the taskbar is glass. Everything that opens is opaque stone.
4. **Things stay put.** Icons never bounce, grow or move. The light moves instead.
5. **Quiet at rest.** No looping animation. Nothing repaints until something changes.

Defaults come first. Users may change position, size, glass opacity, accent, daylight and which panes show. They may not change fonts, radii or individual colours.

## Units

All values are pixels at 96 DPI. Multiply by the monitor's scale. Round positions and sizes of the sill, markers, pane gaps and borders to whole physical pixels. Do not round font sizes.

## Colour

Follow the Windows theme. Day is the recommended look.

{tb(['Token','Day','Dusk','Use'],[(f'`{k}`',f'`{a}`',f'`{b}`',USE[k]) for k,(a,b,_) in COLOR.items()])}

Contrast ratios:

{tb(['Token','On','Day','Dusk'],con)}

Primary text on glass is at least {min(w):.1f}:1 over pure white and pure black. `disabled` is below 4.5:1 on purpose, so disabled items always carry a reason in text.

Accent options for users: `#2B6650`, `#33558B`, `#8C4631`, `#3E4A46` in Day. Dusk equivalents are not designed yet. The sun colour never changes.

## Type

Commissioner (OFL), one variable font file, bundled. "Flare" means axes `FLAR` 100 and `VOLM` 60. Fall back to Segoe UI Variable Text, then Segoe UI, without flare.

{tb(['Style','Size / line','Weight','Tracking','Flare','Tabular figures'],[(f'`{n}`',f'{s} / {l}',wt,f'{t} em' if t else '0','yes' if f else '','yes' if tn else '') for n,s,l,wt,t,f,tn in TY])}

Keep line height at 1.3 or more wherever Vietnamese text can wrap.

## Space and shape

- Spacing: {', '.join(map(str,SP))}. Panel padding 12, window padding 24.
- Radius: 3 (panes, tooltips), 6 (controls, rows), 14 (top of a surface). No pills.
- Borders and dividers 1. Dividers are inset 10. Focus ring 2, with a 2 gap.
- Minimum targets: buttons and rows 32 high, inputs 36, taskbar buttons full height and at least 34 wide.
- Panels line up with the edge of the pane that opened them and sit 8 above the taskbar. Their bottom edge never moves; they grow upward, to at most 70% of effective screen height, then scroll.

## Materials and elevation

{tb(['Material','Recipe','Where'],[('Glass','`glass` over a backdrop blur of sigma 20, saturation 1.25. Fallback: opaque `surface`.','Taskbar panes'),('Stone','`surface`, opaque, 1 px `border`','Menus, panels, windows'),('Sill','`sill`, opaque, 4 high','Base of every surface'),('Light','Flat `sun-wash`, clipped to the current daylight patch. No glow, no gradient.','Behind the active item')])}

{tb(['Level','Shadow (x y blur alpha, #0E1513)','Where'],[('rest','0 1 2 16%','Raised controls'),('raised','0 8 20 20%','Menus, tooltips'),('lifted','0 18 44 28%','Panels, windows'),('taskbar','dx dy 28 26%, plus 0 1 3 20%','Taskbar; dx, dy from daylight')])}

No screen dimming behind panels. One panel at a time; a menu may open above it.

## Daylight

One light source, four positions a day. It changes the patch shape, the bright point on the glass rim and the shadow direction. It never changes text or background colours. Each change takes 1200 ms, then stops.

{tb(['Key','Hours','Rim colour','Rim peak','Shadow dx, dy','Patch (fraction of cell)'],[(f'`{k}`',h.replace(' đến ',' to '),f'`{c}`',f'{p}%',f'{dx}, {dy}',' '.join('('+', '.join(f'{x:g}' for x in q)+')' for q in poly(pg))) for k,(n,h,c,p,dx,dy,pg) in LIGHT.items()])}

## Motion

{tb(['Token','ms','Easing','Use'],[('instant',80,'ease-out','Press'),('quick',120,'ease-out','Hover, focus, tooltip'),('base',180,'ease-move','Light sliding, toggle, segment, reorder'),('open',220,'ease-out','Panel rises 8 and fades in'),('close',150,'ease-in','Panel drops 4 and fades out'),('daylight',1200,'ease-move','Change of hour')])}

Easing: `ease-out` (0.16, 1, 0.3, 1); `ease-move` (0.2, 0, 0, 1); `ease-in` (0.4, 0, 1, 1).

- Commands run on mouse up. Animation never delays them.
- Every animation can be interrupted and reverses from where it is.
- Animate position and opacity only. Never blur, shadow or size, except marker width.
- Reduced motion: no movement, only an 80 ms fade. Daylight changes at once.

## Taskbar

{tb(['Size','Effective height','Bar','Cell','Icon','Sill','Clock'],[(n,s['effectiveHeight'],s['bar'],s['cell'],s['icon'],s['sill'],f"{s['clock'][0]}/{s['clock'][1]}") for n,s in SIZES.items()])}

Effective height is physical height divided by Windows scale. The size is chosen automatically per monitor. The bar is as wide as its content, at least 480 and at most the screen minus 48, centred, 10 above the work area edge.

Panes, left to right, 3 apart, on one continuous sill:

1. **Context:** desktop switcher (44 wide), clock and date (padding 4 and 16).
2. **Apps:** search button, groove, pinned apps in fixed order, groove, unpinned running apps, oldest first. Padding 6. A groove is 1 × 24 with 6 on each side.
3. **System:** tray overflow (34), status button for Wi-Fi, volume and battery (padding 10, gap 10), bell (42).
4. **Monitor:** optional, off by default.

### App cell

Draw order: light patch, hover layer (inset 2 and 4, radius 6), contact shadow (24 × 4, 7 above the pane's bottom), icon (its foot 9 above the pane's bottom), marker, focus ring. The marker is drawn on the sill, below the cell. There is one light patch for the whole taskbar and it slides between cells. If it must travel more than four cells, fade it instead.

Scale an app icon by the bounds of its visible pixels so the longer side is 28. Never enlarge a smaller icon. Align by the foot, not the centre. No background plate, no recolouring.

{tb(['State','Marker on the sill','Other'],[('Pinned, closed','none',''),('Running','10 × 4',''),('Active','28 × 4','light patch'),('Several windows','two 7 × 4, gap 4','same for any number'),('Active, several windows','18 × 4 and 7 × 4, gap 3','light patch'),('Minimized','10 × 2 at 75%',''),('Needs attention','28 × 4 in `alert`','steady, never blinks'),('Hover','','`hover` layer, tooltip after 400 ms'),('Pressed','','`pressed` layer, icon down 1'),('Keyboard focus','','2 px ring, tooltip at once'),('Unavailable','','icon at 40%, tooltip gives the reason')])}

### Input

{tb(['Action','Result'],[('Left click','Closed: launch. Running: bring forward. Active with one window: minimize. Several windows: show the window list.'),('Double click','Counts as one. A second click within 400 ms is ignored.'),('Middle click, Shift + click','New window'),('Right click','App menu; on empty space, taskbar menu'),('Wheel','On an app with several windows: step through them. On status: volume by 2%.'),('Drag an icon','Starts after 6 px. Reorders pinned apps. Dropping a running app among them pins it. A 2 px line shows the target; others move only after the drop.'),('Drag a file onto an icon','Hold 500 ms to bring the app forward; drop to open the file with it'),('Launch','The marker appears at once. If no window appears in 8 s, it fades.')])}

### When space runs out

In this order: hide the date; fold unpinned apps into a `+n` cell; drop the context pane and move the clock to the system pane. Type, icons and radii never shrink.

One bar per monitor. The system pane appears on the primary monitor only. An app shows on the bar of the monitor that holds its window; pinned apps show on every bar.

## Components

{tb(['Component','Size','Notes'],[('Button','32 high, padding 14, radius 6','At most one primary per surface'),('IconButton','32 × 32, glyph 18','Always has a tooltip'),('Toggle','40 × 22, knob 15 (18 while pressed), radius 6 and 3','On: `sill` track, `sun` knob. Applies at once.'),('Checkbox','18, radius 3','On: `sill` with a `sun` check'),('Slider','track 6, thumb 10 × 20 (12 on hover), hit height 22',''),('Segmented','32 high, items 26, radius 6 and 4','Selected: `sun-wash`'),('Input, Search','36 high (44 in the launcher), padding 12','Error: 2 px `error` border and one line of help'),('Dropdown','32 high, padding 12 and 8','List as wide as the button'),('Menu','200 to 320 wide, rows 32, padding 6','At most 8 items, destructive last'),('Tooltip','padding 5 10 6, radius 3, `sill`','8 above the bar, at most 320 wide'),('Popover','200 to 320 wide','One topic, at most one button'),('Notification','340 wide, padding 12, icon 24','Title 1 line, body 2 lines'),('Status mark','9 × 9 square','Always with text'),('Panel','340 to 640 wide, padding 12','')])}

State rule for every control: hover adds the `hover` layer, press adds `pressed` and moves down 1, focus shows the ring only for keyboard use, selected is `sun-wash`, disabled uses `disabled`.

## Surfaces

- **Launcher**, 560 wide, left edge on the apps pane. Search field at the bottom, focus already in it. Above it: pinned (6 columns), then recent (3). While typing, up to 6 results, best match nearest the field and preselected; Up moves on. Match without Vietnamese diacritics; word starts rank first. No results: say what was searched and offer File Explorer.
- **Quick settings**, 340 wide, right edge on the taskbar. Six panes in a 3 × 2 window frame, two sliders, one power row. A pane that is on is lit. Panes with an arrow open a list in place. Waiting: the text changes, no spinner. Unavailable: disabled, with the reason.
- **Notifications**, 340 wide. One toast at a time, 6 s, paused on hover. Group from the third message of one app within a minute. Dismiss by dragging right 80, the close button or Delete. The centre groups by app, at most 3 per group.
- **Tray overflow**, 4 columns of 40, icons 20.
- **System monitor**, optional. A taskbar pane or a 320 wide widget: CPU, memory, network, battery. Update every 2 s, only while visible. `warning` after 85% for 2 minutes. No graphs.
- **Settings**, 840 × 600. Six pages, at most seven items each. Changes apply at once; no Save button.

## Keyboard

{tb(['Key','Result'],[('Alt + Space','Launcher. Clashes with the window system menu, so ask on first run.'),('Alt + B','Focus the taskbar, on the active app'),('Alt + A','Quick settings'),('Left, Right','Move along the taskbar; stop at the ends'),('Tab','Next pane; inside a panel, next control'),('Enter, Space','Activate'),('Shift + F10, Menu','App menu'),('Shift + Enter','New window'),('Up, Down','Menu items and results'),('Delete','Dismiss the focused notification'),('Esc','Close the top layer and return focus. In a filled search field, clear it first.')])}

## Special cases

- **Transparency off:** opaque `surface`, same shape and gaps.
- **Energy saver:** no blur, no daylight changes.
- **High contrast:** system colours, 2 px borders, Highlight for markers and light.
- **Full-screen app:** the bar is hidden with no hot edge; shortcuts still work.
- **Display change:** hide, wait 300 ms for things to settle, reappear in place. Close any open panel.
- **No icon:** a `surface-raised` square, radius 6, with the first letter.
- **Hung app:** `alert` marker and a Force close menu item.
- **No battery:** remove the battery glyph and the power row.

## Not settled

- Checked in a browser only. Glass, the clipped light patch and the flared font still need a native check in Phase 1.
- Dusk versions of the optional accents.
- Reading other apps' tray icons and notifications may not be possible; see [TECHNICAL_DECISIONS.md](TECHNICAL_DECISIONS.md#td-8-system-tray).
- Brightness, Wi-Fi and Bluetooth control need an API check before Phase 4.
'''
(R/'DESIGN_SYSTEM.md').write_text(MD,encoding='utf-8',newline='\n')
def sub(f,prs):
    p=R/f; s=p.read_text(encoding='utf-8')
    for a,b in prs: assert s.count(a)==1,(f,a,s.count(a)); s=s.replace(a,b)
    p.write_text(s,encoding='utf-8',newline='\n')
sub('PRODUCT_SPEC.md',[('| Running, not active | Activate the most recently used window; restore it if minimized |','| Running, one window | Bring it forward; restore it if minimized |'),("| Active, several windows | Go to that app's next window |",'| Several windows | Show the window list |'),('Clicking an app icon:','Clicking an app icon (full detail in [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md#input)):')])
sub('TECHNICAL_DECISIONS.md',[('## TD-8: System tray','''## TD-9: Visual identity

**Status: needs approval.** Sill, specified in [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md). What it asks of the engineering, all untested:

- Three glass panes with 3 px gaps. Try one host backdrop with a clip made of three shapes, so blur is paid for once.
- Different top and bottom corners, and a slanted light patch. Both need path or per-corner clips.
- One bundled variable font with custom axes, so check DirectWrite support and its memory cost against the budget.

## TD-8: System tray''')])
print('contrast text on glass',[round(x,1) for x in w]); print(len(MD.split()),'words')
