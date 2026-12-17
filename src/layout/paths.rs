//! Pick paths (agent_docs/design.md §25.9): the aisles of a layout as a graph, shortest walks on
//! it, the serpentine walk order that fills `pick_sequence`, and the order of a set of stops
//! (nearest neighbour, then 2-opt). Nothing here touches the database.
//!
//! An aisle's centre line runs along its longer side. A one-way aisle is walked from the start of
//! that line to its end: along the object's width from 0 when it is longer than deep, otherwise
//! along its depth. Aisles that touch or overlap meet where their centre lines cross (or, for a T,
//! where one would reach the other). A location joins the aisle nearest its access point, and the
//! step from the access point to the centre line counts both ways.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use super::generate::{footprint, to_floor, Rect};
use super::model::{Kind, LayoutObject, Props};

pub type Point = (f64, f64);

/// Most stops one route orders.
pub const MAX_STOPS: usize = 1000;

/// An aisle's centre line.
#[derive(Debug, Clone)]
pub struct Line {
    pub a: Point,
    pub b: Point,
    pub one_way: bool,
    rect: Rect,
}

impl Line {
    fn len(&self) -> f64 {
        dist(self.a, self.b)
    }
    fn at(&self, t: f64) -> Point {
        let l = self.len();
        if l == 0.0 {
            return self.a;
        }
        (self.a.0 + (self.b.0 - self.a.0) * t / l, self.a.1 + (self.b.1 - self.a.1) * t / l)
    }
    /// How far along the line the nearest point to `p` is.
    fn project(&self, p: Point) -> f64 {
        let l = self.len();
        if l == 0.0 {
            return 0.0;
        }
        let t = ((p.0 - self.a.0) * (self.b.0 - self.a.0) + (p.1 - self.a.1) * (self.b.1 - self.a.1)) / l;
        t.clamp(0.0, l)
    }
}

pub fn dist(a: Point, b: Point) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// The centre lines of a layout's aisles.
pub fn aisle_lines(objects: &[LayoutObject]) -> Vec<Line> {
    objects
        .iter()
        .filter(|o| Kind::parse(&o.kind) == Some(Kind::Aisle) && o.width > 0 && o.depth > 0)
        .map(|o| {
            let one_way = Props::of(o).map(|p| p.one_way).unwrap_or(false);
            let (w, d) = (o.width as f64, o.depth as f64);
            let (a, b) = if w >= d { (to_floor(o, 0.0, d / 2.0), to_floor(o, w, d / 2.0)) } else { (to_floor(o, w / 2.0, 0.0), to_floor(o, w / 2.0, d)) };
            Line { a, b, one_way, rect: footprint(o) }
        })
        .collect()
}

fn touch(a: &Rect, b: &Rect) -> bool {
    a.x <= b.right() && b.x <= a.right() && a.y <= b.bottom() && b.y <= a.bottom()
}

/// Where two meeting aisles join: a point on each centre line.
fn joint(p: &Line, q: &Line) -> (f64, f64) {
    let (d1, d2) = ((p.b.0 - p.a.0, p.b.1 - p.a.1), (q.b.0 - q.a.0, q.b.1 - q.a.1));
    let cross = d1.0 * d2.1 - d1.1 * d2.0;
    if cross.abs() > 1e-9 {
        // The crossing of the two lines (extended), brought back onto each
        let s = ((q.a.0 - p.a.0) * d2.1 - (q.a.1 - p.a.1) * d2.0) / cross;
        let x = (p.a.0 + d1.0 * s, p.a.1 + d1.1 * s);
        (p.project(x), q.project(x))
    } else {
        // Side by side: across from the middle of where they run together
        let (s0, s1) = (p.project(q.a), p.project(q.b));
        let tp = (s0 + s1) / 2.0;
        (tp, q.project(p.at(tp)))
    }
}

/// Where a point joins the aisles: the line, how far along it, and the step to it.
#[derive(Debug, Clone, Copy)]
pub struct Snap {
    pub line: usize,
    pub t: f64,
    pub spur: f64,
}

pub fn snap(lines: &[Line], p: Point) -> Option<Snap> {
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let t = l.project(p);
            Snap { line: i, t, spur: dist(p, l.at(t)) }
        })
        .min_by(|x, y| x.spur.partial_cmp(&y.spur).unwrap_or(Ordering::Equal).then(x.line.cmp(&y.line)))
}

