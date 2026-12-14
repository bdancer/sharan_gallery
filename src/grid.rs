//! Photos in columns under the headings of their days: where each one is, scrolling, pinching to other columns, and
//! marking.
use library::index::Item;
use library::load::Size;
use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ui::anim::{ease, glide, Anim};
use ui::sys::{ms, now};
use ui::{cover, fade, icon, Align, Canvas, Rect, WHITE};
use viewer::look::{self, medium, semi};
use viewer::pictures::Look;
use viewer::shelf::Shelf;
use viewer::{days, look::theme};

const GAP: f32 = 3.0;
const HEADING: f32 = 52.0;
/// Below the last row, for the bar.
const FOOT: f32 = 120.0;
/// The three sizes of the small pictures, as columns on an upright and on a wide screen: they stay about as large, only
/// the largest get smaller, so that more than one row fits.
const COLUMNS: [[usize; 2]; 3] = [[1, 3], [3, 6], [5, 11]];
const CHANGE_MS: f32 = 260.0;
const MARK_MS: f64 = 160.0;
/// A finger this near to the edge scrolls while it marks: this part of the height.
const EDGE: f32 = 0.13;

struct Section {
    title: String,
    beside: String,
    first: usize,
    /// Of the heading; the photos begin HEADING lower.
    y: f32,
}
/// Where everything is on the page, before scrolling.
struct Layout {
    columns: usize,
    side: f32,
    count: usize,
    heading: f32,
    sections: Vec<Section>,
    height: f32,
}
impl Layout {
    /// Headings only with `today`.
    fn new(items: &[Arc<Item>], columns: usize, w: f32, top: f32, today: Option<i64>) -> Layout {
        let side = (w - GAP * (columns as f32 - 1.0)) / columns as f32;
        let heading = if today.is_some() { HEADING } else { 0.0 };
        let (mut sections, mut y, mut first) = (vec![], top, 0);
        let day = |i: usize| items[i].when.div_euclid(86_400);
        while first < items.len() {
            let mut end = items.len();
            let mut section = Section { title: String::new(), beside: String::new(), first, y };
            if let Some(today) = today {
                end = (first..items.len()).find(|&i| !days::same_section(day(first), day(i), today)).unwrap_or(end);
                (section.title, section.beside) = days::heading(day(end - 1), day(first), today);
            }
            sections.push(section);
            y += heading + (end - first).div_ceil(columns) as f32 * (side + GAP);
            first = end;
        }
        Layout { columns, side, count: items.len(), heading, sections, height: y + FOOT }
    }
    /// Which section's number is it?
    fn section_of(&self, i: usize) -> usize {
        self.sections.partition_point(|s| s.first <= i).saturating_sub(1)
    }
    fn end(&self, section: usize) -> usize {
        self.sections.get(section + 1).map_or(self.count, |s| s.first)
    }
    fn tile(&self, i: usize) -> Rect {
        let s = &self.sections[self.section_of(i)];
        let (row, column) = ((i - s.first) / self.columns, (i - s.first) % self.columns);
        let step = self.side + GAP;
        Rect::new(column as f32 * step, s.y + self.heading + row as f32 * step, self.side, self.side)
    }
    /// The photos of the rows between two heights.
    fn between(&self, from: f32, to: f32) -> Range<usize> {
        let at = |y: f32, up: bool| {
            let n = self.sections.partition_point(|s| s.y <= y).saturating_sub(1);
            let Some(s) = self.sections.get(n) else { return 0 };
            let row = ((y - s.y - self.heading) / (self.side + GAP)).floor().max(0.0) as usize + up as usize;
            (s.first + row * self.columns).min(self.end(n))
        };
        if self.count == 0 {
            return 0..0;
        }
        let first = at(from, false);
        // rows that end at a section's end: the next one begins a new row
        first..at(to, true).max(first)
    }
    fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.between(y, y).find(|&i| self.tile(i).grow(GAP / 2.0).has(x, y))
    }
}

/// A heading whose middle is `y` below the top: the day's label (30 units high, `label` strong) takes its place there.
fn heading_strength(y: f32, label: f32) -> f32 {
    1.0 - label * (1.0 - ((y - 40.0) / 14.0).clamp(0.0, 1.0))
}

