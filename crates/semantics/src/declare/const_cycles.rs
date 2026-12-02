use rustc_hash::{FxHashMap, FxHashSet};

use ecow::EcoString;
use syntax::ast::{Expression, IdentifierResolution, Span};
use syntax::walk::{Visit, Walk};

use crate::task::TaskState;

struct ConstDeclaration<'a> {
    name: &'a EcoString,
    name_span: Span,
    body: &'a Expression,
}

struct ConstNode<'a> {
    dependencies: Vec<&'a EcoString>,
    span: Span,
}

pub(crate) fn check_const_cycles(state: &mut TaskState, items_per_file: &[&[Expression]]) {
    let mut consts: Vec<ConstDeclaration<'_>> = Vec::new();
    for items in items_per_file {
        for item in *items {
            if let Expression::Const {
                identifier,
                identifier_span,
                expression,
                ..
            } = item
                && let Some(expression) = expression.value()
            {
                consts.push(ConstDeclaration {
                    name: identifier,
                    name_span: *identifier_span,
                    body: expression,
                });
            }
        }
    }

    if consts.is_empty() {
        return;
    }

    let const_names: FxHashSet<&EcoString> = consts.iter().map(|c| c.name).collect();

    let mut nodes: FxHashMap<&EcoString, ConstNode<'_>> = FxHashMap::default();
    for entry in &consts {
        let mut refs: Vec<&EcoString> = Vec::new();
        collect_const_dependencies(entry.body, &const_names, &mut refs);
        refs.sort();
        refs.dedup();
        nodes.insert(
            entry.name,
            ConstNode {
                dependencies: refs,
                span: entry.name_span,
            },
        );
    }

    let mut walk = Walk::default();
    let mut reported: FxHashSet<&EcoString> = FxHashSet::default();
    for entry in &consts {
        walk_constant(entry.name, &nodes, &mut walk, &mut reported, &state.sink);
    }
}

fn walk_constant<'a>(
    node: &'a EcoString,
    nodes: &FxHashMap<&'a EcoString, ConstNode<'a>>,
    walk: &mut Walk<&'a EcoString>,
    reported: &mut FxHashSet<&'a EcoString>,
    sink: &diagnostics::LocalSink,
) {
    match walk.enter(node) {
        Visit::First => {}
        Visit::OnPath(cycle) => {
            let representative = cycle[0];
            if reported.insert(representative)
                && let Some(representative_node) = nodes.get(representative)
            {
                let cycle: Vec<String> = cycle.iter().map(|name| name.to_string()).collect();
                sink.push(diagnostics::infer::const_cycle(
                    &cycle,
                    representative_node.span,
                ));
            }
            return;
        }
        Visit::Done => return,
    }

    if let Some(current) = nodes.get(node) {
        for next in &current.dependencies {
            walk_constant(next, nodes, walk, reported, sink);
        }
    }

    walk.leave();
}

fn collect_const_dependencies<'a>(
    expression: &'a Expression,
    const_names: &FxHashSet<&'a EcoString>,
    out: &mut Vec<&'a EcoString>,
) {
    if let Expression::Identifier {
        value,
        resolution: IdentifierResolution::Unresolved,
        ..
    } = expression
    {
        if let Some(&name) = const_names.get(value) {
            out.push(name);
        }
        return;
    }
    for child in expression.children() {
        collect_const_dependencies(child, const_names, out);
    }
}
