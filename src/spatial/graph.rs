//! Bounded neighbor graph over actual mapped LEDs. Buckets are lookup indices,
//! not simulated cells. No state exists between mapped pixels.
use super::{distance, Pixel, V};
use std::collections::HashMap;
#[derive(Clone, Debug, Default)]
pub(super) struct Graph {
    pub edges: Vec<Vec<(usize, f64)>>,
    pub spacings: Vec<f64>,
    radius: f64,
    bins: HashMap<[i64; 3], Vec<usize>>,
    pub positions: Vec<V>,
}
impl Graph {
    pub fn build(points: &[Pixel], radius: f64) -> Result<Self, String> {
        if points
            .iter()
            .any(|p| p.position.iter().any(|v| !v.is_finite() || v.abs() > 1e6))
        {
            return Err("Invalid mapped spatial pixel position".into());
        }
        let mut graph = Self {
            radius,
            positions: points.iter().map(|p| p.position).collect(),
            ..Self::default()
        };
        for (i, p) in points.iter().enumerate() {
            graph
                .bins
                .entry(graph.bucket(p.position))
                .or_default()
                .push(i);
        }
        let mut visited = 0;
        for (i, p) in points.iter().enumerate() {
            let c = graph.bucket(p.position);
            let mut neighbors = vec![];
            for z in -1..=1 {
                for y in -1..=1 {
                    for x in -1..=1 {
                        for &j in graph
                            .bins
                            .get(&[c[0] + x, c[1] + y, c[2] + z])
                            .into_iter()
                            .flatten()
                        {
                            visited += 1;
                            if visited > 8_000_000 {
                                return Err("Spatial graph construction exceeds candidate budget; reduce neighbor distance or split systems".into());
                            }
                            if j == i {
                                continue;
                            }
                            let q = points[j].position;
                            let d = distance(p.position, q);
                            if d <= radius {
                                let up = (p.position[1] - q[1]) / d.max(0.001);
                                neighbors.push((j, d, (up * 2.8).exp() / (d + 0.02)));
                            }
                        }
                    }
                }
            }
            neighbors.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            neighbors.truncate(24);
            let sum = neighbors.iter().map(|e| e.2).sum::<f64>();
            // Transport speed depends on physical LED spacing, not search radius.
            graph.spacings.push(
                neighbors
                    .iter()
                    .map(|e| e.1 * e.2 / sum)
                    .sum::<f64>()
                    .max(0.02),
            );
            graph
                .edges
                .push(neighbors.into_iter().map(|e| (e.0, e.2 / sum)).collect());
        }
        Ok(graph)
    }
    pub fn radius(&self) -> f64 {
        self.radius
    }
    fn bucket(&self, p: V) -> [i64; 3] {
        p.map(|v| (v / self.radius).floor() as i64)
    }
    pub fn nearby(&self, p: V, radius: f64) -> Vec<usize> {
        let c = self.bucket(p);
        let span = (radius / self.radius).ceil() as i64;
        if span > 4 {
            return (0..self.positions.len()).collect();
        }
        let mut result = vec![];
        for z in -span..=span {
            for y in -span..=span {
                for x in -span..=span {
                    result.extend(
                        self.bins
                            .get(&[c[0] + x, c[1] + y, c[2] + z])
                            .into_iter()
                            .flatten()
                            .copied(),
                    );
                }
            }
        }
        result
    }
}

/// Spatial lookup only; particles remain continuous positions, never grid cells.
pub(super) struct ParticleIndex {
    radius: f64,
    bins: HashMap<[i64; 3], Vec<usize>>,
}
impl ParticleIndex {
    pub fn new(particles: &[super::Particle], radius: f64) -> Self {
        let mut index = Self {
            radius,
            bins: HashMap::new(),
        };
        for (i, p) in particles.iter().enumerate() {
            index
                .bins
                .entry(p.position.map(|v| (v / radius).floor() as i64))
                .or_default()
                .push(i);
        }
        index
    }
    pub fn intensity(&self, particles: &[super::Particle], point: V) -> f64 {
        let c = point.map(|v| (v / self.radius).floor() as i64);
        let mut level = 0.;
        for z in -1..=1 {
            for y in -1..=1 {
                for x in -1..=1 {
                    for &i in self
                        .bins
                        .get(&[c[0] + x, c[1] + y, c[2] + z])
                        .into_iter()
                        .flatten()
                    {
                        let p = &particles[i];
                        level += (1. - distance(point, p.position) / self.radius).max(0.)
                            * (1. - p.age / p.life);
                    }
                }
            }
        }
        level
    }
}
