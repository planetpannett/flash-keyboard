//! The part shared by the window and the tray: the settings, and a background thread that talks
//! to the keyboard so the window never freezes.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ak820::macros::TextLayout;
use ak820::profile::{KeyColors, SleepTime, System};
use ak820::{actions, Connection, Error, Keyboard, Rgb};

use crate::picture;
use crate::store::*;

pub type Repaint = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Conn {
    Searching,
    Cable,
    Dongle,
    Bluetooth,
    None,
    Error(String),
}

impl Conn {
    pub fn text(&self) -> String {
        match self {
            Conn::Searching => "Looking for the keyboard…".into(),
            Conn::Cable => "Connected by USB cable".into(),
            Conn::Dongle => "Connected by 2.4G dongle".into(),
            Conn::Bluetooth => "On Bluetooth. Use the dongle or cable to change settings.".into(),
            Conn::None => "Keyboard not found".into(),
            Conn::Error(e) => e.clone(),
        }
    }
    pub fn ready(&self) -> bool {
        matches!(self, Conn::Cable | Conn::Dongle)
    }
}

/// What's happening right now.
#[derive(Clone)]
pub struct Live {
    pub conn: Conn,
    pub ajazz: bool,
    /// Name and progress (0..1) of a picture being sent.
    pub sending: Option<(String, f32)>,
    pub busy: bool,
    pub message: String,
    pub error: bool,
}

enum Job {
    Lights(Lights),
    Keys(KeySet),
    System(System),
    Picture(Picture),
    Clock,
    /// Ask the screen to show a page: 1 is the clock, 2 to 4 should be the picture slots.
    Page(u8),
    Profile(Box<Profile>, bool),
    Pending(Box<Pending>),
    Undo,
}

struct Inner {
    store: Store,
    cfg: Mutex<Config>,
    live: Mutex<Live>,
    tx: Mutex<Sender<Job>>,
    repaint: Repaint,
    demo: Option<Conn>,
    /// Counts changes to the settings or the state, for threads that wait for one.
    changes: Mutex<u64>,
    changed: Condvar,
    /// The change number that is on disk. Held while writing, so an older copy never lands last.
    saved: Mutex<u64>,
}

#[derive(Clone)]
pub struct Core(Arc<Inner>);

impl Core {
    /// `demo` pretends a keyboard is connected and sends nothing.
    pub fn start(store: Store, demo: Option<Conn>, repaint: Repaint) -> Core {
        let cfg = store.load();
        store.tidy_pictures(&cfg);
        let (tx, rx) = channel();
        let core = Core(Arc::new(Inner {
            store,
            cfg: Mutex::new(cfg),
            live: Mutex::new(Live {
                conn: demo.clone().unwrap_or(Conn::Searching),
                ajazz: false,
                sending: None,
                busy: false,
                message: String::new(),
                error: false,
            }),
            tx: Mutex::new(tx),
            repaint,
            demo,
            changes: Mutex::new(0),
            changed: Condvar::new(),
            saved: Mutex::new(0),
        }));
        let c = core.clone();
        std::thread::spawn(move || {
            let mut seen = 0;
            loop {
                seen = c.wait_for_change(seen, Duration::from_secs(3600));
                // Dragging a slider changes the settings many times a second: write them once.
                std::thread::sleep(Duration::from_millis(300));
                c.flush();
            }
        });
        let c = core.clone();
        std::thread::spawn(move || Worker { core: c, last_lights: None, clock_done: false, connected: Instant::now(), backup: Conn::None, searched: None, sleep_retry: None }.run(rx));
        core
    }

    pub fn store(&self) -> &Store {
        &self.0.store
    }
    pub fn demo(&self) -> bool {
        self.0.demo.is_some()
    }
    pub fn cfg(&self) -> MutexGuard<'_, Config> {
        self.0.cfg.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn live(&self) -> Live {
        self.live_mut().clone()
    }
    fn live_mut(&self) -> MutexGuard<'_, Live> {
        self.0.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn note_change(&self) {
        *self.0.changes.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.0.changed.notify_all();
    }

    /// Wait until something has changed since `seen` (or `most` has passed); returns the new number.
    pub fn wait_for_change(&self, seen: u64, most: Duration) -> u64 {
        let g = self.0.changes.lock().unwrap_or_else(|e| e.into_inner());
        *self.0.changed.wait_timeout_while(g, most, |n| *n == seen).unwrap_or_else(|e| e.into_inner()).0
    }

    /// Change the settings. They are written to disk a moment later, away from the window.
    pub fn edit<R>(&self, f: impl FnOnce(&mut Config) -> R) -> R {
        let r = f(&mut self.cfg());
        self.note_change();
        r
    }

