//! The HTTP gateway an operator's browser screen talks to.
//!
//! It is the smallest server that does the job, in the manner of `pf serve`:
//! one thread per connection, `Connection: close`, no dependencies. It joins
//! the bus as an observer, `operator` by default, so it never holds the
//! clock up, and every write it makes is stamped with that name. A slow or
//! vanished browser costs only its own connection's thread: a stream reads
//! the bus and writes to its socket, and a write that blocks for two seconds
//! ends the connection.
//!
//! The endpoints, all under `/live/`, answer JSON:
//!
//! - `GET /live/layout`: the bus's path, its layout hash (a decimal string,
//!   as it does not fit a JavaScript number), its ring, the latest tick and
//!   time, and every slot as the layout has it plus its `index`, the position
//!   of its value in a frame's `v`.
//! - `GET /live/stream?hz=20`: Server-Sent Events. `hello` first, with the
//!   layout hash, the slot count and the rate granted; then `participants`
//!   whenever the table changes, the first time included; `frame` with
//!   `{"tick", "time", "v": [every slot's value in layout order]}`, at most
//!   `hz` times a second of wall time and only when a new tick was committed,
//!   non-finite values as `null`; `lost` with `{"periods", "tick"}` when the
//!   connection could not keep its rate and dropped that many samples; and
//!   `layout` with `{"hash"}` when the bus was replaced by a new one at its
//!   path, after which a client fetches the layout again; and `writes`
//!   with `{"tick", "v"}`, every slot as last written, when no tick was
//!   committed since the last sample and a slot was written since the last
//!   frame or `writes` sent: a paused clock commits nothing, and this is how
//!   a screen sees the pause it asked for, or a valve commanded while
//!   paused. It is no frame, and no frame's place in time. A comment line
//!   every five seconds without frames keeps a paused stream's connection
//!   alive. `hz` is held within 0.1 to 200.
//! - `GET /live/history?slots=a,b&seconds=60&points=2000`: what the ring
//!   still holds of those slots over the last `seconds` of bus time,
//!   `{"tick": [...], "time": [...], "series": {"a": [...], ...}}`, every
//!   `n`-th frame so no series has more than `points` (at most 10000).
//! - `POST /live/write` with `Content-Type: application/json` and
//!   `{"slot": "...", "value": 1}` (or `true`/`false`): writes the slot as the
//!   operator and answers `{"slot", "value", "tick"}`, `tick` being the stamp
//!   the write got. An unknown slot is 404, a slot no writable pattern
//!   matches 403, a malformed body 400, another content type 415, each with
//!   `{"error": "..."}` naming the slot where there is one. The content type
//!   is required, and an `Origin` other than this server's refused, so that
//!   a page from another site cannot post a command to a gateway on
//!   loopback.
//! - `GET /live/participants`: `[{"id", "name", "pid", "role", "phase"?,
//!   "acked"}]`.
//! - `GET /live/loops`: the control loops the bus has, found by their
//!   `ctl/<name>.setpoint` slots: `{"tick", "loops": [{"name", "state",
//!   "fields": {"setpoint": {"slot", "index", "unit", "value", "doc"},
//!   ...}}]}`, every field of [`FIELDS`](crate::control::FIELDS) the bus has,
//!   `state` as its label. It reads the bus alone, so it serves the loops of
//!   a simulated run and of a real controller alike.
//! - `POST /live/loops/<name>` with `{"setpoint": 300}`, `{"enable": true}`
//!   or both: writes the loop's commanded slots as the operator, in that
//!   order, and answers `{"loop", "wrote": {slot: value}, "tick"}`. An
//!   unknown loop is 404, a body with neither or with a value that is not a
//!   finite number (a bool for `enable`) 400, a slot no writable pattern
//!   matches 403; the content type and origin are checked as for a write.
//!
//! Every other `GET` is a static file from the root directory, `/` being
//! `index.html`; a path that leaves the directory, or names a hidden file, is
//! 403. Every answer is `Cache-Control: no-store`.
//!
//! When the bus at its path is replaced, the gateway opens the new one and
//! joins it at the next request or stream sample, so a screen outlives a
//! plant's restart.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use pf_bus::{Bus, Participant, Role};
use serde_json::{json, Value};

use crate::{io, Pattern, Result, Stop};

/// How the gateway serves.
#[derive(Debug, Clone)]
pub struct ServeOptions {
    /// Where to listen; `127.0.0.1:0` picks a free port.
    pub address: String,
    /// The directory static files are served from; none serves only
    /// `/live/`.
    pub root: Option<PathBuf>,
    /// The slots an operator may write.
    pub writable: Vec<Pattern>,
    pub name: String,
}

