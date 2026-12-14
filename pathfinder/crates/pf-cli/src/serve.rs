use std::{
    error::Error,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};

use crate::{
    comments::{Refused, Store},
    editor::{Editor, Open},
    relay::{self, Relay},
    requests,
};

/// What a server on this machine does for its reader beyond serving the
/// build: keep their comments, open a file in their editor, and serve the
/// converted datasheets a library keeps.
pub struct Local {
    pub comments: Option<Store>,
    pub editor: Option<Editor>,
    /// A library whose `datasheets/` is served read-only, under the same
    /// path: the library explorer's links to the copies it keeps.
    pub library: Option<Arc<crate::explore::Explorer>>,
    /// The library explorer's requests: parts to add or repair, each given
    /// to a session.
    pub requests: Option<requests::Store>,
    /// The relay between an agent (`pf mcp`) and the viewer the person has
    /// open, under `/agent`: see [`crate::relay`].
    pub relay: Option<Relay>,
}

/// Serve the build output over HTTP so the viewer can poll `design.json`,
/// and, where `local` is given, keep the comments its reader writes and open
/// what they read in their editor.
///
/// The viewer is a single self-contained page plus that one graph, so this is
/// deliberately the smallest server that can deliver them: GET of a plain file
/// name in the output directory, no subtrees, no caching, no keep-alive. A
/// build directory is somewhere to publish artifacts from, not a web root to
/// explore, and a live preview that is one dependency lighter is worth more
/// here than any of the features a real server would add.
///
/// The comments are the one thing it writes, under `/comments`: see
/// [`crate::comments`]. Writing one, starting a session from it, or opening a
/// file under `/editor` is accepted only from this machine and from a page
/// this server served.
pub fn serve(
    address: &str,
    root: &Path,
    local: Option<Local>,
) -> Result<SocketAddr, Box<dyn Error>> {
    let mount = Arc::new(Mount {
        root: root.to_path_buf(),
        local,
    });
    serve_site(address, Arc::new(mount))
}

/// One directory a server answers from, and what it does there for its
/// reader beyond serving the files.
pub struct Mount {
    pub root: PathBuf,
    pub local: Option<Local>,
}

/// What a server serves: the mount a path is under, and the requests it
/// answers itself before any mount. `pf watch` is one mount at the root;
/// `pf develop` is a workspace of one per design and per library, beside its
/// own page and API.
pub trait Site: Send + Sync + 'static {
    /// The mount `path` is under, and the path below it.
    fn mount<'a>(&self, path: &'a str) -> Option<(Arc<Mount>, &'a str)>;
    /// Whether the site answers a request for `path` itself, before any
    /// mount.
    fn claims(&self, _path: &str) -> bool {
        false
    }
    /// A request the site claims, guarded as a mount's local requests are.
    fn answer(&self, _request: &Request, path: &str) -> Answer {
        Err(Refused::new(404, format!("there is no {path}")))
    }
}

/// One mount at the root.
impl Site for Arc<Mount> {
    fn mount<'a>(&self, path: &'a str) -> Option<(Arc<Mount>, &'a str)> {
        Some((self.clone(), path))
    }
}

