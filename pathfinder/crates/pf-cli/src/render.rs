//! `pf render`: pictures of a build's views, for whoever built it and has
//! no viewer open, an agent above all.
//!
//! The page `pf build` wrote is opened in a headless Chrome, which `pf`
//! drives over the DevTools protocol on a pipe (`--remote-debugging-pipe`:
//! JSON messages, each ended by a NUL, Chrome reading fd 3 and writing fd
//! 4). The page itself says which shots a scope has and draws each one
//! (`viewer/src/render.ts`); this side sizes the page so the drawing is as
//! large as the shot needs, waits for each shot with a timeout, and writes
//! the drawing's region as a PNG. A view fitted whole is drawn at the size
//! asked; a block of a schematic is drawn at one scale that reads, as large
//! as the block is, and the page says how large and where to cut it.
use std::{
    error::Error,
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::Engine;
use pf_eval::timing::span;
use serde_json::{json, Value};

/// What to draw, from which page, and where the pictures go.
pub struct Request<'a> {
    /// The `index.html` a build wrote.
    pub page: &'a Path,
    /// A snapshot renders privately, leaving the published build intact.
    pub snapshot: Option<String>,
    /// The folder the pictures go in, one subfolder per scope.
    pub images: &'a Path,
    /// The instance whose shots are taken, with every assembly inside it;
    /// the root when none.
    pub scope: Option<&'a str>,
    /// The page's names of the views to draw; every one that applies when
    /// empty.
    pub views: &'a [&'a str],
    /// The one block of a schematic to draw, by its name; every shot when
    /// none.
    pub block: Option<&'a str>,
    /// The drawing's size in each picture fitted whole, in pixels.
    pub size: (u32, u32),
    /// How long the page may take to start, and each shot to draw.
    pub timeout: Duration,
    /// The browser named by `--browser` or `PF_BROWSER`.
    pub browser: Option<&'a Path>,
}

/// Draw every shot `request` asks for and return the files written, in the
/// order they were drawn.
pub fn render(request: &Request) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let browser = find_browser(request.browser)?;
    let started = span("browser");
    let mut chrome = Chrome::launch(&browser, request.timeout)?;
    drop(started);
    let opening = span("page");
    let (width, height) = request.size;
    // The sidebar, the toolbar and the bottom bar stand round the drawing:
    // the page starts wider and taller than the picture by about what they
    // take, wide enough that the sidebar stands beside the drawing rather
    // than under it, and is grown or shrunk until the drawing is the size
    // asked for.
    let wanted = (f64::from(width), f64::from(height));
    let mut page = (wanted.0 + SIDEBAR, wanted.1 + BARS);
    chrome.size(page.0 as u32, page.1 as u32)?;
    let path = if let Some(html) = &request.snapshot {
        let path = chrome.profile.join("snapshot.html");
        fs::write(&path, html)?;
        path
    } else {
        request.page.to_owned()
    };
    chrome.open(&file_url(&fs::canonicalize(path)?))?;
    let mut sized = false;
    for _ in 0..4 {
        let rect = Rect::of(&chrome.evaluate("pfRender.drawing()", request.timeout)?)?;
        if (rect.width - wanted.0).abs() < 0.5 && (rect.height - wanted.1).abs() < 0.5 {
            sized = true;
            break;
        }
        page = (
            page.0 + wanted.0 - rect.width,
            page.1 + wanted.1 - rect.height,
        );
        chrome.size(page.0.round() as u32, page.1.round() as u32)?;
    }
    if !sized {
        return Err(
            format!("the viewer would not draw at {width}x{height}; try another --size").into(),
        );
    }
    drop(opening);
    let asked = json!({"scope": request.scope, "views": request.views, "block": request.block});
    let plan = chrome.evaluate(&format!("pfRender.plan({asked})"), request.timeout)?;
    failed(&plan)?;
    let shots = plan["shots"].as_array().cloned().unwrap_or_default();
    let mut written = vec![];
    for shot in &shots {
        let _shot = span("shot");
        let started = Instant::now();
        // A view can bring bars of its own (a schematic's domains, the 3D
        // view's notes), and a block needs a drawing as large as it is, so
        // the drawing is measured again for each shot and the page resized
        // until it is the size the shot needs.
        let mut cut;
        let mut tries = 0;
        loop {
            let draw = span("draw");
            let drawn = chrome
                .evaluate(&format!("pfRender.show({shot})"), request.timeout)
                .map_err(|error| format!("{}: {error}", describe(shot)))?;
            drop(draw);
            failed(&drawn)?;
            let rect = Rect::of(&drawn)?;
            let needs = match drawn.get("wanted") {
                Some(size) => (
                    size["width"].as_f64().unwrap_or(wanted.0),
                    size["height"].as_f64().unwrap_or(wanted.1),
                ),
                None => wanted,
            };
            cut = match drawn.get("clip") {
                Some(clip) => Rect::of(clip)?,
                None => rect,
            };
            let off = (needs.0 - rect.width, needs.1 - rect.height);
            if (off.0.abs() < 0.5 && off.1.abs() < 0.5) || tries == 3 {
                break;
            }
            tries += 1;
            page = (page.0 + off.0, page.1 + off.1);
            let _resize = span("resize");
            chrome.size(page.0.round() as u32, page.1.round() as u32)?;
        }
        let left = request.timeout.saturating_sub(started.elapsed());
        let png = {
            let _span = span("picture");
            chrome.screenshot(&cut, left)?
        };
        let file = request.images.join(file_name(shot));
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&file, png)?;
        written.push(file);
    }
    Ok(written)
}

