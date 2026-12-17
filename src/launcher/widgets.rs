// SPDX-License-Identifier: AGPL-3.0-or-later
//! Home widgets share the icon grid and are painted into the cached pages.

use super::*;
use crate::native::agenda;
use chrono::{NaiveDate, NaiveDateTime, TimeDelta, Timelike};
use serde_json::{Value, json};

const LIMIT: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Clock,
    Agenda,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Self::Clock => "clock",
            Self::Agenda => "agenda",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Clock => "Clock",
            Self::Agenda => "Calendar Agenda",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tile {
    pub kind: Kind,
    pub place: Place,
    pub width: usize,
    pub height: usize,
}

impl Tile {
    pub(super) fn covers(self, p: Place) -> bool {
        p.page == self.place.page
            && (self.place.column..self.place.column + self.width).contains(&p.column)
            && (self.place.row..self.place.row + self.height).contains(&p.row)
    }

    fn overlaps(self, other: Self) -> bool {
        let (a, b) = (self.place, other.place);
        a.page == b.page
            && a.column < b.column + other.width
            && b.column < a.column + self.width
            && a.row < b.row + other.height
            && b.row < a.row + self.height
    }

    fn read(v: &Value) -> Option<Self> {
        let n = |key: &str| usize::try_from(v[key].as_u64()?).ok();
        Some(Self {
            kind: match v["kind"].as_str()? {
                "clock" => Kind::Clock,
                "agenda" => Kind::Agenda,
                _ => return None,
            },
            place: Place {
                page: n("page")?.min(LIMIT - 1),
                column: n("column")?.min(15),
                row: n("row")?.min(15),
            },
            width: n("width")?.clamp(2, 15),
            height: n("height")?.clamp(1, 15),
        })
    }

