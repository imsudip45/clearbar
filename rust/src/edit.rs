//! One line of text that can be typed in. Only the rules, so that they can be tried out without a keyboard.

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Go { Left, Right, WordLeft, WordRight, Home, End }

#[derive(Default, Clone, Debug)] pub struct Edit { text: Vec<char>, caret: usize, anchor: usize, half: Option<u16> }

const MOST: usize = 400;
fn word(c: char) -> bool { c.is_alphanumeric() || c == '_' }

impl Edit {
    pub fn text(&self) -> String { self.text.iter().collect() }
    pub fn is_empty(&self) -> bool { self.text.is_empty() }
    pub fn set(&mut self, t: &str) { self.text = t.chars().filter(|c| !c.is_control()).take(MOST).collect(); self.caret = self.text.len(); self.anchor = self.caret; self.half = None; }
    pub fn caret(&self) -> usize { self.caret }
    /// What is marked, from and to.
    pub fn marked(&self) -> (usize, usize) { (self.caret.min(self.anchor), self.caret.max(self.anchor)) }
    pub fn before(&self, n: usize) -> String { self.text[..n.min(self.text.len())].iter().collect() }
    pub fn copy(&self) -> String { let (a, b) = self.marked(); self.text[a..b].iter().collect() }

    /// Takes the place of what is marked.
    pub fn put(&mut self, t: &str) { let (a, b) = self.marked(); let room = MOST.saturating_sub(self.text.len() - (b - a)); let new: Vec<char> = t.chars().map(|c| if c == '\t' || c == '\n' { ' ' } else { c }).filter(|c| !c.is_control()).take(room).collect(); let n = new.len(); self.text.splice(a..b, new); self.caret = a + n; self.anchor = self.caret; }
    /// What Windows sends for a key: letters beyond the usual ones come in two halves.
    pub fn unit(&mut self, u: u16) -> bool {
        if (0xD800..0xDC00).contains(&u) { self.half = Some(u); return false; } let units = match self.half.take() { Some(h) => vec![h, u], None => vec![u] };
        match char::decode_utf16(units).next() { Some(Ok(c)) if !c.is_control() => { self.put(&c.to_string()); true } _ => false }
    }
    fn to(&self, g: Go) -> usize {
        let (n, t) = (self.text.len(), &self.text); let mut i = self.caret;
        match g {
            Go::Left => i.saturating_sub(1), Go::Right => (i + 1).min(n), Go::Home => 0, Go::End => n,
            Go::WordLeft => { while i > 0 && !word(t[i - 1]) { i -= 1; } while i > 0 && word(t[i - 1]) { i -= 1; } i }
            Go::WordRight => { while i < n && word(t[i]) { i += 1; } while i < n && !word(t[i]) { i += 1; } i }
        }
    }
    pub fn go(&mut self, g: Go, marking: bool) { let (a, b) = self.marked(); self.caret = if !marking && a != b && g == Go::Left { a } else if !marking && a != b && g == Go::Right { b } else { self.to(g) }; if !marking { self.anchor = self.caret; } }
    pub fn erase(&mut self, g: Go) { if self.caret == self.anchor { self.anchor = self.to(g); } self.put(""); }
    pub fn all(&mut self) { self.anchor = 0; self.caret = self.text.len(); }
    pub fn at(&mut self, i: usize, marking: bool) { self.caret = i.min(self.text.len()); if !marking { self.anchor = self.caret; } }
    pub fn len(&self) -> usize { self.text.len() }
}

#[cfg(test)] mod tests {
    use super::*;
    fn with(t: &str) -> Edit { let mut e = Edit::default(); e.set(t); e }
    #[test] fn typing_and_erasing() { let mut e = with("abc"); e.go(Go::Left, false); e.put("X"); assert_eq!(e.text(), "abXc"); e.erase(Go::Left); assert_eq!(e.text(), "abc"); e.erase(Go::Right); assert_eq!(e.text(), "ab"); e.erase(Go::Right); assert_eq!(e.text(), "ab"); e.go(Go::Home, false); e.erase(Go::Left); assert_eq!(e.text(), "ab"); }
    #[test] fn what_is_marked_is_replaced() { let mut e = with("one two"); e.go(Go::WordLeft, true); assert_eq!(e.copy(), "two"); e.put("2"); assert_eq!(e.text(), "one 2"); e.all(); e.put(""); assert!(e.is_empty()); }
    #[test] fn whole_words() { let mut e = with("one, two  three"); e.erase(Go::WordLeft); assert_eq!(e.text(), "one, two  "); e.go(Go::Home, false); e.go(Go::WordRight, false); assert_eq!(e.caret(), 5); }
    #[test] fn arrows_leave_what_is_marked_at_its_end() { let mut e = with("abcd"); e.all(); e.go(Go::Left, false); assert_eq!(e.caret(), 0); e.all(); e.go(Go::Right, false); assert_eq!(e.caret(), 4); }
    #[test] fn letters_in_two_halves() { let mut e = with(""); for u in "a😀é".encode_utf16() { e.unit(u); } assert_eq!(e.text(), "a😀é"); assert_eq!(e.len(), 3); assert!(!e.unit(8)); }
    #[test] fn pasted_lines_become_one() { let mut e = with(""); e.put("a\r\nb\tc"); assert_eq!(e.text(), "a b c"); e.put(&"x".repeat(900)); assert_eq!(e.len(), 400); }
}
