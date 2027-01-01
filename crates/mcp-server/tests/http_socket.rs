//! Loopback socket smoke test for the Streamable HTTP transport (docs/07 §2.2,
//! docs/16 §7). Binds an ephemeral 127.0.0.1 port and exercises the real
//! std TCP path: token rejection, authenticated initialize, and JSON response.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use mcp_server::{EmptyRegistry, McpHttpConfig, McpHttpEndpoint, McpSession};

fn enabled_config() -> McpHttpConfig {
    McpHttpConfig {
        enabled: true,
        bind_host: "127.0.0.1".to_string(),
        token: "socket-secret".to_string(),
        origin_allowlist: Vec::new(),
        max_body_bytes: 4096,
        rate_limit_per_minute: 100,
    }
}

fn send_request(stream: &mut TcpStream, authorization: Option<&str>, body: &str) -> (u16, String) {
    let auth = authorization
        .map(|value| format!("Authorization: {value}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\n{auth}Content-Length: {}\r\nContent-Type: application/json\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("write request");
    stream.flush().expect("flush");

    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buffer.extend_from_slice(&chunk[..n]);
                if let Some(headers_end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = &buffer[..headers_end];
                    let length = headers
                        .split(|b| *b == b'\n')
                        .find_map(|line| {
                            let lower = String::from_utf8_lossy(line).to_lowercase();
                            lower
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    let body_start = headers_end + 4;
                    if buffer.len() >= body_start + length {
                        break;
                    }
                }
            }
            Err(_) => break,
        }
    }

    let text = String::from_utf8_lossy(&buffer).into_owned();
    let status = text
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(0);
    (status, text)
}

#[test]
fn loopback_endpoint_rejects_missing_token_and_accepts_valid_token() {
    let config = enabled_config();
    let listener = TcpListener::bind("127.0.0.1:0").expect("ephemeral loopback port");
    let local_addr = listener.local_addr().expect("local addr");
    let endpoint = McpHttpEndpoint::new(config, |_| McpSession::new(EmptyRegistry));
    std::thread::spawn(move || mcp_server::serve(listener, endpoint));

    let mut unauthenticated = TcpStream::connect(local_addr).expect("connect");
    let (status, _) = send_request(
        &mut unauthenticated,
        None,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
    );
    assert_eq!(status, 401);

    let mut authenticated = TcpStream::connect(local_addr).expect("connect");
    let (status, body) = send_request(
        &mut authenticated,
        Some("Bearer socket-secret"),
        r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
    );
    assert_eq!(status, 200);
    assert!(body.contains("protocolVersion"));
}
