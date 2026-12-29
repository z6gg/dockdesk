// files dragged onto the dock and out of it; the shell does the copying, moving and opening
use crate::desk;
use std::cell::{Cell, RefCell};
use windows::core::{implement, Ref, Result};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{IBindCtx, IDataObject};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;

thread_local!(static MINE: Cell<bool> = const { Cell::new(false) });

#[implement(IDropTarget)]
struct Drop {
    h: HWND,
    data: RefCell<Option<IDataObject>>,
    to: RefCell<Option<IDropTarget>>,
    key: RefCell<Option<String>>,
}

pub fn accept(h: HWND) {
    let d: IDropTarget = Drop { h, data: RefCell::new(None), to: RefCell::new(None), key: RefCell::new(None) }.into();
    unsafe {
        if let Err(e) = RegisterDragDrop(h, &d) {
            crate::log(&format!("drop: {e}"));
        }
    }
}

// a folder or a program takes files itself, anything else means the desktop
fn target(h: HWND, key: Option<&str>) -> Option<IDropTarget> {
    unsafe {
        if let Some(k) = key {
            let low = k.to_lowercase();
            if k.starts_with("::") || std::path::Path::new(k).is_dir() || low.ends_with(".exe") || low.ends_with(".lnk") {
                if let Some(t) = desk::item(k).ok().and_then(|i| i.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject).ok()) {
                    return Some(t);
                }
            }
        }
        SHGetDesktopFolder().ok()?.CreateViewObject(h).ok()
    }
}

impl Drop_Impl {
    fn aim(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, fx: *mut DROPEFFECT, first: bool) {
        let key = crate::with(|cx, d| {
            let k = d.under(cx, pt.x, pt.y);
            d.drop = k.clone();
            k
        })
        .flatten();
        let want = unsafe { *fx };
        if first || *self.key.borrow() != key {
            self.off();
            let t = target(self.h, key.as_deref());
            if let (Some(t), Some(d)) = (&t, &*self.data.borrow()) {
                unsafe {
                    let _ = t.DragEnter(d, keys, *pt, fx);
                    *fx = want;
                }
            }
            *self.to.borrow_mut() = t;
            *self.key.borrow_mut() = key;
        }
        match &*self.to.borrow() {
            Some(t) => unsafe {
                let _ = t.DragOver(keys, *pt, fx);
            },
            _ => unsafe { *fx = DROPEFFECT_NONE },
        }
    }
    fn off(&self) {
        if let Some(t) = self.to.borrow_mut().take() {
            unsafe {
                let _ = t.DragLeave();
            }
        }
    }
    fn end(&self) {
        *self.data.borrow_mut() = None;
        crate::with(|_, d| d.drop = None);
        crate::wake();
    }
}

impl IDropTarget_Impl for Drop_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, fx: *mut DROPEFFECT) -> Result<()> {
        if MINE.get() {
            unsafe { *fx = DROPEFFECT_NONE };
            return Ok(());
        }
        *self.data.borrow_mut() = data.cloned();
        self.aim(keys, pt, fx, true);
        Ok(())
    }
    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, fx: *mut DROPEFFECT) -> Result<()> {
        if MINE.get() {
            unsafe { *fx = DROPEFFECT_NONE };
            return Ok(());
        }
        self.aim(keys, pt, fx, false);
        crate::wake();
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.off();
        self.end();
        Ok(())
    }
    fn Drop(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, fx: *mut DROPEFFECT) -> Result<()> {
        if MINE.get() {
            unsafe { *fx = DROPEFFECT_NONE };
            return Ok(());
        }
        let to = self.to.borrow_mut().take();
        if let (Some(t), Some(d)) = (to, data.as_ref()) {
            unsafe {
                let _ = t.Drop(d, keys, *pt, fx);
            }
        }
        self.end();
        crate::post(crate::WM_DROP, 0, 0);
        Ok(())
    }
}

pub fn out(h: HWND, key: &str) {
    unsafe {
        let Ok(d) = desk::item(key).and_then(|i| i.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject)) else { return };
        MINE.set(true);
        let _ = SHDoDragDrop(Some(h), &d, None::<&IDropSource>, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK);
        MINE.set(false);
        crate::post(crate::WM_DROP, 0, 0);
    }
}
