/// Incremental Server-Sent Events (SSE) parser resilient to arbitrary TCP chunk splits.
#[derive(Debug, Default)]
pub struct SseParser {
    buffer: String,
    current_event: Option<String>,
    data_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

impl SseParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed a chunk of UTF-8 text and return any completed SSE events.
    pub fn push(&mut self, chunk: &str) -> Vec<SseEvent> {
        self.buffer.push_str(chunk);
        let mut events = Vec::new();

        while let Some(pos) = self.buffer.find('\n') {
            let mut line = self.buffer.drain(..=pos).collect::<String>();
            if line.ends_with('\n') {
                line.pop();
            }
            if line.ends_with('\r') {
                line.pop();
            }

            if line.is_empty() {
                if !self.data_lines.is_empty() {
                    events.push(SseEvent {
                        event: self.current_event.take(),
                        data: self.data_lines.join("\n"),
                    });
                    self.data_lines.clear();
                } else {
                    self.current_event = None;
                }
                continue;
            }

            if line.starts_with(':') {
                // SSE comment / keep-alive heartbeat
                continue;
            }

            if let Some(rest) = line.strip_prefix("event:") {
                self.current_event = Some(rest.trim_start().to_string());
            } else if let Some(rest) = line.strip_prefix("data:") {
                self.data_lines.push(rest.trim_start().to_string());
            }
        }

        events
    }

    /// Flush any trailing event if the stream closes without a blank line.
    pub fn finish(&mut self) -> Vec<SseEvent> {
        let mut out = Vec::new();
        if !self.buffer.is_empty() {
            let trailing = format!("{}\n\n", self.buffer);
            self.buffer.clear();
            out.extend(self.push(&trailing));
        } else if !self.data_lines.is_empty() {
            out.push(SseEvent {
                event: self.current_event.take(),
                data: self.data_lines.join("\n"),
            });
            self.data_lines.clear();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_split_sse_chunks_and_crlf() {
        let mut parser = SseParser::new();
        assert!(parser.push(": keepalive\r\n").is_empty());
        assert!(parser.push("event: content_block_").is_empty());
        let e1 = parser.push("delta\r\ndata: {\"text\":\"hi\"}\r\n\r\n");
        assert_eq!(e1.len(), 1);
        assert_eq!(e1[0].event.as_deref(), Some("content_block_delta"));
        assert_eq!(e1[0].data, "{\"text\":\"hi\"}");

        assert!(parser.push("data: line1\ndata: line2").is_empty());
        let e2 = parser.finish();
        assert_eq!(e2.len(), 1);
        assert_eq!(e2[0].data, "line1\nline2");
    }
}
