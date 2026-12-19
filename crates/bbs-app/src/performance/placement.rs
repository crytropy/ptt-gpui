const SPACE_AROUND_SCREENS: i32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
    Above,
    Below,
}

impl Area {
    fn at((left, top): (i32, i32), (width, height): (i32, i32)) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    fn origin(self) -> (i32, i32) {
        (self.left, self.top)
    }

    fn size(self) -> (i32, i32) {
        (self.right - self.left, self.bottom - self.top)
    }

    fn grown_by(self, space: i32) -> Self {
        Self {
            left: self.left - space,
            top: self.top - space,
            right: self.right + space,
            bottom: self.bottom + space,
        }
    }

    fn overlaps(self, other: Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    fn squared_distance_to(self, other: Self) -> i64 {
        let gap = |from: i32, to: i32| i64::from((to - from).max(0));
        let across = gap(self.right, other.left).max(gap(other.right, self.left));
        let down = gap(self.bottom, other.top).max(gap(other.bottom, self.top));
        across * across + down * down
    }

    fn pushed_past(self, side: Side, screen: Self) -> Self {
        let size = self.size();
        let (left, top) = self.origin();
        let origin = match side {
            Side::Left => (screen.left - size.0, top),
            Side::Right => (screen.right, top),
            Side::Above => (left, screen.top - size.1),
            Side::Below => (left, screen.bottom),
        };
        Self::at(origin, size)
    }
}

pub fn off_every_screen(primary: Area, others: &[Area], window: (i32, i32)) -> (i32, i32) {
    let screens: Vec<_> = std::iter::once(primary)
        .chain(others.iter().copied())
        .map(|screen| screen.grown_by(SPACE_AROUND_SCREENS))
        .collect();
    let (width, height) = window;
    let space = SPACE_AROUND_SCREENS;
    let left = primary.left - space - width;
    let right = primary.right + space;
    let above = primary.top - space - height;
    let below = primary.bottom + space;
    let starts = [
        ((left, primary.top), Side::Left),
        ((primary.left, above), Side::Above),
        ((right, primary.top), Side::Right),
        ((primary.left, below), Side::Below),
        ((left, above), Side::Left),
        ((right, above), Side::Right),
        ((left, below), Side::Left),
        ((right, below), Side::Right),
    ];
    let off_on = |(origin, side)| {
        let mut placed = Area::at(origin, window);
        while let Some(screen) = screens.iter().find(|screen| screen.overlaps(placed)) {
            placed = placed.pushed_past(side, *screen);
        }
        placed
    };
    let to_primary = |window: &Area| window.squared_distance_to(primary);
    let is_nearest_the_primary = |window: &Area| {
        others
            .iter()
            .all(|other| to_primary(window) < window.squared_distance_to(*other))
    };
    let candidates = starts.map(off_on);
    let nearest_the_primary = candidates
        .iter()
        .filter(|window| is_nearest_the_primary(window))
        .min_by_key(|window| to_primary(window));
    let nearest = || candidates.iter().min_by_key(|window| to_primary(window));
    nearest_the_primary
        .or_else(nearest)
        .copied()
        .unwrap_or(primary)
        .origin()
}
