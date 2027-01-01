//! The request and response code both loopback servers share: request heads and persistent connections, content
//! types, single ranges, file bodies, plain and JSON replies. A connection is bounded on both sides: no whole request
//! head or POST body within `IDLE_BOUND`, or a reply write the client takes none of within `WRITE_BOUND`, closes it.
//! Every wait of a request on the file system of its file, by either server, is `file_wait`, which bounds nothing and logs a
//! slow one once it has ended.

use std::path::Path;

use anyhow::Result;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const READ_CHUNK: usize = 64 * 1024;

/// How long a connection waits for a request's whole head, from the wait's start: a new connection's first and a kept
/// connection's next. A head sent a byte at a time gets no longer than one sent whole. A remote
/// window reaches these servers through one ssh login per connection (ADR 0035, `pipe_one`), so a connection carries a
/// page's requests one after another, and one left idle ends here rather than when the browser drops it.
const IDLE_BOUND: std::time::Duration = std::time::Duration::from_secs(30);

/// How long one write of a reply (its head, or up to `READ_CHUNK` bytes of its body) may take. It bounds a client that
/// stops reading, which would otherwise hold the task and a remote window's ssh login for as long as it keeps the
/// socket open. A client taking a chunk in 30 s (about 2 KiB/s) is never cut, however long the whole reply takes.
const WRITE_BOUND: std::time::Duration = std::time::Duration::from_secs(30);

/// A wait on a served file's file system longer than this is told in the daemon's log.
pub(crate) const FILE_SLOW: std::time::Duration = std::time::Duration::from_secs(30);

/// The answer of `wait`, a request's `what` (its open, with the path's resolution, its length, a seek or a read) on the
/// served file `name`, however long the file system takes. One that took longer than `FILE_SLOW` is told by one warning,
/// after it has ended. It is never given up: a client answered early asks for its next file, and each file asked for on a
/// stalled share would hold one more blocking thread and its descriptors until the daemon has none left.
pub(crate) async fn file_wait<T>(name: &str, what: &'static str, wait: impl std::future::Future<Output = T>) -> T {
    let began = tokio::time::Instant::now();
    sot_platform::hold_point_async!("pages.file", name);
    let answer = wait.await;
    let took = began.elapsed();
    if took > FILE_SLOW {
        let name = name.to_string();
        // The log can be on the share that stalled. So nothing is written while the wait is held, and then on a blocking
        // thread, with the reply not waiting for it: a runtime thread held by its log stops every request of the daemon.
        tokio::task::spawn_blocking(move || {
            tracing::warn!(file = name, wait = what, "page server: the file system took {:.1} s to answer", took.as_secs_f64());
        });
    }
    answer
}

/// `bytes` on `stream`, ending in `TimedOut` when the client takes none of it within `WRITE_BOUND`.
async fn send<S: AsyncWrite + Unpin>(stream: &mut S, bytes: &[u8]) -> std::io::Result<()> {
    tokio::time::timeout(WRITE_BOUND, stream.write_all(bytes))
        .await
        .unwrap_or_else(|_| Err(std::io::ErrorKind::TimedOut.into()))
}

/// One request's head, as both servers read it.
pub(crate) struct Request {
    pub(crate) method: String,
    pub(crate) target: String,
    pub(crate) range: Option<String>,
    pub(crate) cookie: Option<String>,
    pub(crate) host: Option<String>,
    pub(crate) origin: Option<String>,
    pub(crate) content_length: Option<usize>,
    pub(crate) transfer_encoding: bool,
    /// A script of the page reads the file itself (`fetch`, an event source), by the browser's word; a browser that says nothing of it
    /// counts as loading the page's own picture, style, script or document.
    pub(crate) by_script: bool,
    /// Whether the connection carries the next request after this one's reply: an HTTP/1.1 request that neither says
    /// `Connection: close` nor has an unread body. Only site POSTs consume a body.
    pub(crate) keep: bool,
}

