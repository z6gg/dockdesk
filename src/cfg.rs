use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const SOLID: usize = 0;
pub const ACRYLIC: usize = 1;
pub const GLASS: usize = 2;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Look {
    pub color: u32,
    pub opacity: f32,
    pub blur: f32,
    pub sat: f32,
    pub bright: f32,
    pub border: f32,
    // the outline: there or not, how wide, and in a color of its own
    pub line: bool,
    pub line_w: f32,
    pub line_own: bool,
    pub line_c: u32,
    // the rest is only for glass
    pub tint: f32,
    pub frost: f32,
    pub refract: f32,
    pub depth: f32,
    pub disp: f32,
    pub spec: f32,
    pub angle: f32,
    // the light stays in one place, so its reflection moves as the dock does
    pub roam: bool,
    // how much it moves for that
    pub swing: f32,
    // for the name of an icon: light only at the corners
    #[serde(skip)]
    pub small: bool,
}

impl Default for Look {
    fn default() -> Self {
        look(SOLID)
    }
}

pub fn look(mode: usize) -> Look {
    let l = Look {
        color: 0x1b1b1f,
        opacity: 0.93,
        blur: 0.0,
        sat: 1.0,
        bright: 1.0,
        border: 0.35,
        line: false,
        line_w: 1.0,
        line_own: false,
        line_c: 0xffffff,
        tint: 0.0,
        frost: 0.0,
        refract: 0.0,
        depth: 24.0,
        disp: 0.0,
        spec: 0.0,
        angle: 45.0,
        roam: true,
        swing: 1.0,
        small: false,
    };
    match mode {
        ACRYLIC => Look { opacity: 0.6, blur: 40.0, sat: 1.35, line: true, ..l },
        GLASS => Look { opacity: 0.16, blur: 5.0, sat: 1.25, bright: 1.04, tint: 0.12, frost: 0.08, refract: 34.0, disp: 0.18, spec: 0.75, ..l },
        _ => l,
    }
}

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Tab {
    pub name: String,
    pub items: Vec<String>,
}

// icons kept together behind one; in a tab it's listed as "group:id"
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Group {
    pub id: u32,
    pub name: String,
    pub items: Vec<String>,
}

pub fn gid(key: &str) -> Option<u32> {
    key.strip_prefix("group:")?.parse().ok()
}

// what a dock held in the other mode: with everything in docks, or with some of it on the desktop
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Away {
    tabs: Vec<Tab>,
    groups: Vec<Group>,
    tab: usize,
}

// what belongs to one dock
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Dk {
    // stays the same whatever else changes
    pub id: u64,
    // where it is, in pixels of the whole desktop; None until it was placed once
    pub pos: Option<(f32, f32)>,
    // how much it shows, in icons, so another icon size keeps the rows and columns
    pub cols: f32,
    pub rows: f32,
    // edges it's stuck to: 1 left, 2 top, 4 right, 8 bottom
    pub stick: u8,
    // where it was before it had to be at an edge, until it's moved there; and a place it still has to go back to
    pub was: Option<(f32, f32)>,
    #[serde(skip)]
    pub back: Option<(f32, f32)>,
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub groups: Vec<Group>,
    pub title: String,
    pub title_on: bool,
    pub tabs_on: bool,
    pub tabs_hide: bool,
    pub fit: bool,
    // from its own menu, when it's not as the settings have it for all docks
    pub labels: Option<bool>,
    pub line: Option<bool>,
    pub locked: Option<bool>,
    pub hover: Option<bool>,
    // it's one small button until it's opened: floating, extending from an edge, or an island; its size, and its middle in pixels
    pub mini: bool,
    pub mini_mode: usize,
    pub mini_size: f32,
    // the icons on the button: as many as fit, 2 by 2, or 3 by 3
    pub mini_grid: usize,
    // the island along the edge and away from it, 0 for as big as its icons need
    pub isle_w: f32,
    pub isle_h: f32,
    // the same for an extension, its corners, and the curves it runs into the edge of the screen in
    pub ext_w: f32,
    pub ext_h: f32,
    pub ext_round: Option<f32>,
    pub ext_curve: Option<f32>,
    pub ext_deep: Option<f32>,
    pub mini_at: Option<(f32, f32)>,
    pub away: Option<Away>,
}

