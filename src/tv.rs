//! Console Remote Play's controller view (Hearth OS's approved board docs/mockups/controller-views/31-remote-play.png,
//! its checklist docs/mockups/checklists/controller-views.md there): Your Xbox, Stream, Data and Settings, drawn with
//! Hearth's shared kit (hearth_oss_kit_a::tv) so it looks like every other Hearth app's. On the desktop it switches on
//! by itself when a controller is used and back with the mouse, touch or keys; the Ally's Game Mode keeps its own
//! pages (ally.rs), and signing in, connecting and the stream keep theirs.

use crate::{desk, App, Dd, Load, Msg, Page};
use crate::pad::Button as AppB;
use crp::xhome::{self, Power};
use crp::{data, prefs};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use iced::widget::{column, container, Column, Space};
use iced::{Length, Task};
use serde_json::{json, Value};

const NAMES: [&str; 4] = ["Your Xbox", "Stream", "Data", "Settings"];
const QUALITY: [(&str, &str); 3] = [("auto", "Auto"), ("720p", "720p"), ("1080p", "1080p")];
const SAVER: [(&str, &str); 3] = [("off", "Off"), ("hotspot", "On a phone's hotspot"), ("always", "Always")];

/// The pages the controller view stands in for (signing in, connecting and the stream keep their own).
pub fn able(a: &App) -> bool {
    !a.ally && a.signed_in && matches!(a.page, Page::Consoles | Page::Settings | Page::Cloud | Page::SignedIn)
}

fn kit(b: AppB) -> P {
    match b {
        AppB::A => P::A,
        AppB::B => P::B,
        AppB::X => P::X,
        AppB::Y => P::Y,
        AppB::Lb => P::Lb,
        AppB::Rb => P::Rb,
        AppB::Up => P::Up,
        AppB::Down => P::Down,
        AppB::Left => P::Left,
        AppB::Right => P::Right,
        AppB::Menu => P::Menu,
        AppB::View => P::View,
    }
}

fn consoles(a: &App) -> Vec<xhome::Console> {
    match &a.consoles {
        Load::Ready(v) => v.clone(),
        _ => vec![],
    }
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => consoles(a).len(),
        1 => 5,
        2 => 4,
        _ => 3,
    }
}

/// A press while the controller view could show: the view comes (or stays) and takes it.
pub fn press(a: &mut App, b: AppB) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::TvToastOff);
        if matches!(a.consoles, Load::Idle) {
            first = Task::batch([first, crate::update(a, Msg::Refresh)]);
        }
    }
    if !a.look.on {
        return Task::batch([first, crate::on_pad(a, b)]);
    }
    let n = rows(a);
    let r = match tv::press(&mut a.look, kit(b), a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            if i == 3 && a.sounds.is_empty() {
                crate::work(crate::read_sounds, Msg::Sounds)
            } else {
                Task::none()
            }
        }
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