    /// Write the settings now if they aren't on disk yet. Called before the app closes too.
    pub fn flush(&self) {
        let mut saved = self.0.saved.lock().unwrap_or_else(|e| e.into_inner());
        let now = *self.0.changes.lock().unwrap_or_else(|e| e.into_inner());
        if *saved == now {
            return;
        }
        let copy = self.cfg().clone();
        *saved = now;
        let r = self.0.store.save(&copy);
        drop(saved);
        if let Err(e) = r {
            self.say(format!("Couldn't save your settings: {e}"), true);
        }
    }

    pub fn say(&self, text: impl Into<String>, error: bool) {
        {
            let mut l = self.live_mut();
            l.message = text.into();
            l.error = error;
        }
        (self.0.repaint)();
    }

    fn job(&self, j: Job) {
        let _ = self.0.tx.lock().unwrap_or_else(|e| e.into_inner()).send(j);
    }

    // ---- things the window and the tray can ask for ----

    pub fn send_lighting(&self) {
        let l = self.cfg().lighting;
        self.job(Job::Lights(Lights::Effect(l)));
    }
    pub fn send_colours(&self) {
        let c = self.cfg();
        let (brightness, colours) = (c.lighting.brightness.max(1), c.colours.clone());
        drop(c);
        self.job(Job::Lights(Lights::Keys { brightness, colours }));
    }
    pub fn send_keys(&self) {
        let k = self.cfg().keys.clone();
        self.job(Job::Keys(k));
    }
    pub fn send_system(&self) {
        let s = self.cfg().system;
        self.job(Job::System(s));
    }
    pub fn send_picture(&self) {
        if let Some(p) = self.cfg().picture.clone() {
            self.job(Job::Picture(p));
        }
    }
    pub fn send_clock(&self) {
        self.job(Job::Clock);
    }
    /// Ask the screen to go back to the picture. Works on the related AK980; being tested here.
    pub fn show_picture(&self) {
        self.job(Job::Page(2));
    }
    pub fn send_pending(&self) {
        if let Some(p) = self.cfg().pending.clone() {
            self.job(Job::Pending(Box::new(p)));
        }
    }
    pub fn undo(&self) {
        self.job(Job::Undo);
    }

    /// Switch to a profile: the pages show it, and it is sent to the keyboard.
    pub fn use_profile(&self, name: &str) {
        let found = self.edit(|c| {
            let p = c.profiles.iter().find(|p| p.name == name).cloned()?;
            // Pressing Use on the profile already in use sends everything again.
            let again = c.active.as_deref() == Some(name);
            c.lighting = p.lighting;
            if let Some(v) = p.strength {
                c.colour_strength = v;
            }
            if let Some(v) = &p.colours {
                c.colours = v.clone();
            }
            if let Some(v) = &p.keys {
                c.keys = v.clone();
            }
            if let Some(v) = &p.picture {
                c.picture = Some(v.clone());
            }
            c.active = Some(p.name.clone());
            Some((p, again))
        });
        if let Some((p, again)) = found {
            self.job(Job::Profile(Box::new(p), again));
        }
    }
}

struct Worker {
    core: Core,
    /// When lighting was last sent, so dragging a slider makes one undo step.
    last_lights: Option<Instant>,
    clock_done: bool,
    connected: Instant,
    /// What the slower search last found, and when, for when Windows' list has no keyboard.
    backup: Conn,
    searched: Option<Instant>,
    /// Don't try the sleep timer again before this.
    sleep_retry: Option<Instant>,
}

/// Lighting changes this close together undo as one.
const SAME_CHANGE: Duration = Duration::from_secs(3);

