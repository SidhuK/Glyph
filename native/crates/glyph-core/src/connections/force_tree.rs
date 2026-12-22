use super::weighted_graph::{Bounds, Point};

const SPLIT_ATTEMPTS: usize = 3;
const THETA_SQUARED: f64 = 0.25;

#[derive(Clone, Copy, Debug)]
pub(super) struct Mass {
    pub at: Point,
    pub mass: f64,
}

#[derive(Clone, Copy, Debug)]
struct Region {
    center: Point,
    size: f64,
    node: Option<usize>,
    first_child: Option<usize>,
    next: Option<usize>,
    mass: Mass,
}

pub(super) struct ForceTree {
    regions: Vec<Region>,
}

impl Region {
    fn new(center: Point, size: f64, next: Option<usize>) -> Self {
        Self {
            center,
            size,
            node: None,
            first_child: None,
            next,
            mass: Mass {
                at: Point::default(),
                mass: 0.0,
            },
        }
    }

    fn quadrant(&self, point: Point) -> usize {
        2 * usize::from(point.x >= self.center.x) + usize::from(point.y >= self.center.y)
    }

    fn absorb(&mut self, added: Mass) {
        let total = self.mass.mass + added.mass;
        let mean = |own: f64, other: f64| (own * self.mass.mass + other * added.mass) / total;
        self.mass = Mass {
            at: Point {
                x: mean(self.mass.at.x, added.at.x),
                y: mean(self.mass.at.y, added.at.y),
            },
            mass: total,
        };
    }
}

impl ForceTree {
    pub fn new(masses: &[Mass]) -> Self {
        let root = Bounds::of(masses.iter().map(|mass| mass.at)).map(|bounds| {
            let size = bounds.width().max(bounds.height());
            Region::new(bounds.center(), size, None)
        });
        let mut tree = Self {
            regions: root.into_iter().collect(),
        };
        for node in 0..masses.len() {
            tree.insert(node, masses);
        }
        tree
    }

    fn split(&mut self, region: usize) -> usize {
        let first = self.regions.len();
        let Region {
            center, size, next, ..
        } = self.regions[region];
        let half = size / 2.0;
        for quadrant in 0..4 {
            let sign = |is_far: bool| if is_far { half } else { -half };
            let center = Point {
                x: center.x + sign(quadrant >= 2),
                y: center.y + sign(quadrant % 2 == 1),
            };
            let next = if quadrant == 3 {
                next
            } else {
                Some(first + quadrant + 1)
            };
            self.regions.push(Region::new(center, half, next));
        }
        self.regions[region].first_child = Some(first);
        first
    }

    fn insert(&mut self, node: usize, masses: &[Mass]) {
        let added = masses[node];
        let mut region = 0;
        let mut attempts = SPLIT_ATTEMPTS;
        loop {
            let current = self.regions[region];
            if let Some(first) = current.first_child {
                self.regions[region].absorb(added);
                region = first + current.quadrant(added.at);
                continue;
            }
            let Some(resident) = current.node else {
                self.regions[region].node = Some(node);
                return;
            };
            let first = self.split(region);
            let resident_child = first + current.quadrant(masses[resident].at);
            self.regions[region].mass = masses[resident];
            self.regions[region].node = None;
            self.regions[resident_child].node = Some(resident);
            let own_child = first + current.quadrant(added.at);
            if own_child != resident_child {
                self.regions[own_child].node = Some(node);
                return;
            }
            if attempts == 0 {
                return;
            }
            attempts -= 1;
            region = resident_child;
        }
    }

    pub fn push(&self, node: usize, masses: &[Mass], scaling: f64) -> Point {
        let own = masses[node];
        let mut force = Point::default();
        let mut repel = |other: Mass| {
            let (x, y) = (own.at.x - other.at.x, own.at.y - other.at.y);
            let distance_squared = x * x + y * y;
            if distance_squared > 0.0 {
                let factor = scaling * own.mass * other.mass / distance_squared;
                force.x += x * factor;
                force.y += y * factor;
            }
        };
        let mut next = (!self.regions.is_empty()).then_some(0);
        while let Some(index) = next {
            let region = &self.regions[index];
            let Some(first) = region.first_child else {
                if let Some(other) = region.node.filter(|other| *other != node) {
                    repel(masses[other]);
                }
                next = region.next;
                continue;
            };
            let (x, y) = (own.at.x - region.mass.at.x, own.at.y - region.mass.at.y);
            let is_far = 4.0 * region.size * region.size < THETA_SQUARED * (x * x + y * y);
            if is_far {
                repel(region.mass);
                next = region.next;
            } else {
                next = Some(first);
            }
        }
        force
    }
}
