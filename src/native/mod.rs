// SPDX-License-Identifier: AGPL-3.0-or-later
//! The apps that come with the shell.
//!
//! An app describes what it shows as a [`View`] and answers to taps. `launcher/host.rs` lays that out, draws
//! only the parts that differ from before, and scrolls by moving a layer. Apps run inside the shell: opening
//! one costs no new process. Anything slow has to go through [`Cx::work`], which does it on a thread.

#[allow(unused_imports)]
use crate::draw::surface::Surface;
use crate::launcher::Change;
use crate::services::line::Line;
use std::ops::Range;
#[allow(unused_imports)]
use std::{any::Any, path::PathBuf, sync::Arc};

pub use pshell_kit::app::{
    Cell, Dialog, Done, End, Item, Look, Msg, Out, Pic, Row, Tile, View, WORK, write, write_private,
};

/// What an app of the shell has: an app's [`pshell_kit::app::Cx`], and the shell's own parts that only its
/// own apps such as Settings and Phone use.
pub struct Cx<'a> {
    pub kit: pshell_kit::app::Cx<'a>,
    pub line: &'a mut Line,
    pub sys: &'a crate::launcher::System,
    pub apps: &'a [crate::apps::App],
}
impl<'a> std::ops::Deref for Cx<'a> {
    type Target = pshell_kit::app::Cx<'a>;
    fn deref(&self) -> &Self::Target {
        &self.kit
    }
}
impl std::ops::DerefMut for Cx<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.kit
    }
}
impl Cx<'_> {
    pub fn change(&mut self, c: Change) {
        self.kit.out.push(Out::Host(Box::new(c)));
    }
}

/// An app of the shell. Every [`pshell_kit::app::App`] is one: those are the apps that also run on their own.
#[allow(unused_variables)]
pub trait App {
    fn view(&mut self, cx: &Cx) -> View;
    fn tap(&mut self, m: Msg, cx: &mut Cx);
    /// A long press. True when it meant something.
    fn hold(&mut self, m: Msg, cx: &mut Cx) -> bool {
        false
    }
    /// A slider; `up` once the finger left it.
    fn slide(&mut self, m: Msg, v: f32, up: bool, cx: &mut Cx) {}
    fn text(&mut self, field: u16, text: String, cx: &mut Cx) {}
    fn enter(&mut self, field: u16, cx: &mut Cx) {
        cx.focus(None);
    }
    /// True when there was something to go back to inside the app.
    fn back(&mut self, cx: &mut Cx) -> bool {
        false
    }
    fn done(&mut self, r: Done, cx: &mut Cx) {}
    /// Sideways: -1 to the one before, 1 to the next.
    fn swipe(&mut self, by: i32, cx: &mut Cx) {}
    /// It came to the front, perhaps with something to show.
    fn opened(&mut self, what: &str, cx: &mut Cx) {}
    /// It isn't in front any more.
    fn left(&mut self, cx: &mut Cx) {}
    /// These items of the body are on the screen now.
    fn seen(&mut self, items: Range<usize>, cx: &mut Cx) {}
    /// Seconds between calls of `beat` while it is in front.
    fn every(&self) -> Option<f64> {
        None
    }
    fn beat(&mut self, cx: &mut Cx) {}
}

macro_rules! kit_app {
    ($($f:ident($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => {
        impl<T: pshell_kit::app::App> App for T {
            fn view(&mut self, cx: &Cx) -> View {
                pshell_kit::app::App::view(self, &cx.kit)
            }
            fn every(&self) -> Option<f64> {
                pshell_kit::app::App::every(self)
            }
            $(fn $f(&mut self, $($a: $t,)* cx: &mut Cx) $(-> $r)? {
                pshell_kit::app::App::$f(self, $($a,)* &mut cx.kit)
            })*
        }
    };
}
kit_app! {
    tap(m: Msg);
    hold(m: Msg) -> bool;
    slide(m: Msg, v: f32, up: bool);
    text(field: u16, text: String);
    enter(field: u16);
    back() -> bool;
    done(r: Done);
    swipe(by: i32);
    opened(what: &str);
    left();
    seen(items: Range<usize>);
    beat();
}

pub mod agenda;
mod calendar;
mod files;
mod flick;
mod gallery;
mod music;
mod notes;
mod phone;
pub mod pictures;
mod prefs;
mod setup;
pub mod storage;

#[cfg(test)]
pub const PREFS: [&str; 18] = prefs::PAGES;

/// The app with this id, if it is one of ours.
pub fn make(id: &str) -> Option<(&'static str, Box<dyn App>)> {
    Some(match id {
        "calendar" => (
            "@calendar",
            Box::<calendar::Calendar>::default() as Box<dyn App>,
        ),
        "call" => ("@call", Box::<phone::Calling>::default()),
        "files" => ("@files", Box::<files::Files>::default()),
        "gallery" => ("@gallery", Box::<gallery::Gallery>::default()),
        "messages" => ("@messages", Box::<phone::Messages>::default()),
        "phone" => ("@phone", Box::<phone::Phone>::default()),
        "prefs" => ("@prefs", Box::<prefs::Prefs>::default()),
        "setup" => ("@setup", Box::<setup::Setup>::default()),
        "notes" => ("@notes", Box::<notes::Notes>::default()),
        "music" => ("@music", Box::<music::Music>::default()),
        "flick" => ("@flick", Box::<flick::Flick>::default()),
        _ => return None,
    })
}