#[derive(Clone, Copy)]
struct Sweep {
    /// The finger, on the screen.
    at: (f32, f32),
    last: usize,
    on: bool,
}

pub struct Grid {
    pub items: Vec<Arc<Item>>,
    layout: Layout,
    /// Where the photos came from while the number of columns changes, and how far it was scrolled.
    old: Option<(Layout, f32)>,
    change: Anim,
    pinched: f32,
    pub scroll: f32,
    /// Units per second.
    speed: f32,
    last: i64,
    /// Where the first heading or row begins.
    top: f32,
    with_days: bool,
    today: i64,
    screen: (f32, f32),
    /// How strongly the day is shown at the top of the screen: a heading that passes below it fades by as much.
    pub label: f32,
    /// Marked photos; none while nothing is being chosen.
    pub picked: Option<HashSet<PathBuf>>,
    marked: Vec<(usize, i64)>,
    sweep: Option<Sweep>,
    /// Which of COLUMNS.
    size: usize,
    /// How far it was scrolled after the phone was turned, and before: for turning it back.
    kept: Option<(f32, f32)>,
}
impl Grid {
    pub fn new(items: Vec<Arc<Item>>, top: f32, with_days: bool, today: i64, screen: (f32, f32)) -> Grid {
        Grid {
            layout: Layout::new(&items, COLUMNS[1][look::wide(screen.0) as usize], screen.0, top, with_days.then_some(today)),
            items,
            old: None,
            change: Anim::at(1.0),
            pinched: 1.0,
            scroll: 0.0,
            speed: 0.0,
            last: 0,
            top,
            with_days,
            today,
            screen,
            label: 0.0,
            picked: None,
            marked: vec![],
            sweep: None,
            size: 1,
            kept: None,
        }
    }
    /// The phone was turned: the photo in the middle stays there.
    pub fn resize(&mut self, screen: (f32, f32), top: f32) {
        if screen == self.screen {
            return;
        }
        let was = self.scroll;
        let middle = was + self.screen.1 / 2.0;
        let i = self.layout.between(middle, middle).start + self.layout.columns / 2;
        let back = self.kept.filter(|k| k.0 == was).map(|k| k.1);
        (self.screen, self.top, self.old) = (screen, top, None);
        self.layout = self.lay_out();
        self.scroll = match self.items.len() {
            // at the newest photos it stays at the newest photos
            n if was > 0.0 && n > 0 => back.unwrap_or(self.layout.tile(i.min(n - 1)).center().1 - screen.1 / 2.0),
            _ => 0.0,
        };
        self.limit();
        self.kept = Some((self.scroll, was));
    }
    fn lay_out(&self) -> Layout {
        Layout::new(
            &self.items,
            COLUMNS[self.size][look::wide(self.screen.0) as usize],
            self.screen.0,
            self.top,
            self.with_days.then_some(self.today),
        )
    }
    /// The photo in the first row stays where it is.
    pub fn set_items(&mut self, items: Vec<Arc<Item>>, today: i64) {
        let from = self.scroll + look::top(self.screen.0);
        let first = (self.scroll > self.top).then(|| self.layout.between(from, from).start);
        let anchor = first.and_then(|i| Some((self.items.get(i)?.path.clone(), self.layout.tile(i).y)));
        (self.items, self.today, self.old, self.kept) = (items, today, None, None);
        self.layout = self.lay_out();
        if let Some((path, y)) = anchor {
            if let Some(i) = self.items.iter().position(|i| i.path == path) {
                self.scroll += self.layout.tile(i).y - y;
            }
        }
        if let Some(p) = &mut self.picked {
            p.retain(|p| self.items.iter().any(|i| i.path == *p));
        }
        self.limit();
    }
    fn limit(&mut self) {
        let most = (self.layout.height - self.screen.1).max(0.0);
        if self.scroll < 0.0 || self.scroll > most {
            self.speed = 0.0;
        }
        self.scroll = self.scroll.clamp(0.0, most);
    }