/// The aisle graph, with a node wherever a stop joins it.
pub struct Graph {
    pub nodes: Vec<Point>,
    adj: Vec<Vec<(usize, f64)>>,
    /// Each point given to `build`: its node and the step to it (None without aisles)
    pub joins: Vec<Option<(usize, f64)>>,
}

#[derive(PartialEq)]
struct Next(f64, usize);
impl Eq for Next {}
impl PartialOrd for Next {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Next {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.partial_cmp(&self.0).unwrap_or(Ordering::Equal).then(other.1.cmp(&self.1))
    }
}

impl Graph {
    pub fn build(lines: Vec<Line>, points: &[Point]) -> Graph {
        // Every node lies on a line, keyed by where (to the millimetre)
        let mut on_line: Vec<HashMap<i64, usize>> = vec![HashMap::new(); lines.len()];
        let mut nodes: Vec<Point> = Vec::new();
        let mut node = |line: usize, t: f64, nodes: &mut Vec<Point>| -> usize {
            let key = t.round() as i64;
            *on_line[line].entry(key).or_insert_with(|| {
                nodes.push(lines[line].at(t));
                nodes.len() - 1
            })
        };
        let mut extra: Vec<(usize, usize, f64)> = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            node(i, 0.0, &mut nodes);
            node(i, l.len(), &mut nodes);
        }
        for i in 0..lines.len() {
            for j in i + 1..lines.len() {
                if !touch(&lines[i].rect, &lines[j].rect) {
                    continue;
                }
                let (ti, tj) = joint(&lines[i], &lines[j]);
                let (ni, nj) = (node(i, ti, &mut nodes), node(j, tj, &mut nodes));
                if ni != nj {
                    extra.push((ni, nj, dist(lines[i].at(ti), lines[j].at(tj))));
                }
            }
        }
        let joins: Vec<Option<(usize, f64)>> =
            points.iter().map(|p| snap(&lines, *p).map(|s| (node(s.line, s.t, &mut nodes), s.spur))).collect();

        let mut adj = vec![Vec::new(); nodes.len()];
        for (i, l) in lines.iter().enumerate() {
            let mut along: Vec<(i64, usize)> = on_line[i].iter().map(|(t, n)| (*t, *n)).collect();
            along.sort();
            for w in along.windows(2) {
                let (a, b) = (w[0].1, w[1].1);
                let d = dist(nodes[a], nodes[b]);
                adj[a].push((b, d));
                if !l.one_way {
                    adj[b].push((a, d));
                }
            }
        }
        for (a, b, d) in extra {
            adj[a].push((b, d));
            adj[b].push((a, d));
        }
        Graph { nodes, adj, joins }
    }

    /// Shortest distances from a node to every node, and the node each is reached from.
    pub fn from(&self, start: usize) -> (Vec<f64>, Vec<usize>) {
        let mut best = vec![f64::INFINITY; self.nodes.len()];
        let mut prev = vec![usize::MAX; self.nodes.len()];
        let mut heap = BinaryHeap::new();
        best[start] = 0.0;
        heap.push(Next(0.0, start));
        while let Some(Next(d, n)) = heap.pop() {
            if d > best[n] {
                continue;
            }
            for &(m, w) in &self.adj[n] {
                if d + w < best[m] {
                    best[m] = d + w;
                    prev[m] = n;
                    heap.push(Next(d + w, m));
                }
            }
        }
        (best, prev)
    }

    /// Whether every aisle can be reached from every other, one-way aisles included.
    pub fn connected(&self) -> bool {
        if self.nodes.is_empty() {
            return true;
        }
        let reach = |adj: &Vec<Vec<(usize, f64)>>| {
            let mut seen = vec![false; adj.len()];
            let mut stack = vec![0];
            seen[0] = true;
            while let Some(n) = stack.pop() {
                for &(m, _) in &adj[n] {
                    if !seen[m] {
                        seen[m] = true;
                        stack.push(m);
                    }
                }
            }
            seen.into_iter().all(|s| s)
        };
        let mut back = vec![Vec::new(); self.adj.len()];
        for (n, edges) in self.adj.iter().enumerate() {
            for &(m, w) in edges {
                back[m].push((n, w));
            }
        }
        reach(&self.adj) && reach(&back)
    }
}

/// The walks between a set of points: `d[i][j]` and the path for each pair.
pub struct Walks {
    pub d: Vec<Vec<f64>>,
    graph: Graph,
    points: Vec<Point>,
    prev: Vec<Vec<usize>>,
}

