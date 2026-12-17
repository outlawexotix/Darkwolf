use darkwolf_providers::{anthropic::Anthropic, openai::OpenAi, Error, Event, SseStream};

const STREAM: &str = "\u{feff}: ping\r\nunknown: ignored\r\ndata: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hi 🐺\"},\"finish_reason\":null}]}\r\n\r\ndata: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\r\n\r\ndata: [DONE]\r\n\r\n";

#[test]
fn handles_every_split_including_utf8_and_crlf() {
    let bytes = STREAM.as_bytes();
    for split in 0..=bytes.len() {
        let mut stream = SseStream::new(OpenAi::default());
        let mut events = stream.push(&bytes[..split]).unwrap();
        events.extend(stream.push(&bytes[split..]).unwrap());
        stream.finish().unwrap();
        assert_eq!(
            events,
            vec![Event::Text("Hi 🐺".into()), Event::Done],
            "split {split}"
        );
    }
    let mut stream = SseStream::new(OpenAi::default());
    let mut events = Vec::new();
    for byte in bytes {
        events.extend(stream.push(&[*byte]).unwrap());
    }
    stream.finish().unwrap();
    assert_eq!(events, vec![Event::Text("Hi 🐺".into()), Event::Done]);
}

#[test]
fn handles_cr_newlines_and_multiline_data() {
    let mut stream = SseStream::new(OpenAi::default());
    let payload = b"data: {\"choices\":\rdata: [{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\r\rdata: [DONE]\r\r";
    assert_eq!(stream.push(payload).unwrap(), vec![Event::Done]);
    stream.finish().unwrap();
}

#[test]
fn anthropic_frames_work_across_every_boundary() {
    let frames = [
        "event: ignored\nevent: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"role\":\"assistant\",\"content\":[]}}\n\n",
        "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"🐺\"}}\n\n",
        "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\n",
        "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
    ];
    let bytes = frames.concat().into_bytes();
    for split in 0..=bytes.len() {
        let mut stream = SseStream::new(Anthropic::default());
        let mut events = stream.push(&bytes[..split]).unwrap();
        events.extend(stream.push(&bytes[split..]).unwrap());
        stream.finish().unwrap();
        assert_eq!(
            events,
            vec![Event::Text("🐺".into()), Event::Done],
            "split {split}"
        );
    }
}

#[test]
fn invalid_truncated_oversized_and_cancelled_streams_fail_closed() {
    let mut stream = SseStream::new(OpenAi::default());
    assert_eq!(stream.push(b"data: \xff\n\n"), Err(Error::Malformed));
    assert_eq!(stream.push(b"data: [DONE]\n\n"), Err(Error::Failed));
    let mut stream = SseStream::new(OpenAi::default());
    stream.push(b"data: partial").unwrap();
    assert_eq!(stream.finish(), Err(Error::Malformed));
    let mut stream = SseStream::new(OpenAi::default());
    for _ in 0..16 {
        stream.push(&vec![b'x'; 65_536]).unwrap();
    }
    assert_eq!(stream.push(b"x"), Err(Error::Malformed));
    let mut stream = SseStream::new(OpenAi::default());
    assert_eq!(stream.push(&vec![b'x'; 65_537]), Err(Error::Malformed));
    let mut stream = SseStream::new(OpenAi::default());
    stream.cancel();
    assert_eq!(stream.push(b"data: [DONE]\n\n"), Err(Error::Cancelled));
}
