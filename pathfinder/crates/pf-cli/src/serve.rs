use std::{
    error::Error,
    fs,
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    thread,
};

/// Serve the build output over HTTP so the viewer can poll `design.json`.
///
/// The viewer is a single self-contained page plus that one graph, so this is
/// deliberately the smallest server that can deliver them: GET of a plain file
/// name in the output directory, no subtrees, no caching, no keep-alive. A
/// build directory is somewhere to publish artifacts from, not a web root to
/// explore, and a live preview that is one dependency lighter is worth more
/// here than any of the features a real server would add.
pub fn serve(address: &str, root: &Path) -> Result<SocketAddr, Box<dyn Error>> {
    let listener = TcpListener::bind(address)?;
    let bound = listener.local_addr()?;
    let root = root.to_path_buf();
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let root = root.clone();
                    thread::spawn(move || {
                        if let Err(error) = answer(stream, &root) {
                            // A browser that navigates away mid-response is normal.
                            if error.kind() != std::io::ErrorKind::BrokenPipe {
                                eprintln!("serve: {error}");
                            }
                        }
                    });
                }
                Err(error) => eprintln!("serve: {error}"),
            }
        }
    });
    Ok(bound)
}

/// A bare port number is the common case, so accept it as loopback.
pub fn address(value: &str) -> String {
    match value.parse::<u16>() {
        Ok(port) => format!("127.0.0.1:{port}"),
        Err(_) => value.to_owned(),
    }
}

fn answer(mut stream: TcpStream, root: &Path) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    // Headers are read to the blank line so the client sees a response rather
    // than a connection reset while it is still writing the request.
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim_end().is_empty() {
            break;
        }
    }
    let mut parts = request.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    let head = method == "HEAD";
    if method != "GET" && !head {
        return respond(&mut stream, 405, "text/plain; charset=utf-8", b"", head);
    }
    let name = match target.split(['?', '#']).next().unwrap_or_default() {
        "" | "/" => "index.html",
        path => path.trim_start_matches('/'),
    };
    match read(root, name) {
        Some(body) => respond(&mut stream, 200, content_type(name), &body, head),
        None => respond(&mut stream, 404, "text/plain; charset=utf-8", b"", head),
    }
}

/// One path component, so a request can only ever name a published artifact.
fn read(root: &Path, name: &str) -> Option<Vec<u8>> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', '%']) {
        return None;
    }
    let path: PathBuf = root.join(name);
    path.is_file().then(|| fs::read(&path).ok()).flatten()
}

fn content_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
    head: bool,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        _ => "Method Not Allowed",
    };
    // Every response is a fresh read of the file: a watched build changes under
    // the viewer, and a cached graph is a stale drawing.
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if !head {
        stream.write_all(body)?;
    }
    stream.flush()
}