impl Default for ServeOptions {
    fn default() -> ServeOptions {
        ServeOptions {
            address: "127.0.0.1:8080".to_owned(),
            root: None,
            writable: Pattern::commands(),
            name: "operator".to_owned(),
        }
    }
}

/// A running gateway.
#[derive(Debug)]
pub struct Server {
    addr: SocketAddr,
    thread: JoinHandle<()>,
}

impl Server {
    /// The address it is bound to.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Waits until the gateway's stop is set and it has stopped accepting.
    /// Streams end at their next sample.
    pub fn join(self) {
        let _ = self.thread.join();
    }
}

/// One bus and the gateway's place on it.
struct Joined {
    bus: Bus,
    operator: Participant,
}

struct Live {
    path: PathBuf,
    name: String,
    current: Mutex<Arc<Joined>>,
}

impl Live {
    fn join(path: &Path, name: &str) -> Result<Joined> {
        let bus = Bus::open(path)?;
        let operator = bus.join(name, Role::Observer)?;
        Ok(Joined { bus, operator })
    }

    /// The bus now at the path: the one held, or the newer one that
    /// superseded it once it can be opened.
    fn get(&self) -> Arc<Joined> {
        let mut cur = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if cur.bus.superseded() {
            if let Ok(j) = Live::join(&self.path, &self.name) {
                *cur = Arc::new(j);
            }
        }
        cur.clone()
    }
}

struct Ctx {
    live: Live,
    root: Option<PathBuf>,
    writable: Vec<Pattern>,
    stop: Stop,
    addr: SocketAddr,
}

/// Opens the bus at `bus_path`, joins it as an observer and serves on
/// `options.address` until `stop` is set. Returns once listening.
pub fn serve(bus_path: &Path, options: &ServeOptions, stop: &Stop) -> Result<Server> {
    let joined = Live::join(bus_path, &options.name)?;
    let listener = TcpListener::bind(&options.address).map_err(io(&options.address))?;
    let addr = listener.local_addr().map_err(io(&options.address))?;
    let root = match &options.root {
        Some(r) => Some(r.canonicalize().map_err(io(r))?),
        None => None,
    };
    let ctx = Arc::new(Ctx {
        live: Live {
            path: bus_path.to_owned(),
            name: options.name.clone(),
            current: Mutex::new(Arc::new(joined)),
        },
        root,
        writable: options.writable.clone(),
        stop: stop.clone(),
        addr,
    });
    // `accept` blocks; a stop wakes it with a connection of its own.
    {
        let stop = stop.clone();
        thread::spawn(move || {
            while !stop.is_stopped() {
                thread::sleep(Duration::from_millis(50));
            }
            let _ = TcpStream::connect(addr);
        });
    }
    let thread = thread::spawn(move || {
        for stream in listener.incoming() {
            if ctx.stop.is_stopped() {
                break;
            }
            match stream {
                Ok(stream) => {
                    let ctx = ctx.clone();
                    thread::spawn(move || {
                        if let Err(e) = answer(stream, &ctx) {
                            if !matches!(
                                e.kind(),
                                std::io::ErrorKind::BrokenPipe
                                    | std::io::ErrorKind::ConnectionReset
                                    | std::io::ErrorKind::WouldBlock
                                    | std::io::ErrorKind::TimedOut
                            ) {
                                eprintln!("serve: {e}");
                            }
                        }
                    });
                }
                Err(e) => eprintln!("serve: {e}"),
            }
        }
    });
    Ok(Server { addr, thread })
}

struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

const MAX_HEAD: usize = 16 << 10;
const MAX_BODY: usize = 64 << 10;

fn read_request(stream: &TcpStream) -> std::io::Result<Option<Request>> {
    let mut reader = BufReader::new(stream.take((MAX_HEAD + MAX_BODY) as u64));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Ok(None);
    };
    let (method, target) = (method.to_owned(), target.to_owned());
    let mut headers = HashMap::new();
    let mut head = line.len();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim_end().is_empty() {
            break;
        }
        head += line.len();
        if head > MAX_HEAD {
            return Ok(None);
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    let len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if len > MAX_BODY {
        return Ok(None);
    }
    let mut body = vec![0; len];
    reader.read_exact(&mut body)?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let query = query
        .split('&')
        .filter(|kv| !kv.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (decode(k, true), decode(v, true))
        })
        .collect();
    Ok(Some(Request {
        method,
        path: decode(path, false),
        query,
        headers,
        body,
    }))
}