impl Worker {
    fn run(mut self, rx: Receiver<Job>) {
        let mut ajazz_at: Option<Instant> = None;
        let mut probed: Option<Instant> = None;
        loop {
            // On Windows this is a glance at a list. Elsewhere it opens devices: do it less often.
            if cfg!(windows) || probed.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                probed = Some(Instant::now());
                self.probe();
            }
            self.sleep_timer();
            if ajazz_at.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) && crate::platform::app_window_visible() {
                ajazz_at = Some(Instant::now());
                let on = self.core.0.demo.is_none() && crate::platform::ajazz_running();
                let mut l = self.core.live_mut();
                if l.ajazz != on {
                    l.ajazz = on;
                    drop(l);
                    (self.core.0.repaint)();
                }
            }
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(first) => {
                    let mut jobs = vec![first];
                    jobs.extend(rx.try_iter());
                    for j in drop_stale(jobs) {
                        self.probe();
                        self.execute(j);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn probe(&mut self) {
        let conn = match &self.core.0.demo {
            Some(c) => c.clone(),
            None => match crate::platform::devices().map(|d| seen(&d)) {
                Some(c) if c != Conn::None => {
                    self.backup = Conn::None;
                    c
                }
                // Not in the list: make sure, now and then, by opening devices.
                listed => {
                    let every = Duration::from_secs(if listed.is_some() { 10 } else { 0 });
                    if self.searched.is_none_or(|t| t.elapsed() >= every) {
                        self.searched = Some(Instant::now());
                        self.backup = search();
                    }
                    self.backup.clone()
                }
            },
        };
        let ready = conn.ready();
        let changed = {
            let mut l = self.core.live_mut();
            let changed = l.conn != conn;
            l.conn = conn;
            changed
        };
        if changed {
            self.core.note_change();
            (self.core.0.repaint)();
        }
        if changed {
            self.connected = Instant::now();
        }
        // Leave the keyboard alone for its first few seconds, so it never gets in the way of typing.
        if ready && !self.clock_done && self.connected.elapsed() > Duration::from_secs(5) {
            self.clock_done = true;
            if self.core.cfg().clock_on_start {
                self.execute(Job::Clock);
            }
        }
    }

    /// Sleep times the keyboard doesn't have: a minute before the time is up, set its own timer
    /// to 1 minute, and put 30 back once the PC is in use again.
    fn sleep_timer(&mut self) {
        if self.core.0.demo.is_some() || self.sleep_retry.is_some_and(|t| Instant::now() < t) {
            return;
        }
        let (base, minutes, short) = {
            let c = self.core.cfg();
            (c.on_keyboard.system, c.app_sleep, c.sleep_shortened)
        };
        let Some(base) = base else { return };
        let conn = self.core.live().conn;
        let minutes = minutes.filter(|_| base.sleep == SleepTime::Min30 && conn == Conn::Dongle);
        let Some(shorten) = sleep_step(minutes, crate::platform::idle_secs(), short) else { return };
        if !conn.ready() {
            return;
        }
        let s = if shorten { System { sleep: SleepTime::Min1, ..base } } else { base };
        if self.send(Part::System(s)).is_ok() {
            self.core.edit(|c| c.sleep_shortened = shorten);
        } else {
            // Most likely asleep already: it takes the setting once a key wakes it.
            self.sleep_retry = Some(Instant::now() + Duration::from_secs(5));
        }
    }

    fn wired(&self) -> bool {
        self.core.live_mut().conn == Conn::Cable
    }

    fn execute(&mut self, job: Job) {
        self.core.live_mut().busy = true;
        (self.core.0.repaint)();
        let r = self.perform(job);
        {
            let mut l = self.core.live_mut();
            l.busy = false;
            l.sending = None;
        }
        match r {
            Ok(m) => self.core.say(m, false),
            Err(e) => self.core.say(e, true),
        }
    }

    fn perform(&mut self, job: Job) -> Result<String, String> {
        match job {
            Job::Lights(l) => {
                self.send(Part::Lights(l.clone()))?;
                let same = self.last_lights.is_some_and(|t| t.elapsed() < SAME_CHANGE) && matches!(l, Lights::Effect(_));
                self.last_lights = Some(Instant::now());
                self.record(vec![Part::Lights(l.clone())], !same);
                self.core.edit(|c| {
                    let p = c.profiles.iter().find(|p| Some(&p.name) == c.active.as_ref());
                    let same = |p: &Profile| p.colours.is_none() && Lights::Effect(p.lighting) == l && p.strength.is_none_or(|s| s == c.colour_strength);
                    if !p.is_some_and(same) {
                        c.active = None;
                    }
                });
                Ok("Lighting sent.".into())
            }
            Job::Keys(k) => {
                self.send(Part::Keys(k.clone()))?;
                self.record(vec![Part::Keys(k)], true);
                Ok("Keys and macros sent.".into())
            }
            Job::System(s) => {
                self.send(Part::System(s))?;
                self.record(vec![Part::System(s)], true);
                self.core.edit(|c| c.sleep_shortened = false);
                Ok("Keyboard settings sent.".into())
            }
            Job::Picture(p) => {
                self.send(Part::Picture(p.clone()))?;
                let m = format!("{} sent.", p.name);
                self.record(vec![Part::Picture(p)], true);
                self.core.edit(|c| c.active = None);
                Ok(m)
            }
            Job::Clock => {
                if self.core.0.demo.is_none() {
                    let kb = open()?;
                    kb.set_clock(&actions::now()).map_err(say_error)?;
                }
                Ok("Clock set. The keyboard's screen now shows the clock.".into())
            }
            Job::Page(n) => {
                if self.core.0.demo.is_none() {
                    open()?.set_clock_page(&actions::now(), n).map_err(say_error)?;
                }
                Ok("Asked the keyboard to show your picture. Did its screen change?".into())
            }
            Job::Profile(p, again) => self.profile(*p, again),
            Job::Pending(p) => {
                if !self.wired() {
                    return Err("Plug in the USB cable and move the switch on the keyboard to wired first.".into());
                }
                let mut done = Vec::new();
                if let Some(colours) = &p.colours {
                    let l = Part::Lights(Lights::Keys { brightness: p.brightness.max(1), colours: colours.clone() });
                    self.send(l.clone())?;
                    done.push(l);
                }
                if let Some(pic) = &p.picture {
                    let r = self.send(Part::Picture(pic.clone()));
                    if let Err(e) = r {
                        self.record(done, true);
                        return Err(e);
                    }
                    done.push(Part::Picture(pic.clone()));
                }
                self.record(done, true);
                self.core.edit(|c| c.pending = None);
                Ok(format!("{} finished sending.", p.profile))
            }
            Job::Undo => self.undo(),
        }
    }

    fn profile(&mut self, p: Profile, again: bool) -> Result<String, String> {
        let wired = self.wired();
        let on = self.core.cfg().on_keyboard.clone();
        let mut done = Vec::new();
        // A new profile replaces whatever was still waiting for the cable.
        self.core.edit(|c| c.pending = None);
        let result = (|| -> Result<Option<Pending>, String> {
            let lights = match &p.colours {
                Some(c) if wired => Lights::Keys { brightness: p.lighting.brightness.max(1), colours: c.clone() },
                _ => Lights::Effect(p.lighting),
            };
            self.send(Part::Lights(lights.clone()))?;
            done.push(Part::Lights(lights));
            if let Some(k) = &p.keys {
                if again || on.keys.as_ref() != Some(k) {
                    self.send(Part::Keys(k.clone()))?;
                    done.push(Part::Keys(k.clone()));
                }
            }
            // Don't spend minutes sending a picture that's already there.
            let picture = p.picture.clone().filter(|x| again || on.picture.as_ref() != Some(x));
            if wired {
                if let Some(pic) = picture {
                    self.send(Part::Picture(pic.clone()))?;
                    done.push(Part::Picture(pic));
                }
                return Ok(None);
            }
            Ok((picture.is_some() || p.colours.is_some()).then(|| Pending {
                profile: p.name.clone(),
                picture,
                colours: p.colours.clone(),
                brightness: p.lighting.brightness,
            }))
        })();
        self.record(done, true);
        let pending = result?;
        let waiting = pending.is_some();
        self.core.edit(|c| c.pending = pending);
        Ok(if waiting {
            format!("{}: lighting sent. The rest needs the USB cable.", p.name)
        } else {
            format!("Switched to {}.", p.name)
        })
    }

    fn undo(&mut self) -> Result<String, String> {
        let Some(step) = self.core.cfg().undo.last().cloned() else { return Err("There's nothing to undo.".into()) };
        let needs_cable = |p: &Part| matches!(p, Part::Picture(_) | Part::Lights(Lights::Keys { .. }));
        if !self.wired() && step.parts.iter().any(needs_cable) {
            return Err("Undoing this needs the USB cable. Plug it in and move the switch to wired.".into());
        }
        let before = self.core.cfg().colour_strength;
        if let Some(s) = step.strength {
            self.core.edit(|c| c.colour_strength = s);
        }
        for p in &step.parts {
            if let Err(e) = self.send(p.clone()) {
                self.core.edit(|c| c.colour_strength = before);
                return Err(e);
            }
        }
        self.last_lights = None;
        self.core.edit(|c| {
            c.undo.pop();
            c.active = None;
            if step.strength.is_some() {
                c.on_keyboard.strength = step.strength;
            }
            for p in &step.parts {
                c.on_keyboard.replace(p.clone());
                match p.clone() {
                    Part::Lights(Lights::Effect(l)) => c.lighting = l,
                    Part::Lights(Lights::Keys { colours, .. }) => c.colours = colours,
                    Part::Keys(k) => c.keys = k,
                    Part::System(s) => c.system = s,
                    Part::Picture(p) => c.picture = Some(p),
                }
            }
        });
        let names: Vec<_> = step.parts.iter().map(Part::label).collect();
        Ok(format!("Put back the previous {}.", names.join(" and ")))
    }

    /// Remember what was sent, and (if `undoable`) what it replaced.
    fn record(&self, sent: Vec<Part>, undoable: bool) {
        if sent.is_empty() {
            return;
        }
        self.core.edit(|c| {
            let strength = c.on_keyboard.strength;
            let lights = c.on_keyboard.lights.clone();
            let sent_lights = sent.iter().any(|p| matches!(p, Part::Lights(_)));
            let mut old: Vec<Part> = sent.into_iter().filter_map(|p| c.on_keyboard.replace(p)).collect();
            if sent_lights {
                c.on_keyboard.strength = Some(c.colour_strength);
                // The same lights at another strength still look different.
                if let (Some(l), true) = (lights, strength.is_some_and(|s| s != c.colour_strength)) {
                    if !old.iter().any(|p| matches!(p, Part::Lights(_))) {
                        old.push(Part::Lights(l));
                    }
                }
            }
            if undoable {
                c.push_undo(old, strength);
            }
        });
    }

    fn send(&self, part: Part) -> Result<(), String> {
        if let Part::Picture(p) = &part {
            return self.send_picture(p);
        }
        let (layout, strength) = {
            let c = self.core.cfg();
            (c.text.layout(), c.colour_strength)
        };
        let ready = Ready::build(&part, layout, strength)?;
        if self.core.0.demo.is_some() {
            std::thread::sleep(Duration::from_millis(60));
            return if matches!(ready, Ready::Colours(..)) && !self.wired() { Err(NEEDS_CABLE.into()) } else { Ok(()) };
        }
        let kb = open()?;
        match ready {
            Ready::Effect(l) => kb.set_lighting(&l),
            Ready::Colours(c) => {
                if kb.connection() != Connection::Wired {
                    return Err(NEEDS_CABLE.into());
                }
                actions::send_key_colors(&kb, &c)
            }
            Ready::Keys(k) => kb.set_keymaps(&k.normal, &k.fn_layer, &k.macros),
            Ready::System(s) => kb.set_system(&s),
        }
        .map_err(say_error)
    }

    fn send_picture(&self, p: &Picture) -> Result<(), String> {
        if !self.wired() {
            return Err(NEEDS_CABLE.into());
        }
        let show = |v: f32| {
            self.core.live_mut().sending = Some((p.name.clone(), v));
            (self.core.0.repaint)();
        };
        show(0.0);
        let d = picture::decode(&self.core.0.store.picture_path(&p.file), false)?;
        let blocks = picture::blocks(&d, p);
        drop(d);
        let start = Instant::now();
        if self.core.0.demo.is_some() {
            for i in 0..=40 {
                show(i as f32 / 40.0);
                std::thread::sleep(Duration::from_millis(80));
            }
            return Ok(());
        }
        open()?.upload_screen(&blocks, |i, n| show(i as f32 / n.max(1) as f32)).map_err(say_error)?;
        let rate = start.elapsed().as_secs_f32() / blocks.len().max(1) as f32;
        if (0.005..2.0).contains(&rate) {
            self.core.edit(|c| c.secs_per_block = rate);
        }
        Ok(())
    }
}

/// Look for the keyboard by opening devices. Slower, and asks each one for its name.
fn search() -> Conn {
    match Keyboard::open() {
        Ok(k) if k.connection() == Connection::Wired => Conn::Cable,
        Ok(_) => Conn::Dongle,
        Err(Error::NotFound(m)) if m.contains("Bluetooth") => Conn::Bluetooth,
        Err(Error::NotFound(_)) => Conn::None,
        Err(_) => Conn::Error("The keyboard is in use by another program.".into()),
    }
}

/// How the keyboard is connected, from the devices Windows lists.
fn seen(devices: &[(u16, u16)]) -> Conn {
    use ak820::protocol as p;
    let has = |v: u16, ids: &[u16]| devices.iter().any(|d| d.0 == v && ids.contains(&d.1));
    if has(p::VID, p::WIRED_PIDS) || has(p::EVISION_VID, &[p::AK820_PID]) {
        Conn::Cable
    } else if has(p::VID, &[p::RECEIVER_PID]) {
        Conn::Dongle
    } else if has(p::VID, &[p::BLUETOOTH_PID]) {
        Conn::Bluetooth
    } else {
        Conn::None
    }
}

/// What to do with the keyboard's own timer: `Some(true)` = shorten it, `Some(false)` = put it back.
fn sleep_step(minutes: Option<u8>, idle: u32, short: bool) -> Option<bool> {
    let due = minutes.is_some_and(|m| idle >= (m.max(2) as u32 - 1) * 60);
    (due != short).then_some(due)
}

/// Lighting changes pile up while something else is sending: only the newest matters.
fn drop_stale(jobs: Vec<Job>) -> Vec<Job> {
    let last = jobs.iter().rposition(|j| matches!(j, Job::Lights(Lights::Effect(_))));
    let mut i = 0;
    let mut jobs = jobs;
    jobs.retain(|j| {
        let keep = !matches!(j, Job::Lights(Lights::Effect(_))) || Some(i) == last;
        i += 1;
        keep
    });
    jobs
}

const NEEDS_CABLE: &str = "This needs the USB cable. Plug it in and move the switch on the keyboard to wired.";

/// A part checked and turned into what the keyboard code takes.
enum Ready {
    Effect(ak820::Lighting),
    Colours(KeyColors),
    Keys(ak820::profile::CompiledKeymap),
    System(ak820::protocol::SystemSettings),
}

impl Ready {
    fn build(part: &Part, layout: TextLayout, strength: u8) -> Result<Ready, String> {
        Ok(match part {
            Part::Lights(Lights::Effect(l)) => {
                let (brightness, dim) = split_brightness(l.brightness);
                Ready::Effect(ak820::Lighting { color: for_leds(l.color, strength, dim), brightness, ..*l })
            }
            Part::Lights(Lights::Keys { brightness, colours }) => {
                let (brightness, dim) = split_brightness(*brightness);
                let keys = colours.iter().map(|(k, c)| (k.clone(), for_leds(*c, strength, dim))).collect();
                let c = KeyColors { base: Rgb(0, 0, 0), brightness, keys };
                c.resolve().map_err(say_error)?;
                Ready::Colours(c)
            }
            Part::Keys(k) => Ready::Keys(k.keymap.compile_for(&k.macros, layout).map_err(say_error)?),
            Part::System(s) => Ready::System(s.settings().map_err(say_error)?),
            Part::Picture(_) => unreachable!("pictures are sent by send_picture"),
        })
    }
}

/// Screens show a value of 128 at about a fifth of full brightness; the keyboard's LEDs show it
/// at half. Sent unchanged, every mixed colour looks pale. `strength` (0 to 10) sets how far the
/// weaker parts of a colour are turned down: 2 matches a screen, more is deeper.
fn for_leds(c: Rgb, strength: u8, dim: f32) -> Rgb {
    let max = c.0.max(c.1).max(c.2);
    if max == 0 {
        return c;
    }
    let top = (max as f32 / 255.0).powf(2.2) * dim;
    let power = 1.0 + 0.6 * strength.min(10) as f32;
    let f = |v: u8| ((v as f32 / max as f32).powf(power) * top * 255.0).round() as u8;
    Rgb(f(c.0), f(c.1), f(c.2))
}

/// The keyboard has 5 brightness steps. The app has 10: odd ones use the step above with the
/// colour itself turned down.
fn split_brightness(b: u8) -> (u8, f32) {
    let step = b.min(10).div_ceil(2);
    (step, if b % 2 == 1 && b < 10 { (step as f32 - 0.5) / step as f32 } else { 1.0 })
}

fn open() -> Result<Keyboard, String> {
    Keyboard::open().map_err(say_error)
}

pub fn say_error(e: Error) -> String {
    match e {
        Error::NotFound(m) if m.contains("Bluetooth") => Conn::Bluetooth.text(),
        Error::NotFound(_) => "Keyboard not found. Plug in the dongle or the USB cable.".into(),
        Error::Hid(_) => "The keyboard didn't accept that. Close the Ajazz software and try again.".into(),
        Error::Transfer(m) if m.contains("receiver did not answer") => {
            "The dongle didn't answer. Press a key to wake the keyboard, then try again.".into()
        }
        e => {
            let s = e.to_string();
            let mut c = s.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::{full_config, temp_store};
    use ak820::lighting::{Lighting, Mode};

    fn demo(name: &str, conn: Conn) -> Core {
        let st = temp_store(name);
        let c = full_config(&st);
        st.save(&Config { undo: vec![], pending: None, on_keyboard: OnKeyboard::default(), text: TextChoice::Uk, ..c }).unwrap();
        Core::start(st, Some(conn), Arc::new(|| {}))
    }

    fn wait(c: &Core, want: &str) {
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(50));
            let l = c.live();
            if !l.busy && l.message.contains(want) {
                return;
            }
        }
        panic!("never saw '{want}', last: {}", c.live().message);
    }

    #[test]
    fn dongle_profile_waits_for_the_cable() {
        let c = demo("dongle", Conn::Dongle);
        c.use_profile("Gaming");
        wait(&c, "needs the USB cable");
        let cfg = c.cfg().clone();
        let p = cfg.pending.unwrap();
        assert!(p.picture.is_some() && p.colours.is_some());
        assert_eq!(cfg.active.as_deref(), Some("Gaming"));
        assert_eq!((cfg.colour_strength, cfg.on_keyboard.strength), (7, Some(7)), "the profile's own strength");
        // The light effect is used until then.
        assert!(matches!(cfg.on_keyboard.lights, Some(Lights::Effect(_))));
        assert!(cfg.on_keyboard.picture.is_none());
        c.send_pending();
        wait(&c, "Plug in the USB cable");
        assert!(c.cfg().pending.is_some());
    }

    #[test]
    fn cable_profile_sends_everything_once() {
        let c = demo("cable", Conn::Cable);
        c.use_profile("Gaming");
        wait(&c, "Switched to Gaming");
        let on = c.cfg().on_keyboard.clone();
        assert!(matches!(on.lights, Some(Lights::Keys { .. })));
        assert!(on.picture.is_some() && on.keys.is_some());
        assert!(c.cfg().pending.is_none());
        c.flush();
        assert_eq!(c.store().load().on_keyboard, on);
    }

    #[test]
    fn undo_puts_back_the_last_thing() {
        let c = demo("undo", Conn::Dongle);
        let set = |m| {
            c.edit(|x| x.lighting = Lighting::new(m));
            c.send_lighting();
        };
        set(Mode::Static);
        wait(&c, "Lighting sent");
        // Nothing is known about what was there before the first send.
        assert!(c.cfg().undo.is_empty());
        std::thread::sleep(SAME_CHANGE);
        c.say("", false);
        set(Mode::Ripples);
        wait(&c, "Lighting sent");
        assert_eq!(c.cfg().undo.len(), 1);
        c.undo();
        wait(&c, "Put back the previous lighting");
        assert_eq!(c.cfg().lighting.mode, Mode::Static);
        assert!(c.cfg().undo.is_empty());
        c.undo();
        wait(&c, "nothing to undo");
    }

    #[test]
    fn colours_are_corrected_for_the_leds() {
        for strength in 0..=10 {
            for c in [Rgb(0, 0, 0), Rgb(255, 255, 255), Rgb(255, 0, 0), Rgb(0, 255, 255)] {
                assert_eq!(for_leds(c, strength, 1.0), c, "pure colours stay as they are");
            }
        }
        let amber = |s| for_leds(Rgb(0xFF, 0xB2, 0x24), s, 1.0);
        assert_eq!(amber(0), Rgb(0xFF, 0xB2, 0x24), "0 sends what was picked");
        assert_eq!(amber(2), Rgb(255, 116, 3));
        assert!((0..10).all(|s| amber(s + 1).1 < amber(s).1), "every step is deeper");
        assert!(amber(10).1 > 10, "still amber-ish at the top");
    }

    #[test]
    fn connection_from_the_device_list() {
        let (mouse, cable, dongle) = ((0x046D, 0xC547), (0x0C45, 0x8009), (0x0C45, 0xFDFD));
        assert_eq!(seen(&[mouse]), Conn::None);
        assert_eq!(seen(&[mouse, dongle]), Conn::Dongle);
        assert_eq!(seen(&[dongle, mouse, cable]), Conn::Cable, "the cable wins");
        assert_eq!(seen(&[(0x0C45, ak820::protocol::BLUETOOTH_PID)]), Conn::Bluetooth);
        assert_eq!(seen(&[(0x1234, 0x8009)]), Conn::None, "another maker");
    }

    #[test]
    fn settings_are_written_soon_and_only_once() {
        let c = demo("flush", Conn::Dongle);
        for i in 0..50 {
            c.edit(|x| x.colour_strength = i % 10);
        }
        c.edit(|x| x.colour_strength = 6);
        assert_ne!(c.store().load().colour_strength, 6, "not on the caller's time");
        std::thread::sleep(Duration::from_millis(900));
        assert_eq!(c.store().load().colour_strength, 6);
        c.edit(|x| x.colour_strength = 1);
        c.flush();
        assert_eq!(c.store().load().colour_strength, 1, "straight away when closing");
    }

    #[test]
    fn undo_puts_the_strength_back() {
        let c = demo("strength", Conn::Dongle);
        let set = |v| {
            c.say("", false);
            c.edit(|x| x.colour_strength = v);
            c.send_lighting();
            wait(&c, "Lighting sent");
        };
        set(3);
        std::thread::sleep(SAME_CHANGE);
        set(9);
        assert_eq!(c.cfg().undo.len(), 1);
        c.undo();
        wait(&c, "Put back the previous lighting");
        assert_eq!(c.cfg().colour_strength, 3);
    }

    #[test]
    fn sleep_times_the_keyboard_lacks() {
        assert_eq!(sleep_step(Some(10), 8 * 60, false), None);
        assert_eq!(sleep_step(Some(10), 9 * 60, false), Some(true));
        assert_eq!(sleep_step(Some(10), 25 * 60, true), None, "only once");
        assert_eq!(sleep_step(Some(10), 0, true), Some(false), "in use again");
        assert_eq!(sleep_step(None, 9999, false), None);
        assert_eq!(sleep_step(None, 9999, true), Some(false), "changed to another time meanwhile");
    }

    #[test]
    fn ten_brightness_steps() {
        let steps: Vec<u8> = (0..=10).map(|b| split_brightness(b).0).collect();
        assert_eq!(steps, [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5]);
        let light = |b: u8| split_brightness(b).0 as f32 * split_brightness(b).1;
        assert!((0..10).all(|b| light(b + 1) > light(b)));
        let l = Lighting { color: Rgb(200, 0, 0), brightness: 7, ..Lighting::new(Mode::Static) };
        let Ok(Ready::Effect(sent)) = Ready::build(&Part::Lights(Lights::Effect(l)), TextLayout::Uk, 4) else { panic!() };
        assert_eq!((sent.brightness, sent.color), (4, for_leds(l.color, 4, 0.875)));
        let colours = [("w".to_string(), l.color)].into_iter().collect();
        let Ok(Ready::Colours(k)) = Ready::build(&Part::Lights(Lights::Keys { brightness: 7, colours }), TextLayout::Uk, 4) else { panic!() };
        assert_eq!((k.brightness, k.keys["w"]), (4, sent.color));
    }

    #[test]
    fn only_the_newest_lighting_is_sent() {
        let l = |m| Job::Lights(Lights::Effect(Lighting::new(m)));
        let v = drop_stale(vec![l(Mode::Static), Job::Clock, l(Mode::Off), l(Mode::Tilt)]);
        assert_eq!(v.len(), 2);
        assert!(matches!(&v[1], Job::Lights(Lights::Effect(x)) if x.mode == Mode::Tilt));
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    use crate::store::tests::{full_config, temp_store};

    #[test]
    #[ignore]
    fn cost_of_one_slider_step() {
        let st = temp_store("bench");
        let mut c = full_config(&st);
        let p = c.profiles[0].clone();
        for i in 0..20 {
            c.profiles.push(Profile { name: format!("P{i}"), colours: Some(crate::layout::LAYOUT.iter().map(|k| (k.0.to_string(), Rgb(1, 2, 3))).collect()), ..p.clone() });
        }
        st.save(&c).unwrap();
        let core = Core::start(st, Some(Conn::Dongle), Arc::new(|| {}));
        let mut v: Vec<f64> = (0..300)
            .map(|i| {
                let t = Instant::now();
                core.edit(|c| c.colour_strength = i as u8 % 10);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        v.sort_by(f64::total_cmp);
        println!("BENCH one slider step on the window's thread: median {:.3} ms, worst {:.3} ms", v[150], v[299]);
    }

    #[test]
    #[ignore]
    fn cost_of_one_preview_frame() {
        let pic = Picture { file: String::new(), name: String::new(), crop: Default::default(), speed: 1.0, long: Default::default(), start: 0 };
        let img = image::RgbaImage::from_fn(568, 320, |x, y| image::Rgba([x as u8, y as u8, 90, 255]));
        let t = Instant::now();
        for _ in 0..100 {
            std::hint::black_box(crate::picture::render(&img, &pic));
        }
        println!("BENCH one preview frame: {:.2} ms", t.elapsed().as_secs_f64() * 10.0);
    }

    #[test]
    #[ignore]
    fn cost_of_looking_for_the_keyboard() {
        let t = Instant::now();
        for _ in 0..20 {
            let _ = Keyboard::open();
        }
        println!("BENCH full search for the keyboard: {:.2} ms each", t.elapsed().as_secs_f64() * 1e3 / 20.0);
        let t = Instant::now();
        for _ in 0..2000 {
            std::hint::black_box(crate::platform::devices());
        }
        println!("BENCH asking Windows if devices changed: {:.4} ms each, answer {:?}", t.elapsed().as_secs_f64() * 1e3 / 2000.0, crate::platform::devices());
        assert_eq!(crate::platform::devices(), crate::platform::devices(), "steady while nothing changes");
    }
}