impl Default for Dk {
    fn default() -> Self {
        Self {
            id: 0,
            pos: None,
            cols: 0.0,
            rows: 0.0,
            stick: 0,
            was: None,
            back: None,
            tabs: vec![Tab { name: "Main".into(), items: vec![] }],
            tab: 0,
            groups: vec![],
            title: "Desktop".into(),
            title_on: false,
            tabs_on: false,
            tabs_hide: false,
            fit: false,
            labels: None,
            line: None,
            locked: None,
            hover: None,
            mini: false,
            mini_mode: 0,
            mini_size: 0.0,
            mini_grid: 0,
            isle_w: 0.0,
            isle_h: 0.0,
            ext_w: 0.0,
            ext_h: 0.0,
            ext_round: None,
            ext_curve: None,
            ext_deep: None,
            mini_at: None,
            away: None,
        }
    }
}

impl Dk {
    pub fn group(&self, key: &str) -> Option<&Group> {
        let i = gid(key)?;
        self.groups.iter().find(|g| g.id == i)
    }
    pub fn group_mut(&mut self, key: &str) -> Option<&mut Group> {
        let i = gid(key)?;
        self.groups.iter_mut().find(|g| g.id == i)
    }
    // the group an icon is in
    pub fn home(&self, key: &str) -> Option<String> {
        self.groups.iter().find(|g| g.items.iter().any(|k| k == key)).map(|g| format!("group:{}", g.id))
    }
    pub fn has(&self, key: &str) -> bool {
        self.tabs.iter().any(|t| t.items.iter().any(|k| k == key)) || self.home(key).is_some()
    }
    // every list an icon can be in
    pub fn lists(&mut self) -> impl Iterator<Item = &mut Vec<String>> {
        self.tabs.iter_mut().map(|t| &mut t.items).chain(self.groups.iter_mut().map(|g| &mut g.items))
    }
    pub fn drop(&mut self, key: &str) {
        if let Some(i) = gid(key) {
            self.groups.retain(|g| g.id != i);
        }
        self.lists().for_each(|l| l.retain(|k| k != key));
    }
    // each icon in it, also the ones in groups
    pub fn all(&self) -> impl Iterator<Item = &String> {
        self.tabs.iter().flat_map(|t| &t.items).filter(|k| gid(k).is_none()).chain(self.groups.iter().flat_map(|g| &g.items))
    }
    // a group with one icon left is just that icon again
    pub fn tidy(&mut self) {
        while let Some(i) = self.groups.iter().position(|g| g.items.len() < 2) {
            let g = self.groups.remove(i);
            let key = format!("group:{}", g.id);
            for t in &mut self.tabs {
                if let Some(at) = t.items.iter().position(|k| *k == key) {
                    t.items.splice(at..at + 1, g.items.clone());
                }
            }
        }
    }
    // puts it before or after another one, wherever that is
    pub fn beside(&mut self, key: &str, there: &str, after: bool) {
        self.tabs.iter_mut().for_each(|t| t.items.retain(|k| k != key));
        for t in &mut self.tabs {
            if let Some(i) = t.items.iter().position(|k| k == there) {
                t.items.insert(i + after as usize, key.into());
                return;
            }
        }
        let t = self.tab.min(self.tabs.len() - 1);
        self.tabs[t].items.push(key.into());
    }
}

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Prof {
    pub name: String,
    pub set: Value,
}

