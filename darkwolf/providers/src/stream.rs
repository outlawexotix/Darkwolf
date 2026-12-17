use crate::{Error, Event, Provider};

/// Maximum bytes retained for an SSE event, including its current line.
const MAX_EVENT_BYTES: usize = 1024 * 1024;
/// Bound each caller-provided read; completed events may contain buffered data.
const MAX_CHUNK_BYTES: usize = 64 * 1024;

/// Incrementally frames one provider response. This object performs no I/O.
/// Bytes can be split anywhere, including within UTF-8 characters or CRLF.
/// A clean EOF requires the provider's terminal event and no partial frame.
/// Callers must read in chunks of at most 64 KiB. Any parser or provider error,
/// including one returned by `finish`, invalidates the entire response: discard
/// all previously delivered events and never act on partial output.
pub struct SseStream<P> {
    provider: P,
    line: Vec<u8>,
    frame: String,
    first_line: bool,
    after_cr: bool,
    done: bool,
    failed: bool,
    cancelled: bool,
}

impl<P: Provider> SseStream<P> {
    pub fn new(provider: P) -> Self {
        Self {
            provider,
            line: Vec::new(),
            frame: String::new(),
            first_line: true,
            after_cr: false,
            done: false,
            failed: false,
            cancelled: false,
        }
    }

    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Event>, Error> {
        if self.cancelled {
            return Err(Error::Cancelled);
        }
        if self.failed {
            return Err(Error::Failed);
        }
        let result = self.push_inner(bytes);
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    fn push_inner(&mut self, bytes: &[u8]) -> Result<Vec<Event>, Error> {
        if bytes.len() > MAX_CHUNK_BYTES {
            return Err(Error::Malformed);
        }
        let mut events = Vec::new();
        for &byte in bytes {
            if self.after_cr {
                self.after_cr = false;
                if byte == b'\n' {
                    continue;
                }
            }
            if self.done {
                return Err(Error::Finished);
            }
            match byte {
                b'\r' => {
                    self.end_line(&mut events)?;
                    self.after_cr = true;
                }
                b'\n' => self.end_line(&mut events)?,
                _ => {
                    if self.frame.len() + self.line.len() >= MAX_EVENT_BYTES {
                        return Err(Error::Malformed);
                    }
                    self.line.push(byte);
                }
            }
        }
        Ok(events)
    }

    fn end_line(&mut self, events: &mut Vec<Event>) -> Result<(), Error> {
        let mut line = std::str::from_utf8(&self.line).map_err(|_| Error::Malformed)?;
        if self.first_line {
            line = line.strip_prefix('\u{feff}').unwrap_or(line);
            self.first_line = false;
        }
        if line.is_empty() {
            if !self.frame.is_empty() {
                if let Some(event) = self.provider.event(&self.frame)? {
                    if event == Event::Done {
                        self.done = true;
                    }
                    events.push(event);
                }
                self.frame.clear();
            }
        } else {
            if self.frame.len() + line.len() + 1 > MAX_EVENT_BYTES {
                return Err(Error::Malformed);
            }
            self.frame.push_str(line);
            self.frame.push('\n');
        }
        self.line.clear();
        Ok(())
    }

    pub fn finish(&mut self) -> Result<(), Error> {
        if self.cancelled {
            return Err(Error::Cancelled);
        }
        if self.failed {
            return Err(Error::Failed);
        }
        if !self.line.is_empty() || !self.frame.is_empty() {
            self.failed = true;
            return Err(Error::Malformed);
        }
        if !self.done {
            if let Err(error) = self.provider.finish() {
                self.failed = true;
                return Err(error);
            }
            self.done = true;
        }
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
        self.provider.cancel();
        self.line.clear();
        self.frame.clear();
    }
}
