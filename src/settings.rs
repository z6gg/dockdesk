use crate::anim::mix;
use crate::cfg::*;
use crate::desk;
use crate::gfx::*;
use crate::ui::*;
use crate::win::Win;
use crate::{Cmd, Cx};
use windows::core::Result;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const PAGES: [(&str, &str); 6] =
    [("Dock", "\u{E8A9}"), ("Size and place", "\u{E9A6}"), ("Background", "\u{E790}"), ("Colour", "\u{E771}"), ("Startup", "\u{E7E8}"), ("Tasks and files", "\u{E9D9}")];

pub struct Settings {
    pub win: Win,
    page: usize,
    turn: f32,
    scroll: f32,
    tall: f32,
    wheel: bool,
    hint: &'static str,
    tasks: String,
    files: String,
}

// one column of rows: a label on the left, whatever it controls on the right
struct Col<'a> {
    u: &'a mut Ui,
    g: &'a Gfx,
    p: &'a Pal,
    x: f32,
    y: f32,
    w: f32,
    ch: bool,
}

impl Col<'_> {
    fn head(&mut self, t: &str) {
        self.g.text(t, r(self.x, self.y, self.w, 40.0), 20.0, 600, self.p.text, Al::L);
        self.y += 50.0;
    }
    fn row(&mut self, t: &str, sub: &str) -> R {
        let h = if sub.is_empty() { 44.0 } else { 56.0 };
        let a = r(self.x, self.y, self.w, h);
        let tw = self.w - 60.0;
        if sub.is_empty() {
            self.g.text(t, a, 14.0, 400, self.p.text, Al::L);
        } else {
            self.g.text(t, r(a.x, a.y + 9.0, tw, 20.0), 14.0, 400, self.p.text, Al::L);
            self.g.text(sub, r(a.x, a.y + 29.0, tw, 18.0), 12.0, 400, self.p.sub, Al::L);
        }
        self.y += h;
        self.g.fill(r(self.x, self.y - 0.5, self.w, 1.0), 0.0, self.p.line);
        a
    }
    fn toggle(&mut self, t: &str, sub: &str, v: &mut bool) -> bool {
        let a = self.row(t, sub);
        let c = self.u.toggle(self.g, self.p, id(t), a, v);
        self.ch |= c;
        c
    }
    fn slide(&mut self, t: &str, v: &mut f32, lo: f32, hi: f32, def: f32, step: f32, show: impl Fn(f32) -> String) {
        let a = self.row(t, "");
        let w = (a.w * 0.44).clamp(120.0, 300.0);
        self.g.text(&show(*v), r(a.right() - w - 78.0, a.y, 66.0, a.h), 13.0, 400, self.p.sub, Al::R);
        self.ch |= self.u.slider(self.g, self.p, id(t), r(a.right() - w, a.y + 10.0, w, 24.0), v, lo, hi, def, step);
    }
    // a swatch that opens into the wheel
    fn colour(&mut self, t: &str, v: &mut u32, open: &mut bool) {
        let a = self.row(t, "");
        let b = r(a.right() - 40.0, a.y + 10.0, 40.0, 24.0);
        if self.u.click(id(t), a) {
            *open = !*open;
        }
        self.g.fill(b, 8.0, hex(*v, 1.0));
        self.g.stroke(b.grow(-0.5), 8.0, self.p.faint, 1.0);
        let k = self.u.ease(id(t) ^ 1, *open as u8 as f32, 18.0);
        if k > 0.005 {
            let h = 172.0 * k;
            let z = r(self.x, self.y, self.w, h);
            let was = self.u.area;
            self.u.area = Some(was.map_or(z, |o| {
                let (t, b) = (o.y.max(z.y), o.bottom().min(z.bottom()));
                r(z.x, t, z.w, (b - t).max(0.0))
            }));
            self.g.clip(z);
            self.g.layer(z, k);
            self.ch |= self.u.wheel(self.g, self.p, id(t) ^ 2, r(self.x + 2.0, self.y + 12.0, self.w - 4.0, 148.0), v);
            self.g.unlayer();
            self.g.unclip();
            self.u.area = was;
            self.y += h;
        }
    }
    fn button(&mut self, t: &str, sub: &str, name: &str) -> bool {
        let a = self.row(t, sub);
        let w = self.g.width(name, 13.0, 600) + 30.0;
        self.u.button(self.g, self.p, id(name), r(a.right() - w, a.y + (a.h - 30.0) / 2.0, w, 30.0), name, true)
    }
}

