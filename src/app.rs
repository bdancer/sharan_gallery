//! The pages of the Gallery: Photos, Albums, one album, and the bars above them.
use crate::grid::Grid;
use crate::script::Act;
use library::index::Item;
use library::load::Size;
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use ui::anim::{glide, Anim};
use ui::sys::{ms, now};
use ui::{cover, fade, icon, Align, Canvas, Gesture, Gestures, Phase, Rect, Touch, WHITE};
use viewer::look::{self, fit, medium, semi, theme};
use viewer::pictures::Look;
use viewer::shelf::Shelf;
use viewer::viewer::Viewer;

/// Where the first heading of Photos, the first album and the first row of an album begin.
fn page_top(w: f32) -> f32 {
    look::top(w) + 67.0
}
/// The middle of a page's name.
fn title_y(w: f32) -> f32 {
    look::top(w) + 18.0
}
/// The bar above the photos while some are chosen.
fn head(w: f32) -> f32 {
    look::top(w) + 54.0
}
/// Columns of the albums, and the width of one.
fn album_size(w: f32) -> (usize, f32) {
    let n = if look::wide(w) { 4 } else { 2 };
    (n, (w - 36.0 - 12.0 * (n as f32 - 1.0)) / n as f32)
}
/// The height `y` moved to the nearest row of pixels: two areas that meet there leave no line between them.
fn on_pixel(c: &Canvas, y: f32) -> f32 {
    (y * c.scale).round() / c.scale
}
/// An album's name and number, and the gap below.
const ALBUM_TEXT: f32 = 67.0;
/// How long the day stays after the photos have come to rest.
const DAY_NS: i64 = 900_000_000;

#[derive(Clone, Debug, PartialEq)]
enum Which {
    Camera,
    Favorites,
    Videos,
    Screenshots,
    Own(String),
    /// Recently Deleted: not an album among the others, but a row below them.
    Deleted,
}
impl Which {
    fn name(&self) -> &str {
        match self {
            Which::Camera => "Camera",
            Which::Favorites => "Favorites",
            Which::Videos => "Videos",
            Which::Screenshots => "Screenshots",
            Which::Own(name) => name,
            Which::Deleted => "Recently Deleted",
        }
    }
    fn items(&self, all: &[Arc<Item>], shelf: &Shelf) -> Vec<Arc<Item>> {
        if *self == Which::Deleted {
            return shelf.deleted().to_vec();
        }
        let own = match self {
            Which::Own(name) => shelf.albums().iter().find(|a| a.name == *name).map(|a| &a.photos),
            _ => None,
        };
        let inside = |i: &Item| match self {
            Which::Camera => in_folder(&i.path, "Camera"),
            Which::Favorites => shelf.is_favorite(&i.path),
            Which::Videos => i.video,
            Which::Screenshots => in_folder(&i.path, "Screenshots"),
            Which::Own(_) => own.is_some_and(|p| p.contains(&i.path)),
            Which::Deleted => false,
        };
        all.iter().filter(|i| inside(i)).cloned().collect()
    }
}
fn in_folder(path: &Path, name: &str) -> bool {
    path.parent().is_some_and(|p| p.components().any(|c| c.as_os_str() == name))
}

struct Card {
    which: Which,
    count: usize,
    /// The cover is the first of these that has a picture.
    newest: Vec<Arc<Item>>,
}

