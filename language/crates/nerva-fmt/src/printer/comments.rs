use super::*;

impl Printer {
    pub(super) fn col(&self) -> usize {
        self.out.rsplit('\n').next().map_or(0, |l| l.chars().count())
    }

    pub(super) fn pad(&mut self, ind: usize) {
        self.out.push_str(&"  ".repeat(ind));
    }

    /// Comments above `line` go on their own lines at this indent.
    pub(super) fn flush(&mut self, line: u32, ind: usize) {
        while self.comments.front().is_some_and(|c| c.line < line) {
            let c = self.comments.pop_front().unwrap();
            self.pad(ind);
            self.out.push_str(&c.text);
            self.out.push('\n');
        }
    }

    /// A comment that trails the code on source line `line` (code precedes it there) stays on that line.
    pub(super) fn trail(&mut self, line: u32) {
        if self.comments.front().is_some_and(|c| c.trailing && c.line == line) {
            let c = self.comments.pop_front().unwrap();
            self.out.push_str(&format!("  {}", c.text));
        }
    }

    pub(super) fn comments_within(&self, b: &Block) -> bool {
        self.comments.iter().any(|c| c.line >= b.pos.line && c.line <= b.end.line)
    }
}
