//! Gallery for the Jolla Phone: all photos and videos by day, albums, and a viewer that grows out of the small picture.
//!
//!   gallery                    the photos of the phone and its memory cards
//!   --folder DIR               only this folder; thumbnails, favorites and albums then live in DIR/.gallery
//!   --log                      says what happens and when
//!   --for SECONDS              closes by itself
//!   --do STEPS                 fingers for tests, see script.rs
//!   --offscreen                draws into memory at the phone's size, without a window: pictures on a computer
//!   --profile FILE             with the cargo feature `profile`: where the processor's time went
mod app;
mod grid;
mod script;

use app::Gallery;
use library::index::{roots, Index};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};
use std::sync::mpsc::channel;
use std::time::Duration;
use ui::sys::{clock, leave, ms, now};
use viewer::shelf::Shelf;

static START: AtomicI64 = AtomicI64::new(0);
static LOG: AtomicBool = AtomicBool::new(false);
fn log(what: &str) {
    if LOG.load(Relaxed) {
        eprintln!("[{:7.1}] {what}", ms(now() - START.load(Relaxed)));
    }
}
/// How long the program has existed, in ns and in steps of 10 ms: loading it counts as well.
fn age() -> i64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let ticks = stat.rsplit(')').next().and_then(|s| s.split_whitespace().nth(19)).and_then(|t| t.parse::<i64>().ok());
    ticks.map_or(0, |t| (clock(7) - t * 10_000_000).max(0))
}

#[derive(Default)]
struct Options {
    folder: Option<PathBuf>,
    until: Option<i64>,
    steps: String,
    profile: Option<PathBuf>,
    offscreen: bool,
}
fn options() -> Result<Options, String> {
    let mut o = Options::default();
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        let mut value = || a.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--folder" => o.folder = Some(std::path::absolute(value()?).map_err(|e| e.to_string())?),
            "--for" => o.until = Some(value()?.parse::<i64>().map_err(|e| e.to_string())? * 1_000_000_000 + now()),
            "--do" => o.steps = value()?,
            "--profile" => o.profile = Some(value()?.into()),
            "--log" => LOG.store(true, Relaxed),
            "--offscreen" => o.offscreen = true,
            _ => return Err(format!("{k}? See the top of gallery/src/main.rs")),
        }
    }
    Ok(o)
}

fn start(o: &Options) -> Result<Gallery, String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
    let (folders, cache, data) = match &o.folder {
        Some(f) => (vec![f.clone()], f.join(".gallery"), f.join(".gallery")),
        None => (roots(&home), home.join(".cache/gallery"), home.join(".local/share/gallery")),
    };
    for dir in [&cache, &data] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let index = Index::open(folders.clone(), cache.join("index"));
    let items = index.items().to_vec();
    log(&format!("{} photos in the list of the last time", items.len()));
    // the pixels of the phone's screen, before there is a window
    let mut shelf = Shelf::new(data.join("albums"), cache.join("thumbs"), (1032, 2272));
    shelf.look_for_deleted(folders);
    let (tell, news) = channel();
    let app = Gallery::new(shelf, items, news, script::play(&o.steps)?, o.until);
    let follow = index.follow(move |items| {
        log(&format!("{} photos after looking through the folders", items.len()));
        let _ = tell.send(items); // nobody listens any more when the app closes
        ui::wake();
    });
    follow.map_err(|e| format!("watching the folders: {e}"))?;
    Ok(app)
}

fn main() {
    START.store(now() - age(), Relaxed);
    let stop = |code: i32, e: String| -> ! {
        eprintln!("{e}");
        leave(code)
    };
    let o = options().unwrap_or_else(|e| stop(2, e));
    log("the program runs");
    if o.profile.is_some() {
        ui::profile::start().unwrap_or_else(|e| stop(2, e));
    }
    let gallery = start(&o).unwrap_or_else(|e| stop(1, e));
    if let Some(t) = o.until {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_nanos((t - now()).max(0) as u64 + 1));
            ui::wake();
        });
    }
    if !o.steps.is_empty() {
        viewer::held::pretend(0); // a test is the same however the phone lies
    }
    let ready = |_: &mut ui::Canvas| {
        log("window ready");
        viewer::held::in_sight(true);
        gallery
    };
    let app = if o.offscreen { ui::offscreen((1032, 2272), ready) } else { ui::run("Gallery", "gallery", ready) };
    if let Err(e) = app {
        stop(1, format!("no window: {e}"));
    }
    if let Some(p) = &o.profile {
        ui::profile::finish(p).unwrap_or_else(|e| eprintln!("{}: {e}", p.display()));
    }
    let memory = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let peak = memory.lines().find(|l| l.starts_with("VmHWM")).map_or(String::new(), |l| l.split_whitespace().skip(1).collect());
    log(&format!("bye, at most {peak} of memory"));
    leave(0);
}