/// The next request head on `stream`. `buf` holds what was read past the previous head and keeps what is read past
/// this one. `None` when the client closes, sends no whole head within `IDLE_BOUND`, or sends a head past 16 KiB (answered 431).
pub(crate) async fn read_request<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    buf: &mut Vec<u8>,
) -> Result<Option<Request>> {
    let deadline = tokio::time::Instant::now() + IDLE_BOUND;
    let end = loop {
        if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        if buf.len() > 16 * 1024 {
            // The head is never parsed, so its method is not known; the connection closes after this reply.
            write_simple(
                stream,
                "GET",
                "431 Request Header Fields Too Large",
                "headers too large",
                false,
            )
            .await?;
            return Ok(None);
        }
        let mut tmp = [0u8; 1024];
        let Ok(read) = tokio::time::timeout_at(deadline, stream.read(&mut tmp)).await else {
            return Ok(None);
        };
        let n = read?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&tmp[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    buf.drain(..end);
    let mut lines = head.split("\r\n");
    let mut parts = lines.next().unwrap_or("").split_whitespace();
    let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let mut request = Request {
        method, target, range: None, cookie: None, host: None, origin: None,
        content_length: None, transfer_encoding: false, by_script: false, keep: parts.next() == Some("HTTP/1.1"),
    };
    let (mut hosts, mut origins, mut lengths) = (0, 0, 0);
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
        match name.as_str() {
            "range" => request.range = Some(value.to_string()),
            "cookie" => request.cookie = Some(value.to_string()),
            "host" => { hosts += 1; request.host = Some(value.to_string()); }
            "origin" => { origins += 1; request.origin = Some(value.to_string()); }
            "sec-fetch-dest" => request.by_script = value.eq_ignore_ascii_case("empty"),
            "connection" if value.split(',').any(|t| t.trim().eq_ignore_ascii_case("close")) => request.keep = false,
            "transfer-encoding" => { request.transfer_encoding = true; request.keep = false; }
            "content-length" => {
                lengths += 1;
                request.content_length = (!value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| value.parse().unwrap_or(usize::MAX));
                if request.method != "POST" && value != "0" { request.keep = false; }
            }
            _ => {}
        }
    }
    if hosts != 1 || request.host.as_deref() == Some("") { request.host = None; }
    if origins != 1 { request.origin = None; }
    if lengths != 1 { request.content_length = None; }
    Ok(Some(request))
}

/// The page channel's body cap. No other page request consumes a body.
pub(crate) const MAX_BODY: usize = 4 * 1024;
/// The cap for a POST from a document holding the shared right: about 15 values of 4 KiB in one `shared.change`. The
/// cap follows the document, since the verb is not known until the body is read.
pub(crate) const SHARED_BODY: usize = 64 * 1024;

pub(crate) struct BodyRefusal {
    pub status: &'static str,
    pub code: &'static str,
    pub words: &'static str,
}

/// Consume exactly one bounded Content-Length body, retaining pipelined bytes for the next request.
/// A refused frame closes the connection: its unconsumed bytes can never become another request.
pub(crate) async fn read_body<S: AsyncRead + Unpin>(
    stream: &mut S,
    buf: &mut Vec<u8>,
    request: &Request,
    max: usize,
) -> Result<std::result::Result<Vec<u8>, BodyRefusal>> {
    let length = if request.transfer_encoding { None } else { request.content_length };
    let Some(length) = length else {
        return Ok(Err(BodyRefusal { status: "411 Length Required", code: "length_required", words: "one valid Content-Length is required; transfer encoding is not supported" }));
    };
    if length > max {
        let words = if max == MAX_BODY { "the page request body is over 4 KiB" } else { "the page request body is over 64 KiB" };
        return Ok(Err(BodyRefusal { status: "413 Content Too Large", code: "body_too_large", words }));
    }
    let read = async {
        while buf.len() < length {
            let mut chunk = [0; MAX_BODY];
            let want = (length - buf.len()).min(MAX_BODY);
            let n = stream.read(&mut chunk[..want]).await?;
            if n == 0 { return Ok::<_, std::io::Error>(false); }
            buf.extend_from_slice(&chunk[..n]);
        }
        Ok(true)
    };
    match tokio::time::timeout(IDLE_BOUND, read).await {
        Ok(Ok(true)) => Ok(Ok(buf.drain(..length).collect())),
        Ok(Ok(false)) => Ok(Err(BodyRefusal { status: "400 Bad Request", code: "bad_request", words: "the body ended before Content-Length bytes arrived" })),
        Ok(Err(error)) => Err(error.into()),
        Err(_) => Ok(Err(BodyRefusal { status: "408 Request Timeout", code: "bad_request", words: "the whole body did not arrive within 30 s" })),
    }
}

/// A page verb's JSON reply, never cached, with the pool cookie when authenticated by its secret.
pub(crate) async fn write_json<S: AsyncWrite + Unpin>(
    stream: &mut S, status: &str, value: &serde_json::Value, cookie: Option<&str>, keep: bool,
) -> Result<bool> {
    let body = serde_json::to_vec(value)?;
    let cookie = cookie.map(|c| format!("Set-Cookie: {c}\r\n")).unwrap_or_default();
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\n{cookie}{}\r\n",
        body.len(), connection_line(keep),
    );
    send(stream, head.as_bytes()).await?;
    // In pieces, so `WRITE_BOUND` is per `READ_CHUNK` as for a file: a large answer to a slow client is not cut.
    for piece in body.chunks(READ_CHUNK) {
        send(stream, piece).await?;
    }
    stream.flush().await?;
    Ok(keep)
}

