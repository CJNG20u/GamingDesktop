//! Gaming Mode as the interface knows it: off, asking, on.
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
    pub fn on(&self) -> bool { matches!(self.state, State::On(..)) }
    /// Off, with nothing to tell about it.
    pub fn quiet(&self) -> bool { self.off() && self.note.is_none() }
    pub fn text(&self) -> String {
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