/// About the width of the viewer's sidebar and the height of its bars, in
/// CSS pixels: what the page first stands larger than the picture by.
const SIDEBAR: f64 = 400.0;
const BARS: f64 = 80.0;

/// A page's answer that is `{error}`, as an error.
fn failed(answer: &Value) -> Result<(), Box<dyn Error>> {
    match answer.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.into()),
        None => Ok(()),
    }
}

/// A shot in words: its scope, its view, its domain or camera, and its
/// block.
fn describe(shot: &Value) -> String {
    let more = shot["domain"].as_str().or(shot["camera"].as_str());
    format!(
        "{}{} of {}{}",
        shot["block"]
            .as_str()
            .map(|block| format!("block {block} of the "))
            .unwrap_or_default(),
        view_name(shot["view"].as_str().unwrap_or_default()),
        shot["scope"].as_str().unwrap_or_default(),
        more.map(|m| format!(" ({m})")).unwrap_or_default()
    )
}

/// The command line's name for a view the page names: its tab's.
fn view_name(view: &str) -> &str {
    match view {
        "scene" => "3d",
        other => other,
    }
}

/// Where a shot's picture goes, below the images folder: one folder per
/// instance on the scope's path, the view's name, and its domain or camera,
/// `plant/cabinet/3d-iso.png`. A block's picture is in a folder of that
/// name, called by the block, `plant/cabinet/schematic-electrical/24_V_supply.png`.
fn file_name(shot: &Value) -> PathBuf {
    let mut file = PathBuf::new();
    for part in shot["scope"].as_str().unwrap_or_default().split('/') {
        file.push(safe(part));
    }
    let mut name = view_name(shot["view"].as_str().unwrap_or_default()).to_owned();
    if let Some(more) = shot["domain"].as_str().or(shot["camera"].as_str()) {
        name = format!("{name}-{more}");
    }
    match shot["block"].as_str() {
        Some(block) => {
            file.push(safe(&name));
            file.push(format!("{}.png", safe(block)));
        }
        None => file.push(format!("{}.png", safe(&name))),
    }
    file
}

/// A name as a file name: anything but letters, digits, `-`, `_` and `.`
/// becomes `_`, and a name of dots alone is never a step up.
fn safe(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.chars().all(|c| c == '.') {
        name.replace('.', "_")
    } else {
        name
    }
}

/// A `file:` URL for an absolute path.
fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

/// A region of the page, in CSS pixels.
#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rect {
    fn of(value: &Value) -> Result<Self, Box<dyn Error>> {
        let read = |name: &str| {
            value[name]
                .as_f64()
                .ok_or_else(|| format!("the page answered {value} where a region was expected"))
        };
        Ok(Self {
            x: read("x")?,
            y: read("y")?,
            width: read("width")?,
            height: read("height")?,
        })
    }
}

// --- Finding a browser -----------------------------------------------------