pub struct Gallery {
    pub shelf: Shelf,
    /// All photos there are, with the deleted ones.
    all: Vec<Arc<Item>>,
    news: Receiver<Vec<Arc<Item>>>,
    /// The folders were looked through at least once.
    looked: bool,
    revision: u32,
    photos: Grid,
    /// "1,240 photos, 12 videos"
    summary: String,
    cards: Vec<Card>,
    albums_scroll: f32,
    albums_speed: f32,
    /// 0: Photos, 1: Albums.
    page: Anim,
    inside: Option<(Which, Grid)>,
    inside_at: Anim,
    viewer: Option<Viewer>,
    /// The bars for choosing photos.
    choosing: Anim,
    day: Anim,
    /// How far the photos were scrolled, and since when.
    scrolled: (f32, i64),
    gestures: Gestures,
    fingers: u32,
    down_at: i64,
    /// The finger only stopped the scrolling.
    stopped: bool,
    sideways: Option<bool>,
    /// Photos and Albums.
    tabs: [Rect; 2],
    /// Cancel and Select All.
    chips: [Rect; 2],
    new_album: Rect,
    /// The row that opens Recently Deleted.
    deleted: Rect,
    remove_album: Rect,
    screen: (f32, f32),
    last: i64,
    acts: Receiver<Act>,
    until: Option<i64>,
    first_done: bool,
    /// The last frame asked for another one.
    moving: bool,
    /// What is measured right now, and the ms between its frames.
    pace: (String, Vec<f64>),
}
const NOWHERE: Rect = Rect::new(-9.0, -9.0, 0.0, 0.0);

impl Gallery {
    pub fn new(mut shelf: Shelf, all: Vec<Arc<Item>>, news: Receiver<Vec<Arc<Item>>>, acts: Receiver<Act>, until: Option<i64>) -> Gallery {
        let screen = (387.0, 852.0);
        let photos = Grid::new(all.clone(), page_top(screen.0), true, shelf.today(), screen);
        // the first thumbnails are loaded while the window opens
        photos.want(&mut shelf);
        shelf.pics.ask();
        Gallery {
            shelf,
            all,
            news,
            looked: false,
            revision: 0,
            photos,
            summary: String::new(),
            cards: vec![],
            albums_scroll: 0.0,
            albums_speed: 0.0,
            page: Anim::at(0.0),
            inside: None,
            inside_at: Anim::at(0.0),
            viewer: None,
            choosing: Anim::at(0.0),
            day: Anim::at(0.0),
            scrolled: (0.0, 0),
            gestures: Gestures::default(),
            fingers: 0,
            down_at: 0,
            stopped: false,
            sideways: None,
            tabs: [NOWHERE; 2],
            chips: [NOWHERE; 2],
            new_album: NOWHERE,
            deleted: NOWHERE,
            remove_album: NOWHERE,
            screen,
            last: 0,
            acts,
            until,
            first_done: false,
            moving: false,
            pace: Default::default(),
        }
    }

    /// The phone was turned: what was in sight stays in sight.
    fn resize(&mut self, screen: (f32, f32)) {
        let row = |w: f32| (album_size(w).0 as f32, album_size(w).1 + ALBUM_TEXT);
        let ((n, high), (m, new)) = (row(self.screen.0), row(screen.0));
        self.albums_scroll *= n / m * new / high;
        self.albums_speed = 0.0;
        self.screen = screen;
        for grid in std::iter::once(&mut self.photos).chain(self.inside.as_mut().map(|i| &mut i.1)) {
            grid.resize(screen, page_top(screen.0));
        }
    }
    /// After a change in the folders, a delete, an undo, or another favorite or album.
    fn refresh(&mut self) {
        self.revision = self.shelf.revision;
        let (seen, today) = (self.shelf.visible(&self.all), self.shelf.today());
        let fixed = [Which::Camera, Which::Favorites, Which::Videos, Which::Screenshots];
        let own = self.shelf.albums().iter().map(|a| Which::Own(a.name.clone()));
        let cards = fixed.into_iter().chain(own).map(|which| {
            let items = which.items(&seen, &self.shelf);
            // ponytail: an album whose twelve newest files all have no picture shows the sign for that
            Card { which, count: items.len(), newest: items.iter().take(12).cloned().collect() }
        });
        self.cards = cards.filter(|c| c.count > 0 || matches!(c.which, Which::Own(_))).collect();
        if let Some((which, grid)) = &mut self.inside {
            if matches!(which, Which::Own(n) if !self.shelf.albums().iter().any(|a| a.name == *n)) {
                self.inside_at.go(0.0, 240.0, now()); // the album was removed
            }
            grid.set_items(which.items(&seen, &self.shelf), today);
        }
        let videos = seen.iter().filter(|i| i.video).count();
        self.summary = look::count(seen.len() - videos, "photo");
        if videos > 0 {
            self.summary += &format!(", {}", look::count(videos, "video"));
        }
        self.photos.set_items(seen, today);
    }
    /// The photos that can be seen now: those of the open album, or all.
    fn grid(&mut self) -> Option<&mut Grid> {
        match &mut self.inside {
            Some((_, g)) if self.inside_at.to > 0.0 => Some(g),
            _ => (self.page.to == 0.0).then_some(&mut self.photos),
        }
    }
    /// Recently Deleted is open.
    fn in_deleted(&self) -> bool {
        matches!(&self.inside, Some((Which::Deleted, _)) if self.inside_at.to > 0.0)
    }
    fn own_album(&self) -> Option<String> {
        match &self.inside {
            Some((Which::Own(name), _)) if self.inside_at.to > 0.0 => Some(name.clone()),
            _ => None,
        }
    }
    fn choosing(&mut self) -> bool {
        self.grid().is_some_and(|g| g.picked.is_some())
    }
    fn stop_choosing(&mut self) {
        if let Some(g) = self.grid() {
            g.picked = None;
        }
    }