impl Walks {
    /// Without aisles, or between points the aisles can't join (one-way aisles leading away),
    /// the walk is the straight line.
    pub fn new(objects: &[LayoutObject], points: &[Point]) -> Walks {
        let graph = Graph::build(aisle_lines(objects), points);
        let n = points.len();
        let mut d = vec![vec![0.0; n]; n];
        let mut prev = Vec::with_capacity(n);
        let mut cache: HashMap<usize, (Vec<f64>, Vec<usize>)> = HashMap::new();
        for i in 0..n {
            let Some((ni, si)) = graph.joins[i] else {
                for j in 0..n {
                    d[i][j] = dist(points[i], points[j]);
                }
                prev.push(Vec::new());
                continue;
            };
            let (best, p) = cache.entry(ni).or_insert_with(|| graph.from(ni)).clone();
            for j in 0..n {
                d[i][j] = match graph.joins[j] {
                    _ if i == j => 0.0,
                    Some((nj, sj)) if best[nj].is_finite() => si + best[nj] + sj,
                    _ => dist(points[i], points[j]),
                };
            }
            prev.push(p);
        }
        Walks { d, graph, points: points.to_vec(), prev }
    }

    /// The points walked through from `i` to `j`, ending at `j` (`i` itself not included).
    pub fn path(&self, i: usize, j: usize) -> Vec<Point> {
        let mut out = Vec::new();
        if let (Some((ni, _)), Some((nj, _))) = (self.graph.joins[i], self.graph.joins[j]) {
            let prev = &self.prev[i];
            let mut chain = vec![nj];
            let mut n = nj;
            while n != ni && prev[n] != usize::MAX {
                n = prev[n];
                chain.push(n);
            }
            // Only when the aisles join the two; otherwise the walk is the straight line
            if n == ni {
                out.extend(chain.into_iter().rev().map(|n| self.graph.nodes[n]));
            }
        }
        out.push(self.points[j]);
        out.dedup();
        out
    }

    pub fn length(&self, order: &[usize]) -> f64 {
        order.windows(2).map(|w| self.d[w[0]][w[1]]).sum()
    }
}

/// An order for the stops, starting at `start`: nearest neighbour, then 2-opt. The walk is open
/// (it ends at the last stop) and may be one-way, so reversing a stretch counts its walks backwards.
pub fn order_stops(d: &[Vec<f64>], start: usize) -> Vec<usize> {
    let n = d.len();
    if n == 0 {
        return vec![];
    }
    let mut seen = vec![false; n];
    let mut order = vec![start];
    seen[start] = true;
    for _ in 1..n {
        let last = *order.last().unwrap();
        let next = (0..n)
            .filter(|j| !seen[*j])
            .min_by(|a, b| d[last][*a].partial_cmp(&d[last][*b]).unwrap_or(Ordering::Equal).then(a.cmp(b)))
            .unwrap();
        seen[next] = true;
        order.push(next);
    }
    two_opt(d, &mut order);
    order
}

/// Reverses stretches of the walk (never its first stop) while that makes it shorter.
fn two_opt(d: &[Vec<f64>], order: &mut [usize]) {
    let n = order.len();
    if n < 3 {
        return;
    }
    for _ in 0..50 {
        // Prefix sums of each step walked forwards and backwards
        let mut fwd = vec![0.0; n];
        let mut back = vec![0.0; n];
        for k in 1..n {
            fwd[k] = fwd[k - 1] + d[order[k - 1]][order[k]];
            back[k] = back[k - 1] + d[order[k]][order[k - 1]];
        }
        let mut best = (-1e-6, 0, 0);
        for i in 1..n - 1 {
            for j in i + 1..n {
                // Reverse order[i..=j]
                let before = d[order[i - 1]][order[i]] + (fwd[j] - fwd[i]) + if j + 1 < n { d[order[j]][order[j + 1]] } else { 0.0 };
                let after = d[order[i - 1]][order[j]] + (back[j] - back[i]) + if j + 1 < n { d[order[i]][order[j + 1]] } else { 0.0 };
                let gain = after - before;
                if gain < best.0 {
                    best = (gain, i, j);
                }
            }
        }
        if best.1 == 0 {
            return;
        }
        order[best.1..=best.2].reverse();
    }
}

/// A location to put in walk order.
#[derive(Debug, Clone)]
pub struct Place {
    pub id: i64,
    pub name: String,
    pub level: i64,
    pub at: Point,
}