    /// On the screen, as long as it is not changing columns.
    pub fn place(&self, i: usize) -> Rect {
        let r = self.layout.tile(i);
        Rect { y: r.y - self.scroll, ..r }
    }
    pub fn index(&self, path: &Path) -> Option<usize> {
        self.items.iter().position(|i| i.path == path)
    }
    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.layout.at(x, y + self.scroll)
    }
    /// Scrolls until this photo can be seen.
    pub fn reveal(&mut self, i: usize) {
        let r = self.place(i);
        if r.y < 0.0 || r.y + r.h > self.screen.1 - 110.0 {
            self.scroll += r.center().1 - self.screen.1 / 2.0;
            self.limit();
        }
    }
    /// The heading of the first row below the top.
    pub fn day(&self) -> &str {
        let n = self.layout.sections.partition_point(|s| s.y <= self.scroll + look::top(self.screen.0)).saturating_sub(1);
        self.layout.sections.get(n).map_or("", |s| &s.title)
    }

    pub fn drag(&mut self, dy: f32) {
        self.scroll -= dy;
        self.speed = 0.0;
        self.limit();
    }
    pub fn fling(&mut self, vy: f32) {
        self.speed = -vy;
    }
    /// True: it was moving, so the finger only stops it.
    pub fn stop(&mut self) -> bool {
        std::mem::take(&mut self.speed).abs() > 60.0
    }
    /// Fingers open by `by` around the height `y`: from one step on there are fewer columns, or more.
    pub fn pinch(&mut self, y: f32, by: f32) {
        self.pinched *= by;
        let size = match self.pinched {
            p if p > 1.35 => self.size.saturating_sub(1),
            p if p < 0.74 => (self.size + 1).min(COLUMNS.len() - 1),
            _ => return,
        };
        self.pinched = 1.0;
        if size == self.size {
            return;
        }
        (self.size, self.kept) = (size, None);
        let middle = self.at(self.screen.0 / 2.0, y).or(self.layout.between(self.scroll + y, self.scroll + y).next());
        let new = self.lay_out();
        let old = std::mem::replace(&mut self.layout, new);
        let was = self.scroll;
        if let Some(i) = middle {
            self.scroll += self.layout.tile(i).center().1 - old.tile(i).center().1;
        }
        self.limit();
        self.old = Some((old, was));
        self.change = Anim::at(0.0);
        self.change.go(1.0, CHANGE_MS, now());
    }

    fn mark(&mut self, i: usize, on: bool) {
        let (Some(p), Some(item)) = (&mut self.picked, self.items.get(i)) else { return };
        if if on { p.insert(item.path.clone()) } else { p.remove(&item.path) } {
            self.marked.retain(|m| m.0 != i);
            self.marked.push((i, now()));
        }
    }
    pub fn toggle(&mut self, i: usize) {
        let on = !self.picked.as_ref().is_some_and(|p| p.contains(&self.items[i].path));
        self.mark(i, on);
    }
    /// A finger rests on a photo: it is marked, and all others that the finger passes from now on.
    pub fn begin_sweep(&mut self, x: f32, y: f32) {
        let Some(i) = self.at(x, y) else { return };
        self.picked.get_or_insert_default();
        let on = !self.picked.as_ref().is_some_and(|p| p.contains(&self.items[i].path));
        self.mark(i, on);
        self.sweep = Some(Sweep { at: (x, y), last: i, on });
    }
    /// False: nothing is being marked.
    pub fn sweep(&mut self, x: f32, y: f32) -> bool {
        let Some(mut s) = self.sweep else { return false };
        s.at = (x, y);
        if let Some(i) = self.at(x, y) {
            (i.min(s.last)..=i.max(s.last)).for_each(|i| self.mark(i, s.on));
            s.last = i;
        }
        self.sweep = Some(s);
        true
    }
    /// All fingers left. True: they were marking.
    pub fn let_go(&mut self) -> bool {
        self.pinched = 1.0;
        self.sweep.take().is_some()
    }
    pub fn picked_items(&self) -> Vec<Arc<Item>> {
        let p = self.picked.as_ref();
        self.items.iter().filter(|i| p.is_some_and(|p| p.contains(&i.path))).cloned().collect()
    }

    /// The photos that the next frame shows, then those just outside it.
    pub fn want(&self, shelf: &mut Shelf) {
        let (h, y) = (self.screen.1, self.scroll);
        let seen = self.layout.between(y, y + h);
        // the larger half of what is loaded in advance lies in the direction of the movement
        let (up, down) = if self.speed < 0.0 { (h, h * 0.3) } else { (h * 0.3, h) };
        let (before, after) = (self.layout.between(y - up, y).start..seen.start, seen.end..self.layout.between(y, y + h + down).end);
        let large = self.size == 0;
        for i in seen.clone() {
            let item = &self.items[i];
            if !(large && shelf.pics.want((item.clone(), Size::Screen))) {
                shelf.pics.want((item.clone(), Size::Thumb));
            }
        }
        for i in after.chain(before.rev()).take(60) {
            shelf.pics.want((self.items[i].clone(), Size::Thumb));
        }
    }
    /// Every photo on the screen has its picture, for measurements.
    pub fn complete(&self, shelf: &Shelf) -> bool {
        let seen = self.layout.between(self.scroll, self.scroll + self.screen.1);
        self.items[seen].iter().all(|i| !matches!(shelf.pics.look(&(i.clone(), Size::Thumb)), Look::Waiting))
    }
    /// Draws the photos with their headings, moved by `x`. `hidden` is in the viewer right now. True: something moves.
    pub fn draw(&mut self, c: &mut Canvas, shelf: &mut Shelf, x: f32, hidden: Option<&Path>) -> bool {
        let t = now();
        let dt = (ms(t - self.last) as f32 / 1000.0).clamp(0.0, 0.05);
        self.last = t;
        if let Some(s) = self.sweep {
            // ponytail: twelve units per unit of depth and second feels right on 852 units
            let edge = EDGE * c.h;
            let push = (s.at.1 - (c.h - edge)).max(0.0) - (edge - s.at.1).max(0.0);
            if push != 0.0 {
                self.scroll += push * 12.0 * dt;
                self.limit();
                self.sweep(s.at.0, s.at.1);
            }
        } else if self.speed != 0.0 {
            let (d, v) = glide(self.speed, dt);
            (self.scroll, self.speed) = (self.scroll + d, v);
            self.limit();
        }
        self.want(shelf);

        let k = self.change.value(t);
        if k >= 1.0 {
            self.old = None;
        }
        let seen = self.layout.between(self.scroll, self.scroll + c.h);
        let shown = match &self.old {
            // what was there flies out, what will be there flies in
            Some((old, y)) => {
                let was = old.between(*y, y + c.h);
                seen.start.min(was.start)..seen.end.max(was.end)
            }
            None => seen.clone(),
        };
        self.marked.retain(|m| ms(t - m.1) < MARK_MS);
        for i in shown {
            let mut r = self.place(i);
            if let Some((old, y)) = &self.old {
                let o = old.tile(i);
                r = Rect { y: o.y - y, ..o }.to(r, k);
            }
            if r.y > c.h || r.y + r.h < 0.0 {
                continue;
            }
            r.x += x;
            self.draw_tile(c, shelf, i, r, t, hidden == Some(&*self.items[i].path));
        }
        if self.layout.heading > 0.0 {
            let (first, end) = (self.layout.section_of(seen.start), self.scroll + c.h);
            for s in self.layout.sections.iter().skip(first).take_while(|s| s.y < end) {
                let y = s.y - self.scroll + 32.0;
                let k = k * heading_strength(y - look::top(c.w), self.label);
                c.text(&s.title, x + 18.0, y, semi(17.0), Align::Left, fade(theme().on, k));
                c.text(&s.beside, x + c.w - 18.0, y, medium(13.0), Align::Right, fade(theme().sub, k));
            }
        }
        self.speed != 0.0 || k < 1.0 || !self.marked.is_empty() || self.sweep.is_some()
    }
    fn draw_tile(&self, c: &mut Canvas, shelf: &Shelf, i: usize, mut r: Rect, t: i64, hidden: bool) {
        let item = &self.items[i];
        c.rect(r, 0.0, theme().chip);
        if hidden {
            return c.rect(r, 0.0, theme().sheet);
        }
        let whole = r;
        let picked = self.picked.as_ref().map(|p| p.contains(&item.path));
        let change = self.marked.iter().find(|m| m.0 == i).map_or(1.0, |m| ease((ms(t - m.1) / MARK_MS) as f32));
        let marked = if picked == Some(true) { change } else { 1.0 - change };
        r = r.grow(-0.08 * r.w * marked);
        let corner = 12.0 * marked;
        let large = shelf.pics.look(&(item.clone(), Size::Screen));
        let small = shelf.pics.look(&(item.clone(), Size::Thumb));
        let mut failed = false;
        for look in [small, large] {
            match look {
                Look::Ready(tex, a) => c.picture(tex, cover(tex.w, tex.h, 1.0, 0, false), r, corner, fade(WHITE, a)),
                Look::Failed => failed = true,
                Look::Waiting => {}
            }
        }
        if failed {
            let (x, y) = r.center();
            let kind = item.path.extension().unwrap_or_default().to_string_lossy().to_uppercase();
            c.icon(if item.video { icon::PLAYER_PLAY_FILLED } else { icon::PHOTO_OFF }, x, y - r.w * 0.08, r.w * 0.26, theme().sub);
            c.text(&kind, x, y + r.w * 0.2, semi(12.0), Align::Center, theme().sub);
        }
        if self.size < 2 {
            // a soft dark edge keeps white letters readable on a white picture
            let favorite = shelf.is_favorite(&item.path);
            let length = if item.video { look::length(item.meta.millis as i64) } else { String::new() };
            if favorite || item.video {
                c.gradient(Rect::new(r.x, r.y + r.h - 34.0, r.w, 34.0), [0.0; 4], [0.0, 0.0, 0.0, 0.45 * (1.0 - marked)]);
            }
            if item.video && item.meta.millis > 0 {
                c.text(&length, whole.x + whole.w - 7.0, whole.y + whole.h - 13.0, semi(12.0), Align::Right, WHITE);
            }
            if favorite {
                c.icon(icon::HEART_FILLED, whole.x + 13.0, whole.y + whole.h - 13.0, 14.0, WHITE);
            }
        }
        if let Some(on) = picked {
            let o = Rect::new(whole.x + whole.w - 30.0, whole.y + 6.0, 24.0, 24.0);
            c.rect(o, 12.0, if on { theme().accent } else { [0.0, 0.0, 0.0, 0.27] });
            if on {
                c.icon(icon::CHECK, o.center().0, o.center().1, 18.0, theme().on_accent);
            } else {
                c.ring(o, 12.0, 2.0, WHITE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TODAY: i64 = 20_799;
    /// So many photos on each of these days, counted back from today.
    fn items(days: &[(i64, usize)]) -> Vec<Arc<Item>> {
        let one = |d: i64, n: usize| {
            (0..n).map(move |i| Item { path: format!("{d}/{i}").into(), when: (TODAY - d) * 86_400, ..Default::default() })
        };
        days.iter().flat_map(|&(d, n)| one(d, n)).map(Arc::new).collect()
    }

    #[test]
    fn sections_and_places() {
        let all = items(&[(0, 4), (1, 1), (13, 2), (24, 5)]);
        let l = Layout::new(&all, 3, 387.0, 100.0, Some(TODAY));
        let heads: Vec<_> = l.sections.iter().map(|s| (s.title.as_str(), s.beside.as_str(), s.first)).collect();
        assert_eq!(heads, [("Today", "December 12", 0), ("Yesterday", "December 11", 4), ("November 2026", "18 to 29", 5)]);
        assert_eq!((l.tile(0).y, l.tile(2).x + l.tile(2).w), (152.0, 387.0));
        assert_eq!((l.tile(3).x, l.tile(3).y), (0.0, 152.0 + l.side + GAP));
        // each photo is found where it is drawn, and all that are drawn are found
        for columns in COLUMNS.concat() {
            let l = Layout::new(&all, columns, 387.0, 100.0, Some(TODAY));
            for i in 0..all.len() {
                let (x, y) = l.tile(i).center();
                assert_eq!(l.at(x, y), Some(i));
            }
            for from in (0..l.height as i32).step_by(7) {
                let (a, b) = (from as f32, from as f32 + 300.0);
                let seen = l.between(a, b);
                for i in 0..all.len() {
                    let r = l.tile(i);
                    assert!(seen.contains(&i) || r.y + r.h <= a || r.y >= b, "{columns} columns, {from}: {i} is missing in {seen:?}");
                }
                assert!(seen.len() <= ((300.0 / l.side) as usize + 3) * columns, "{seen:?}");
            }
        }
        assert_eq!(l.at(200.0, 120.0), None); // a heading

        // a heading under the day's label is not seen, one below it or without the label is
        assert_eq!([heading_strength(25.0, 1.0), heading_strength(60.0, 1.0), heading_strength(25.0, 0.0)], [0.0, 1.0, 1.0]);
        assert_eq!(Layout::new(&[], 3, 387.0, 100.0, Some(TODAY)).between(0.0, 900.0), 0..0);
    }
    #[test]
    fn scrolled_photos_stay() {
        let mut g = Grid::new(items(&[(3, 90), (40, 300)]), 100.0, true, TODAY, (387.0, 852.0));
        g.drag(-5000.0);
        let i = g.at(50.0, 400.0).unwrap();
        let (path, y) = (g.items[i].path.clone(), g.place(i).y);
        // two new ones today: nothing moves under the finger
        g.set_items(items(&[(0, 2), (3, 90), (40, 300)]), TODAY);
        assert_eq!(g.items[g.index(&path).unwrap()].path, path);
        assert!((g.place(g.index(&path).unwrap()).y - y).abs() < 0.1);
        // other columns: the photo between the fingers stays there
        g.pinch(400.0, 0.5);
        assert_eq!(g.layout.columns, 5);
        let j = g.at(193.5, 400.0).unwrap();
        assert!(j.abs_diff(i + 2) < 10, "{i} {j}");
        g.drag(1e9);
        assert_eq!(g.scroll, 0.0);
    }
    #[test]
    fn turning_keeps_the_photo() {
        let (upright, wide) = ((387.0, 852.0), (825.0, 387.0));
        let mut g = Grid::new(items(&[(3, 90), (40, 300)]), 111.0, true, TODAY, upright);
        for _ in 0..3 {
            let side = g.layout.side;
            g.drag(-1500.0);
            let (i, before) = (g.at(193.5, 426.0).unwrap(), g.scroll);
            g.resize(wide, 95.0);
            let r = g.place(i);
            assert!((r.center().1 - 193.5).abs() < 1.0 && r.x + r.w <= 825.0, "{r:?}");
            // about as large as before, and never higher than the screen
            assert!(r.w < 387.0 * 0.75 && (g.size == 0 || (r.w / side - 1.0).abs() < 0.1), "{side} {r:?}");
            // forth and back any number of times: nothing creeps away
            for _ in 0..5 {
                g.resize(upright, 111.0);
                g.resize(wide, 95.0);
            }
            assert_eq!(g.place(i), r);
            g.resize(upright, 111.0);
            assert_eq!(g.scroll, before);
            g.pinch(400.0, if g.size == 1 && side > 100.0 { 0.5 } else { 2.0 });
        }
        g.drag(1e9);
        g.resize(wide, 95.0);
        assert_eq!(g.scroll, 0.0);
        let mut none = Grid::new(vec![], 111.0, true, TODAY, upright);
        none.resize(wide, 95.0);
    }
    #[test]
    fn marking_with_one_finger() {
        let mut g = Grid::new(items(&[(0, 12)]), 100.0, true, TODAY, (387.0, 852.0));
        let at = |g: &Grid, i: usize| g.place(i).center();
        let (x, y) = at(&g, 1);
        g.begin_sweep(x, y);
        let (x, y) = at(&g, 6);
        assert!(g.sweep(x, y));
        assert_eq!(g.picked_items().len(), 6);
        assert!(g.let_go());
        // beginning on a marked one takes the marks away
        let (x, y) = at(&g, 2);
        g.begin_sweep(x, y);
        assert!(g.let_go());
        assert!(!g.sweep(0.0, 0.0));
        assert_eq!(g.picked_items().len(), 5);
        g.set_items(items(&[(0, 2)]), TODAY);
        assert_eq!(g.picked_items().len(), 1);
    }
}