    fn draw_photos(&mut self, c: &mut Canvas, x: f32, hidden: Option<&Path>) -> bool {
        let y = -self.photos.scroll;
        let title = y + title_y(c.w);
        c.text("Photos", x + 18.0, title, semi(28.0), Align::Left, theme().on);
        if self.photos.items.is_empty() {
            if self.looked {
                nothing(c, x, "No Photos Yet", "Photos you take appear here.");
            }
            return false;
        }
        c.text(&self.summary, x + 18.0, title + 28.0, medium(14.0), Align::Left, theme().sub);
        self.photos.label = self.day.value(now());
        self.photos.draw(c, &mut self.shelf, x, hidden)
    }
    fn card(&self, i: usize) -> Rect {
        let (n, side) = album_size(self.screen.0);
        let y = page_top(self.screen.0) + 4.0 + (i / n) as f32 * (side + ALBUM_TEXT);
        Rect::new(18.0 + (i % n) as f32 * (side + 12.0), y - self.albums_scroll, side, side)
    }
    fn draw_albums(&mut self, c: &mut Canvas, x: f32, dt: f32) -> bool {
        let (n, side) = album_size(c.w);
        let end = page_top(c.w) + 8.0 + self.cards.len().div_ceil(n) as f32 * (side + ALBUM_TEXT);
        let (d, v) = glide(self.albums_speed, dt);
        let to = self.albums_scroll + d;
        self.albums_scroll = to.clamp(0.0, (end + 240.0 - c.h).max(0.0));
        self.albums_speed = if to == self.albums_scroll { v } else { 0.0 };
        c.text("Albums", x + 18.0, title_y(c.w) - self.albums_scroll, semi(28.0), Align::Left, theme().on);
        for (i, card) in self.cards.iter().enumerate() {
            let r = self.card(i);
            let r = Rect { x: r.x + x, ..r };
            if r.y > c.h || r.y + r.h + 50.0 < 0.0 {
                continue;
            }
            c.rect(r, 20.0, theme().chip);
            let (mx, my) = r.center();
            // a kind of file that cannot be shown is passed over
            let job = card.newest.iter().map(|i| (i.clone(), Size::Thumb)).find(|j| {
                self.shelf.pics.want(j.clone());
                !matches!(self.shelf.pics.look(j), Look::Failed)
            });
            match job.as_ref().map(|j| self.shelf.pics.look(j)) {
                Some(Look::Ready(tex, a)) => c.picture(tex, cover(tex.w, tex.h, 1.0, 0, false), r, 20.0, fade(WHITE, a)),
                Some(_) => {}
                None if card.newest.is_empty() => c.icon(icon::PHOTO, mx, my, 44.0, theme().sub),
                None => c.icon(icon::PHOTO_OFF, mx, my, 44.0, theme().sub),
            }
            let name = fit(c, card.which.name(), semi(15.0), r.w);
            c.text(&name, r.x, r.y + r.h + 18.0, semi(15.0), Align::Left, theme().on);
            c.text(&look::grouped(card.count), r.x, r.y + r.h + 38.0, medium(13.0), Align::Left, theme().sub);
        }
        self.new_album = Rect::new(18.0, end - self.albums_scroll, c.w.min(480.0) - 36.0, 56.0);
        self.deleted = Rect { y: self.new_album.y + 64.0, ..self.new_album };
        let count = match self.shelf.deleted().len() {
            0 => String::new(),
            n => look::grouped(n),
        };
        for (r, icon, name, beside) in
            [(self.new_album, icon::PLUS, "New Album", ""), (self.deleted, icon::TRASH, "Recently Deleted", &*count)]
        {
            let y = r.center().1;
            c.rect(Rect { x: x + r.x, ..r }, 16.0, theme().chip);
            c.icon(icon, x + 48.0, y, 24.0, theme().on);
            c.text(name, x + 72.0, y, medium(16.0), Align::Left, theme().on);
            c.text(beside, x + r.x + r.w - 18.0, y, medium(15.0), Align::Right, theme().sub);
        }
        self.albums_speed != 0.0
    }
    fn draw_inside(&mut self, c: &mut Canvas, x: f32, hidden: Option<&Path>) -> bool {
        let Some((which, grid)) = &mut self.inside else { return false };
        c.rect(Rect::new(x, 0.0, c.w, c.h), 0.0, theme().page);
        let y = title_y(c.w) - grid.scroll;
        let name = fit(c, which.name(), semi(28.0), c.w - 90.0);
        c.text(&name, x + 72.0, y, semi(28.0), Align::Left, theme().on);
        let deleted = *which == Which::Deleted;
        let count = look::count(grid.items.len(), "item") + if deleted && !grid.items.is_empty() { ", each kept for 30 days" } else { "" };
        c.text(&count, x + 72.0, y + 28.0, medium(14.0), Align::Left, theme().sub);
        let moving = grid.draw(c, &mut self.shelf, x, hidden);
        self.remove_album = NOWHERE;
        if grid.items.is_empty() && deleted {
            nothing(c, x, "Nothing Deleted", "Deleted photos stay here for 30 days.");
        } else if grid.items.is_empty() {
            nothing(c, x, "No Photos in This Album", "Hold a photo, then tap Add to Album.");
            if matches!(which, Which::Own(_)) {
                let left = x + (c.w - 32.0 - c.width("Remove Album", semi(14.0))) / 2.0;
                self.remove_album = look::chip(c, "Remove Album", left, c.h / 2.0 + 94.0, false, (theme().chip, theme().bad));
            }
        }
        moving
    }
    /// Everything above the pages, below the viewer.
    fn draw_bars(&mut self, c: &mut Canvas, t: i64) -> bool {
        let (w, inside) = (c.w, self.inside_at.value(t));
        let albums = self.albums_scroll;
        let strong = (self.grid().map_or(albums, |g| g.scroll) / 30.0).min(1.0);
        let edge = on_pixel(c, 32.0);
        c.rect(Rect::new(0.0, 0.0, w, edge), 0.0, fade(theme().page, strong));
        c.gradient(Rect::new(0.0, edge, w, 40.0), fade(theme().page, strong), fade(theme().page, 0.0));
        if inside > 0.0 {
            let back = look::back(w);
            look::round_button(c, theme(), Rect { x: back.x + w * (1.0 - inside), ..back }, icon::CHEVRON_LEFT, 1.0);
        }

        // the day of the photos at the top, while they move
        if self.photos.scroll != self.scrolled.0 {
            self.scrolled = (self.photos.scroll, t);
        }
        let alone = self.page.to == 0.0 && inside == 0.0 && self.viewer.is_none() && self.photos.picked.is_none();
        let show = alone && self.photos.scroll > 90.0 && t - self.scrolled.1 < DAY_NS;
        if show {
            self.shelf.wake_at(self.scrolled.1 + DAY_NS);
        }
        if show != (self.day.to > 0.0) {
            self.day.go(show as u8 as f32, 200.0, t);
        }
        let a = self.day.value(t);
        if a > 0.0 {
            let day = self.photos.day();
            let pill = Rect::around(w / 2.0, look::top(w) + 15.0, c.width(day, semi(14.0)) + 28.0, 30.0);
            c.rect(pill, 15.0, fade(theme().bar(), a));
            c.text(day, w / 2.0, pill.center().1, semi(14.0), Align::Center, fade(theme().on, a));
        }

        let choosing = self.choosing();
        if choosing != (self.choosing.to > 0.0) {
            self.choosing.go(choosing as u8 as f32, 220.0, t);
        }
        let k = self.choosing.value(t);
        // what lies under the bar at the bottom fades into the page, as at the top
        let (shade, edge) = (fade(theme().page, (1.0 - k.max(inside)).max(k)), on_pixel(c, c.h - 80.0));
        c.gradient(Rect::new(0.0, edge - 90.0, w, 90.0), fade(theme().page, 0.0), shade);
        c.rect(Rect::new(0.0, edge, w, c.h - edge), 0.0, shade);
        if k.max(inside) < 1.0 {
            self.draw_tabs(c, self.page.value(t), 100.0 * k.max(inside));
        }
        if k > 0.0 {
            let n = self.grid().and_then(|g| g.picked.as_ref()).map_or(0, |p| p.len());
            let y = head(w) * k;
            c.rect(Rect::new(0.0, 0.0, w, y + 6.0 * k), 0.0, theme().page);
            let title = if n == 0 { "Select Photos".into() } else { format!("{} Selected", look::grouped(n)) };
            self.chips[0] = look::chip(c, "Cancel", 16.0, y - 52.0, false, (theme().chip, theme().on));
            self.chips[1] = look::chip(c, "Select All", w - 16.0, y - 52.0, true, (theme().chip, theme().on));
            let middle = (self.chips[0].x + self.chips[0].w + self.chips[1].x) / 2.0;
            c.text(&title, middle, y - 32.0, semi(16.0), Align::Center, theme().on);
            let third = if self.own_album().is_some() { (icon::X, "Remove") } else { (icon::FOLDER_PLUS, "Add to Album") };
            let a = if n == 0 && choosing { 0.4 } else { 1.0 };
            let (on, bad) = (fade(theme().on, a), fade(theme().bad, a));
            let list = if self.in_deleted() {
                vec![(icon::RESTORE, "Recover", on), (icon::TRASH, "Delete Now", bad)]
            } else {
                vec![(icon::SHARE_2, "Share", on), (icon::HEART, "Favorite", on), (third.0, third.1, on), (icon::TRASH, "Delete", bad)]
            };
            let bar = look::bar(w, c.h);
            look::actions(c, theme(), &list, Rect { y: bar.y + 110.0 * (1.0 - k), ..bar }, 1.0);
        }
        self.shelf.draw_status(c, 1.0);
        self.day.moving(t) || self.choosing.moving(t)
    }
    /// `k`: from Photos (0) to Albums (1).
    fn draw_tabs(&mut self, c: &mut Canvas, k: f32, away: f32) {
        let names = [(icon::PHOTO, "Photos"), (icon::LIBRARY_PHOTO, "Albums")];
        let widths = names.map(|n| c.width(n.1, semi(15.0)) + 68.0);
        let pill = Rect::around(c.w / 2.0, c.h - 56.0 + away, widths[0] + widths[1] + 14.0, 60.0);
        c.rect(pill, 30.0, theme().bar());
        self.tabs[0] = Rect::new(pill.x + 5.0, pill.y + 5.0, widths[0], 50.0);
        self.tabs[1] = Rect::new(pill.x + 9.0 + widths[0], pill.y + 5.0, widths[1], 50.0);
        c.rect(self.tabs[0].to(self.tabs[1], k), 25.0, theme().accent);
        let (sub, dark) = (theme().sub, theme().on_accent);
        for ((icon, name), (tab, on)) in names.into_iter().zip(self.tabs.iter().zip([1.0 - k, k])) {
            let color = [0, 1, 2, 3].map(|n| sub[n] + (dark[n] - sub[n]) * on);
            c.icon(icon, tab.x + 30.0, pill.center().1, 20.0, color);
            c.text(name, tab.x + 48.0, pill.center().1, semi(15.0), Align::Left, color);
        }
    }

