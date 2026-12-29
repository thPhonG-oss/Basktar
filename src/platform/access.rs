//! What a screen reader sees, through UI Automation.
//!
//! Its calls can arrive at any moment, also while Frame is busy. So they are answered from a copy that Frame updates,
//! and what they ask for comes back as an event like any other.
#![allow(non_upper_case_globals)] // Windows names its constants its own way
use crate::{app::Event, platform::window::Sender, ui::layout::RectI};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use windows::{
    Win32::{
        Foundation::*,
        System::{
            Com::SAFEARRAY,
            Ole::{SafeArrayCreateVector, SafeArrayPutElement},
            Variant::*,
        },
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::*,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bar,
    Menu,
}

/// A key of the bar or a row of a menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Stays the same for as long as it means the same thing.
    pub id: i32,
    pub name: String,
    /// On the screen.
    pub at: RectI,
}

struct Shown {
    window: isize,
    kind: Kind,
    items: Vec<Item>,
    focus: Option<i32>,
}

type Shared = Arc<Mutex<Shown>>;

fn look(s: &Shared) -> MutexGuard<'_, Shown> {
    s.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes a window readable for as long as it is held.
pub struct Access {
    window: HWND,
    shown: Shared,
    to: Sender,
    root: IRawElementProviderSimple,
}

const PROPERTY: PCWSTR = w!("FrameAccess");

impl Access {
    pub fn new(window: HWND, kind: Kind, to: Sender) -> Result<Self> {
        let shown = Arc::new(Mutex::new(Shown { window: window.0 as isize, kind, items: vec![], focus: None }));
        let root: IRawElementProviderSimple = Root { shown: shown.clone(), to }.into();
        // SAFETY: the property holds a plain pointer. `root` stays alive until `drop` has removed it.
        unsafe { SetPropW(window, PROPERTY, Some(HANDLE(root.as_raw())))? };
        Ok(Self { window, shown, to, root })
    }

    /// Tells what is there now, and which item has the keyboard.
    pub fn show(&self, items: Vec<Item>, focus: Option<i32>) {
        let (other_items, other_focus) = {
            let mut s = look(&self.shown);
            let ids = |i: &[Item]| i.iter().map(|i| i.id).collect::<Vec<_>>();
            let changed = (ids(&s.items) != ids(&items), s.focus != focus);
            (s.items, s.focus) = (items, focus);
            changed
        };
        // SAFETY: plain calls. The lock is free again, since a listener may ask back at once.
        unsafe {
            if !UiaClientsAreListening().as_bool() {
                return;
            }
            let mut told = Ok(());
            if other_items {
                told = UiaRaiseStructureChangedEvent(
                    &self.root,
                    StructureChangeType_ChildrenInvalidated,
                    std::ptr::null_mut(),
                    0,
                );
            }
            if let Some(id) = focus.filter(|_| other_focus) {
                let part: IRawElementProviderSimple = Part { shown: self.shown.clone(), to: self.to, id }.into();
                told = told.and(UiaRaiseAutomationEvent(&part, UIA_AutomationFocusChangedEventId));
            }
            if let Err(e) = told {
                tracing::info!("a screen reader was not told: {e}");
            }
        }
    }
}

impl Drop for Access {
    fn drop(&mut self) {
        // SAFETY: takes back what `new` set, while the window still exists. Afterwards nobody can reach `root` anew, and
        // those who still hold it are cut off.
        unsafe {
            if let Err(e) = RemovePropW(self.window, PROPERTY) {
                tracing::warn!("accessibility: {e}");
            }
            UiaReturnRawElementProvider(self.window, WPARAM(0), LPARAM(0), None);
            if let Err(e) = UiaDisconnectProvider(&self.root) {
                tracing::debug!("accessibility: {e}");
            }
        }
    }
}

/// Answers WM_GETOBJECT, if it asks for UI Automation and this window has something to show.
pub fn answer(window: HWND, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    if l.0 as i32 != UiaRootObjectId {
        return None;
    }
    // SAFETY: the property is either absent or the live object that `Access` holds.
    unsafe {
        let raw = GetPropW(window, PROPERTY).0;
        let root = IRawElementProviderSimple::from_raw_borrowed(&raw)?;
        Some(UiaReturnRawElementProvider(window, w, l, root))
    }
}

/// "There is none", which is not an error.
fn none<T>() -> Result<T> {
    Err(Error::empty())
}

