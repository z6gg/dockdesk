// files dragged onto the dock and out of it; the shell does the copying, moving and opening
use crate::desk;
use std::cell::{Cell, RefCell};
use windows::core::{implement, Ref, Result, BOOL, HRESULT};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{IBindCtx, IDataObject};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::*;

// what's being dragged out of one of the docks, and the window of that dock
thread_local!(static MINE: RefCell<Option<(String, isize)>> = const { RefCell::new(None) });
// in desktop mode it was let go over the desktop
thread_local!(static BACK: Cell<Option<POINT>> = const { Cell::new(None) });

#[implement(IDropSource)]
struct Src;

impl IDropSource_Impl for Src_Impl {
    fn QueryContinueDrag(&self, esc: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if esc.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if keys.0 & MK_LBUTTON.0 != 0 {
            return S_OK;
        }
        let p = crate::mouse();
        if desk::bare(p) {
            // the file is on the desktop already, there's nothing for Explorer to do
            BACK.set(Some(p));
            return DRAGDROP_S_CANCEL;
        }
        DRAGDROP_S_DROP
    }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

#[implement(IDropTarget)]
struct Drop {
    h: HWND,
    data: RefCell<Option<IDataObject>>,
    to: RefCell<Option<IDropTarget>>,
    key: RefCell<Option<String>>,
    // the paths of it all, and the icons of the desktop they are, when all of them are
    paths: RefCell<Vec<String>>,
    icons: RefCell<Vec<String>>,
}

pub fn accept(h: HWND) {
    let d: IDropTarget =
        Drop { h, data: RefCell::new(None), to: RefCell::new(None), key: RefCell::new(None), paths: RefCell::default(), icons: RefCell::default() }.into();
    unsafe {
        if let Err(e) = RegisterDragDrop(h, &d) {
            crate::log(&format!("drop: {e}"));
        }
    }
}

fn paths(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(l) = SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(d) else { return vec![] };
        let one = |i| l.GetItemAt(i).and_then(|x| x.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)).ok().map(|p| desk::take(p));
        (0..l.GetCount().unwrap_or(0)).filter_map(one).collect()
    }
}

// a folder and the recycle bin take files themselves, anything else is for the dock
fn takes(k: &str) -> bool {
    crate::cfg::gid(k).is_none() && (k.starts_with("::") || std::path::Path::new(k).is_dir())
}

// anything else means the desktop
fn target(h: HWND, key: Option<&str>) -> Option<IDropTarget> {
    unsafe {
        if let Some(k) = key {
            if takes(k) {
                if let Some(t) = desk::item(k).ok().and_then(|i| i.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject).ok()) {
                    return Some(t);
                }
            }
        }
        SHGetDesktopFolder().ok()?.CreateViewObject(h).ok()
    }
}

// over a dock with one of our own icons: another dock takes it over, its own dock wants nothing
fn mine(h: HWND, fx: *mut DROPEFFECT) -> bool {
    MINE.with(|m| match &*m.borrow() {
        Some((_, from)) => {
            unsafe { *fx = if *from == h.0 as isize { DROPEFFECT_NONE } else { DROPEFFECT_MOVE } };
            true
        }
        _ => false,
    })
}

impl Drop_Impl {
    fn aim(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, fx: *mut DROPEFFECT, first: bool) {
        let icons = !self.icons.borrow().is_empty();
        let key = crate::with(self.h, |cx, d| {
            let k = d.under(cx, pt.x, pt.y).filter(|k| !icons || takes(k) && !self.icons.borrow().contains(k));
            d.drop = k.clone();
            d.lured = true;
            k
        })
        .flatten();
        let want = unsafe { *fx };
        if icons && key.is_none() {
            self.off();
            *self.key.borrow_mut() = None;
            let any = [DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_COPY].into_iter().find(|e| want.0 & e.0 != 0);
            unsafe { *fx = any.unwrap_or(DROPEFFECT_NONE) };
            return;
        }
        if first || *self.key.borrow() != key || icons && self.to.borrow().is_none() {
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
        crate::with(self.h, |_, d| (d.drop, d.lured) = (None, false));
        crate::wake();
    }
}

impl IDropTarget_Impl for Drop_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, fx: *mut DROPEFFECT) -> Result<()> {
        if mine(self.h, fx) {
            return Ok(());
        }
        *self.data.borrow_mut() = data.cloned();
        let l = data.as_ref().map_or(vec![], paths);
        let own = |cx: &mut crate::Cx, _: &mut crate::dock::Dock| -> Option<Vec<String>> {
            if l.is_empty() {
                return None;
            }
            l.iter().map(|p| cx.ents.iter().find(|e| e.key.eq_ignore_ascii_case(p)).map(|e| e.key.clone())).collect()
        };
        *self.icons.borrow_mut() = crate::with(self.h, own).flatten().unwrap_or_default();
        *self.paths.borrow_mut() = l;
        self.aim(keys, pt, fx, true);
        Ok(())
    }
    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, fx: *mut DROPEFFECT) -> Result<()> {
        if mine(self.h, fx) {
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
        if mine(self.h, fx) {
            let key = MINE.with(|m| m.borrow().clone()).filter(|m| m.1 != self.h.0 as isize);
            if let Some((k, from)) = key {
                crate::with(self.h, |cx, _| cx.out.push(crate::Cmd::Land(k, self.h.0 as isize, from, pt.x, pt.y)));
                crate::wake();
            }
            return Ok(());
        }
        let h = self.h.0 as isize;
        let icons = self.icons.take();
        if !icons.is_empty() && self.key.borrow().is_none() {
            // whoever dragged it has nothing left to do, a move would delete the file
            unsafe { *fx = DROPEFFECT_NONE };
            crate::with(self.h, |cx, _| cx.out.push(crate::Cmd::Take(icons, h, pt.x, pt.y)));
            self.end();
            return Ok(());
        }
        if self.key.borrow().as_deref().is_none_or(|k| !takes(k)) {
            let mut names: Vec<String> = self.paths.borrow().iter().filter_map(|p| Some(std::path::Path::new(p).file_name()?.to_string_lossy().into_owned())).collect();
            // links, apps and what gets another name on the way: whatever turns up now
            names.push(String::new());
            crate::with(self.h, |cx, _| cx.out.push(crate::Cmd::Want(names, h, Some((pt.x, pt.y)))));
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

pub fn out(h: HWND, key: &str, desktop: bool) {
    unsafe {
        let Ok(d) = desk::item(key).and_then(|i| i.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject)) else {
            return;
        };
        MINE.set(Some((key.into(), h.0 as isize)));
        let src: Option<IDropSource> = desktop.then(|| Src.into());
        let _ = SHDoDragDrop(Some(h), &d, src.as_ref(), DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK);
        MINE.set(None);
        if let Some(p) = BACK.take() {
            crate::with(h, |cx, _| cx.out.push(crate::Cmd::Back(key.into(), h.0 as isize, p.x, p.y)));
            crate::wake();
        }
        crate::post(crate::WM_DROP, 0, 0);
    }
}