    fn gesture(&mut self, g: Gesture) {
        let t = now();
        match g {
            Gesture::Tap(x, y) | Gesture::DoubleTap(x, y) if !self.stopped => self.tapped(x, y, t),
            Gesture::Hold(x, y) if !self.stopped && y > look::top(self.screen.0) && y < self.screen.1 - 100.0 => {
                if let Some(g) = self.grid() {
                    g.begin_sweep(x, y);
                }
            }
            Gesture::Drag { x, y, dx, dy } => {
                let sideways = *self.sideways.get_or_insert(dx.abs() > 1.5 * dy.abs());
                let marks = self.grid().is_some_and(|g| g.sweep(x, y));
                if marks || sideways {
                    return;
                }
                match self.grid() {
                    Some(g) => g.drag(dy),
                    None => self.albums_scroll -= dy,
                }
            }
            Gesture::Pinch { y, by, dy, .. } => {
                if let Some(g) = self.grid() {
                    g.drag(dy);
                    g.pinch(y, by);
                }
            }
            Gesture::Fling(_, vy) if self.sideways != Some(true) => match self.grid() {
                Some(g) => g.fling(vy),
                None => self.albums_speed = -vy,
            },
            // to the page beside, or back from an album
            Gesture::Fling(vx, _) if vx.abs() > 400.0 && !self.choosing() => {
                if self.inside_at.to == 0.0 {
                    self.page.go(if vx < 0.0 { 1.0 } else { 0.0 }, 240.0, t);
                } else if vx > 0.0 {
                    self.inside_at.go(0.0, 240.0, t);
                }
            }
            _ => {}
        }
    }
    fn tapped(&mut self, x: f32, y: f32, t: i64) {
        if self.choosing() {
            return self.tapped_choosing(x, y);
        }
        if self.inside_at.to > 0.0 {
            if look::back(self.screen.0).grow(6.0).has(x, y) {
                return self.inside_at.go(0.0, 240.0, t);
            }
            if let Some(name) = self.own_album().filter(|_| self.remove_album.grow(4.0).has(x, y)) {
                return self.shelf.remove_album(&name);
            }
        } else if let Some(i) = self.tabs.iter().position(|r| r.grow(5.0).has(x, y)) {
            if self.page.to == 0.0 && i == 0 {
                self.photos.drag(1e9); // Photos again: to the newest
            }
            return self.page.go(i as f32, 240.0, t);
        }
        let deleted = self.in_deleted();
        if let Some(g) = self.grid() {
            match g.at(x, y) {
                // a deleted photo is not opened, only chosen: to recover it, or to delete it for good
                Some(i) if deleted => {
                    g.picked.get_or_insert_default();
                    g.toggle(i);
                }
                Some(i) => self.viewer = Some(Viewer::open(g.items.clone(), &g.items[i].path)),
                None => {}
            }
            return;
        }
        if self.new_album.has(x, y) {
            return self.shelf.choose_album(vec![]);
        }
        let hit = |r: Rect| Rect { h: r.h + 50.0, ..r }.has(x, y);
        let card = (0..self.cards.len()).find(|&i| hit(self.card(i))).map(|i| self.cards[i].which.clone());
        if let Some(which) = if self.deleted.has(x, y) { Some(Which::Deleted) } else { card } {
            let items = which.items(&self.photos.items, &self.shelf);
            self.inside = Some((which, Grid::new(items, page_top(self.screen.0), false, self.shelf.today(), self.screen)));
            self.inside_at.go(1.0, 240.0, t);
        }
    }
    fn tapped_choosing(&mut self, x: f32, y: f32) {
        let deleted = self.in_deleted();
        let action = look::action_at(look::bar(self.screen.0, self.screen.1), if deleted { 2 } else { 4 }, x, y);
        let [cancel, all] = self.chips.map(|r| r.grow(6.0).has(x, y));
        let head = head(self.screen.0);
        let Some(g) = self.grid() else { return };
        let picked = match action {
            _ if cancel => return self.stop_choosing(),
            _ if all => return g.picked = Some(g.items.iter().map(|i| i.path.clone()).collect()),
            _ if y < head => return,
            None => return g.at(x, y).map_or((), |i| g.toggle(i)),
            Some(_) => g.picked_items(),
        };
        if picked.is_empty() {
            return;
        }
        match (action, self.own_album()) {
            (Some(0), _) if deleted => self.shelf.recover(&picked),
            (Some(_), _) if deleted => self.shelf.delete_now(picked),
            (Some(0), _) => self.shelf.share(&picked),
            (Some(1), _) => self.shelf.favorite(&picked),
            (Some(2), Some(album)) => self.shelf.remove_from_album(&album, &picked),
            (Some(2), None) => self.shelf.choose_album(picked),
            _ => self.shelf.delete(picked),
        }
        self.stop_choosing();
    }
    fn act(&mut self, a: Act) {
        match a {
            Act::Touch(t) => ui::App::touch(self, &t),
            Act::Turn(by) => viewer::held::pretend(by),
            Act::Shot(file) => ui::save_frame(file),
            Act::Measure => ui::measure(false),
            Act::Say(text) => {
                let frames = self.viewer.as_ref().map_or(0, Viewer::video_frames);
                crate::log(&format!("{text} (video frames {frames})"));
            }
            Act::Pace(of) => {
                let mut v = std::mem::take(&mut self.pace.1);
                v.sort_by(f64::total_cmp);
                if let (Some(half), Some(worst)) = (v.get(v.len() / 2), v.last()) {
                    // the phone's display: 90 pictures a second
                    let late = v.iter().filter(|&&p| p > 2000.0 / 90.0).count();
                    crate::log(&format!(
                        "{}: {} frames, {half:.1} ms apart, {late} over two periods, worst {worst:.1}",
                        self.pace.0,
                        v.len()
                    ));
                }

                self.pace.0 = of;
            }
            Act::Close => self.until = Some(0),
        }
    }
}
/// An empty page says why.
fn nothing(c: &mut Canvas, x: f32, what: &str, why: &str) {
    let (x, y) = (x + c.w / 2.0, c.h / 2.0 - 54.0);
    c.icon(icon::PHOTO, x, y, 64.0, theme().sub);
    c.text(what, x, y + 64.0, semi(19.0), Align::Center, theme().on);
    c.text(why, x, y + 92.0, medium(15.0), Align::Center, theme().sub);
}