/// Serve a site until the process ends.
pub fn serve_site(address: &str, site: Arc<dyn Site>) -> Result<SocketAddr, Box<dyn Error>> {
    let listener = TcpListener::bind(address)?;
    let bound = listener.local_addr()?;
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let site = site.clone();
                    thread::spawn(move || {
                        if let Err(error) = answer(stream, site.as_ref()) {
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

/// The most a request body may hold: a comment and the lines it quotes.
const MAX_BODY: usize = 1 << 20;
fn body_limit(target: &str) -> usize {
    // Eight MiB of image bytes, base64 encoded in a JSON object.
    if target == "/pictures" || (target.starts_with("/libraries/") && target.ends_with("/pictures"))
    {
        11 << 20
    } else {
        MAX_BODY
    }
}

pub struct Request {
    pub method: String,
    pub target: String,
    pub host: Option<String>,
    origin: Option<String>,
    /// `Sec-Fetch-Site`: whether a browser sent this from the page's own
    /// origin, which a read that takes something has to know.
    fetch_site: Option<String>,
    json: bool,
    body: Vec<u8>,
    /// Whether it came from this machine.
    here: bool,
    /// The path of the mount it is for, empty for one at the root: what an
    /// address the page reaches it at starts with.
    mount: String,
}

fn read_request(stream: &TcpStream) -> std::io::Result<Request> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let (mut host, mut origin, mut fetch_site, mut json, mut length) =
        (None, None, None, false, 0usize);
    // Headers are read to the blank line so the client sees a response rather
    // than a connection reset while it is still writing the request.
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim_end().is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "host" => host = Some(value.to_owned()),
            "origin" => origin = Some(value.to_owned()),
            "sec-fetch-site" => fetch_site = Some(value.to_owned()),
            "content-type" => json = value.split(';').next() == Some("application/json"),
            "content-length" => length = value.parse().unwrap_or(usize::MAX),
            _ => {}
        }
    }
    let mut body = vec![];
    let limit = body_limit(&target);
    if length > 0 && length <= limit {
        body.resize(length, 0);
        reader.read_exact(&mut body)?;
    }
    Ok(Request {
        method,
        target,
        host,
        origin,
        fetch_site,
        json,
        here: stream.peer_addr()?.ip().is_loopback(),
        mount: String::new(),
        body: if length > limit {
            vec![0; limit + 1]
        } else {
            body
        },
    })
}

fn answer(mut stream: TcpStream, site: &dyn Site) -> std::io::Result<()> {
    let mut request = read_request(&stream)?;
    let head = request.method == "HEAD";
    let target = request.target.clone();
    let whole = target.split(['?', '#']).next().unwrap_or_default();
    if site.claims(whole) {
        let answered = guard(&request, request.here).and_then(|()| site.answer(&request, whole));
        let (status, content_type, body) = reply(answered, false);
        return respond(&mut stream, status, content_type, &body, head);
    }
    let Some((mount, path)) = site.mount(whole) else {
        return respond(&mut stream, 404, "text/plain; charset=utf-8", b"", head);
    };
    request.mount = whole[..whole.len() - path.len()].to_owned();
    let (root, local) = (mount.root.as_path(), mount.local.as_ref());
    let under = |root: &str| path == root || path.starts_with(&format!("{root}/"));
    let (comments, requests, agent) = (under("/comments"), under("/requests"), under("/agent"));
    if let (Some(local), true) = (
        local,
        comments || requests || agent || path == "/editor" || path == "/pictures",
    ) {
        let answered = guard(&request, request.here).and_then(|()| {
            if path == "/pictures" {
                if request.method != "POST" {
                    return Err(Refused::new(405, "Use POST to attach a picture"));
                }
                let library = local
                    .library
                    .as_deref()
                    .ok_or_else(|| Refused::new(404, "No library"))?;
                let file = crate::pictures::attach(&library.root, body(&request)?)?;
                json(serde_json::json!({"file":file}))
            } else if comments {
                let store = (local.comments.as_ref())
                    .ok_or_else(|| Refused::new(404, "this page keeps no comments"))?;
                api(store, &request, path)
            } else if agent {
                let relay = (local.relay.as_ref())
                    .ok_or_else(|| Refused::new(404, "this page relays no agent"))?;
                relayed(relay, &request, path)
            } else if requests {
                let store = (local.requests.as_ref())
                    .ok_or_else(|| Refused::new(404, "this page takes no requests"))?;
                asked(store, &request, path)
            } else {
                editor(local.editor.as_ref(), &request)
            }
        });
        let (status, content_type, body) = reply(answered, agent);
        return respond(&mut stream, status, content_type, &body, head);
    }
    if request.method != "GET" && !head {
        return respond(&mut stream, 405, "text/plain; charset=utf-8", b"", head);
    }
    if let (Some(library), Some(rest)) = (
        local.and_then(|local| local.library.as_deref()),
        path.strip_prefix("/pictures/"),
    ) {
        let names = rest.split('/').map(decode).collect::<Option<Vec<_>>>();
        return match names.and_then(|names| crate::pictures::read(&library.root, &names)) {
            Some((mime, bytes)) => respond(&mut stream, 200, mime, &bytes, head),
            None => respond(&mut stream, 404, "text/plain; charset=utf-8", b"", head),
        };
    }
    if let (Some(library), Some(rest)) = (
        local.and_then(|local| local.library.as_deref()),
        path.strip_prefix("/datasheets/"),
    ) {
        return match datasheet(&library.root, rest) {
            Some(body) => respond(&mut stream, 200, content_type(rest), &body, head),
            None => respond(&mut stream, 404, "text/plain; charset=utf-8", b"", head),
        };
    }
    let name = match path {
        "" | "/" => "index.html",
        path => path.trim_start_matches('/'),
    };
    let body = match local.and_then(|local| local.library.as_ref()) {
        Some(explorer) if name.starts_with("solid-") => explorer.drawing(name),
        _ => read(root, name),
    };
    match body {
        Some(body) => respond(&mut stream, 200, content_type(name), &body, head),
        None => respond(&mut stream, 404, "text/plain; charset=utf-8", b"", head),
    }
}

pub type Answer = Result<(&'static str, Vec<u8>), Refused>;

/// An answer as a status, its type and its body; an empty answer to the
/// relay is a poll that found no call.
fn reply(answered: Answer, relay: bool) -> (u16, &'static str, Vec<u8>) {
    match answered {
        Ok((_, body)) if relay && body.is_empty() => (204, "text/plain", body),
        Ok((content_type, body)) => (200, content_type, body),
        Err(refused) => (
            refused.status,
            "application/json",
            serde_json::json!({"error": refused.message})
                .to_string()
                .into_bytes(),
        ),
    }
}

pub fn json(value: serde_json::Value) -> Answer {
    Ok(("application/json", serde_json::to_vec(&value)?))
}

/// A page from anywhere on the web can send a request to a loopback port,
/// so a request that writes, or opens a file, is accepted only when it shows
/// it came from here: from this machine, named by a loopback host (so a name
/// rebound to 127.0.0.1 does not pass), from a page of that same origin when
/// a browser sends it, and as JSON, which a page of another origin cannot
/// send without asking first, and this server never says yes. A request that
/// reads is harmless: no other origin is allowed to read the answer.
fn guard(request: &Request, here: bool) -> Result<(), Refused> {
    if matches!(request.method.as_str(), "GET" | "HEAD") {
        return Ok(());
    }
    let host = request.host.as_deref().unwrap_or_default();
    let loopback_host = host
        .rsplit_once(':')
        .map_or(host, |(name, _)| name)
        .trim_matches(['[', ']']);
    let named_here = matches!(loopback_host, "127.0.0.1" | "localhost" | "::1");
    let origin = format!("http://{host}");
    if !here || !named_here || request.origin.as_deref().is_some_and(|o| o != origin) {
        return Err(Refused::new(403, "only this machine's viewer writes here"));
    }
    if !request.json {
        return Err(Refused::new(415, "send it as application/json"));
    }
    if request.body.len() > body_limit(&request.target) {
        return Err(Refused::new(413, "Request too large"));
    }
    Ok(())
}

/// `/editor`: which editor opens a file, and opening one in it.
fn editor(editor: Option<&Editor>, request: &Request) -> Answer {
    let editor = editor
        .ok_or_else(|| Refused::new(404, "no editor: give pf watch --editor, or set PF_EDITOR"))?;
    match request.method.as_str() {
        "GET" | "HEAD" => json(serde_json::json!({"name": editor.name()})),
        "POST" => {
            let at: Open = body(request)?;
            editor.open(&at)?;
            json(serde_json::json!({"opened": at.file, "line": at.line}))
        }
        method => Err(Refused::new(405, format!("{method} /editor is not served"))),
    }
}

/// A request under `/comments`, answered from the store.
fn api(store: &Store, request: &Request, path: &str) -> Answer {
    let host = request.host.as_deref().unwrap_or_default();
    let origin = format!("http://{host}{}", request.mount);
    let rest = path.trim_start_matches("/comments").trim_start_matches('/');
    match (request.method.as_str(), rest) {
        ("GET" | "HEAD", "") => json(store.list()?),
        ("GET" | "HEAD", "prompt") => {
            let query = request.target.split_once('?').map_or("", |(_, q)| q);
            let ids = query
                .split('&')
                .find_map(|pair| pair.strip_prefix("ids="))
                .unwrap_or_default()
                .split(',')
                .filter(|id| !id.is_empty())
                .map(|id| {
                    id.parse::<u32>()
                        .map_err(|_| Refused::new(400, format!("{id:?} is not a comment")))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok((
                "text/plain; charset=utf-8",
                store.prompt(&ids)?.into_bytes(),
            ))
        }
        ("POST", "") => json(serde_json::to_value(store.add(body(request)?)?)?),
        ("POST", "sessions") => json(store.start(body(request)?, &origin)?),
        (method, id) => {
            let id: u32 = id
                .parse()
                .map_err(|_| Refused::new(404, format!("there is no {path}")))?;
            match method {
                "POST" => json(serde_json::to_value(store.update(id, body(request)?)?)?),
                "DELETE" => {
                    store.remove(id)?;
                    json(serde_json::json!({"removed": id}))
                }
                _ => Err(Refused::new(405, format!("{method} {path} is not served"))),
            }
        }
    }
}

/// A request under `/agent`, answered by the relay.
pub fn relayed(relay: &Relay, request: &Request, path: &str) -> Answer {
    let rest = path.trim_start_matches("/agent").trim_start_matches('/');
    match (request.method.as_str(), rest) {
        ("GET", "next") => {
            // Taking a call is a read that changes something: only the
            // page's own origin takes one. A browser names where a request
            // came from; a request without the header is not a browser's.
            if request
                .fetch_site
                .as_deref()
                .is_some_and(|site| !matches!(site, "same-origin" | "none"))
            {
                return Err(Refused::new(403, "only this server's viewer takes calls"));
            }
            match relay.next(relay::HOLD) {
                Some(call) => json(call),
                None => Ok(("text/plain", vec![])),
            }
        }
        ("GET" | "HEAD", "tools") => json(relay.tools()),
        ("GET" | "HEAD", "changes") => {
            let query = request.target.split_once('?').map_or("", |(_, q)| q);
            let after = query
                .split('&')
                .find_map(|pair| pair.strip_prefix("after="))
                .map_or(Ok(0), str::parse)
                .map_err(|_| Refused::new(400, "after= takes a number"))?;
            json(relay.changes(after))
        }
        ("POST", "tools") => {
            #[derive(serde::Deserialize)]
            struct Tools {
                tools: serde_json::Value,
            }
            relay.set_tools(body::<Tools>(request)?.tools);
            json(serde_json::json!({"ok": true}))
        }
        ("POST", "changes") => {
            #[derive(serde::Deserialize)]
            struct Changes {
                changes: Vec<serde_json::Value>,
            }
            relay.record(body::<Changes>(request)?.changes);
            json(serde_json::json!({"ok": true}))
        }
        ("POST", "call") => json(relay.call(body(request)?)?),
        ("POST", rest) if rest.starts_with("result/") => {
            relay.answer(&rest["result/".len()..], body(request)?)?;
            json(serde_json::json!({"ok": true}))
        }
        (method, _) => Err(Refused::new(405, format!("{method} {path} is not served"))),
    }
}

/// A request under `/requests`, answered from the library's store.
fn asked(store: &requests::Store, request: &Request, path: &str) -> Answer {
    let origin = format!(
        "http://{}{}",
        request.host.as_deref().unwrap_or_default(),
        request.mount
    );
    let rest = path.trim_start_matches("/requests").trim_start_matches('/');
    let id = |text: &str| {
        text.parse::<u32>()
            .map_err(|_| Refused::new(404, format!("there is no {path}")))
    };
    match (request.method.as_str(), rest) {
        ("GET" | "HEAD", "") => json(store.list()?),
        ("GET" | "HEAD", "prompt") => {
            let query = request.target.split_once('?').map_or("", |(_, q)| q);
            let asked = query.split('&').find_map(|pair| pair.strip_prefix("id="));
            Ok((
                "text/plain; charset=utf-8",
                store.prompt(id(asked.unwrap_or_default())?)?.into_bytes(),
            ))
        }
        ("POST", "") => json(store.add(body(request)?, &origin)?),
        ("DELETE", rest) => {
            let id = id(rest)?;
            store.remove(id)?;
            json(serde_json::json!({"removed": id}))
        }
        (method, _) => Err(Refused::new(405, format!("{method} {path} is not served"))),
    }
}

/// A request's JSON body as what it should hold.
pub fn body<T: serde::de::DeserializeOwned>(request: &Request) -> Result<T, Refused> {
    serde_json::from_slice(&request.body).map_err(|e| Refused::new(400, e.to_string()))
}

/// One path component, so a request can only ever name a published artifact.
fn read(root: &Path, name: &str) -> Option<Vec<u8>> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', '%']) {
        return None;
    }
    let path: PathBuf = root.join(name);
    path.is_file().then(|| fs::read(&path).ok()).flatten()
}

/// A file a library keeps under `datasheets/<part>/`, by those two names,
/// percent-decoded: never a deeper path, and never one that climbs out.
fn datasheet(library: &Path, rest: &str) -> Option<Vec<u8>> {
    let names: Vec<String> = rest.split('/').map(decode).collect::<Option<_>>()?;
    let [part, file] = names.as_slice() else {
        return None;
    };
    for name in [part, file] {
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
            return None;
        }
    }
    let (_, dir) = crate::explore::sheet_directories(library).find(|(name, _)| name == part)?;
    let path = dir.join(file);
    fs::symlink_metadata(&path)
        .ok()?
        .is_file()
        .then(|| fs::read(path).ok())
        .flatten()
}

/// A path component's percent-encoding undone; none when it is not valid.
pub(crate) fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn content_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("pdf") => "application/pdf",
        Some("md" | "txt") => "text/plain; charset=utf-8",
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
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Internal Server Error",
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