/// The serpentine walk order: from the corner of the floor, aisle after aisle (the nearest next,
/// one-way aisles entered at their start), each walked end to end with its locations in the order
/// they are passed, lower levels first. Returns the ids in order; nothing without aisles.
pub fn serpentine(objects: &[LayoutObject], places: &[Place]) -> Vec<i64> {
    let lines = aisle_lines(objects);
    if lines.is_empty() {
        return vec![];
    }
    let mut by_line: HashMap<usize, Vec<(f64, &Place)>> = HashMap::new();
    for p in places {
        if let Some(s) = snap(&lines, p.at) {
            by_line.entry(s.line).or_default().push((s.t, p));
        }
    }
    let mut out = Vec::with_capacity(places.len());
    let mut here: Point = (0.0, 0.0);
    while !by_line.is_empty() {
        let (line, forward) = by_line
            .keys()
            .flat_map(|&i| {
                let l = &lines[i];
                let mut ways = vec![(i, true, dist(here, l.a))];
                if !l.one_way {
                    ways.push((i, false, dist(here, l.b)));
                }
                ways
            })
            .min_by(|x, y| x.2.partial_cmp(&y.2).unwrap_or(Ordering::Equal).then(x.0.cmp(&y.0)).then(y.1.cmp(&x.1)))
            .map(|(i, f, _)| (i, f))
            .unwrap();
        let mut stops = by_line.remove(&line).unwrap();
        stops.sort_by(|x, y| {
            let along = if forward { x.0.partial_cmp(&y.0) } else { y.0.partial_cmp(&x.0) };
            along.unwrap_or(Ordering::Equal).then(x.1.level.cmp(&y.1.level)).then(x.1.name.cmp(&y.1.name))
        });
        out.extend(stops.iter().map(|(_, p)| p.id));
        here = if forward { lines[line].b } else { lines[line].a };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn aisle(key: &str, x: i64, y: i64, w: i64, d: i64, rotation: i64, one_way: bool) -> LayoutObject {
        LayoutObject {
            object_key: key.into(),
            kind: "AISLE".into(),
            name: key.into(),
            x,
            y,
            rotation,
            width: w,
            depth: d,
            height: 0,
            region: None,
            props: json!({ "oneWay": one_way }),
        }
    }

    /// Two parallel aisles along x (y 0–2000 and 10000–12000), joined by cross aisles at both ends.
    fn ladder(one_way_top: bool) -> Vec<LayoutObject> {
        vec![
            aisle("top", 0, 0, 20_000, 2000, 0, one_way_top),
            aisle("bottom", 0, 10_000, 20_000, 2000, 0, false),
            aisle("left", 0, 0, 2000, 12_000, 0, false),
            aisle("right", 18_000, 0, 2000, 12_000, 0, false),
        ]
    }

    #[test]
    fn shortest_walks_follow_the_aisles() {
        // From the top aisle at x 5000 to the bottom one at x 5000: down the left cross aisle
        // (x 1000), so 4000 + 10000 + 4000, plus a 500 step in and out
        let points = [(5000.0, 500.0), (5000.0, 11_500.0)];
        let w = Walks::new(&ladder(false), &points);
        assert!((w.d[0][1] - (500.0 + 4000.0 + 10_000.0 + 4000.0 + 500.0)).abs() < 1e-6, "{}", w.d[0][1]);
        assert!((w.d[1][0] - w.d[0][1]).abs() < 1e-6);
        let path = w.path(0, 1);
        assert_eq!(path.first(), Some(&(5000.0, 1000.0)));
        assert!(path.contains(&(1000.0, 1000.0)) && path.contains(&(1000.0, 11_000.0)), "{path:?}");
        assert_eq!(path.last(), Some(&(5000.0, 11_500.0)));
        // Along one aisle it is the straight walk
        let w = Walks::new(&ladder(false), &[(3000.0, 1000.0), (9000.0, 1000.0)]);
        assert!((w.d[0][1] - 6000.0).abs() < 1e-6);
    }

    #[test]
    fn one_way_aisles_are_walked_one_way() {
        // The top aisle runs left to right only: going back from x 15000 to x 5000 means the
        // whole loop: right to x 19000, down, along the bottom, up the left, and in to x 5000
        let points = [(5000.0, 1000.0), (15_000.0, 1000.0)];
        let w = Walks::new(&ladder(true), &points);
        assert!((w.d[0][1] - 10_000.0).abs() < 1e-6);
        let around = 4000.0 + 10_000.0 + 18_000.0 + 10_000.0 + 4000.0;
        assert!((w.d[1][0] - around).abs() < 1e-6, "{}", w.d[1][0]);
        // Turned round (180°), the same aisle runs right to left
        let mut turned = ladder(true);
        turned[0].rotation = 180;
        let w = Walks::new(&turned, &points);
        assert!((w.d[1][0] - 10_000.0).abs() < 1e-6 && (w.d[0][1] - around).abs() < 1e-6);
    }

    #[test]
    fn t_junctions_and_islands() {
        // A vertical aisle ending at the edge of a horizontal one meets it on its centre line
        let objects = vec![aisle("main", 0, 0, 20_000, 2000, 0, false), aisle("spur", 9000, 2000, 2000, 8000, 0, false)];
        let w = Walks::new(&objects, &[(0.0, 1000.0), (10_000.0, 10_000.0)]);
        assert!((w.d[0][1] - (10_000.0 + 9000.0)).abs() < 1e-6, "{}", w.d[0][1]);
        assert!(Graph::build(aisle_lines(&objects), &[]).connected());
        // An aisle on its own can't be reached: the walk falls back to the straight line
        let islands = vec![aisle("a", 0, 0, 10_000, 2000, 0, false), aisle("b", 0, 20_000, 10_000, 2000, 0, false)];
        assert!(!Graph::build(aisle_lines(&islands), &[]).connected());
        let w = Walks::new(&islands, &[(0.0, 1000.0), (0.0, 21_000.0)]);
        assert!((w.d[0][1] - 20_000.0).abs() < 1e-6);
        // A one-way aisle that only leads away is a dead end
        assert!(!Graph::build(aisle_lines(&ladder(true))[..1].to_vec(), &[]).connected());
        // Without aisles every walk is straight
        let w = Walks::new(&[], &[(0.0, 0.0), (3000.0, 4000.0)]);
        assert!((w.d[0][1] - 5000.0).abs() < 1e-6);
    }

    #[test]
    fn stops_are_ordered_shorter_than_by_name() {
        // Stops along both aisles of the ladder, named so that name order zigzags between them
        let mut points = Vec::new();
        for i in 0..8 {
            let x = 2000.0 + 2000.0 * i as f64;
            points.push((x, 500.0));
            points.push((x, 11_500.0));
        }
        let w = Walks::new(&ladder(false), &points);
        let by_name: Vec<usize> = (0..points.len()).collect();
        let order = order_stops(&w.d, 0);
        assert_eq!(order[0], 0);
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, by_name, "every stop once");
        assert!(w.length(&order) < w.length(&by_name) / 3.0, "{} vs {}", w.length(&order), w.length(&by_name));
        // Down the top aisle, round, and back along the bottom
        assert!(order[..8].iter().all(|i| i % 2 == 0), "{order:?}");
    }

    #[test]
    fn the_serpentine_walks_aisle_after_aisle() {
        // Three parallel aisles; locations named against the walk
        let objects = vec![
            aisle("a1", 0, 0, 20_000, 2000, 0, false),
            aisle("a2", 0, 6000, 20_000, 2000, 0, false),
            aisle("a3", 0, 12_000, 20_000, 2000, 0, true),
            aisle("cross", 0, 0, 2000, 14_000, 0, false),
        ];
        let mut places = Vec::new();
        let mut id = 0;
        for (row, y) in [(1, 2500.0), (2, 8500.0), (3, 14_500.0)] {
            for x in [15_000.0, 5000.0] {
                for level in [2, 1] {
                    id += 1;
                    places.push(Place { id, name: format!("R{row}-{x}-{level}"), level, at: (x, y) });
                }
            }
        }
        let names: Vec<String> = serpentine(&objects, &places)
            .iter()
            .map(|id| places.iter().find(|p| p.id == *id).unwrap().name.clone())
            .collect();
        assert_eq!(
            names,
            [
                // a1 from the corner, left to right, lower levels first
                "R1-5000-1", "R1-5000-2", "R1-15000-1", "R1-15000-2",
                // a2 back from the right
                "R2-15000-1", "R2-15000-2", "R2-5000-1", "R2-5000-2",
                // a3 is one way, so from its start again
                "R3-5000-1", "R3-5000-2", "R3-15000-1", "R3-15000-2",
            ]
        );
        assert!(serpentine(&[], &places).is_empty());
    }
}