/// Percent-decoding, and `+` as a space in a query.
fn decode(s: &str, query: bool) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = |c: u8| (c as char).to_digit(16);
                if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                    continue;
                }
                out.push(b'%');
            }
            b'+' if query => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        _ => "Error",
    }
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
    head: bool,
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status} {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        reason(status),
        body.len()
    )?;
    if !head {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn respond_json(stream: &mut TcpStream, status: u16, v: &Value) -> std::io::Result<()> {
    let body = serde_json::to_vec(v).expect("a value always serialises");
    respond(stream, status, "application/json", &body, false)
}

fn error(stream: &mut TcpStream, status: u16, message: String) -> std::io::Result<()> {
    respond_json(stream, status, &json!({ "error": message }))
}

fn answer(mut stream: TcpStream, ctx: &Ctx) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let Some(req) = read_request(&stream)? else {
        return error(
            &mut stream,
            400,
            "not an HTTP request this server reads".into(),
        );
    };
    let get = req.method == "GET" || req.method == "HEAD";
    match (req.path.as_str(), get) {
        ("/live/layout", true) => respond_json(&mut stream, 200, &layout(&ctx.live.get().bus)),
        ("/live/participants", true) => {
            respond_json(&mut stream, 200, &participants(&ctx.live.get().bus))
        }
        ("/live/history", true) => history(&mut stream, ctx, &req),
        ("/live/stream", true) => stream_events(stream, ctx, &req),
        ("/live/write", false) if req.method == "POST" => write(&mut stream, ctx, &req),
        ("/live/loops", true) => respond_json(&mut stream, 200, &loops(&ctx.live.get().bus)),
        (p, false) if req.method == "POST" && p.starts_with("/live/loops/") => {
            command_loop(&mut stream, ctx, &req, &p["/live/loops/".len()..])
        }
        (p, _) if p.starts_with("/live/") => error(
            &mut stream,
            405,
            format!("{} {p} is not offered", req.method),
        ),
        (_, true) => file(&mut stream, ctx, &req),
        _ => error(&mut stream, 405, format!("{} is not offered", req.method)),
    }
}

fn layout(bus: &Bus) -> Value {
    let slots: Vec<Value> = bus
        .layout()
        .slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut v = serde_json::to_value(s).expect("a slot always serialises");
            v["index"] = json!(i);
            v
        })
        .collect();
    let (tick, time) = bus.latest().unwrap_or((0, f64::NAN));
    json!({
        "path": bus.path().display().to_string(),
        "hash": bus.layout_hash().to_string(),
        "ring": bus.layout().ring,
        "tick": tick,
        "time": time,
        "slots": slots,
    })
}

fn participants(bus: &Bus) -> Value {
    bus.participants()
        .into_iter()
        .map(|p| {
            let mut v = json!({
                "id": p.id,
                "name": p.name,
                "pid": p.pid,
                "acked": p.acked,
            });
            match p.role {
                Role::Clock => v["role"] = json!("clock"),
                Role::Observer => v["role"] = json!("observer"),
                Role::Lockstep { phase } => {
                    v["role"] = json!("lockstep");
                    v["phase"] = json!(phase);
                }
            }
            v
        })
        .collect()
}

/// A number as JSON: `null` when it is not finite. Rust prints a finite
/// float as an integer or with a `.`, never with an exponent, both JSON.
fn number(v: f64) -> String {
    if v.is_finite() {
        v.to_string()
    } else {
        "null".to_owned()
    }
}

/// A JSON array of numbers, see [`number`].
fn numbers(out: &mut String, vs: impl IntoIterator<Item = f64>) {
    out.push('[');
    for (i, v) in vs.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&number(v));
    }
    out.push(']');
}

