use serde::{Deserialize, Serialize};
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
    // the rest is only for glass
    pub tint: f32,
    pub frost: f32,
    pub refract: f32,
    pub depth: f32,
    pub disp: f32,
    pub spec: f32,
    pub angle: f32,
}

impl Default for Look {
    fn default() -> Self {
        look(SOLID)
    }
}

pub fn look(mode: usize) -> Look {
    let l = Look {
        color: 0x1b1b1f,
        opacity: 1.0,
        blur: 30.0,
        sat: 1.0,
        bright: 1.0,
        border: 0.35,
        tint: 0.0,
        frost: 0.0,
        refract: 0.0,
        depth: 24.0,
        disp: 0.0,
        spec: 0.0,
        angle: 45.0,
    };
    match mode {
        ACRYLIC => Look { opacity: 0.6, blur: 40.0, sat: 1.35, ..l },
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

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Cfg {
    // where the dock is, in pixels of the whole desktop; None until it was placed once
    pub pos: Option<(f32, f32)>,
    // how much it shows, in icons, so another icon size keeps the rows and columns
    pub cols: f32,
    pub rows: f32,
    // edges it's stuck to: 1 left, 2 top, 4 right, 8 bottom
    pub stick: u8,
    pub order: Vec<String>,
    pub tabs: Vec<Tab>,
    pub tab: usize,

    pub title: String,
    pub title_on: bool,
    pub tabs_on: bool,
    pub labels: bool,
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
    pub margin: f32,
    pub locked: bool,

    pub mode: usize,
    pub looks: [Look; 3],

    pub acc_on: bool,
    pub acc_win: bool,
    pub acc: u32,

    pub key: String,
    pub key_mod: u32,
    pub key_vk: u32,
    pub auto: bool,
    pub intro: bool,
    pub delay: f32,
    pub speed: f32,
    pub own_tasks: bool,
}

impl Default for Cfg {
    fn default() -> Self {
        Self {
            pos: None,
            cols: 0.0,
            rows: 0.0,
            stick: 0,
            order: vec![],
            tabs: vec![Tab { name: "Main".into(), items: vec![] }],
            tab: 0,
            title: "Desktop".into(),
            title_on: false,
            tabs_on: false,
            labels: false,
            tips: true,
            single: true,
            icon: 48.0,
            gap: 18.0,
            pad: 10.0,
            radius: 22.0,
            shadow: 0.35,
            sizing: true,
            size_snap: true,
            edge_snap: false,
            margin: 14.0,
            locked: false,
            mode: SOLID,
            looks: [look(SOLID), look(ACRYLIC), look(GLASS)],
            acc_on: false,
            acc_win: true,
            acc: 0x4c8dff,
            key: String::new(),
            key_mod: 0,
            key_vk: 0,
            auto: true,
            intro: true,
            delay: 3.0,
            speed: 1.0,
            own_tasks: true,
        }
    }
}

pub fn dir() -> PathBuf {
    let d = std::env::var("NOOK_DIR").map_or_else(|_| PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Nook"), PathBuf::from);
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Cfg {
    pub fn load() -> Self {
        let p = dir().join("config.json");
        let mut c: Self = match std::fs::read(&p) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
                // keep a broken file around instead of writing over it
                let _ = std::fs::copy(&p, dir().join("config.broken.json"));
                Self::default()
            }),
            _ => Self::default(),
        };
        if c.tabs.is_empty() {
            c.tabs = Self::default().tabs;
        }
        c.tab = c.tab.min(c.tabs.len() - 1);
        c.mode = c.mode.min(2);
        c
    }
    pub fn save(&self) {
        let (p, t) = (dir().join("config.json"), dir().join("config.tmp"));
        if std::fs::write(&t, serde_json::to_vec_pretty(self).unwrap()).is_ok() {
            let _ = std::fs::rename(t, p);
        }
    }
    pub fn look(&self) -> &Look {
        &self.looks[self.mode]
    }
}
