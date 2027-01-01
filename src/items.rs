// what can be in the menus of a right-click, and what of it is
use crate::cfg::Cfg;
use crate::menu::Entry;
use crate::{dock, Choice, Cmd, Flag};

pub const PLACES: [&str; 3] = ["dock", "icon", "tab"];
// what each of them has until it's taken out: the name, and what it's for where that isn't clear
pub const HAS: [&[(&str, &str)]; 3] = [
    &[
        ("Task Manager", ""),
        ("Add Items", "Apps, files or folders"),
        ("New Folder", ""),
        ("New Tab", ""),
        ("New Dock", ""),
        ("Rename Dock", ""),
        ("Remove Dock", "With more than one dock"),
        ("Refresh", ""),
        ("Undo", "While there's something to undo"),
        ("Redo", "While there's something to redo"),
        ("Lock", ""),
        ("Snap To Grid", ""),
        ("Minidock", ""),
        ("Minidock Style", "For a minidock"),
        ("Background", ""),
        ("Profiles", "With a profile of your own"),
        ("View", "Holds the next six"),
        ("Desktop Mode", ""),
        ("Name", ""),
        ("Tabs", ""),
        ("Icon Names", ""),
        ("Outline", ""),
        ("Fit All Items", "While sizes don't snap to icons"),
        ("Settings", "Also at the icon beside the clock"),
        ("Quit DockDesk", "Also at the icon beside the clock"),
    ],
    &[
        ("Open", ""),
        ("Empty Recycle Bin", ""),
        ("Run As Administrator", ""),
        ("Open File Location", ""),
        ("Copy Path", ""),
        ("Rename", ""),
        ("Move To Tab", ""),
        ("Move To Dock", ""),
        ("Put On Desktop", "In Desktop Mode"),
        ("Rename Group", ""),
        ("Ungroup", ""),
        ("Remove From Group", ""),
        ("Delete", ""),
        ("Properties", ""),
        ("Settings", ""),
        ("Quit DockDesk", ""),
    ],
    &[
        ("New Tab", ""),
        ("Rename Tab", ""),
        ("Move Left", ""),
        ("Move Right", ""),
        ("Delete Tab", ""),
        ("Hide Tabs", ""),
        ("Auto-Hide Tabs", ""),
        ("Settings", ""),
        ("Quit DockDesk", ""),
    ],
];

// switches and choices out of the settings, for the menu of a dock
pub enum What {
    On(Flag),
    One(Choice, &'static [&'static str]),
}
use What::{On, One};
pub const MORE: [(&str, &str, &[(&str, What)]); 4] = [
    (
        "Dock",
        "\u{E8A9}",
        &[
            ("Auto-Hide Tabs", On(Flag::TabsHide)),
            ("Name Beside Tabs", On(Flag::NameRow)),
            ("Name Below Icons", On(Flag::NameLow)),
            ("Name Background", One(Choice::NameBack, &["Full", "None", "Only The Name"])),
            ("Names On Hover", On(Flag::Tips)),
            ("Single-Click Open", On(Flag::Single)),
            ("Shake To Drop Icons", On(Flag::Shake)),
            ("Open On Hover", On(Flag::MiniHover)),
            ("Launch From Preview", On(Flag::MiniClick)),
            ("Extend When Open", On(Flag::ExtOpen)),
            ("Match Dock Length", On(Flag::MiniMatch)),
            ("Button Icons", One(Choice::MiniGrid, &["By Size", "2 x 2", "3 x 3"])),
        ],
    ),
    (
        "Size And Place",
        "\u{E9A6}",
        &[
            ("Resizing", On(Flag::Sizing)),
            ("Snap Size To Icons", On(Flag::SizeSnap)),
            ("Always Scroll Sideways", On(Flag::Side)),
            ("Sideways With One Row", On(Flag::SideOne)),
            ("Screen Edges Only", On(Flag::EdgeSnap)),
        ],
    ),
    (
        "Appearance",
        "\u{E790}",
        &[
            ("Light Follows Dock", On(Flag::Roam)),
            ("Custom Outline Color", On(Flag::LineOwn)),
            ("Accent Color", On(Flag::Accent)),
            ("Accent Color From", One(Choice::Accent, &crate::settings::HUES)),
            ("Easy To Read Settings", On(Flag::Plain)),
            ("Easy To Read Task Manager", On(Flag::PlainTasks)),
            ("Start Animation", On(Flag::Intro)),
            ("Animation", One(Choice::Intro, &dock::INTROS)),
        ],
    ),
    (
        "System",
        "\u{E770}",
        &[
            ("Start With Windows", On(Flag::Auto)),
            ("Auto-Check Updates", On(Flag::Updates)),
            ("Windows Task Manager", On(Flag::SysTasks)),
            ("Task Manager Style", One(Choice::Tasks, &crate::tasks::STYLES)),
        ],
    ),
];
// more than that get menus of their own, or it wouldn't fit on a screen
const MANY: usize = 5;

// some have another name for what's the other way around
fn known(t: &str) -> &str {
    match t {
        "Unlock" => "Lock",
        "Normal Dock" => "Minidock",
        "Remove" => "Put On Desktop",
        t => t,
    }
}

// takes out what isn't wanted, and the lines that are left over
pub fn trim(c: &Cfg, place: usize, m: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for mut e in m {
        let line = e.sep && out.last().is_none_or(|l| l.sep);
        if line || !e.sep && c.menu_hide.contains(&key(place, known(&e.label))) {
            continue;
        }
        if e.label == "View" {
            e.kids = trim(c, place, e.kids);
            if e.kids.is_empty() {
                continue;
            }
        }
        out.push(e);
    }
    if out.last().is_some_and(|l| l.sep) {
        out.pop();
    }
    out
}
pub fn key(place: usize, t: &str) -> String {
    format!("{}/{t}", PLACES[place])
}

pub fn more(c: &Cfg) -> Vec<Entry> {
    let entry = |(t, w): &(&str, What)| match w {
        On(f) => Entry::new(t, "", Cmd::Flag(*f)).flip(f.get(c)),
        One(p, l) => Entry::new(t, "", Cmd::Nothing).kids(l.iter().enumerate().map(|(i, n)| Entry::new(n, "", Cmd::Choose(*p, i)).one(p.get(c) == i)).collect()),
    };
    let all: Vec<_> = MORE.iter().map(|(n, i, l)| (n, i, l.iter().filter(|q| c.menu_more.iter().any(|m| m == q.0)).collect::<Vec<_>>())).collect();
    if all.iter().map(|q| q.2.len()).sum::<usize>() <= MANY {
        return all.iter().flat_map(|q| q.2.iter().map(|q| entry(q))).collect();
    }
    // only one sheet comes out of a menu, so there a choice is spelled out
    let flat = |q: &&(&'static str, What)| match &q.1 {
        On(_) => vec![entry(q)],
        One(p, l) => l.iter().enumerate().map(|(i, n)| Entry::new(&format!("{}: {n}", q.0), "", Cmd::Choose(*p, i)).one(p.get(c) == i)).collect(),
    };
    all.iter().filter(|q| !q.2.is_empty()).map(|(n, i, l)| Entry::new(n, i, Cmd::Nothing).kids(l.iter().flat_map(flat).collect())).collect()
}