fn history(stream: &mut TcpStream, ctx: &Ctx, req: &Request) -> std::io::Result<()> {
    let joined = ctx.live.get();
    let bus = &joined.bus;
    let Some(list) = req.query.get("slots").filter(|s| !s.is_empty()) else {
        return error(stream, 400, "history needs slots=a,b,...".into());
    };
    let names: Vec<&str> = list.split(',').collect();
    let mut ids = Vec::new();
    for n in &names {
        match bus.slot(n) {
            Some(id) => ids.push(id.index()),
            None => return error(stream, 404, format!("the bus has no slot {n:?}")),
        }
    }
    let num = |key: &str, default: f64| -> std::result::Result<f64, String> {
        match req.query.get(key) {
            None => Ok(default),
            Some(s) => s
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or_else(|| format!("{key}={s:?} is not a non-negative number")),
        }
    };
    let (seconds, points) = match (num("seconds", 60.0), num("points", 2000.0)) {
        (Ok(s), Ok(p)) => (s, (p as u64).clamp(1, 10_000)),
        (Err(e), _) | (_, Err(e)) => return error(stream, 400, e),
    };
    let mut ticks = Vec::new();
    let mut times = Vec::new();
    let mut series: Vec<Vec<f64>> = vec![Vec::new(); ids.len()];
    if let Some((latest, now)) = bus.latest() {
        let ring = bus.layout().ring as u64;
        // The oldest frame safe from the next commit, then the first of the
        // window in bus time: time only grows, so a binary search finds it.
        let mut lo = (latest + 2).saturating_sub(ring).max(1);
        let mut hi = latest;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match bus.frame_meta(mid) {
                Ok(m) if m.time < now - seconds => lo = mid + 1,
                Ok(_) => hi = mid,
                Err(_) => lo = mid + 1,
            }
        }
        let first = lo;
        let stride = (latest - first + 1).div_ceil(points).max(1);
        let mut values = vec![0.0; bus.slot_count()];
        // Counted back from the latest, so the newest frame is always in.
        let mut picks: Vec<u64> = (0..)
            .map(|i| latest.checked_sub(i * stride))
            .take_while(|t| t.is_some_and(|t| t >= first))
            .flatten()
            .collect();
        picks.reverse();
        for t in picks {
            if let Ok(m) = bus.frame(t, &mut values) {
                ticks.push(t);
                times.push(m.time);
                for (s, &i) in series.iter_mut().zip(&ids) {
                    s.push(values[i]);
                }
            }
        }
    }
    let mut out = String::from("{\"tick\":");
    out.push_str(&serde_json::to_string(&ticks).expect("ticks serialise"));
    out.push_str(",\"time\":");
    numbers(&mut out, times);
    out.push_str(",\"series\":{");
    for (k, (n, s)) in names.iter().zip(series).enumerate() {
        if k > 0 {
            out.push(',');
        }
        out.push_str(&serde_json::to_string(n).expect("a name serialises"));
        out.push(':');
        numbers(&mut out, s);
    }
    out.push_str("}}");
    respond(stream, 200, "application/json", out.as_bytes(), false)
}

/// A command's JSON body, once its content type and origin are checked;
/// `Err` holds the status and message to answer with.
fn command_body(ctx: &Ctx, req: &Request) -> std::result::Result<Value, (u16, String)> {
    let ctype = req.headers.get("content-type").map(String::as_str);
    if !ctype.is_some_and(|c| c.starts_with("application/json")) {
        return Err((
            415,
            "a write is a JSON body with Content-Type: application/json".into(),
        ));
    }
    if let Some(origin) = req.headers.get("origin") {
        let host = req.headers.get("host").cloned().unwrap_or_default();
        let ours = [format!("http://{host}"), format!("http://{}", ctx.addr)];
        if !ours.contains(origin) {
            return Err((403, format!("a write from origin {origin:?} is refused")));
        }
    }
    serde_json::from_slice(&req.body).map_err(|e| (400, format!("the body is not JSON: {e}")))
}

/// The loops on `bus`, by their `ctl/<name>.setpoint` slots, in layout
/// order.
fn loop_names(bus: &Bus) -> Vec<String> {
    bus.slots()
        .filter_map(|(_, n)| n.strip_prefix("ctl/")?.strip_suffix(".setpoint"))
        .map(str::to_owned)
        .collect()
}

fn loops(bus: &Bus) -> Value {
    let layout = &bus.layout().slots;
    let list: Vec<Value> = loop_names(bus)
        .into_iter()
        .map(|name| {
            let mut fields = serde_json::Map::new();
            let mut state = Value::Null;
            for field in crate::control::FIELDS {
                let slot = format!("ctl/{name}.{field}");
                let Some(id) = bus.slot(&slot) else { continue };
                let s = &layout[id.index()];
                let v = bus.read(id).value;
                if let pf_bus::Kind::Enum { labels } = &s.kind {
                    state = labels.get(v as usize).map_or(Value::Null, |l| json!(l));
                }
                fields.insert(
                    field.to_owned(),
                    json!({
                        "slot": slot,
                        "index": id.index(),
                        "unit": s.unit,
                        "value": if v.is_finite() { json!(v) } else { Value::Null },
                        "doc": s.doc,
                    }),
                );
            }
            json!({ "name": name, "state": state, "fields": fields })
        })
        .collect();
    json!({ "tick": bus.tick(), "loops": list })
}

