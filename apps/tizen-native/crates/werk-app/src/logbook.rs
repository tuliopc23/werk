//! The app's recent log, which a report carries.

use std::collections::VecDeque;
use std::sync::Mutex;

const KEPT: usize = 400;

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

pub fn note(line: &str) {
    let mut lines = LINES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if lines.len() == KEPT {
        lines.pop_front();
    }
    lines.push_back(line.to_owned());
}

/// The kept lines, oldest first.
pub fn recent() -> String {
    let lines = LINES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    lines.iter().map(|l| format!("{l}\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_lines_are_kept() {
        for n in 0..KEPT + 5 {
            note(&format!("line {n}"));
        }
        let kept = recent();
        assert!(!kept.contains("line 4\n"));
        assert!(kept.ends_with(&format!("line {}\n", KEPT + 4)));
    }
}
