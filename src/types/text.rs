use std::cmp::Ordering;
use std::error::Error;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::ptr::NonNull;

use crate::types::prelude::*;
use crate::types::{Tag, Type, TypeTrait};
use crate::util::io::Output;

/// Maximum number of bytes stored inline.
const INLINE_LEN: u32 = 12;

/// Remaining 8 bytes of a Text: the rest of an inline string or a pointer to a heap string.
#[derive(Clone, Copy)]
#[repr(C)]
union Suffix {
    inline: [u8; 8],
    ptr: NonNull<u8>,
}

/// Variable-length text with inline optimization: stores up to 12 bytes inline, larger strings on heap with 4-byte prefix.
#[repr(C, align(8))]
pub struct Text {
    len: u32,
    prefix: [u8; 4],
    suffix: Suffix,
}

// SAFETY: Text owns its heap allocation exclusively and never mutates it.
unsafe impl Send for Text {}
unsafe impl Sync for Text {}

impl Text {
    /// Returns the length in bytes.
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// Returns true if the text is empty.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the first 4 bytes of the text, zero-padded.
    pub fn prefix(&self) -> [u8; 4] {
        self.prefix
    }

    /// Returns the text as bytes, handling both inline and heap-allocated cases.
    pub fn as_bytes(&self) -> &[u8] {
        if self.is_inline() {
            // prefix and suffix are contiguous; derive the pointer from self to cover both fields
            unsafe {
                std::slice::from_raw_parts((self as *const Self as *const u8).add(4), self.len())
            }
        } else {
            unsafe { std::slice::from_raw_parts(self.suffix.ptr.as_ptr(), self.len()) }
        }
    }

    /// Returns the text as a string slice.
    pub fn as_str(&self) -> &str {
        // SAFETY: Text is only constructed from valid UTF-8
        unsafe { std::str::from_utf8_unchecked(self.as_bytes()) }
    }

    fn is_inline(&self) -> bool {
        self.len <= INLINE_LEN
    }

    /// Returns the first 8 bytes (length and prefix) as a single u64.
    fn head(&self) -> u64 {
        // SAFETY: Text is repr(C, align(8)) and starts with len and prefix
        unsafe { *(self as *const Self as *const u64) }
    }

    /// Returns the last 8 bytes of an inline string as a single u64.
    fn inline_suffix(&self) -> u64 {
        debug_assert!(self.is_inline());
        u64::from_ne_bytes(unsafe { self.suffix.inline })
    }

    /// Returns the bytes of a heap string after the prefix.
    fn heap_suffix(&self) -> &[u8] {
        debug_assert!(!self.is_inline());
        unsafe { std::slice::from_raw_parts(self.suffix.ptr.as_ptr().add(4), self.len() - 4) }
    }

    /// Copies the bytes into a new heap allocation.
    fn alloc_copy(bytes: &[u8]) -> NonNull<u8> {
        NonNull::from(Box::leak(Box::<[u8]>::from(bytes))).cast()
    }

    pub fn cast_to_value(self, to_type: Type) -> Result<Value, Value> {
        Value::input(self.as_str(), to_type).map_err(|_| Value::Text(self))
    }
}

impl TypeTrait for Text {
    #[hotpath::measure]
    /// Parses a string into a Text.
    fn input(r#in: &str, r#type: Type) -> Result<Self, Box<dyn Error>> {
        debug_assert!(matches!(
            r#type.r#type(),
            Tag::Char | Tag::VarChar | Tag::Text
        ));

        let bytes = r#in.as_bytes();
        let len: u32 = bytes
            .len()
            .try_into()
            .map_err(|_| "maximum length exceeded for text type")?;

        if len <= INLINE_LEN {
            let mut data = [0; INLINE_LEN as usize];
            data[..bytes.len()].copy_from_slice(bytes);
            return Ok(Self {
                len,
                prefix: data[..4].try_into().unwrap(),
                suffix: Suffix {
                    inline: data[4..].try_into().unwrap(),
                },
            });
        }

        Ok(Self {
            len,
            prefix: bytes[..4].try_into().unwrap(),
            suffix: Suffix {
                ptr: Self::alloc_copy(bytes),
            },
        })
    }

    /// Writes a Text to the output writer.
    fn output(&self, r#type: Type, writer: &mut Output) -> std::io::Result<()> {
        assert!(matches!(
            r#type.r#type(),
            Tag::Char | Tag::VarChar | Tag::Text
        ));
        writer.write_all(self.as_bytes())
    }

    fn output_fmt(&self, r#type: Type, writer: &mut std::fmt::Formatter) -> std::fmt::Result {
        assert!(matches!(
            r#type.r#type(),
            Tag::Char | Tag::VarChar | Tag::Text
        ));
        write!(writer, "{}", self.as_str())
    }