fn command_loop(
    stream: &mut TcpStream,
    ctx: &Ctx,
    req: &Request,
    name: &str,
) -> std::io::Result<()> {
    let body = match command_body(ctx, req) {
        Ok(v) => v,
        Err((status, message)) => return error(stream, status, message),
    };
    let joined = ctx.live.get();
    let bus = &joined.bus;
    if !loop_names(bus).iter().any(|n| n == name) {
        return respond_json(
            stream,
            404,
            &json!({
                "error": format!("the bus has no loop {name:?}; it has {}", loop_names(bus).join(", ")),
                "loop": name,
            }),
        );
    }
    let mut writes = Vec::new();
    match body.get("setpoint") {
        None => {}
        Some(v) => match v.as_f64().filter(|v| v.is_finite()) {
            Some(x) => writes.push((format!("ctl/{name}.setpoint"), x)),
            None => {
                return error(
                    stream,
                    400,
                    format!("loop {name}'s setpoint is a finite number, not {v}"),
                )
            }
        },
    }
    match body.get("enable") {
        None => {}
        Some(Value::Bool(b)) => {
            writes.push((format!("ctl/{name}.enable"), f64::from(u8::from(*b))))
        }
        Some(v) => {
            return error(
                stream,
                400,
                format!("loop {name}'s enable is true or false, not {v}"),
            )
        }
    }
    if writes.is_empty() {
        return error(
            stream,
            400,
            format!("a command to loop {name} gives its setpoint, its enable or both"),
        );
    }
    let mut ids = Vec::new();
    for (slot, _) in &writes {
        let Some(id) = bus.slot(slot) else {
            return error(stream, 404, format!("the bus has no slot {slot:?}"));
        };
        if !Pattern::any(&ctx.writable, slot) {
            return error(
                stream,
                403,
                format!("slot {slot:?} is not writable from the operator screen"),
            );
        }
        ids.push(id);
    }
    let mut wrote = serde_json::Map::new();
    for ((slot, value), id) in writes.iter().zip(ids) {
        joined.operator.write(id, *value);
        wrote.insert(slot.clone(), json!(value));
    }
    respond_json(
        stream,
        200,
        &json!({ "loop": name, "wrote": wrote, "tick": bus.tick() }),
    )
}

fn write(stream: &mut TcpStream, ctx: &Ctx, req: &Request) -> std::io::Result<()> {
    let body = match command_body(ctx, req) {
        Ok(v) => v,
        Err((status, message)) => return error(stream, status, message),
    };
    let Some(slot) = body.get("slot").and_then(Value::as_str) else {
        return error(stream, 400, "the body needs \"slot\", a string".into());
    };
    let value = match body.get("value") {
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(v) => match v.as_f64() {
            Some(v) => v,
            None => {
                return error(
                    stream,
                    400,
                    format!("the value for {slot:?} is not a number"),
                )
            }
        },
        None => return error(stream, 400, format!("the write to {slot:?} has no value")),
    };
    let joined = ctx.live.get();
    let Some(id) = joined.bus.slot(slot) else {
        return respond_json(
            stream,
            404,
            &json!({ "error": format!("the bus has no slot {slot:?}"), "slot": slot }),
        );
    };
    if !Pattern::any(&ctx.writable, slot) {
        let allowed: Vec<String> = ctx.writable.iter().map(ToString::to_string).collect();
        return respond_json(
            stream,
            403,
            &json!({
                "error": format!(
                    "slot {slot:?} is not writable from the operator screen (writable: {})",
                    allowed.join(", ")
                ),
                "slot": slot,
            }),
        );
    }
    joined.operator.write(id, value);
    let tick = joined.bus.read(id).tick;
    respond_json(
        stream,
        200,
        &json!({ "slot": slot, "value": value, "tick": tick }),
    )
}

fn event(out: &mut String, name: &str, data: &str) {
    out.push_str("event: ");
    out.push_str(name);
    out.push_str("\ndata: ");
    out.push_str(data);
    out.push_str("\n\n");
}

