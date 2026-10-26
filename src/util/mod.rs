pub mod io;
pub mod iter;

use memchr::memchr;

pub struct MemSplit<'a> {
    haystack: &'a str,
    delimiter: u8,
    done: bool,
}

impl<'a> Iterator for MemSplit<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }

        match memchr(self.delimiter, self.haystack.as_bytes()) {
            Some(pos) => {
                let (head, tail) = self.haystack.split_at(pos);
                self.haystack = &tail[1..]; // skip the delimiter
                Some(head)
            }
            None => {
                self.done = true;
                Some(self.haystack) // last piece, possibly empty
            }
        }
    }
}

/// Split on an ASCII delimiter, like str::split(',') but via memchr.
pub fn mem_split(haystack: &str, delimiter: char) -> MemSplit<'_> {
    MemSplit {
        haystack,
        delimiter: delimiter as u8,
        done: false,
    }
}

pub trait ToMemSplit {
    fn mem_split(&self, delimiter: char) -> MemSplit<'_>;
}

impl ToMemSplit for str {
    fn mem_split<'a>(&'a self, delimiter: char) -> MemSplit<'a> {
        MemSplit {
            haystack: self,
            delimiter: delimiter as u8,
            done: false,
        }
    }
}