    fn matches_tag(tag: Tag) -> bool {
        matches!(tag, Tag::Text | Tag::VarChar | Tag::Char)
    }

    fn as_bytes_content(&self) -> &[u8] {
        self.as_bytes()
    }

    fn type_name() -> &'static str {
        "Text"
    }
}

impl Clone for Text {
    fn clone(&self) -> Self {
        let suffix = if self.is_inline() {
            self.suffix
        } else {
            Suffix {
                ptr: Self::alloc_copy(self.as_bytes()),
            }
        };

        Self {
            len: self.len,
            prefix: self.prefix,
            suffix,
        }
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        if !self.is_inline() {
            // SAFETY: the pointer comes from a leaked Box<[u8]> of this length
            let slice =
                std::ptr::slice_from_raw_parts_mut(unsafe { self.suffix.ptr.as_ptr() }, self.len());
            drop(unsafe { Box::from_raw(slice) });
        }
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        // length or prefix differ
        if self.head() != other.head() {
            return false;
        }
        if self.is_inline() {
            return self.inline_suffix() == other.inline_suffix();
        }
        self.heap_suffix() == other.heap_suffix()
    }
}

impl Eq for Text {}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Text {
    /// Compares byte-wise. The prefix decides unless it is equal, which only holds because there are no collations.
    fn cmp(&self, other: &Self) -> Ordering {
        // zero padding never sorts after a real byte; equal prefixes fall back to the full comparison
        let (l, r) = (
            u32::from_be_bytes(self.prefix),
            u32::from_be_bytes(other.prefix),
        );
        if l != r {
            return l.cmp(&r);
        }
        self.as_bytes().cmp(other.as_bytes())
    }
}

impl Hash for Text {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // consistent with eq: equal texts have the same length and thus the same representation
        state.write_u64(self.head());
        if self.is_inline() {
            state.write_u64(self.inline_suffix());
        } else {
            state.write(self.heap_suffix());
        }
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Text {
        Text::input(s, Type::new_text()).unwrap()
    }

    #[test]
    fn test_layout() {
        assert_eq!(size_of::<Text>(), 16);
        assert_eq!(align_of::<Text>(), 8);
    }

    #[test]
    fn test_input() {
        let c = Text::input("hello world!", Type::new_text()).unwrap();
        output_eq!(c, Type::new_text(), "hello world!");

        let c = Text::input("hello world!     ", Type::new_char(42)).unwrap();
        output_eq!(c, Type::new_char(42), "hello world!     ");

        let c = Text::input("hello", Type::new_varchar(8)).unwrap();
        output_eq!(c, Type::new_varchar(8), "hello");

        let c = Text::input("", Type::new_text()).unwrap();
        output_eq!(c, Type::new_text(), "");

        let c = Text::input("grüße aus münchen", Type::new_text()).unwrap();
        output_eq!(c, Type::new_text(), "grüße aus münchen");
    }

    #[test]
    fn test_accessors() {
        for s in [
            "",
            "abc",
            "hello world!",
            "hello world!!",
            "this is a much longer string",
        ] {
            let t = text(s);
            assert_eq!(t.len(), s.len());
            assert_eq!(t.is_empty(), s.is_empty());
            assert_eq!(t.as_bytes(), s.as_bytes());
            assert_eq!(t.as_str(), s);
            assert_eq!(format!("{t:?}"), format!("{s:?}"));
        }
        assert_eq!(text("ab").prefix(), *b"ab\0\0");
        assert_eq!(text("hello world, long").prefix(), *b"hell");
    }

    #[test]
    fn test_zeroed() {
        // columns are zero-initialized, so all-zero bytes must be a valid empty text
        let t: Text = unsafe { std::mem::zeroed() };
        assert!(t.is_empty());
        assert_eq!(t, text(""));
    }

    #[test]
    fn test_clone() {
        for s in [
            "",
            "short",
            "hello world!",
            "this is a long string on the heap",
        ] {
            let t = text(s);
            let c = t.clone();
            drop(t);
            assert_eq!(c.as_str(), s);
            assert_eq!(c, text(s));
        }
    }