/// The next (or the one before) of `list` after `now`, as a setting's value.
fn next_of<T: PartialEq + Copy>(list: &[T], now: T, next: bool) -> T {
    let i = list.iter().position(|x| *x == now).unwrap_or(0);
    list[tv::turn(i, list.len(), next)]
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let next = b != P::Left;
    let change = matches!(b, P::A | P::Left | P::Right);
    let p = a.prefs.clone();
    match (a.tv_page, b) {
        (_, P::Y) => {
            let q = QUALITY.iter().map(|x| x.0).collect::<Vec<_>>();
            crate::update(a, Msg::Set("quality", json!(next_of(&q, p.quality.as_str(), true))))
        }
        (0, P::A) => match consoles(a).get(f) {
            Some(_) => crate::update(a, Msg::Stream(f)),
            None => crate::update(a, Msg::Refresh),
        },
        (0, P::X) => match consoles(a).get(f) {
            Some(c) if c.power != Power::On => crate::update(a, Msg::Wake(f)),
            _ => Task::none(),
        },
        (1, _) if change => match f {
            0 => {
                let q = QUALITY.iter().map(|x| x.0).collect::<Vec<_>>();
                crate::update(a, Msg::Set("quality", json!(next_of(&q, p.quality.as_str(), next))))
            }
            1 => crate::update(a, Msg::Set("showStats", json!(!p.show_stats))),
            2 => crate::update(a, Msg::Set("startFullScreen", json!(!p.full_screen))),
            3 => crate::update(a, Msg::Set("keepAwake", json!(!p.keep_awake))),
            _ => crate::update(a, Msg::Set("vibration", json!(!p.vibration))),
        },
        (2, _) if change => match f {
            0 => crate::update(a, Msg::Set("limitOn", json!(!p.limit_on))),
            1 => crate::update(a, Msg::Set("limitGb", json!(next_of(&prefs::LIMITS, p.limit_gb, next)))),
            2 => crate::update(a, Msg::Set("warnPct", json!(next_of(&prefs::WARNS, p.warn_pct, next)))),
            _ => {
                let s = SAVER.iter().map(|x| x.0).collect::<Vec<_>>();
                crate::update(a, Msg::Set("dataSaver", json!(next_of(&s, p.saver.as_str(), next))))
            }
        },
        (3, _) if change => match f {
            0 => {
                let v: Vec<Value> = desk::dd_choices(a, Dd::Sound).into_iter().map(|x| x.0).collect();
                if v.is_empty() {
                    return Task::none();
                }
                let now = desk::dd_now(a, Dd::Sound);
                let i = v.iter().position(|x| *x == now).unwrap_or(0);
                crate::update(a, Msg::Set("soundOutput", v[tv::turn(i, v.len(), next)].clone()))
            }
            1 if b == P::A => crate::update(a, Msg::Refresh),
            2 if b == P::A => crate::update(a, Msg::SignOut),
            _ => Task::none(),
        },
        (_, P::B) => {
            a.tv_page = 0;
            a.look.focus = 0;
            Task::none()
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn gb(b: u64) -> String {
    let g = b as f64 / 1e9;
    if g < 10.0 {
        format!("{g:.1} GB")
    } else {
        format!("{g:.0} GB")
    }
}

fn last_stream(a: &App, fit: Fit) -> E<'_, Msg> {
    let p = a.pal;
    let s = &a.stats;
    let mut c = Column::new().spacing(8.0).push(tv::label(&p, fit, "The last stream"));
    if s.height == 0 {
        c = c.push(tv::words(&p, fit, "No stream yet: its delay, picture and network show here after one."));
    } else {
        let (q, _) = s.quality();
        c = c
            .push(tv::line(&p, fit, false, "Delay", tv::value(&p, fit, format!("{} · {}", s.delay_ms.map(|d| format!("{d} ms")).unwrap_or_else(|| "—".into()), q.to_uppercase()))))
            .push(tv::line(&p, fit, false, "Picture", tv::value(&p, fit, format!("{}p · {} fps", s.height, s.fps))))
            .push(tv::line(&p, fit, false, "Network", tv::value(&p, fit, if a.net.name.is_empty() { a.net.words() } else { format!("{} · {}", a.net.words(), a.net.name) })));
    }
    tv::tile(&p, fit, false, c)
}

fn data_tile(a: &App, fit: Fit) -> E<'_, Msg> {
    let p = a.pal;
    let used = a.month_bytes();
    let pr = &a.prefs;
    let limit = pr.limit_gb as u64 * 1_000_000_000;
    let words = if pr.limit_on { format!("{} of your {} GB limit · counts on every network", gb(used), pr.limit_gb) } else { format!("{} this month · no limit", gb(used)) };
    let level = data::level(used, pr.limit_gb, pr.warn_pct);
    let frac = if pr.limit_on && limit > 0 { (used as f32 / limit as f32).min(1.0) } else { 0.0 };
    let mut c = column![tv::label(&p, fit, "Data this month"), tv::meter::<Msg>(&p, frac), tv::words(&p, fit, words)].spacing(8.0);
    if pr.limit_on && level != data::Level::Fine {
        c = c.push(tv::words(&p, fit, if level == data::Level::Limit { "The limit is reached: streaming asks first." } else { "Nearly at the limit." }));
    }
    c = c.push(tv::line(&p, fit, false, "Lower quality on phone data", tv::on_off::<Msg>(&p, pr.saver != "off")));
    tv::tile(&p, fit, false, c)
}

fn state_words(c: &xhome::Console) -> String {
    let power = match c.power {
        Power::On => "On · ready to play",
        Power::Sleeping => "Asleep · wakes in about 20 s",
        Power::Off => "Off · switch it on, or set its power to Sleep to wake it from here",
    };
    if c.remote_on {
        power.to_string()
    } else {
        format!("{power} · remote features are off on the Xbox")
    }
}

fn xbox_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.pal;
    let list = consoles(a);
    let f = a.look.focus.min(list.len().saturating_sub(1));
    let mut c = Column::new().spacing(10.0).push(tv::label(&p, fit, "Your Xbox"));
    let r = p.r(14.0);
    let banner = move |h: f32| -> E<'static, Msg> { container(Space::new()).width(Length::Fill).height(Length::Fixed(h)).style(hearth_ui::ui::boxed(rgb("#1d6b45"), r, None)).into() };
    match (&a.consoles, list.get(f)) {
        (_, Some(x)) => {
            let waking = a.waking.as_deref() == Some(x.id.as_str());
            let wake = if x.power == Power::On { "Already awake" } else if waking { "Waking…" } else { "Wake only" };
            c = c
                .push(banner(if fit.compact { 150.0 } else { 240.0 }))
                .push(tv::big(&p, fit, format!("{} · {}", xhome::model_words(&x.model), x.name)))
                .push(tv::words(&p, fit, state_words(x)))
                .push(tv::buttons(&p, fit, &[("A", if x.power == Power::On { "Play" } else { "Wake and play" }), ("X", wake)], Some(0)));
            if list.len() > 1 {
                c = c.push(tv::sep(&p, fit, "Your other consoles"));
                for (i, o) in list.iter().enumerate() {
                    c = c.push(tv::line2(&p, fit, i == f, format!("{} · {}", xhome::model_words(&o.model), o.name), state_words(o), tv::value(&p, fit, if i == f { "chosen" } else { "" })));
                }
            }
        }
        (Load::Failed(e), _) => c = c.push(tv::words(&p, fit, format!("Couldn't ask Xbox for your consoles: {e}. A tries again."))),
        (Load::Ready(_), None) => c = c.push(tv::words(&p, fit, "No Xbox on your account yet. Turn on Remote features on the Xbox (Settings › Devices & connections), then A looks again.")),
        _ => c = c.push(tv::words(&p, fit, "Looking for your Xbox…")),
    }
    let left = tv::tile(&p, fit, true, c);
    (tv::list(Column::new().push(left)), Some(tv::tiles(vec![last_stream(a, fit), data_tile(a, fit)])), vec![("A", "Play"), ("X", "Wake"), ("Y", "Quality")])
}