impl ui::App for Gallery {
    fn draw(&mut self, c: &mut Canvas) -> bool {
        let t = now();
        if self.screen != (c.w, c.h) {
            self.resize((c.w, c.h));
        }
        while let Ok(a) = self.acts.try_recv() {
            self.act(a);
        }
        while let Ok(list) = self.news.try_recv() {
            if !self.looked {
                self.shelf.tidy(&list); // once, with the first list that is complete
            }
            (self.all, self.looked, self.revision) = (list, true, 0);
            let shown = self.inside.as_ref().map_or_else(|| self.all.clone(), |(w, _)| w.items(&self.all, &self.shelf));
            if let Some(v) = &mut self.viewer {
                v.set_items(shown);
            }
        }
        if self.moving && !self.pace.0.is_empty() {
            self.pace.1.push(ms(t - self.last));
        }
        let dt = (ms(t - self.last) as f32 / 1000.0).clamp(0.0, 0.05);
        self.last = t;
        // a resting finger has no event of its own: look again until it is a hold
        let mut moving = self.fingers == 1 && ms(t - self.down_at) < 450.0 && self.viewer.is_none();
        if let Some(g) = self.gestures.tick(t).filter(|_| self.viewer.is_none()) {
            self.gesture(g);
        }
        self.shelf.begin();
        if self.revision != self.shelf.revision {
            self.refresh();
        }

        c.rect(c.whole(), 0.0, theme().page);
        let viewed = self.viewer.as_ref().and_then(|v| v.current()).map(|i| i.path.clone());
        if !self.viewer.as_ref().is_some_and(Viewer::covers) {
            let (page, inside) = (self.page.value(t), self.inside_at.value(t));
            if page < 1.0 && inside < 1.0 {
                moving |= self.draw_photos(c, -page * c.w, viewed.as_deref());
            }
            if page > 0.0 && inside < 1.0 {
                moving |= self.draw_albums(c, (1.0 - page) * c.w, dt);
            }
            if inside > 0.0 {
                moving |= self.draw_inside(c, (1.0 - inside) * c.w, viewed.as_deref());
            } else if self.inside_at.to == 0.0 {
                self.inside = None;
            }
            moving |= self.draw_bars(c, t);
        }
        if let Some(mut v) = self.viewer.take() {
            let covered = v.covers();
            let home = self.grid().and_then(|g| {
                let i = g.index(viewed.as_deref()?)?;
                if covered {
                    g.reveal(i); // where it goes back to can be seen then
                }
                Some((g.place(i), 0.0))
            });
            moving |= v.draw(c, &mut self.shelf, home);
            if v.closed() {
                moving = true;
            } else {
                self.viewer = Some(v);
            }
        }
        moving |= self.shelf.draw(c);
        if !self.first_done && !self.photos.items.is_empty() && self.photos.complete(&self.shelf) {
            self.first_done = true;
            crate::log("every thumbnail of the first screen is in this frame");
        }
        self.moving = moving || self.page.moving(t) || self.inside_at.moving(t);
        self.moving
    }