fn gone() -> Error {
    Error::from(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32))
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root {
    shown: Shared,
    to: Sender,
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider)]
struct Part {
    shown: Shared,
    to: Sender,
    id: i32,
}

impl Root {
    fn part(&self, id: Option<i32>) -> Result<IRawElementProviderFragment> {
        match id {
            Some(id) => Ok(Part { shown: self.shown.clone(), to: self.to, id }.into()),
            None => none(),
        }
    }
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }

    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        none()
    }

    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let kind = look(&self.shown).kind;
        Ok(match id {
            UIA_ControlTypePropertyId => VARIANT::from(match kind {
                Kind::Bar => UIA_ToolBarControlTypeId.0,
                Kind::Menu => UIA_MenuControlTypeId.0,
            }),
            UIA_NamePropertyId => VARIANT::from(if kind == Kind::Bar { "Frame" } else { "Frame menu" }),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        let window = look(&self.shown).window;
        // SAFETY: a stale handle only gives an error.
        unsafe { UiaHostProviderFromHwnd(HWND(window as _)) }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let s = look(&self.shown);
        let id = match to {
            NavigateDirection_FirstChild => s.items.first(),
            NavigateDirection_LastChild => s.items.last(),
            _ => None,
        };
        let id = id.map(|i| i.id);
        drop(s);
        self.part(id)
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut()) // the window has one already
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(UiaRect::default()) // likewise
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_interface())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let id = look(&self.shown).items.iter().find(|i| i.at.contains(x as i32, y as i32)).map(|i| i.id);
        self.part(id)
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let id = look(&self.shown).focus;
        self.part(id)
    }
}

impl Part {
    fn item(&self) -> Result<Item> {
        look(&self.shown).items.iter().find(|i| i.id == self.id).cloned().ok_or_else(gone)
    }

    fn root(&self) -> Root {
        Root { shown: self.shown.clone(), to: self.to }
    }
}

impl IRawElementProviderSimple_Impl for Part_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }

    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        if id == UIA_InvokePatternId { self.to_interface::<IInvokeProvider>().cast() } else { none() }
    }

    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let item = self.item()?;
        let (kind, focus) = {
            let s = look(&self.shown);
            (s.kind, s.focus)
        };
        Ok(match id {
            UIA_ControlTypePropertyId => VARIANT::from(match kind {
                Kind::Bar => UIA_ButtonControlTypeId.0,
                Kind::Menu => UIA_MenuItemControlTypeId.0,
            }),
            UIA_NamePropertyId => VARIANT::from(item.name.as_str()),
            UIA_AutomationIdPropertyId => VARIANT::from(self.id.to_string().as_str()),
            UIA_IsKeyboardFocusablePropertyId | UIA_IsEnabledPropertyId => VARIANT::from(true),
            UIA_HasKeyboardFocusPropertyId => VARIANT::from(focus == Some(self.id)),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
}

impl IRawElementProviderFragment_Impl for Part_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if to == NavigateDirection_Parent {
            return Ok(self.root().into());
        }
        let id = {
            let s = look(&self.shown);
            let at = s.items.iter().position(|i| i.id == self.id).ok_or_else(gone)?;
            let next = match to {
                NavigateDirection_NextSibling => s.items.get(at + 1),
                NavigateDirection_PreviousSibling => at.checked_sub(1).and_then(|i| s.items.get(i)),
                _ => None,
            };
            next.map(|i| i.id)
        };
        self.root().part(id)
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        let parts = [UiaAppendRuntimeId as i32, self.id];
        // SAFETY: the array has two places of the type that is put in. The caller frees it.
        unsafe {
            let a = SafeArrayCreateVector(VT_I4, 0, 2);
            if a.is_null() {
                return Err(E_OUTOFMEMORY.into());
            }
            for (i, v) in (0i32..).zip(parts) {
                SafeArrayPutElement(a, &i, (&raw const v).cast())?;
            }
            Ok(a)
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let r = self.item()?.at;
        Ok(UiaRect { left: r.x.into(), top: r.y.into(), width: r.w.into(), height: r.h.into() })
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.root().into())
    }
}

impl IInvokeProvider_Impl for Part_Impl {
    fn Invoke(&self) -> Result<()> {
        self.item()?;
        let kind = look(&self.shown).kind;
        self.to.send(Event::Invoke { kind, id: self.id });
        Ok(())
    }
}