/// The names Chrome and Chromium are installed under on a PATH.
const ON_PATH: &[&str] = &[
    "chromium",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
    "chrome",
];
/// Where macOS keeps them.
const APPS: &[&str] = &[
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
];

/// The Chrome to draw with: the one `--browser` or `PF_BROWSER` names, else
/// a Chrome or Chromium on the PATH or in macOS's Applications, else the
/// newest Chromium Playwright installed (what the viewer's browser tests
/// use without `PF_BROWSER`).
pub fn find_browser(named: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(named) = named {
        return if named.is_file() {
            Ok(named.to_owned())
        } else {
            Err(format!(
                "the browser to render with, {}, is not a file: set PF_BROWSER (or --browser) to a Chrome or Chromium executable",
                named.display()
            ))
        };
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let found = ON_PATH
        .iter()
        .flat_map(|name| std::env::split_paths(&path).map(move |dir| dir.join(name)))
        .chain(APPS.iter().map(PathBuf::from))
        .find(|candidate| candidate.is_file())
        .or_else(playwright);
    found.ok_or_else(|| {
        "no Chrome or Chromium found to render with: install Chromium or Google Chrome \
         (on the PATH as chromium or google-chrome), or `npx playwright install chromium`, \
         or set PF_BROWSER to the browser's executable"
            .to_owned()
    })
}

/// The newest Chromium in Playwright's cache.
fn playwright() -> Option<PathBuf> {
    let cache = std::env::var_os("PLAYWRIGHT_BROWSERS_PATH")
        .map(PathBuf::from)
        .or_else(|| {
            let home = PathBuf::from(std::env::var_os("HOME")?);
            Some(if cfg!(target_os = "macos") {
                home.join("Library/Caches/ms-playwright")
            } else {
                home.join(".cache/ms-playwright")
            })
        })?;
    let mut builds: Vec<(u64, PathBuf)> = fs::read_dir(cache)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let number = name.strip_prefix("chromium-")?.parse().ok()?;
            Some((number, entry.path()))
        })
        .collect();
    builds.sort();
    builds.into_iter().rev().find_map(|(_, dir)| {
        [
            "chrome-linux64/chrome",
            "chrome-linux/chrome",
            "chrome-mac/Chromium.app/Contents/MacOS/Chromium",
            "chrome-mac-arm64/Chromium.app/Contents/MacOS/Chromium",
        ]
        .iter()
        .map(|one| dir.join(one))
        .find(|one| one.is_file())
    })
}

// --- Driving it --------------------------------------------------------------

/// A headless Chrome with one page, driven over its pipe. Dropped, it is
/// stopped and its profile removed.
struct Chrome {
    browser: PathBuf,
    child: Child,
    to: io::PipeWriter,
    from: Receiver<Value>,
    profile: PathBuf,
    session: String,
    next: u64,
    timeout: Duration,
    /// What the page threw, said when a shot never finishes.
    thrown: Vec<String>,
}