    fn touch(&mut self, t: &Touch) {
        if self.shelf.touch(t) {
            return;
        }
        if let Some(v) = &mut self.viewer {
            return v.touch(t, &mut self.shelf);
        }
        match t.phase {
            Phase::Down => {
                self.fingers += 1;
                self.down_at = t.at;
                if self.fingers == 1 {
                    self.sideways = None;
                    let albums = std::mem::take(&mut self.albums_speed).abs() > 60.0;
                    self.stopped = self.grid().map_or(albums, Grid::stop);
                }
            }
            Phase::Up | Phase::Cancel => self.fingers = self.fingers.saturating_sub(1),
            Phase::Move => {}
        }
        let gesture = self.gestures.touch(t);
        if self.fingers == 0 {
            if let Some(true) = self.grid().map(Grid::let_go) {
                return; // the finger marked photos: nothing glides on
            }
        }
        if let Some(g) = gesture {
            self.gesture(g);
        }
    }
    fn turned(&mut self) -> usize {
        self.shelf.turned()
    }
    fn visible(&mut self, on: bool) {
        viewer::held::in_sight(on);
        if on {
            self.shelf.reload();
        } else if let Some(v) = &mut self.viewer {
            v.pause();
        }
    }
    fn done(&mut self) -> bool {
        self.until.is_some_and(|t| now() > t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders() {
        assert!(in_folder(Path::new("/h/Pictures/Camera/a.jpg"), "Camera"));
        assert!(!in_folder(Path::new("/h/Pictures/Camera"), "Camera") && !in_folder(Path::new("/h/Cameras/a.jpg"), "Camera"));
    }
}
