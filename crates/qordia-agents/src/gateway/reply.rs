//! What the desk reads of a reply: a model's token counts, and whether an MCP server has answered.

/// Deepest level that a count stands at: three keys, in an array that holds a whole stream.
const LEVELS: usize = 4;
/// Longest key or number that is kept, longer than any that matters.
const LONGEST: usize = 32;

/// Reads a reply as it passes: one JSON document, lines of them, or server-sent events. It holds a few
/// keys and numbers at a time, whatever the reply's size. It knows what the APIs of Anthropic, OpenAI,
/// Gemini and Ollama call their token counts, and a JSON-RPC message that answers.
#[derive(Debug, Default)]
pub struct ReplyReader {
    /// How many objects and arrays are open.
    depth: usize,
    /// The key that is being read at each level, which an array has none of.
    keys: [String; LEVELS],
    /// The start of the key, the text or the number that is being read, or was last.
    text: String,
    /// Whether a string is open, and if so, whether its next character is escaped.
    string: Option<bool>,
    /// The input, with what came from a cache.
    prompt: Option<u64>,
    /// The input as Anthropic counts it: new, written to its cache, and read from it.
    input: [Option<u64>; 3],
    output: Option<u64>,
    /// Of the output, what Gemini counts apart as thoughts.
    thoughts: Option<u64>,
    /// Whether a document so far, or the one that is open, answers a JSON-RPC request.
    answers: bool,
}

impl ReplyReader {
    /// Reads the next `bytes` of the reply, cut anywhere.
    pub fn read(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.step(*byte);
        }
    }

    /// The tokens that the model took in so far, cached ones included, if the reply says.
    #[must_use]
    pub fn input(&self) -> Option<u64> {
        self.prompt.or_else(|| sum(self.input))
    }

    /// The tokens that the model gave out so far, thoughts included, if the reply says.
    #[must_use]
    pub fn output(&self) -> Option<u64> {
        sum([self.output, self.thoughts])
    }

    /// Whether the answer to a JSON-RPC request has come, whole. What a server sends before it, such as
    /// a tool's progress, is none.
    #[must_use]
    pub fn has_answer(&self) -> bool {
        self.answers && self.depth == 0
    }

    fn step(&mut self, byte: u8) {
        if let Some(escaped) = self.string {
            if byte == b'"' && !escaped {
                self.string = None;
            } else {
                self.string = Some(byte == b'\\' && !escaped);
                self.keep(byte);
            }
            return;
        }
        match byte {
            b'{' | b'[' => {
                self.depth = self.depth.saturating_add(1);
                self.start();
            }
            // What stands around the documents, such as the names of events.
            _ if self.depth == 0 => {}
            b'"' => {
                self.text.clear();
                self.string = Some(false);
            }
            b':' => {
                self.answers |=
                    self.depth == 1 && ["error", "result"].contains(&self.text.as_str());
                if let Some(key) = self.keys.get_mut(self.depth - 1) {
                    key.clone_from(&self.text);
                }
                self.text.clear();
            }
            b',' => {
                self.count();
                self.start();
            }
            b'}' | b']' => {
                self.count();
                self.start();
                self.depth -= 1;
            }
            byte => {
                if !byte.is_ascii_whitespace() {
                    self.keep(byte);
                }
            }
        }
    }

    /// Starts a member of the innermost object or array.
    fn start(&mut self) {
        if let Some(key) = self.keys.get_mut(self.depth - 1) {
            key.clear();
        }
        self.text.clear();
    }

    fn keep(&mut self, byte: u8) {
        if self.text.len() < LONGEST {
            self.text.push(char::from(byte));
        }
    }

    /// Takes the value that ends here, if it is a count. A later one is of the whole reply so far.
    fn count(&mut self) {
        let (Some(keys), Ok(count)) = (self.keys.get(..self.depth), self.text.parse()) else {
            return;
        };
        let keys = keys.iter().map(String::as_str);
        let keys: Vec<&str> = keys.filter(|key| !key.is_empty()).collect();
        let keys = match keys.as_slice() {
            ["message" | "response", inner @ ..] => inner,
            all => all,
        };
        let known = match keys {
            ["usage", "prompt_tokens"]
            | ["usageMetadata", "promptTokenCount"]
            | ["prompt_eval_count"] => &mut self.prompt,
            ["usage", "input_tokens"] => &mut self.input[0],
            ["usage", "cache_creation_input_tokens"] => &mut self.input[1],
            ["usage", "cache_read_input_tokens"] => &mut self.input[2],
            ["usage", "output_tokens" | "completion_tokens"]
            | ["usageMetadata", "candidatesTokenCount"]
            | ["eval_count"] => &mut self.output,
            ["usageMetadata", "thoughtsTokenCount"] => &mut self.thoughts,
            _ => return,
        };
        *known = Some(count);
    }
}