    fn saved(self) -> Value {
        json!({
            "kind": self.kind.key(),
            "page": self.place.page,
            "column": self.place.column,
            "row": self.place.row,
            "width": self.width,
            "height": self.height
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum EditKind {
    Move,
    Resize,
}

#[derive(Clone, Copy)]
pub(super) struct Edit {
    index: usize,
    kind: EditKind,
    start: Tile,
    target: Option<Tile>,
    /// For dragging a widget from an interior cell without jumping its corner.
    offset: (usize, usize),
    down: bool,
}

#[derive(Default)]
pub(super) struct Widgets {
    preferred: Vec<Tile>,
    pub(super) layout: Vec<Tile>,
    pub(super) edit: Option<Edit>,
    minute: Option<NaiveDateTime>,
    modified: Option<std::time::SystemTime>,
    events: Vec<agenda::Event>,
    upcoming: Vec<(NaiveDate, agenda::Event)>,
}

/// Keep the preferred grid positions unchanged when a different grid is in use.
fn fit(mut tile: Tile, cols: usize, rows: usize, used: &[Tile]) -> Option<Tile> {
    tile.width = tile.width.min(cols);
    tile.height = tile.height.min(rows);
    let (last_col, last_row) = (cols - tile.width, rows - tile.height);
    tile.place.column = tile.place.column.min(last_col);
    tile.place.row = tile.place.row.min(last_row);
    if !used.iter().any(|w| tile.overlaps(*w)) {
        return Some(tile);
    }
    for page in (tile.place.page..LIMIT).chain(0..tile.place.page) {
        for row in 0..=last_row {
            for column in 0..=last_col {
                tile.place = Place { page, column, row };
                if !used.iter().any(|w| tile.overlaps(*w)) {
                    return Some(tile);
                }
            }
        }
    }
    None
}

impl Launcher {
    pub(super) fn arrange_widgets(&mut self) {
        let (cols, rows) = (self.d.cols as usize, self.d.rows as usize);
        self.widgets.preferred = self.cfg.all["widgets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Tile::read)
            .take(LIMIT)
            .collect();
        self.widgets.layout.clear();
        for &tile in &self.widgets.preferred {
            let tile = fit(tile, cols, rows, &self.widgets.layout)
                .expect("one widget always fits on an empty page");
            self.widgets.layout.push(tile);
        }
    }

    pub(super) fn widget_occupied(&self, place: Place) -> bool {
        self.widgets.layout.iter().any(|w| w.covers(place))
    }

    pub(super) fn widget_picker(&mut self) {
        self.menu(
            vec![
                ("Clock", "schedule", Do::AddWidget(Kind::Clock)),
                ("Calendar Agenda", "event", Do::AddWidget(Kind::Agenda)),
            ],
            Rect::new(self.w / 2, self.h / 2, 1, 1),
        );
    }

    pub(super) fn widget_menu(&mut self, index: usize, at: Rect) {
        self.menu(
            vec![
                ("Move", "edit", Do::EditWidget(index, EditKind::Move)),
                ("Resize", "edit", Do::EditWidget(index, EditKind::Resize)),
                ("Remove widget", "close", Do::RemoveWidget(index)),
            ],
            at,
        );
    }

    pub(super) fn add_widget(&mut self, kind: Kind) {
        if self.widgets.preferred.len() >= LIMIT {
            return;
        }
        let (width, height) = match kind {
            Kind::Clock => (2, 1),
            Kind::Agenda => (3, 2),
        };
        let mut occupied = self.widgets.layout.clone();
        occupied.extend(self.placed.iter().map(|(_, place)| Tile {
            kind,
            place: *place,
            width: 1,
            height: 1,
        }));
        let Some(tile) = fit(
            Tile {
                kind,
                place: Place {
                    page: self.page_now(),
                    column: 0,
                    row: 0,
                },
                width,
                height,
            },
            self.d.cols as usize,
            self.d.rows as usize,
            &occupied,
        ) else {
            return;
        };
        self.widgets.preferred.push(Tile {
            width,
            height,
            ..tile
        });
        self.save_widgets(tile.place.page);
    }

    pub(super) fn remove_widget(&mut self, index: usize) {
        self.widgets.preferred.remove(index);
        self.save_widgets(self.page_now());
    }

    fn save_widgets(&mut self, page: usize) {
        self.cfg.all.insert(
            "widgets".into(),
            self.widgets
                .preferred
                .iter()
                .copied()
                .map(Tile::saved)
                .collect(),
        );
        self.arrange();
        self.page
            .jump(page.min(self.pages - 1) as f32 * self.w as f32);
        self.refresh_widgets();
        self.draw_pages();
        self.draw_dots();
        self.actions.push(Action::Save(vec!["widgets"]));
    }

    pub(super) fn edit_widget(&mut self, index: usize, kind: EditKind, offset: (usize, usize)) {
        self.close_over();
        let start = self.widgets.layout[index];
        self.widgets.edit = Some(Edit {
            index,
            kind,
            start,
            target: None,
            offset,
            down: false,
        });
        self.edge = self.clock;
        self.page.jump(start.place.page as f32 * self.w as f32);
        self.draw_pages();
    }

    pub(super) fn cancel_widget_edit(&mut self) {
        if self.widgets.edit.take().is_some() {
            let to = self.page_now().min(self.pages - 1);
            self.page.jump(to as f32 * self.w as f32);
            self.draw_pages();
            self.draw_dots();
        }
    }

    fn widget_target(&self, edit: Edit, point: Place) -> Option<Tile> {
        let mut tile = edit.start;
        match edit.kind {
            EditKind::Move => {
                let (cols, rows) = (self.d.cols as usize, self.d.rows as usize);
                tile.place = Place {
                    page: point.page,
                    column: point
                        .column
                        .saturating_sub(edit.offset.0)
                        .min(cols - tile.width),
                    row: point
                        .row
                        .saturating_sub(edit.offset.1)
                        .min(rows - tile.height),
                };
            }
            EditKind::Resize
                if point.column >= tile.place.column && point.row >= tile.place.row =>
            {
                tile.width = (point.column - tile.place.column + 1).max(2);
                tile.height = point.row - tile.place.row + 1;
            }
            EditKind::Resize => return None,
        }
        (!self.placed.iter().any(|(_, p)| tile.covers(*p))
            && !self
                .widgets
                .layout
                .iter()
                .enumerate()
                .any(|(i, other)| i != edit.index && tile.overlaps(*other)))
        .then_some(tile)
    }

    pub(super) fn touch_widget_edit(&mut self, what: Touch, x: f32, y: f32) {
        let Some(edit) = self.widgets.edit else {
            return;
        };
        let point = self.widget_place_at(x, y);
        let target = point.and_then(|p| self.widget_target(edit, p));
        self.last = (x, y);
        self.widgets.edit.as_mut().unwrap().down = matches!(what, Touch::Down | Touch::Move);
        let edge = self.px(32.0) as f32;
        if what == Touch::Down || (x >= edge && x < self.w as f32 - edge) {
            self.edge = self.clock;
        }
        match what {
            Touch::Cancel => self.cancel_widget_edit(),
            Touch::Up if point.is_none() => self.cancel_widget_edit(),
            Touch::Up if target.is_some() => {
                let tile = target.unwrap();
                self.widgets.edit = None;
                self.grip = Grip::None;
                let original = &mut self.widgets.preferred[edit.index];
                if edit.kind == EditKind::Move {
                    original.place = tile.place;
                } else {
                    original.place = tile.place;
                    (original.width, original.height) = (tile.width, tile.height);
                }
                self.save_widgets(tile.place.page);
            }
            _ if edit.target != target => {
                self.widgets.edit.as_mut().unwrap().target = target;
                self.draw_pages();
            }
            _ => {}
        }
    }

    pub(super) fn widget_extra_page(&self) -> bool {
        self.pages < LIMIT && self.widgets.edit.is_some_and(|e| e.kind == EditKind::Move)
    }

    pub(super) fn widget_turn_page(&mut self, now: f64) {
        if !self
            .widgets
            .edit
            .is_some_and(|e| e.kind == EditKind::Move && e.down)
            || now - self.edge < 0.6
        {
            return;
        }
        let edge = self.px(32.0) as f32;
        let to = if self.last.0 < edge {
            self.page_now().saturating_sub(1)
        } else if self.last.0 >= self.w as f32 - edge {
            (self.page_now() + 1).min(self.total() - 1)
        } else {
            return;
        };
        if to != self.page_now() {
            self.edge = now;
            self.page.jump(to as f32 * self.w as f32);
            self.widgets.edit.as_mut().unwrap().target = None;
            self.draw_pages();
            self.draw_dots();
        }
    }

    pub(super) fn widget_place_at(&self, x: f32, y: f32) -> Option<Place> {
        let page = self.page_now();
        for row in 0..self.d.rows as usize {
            for column in 0..self.d.cols as usize {
                let place = Place { page, column, row };
                let cell = self.cell(place);
                if Rect::new(cell.x, self.d.pages.y + cell.y, cell.w + 1, cell.h + 1).has(x, y) {
                    return Some(place);
                }
            }
        }
        None
    }

    fn tile_rect(&self, tile: Tile) -> Rect {
        let a = self.cell(tile.place);
        let b = self.cell(Place {
            column: tile.place.column + tile.width - 1,
            row: tile.place.row + tile.height - 1,
            ..tile.place
        });
        let pad = self.px(3.0).min(a.h / 4);
        Rect::new(
            a.x + pad,
            a.y + pad,
            b.x + b.w - a.x - 2 * pad,
            b.y + b.h - a.y - 2 * pad,
        )
    }

    pub(super) fn widget_hit(&self, x: f32, y: f32) -> Option<(usize, Rect)> {
        self.widgets
            .layout
            .iter()
            .enumerate()
            .find_map(|(i, &tile)| {
                if tile.place.page != self.page_now() {
                    return None;
                }
                let mut r = self.tile_rect(tile);
                r.y += self.d.pages.y;
                r.has(x, y).then_some((i, r))
            })
    }

    fn agenda_rows(&self, r: Rect) -> usize {
        ((r.h - self.px(30.0)) / self.px(23.0).max(1)).clamp(0, 4) as usize
    }

    pub(super) fn open_widget(&mut self, index: usize, at: Rect, y: f32) {
        let tile = self.widgets.layout[index];
        match tile.kind {
            Kind::Clock => self.launch_from("clock", at),
            Kind::Agenda => {
                let row = ((y as i32 - at.y - self.px(27.0)) as f32 / self.px(23.0).max(1) as f32)
                    .floor() as i32;
                let which = usize::try_from(row)
                    .ok()
                    .filter(|i| *i < self.agenda_rows(at));
                let what = which
                    .and_then(|i| self.widgets.upcoming.get(i))
                    .map(|(date, e)| format!("{date}:{}", e.id))
                    .unwrap_or_else(|| agenda::now().date().to_string());
                self.open_with("calendar", at, &what);
            }
        }
    }

    pub(super) fn refresh_widgets(&mut self) -> bool {
        if self.widgets.layout.is_empty() {
            return false;
        }
        let now = agenda::now()
            .with_second(0)
            .unwrap()
            .with_nanosecond(0)
            .unwrap();
        let minute_changed = self.widgets.minute.replace(now) != Some(now);
        let mut changed =
            minute_changed && self.widgets.layout.iter().any(|w| w.kind == Kind::Clock);
        if self.widgets.layout.iter().any(|w| w.kind == Kind::Agenda) {
            let path = self.cfg.dir().join("apps/calendar.json");
            let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let updated = self.widgets.modified != modified;
            if updated {
                self.widgets.modified = modified;
                self.widgets.events = std::fs::read_to_string(path)
                    .ok()
                    .and_then(|text| agenda::read(&text))
                    .unwrap_or_default();
            }
            if updated || minute_changed {
                let upcoming: Vec<_> = agenda::between(
                    &self.widgets.events,
                    now.date(),
                    now.date() + TimeDelta::days(14),
                )
                .into_iter()
                .filter(|(date, event)| {
                    *date != now.date() || event.time.is_none_or(|t| t >= now.time())
                })
                .take(4)
                .collect();
                changed |= self.widgets.upcoming != upcoming;
                self.widgets.upcoming = upcoming;
            }
        }
        changed
    }

    pub(super) fn paint_widgets(&mut self, layer: Id, page: usize, x: i32, y: i32) -> Vec<Rect> {
        let mut areas = vec![];
        for (index, tile) in self.widgets.layout.clone().into_iter().enumerate() {
            if tile.place.page != page {
                continue;
            }
            let mut r = self.tile_rect(tile);
            r.x += x;
            r.y += y;
            let editing = self.widgets.edit.filter(|e| e.index == index);
            self.paint_widget(layer, tile.kind, r, editing.map(|e| e.kind));
            areas.push(r);
        }
        if let Some(tile) = self.widgets.edit.and_then(|edit| edit.target)
            && tile.place.page == page
        {
            let mut r = self.tile_rect(tile);
            r.x += x;
            r.y += y;
            self.layers[layer as usize].s.round(
                r,
                self.px(16.0) as f32,
                color(self.theme.primary, 0.38),
            );
            areas.push(r);
        }
        areas
    }

    fn paint_widget(&mut self, layer: Id, kind: Kind, r: Rect, edit: Option<EditKind>) {
        if r.w < 1 || r.h < self.px(18.0) {
            return;
        }
        let pad = self.px(10.0);
        let corner = self.px(16.0) as f32;
        let rows = self.agenda_rows(r);
        let unit = self.px(23.0);
        let header = self.px(21.0);
        let (back, ink) = if edit.is_some() || kind == Kind::Clock {
            (
                self.theme.primary_container,
                self.theme.on_primary_container,
            )
        } else {
            (
                self.theme.secondary_container,
                self.theme.on_secondary_container,
            )
        };
        let clock_large = r.h >= self.px(53.0);
        let clock_date = r.h >= self.px(66.0);
        let clock_y = self.px(if clock_large { 35.0 } else { 22.0 }).min(r.h - 3);
        let date_y = self.px(54.0);
        let s = &mut self.layers[layer as usize].s;
        s.round(r, corner, 0xff00_0000 | back);
        let mut write = |text: &str, size: f32, y: i32, weight| {
            if y <= r.h - 2 {
                let line =
                    self.text
                        .line(text, size * self.k, weight, (r.w - 2 * pad).max(1) as f32);
                self.text.draw(
                    s,
                    &line,
                    (r.x + pad) as f32,
                    (r.y + y) as f32,
                    0xff00_0000 | ink,
                );
            }
        };
        match (edit, kind) {
            (Some(kind), _) => {
                let (title, hint) = match kind {
                    EditKind::Move => ("Move widget", "Drag or tap a free cell"),
                    EditKind::Resize => ("Resize widget", "Drag or tap a new corner"),
                };
                write(title, 14.0, header, Weight::Medium);
                write(hint, 12.0, header + unit, Weight::Regular);
            }
            (None, Kind::Clock) => {
                let now = self.widgets.minute.unwrap_or_else(agenda::now);
                let time = now
                    .format(if self.cfg.on("clock24") {
                        "%H:%M"
                    } else {
                        "%-I:%M %p"
                    })
                    .to_string();
                let size = if clock_large { 29.0 } else { 16.0 };
                write(&time, size, clock_y, Weight::Medium);
                if clock_date {
                    write(
                        &now.format("%a, %-d %b").to_string(),
                        12.0,
                        date_y,
                        Weight::Regular,
                    );
                }
            }
            (None, Kind::Agenda) => {
                write(
                    Kind::Agenda.title(),
                    14.0,
                    header.min(r.h - 3),
                    Weight::Medium,
                );
                if rows > 0 && self.widgets.upcoming.is_empty() {
                    write("No upcoming events", 12.0, header + unit, Weight::Regular);
                }
                for (i, (date, event)) in self.widgets.upcoming.iter().take(rows).enumerate() {
                    let when = match event.time {
                        Some(t) if Some(*date) == self.widgets.minute.map(|n| n.date()) => t
                            .format(if self.cfg.on("clock24") {
                                "%H:%M"
                            } else {
                                "%-I:%M %p"
                            })
                            .to_string(),
                        None if Some(*date) == self.widgets.minute.map(|n| n.date()) => {
                            "All day".into()
                        }
                        _ => date.format("%a %-d").to_string(),
                    };
                    write(
                        &format!("{when}  {}", event.title),
                        12.0,
                        header + (i as i32 + 1) * unit,
                        Weight::Regular,
                    );
                }
            }
        }
    }
}
