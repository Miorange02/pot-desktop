// One-shot loopback fixture shared by provider and desktop media tests.
use std::{
    io::{Read, Write},
    net::TcpListener,
    time::Duration,
};
pub fn serve_bytes(
    status: &'static str,
    media: &'static str,
    data: Vec<u8>,
    gzip: bool,
) -> (String, std::thread::JoinHandle<String>) {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/test", socket.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        let (mut conn, _) = socket.accept().unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut bytes = vec![];
        let mut buffer = [0u8; 8192];
        loop {
            let n = conn.read(&mut buffer).unwrap();
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..n]);
            if let Some(pos) = bytes.windows(4).position(|x| x == b"\r\n\r\n") {
                let hdr = String::from_utf8_lossy(&bytes[..pos]).to_lowercase();
                let len: usize = hdr
                    .lines()
                    .find_map(|s| s.strip_prefix("content-length: "))
                    .unwrap_or("0")
                    .parse()
                    .unwrap();
                if bytes.len() >= pos + 4 + len {
                    break;
                }
            }
        }
        let enc = if gzip {
            "Content-Encoding: gzip\r\n"
        } else {
            ""
        };
        write!(conn,"HTTP/1.1 {status}\r\nContent-Type: {media}\r\n{enc}Content-Length: {}\r\nConnection: close\r\n\r\n",data.len()).unwrap();
        let _ = conn.write_all(&data);
        String::from_utf8(bytes).unwrap()
    });
    (url, handle)
}