fn sum<const N: usize>(counts: [Option<u64>; N]) -> Option<u64> {
    let known = counts.into_iter().flatten();
    known.reduce(u64::saturating_add)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn read(reply: &str) -> (Option<u64>, Option<u64>) {
        let mut reader = ReplyReader::default();
        reader.read(reply.as_bytes());
        (reader.input(), reader.output())
    }

    const ANTHROPIC: &str = concat!(
        "event: message_start\n",
        r#"data: {"type":"message_start","message":{"model":"claude-opus-5-6","content":[],"usage":{"input_tokens":25,"cache_creation_input_tokens":100,"cache_read_input_tokens":2000,"cache_creation":{"ephemeral_5m_input_tokens":100},"output_tokens":1}}}"#,
        "\n\nevent: ping\ndata: {\"type\": \"ping\"}\n\nevent: content_block_delta\n",
        r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"{\"usage\":{\"input_tokens\":7}}"}}"#,
        "\n\nevent: message_delta\n",
        r#"data: {"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"input_tokens":null,"output_tokens":15}}"#,
        "\n\nevent: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
    );

    const GEMINI: &str = r#"[{
  "candidates": [ { "content": { "parts": [ { "text": "Hi" } ] }, "tokenCount": 3 } ],
  "usageMetadata": { "promptTokenCount": 8, "totalTokenCount": 8 }
}
,
{
  "usageMetadata": { "promptTokenCount": 8, "candidatesTokenCount": 40, "thoughtsTokenCount": 60, "totalTokenCount": 108,
    "promptTokensDetails": [ { "modality": "TEXT", "tokenCount": 9 } ] }
}
]"#;

    #[test]
    fn each_provider_counts_its_tokens() {
        let openai = concat!(
            r#"data: {"choices":[{"delta":{"content":"usage"}}],"usage":null}"#,
            "\n\n",
            r#"data: {"choices":[],"usage":{"prompt_tokens":19,"completion_tokens":10,"prompt_tokens_details":{"cached_tokens":4}}}"#,
            "\n\ndata: [DONE]\n\n",
        );
        let responses = r#"data: {"type":"response.completed","response":{"output":[{"usage":{"input_tokens":1}}],"usage":{"input_tokens":36,"input_tokens_details":{"cached_tokens":2},"output_tokens":87}}}"#;
        let ollama = "{\"message\":{\"content\":\"a\"},\"done\":false}\n{\"done\":true,\"prompt_eval_count\":26,\"eval_count\":298}\n";
        let whole = r#"{"id":"msg_1","content":[{"type":"text","text":"Hi"}],"usage":{"input_tokens":5,"output_tokens":6}}"#;
        let claude_behind_openai = r#"{"usage":{"prompt_tokens":2125,"cache_read_input_tokens":2000,"cache_creation_input_tokens":100,"completion_tokens":15}}"#;
        for (reply, input, output) in [
            (ANTHROPIC, 2125, 15),
            (claude_behind_openai, 2125, 15),
            (openai, 19, 10),
            (responses, 36, 87),
            (GEMINI, 8, 100),
            (ollama, 26, 298),
            (whole, 5, 6),
        ] {
            assert_eq!(read(reply), (Some(input), Some(output)), "{reply}");
        }
    }

    #[test]
    fn a_reply_without_counts_has_none() {
        for reply in [
            "",
            "upstream error",
            r#"{"error":{"message":"overloaded"}}"#,
            r#"{"usage":{"input_tokens":-1,"output_tokens":1.5}}"#,
            r#"{"usage":{"input_tokens":123456789012345678901234567890123456}}"#,
            r#"{"content":[{"usage":{"input_tokens":1}}]}"#,
            r#"{"a":{"b":{"c":{"d":{"usage":{"input_tokens":1}}}}}}"#,
            "]}}{\"usage\"",
        ] {
            assert_eq!(read(reply), (None, None), "{reply}");
        }
    }

    #[test]
    fn an_mcp_server_has_answered_once_its_answer_is_whole() {
        let progress = r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{"result":{"error":1}}}"#;
        let asks = r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#;
        let before =
            format!(": keepalive\n\nid: 1\ndata: \n\ndata: {progress}\n\ndata: {asks}\n\n");
        let result =
            r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"done }"}]}}"#;
        let error = r#"{"error":{"code":-32603,"message":"no"},"id":1,"jsonrpc":"2.0"}"#;
        let streamed = format!("{before}event: message\ndata: {result}");
        for reply in [result, error, &streamed] {
            let (last, rest) = reply.as_bytes().split_last().unwrap();
            let mut reader = ReplyReader::default();
            reader.read(rest);
            assert!(!reader.has_answer(), "{reply}");
            reader.read(&[*last]);
            assert!(reader.has_answer(), "{reply}");
        }
    }

    proptest! {
        /// A reply gives the same counts however the network cuts it.
        #[test]
        fn where_a_reply_is_cut_changes_nothing(cuts in proptest::collection::vec(1_usize..90, 1..40)) {
            for reply in [ANTHROPIC, GEMINI] {
                let mut reader = ReplyReader::default();
                let mut rest = reply.as_bytes();
                for cut in &cuts {
                    let (now, later) = rest.split_at((*cut).min(rest.len()));
                    reader.read(now);
                    rest = later;
                }
                reader.read(rest);
                prop_assert_eq!((reader.input(), reader.output()), read(reply));
            }
        }

        /// It holds no more than its few keys, whatever the bytes.
        #[test]
        fn any_bytes_are_read_in_constant_memory(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
            let mut reader = ReplyReader::default();
            reader.read(&bytes);
            let held = reader.keys.iter().chain([&reader.text]);
            for held in held {
                prop_assert!(held.chars().count() <= LONGEST);
            }
        }
    }
}
