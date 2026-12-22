use std::collections::{HashSet, VecDeque};
use std::io::{BufRead, Read};

pub const MAX_LINE_BYTES: usize = 16 << 20;
pub const MAX_CANCELLED: usize = 1024;

#[derive(Debug, Default)]
pub struct Cancelled {
    order: VecDeque<String>,
    ids: HashSet<String>,
}

impl Cancelled {
    pub fn insert(&mut self, key: String) {
        if self.ids.insert(key.clone()) {
            self.order.push_back(key);
        }
        while self.order.len() > MAX_CANCELLED {
            if let Some(oldest) = self.order.pop_front() {
                self.ids.remove(&oldest);
            }
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.ids.contains(key)
    }

    pub fn finish(&mut self, key: &str) {
        if self.ids.remove(key) {
            self.order.retain(|k| k != key);
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.ids.len()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Text,
    TooLong,
    End,
}

pub fn read_line<R: BufRead>(reader: &mut R, buf: &mut Vec<u8>, limit: usize) -> Line {
    buf.clear();
    match reader
        .by_ref()
        .take(limit as u64 + 1)
        .read_until(b'\n', buf)
    {
        Ok(0) | Err(_) => return Line::End,
        Ok(_) => {}
    }
    if buf.len() <= limit || buf.ends_with(b"\n") {
        return Line::Text;
    }
    buf.clear();
    loop {
        let (found, used) = match reader.fill_buf() {
            Ok([]) | Err(_) => return Line::TooLong,
            Ok(chunk) => match chunk.iter().position(|b| *b == b'\n') {
                Some(at) => (true, at + 1),
                None => (false, chunk.len()),
            },
        };
        reader.consume(used);
        if found {
            return Line::TooLong;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p0_12b_a_cancel_set_never_holds_more_than_its_bound() {
        let mut set = Cancelled::default();
        for id in 0..(MAX_CANCELLED * 10) {
            set.insert(id.to_string());
        }
        assert_eq!(set.len(), MAX_CANCELLED);
        assert!(set.contains(&(MAX_CANCELLED * 10 - 1).to_string()));
        assert!(!set.contains("0"), "the oldest cancel went first");
        set.finish(&(MAX_CANCELLED * 10 - 1).to_string());
        assert_eq!(set.len(), MAX_CANCELLED - 1);
    }

    #[test]
    fn p0_12b_a_long_line_is_skipped_to_its_end() {
        let input = format!("{}\nshort\n{}", "x".repeat(40), "y".repeat(5));
        let mut reader = std::io::BufReader::with_capacity(8, input.as_bytes());
        let mut buf = Vec::new();
        assert_eq!(read_line(&mut reader, &mut buf, 16), Line::TooLong);
        assert_eq!(read_line(&mut reader, &mut buf, 16), Line::Text);
        assert_eq!(buf, b"short\n");
        assert_eq!(read_line(&mut reader, &mut buf, 16), Line::Text);
        assert_eq!(buf, b"yyyyy");
        assert_eq!(read_line(&mut reader, &mut buf, 16), Line::End);
    }
}
