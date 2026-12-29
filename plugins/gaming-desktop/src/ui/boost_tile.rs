//! The Gaming Mode switch below the speed test.
use super::*;
use crate::boost::Msg;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State { #[default] Off, Asking, Working, On(usize, usize), Ending }

#[derive(Default)]
pub struct Boost { state: State, note: Option<String> }

impl Boost {
    pub fn off(&self) -> bool { self.state == State::Off }
    /// The button of its page.
    pub fn button(&self) -> (char, String) {
        match self.state { State::Off => ('\u{e768}', "Start Gaming Mode".into()), State::On(..) => ('\u{e711}', "Turn off Gaming Mode".into()), _ => ('\u{e895}', self.text()) }
    }
    pub fn press(&mut self) -> Vec<Effect> {
        match self.state {
            State::Off => { *self = Boost { state: State::Asking, note: None }; vec![Effect::Boost(true)] }
            State::On(..) => { self.state = State::Ending; vec![Effect::Boost(false)] }
            State::Asking | State::Working | State::Ending => vec![],
        }
    }
    pub fn heard(&mut self, m: Msg) {
        match m {
            Msg::Working => self.state = State::Working,
            Msg::On { services, apps } => if self.state != State::Ending { self.state = State::On(services, apps) },
            Msg::Off(note) => (self.state, self.note) = (State::Off, note),
        }
    }
    fn text(&self) -> String {
        match (self.state, &self.note) {
            (State::Asking, _) => "Choose Yes in Windows".into(),
            (State::Working, _) => "Pausing services…".into(),
            (State::On(services, apps), _) => format!("{services} paused, {apps} slowed"),
            (State::Ending, _) => "Starting services…".into(),
            (State::Off, Some(n)) => n.clone(),
            (State::Off, None) => "Choose what to stop".into(),
        }
    }
}

impl Ui {
    pub(super) fn boost_tile(&mut self, c: &Canvas, b: R) {
        let l = self.hit(b, super::chrome::SEC, Act::Boost);
        let on = matches!(self.boost.state, State::On(..));
        c.fill(b, 10.0, PANEL.to(RAISED, l.hot));
        c.line(b, 10.0, if on { ACCENT.a(0.7) } else { EDGE }, 1.0);
        let (x, w) = (b.x + 12.0, b.w - 24.0 - 48.0);
        if b.h < 50.0 { c.text("Gaming Mode", R::new(x, b.y, w, b.h), semibold(14), TEXT, Align::Left) } else {
            c.text("Gaming Mode", R::new(x, b.y + 9.0, w, 20.0), semibold(14), TEXT, Align::Left);
            c.text(&self.boost.text(), R::new(x, b.y + 30.0, w, 18.0), regular(13), DIM, Align::Left);
        }
        self.switch(c, b.right() - 50.0, b.y + (b.h - 20.0) / 2.0, on);
        self.ring(c, b, 10.0, &l);
    }
}