// what a profile keeps
const STYLE: [&str; 22] = [
    "icon",
    "gap",
    "pad",
    "radius",
    "shadow",
    "margin",
    "labels",
    "mode",
    "looks",
    "acc_on",
    "acc_from",
    "acc",
    "kind",
    "name_size",
    "name_x",
    "name_back",
    "name_round",
    "name_row",
    "name_low",
    "name_near",
    "name_edge",
    "tab_k",
];

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Cfg {
    // the dock in use right now; its place in the list holds nothing meanwhile
    #[serde(skip)]
    pub d: Dk,
    #[serde(skip)]
    pub at: usize,
    pub docks: Vec<Dk>,
    // icons stay on the desktop, except the ones that were put into a dock
    pub desk: bool,
    // those, hidden from the desktop
    pub tucked: Vec<String>,
    // where each of them was there, by its path in small letters
    pub spots: BTreeMap<String, (i32, i32)>,
    pub profs: Vec<Prof>,

    pub labels: bool,
    // sideways scrolling: always, or with just one row
    pub side: bool,
    pub side_one: bool,
    pub tips: bool,
    pub single: bool,
    pub icon: f32,
    pub gap: f32,
    pub pad: f32,
    pub radius: f32,
    pub shadow: f32,
    pub sizing: bool,
    pub size_snap: bool,
    pub edge_snap: bool,
    // when that was turned on, in seconds
    pub edge_at: u64,
    pub margin: f32,
    // docks line up with a grid while they're moved, that many squares across the screen
    pub grid_on: bool,
    pub grid_n: f32,
    pub locked: bool,
    // minidocks open when the mouse comes, and close when it leaves
    pub mini_hover: bool,
    // how fast they open and close, and how long the mouse has to be there or gone before, in seconds
    pub mini_in: f32,
    pub mini_out: f32,
    pub mini_soon: f32,
    pub mini_late: f32,
    // the small icons on a closed one can be clicked
    pub mini_click: bool,
    // an open one hangs from the edge of the screen too, when its button does
    pub ext_open: bool,
    // a closed island or extension is as long as its dock
    pub mini_match: bool,

    pub mode: usize,
    pub looks: [Look; 3],

    pub acc_on: bool,
    // the wallpaper, Windows or its own
    pub acc_from: usize,
    pub acc: u32,

    // less shows through the settings, menus and popups, and through the task manager, than through the docks
    pub plain: bool,
    pub plain_tasks: bool,

    pub key: String,
    pub key_mod: u32,
    pub key_vk: u32,
    pub auto: bool,
    // looks for updates by itself, and the version it has told about
    pub updates: bool,
    pub told: String,
    // the version that ran last, to show what's new after an update
    pub seen: String,
    // shaking a dock makes its icons fall
    pub shake: bool,
    pub intro: bool,
    // which animation it comes in with
    pub kind: usize,
    pub delay: f32,
    pub speed: f32,
    pub own_tasks: bool,
    // out of the menus of a right-click, as "dock/New Tab", and settings that are in the one of a dock
    pub menu_hide: Vec<String>,
    pub menu_more: Vec<String>,
    // the task manager is left open on the desktop: there or not, and where
    pub tasks_on: bool,
    pub tasks_at: Option<[i32; 4]>,
    // a whole window, or a small one that opens into it: floating, or an island at an edge; and where those two are
    pub tasks_mode: usize,
    pub tasks_mini: [Option<[i32; 4]>; 2],
    pub tasks_was: Option<(i32, i32)>,
    #[serde(skip)]
    pub tasks_back: Option<(i32, i32)>,

    // the name of a dock: from 0 at the left edge to 1 at the right one; and 0 on the background, 1 on nothing, 2 on a piece of its own
    pub name_size: f32,
    pub name_x: f32,
    pub name_back: usize,
    pub name_round: f32,
    // beside the tabs instead of above them; and below the icons, for a minidock that opens from the top edge
    pub name_row: bool,
    pub name_low: bool,
    // the space on the side of the icons, and on the other
    pub name_near: f32,
    pub name_edge: f32,
    // how big the tabs are
    pub tab_k: f32,
}

