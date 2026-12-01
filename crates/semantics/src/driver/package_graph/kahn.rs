use std::collections::BinaryHeap;

use rustc_hash::{FxHashMap, FxHashSet};

use syntax::ast::Span;
use syntax::walk::{Visit, Walk};

use crate::driver::package_graph::{DependencyGraph, PackageId};

#[derive(Debug, Clone)]
pub struct CycleHop {
    pub package: PackageId,
    pub span: Span,
}

pub type Cycle = Vec<CycleHop>;

pub fn topological_sort(edges: &DependencyGraph) -> (Vec<PackageId>, Vec<Cycle>) {
    let mut in_degree: FxHashMap<PackageId, usize> = FxHashMap::default();
    let mut order = Vec::new();

    for package in edges.packages() {
        in_degree.entry(package.clone()).or_insert(0);
        for import in edges.dependencies(package) {
            *in_degree.entry(import.clone()).or_insert(0) += 1;
        }
    }

    let mut queue: BinaryHeap<_> = in_degree
        .iter()
        .filter(|&(_, deg)| *deg == 0)
        .map(|(id, _)| id.clone())
        .collect();

    while let Some(package) = queue.pop() {
        order.push(package.clone());

        for import in edges.dependencies(&package) {
            if let Some(degree) = in_degree.get_mut(import) {
                *degree -= 1;
                if *degree == 0 {
                    queue.push(import.clone());
                }
            }
        }
    }

    let cycles = if order.len() < in_degree.len() {
        find_cycles(edges, &order)
    } else {
        vec![]
    };

    order.reverse();

    (order, cycles)
}

fn find_cycles(edges: &DependencyGraph, processed: &[PackageId]) -> Vec<Cycle> {
    let processed_set: FxHashSet<_> = processed.iter().collect();
    let unprocessed: Vec<_> = edges
        .packages()
        .filter(|k| !processed_set.contains(k))
        .collect();

    let mut cycles = Vec::new();
    let mut walk = Walk::default();
    let mut hops = Vec::new();
    for start in unprocessed {
        if let Visit::First = walk.enter(start) {
            visit_imports(edges, start, &mut walk, &mut hops, &mut cycles);
        }
    }

    cycles
}

fn visit_imports<'g>(
    edges: &'g DependencyGraph,
    package: &'g PackageId,
    walk: &mut Walk<&'g PackageId>,
    hops: &mut Vec<CycleHop>,
    cycles: &mut Vec<Cycle>,
) {
    for (import, span) in edges.imports(package) {
        hops.push(CycleHop {
            package: package.clone(),
            span,
        });
        match walk.enter(import) {
            Visit::First => visit_imports(edges, import, walk, hops, cycles),
            Visit::OnPath(closed) => {
                let mut cycle: Cycle = hops[hops.len() - closed.len()..].to_vec();
                rotate_to_first_package(&mut cycle);
                cycles.push(cycle);
            }
            Visit::Done => {}
        }
        hops.pop();
    }
    walk.leave();
}

/// So the reported chain does not depend on where the walk started.
fn rotate_to_first_package(cycle: &mut Cycle) {
    if let Some((position, _)) = cycle
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.package.cmp(&right.package))
    {
        cycle.rotate_left(position);
    }
}