fn px(v: f32) -> String {
    format!("{v:.0} px")
}
fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

// a key that works from anywhere, as Windows calls it
fn key_name(vk: u32) -> String {
    unsafe {
        let ext = matches!(vk, 0x21..=0x28 | 0x2c..=0x2e) as u32;
        let mut b = [0u16; 40];
        let n = GetKeyNameTextW(((MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) << 16) | ext << 24) as i32, &mut b);
        String::from_utf16_lossy(&b[..n as usize])
    }
}

impl Settings {
    pub fn new(cx: &Cx) -> Result<Self> {
        Ok(Self {
            win: Win::new(cx, crate::SETS, "Settings", 760.0, 560.0)?,
            page: 0,
            turn: 1.0,
            scroll: 0.0,
            tall: 0.0,
            wheel: false,
            hint: "",
            tasks: desk::sys_tasks_name(),
            files: desk::app_name(&desk::folder_cmd(), "File Explorer"),
        })
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let g = cx.g.clone();
        let look = cx.cfg.clone();
        let lum = cx.wall.as_ref().map_or(0.2, |w| w.lum);
        let mut c = cx.cfg.clone();
        let (mut page, mut turn, mut scroll, mut tall, mut wheel, mut hint) = (self.page, self.turn, self.scroll, self.tall, self.wheel, self.hint);
        let (tasks, files) = (&self.tasks, &self.files);
        let mut out = vec![];
        let mut ch = false;
        let mv = self.win.frame(&g, &look, lum, dt, |u, p, a| {
            // pages on the left; only their icons when there's little room
            let slim = u.ease(id("slim"), (a.w < 600.0) as u8 as f32, 18.0);
            let sw = mix(184.0, 56.0, slim);
            let at = u.ease(id("page"), page as f32, 22.0);
            g.fill(r(10.0, a.y + 6.0 + at * 40.0, sw - 16.0, 36.0), 9.0, p.sel);
            for (i, (n, ic)) in PAGES.iter().enumerate() {
                let b = r(10.0, a.y + 6.0 + i as f32 * 40.0, sw - 16.0, 36.0);
                let key = id("page") + 1 + i as u64;
                if u.click(key, b) && page != i {
                    page = i;
                    turn = 0.0;
                    scroll = 0.0;
                    wheel = false;
                    u.jump(id("scroll"), 0.0);
                }
                let o = u.over(b) as u8 as f32;
                let o = u.ease(key, o, 26.0);
                g.fill(b, 9.0, alpha(p.hover, o));
                let on = 1.0 - (at - i as f32).abs().min(1.0);
                g.glyph(ic, r(b.x + 2.0, b.y, 36.0, b.h), 15.0, alpha(if look.acc_on && on > 0.5 { p.acc } else { p.text }, 0.65 + 0.35 * on));
                g.text(n, r(b.x + 40.0, b.y, (b.w - 44.0).max(0.0), b.h), 13.5, if on > 0.5 { 600 } else { 400 }, alpha(p.text, (0.7 + 0.3 * on) * (1.0 - slim)), Al::L);
            }

            let v = r(sw + 12.0, a.y, a.w - sw - 12.0, a.h);
            let most = (tall - v.h).max(0.0);
            if u.over(v) && u.wheel != 0.0 {
                scroll -= u.wheel * 70.0;
            }
            scroll = scroll.clamp(0.0, most);
            let sy = u.ease(id("scroll"), scroll, 22.0);
            turn = (turn + dt * 4.0).min(1.0);
            u.moving |= turn < 1.0;
            let e = 1.0 - (1.0 - turn).powi(3);
            u.area = Some(v);
            g.clip(v);
            g.layer(v, e);
            let top = v.y + 4.0 - sy + (1.0 - e) * 18.0;
            let mut k = Col { u, g: &g, p, x: v.x + 12.0, y: top, w: (v.w - 36.0).min(620.0), ch: false };
            k.head(PAGES[page].0);
            match page {
                0 => {
                    k.toggle("Show the name", "Double click it on the dock to change it", &mut c.title_on);
                    let b = k.row("Name", "");
                    let w = (b.w * 0.5).min(240.0);
                    k.ch |= k.u.field(&g, p, id("name"), r(b.right() - w, b.y + 6.0, w, 32.0), &mut c.title, "Desktop");
                    k.toggle("Tabs", "Below the name. Right click one to manage them", &mut c.tabs_on);
                    k.toggle("Names under icons", "", &mut c.labels);
                    k.toggle("Show an icon's name when pointing at it", "", &mut c.tips);
                    k.toggle("Open with a single click", "", &mut c.single);
                    let b = k.row("Shortcut for the settings", if hint.is_empty() { "Works from anywhere" } else { hint });
                    let on = k.u.focus == id("key");
                    let t = if on {
                        "Press the keys"
                    } else if c.key.is_empty() {
                        "None"
                    } else {
                        &c.key
                    };
                    let w = g.width(t, 13.0, 600) + 34.0;
                    let q = r(b.right() - w, b.y + 12.0, w, 32.0);
                    if k.u.button(&g, p, id("keybtn"), q, t, true) {
                        k.u.focus = if on { 0 } else { id("key") };
                        k.u.edit = None;
                    } else if on && k.u.hit && !k.u.over(q) {
                        k.u.focus = 0;
                    }
                    if on {
                        g.stroke(q.grow(-0.5), 8.0, p.acc, 1.2);
                        for vk in std::mem::take(&mut k.u.keys) {
                            let mods = [(0x11, "Ctrl", MOD_CONTROL.0), (0x12, "Alt", MOD_ALT.0), (0x10, "Shift", MOD_SHIFT.0), (0x5b, "Win", MOD_WIN.0)];
                            let held: Vec<_> = mods.iter().filter(|m| held(m.0)).collect();
                            match vk {
                                0x10..=0x12 | 0x5b | 0x5c => {}
                                0x1b => k.u.focus = 0,
                                0x08 | 0x2e if held.is_empty() => {
                                    (c.key, c.key_mod, c.key_vk) = (String::new(), 0, 0);
                                    k.u.focus = 0;
                                    hint = "";
                                    k.ch = true;
                                }
                                _ if held.is_empty() && !(0x70..=0x87).contains(&vk) => hint = "Add Ctrl, Alt, Shift or Win to it",
                                _ => {
                                    let mut n: Vec<String> = held.iter().map(|m| m.1.to_string()).collect();
                                    n.push(key_name(vk));
                                    (c.key, c.key_mod, c.key_vk) = (n.join(" + "), held.iter().map(|m| m.2).sum(), vk);
                                    k.u.focus = 0;
                                    hint = "Backspace removes it";
                                    k.ch = true;
                                }
                            }
                        }
                    }
                }
                1 => {
                    let d = Cfg::default();
                    k.slide("Icon size", &mut c.icon, 20.0, 128.0, d.icon, 2.0, px);
                    k.slide("Space between icons", &mut c.gap, 2.0, 60.0, d.gap, 1.0, px);
                    k.slide("Space around them", &mut c.pad, 0.0, 40.0, d.pad, 1.0, px);
                    k.slide("Corner radius", &mut c.radius, 0.0, 60.0, d.radius, 1.0, px);
                    k.toggle("Resizing", "Drag any edge or corner of the dock", &mut c.sizing);
                    k.toggle("Snap the size to whole rows and columns", "", &mut c.size_snap);
                    if k.toggle("Snap to the edges of the screen", "Top, left, right and bottom", &mut c.edge_snap) && !c.edge_snap {
                        c.stick = 0;
                    }
                    k.slide("Distance from the edge", &mut c.margin, 0.0, 60.0, d.margin, 1.0, px);
                    k.toggle("Lock in place", "Can't be moved or resized", &mut c.locked);
                    if k.button("Make it fit all icons", "", "Fit") {
                        out.push(Cmd::Fit);
                    }
                }
                2 => {
                    let b = r(k.x, k.y, k.w, 38.0);
                    k.y += 50.0;
                    k.ch |= k.u.pick(&g, p, id("mode"), b, &["Solid", "Acrylic", "Liquid glass"], &mut c.mode);
                    let m = c.mode;
                    let d = look_of(m);
                    let l = &mut c.looks[m];
                    k.colour("Background colour", &mut l.color, &mut wheel);
                    let mut t = 1.0 - l.opacity;
                    k.slide("Transparency", &mut t, 0.0, 1.0, 1.0 - d.opacity, 0.01, pct);
                    l.opacity = 1.0 - t;
                    k.slide("Blur", &mut l.blur, 0.0, 100.0, d.blur, 1.0, px);
                    if m == GLASS {
                        k.slide("Tint", &mut l.tint, 0.0, 1.0, d.tint, 0.01, pct);
                        k.slide("Frost", &mut l.frost, 0.0, 1.0, d.frost, 0.01, pct);
                        k.slide("Refraction", &mut l.refract, 0.0, 100.0, d.refract, 1.0, px);
                        k.slide("Edge depth", &mut l.depth, 4.0, 90.0, d.depth, 1.0, px);
                        k.slide("Colour split", &mut l.disp, 0.0, 1.0, d.disp, 0.01, pct);
                        k.slide("Highlight", &mut l.spec, 0.0, 1.5, d.spec, 0.01, pct);
                        k.slide("Light direction", &mut l.angle, 0.0, 360.0, d.angle, 1.0, |v| format!("{v:.0}\u{b0}"));
                    } else {
                        k.slide("Outline", &mut l.border, 0.0, 1.0, d.border, 0.01, pct);
                    }
                    k.slide("Saturation", &mut l.sat, 0.0, 2.5, d.sat, 0.01, pct);
                    k.slide("Brightness", &mut l.bright, 0.3, 1.8, d.bright, 0.01, pct);
                    k.slide("Shadow", &mut c.shadow, 0.0, 1.0, 0.35, 0.01, pct);
                    if k.button("Back to how this mode came", "", "Reset") {
                        c.looks[m] = d;
                        k.ch = true;
                    }
                }
                3 => {
                    k.toggle("Secondary colour", "For the selected tab, switches and marks. Off keeps everything plain", &mut c.acc_on);
                    if c.acc_on {
                        k.toggle("Follow the Windows accent colour", "", &mut c.acc_win);
                        if !c.acc_win {
                            k.colour("Colour", &mut c.acc, &mut wheel);
                        }
                    }
                }
                4 => {
                    if k.toggle("Start with Windows", "", &mut c.auto) {
                        desk::autostart(c.auto);
                    }
                    k.toggle("Animation when the PC starts", "", &mut c.intro);
                    k.slide("Wait before it", &mut c.delay, 0.0, 20.0, 3.0, 0.5, |v| format!("{v:.1} s"));
                    k.slide("Speed of all animations", &mut c.speed, 0.4, 2.0, 1.0, 0.05, |v| format!("{v:.2}x"));
                    if k.button("See it again", "", "Play") {
                        out.push(Cmd::Replay);
                    }
                }
                _ => {
                    let mut sys = !c.own_tasks;
                    let s = format!("Opens {tasks} instead of the one built in here");
                    k.toggle("Use the default task manager", &s, &mut sys);
                    c.own_tasks = !sys;
                    if k.button("Task manager", "", "Open") {
                        out.push(Cmd::Tasks);
                    }
                    let b = k.row("Files and folders open in", "Whatever is the default on this PC");
                    g.text(files, r(b.x, b.y, b.w, b.h), 13.0, 600, p.text, Al::R);
                }
            }
            tall = k.y - top + 28.0;
            ch = k.ch;
            g.unlayer();
            g.unclip();
            u.area = None;
            if most > 0.0 {
                let h = (v.h * v.h / tall).max(30.0);
                let o = u.over(v) as u8 as f32;
                let o = u.ease(id("bar on"), o, 12.0);
                g.fill(r(a.right() - 8.0, v.y + (v.h - 6.0 - h) * (sy / most).clamp(0.0, 1.0), 3.0, h), 2.0, alpha(p.faint, o));
            }
        });
        (self.page, self.turn, self.scroll, self.tall, self.wheel, self.hint) = (page, turn, scroll, tall, wheel, hint);
        if ch {
            cx.cfg = c;
            cx.out.push(Cmd::Changed);
        }
        cx.out.extend(out);
        mv
    }
}

fn look_of(m: usize) -> Look {
    look(m)
}
