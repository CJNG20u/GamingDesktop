//! The Windows Update page and its line in the sidebar.
use super::{pages::PAD, *};
use crate::updates::{Found, Msg};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Phase { #[default] Idle, Looking, Asking, Download { n: usize, of: usize, percent: u32 }, Install { n: usize, of: usize, percent: u32 }, Cancelling }

#[derive(Default)]
pub struct Updates {
    pub phase: Phase,
    pub found: Option<Vec<Found>>,
    pub picked: HashSet<String>,
    pub restart: bool,
    /// The last result, and whether it was a failure.
    note: Option<(String, bool)>,
    /// One press of "Update Windows" looks and installs; "Check again" only looks.
    start: bool,
    sure: bool,
}

impl Updates {
    pub fn busy(&self) -> bool { self.phase != Phase::Idle }

    /// Anything else was pressed: "Press again to restart" no longer counts.
    pub fn calm(&mut self) { self.sure = false }

    pub fn look(&mut self, start: bool) -> Vec<Effect> {
        if self.busy() { return vec![] }
        (self.phase, self.start, self.note, self.sure) = (Phase::Looking, start, None, false);
        vec![Effect::LookForUpdates]
    }

    pub fn install(&mut self) -> Vec<Effect> {
        let ids: Vec<String> = self.found.iter().flatten().filter(|f| !f.terms && self.picked.contains(&f.id)).map(|f| f.id.clone()).collect();
        if self.busy() || ids.is_empty() { return vec![] }
        (self.phase, self.note, self.sure) = (Phase::Asking, None, false);
        vec![Effect::InstallUpdates(ids)]
    }

    pub fn heard(&mut self, m: Msg) -> Vec<Effect> {
        match m {
            Msg::Found(f, restart) => {
                let known: HashSet<String> = self.found.iter().flatten().map(|f| f.id.clone()).collect();
                // what Windows would install by itself is chosen; drivers and previews wait for the person
                self.picked = f.iter().filter(|f| !f.terms && if known.contains(&f.id) { self.picked.contains(&f.id) } else { !f.optional }).map(|f| f.id.clone()).collect();
                let go = self.start && f.iter().any(|f| !f.optional && self.picked.contains(&f.id));
                (self.phase, self.found, self.restart, self.start) = (Phase::Idle, Some(f), restart, false);
                return if go { self.install() } else { vec![] };
            }
            Msg::Download { n, of, percent } => if self.phase != Phase::Cancelling { self.phase = Phase::Download { n, of, percent } },
            Msg::Install { n, of, percent } => self.phase = Phase::Install { n, of, percent },
            Msg::Done { installed, failed, restart } => {
                if let Some(f) = &mut self.found { f.retain(|f| !installed.contains(&f.id)) }
                self.picked.retain(|p| !installed.contains(p));
                self.restart |= restart;
                let n = installed.len();
                self.note = Some((match failed { 0 => format!("{n} update{} installed", if n == 1 { "" } else { "s" }), _ => format!("{n} installed, {failed} could not be installed") }, failed > 0));
                self.phase = Phase::Idle;
            }
            Msg::Failed(t) => (self.phase, self.note) = (Phase::Idle, Some((t, true))),
            Msg::Cancelled => (self.phase, self.note) = (Phase::Idle, Some(("Cancelled. Nothing was installed.".into(), false))),
        }
        vec![]
    }

    pub fn label(&self) -> String {
        match &self.phase {
            Phase::Idle if self.restart => "Restart to update".into(),
            Phase::Idle => "Update Windows".into(),
            Phase::Looking => "Checking…".into(),
            Phase::Asking => "Waiting for you…".into(),
            Phase::Download { percent, .. } => format!("Downloading {percent}%"),
            Phase::Install { percent, .. } => format!("Installing {percent}%"),
            Phase::Cancelling => "Cancelling…".into(),
        }
    }

    fn headline(&self) -> (String, String) {
        let count = |n: usize, of: usize| if of > 1 { format!("Update {} of {of}. ", n.clamp(1, of)) } else { String::new() };
        match (&self.phase, &self.note) {
            (Phase::Looking, _) => ("Checking for updates".into(), "This can take a minute.".into()),
            (Phase::Asking, _) => ("Waiting for your permission".into(), "Choose Yes in the Windows prompt to start.".into()),
            (Phase::Download { n: 0, .. }, _) => ("Preparing the download".into(), "Windows is getting the updates ready.".into()),
            (Phase::Download { n, of, percent }, _) => (format!("Downloading, {percent}%"), count(*n, *of) + "You can keep playing meanwhile."),
            (Phase::Install { n, of, percent }, _) => (format!("Installing, {percent}%"), count(*n, *of) + "Keep the PC turned on."),
            (Phase::Cancelling, _) => ("Cancelling".into(), "The download is being stopped.".into()),
            (_, Some((t, bad))) => (if *bad { "Not everything worked".into() } else { t.clone() }, if *bad { t.clone() } else if self.restart { "Restart to finish.".into() } else { String::new() }),
            _ if self.restart => ("Restart needed".into(), "Windows finishes earlier updates when the PC restarts.".into()),
            _ => match self.found.as_deref() {
                None => ("Windows Update".into(), "Check for updates and install them.".into()),
                Some([]) => ("Windows is up to date".into(), "Nothing is waiting to be installed.".into()),
                Some(f) if f.iter().all(|f| f.optional) => ("Windows is up to date".into(), "Only optional updates are left. Choose the ones you want.".into()),
                Some(f) => (format!("{} update{} available", f.len(), if f.len() == 1 { "" } else { "s" }), "Chosen updates are installed after you give permission.".into()),
            },
        }
    }
}

impl Ui {
    pub(super) fn updates_act(&mut self, a: UpdateAct) -> Vec<Effect> {
        let sure = std::mem::take(&mut self.updates.sure);
        match a {
            UpdateAct::Start => { self.go(Page::Updates); self.updates.look(true) }
            UpdateAct::Look => self.updates.look(false),
            UpdateAct::Pick(id) => { if !self.updates.busy() && !self.updates.picked.remove(&id) { self.updates.picked.insert(id); } vec![] }
            UpdateAct::Install => self.updates.install(),
            UpdateAct::Cancel => { if matches!(self.updates.phase, Phase::Download { .. }) { self.updates.phase = Phase::Cancelling; return vec![Effect::CancelUpdates] } vec![] }
            UpdateAct::Restart if self.updates.busy() => vec![],
            UpdateAct::Restart if sure => vec![Effect::Restart],
            UpdateAct::Restart => { self.updates.sure = true; vec![] }
            UpdateAct::Windows => vec![Effect::Launch { id: None, name: "Windows Update".into(), what: Launch::Open("ms-settings:windowsupdate".into()) }],
        }
    }

    pub(super) fn updates_page(&mut self, c: &Canvas, r: R, y: f32) -> f32 {
        self.head(c, r, y, "Windows Update");
        let w = (r.w - 2.0 * PAD).min(1100.0);
        let b = R::new(r.x + PAD, y + 100.0, w, 190.0);
        c.fill(b, 14.0, PANEL);
        c.line(b, 14.0, EDGE, 1.0);
        let (title, text) = self.updates.headline();
        c.text(&title, R::new(b.x + 28.0, b.y + 22.0, w - 56.0, 36.0), bold(24), TEXT, Align::Left);
        c.text(&text, R::new(b.x + 28.0, b.y + 60.0, w - 56.0, 24.0), regular(16), DIM, Align::Left);
        let (x, by) = (b.x + 28.0, b.y + 116.0);
        let act = Act::Update;
        match self.updates.phase.clone() {
            Phase::Idle => {
                let n = self.updates.picked.len();
                let mut x = x;
                if self.updates.restart {
                    let label = if self.updates.sure { "Press again to restart now" } else { "Restart now" };
                    x = self.button_at(c, x, by, 18, act(UpdateAct::Restart), Some('\u{e777}'), label, true);
                }
                if n > 0 { x = self.button_at(c, x, by, 18, act(UpdateAct::Install), Some('\u{e896}'), &format!("Install {n} update{}", if n == 1 { "" } else { "s" }), !self.updates.restart) }
                let first = self.updates.found.is_none();
                x = self.button_at(c, x, by, 18, act(UpdateAct::Look), Some('\u{e895}'), if first { "Check for updates" } else { "Check again" }, n == 0 && !self.updates.restart);
                self.button_at(c, x, by, 18, act(UpdateAct::Windows), Some('\u{e8a7}'), "Open Windows Settings", false);
            }
            p => {
                let line = R::new(x, b.y + 98.0, w - 56.0, 8.0);
                if let Phase::Download { percent, .. } | Phase::Install { percent, .. } = p {
                    c.fill(line, 4.0, WHITE.a(0.1));
                    c.fill(R { w: (line.w * percent as f32 / 100.0).max(8.0), ..line }, 4.0, ACCENT);
                }
                if matches!(p, Phase::Download { .. }) { self.button_at(c, x, by + 6.0, 18, act(UpdateAct::Cancel), Some('\u{e711}'), "Cancel", false); }
            }
        }
        let mut y = b.bottom() + 28.0;
        for f in self.updates.found.clone().unwrap_or_default() {
            let b = R::new(r.x + PAD, y, w, 72.0);
            let l = self.hit(b, 19, if f.terms { act(UpdateAct::Windows) } else { act(UpdateAct::Pick(f.id.clone())) });
            c.fill(b, 12.0, PANEL.to(RAISED, l.hot));
            c.line(b, 12.0, EDGE, 1.0);
            let mark = R::new(b.x + 22.0, b.y + 24.0, 24.0, 24.0);
            let on = self.updates.picked.contains(&f.id);
            c.fill(mark, 6.0, if on { ACCENT } else { WHITE.a(0.08) });
            if on { c.icon('\u{e73e}', mark, 14, WHITE) } else { c.line(mark, 6.0, WHITE.a(0.3), 1.0) }
            c.text(&f.title, R::new(b.x + 64.0, b.y + 13.0, w - 90.0, 24.0), semibold(16), TEXT, Align::Left);
            let kind = if f.terms { "Has licence terms to accept: install it from Windows Settings" } else if f.optional { "Optional" } else { "Recommended" };
            let size = if f.size > 0 { format!("   ·   up to {}", size_text(f.size)) } else { String::new() };
            c.text(&format!("{kind}{size}"), R::new(b.x + 64.0, b.y + 38.0, w - 90.0, 22.0), regular(14), DIM, Align::Left);
            self.ring(c, b, 12.0, &l);
            y += 82.0;
        }
        y
    }
}