    #[test]
    fn test_eq() {
        // Test equality for inline strings (≤12 bytes)
        let t1 = Text::input("hello", Type::new_text()).unwrap();
        let t2 = Text::input("hello", Type::new_text()).unwrap();
        let t3 = Text::input("world", Type::new_text()).unwrap();
        assert_eq!(t1, t2);
        assert_ne!(t1, t3);

        // Test equality for heap-allocated strings (>12 bytes)
        let t4 = Text::input("hello world this is a long string", Type::new_text()).unwrap();
        let t5 = Text::input("hello world this is a long string", Type::new_text()).unwrap();
        let t6 = Text::input("hello world this is different text", Type::new_text()).unwrap();
        assert_eq!(t4, t5);
        assert_ne!(t4, t6);

        // Test equality between inline and heap
        let t7 = Text::input("short", Type::new_text()).unwrap();
        let t8 = Text::input("this is a much longer string", Type::new_text()).unwrap();
        assert_ne!(t7, t8);

        // Test empty string
        let t9 = Text::input("", Type::new_text()).unwrap();
        let t10 = Text::input("", Type::new_text()).unwrap();
        assert_eq!(t9, t10);

        // Test same length and prefix, different suffix
        assert_ne!(text("hello world!"), text("hello world?"));
        assert_ne!(text("hello world, long a"), text("hello world, long b"));
        assert_ne!(text("ab"), text("ab\0"));
    }

    #[test]
    fn test_ord() {
        // Test ordering for inline strings
        let t1 = Text::input("apple", Type::new_text()).unwrap();
        let t2 = Text::input("banana", Type::new_text()).unwrap();
        let t3 = Text::input("apple", Type::new_text()).unwrap();
        assert!(t1 < t2);
        assert!(t2 > t1);
        assert!(t1 <= t3);
        assert!(t1 >= t3);

        // Test ordering for heap-allocated strings
        let t4 = Text::input("this is a long string alpha", Type::new_text()).unwrap();
        let t5 = Text::input("this is a long string beta", Type::new_text()).unwrap();
        assert!(t4 < t5);
        assert!(t5 > t4);

        // Test ordering between inline and heap
        let t6 = Text::input("zzz", Type::new_text()).unwrap();
        let t7 = Text::input("aaa this is a longer string", Type::new_text()).unwrap();
        assert!(t7 < t6);

        // Test empty string ordering
        let t8 = Text::input("", Type::new_text()).unwrap();
        let t9 = Text::input("a", Type::new_text()).unwrap();
        assert!(t8 < t9);

        // Test agreement with byte-wise ordering, including prefix edge cases
        let strings = [
            "",
            "\0",
            "a",
            "a\0",
            "a\0b",
            "ab",
            "abc",
            "abcd",
            "abcd\0",
            "abcde",
            "abce",
            "b",
            "\u{7f}",
            "ä",
            "hello world!",
            "hello world!!",
            "hello world, long a",
            "hello world, long b",
        ];
        for l in strings {
            for r in strings {
                assert_eq!(text(l).cmp(&text(r)), l.cmp(r), "{l:?} vs {r:?}");
            }
        }
    }

    #[test]
    fn test_hash() {
        use std::collections::{HashMap, HashSet};
        use std::hash::{DefaultHasher, Hasher};

        fn hash(t: &Text) -> u64 {
            let mut hasher = DefaultHasher::new();
            t.hash(&mut hasher);
            hasher.finish()
        }

        // Test that equal texts have the same hash
        let t1 = Text::input("hello", Type::new_text()).unwrap();
        let t2 = Text::input("hello", Type::new_text()).unwrap();
        assert_eq!(hash(&t1), hash(&t2), "Equal texts should have equal hashes");

        // Test that different texts have different hashes (usually)
        let t3 = Text::input("world", Type::new_text()).unwrap();
        assert_ne!(
            hash(&t1),
            hash(&t3),
            "Different texts should usually have different hashes"
        );

        // Test with heap-allocated strings
        let t4 = Text::input("this is a long string for testing", Type::new_text()).unwrap();
        let t5 = Text::input("this is a long string for testing", Type::new_text()).unwrap();
        assert_eq!(
            hash(&t4),
            hash(&t5),
            "Equal heap-allocated texts should have equal hashes"
        );
        assert_eq!(
            hash(&t4),
            hash(&t4.clone()),
            "Clones should have equal hashes"
        );

        // Test using Text in a HashSet
        let mut set = HashSet::new();
        set.insert(Text::input("apple", Type::new_text()).unwrap());
        set.insert(Text::input("banana", Type::new_text()).unwrap());
        set.insert(Text::input("apple", Type::new_text()).unwrap()); // duplicate

        assert_eq!(set.len(), 2, "HashSet should contain 2 unique elements");

        // Test using Text in a HashMap
        let mut map = HashMap::new();
        map.insert(Text::input("key1", Type::new_text()).unwrap(), 42);
        map.insert(Text::input("key2", Type::new_text()).unwrap(), 100);

        let lookup_key = Text::input("key1", Type::new_text()).unwrap();
        assert_eq!(
            map.get(&lookup_key),
            Some(&42),
            "Should be able to lookup values in HashMap"
        );
    }
}