impl Chrome {
    fn launch(browser: &Path, timeout: Duration) -> Result<Self, Box<dyn Error>> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let profile =
            std::env::temp_dir().join(format!("pf-render-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&profile)?;
        let log = File::create(profile.join("chrome.log"))?;
        let (child, to, from) = spawn(browser, &profile, log).map_err(|error| {
            let _ = fs::remove_dir_all(&profile);
            format!("could not start {}: {error}", browser.display())
        })?;
        let (sender, from_chrome) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(from);
            let mut message = vec![];
            while reader.read_until(0, &mut message).is_ok_and(|n| n > 0) {
                message.pop_if(|last| *last == 0);
                if let Ok(value) = serde_json::from_slice(&message) {
                    if sender.send(value).is_err() {
                        return;
                    }
                }
                message.clear();
            }
        });
        let mut chrome = Self {
            browser: browser.to_owned(),
            child,
            to,
            from: from_chrome,
            profile,
            session: String::new(),
            next: 0,
            timeout,
            thrown: vec![],
        };
        let target = chrome.call(
            "Target.createTarget",
            json!({"url": "about:blank"}),
            timeout,
        )?;
        let attached = chrome.call(
            "Target.attachToTarget",
            json!({"targetId": target["targetId"], "flatten": true}),
            timeout,
        )?;
        chrome.session = attached["sessionId"]
            .as_str()
            .ok_or("Chrome attached to no page")?
            .to_owned();
        chrome.call("Runtime.enable", json!({}), timeout)?;
        Ok(chrome)
    }

    /// Send one command, to the page once attached, and wait `timeout` for
    /// its answer. Every event read meanwhile is dropped but a thrown
    /// exception, which is kept to be said.
    fn call(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        let mut message = json!({"id": id, "method": method, "params": params});
        if !self.session.is_empty() {
            message["sessionId"] = json!(self.session);
        }
        let mut bytes = serde_json::to_vec(&message).map_err(|e| e.to_string())?;
        bytes.push(0);
        if self.to.write_all(&bytes).is_err() {
            return Err(self.quit());
        }
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.from.recv_timeout(left) {
                Ok(answer) if answer["id"].as_u64() == Some(id) => {
                    if let Some(error) = answer.get("error") {
                        return Err(format!(
                            "Chrome refused {method}: {}",
                            error["message"].as_str().unwrap_or("no reason given")
                        ));
                    }
                    return Ok(answer["result"].clone());
                }
                Ok(event) => {
                    if event["method"] == "Runtime.exceptionThrown" {
                        let details = &event["params"]["exceptionDetails"];
                        let said = details["exception"]["description"]
                            .as_str()
                            .or(details["text"].as_str())
                            .unwrap_or("an exception");
                        self.thrown
                            .push(said.lines().next().unwrap_or(said).to_owned());
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    let mut said = format!(
                        "the page did not finish within {} s",
                        timeout.as_secs_f64().round()
                    );
                    if !self.thrown.is_empty() {
                        said += &format!("; it threw: {}", self.thrown.join("; "));
                    }
                    return Err(said + " (a larger --timeout gives it longer)");
                }
                Err(RecvTimeoutError::Disconnected) => return Err(self.quit()),
            }
        }
    }

    /// Chrome has gone: what it said last.
    fn quit(&mut self) -> String {
        let _ = self.child.wait();
        let log = fs::read_to_string(self.profile.join("chrome.log")).unwrap_or_default();
        let tail: Vec<&str> = log.lines().rev().take(5).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        let said = if tail.is_empty() {
            "it said nothing; is it a Chrome or a Chromium?".to_owned()
        } else {
            format!("it said:\n{}", tail.join("\n"))
        };
        format!(
            "{} quit before the pictures were taken; {said}",
            self.browser.display()
        )
    }

    /// The value of a script run in the page, a promise awaited.
    fn evaluate(&mut self, script: &str, timeout: Duration) -> Result<Value, String> {
        let result = self.call(
            "Runtime.evaluate",
            json!({"expression": script, "awaitPromise": true, "returnByValue": true}),
            timeout,
        )?;
        if let Some(details) = result.get("exceptionDetails") {
            let said = details["exception"]["description"]
                .as_str()
                .or(details["text"].as_str())
                .unwrap_or("an exception");
            return Err(format!("the page threw: {said}"));
        }
        Ok(result["result"]["value"].clone())
    }

    /// The page's size, in CSS pixels, one device pixel each.
    fn size(&mut self, width: u32, height: u32) -> Result<(), String> {
        let timeout = self.timeout;
        self.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": false}),
            timeout,
        )
        .map(drop)
    }

    /// Open the page and wait until it has drawn its first view.
    fn open(&mut self, url: &str) -> Result<(), String> {
        let timeout = self.timeout;
        let deadline = Instant::now() + timeout;
        self.call("Page.navigate", json!({"url": url}), timeout)?;
        let ready = "!!window.pfRender && !!document.getElementById('canvas')?.dataset.render";
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if self.evaluate(ready, left)? == json!(true) {
                return Ok(());
            }
            if left.is_zero() {
                let mut said = format!(
                    "the viewer did not start within {} s",
                    timeout.as_secs_f64().round()
                );
                if !self.thrown.is_empty() {
                    said += &format!("; it threw: {}", self.thrown.join("; "));
                }
                return Err(said);
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// The region `rect` of the page as a PNG.
    fn screenshot(&mut self, rect: &Rect, timeout: Duration) -> Result<Vec<u8>, Box<dyn Error>> {
        let shot = self.call(
            "Page.captureScreenshot",
            json!({"format": "png", "optimizeForSpeed": true, "clip": {
                "x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height, "scale": 1
            }}),
            timeout,
        )?;
        let data = shot["data"].as_str().ok_or("Chrome sent no picture")?;
        Ok(base64::engine::general_purpose::STANDARD.decode(data)?)
    }
}

impl Drop for Chrome {
    /// Closed, Chrome stops its helpers before it exits; killed, they would
    /// write on into the profile while it is removed.
    fn drop(&mut self) {
        self.session.clear();
        let closing = Duration::from_secs(5);
        let _ = self.call("Browser.close", json!({}), closing);
        let deadline = Instant::now() + closing;
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        for _ in 0..10 {
            if fs::remove_dir_all(&self.profile).is_ok() || !self.profile.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Start Chrome headless with its DevTools on a pipe: it reads fd 3 and
/// writes fd 4.
#[cfg(unix)]
fn spawn(
    browser: &Path,
    profile: &Path,
    log: File,
) -> io::Result<(Child, io::PipeWriter, io::PipeReader)> {
    use std::os::fd::AsRawFd;
    use std::os::unix::process::CommandExt;
    let (theirs_in, ours_out) = io::pipe()?;
    let (ours_in, theirs_out) = io::pipe()?;
    let (read, write) = (theirs_in.as_raw_fd(), theirs_out.as_raw_fd());
    let mut command = Command::new(browser);
    command
        .arg("--headless")
        .arg("--remote-debugging-pipe")
        .arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-extensions",
            "--disable-background-networking",
            "--disable-sync",
            "--hide-scrollbars",
            "--mute-audio",
            "--force-color-profile=srgb",
            // WebGL, which the 3D view is drawn with, in software.
            "--use-angle=swiftshader",
            "--enable-unsafe-swiftshader",
            // Everything else rastered and composited by the CPU: a sheet
            // is drawn several times faster than through SwiftShader,
            // which kept four cores busy on it.
            "--disable-gpu-compositing",
            "--disable-gpu-rasterization",
            "about:blank",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log);
    // SAFETY: between fork and exec only fcntl and dup2 run, both
    // async-signal-safe. Each end is first copied above 10, so that neither
    // is overwritten by the other's dup2 when one of them is already 3 or 4;
    // dup2 leaves 3 and 4 open across exec.
    unsafe {
        command.pre_exec(move || {
            let read = libc::fcntl(read, libc::F_DUPFD, 10);
            let write = libc::fcntl(write, libc::F_DUPFD, 10);
            if read < 0 || write < 0 || libc::dup2(read, 3) < 0 || libc::dup2(write, 4) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn()?;
    Ok((child, ours_out, ours_in))
}

#[cfg(not(unix))]
fn spawn(
    _browser: &Path,
    _profile: &Path,
    _log: File,
) -> io::Result<(Child, io::PipeWriter, io::PipeReader)> {
    Err(io::Error::other(
        "pf render drives Chrome over a pipe, which it does on Linux and macOS only",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_is_written_below_its_scope_by_view_and_domain_or_camera() {
        let shot = json!({"scope": "plant/cabinet", "view": "scene", "camera": "iso"});
        assert_eq!(file_name(&shot), Path::new("plant/cabinet/3d-iso.png"));
        let shot = json!({"scope": "plant", "view": "schematic", "domain": "fluidic"});
        assert_eq!(file_name(&shot), Path::new("plant/schematic-fluidic.png"));
        let shot = json!({"scope": "a b/..", "view": "layout"});
        assert_eq!(file_name(&shot), Path::new("a_b/__/layout.png"));
        let shot = json!({"scope": "plant/CAB", "view": "schematic", "domain": "electrical",
            "block": "24 V supply", "frame": "function:plant/CAB#0"});
        assert_eq!(
            file_name(&shot),
            Path::new("plant/CAB/schematic-electrical/24_V_supply.png")
        );
    }

    #[test]
    fn a_page_is_opened_by_its_url() {
        assert_eq!(
            file_url(Path::new("/tmp/a b/index.html")),
            "file:///tmp/a%20b/index.html"
        );
    }

    #[test]
    fn a_browser_named_that_is_not_there_says_what_to_set() {
        let error = find_browser(Some(Path::new("/nowhere/chrome"))).unwrap_err();
        assert!(error.contains("PF_BROWSER"), "{error}");
    }
}