fn stream_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.pal;
    let pr = &a.prefs;
    let f = a.look.focus;
    let q = QUALITY.iter().find(|x| x.0 == pr.quality).map(|x| x.1).unwrap_or("Auto");
    let c = Column::new()
        .push(tv::label(&p, fit, "The stream"))
        .push(tv::line2(&p, fit, f == 0, "Quality", "Auto picks the best your network keeps up with", tv::choice(&p, fit, q)))
        .push(tv::line(&p, fit, f == 1, "Show stats", tv::on_off::<Msg>(&p, pr.show_stats)))
        .push(tv::line(&p, fit, f == 2, "Start full screen", tv::on_off::<Msg>(&p, pr.full_screen)))
        .push(tv::line(&p, fit, f == 3, "Keep the screen awake", tv::on_off::<Msg>(&p, pr.keep_awake)))
        .push(tv::line(&p, fit, f == 4, "Vibration", tv::on_off::<Msg>(&p, pr.vibration)));
    (tv::list(c), Some(tv::tiles(vec![last_stream(a, fit)])), vec![("A", "Change"), ("◀ ▶", "Change"), ("Y", "Quality")])
}

fn data_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.pal;
    let pr = &a.prefs;
    let f = a.look.focus;
    let saver = SAVER.iter().find(|x| x.0 == pr.saver).map(|x| x.1).unwrap_or("Off");
    let c = Column::new()
        .push(tv::label(&p, fit, "Data"))
        .push(tv::line2(&p, fit, f == 0, "Monthly data limit", "Counted on every network", tv::on_off::<Msg>(&p, pr.limit_on)))
        .push(tv::line(&p, fit, f == 1, "The limit", tv::choice(&p, fit, format!("{} GB", pr.limit_gb))))
        .push(tv::line(&p, fit, f == 2, "Warn me at", tv::choice(&p, fit, format!("{} %", pr.warn_pct))))
        .push(tv::line2(&p, fit, f == 3, "Lower quality on phone data", "Data saver: 720p and less data", tv::choice(&p, fit, saver)));
    (tv::list(c), Some(tv::tiles(vec![data_tile(a, fit)])), vec![("A", "Change"), ("◀ ▶", "Change"), ("Y", "Quality")])
}

fn settings_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.pal;
    let f = a.look.focus;
    let now = desk::dd_now(a, Dd::Sound);
    let sound = desk::dd_choices(a, Dd::Sound).into_iter().find(|x| x.0 == now).map(|x| x.1).unwrap_or_else(|| "This PC's speakers".into());
    let c = Column::new()
        .push(tv::label(&p, fit, "Settings"))
        .push(tv::line(&p, fit, f == 0, "Sound comes out of", tv::choice(&p, fit, sound)))
        .push(tv::line(&p, fit, f == 1, "Look for my consoles again", tv::value(&p, fit, "A")))
        .push(tv::line2(&p, fit, f == 2, "Sign out", format!("Signed in as {}", if a.gamertag.is_empty() { "your Xbox account" } else { a.gamertag.as_str() }), tv::value(&p, fit, "A")));
    let about = tv::tile(&p, fit, false, column![tv::label(&p, fit, "This app"), tv::words(&p, fit, format!("Console Remote Play {} · a Hearth Store app · {}", crate::VERSION, a.store_chip.0)), tv::words(&p, fit, "Not made by Microsoft. It streams your own Xbox, the way Greenlight does.")].spacing(8.0));
    (tv::list(c), Some(tv::tiles(vec![about])), vec![("A", "Choose"), ("◀ ▶", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.pal;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => stream_page(a, fit),
            2 => data_page(a, fit),
            3 => settings_page(a, fit),
            _ => xbox_page(a, fit),
        };
        Frame { mark: ("RP", rgb("#3fbf7f"), rgb("#1d6b45")), name: "Console Remote Play", sub: "Play your own Xbox from anywhere".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.note.clone().unwrap_or_default() }
    })
}