/// The `Connection` line of a reply: none while the connection stays open (HTTP/1.1's default), else `close`.
fn connection_line(keep: bool) -> &'static str {
    if keep {
        ""
    } else {
        "Connection: close\r\n"
    }
}

/// Content-Type by extension: the static-site table, with a video named as `video_mime` decides.
/// Shared with `pages::site`; falls back to a generic stream type so the
/// browser still treats an unknown file as opaque bytes. Serving a video type
/// is still gated by `is_servable_video`, so this table serves nothing new.
pub(crate) fn content_type(path: &Path) -> &'static str {
    if let Some(mime) = path.to_str().and_then(sot_protocol::video_path::video_mime) {
        return mime;
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("json") | Some("map") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("eot") => "application/vnd.ms-fontobject",
        Some("wasm") => "application/wasm",
        Some("pdf") => "application/pdf",
        Some("txt") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// A plain-text reply. Returns `keep`: whether the connection carries the next request. A HEAD reply is the head
/// alone, with the Content-Length its body would have.
pub(crate) async fn write_simple<S: AsyncWrite + Unpin>(
    stream: &mut S,
    method: &str,
    status: &str,
    body: &str,
    keep: bool,
) -> Result<bool> {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n{}\r\n",
        body.len(),
        connection_line(keep)
    );
    send(stream, resp.as_bytes()).await?;
    if method != "HEAD" {
        send(stream, body.as_bytes()).await?;
    }
    stream.flush().await?;
    Ok(keep)
}

/// Whether a request's Host is the literal address `127.0.0.1` and a port, at any port: a window's proxy listens on a port
/// the system gave it and a browser's Host names that one. Every URL the daemon hands out has this form, so a name that
/// reaches a page listener (`localhost`, one a page's author rebinds to `127.0.0.1`) is no origin of a page it serves.
pub(crate) fn is_loopback_host(host: &str) -> bool {
    host.strip_prefix("127.0.0.1:").is_some_and(|port| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok())
}

/// The 421 for a request whose Host is not `is_loopback_host` (a missing or repeated one included), written and closing the
/// connection: `Some(false)`; `None` when the Host is the literal address and the request goes on.
pub(crate) async fn refuse_other_host<S: AsyncWrite + Unpin>(stream: &mut S, request: &Request) -> Result<Option<bool>> {
    if request.host.as_deref().is_some_and(is_loopback_host) {
        return Ok(None);
    }
    write_simple(stream, &request.method, "421 Misdirected Request", "this page is served only at an address of the form 127.0.0.1:<port>", false).await.map(Some)
}

/// A parsed single-range request against a body of known length.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RangeReq {
    /// No usable range: send the whole body.
    Full,
    /// Send bytes `start..=end`, both inside the body.
    Part { start: u64, end: u64 },
    /// The range starts past the end, or is inverted: 416.
    Unsatisfiable,
}

