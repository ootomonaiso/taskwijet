//! ローカル HTTP 制御API（`std::net` のみ・追加依存なし）。
//!
//! `http_port > 0` のとき、`run_window` が起動時にこのサーバをバックグラウンド
//! スレッドで立てる。`127.0.0.1` 限定で待ち受け、ウィジェットの表示内容を
//! 外部から JSON で更新できる。
//!
//! | メソッド | パス | 説明 |
//! |---|---|---|
//! | `POST` | `/state` | body の JSON（state.json と同形）で表示を更新。ファイル不要・即再描画 |
//! | `DELETE` | `/state` | HTTP 制御を解除し、state.json/フォールバック表示へ戻す |
//! | `GET` | `/state` | 直近 push した JSON を返す（未 push なら空） |
//! | `GET` | `/healthz`・`/` | 稼働確認（`{"ok":true}`） |
//!
//! 認証: config の `http_token` が非空なら、`X-Token` ヘッダまたは `?t=` クエリで
//! 一致が必要（不一致・欠落は 403）。空なら 127.0.0.1 限定で無認証。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::engine::WM_PUSH;
use crate::log;

/// 127.0.0.1:port で待ち受けるスレッドを起動する。失敗してもアプリ本体は動き続ける。
pub(crate) fn start(port: u16, token: String, hwnd_raw: isize) {
    std::thread::spawn(move || {
        let addr = format!("127.0.0.1:{port}");
        let listener = match TcpListener::bind(&addr) {
            Ok(l) => l,
            Err(e) => {
                log(&format!("http: bind {addr} failed: {e}"));
                return;
            }
        };
        log(&format!("http: listening on http://{addr}"));
        // 接続ごとにスレッドを立てる（1本の遅い接続が他をブロックしないように）。
        for stream in listener.incoming() {
            match stream {
                Ok(s) => {
                    let token = token.clone();
                    std::thread::spawn(move || {
                        // 読み取りタイムアウト。行儀の悪い/中断された接続を無限待ちしない。
                        let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(10)));
                        let mut s = s;
                        if let Err(e) = handle(&mut s, &token, hwnd_raw) {
                            log(&format!("http: {e}"));
                        }
                    });
                }
                Err(e) => log(&format!("http: accept: {e}")),
            }
        }
    });
}

fn handle(s: &mut TcpStream, token: &str, hwnd_raw: isize) -> std::io::Result<()> {
    // --- ヘッダ終端(\r\n\r\n)まで読む ---
    let mut buf: Vec<u8> = Vec::with_capacity(2048);
    let mut tmp = [0u8; 2048];
    let header_end = loop {
        let n = s.read(&mut tmp)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > 64 * 1024 {
            respond(s, 431, "{\"ok\":false,\"error\":\"headers too large\"}");
            return Ok(());
        }
    };

    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = head.split("\r\n");
    let req_line = lines.next().unwrap_or("");
    let mut rp = req_line.split_whitespace();
    let method = rp.next().unwrap_or("");
    let target = rp.next().unwrap_or("");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    // --- ヘッダ走査（Content-Length / X-Token / Expect）---
    let mut content_len = 0usize;
    let mut hdr_token: Option<String> = None;
    let mut expect_continue = false;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim();
            if k == "content-length" {
                content_len = v.parse().unwrap_or(0);
            } else if k == "x-token" {
                hdr_token = Some(v.to_string());
            } else if k == "expect" && v.to_ascii_lowercase().contains("100-continue") {
                expect_continue = true;
            }
        }
    }

    // CORS プリフライトは認証前に即返す（ブラウザから fetch できるように）。
    if method == "OPTIONS" {
        let msg = "HTTP/1.1 204 No Content\r\n\
                   Access-Control-Allow-Origin: *\r\n\
                   Access-Control-Allow-Methods: GET, POST, DELETE, OPTIONS\r\n\
                   Access-Control-Allow-Headers: Content-Type, X-Token\r\n\
                   Content-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = s.write_all(msg.as_bytes());
        return Ok(());
    }

    // Expect: 100-continue のクライアント（.NET/一部の curl）は、サーバが
    // 「100 Continue」を返すまで body を送らない。先に応答してデッドロックを避ける。
    if expect_continue && content_len > 0 {
        let _ = s.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        let _ = s.flush();
    }

    // --- 残りの body を読む ---
    let mut body: Vec<u8> = buf[header_end..].to_vec();
    while body.len() < content_len {
        let n = s.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    if body.len() > content_len {
        body.truncate(content_len);
    }

    // --- 認証（token 非空のときのみ）---
    if !token.is_empty() {
        let qtok = query_param(query, "t");
        let ok = hdr_token.as_deref() == Some(token) || qtok.as_deref() == Some(token);
        if !ok {
            respond(s, 403, "{\"ok\":false,\"error\":\"forbidden\"}");
            return Ok(());
        }
    }

    // --- ルーティング ---
    match (method, path) {
        ("POST", "/state") => {
            let raw = String::from_utf8_lossy(&body).into_owned();
            if crate::apply_pushed_state(&raw) {
                let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
                unsafe {
                    let _ = PostMessageW(hwnd, WM_PUSH, WPARAM(0), LPARAM(0));
                }
                respond(s, 200, "{\"ok\":true}");
            } else {
                respond(s, 400, "{\"ok\":false,\"error\":\"invalid json\"}");
            }
        }
        ("DELETE", "/state") => {
            crate::clear_pushed();
            let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
            unsafe {
                let _ = PostMessageW(hwnd, WM_PUSH, WPARAM(0), LPARAM(0));
            }
            respond(s, 200, "{\"ok\":true}");
        }
        ("GET", "/state") => {
            let raw = crate::pushed_raw().unwrap_or_else(|| "{\"widgets\":[]}".into());
            respond(s, 200, &raw);
        }
        ("GET", "/healthz") | ("GET", "/") => respond(s, 200, "{\"ok\":true}"),
        _ => respond(s, 404, "{\"ok\":false,\"error\":\"not found\"}"),
    }
    Ok(())
}

fn respond(s: &mut TcpStream, code: u16, body: &str) {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        431 => "Request Header Fields Too Large",
        _ => "OK",
    };
    let msg = format!(
        "HTTP/1.1 {code} {reason}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = s.write_all(msg.as_bytes());
    let _ = s.flush();
}

/// `haystack` 内で最初に `needle` が現れる位置。
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// `a=1&t=xyz` から指定キーの値を取り出す（最小の URL デコードのみ）。
fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.replace("%20", " "));
            }
        }
    }
    None
}
