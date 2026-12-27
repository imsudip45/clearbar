//! Small icons for lists. They are fetched when they are first seen, and those not seen for long are let go again.

use crate::pix::Pix;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

enum State { Asked, None, Here(Rc<Pix>) }
#[derive(Default)] struct Inner { all: HashMap<(String, i32), (State, u64)>, wanted: Vec<(String, i32)>, clock: u64 }
#[derive(Default)] pub struct Icons(RefCell<Inner>);

const MOST: usize = 110;
impl Icons {
    /// Nothing while it is still on its way.
    pub fn get(&self, key: &str, px: i32) -> Option<Rc<Pix>> {
        let i = &mut *self.0.borrow_mut(); i.clock += 1; let now = i.clock; let id = (key.to_string(), px);
        if let Some((s, seen)) = i.all.get_mut(&id) { *seen = now; return if let State::Here(p) = s { Some(p.clone()) } else { None }; }
        i.wanted.push(id.clone()); i.all.insert(id, (State::Asked, now)); None
    }
    /// Windows has no icon for this.
    pub fn lacks(&self, key: &str, px: i32) -> bool { matches!(self.0.borrow().all.get(&(key.to_string(), px)), Some((State::None, _))) }
    pub fn wanted(&self) -> Vec<(String, i32)> { std::mem::take(&mut self.0.borrow_mut().wanted) }
    pub fn put(&self, key: String, px: i32, p: Option<Pix>) { let i = &mut *self.0.borrow_mut(); let now = i.clock; i.all.insert((key, px), (p.map_or(State::None, |p| State::Here(Rc::new(p))), now)); }
    /// Lets go of what was not seen for longest.
    pub fn trim(&self) { let i = &mut *self.0.borrow_mut(); if i.all.len() <= MOST { return; } let mut ages: Vec<u64> = i.all.values().map(|v| v.1).collect(); ages.sort_unstable(); let from = ages[ages.len() - MOST]; i.all.retain(|_, v| v.1 >= from); }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn asked_for_once_and_let_go_when_old() { let i = Icons::default(); assert!(i.get("a", 42).is_none()); assert!(i.get("a", 42).is_none()); assert_eq!(i.wanted(), [("a".to_string(), 42)]); i.put("a".into(), 42, Some(Pix::new(2, 2))); assert!(i.get("a", 42).is_some()); assert!(i.wanted().is_empty()); for n in 0..200 { i.put(format!("n{n}"), 42, None); i.get(&format!("n{n}"), 42); } i.trim(); assert!(i.get("a", 42).is_none()); assert!(i.get("n199", 42).is_none() && i.wanted() == [("a".to_string(), 42)]); }
}