fn stream_events(mut stream: TcpStream, ctx: &Ctx, req: &Request) -> std::io::Result<()> {
    let hz = req
        .query
        .get("hz")
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(20.0)
        .clamp(0.1, 200.0);
    let period = Duration::from_secs_f64(1.0 / hz);
    stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\n\
          Connection: close\r\n\r\n",
    )?;
    let mut joined = ctx.live.get();
    let mut out = String::new();
    let hello = |bus: &Bus| {
        json!({ "hash": bus.layout_hash().to_string(), "slots": bus.slot_count(), "hz": hz })
            .to_string()
    };
    event(&mut out, "hello", &hello(&joined.bus));
    let mut values = vec![0.0; joined.bus.slot_count()];
    let mut last_tick = 0;
    // What a frame or a `writes` last said, to say only what changed.
    let mut said: Vec<f64> = Vec::new();
    let mut written = vec![0.0; joined.bus.slot_count()];
    let mut last_parts: Option<Value> = None;
    let mut deadline = Instant::now();
    let mut quiet = Instant::now();
    loop {
        if ctx.stop.is_stopped() {
            return Ok(());
        }
        let now = Arc::clone(&ctx.live.get());
        if !Arc::ptr_eq(&now, &joined) {
            joined = now;
            values = vec![0.0; joined.bus.slot_count()];
            written = vec![0.0; joined.bus.slot_count()];
            said.clear();
            last_tick = 0;
            let data = json!({ "hash": joined.bus.layout_hash().to_string() }).to_string();
            event(&mut out, "layout", &data);
        }
        let bus = &joined.bus;
        let parts = participants(bus);
        if last_parts.as_ref() != Some(&parts) {
            event(&mut out, "participants", &parts.to_string());
            last_parts = Some(parts);
        }
        let mut framed = false;
        if let Some((tick, _)) = bus.latest() {
            if tick != last_tick {
                if let Ok(m) = bus.frame(tick, &mut values) {
                    last_tick = tick;
                    framed = true;
                    let mut data = format!("{{\"tick\":{tick},\"time\":{},\"v\":", number(m.time));
                    numbers(&mut data, values.iter().copied());
                    data.push('}');
                    event(&mut out, "frame", &data);
                    said.clone_from(&values);
                }
            }
        }
        if !framed && !said.is_empty() {
            for (i, (_, sample)) in bus.snapshot().into_iter().enumerate() {
                written[i] = sample.value;
            }
            let same = |a: f64, b: f64| a == b || (a.is_nan() && b.is_nan());
            if written.iter().zip(&said).any(|(a, b)| !same(*a, *b)) {
                let mut data = format!("{{\"tick\":{last_tick},\"v\":");
                numbers(&mut data, written.iter().copied());
                data.push('}');
                event(&mut out, "writes", &data);
                said.clone_from(&written);
            }
        }
        if out.is_empty() && quiet.elapsed() >= Duration::from_secs(5) {
            out.push_str(": keepalive\n\n");
        }
        if !out.is_empty() {
            stream.write_all(out.as_bytes())?;
            stream.flush()?;
            out.clear();
            quiet = Instant::now();
        }
        deadline += period;
        let now = Instant::now();
        if now > deadline + period {
            let periods = ((now - deadline).as_secs_f64() / period.as_secs_f64()) as u64;
            let data = json!({ "periods": periods, "tick": last_tick }).to_string();
            event(&mut out, "lost", &data);
            deadline = now;
        } else if deadline > now {
            thread::sleep(deadline - now);
        }
    }
}

/// A static file under the root, by a path that must stay inside it.
fn file(stream: &mut TcpStream, ctx: &Ctx, req: &Request) -> std::io::Result<()> {
    let head = req.method == "HEAD";
    let Some(root) = &ctx.root else {
        return error(stream, 404, format!("no file {}", req.path));
    };
    let rel = req.path.trim_start_matches('/');
    let refused = rel.contains(['\\', '\0'])
        || rel
            .split('/')
            .any(|c| c == ".." || (c.starts_with('.') && !c.is_empty()));
    if refused {
        return error(
            stream,
            403,
            format!("{} is outside what is served", req.path),
        );
    }
    let mut path = root.join(rel);
    if path.is_dir() {
        path.push("index.html");
    }
    match path.canonicalize() {
        Ok(p) if p.starts_with(root) && p.is_file() => match std::fs::read(&p) {
            Ok(body) => respond(stream, 200, content_type(&p), &body, head),
            Err(_) => error(stream, 404, format!("no file {}", req.path)),
        },
        Ok(_) => error(
            stream,
            403,
            format!("{} is outside what is served", req.path),
        ),
        Err(_) => error(stream, 404, format!("no file {}", req.path)),
    }
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("wasm") => "application/wasm",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
