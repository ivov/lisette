use crate::target::ir::declarations::DeclarationKind;
use crate::target::ir::go_expression::{CompositeLayout, GoExpressionNode};
use crate::target::ir::visit::{VisitorMut, visit_statement, visit_statements_mut};

pub(crate) fn resolve_composite_layouts(kind: &mut DeclarationKind) {
    match kind {
        DeclarationKind::Constants(constants) => {
            for value in constants
                .iter_mut()
                .filter_map(|constant| constant.value.as_mut())
            {
                resolve_subtree(value.node_mut());
            }
        }
        DeclarationKind::Binding(binding) => visit_statement(binding, &mut LayoutResolver),
        DeclarationKind::Function { body, .. } => {
            visit_statements_mut(&mut body.statements, &mut LayoutResolver)
        }
        DeclarationKind::Type { .. }
        | DeclarationKind::Alias { .. }
        | DeclarationKind::Struct { .. }
        | DeclarationKind::Interface { .. } => {}
    }
}

struct LayoutResolver;

impl VisitorMut for LayoutResolver {
    fn expression(&mut self, node: &mut GoExpressionNode) {
        if matches!(
            node,
            GoExpressionNode::CompositeLiteral {
                layout: CompositeLayout::ByWidth,
                ..
            }
        ) {
            resolve_subtree(node);
        }
    }
}

fn resolve_subtree(node: &mut GoExpressionNode) {
    if let GoExpressionNode::FunctionLiteral { body, .. } = node {
        visit_statements_mut(&mut body.statements, &mut LayoutResolver);
        return;
    }
    node.visit_children_mut(&mut resolve_subtree);
    if let GoExpressionNode::CompositeLiteral {
        elements,
        layout: layout @ CompositeLayout::ByWidth,
        ..
    } = node
    {
        *layout = if elements.len() > 1
            && elements.iter().any(|element| {
                let text = element.text();
                text.len() > 30 || text.contains('\n')
            }) {
            CompositeLayout::MultiLine { indented: true }
        } else {
            CompositeLayout::Inline { padded: true }
        };
    }
}
