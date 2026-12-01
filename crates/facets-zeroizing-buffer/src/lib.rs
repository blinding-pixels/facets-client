#![deny(unreachable_pub)]
use std::io;
use zeroize::Zeroizing;

pub struct FixedCapacityZeroizingBuffer {
    bytes: Zeroizing<Vec<u8>>,
}

impl FixedCapacityZeroizingBuffer {
    pub fn with_fixed_capacity(capacity: usize) -> Self {
        Self {
            bytes: Zeroizing::new(Vec::with_capacity(capacity)),
        }
    }

    pub fn written_by<F>(mut write: F) -> io::Result<Self>
    where
        F: FnMut(&mut dyn io::Write) -> io::Result<()>,
    {
        let mut counter = ByteCounter(0);
        write(&mut counter)?;
        let mut buffer = Self::with_fixed_capacity(counter.0);
        write(&mut buffer)?;
        Ok(buffer)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_zeroizing_string(mut self) -> Option<Zeroizing<String>> {
        match String::from_utf8(std::mem::take(&mut *self.bytes)) {
            Ok(text) => Some(Zeroizing::new(text)),
            Err(error) => {
                drop(Zeroizing::new(error.into_bytes()));
                None
            }
        }
    }

    pub fn append_str(&mut self, text: &str) -> Option<()> {
        self.append(text.as_bytes()).then_some(())
    }

    fn append(&mut self, bytes: &[u8]) -> bool {
        if bytes.len() > self.bytes.capacity() - self.bytes.len() {
            return false;
        }
        self.bytes.extend_from_slice(bytes);
        true
    }
}

impl io::Write for FixedCapacityZeroizingBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.append(bytes) {
            Ok(bytes.len())
        } else {
            Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "fixed-capacity zeroizing buffer is full",
            ))
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct ByteCounter(usize);

impl io::Write for ByteCounter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::FixedCapacityZeroizingBuffer;
    use std::io::Write;

    #[test]
    fn a_write_past_capacity_is_refused_without_reallocating() {
        let mut buffer = FixedCapacityZeroizingBuffer::with_fixed_capacity(8);
        buffer
            .write_all(b"secret")
            .expect("a write within capacity lands");
        let (pointer, capacity) = (buffer.bytes.as_ptr(), buffer.bytes.capacity());

        assert!(buffer.write_all(&[b'x'; 64]).is_err());
        assert!(buffer.append_str(&"y".repeat(64)).is_none());

        assert_eq!(buffer.bytes.as_ptr(), pointer);
        assert_eq!(buffer.bytes.capacity(), capacity);
        assert_eq!(buffer.as_bytes(), b"secret");
    }

    #[test]
    fn written_by_holds_the_whole_output_in_its_first_allocation() {
        let words = ["abandon", "ability", "able"];
        let buffer = FixedCapacityZeroizingBuffer::written_by(|writer| {
            for word in words {
                writer.write_all(word.as_bytes())?;
            }
            Ok(())
        })
        .expect("the counted size holds the output");
        assert_eq!(buffer.as_bytes(), b"abandonabilityable");
    }
}