/// Parse a single `bytes=START-END` range (END optional, `bytes=-N` = last N).
/// Multipart or malformed ranges fall back to the full body.
pub(crate) fn parse_range(hdr: Option<&str>, total: u64) -> RangeReq {
    let last = total.saturating_sub(1);
    let mut start: u64 = 0;
    let mut end: u64 = last;
    let mut partial = false;
    if let Some(r) = hdr.and_then(|r| r.strip_prefix("bytes=")) {
        if !r.contains(',') {
            let (s, e) = r.split_once('-').unwrap_or(("", ""));
            match (s.parse::<u64>().ok(), e.parse::<u64>().ok()) {
                (Some(s), Some(e)) => {
                    start = s;
                    end = e.min(last);
                    partial = true;
                }
                (Some(s), None) => {
                    start = s;
                    partial = true;
                }
                (None, Some(suffix)) => {
                    start = total.saturating_sub(suffix);
                    partial = true;
                }
                _ => {}
            }
        }
    }
    if !partial {
        RangeReq::Full
    } else if start > end || start >= total {
        RangeReq::Unsatisfiable
    } else {
        RangeReq::Part { start, end }
    }
}

/// Send `file` (`name` in the log) on `stream` in answer to `request`: length and regular-file check come from fstat on
/// the open fd (never a second path lookup), a single `Range` is honoured, and
/// `Accept-Ranges: bytes` is always sent. `extra_headers` is zero or more
/// complete `Name: value\r\n` lines. A 0-byte file sends `Content-Length: 0`.
/// `script`, where it has any text, stands at that byte of the file, or at its end past it, as part of the body, which is then sent
/// whole whatever range is asked for.
/// Returns whether the connection carries the next request: not when the request
/// says so, nor when the body could not be sent whole (the file shrank, the write failed).
pub(crate) async fn serve_file<S: AsyncWrite + Unpin>(
    stream: &mut S,
    request: &Request,
    name: &str,
    mut file: tokio::fs::File,
    ctype: &str,
    extra_headers: &str,
    script: (u64, &str),
) -> Result<bool> {
    let keep = request.keep;
    let total = match file_wait(name, "length", file.metadata()).await {
        Ok(m) if m.is_file() => m.len(),
        _ => {
            return write_simple(
                stream,
                &request.method,
                "404 Not Found",
                "no such file",
                keep,
            )
            .await
        }
    };
    let place = script.0.min(total);
    let mut script = Some(script.1).filter(|text| !text.is_empty());
    let range = request.range.as_deref().filter(|_| script.is_none());
    let (start, len, partial) = match parse_range(range, total) {
        RangeReq::Full => (0, total, None),
        RangeReq::Part { start, end } => (start, end - start + 1, Some(end)),
        RangeReq::Unsatisfiable => {
            let resp = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\n{}\r\n",
                connection_line(keep)
            );
            send(stream, resp.as_bytes()).await?;
            stream.flush().await?;
            return Ok(keep);
        }
    };
    let status = if partial.is_some() { "206 Partial Content" } else { "200 OK" };
    let mut header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n{extra_headers}{}",
        len + script.map_or(0, str::len) as u64,
        connection_line(keep)
    );
    if let Some(end) = partial {
        header.push_str(&format!("Content-Range: bytes {start}-{end}/{total}\r\n"));
    }
    header.push_str("\r\n");
    send(stream, header.as_bytes()).await?;

    if request.method == "HEAD" {
        stream.flush().await?;
        return Ok(keep);
    }

    // Stream the requested slice.
    if start > 0 {
        use tokio::io::AsyncSeekExt;
        file_wait(name, "seek", file.seek(std::io::SeekFrom::Start(start))).await?;
    }
    let mut remaining = len;
    let mut chunk = vec![0u8; READ_CHUNK];
    loop {
        if let Some(text) = script.take_if(|_| len - remaining == place) {
            if send(stream, text.as_bytes()).await.is_err() {
                return Ok(false);
            }
        }
        if remaining == 0 {
            break;
        }
        let up_to = if script.is_some() { place - (len - remaining) } else { remaining };
        let want = up_to.min(READ_CHUNK as u64) as usize;
        let n = file_wait(name, "read", file.read(&mut chunk[..want])).await?;
        if n == 0 {
            break;
        }
        // A broken pipe here just means the browser closed the connection
        // (seeked away / paused), and a timeout that it stopped reading — not errors worth surfacing.
        if send(stream, &chunk[..n]).await.is_err() {
            return Ok(false);
        }
        remaining -= n as u64;
    }
    stream.flush().await.ok();
    Ok(keep && remaining == 0)
}

#[cfg(test)]
#[path = "http_range_tests.rs"]
mod range_tests;

#[cfg(test)]
#[path = "http_keep_tests.rs"]
mod keep_tests;