impl Default for Cfg {
    fn default() -> Self {
        Self {
            d: Dk::default(),
            at: 0,
            docks: vec![Dk::default()],
            desk: false,
            tucked: vec![],
            spots: BTreeMap::new(),
            profs: vec![],
            labels: true,
            side: false,
            side_one: true,
            tips: true,
            single: true,
            icon: 48.0,
            gap: 18.0,
            pad: 10.0,
            radius: 7.0,
            shadow: 0.0,
            sizing: true,
            size_snap: true,
            edge_snap: false,
            edge_at: 0,
            margin: 14.0,
            grid_on: false,
            grid_n: 24.0,
            locked: false,
            mini_hover: false,
            mini_in: 1.0,
            mini_out: 1.0,
            mini_soon: 0.1,
            mini_late: 0.35,
            mini_click: false,
            ext_open: true,
            mini_match: false,
            mode: SOLID,
            looks: [look(SOLID), look(ACRYLIC), look(GLASS)],
            acc_on: false,
            acc_from: 0,
            acc: 0x4c8dff,
            plain: false,
            plain_tasks: false,
            key: String::new(),
            key_mod: 0,
            key_vk: 0,
            auto: true,
            updates: true,
            told: String::new(),
            seen: String::new(),
            shake: true,
            intro: true,
            kind: 0,
            delay: 3.0,
            speed: 1.0,
            own_tasks: true,
            menu_hide: vec![],
            menu_more: vec![],
            tasks_on: false,
            tasks_at: None,
            tasks_mode: 0,
            tasks_mini: [None; 2],
            tasks_was: None,
            tasks_back: None,
            name_size: 14.0,
            name_x: 0.5,
            name_back: 0,
            name_round: 10.0,
            name_row: false,
            name_low: false,
            name_near: 9.0,
            name_edge: 9.0,
            tab_k: 1.0,
        }
    }
}

pub fn dir() -> PathBuf {
    let d = std::env::var("DOCKDESK_DIR").map_or_else(|_| PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("DockDesk"), PathBuf::from);
    if !d.exists() {
        let _ = std::fs::create_dir_all(&d);
    }
    d
}

// from the time there was one dock, with a second order for when tabs were off
fn older(v: &Value) -> Option<(Dk, bool)> {
    if v.get("docks").is_some() || v.get("tabs").is_none() {
        return None;
    }
    let mut d: Dk = serde_json::from_value(v.clone()).ok()?;
    if !d.tabs_on {
        let order: Vec<String> = v.get("order").and_then(|o| serde_json::from_value(o.clone()).ok()).unwrap_or_default();
        for t in &mut d.tabs {
            t.items.sort_by_key(|k| order.iter().position(|o| o == k).unwrap_or(usize::MAX));
        }
    }
    Some((d, true))
}

// the name had three places before it had a slider
fn placed(v: &mut Value) {
    let Some(s) = v.get("name_side").and_then(Value::as_u64).filter(|_| v.get("name_x").is_none()) else { return };
    // beside a background it kept clear of the corners
    let e = if v.get("name_back").and_then(Value::as_u64) == Some(0) { 0.0 } else { 0.08 };
    v["name_x"] = [e, 0.5, 1.0 - e][s.min(2) as usize].into();
}

// the accent was either Windows' or its own; who had chosen one keeps it
fn sourced(v: &mut Value) {
    let is = |k: &str| v.get(k).and_then(Value::as_bool);
    if v.get("acc_from").is_none() && is("acc_on") == Some(true) && is("acc_win") == Some(false) {
        v["acc_from"] = 2.into();
    }
}

// what undo leaves alone: what isn't about how things look or where they are
const APART: [&str; 15] =
    ["spots", "auto", "updates", "key", "key_mod", "key_vk", "told", "seen", "own_tasks", "tasks_on", "tasks_at", "tasks_mini", "tasks_was", "tucked", "edge_at"];

// a number no other dock has
pub fn fresh() -> u64 {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let last = LAST.fetch_max(now, std::sync::atomic::Ordering::Relaxed);
    if last < now {
        now
    } else {
        LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
    }
}

// is there nothing between two pictures of the settings that anybody would want to undo
pub fn alike(a: &Value, b: &Value) -> bool {
    let bare = |v: &Value| {
        let mut v = v.clone();
        for d in v.get_mut("docks").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            d.remove("tab");
            // an open one is wherever its button wants it
            if d.get("mini") == Some(&Value::Bool(true)) {
                d.remove("pos");
                d.remove("stick");
            }
        }
        v
    };
    bare(a) == bare(b)
}

// how long docks still go back to where they were before they had to be at the edges, in seconds
const LONG: u64 = 30 * 60;

impl Cfg {
    pub fn load() -> Self {
        let p = dir().join("config.json");
        let mut v: Option<Value> = std::fs::read(&p).ok().and_then(|b| {
            serde_json::from_slice(&b)
                // keep a broken file around instead of writing over it
                .map_err(|_| std::fs::copy(&p, dir().join("config.broken.json")))
                .ok()
        });
        if let Some(v) = &mut v {
            let old = |v: &mut Value| {
                placed(v);
                sourced(v);
            };
            old(v);
            v.get_mut("profs").and_then(Value::as_array_mut).into_iter().flatten().filter_map(|p| p.get_mut("set")).for_each(old);
        }
        let mut c: Self = v.as_ref().and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        if let Some((d, _)) = v.as_ref().and_then(older) {
            c.docks = vec![d];
            c.looks[GLASS].line = false;
        }
        // it was one switch for both
        if v.as_ref().is_some_and(|v| v.get("plain_tasks").is_none()) {
            c.plain_tasks = c.plain;
        }
        if c.docks.is_empty() {
            c.docks.push(Dk::default());
        }
        for d in &mut c.docks {
            if d.tabs.is_empty() {
                d.tabs = Dk::default().tabs;
            }
            d.tab = d.tab.min(d.tabs.len() - 1);
            d.mini_mode = d.mini_mode.min(2);
            d.mini_grid = d.mini_grid.min(2);
        }
        for i in 0..c.docks.len() {
            if c.docks[i].id == 0 || c.docks[..i].iter().any(|d| d.id == c.docks[i].id) {
                c.docks[i].id = fresh();
            }
        }
        c.mode = c.mode.min(2);
        c.at = 0;
        c.d = std::mem::take(&mut c.docks[0]);
        c
    }
    pub fn all(&mut self) -> impl Iterator<Item = &mut Dk> {
        self.docks.iter_mut().chain([&mut self.d])
    }
    // what was switched in the settings goes for every dock, the rest stays as each one has it
    pub fn share(&mut self, was: &Dk) {
        let d = self.d.clone();
        for o in &mut self.docks {
            for (o, new, old) in [
                (&mut o.title_on, d.title_on, was.title_on),
                (&mut o.tabs_on, d.tabs_on, was.tabs_on),
                (&mut o.tabs_hide, d.tabs_hide, was.tabs_hide),
                (&mut o.fit, d.fit, was.fit),
            ] {
                if new != old {
                    *o = new;
                }
            }
        }
    }
    pub fn labels(&self) -> bool {
        self.d.labels.unwrap_or(self.labels)
    }
    pub fn line(&self) -> bool {
        self.d.line.unwrap_or(self.look().line)
    }
    pub fn locked(&self) -> bool {
        self.d.locked.unwrap_or(self.locked)
    }
    pub fn hover(&self) -> bool {
        self.d.hover.unwrap_or(self.mini_hover)
    }
    // docks were just told to be at the edges only, or that they're free again
    pub fn edges(&mut self) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (on, soon) = (self.edge_snap, now.saturating_sub(self.edge_at) < LONG);
        for d in self.all() {
            if on {
                (d.was, d.back) = (d.pos, None);
            } else {
                (d.stick, d.back) = (0, d.was.take().filter(|_| soon));
            }
        }
        if on {
            (self.edge_at, self.tasks_back) = (now, None);
            self.tasks_was = self.tasks_at.map(|a| (a[0], a[1]));
        } else if let Some((x, y)) = self.tasks_was.take().filter(|_| soon) {
            self.tasks_back = Some((x, y));
            if let Some(a) = &mut self.tasks_at {
                (a[0], a[1]) = (x, y);
            }
        }
    }
    // makes another dock the one that's read and changed
    pub fn turn(&mut self, i: usize) {
        if i != self.at && i < self.docks.len() {
            std::mem::swap(&mut self.d, &mut self.docks[self.at]);
            std::mem::swap(&mut self.d, &mut self.docks[i]);
            self.at = i;
        }
    }
    pub fn dock(&self, i: usize) -> &Dk {
        if i == self.at {
            &self.d
        } else {
            &self.docks[i]
        }
    }
    // to the other mode and what the docks held in it
    pub fn flip(&mut self) {
        let d = std::mem::take(&mut self.d);
        self.docks[self.at] = d;
        for d in &mut self.docks {
            let new = d.away.take().unwrap_or_else(|| Away { tabs: d.tabs.iter().map(|t| Tab { items: vec![], ..t.clone() }).collect(), groups: vec![], tab: 0 });
            let was = Away { tabs: std::mem::replace(&mut d.tabs, new.tabs), groups: std::mem::replace(&mut d.groups, new.groups), tab: d.tab };
            d.tab = new.tab;
            d.away = Some(was);
        }
        self.d = std::mem::take(&mut self.docks[self.at]);
    }
    pub fn save(&self) {
        let mut c = self.clone();
        c.docks[self.at] = self.d.clone();
        let (p, t) = (dir().join("config.json"), dir().join("config.tmp"));
        if std::fs::write(&t, serde_json::to_vec_pretty(&c).unwrap()).is_ok() {
            let _ = std::fs::rename(t, p);
        }
    }
    // a picture of it for undo, and one put back
    pub fn snap(&self) -> Value {
        let mut c = self.clone();
        c.docks[self.at] = self.d.clone();
        let mut v = serde_json::to_value(&c).unwrap_or_default();
        if let Some(v) = v.as_object_mut() {
            APART.iter().for_each(|k| drop(v.remove(*k)));
        }
        v
    }
    pub fn unsnap(&self, old: &Value) -> Option<Self> {
        let mut v = serde_json::to_value(self).ok()?;
        for (k, x) in old.as_object()? {
            v[k] = x.clone();
        }
        let mut c: Self = serde_json::from_value(v).ok()?;
        c.d = std::mem::take(c.docks.first_mut()?);
        c.at = 0;
        Some(c)
    }
    pub fn style(&self) -> Value {
        let v = serde_json::to_value(self).unwrap_or_default();
        Value::Object(STYLE.iter().filter_map(|k| Some((k.to_string(), v.get(*k)?.clone()))).collect())
    }
    pub fn wear(&mut self, set: &Value) {
        let mut v = serde_json::to_value(&*self).unwrap_or_default();
        for (k, x) in set.as_object().into_iter().flatten().filter(|x| STYLE.contains(&x.0.as_str())) {
            v[k] = x.clone();
        }
        if let Ok(mut n) = serde_json::from_value::<Self>(v) {
            (n.d, n.docks, n.at) = (std::mem::take(&mut self.d), std::mem::take(&mut self.docks), self.at);
            n.mode = n.mode.min(2);
            n.all().for_each(|d| (d.labels, d.line) = (None, None));
            *self = n;
        }
    }
    pub fn wears(&self, set: &Value) -> bool {
        let mut c = Self { d: Dk::default(), docks: vec![], profs: vec![], ..self.clone() };
        c.wear(set);
        // the other backgrounds may be set up differently, nobody sees those
        for i in (0..3).filter(|i| *i != self.mode) {
            c.looks[i] = self.looks[i].clone();
        }
        c.style() == self.style()
    }
    pub fn hue(&self) -> u32 {
        match self.acc_from {
            0 => crate::paper::get(2),
            1 => crate::desk::accent(),
            _ => self.acc,
        }
    }
    // the look with the secondary color on its outline
    pub fn dressed(&self) -> Look {
        let mut k = self.look().clone();
        if self.acc_on && !k.line_own {
            (k.line_own, k.line_c) = (true, self.hue());
            k.border = (k.border * 1.7).min(1.0);
        }
        k
    }
    // what everything but the docks wears; plain tells if it has to be easy to read, else it's all like the docks
    pub fn calm(&self) -> Self {
        self.clone()
    }
    pub fn calm_tasks(&self) -> Self {
        Self { plain: self.plain_tasks, ..self.clone() }
    }
    pub fn tasks_place(&self) -> Option<[i32; 4]> {
        match self.tasks_mode {
            0 => self.tasks_at,
            m => self.tasks_mini[m.min(2) - 1],
        }
    }
    // the corners of a window; with bigger ones its buttons would stick out
    pub fn bend(&self) -> f32 {
        if self.plain {
            8.0
        } else {
            self.radius.min(32.0)
        }
    }
    pub fn look(&self) -> &Look {
        &self.looks[self.mode]
    }
}
