use ecow::EcoString;
use rustc_hash::FxHashMap;

use syntax::ast::Span;
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum PackageItemId {
    Definition(EcoString),
    EqualityMethod(EcoString),
    Import { file_id: u32, alias: EcoString },
}

impl PackageItemId {
    pub(super) fn definition(name: &str) -> Self {
        Self::Definition(name.into())
    }

    pub(super) fn import(file_id: u32, alias: &str) -> Self {
        Self::Import {
            file_id,
            alias: alias.into(),
        }
    }

    pub(super) fn equality_method(type_name: &str) -> Self {
        Self::EqualityMethod(type_name.into())
    }

    pub(super) fn method(method: &str, receiver: &str) -> Self {
        if method == "equals" {
            Self::equality_method(receiver)
        } else {
            Self::definition(method)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct StructFieldId {
    type_name: EcoString,
    field_name: EcoString,
}

impl StructFieldId {
    pub(super) fn new(type_name: &str, field_name: &str) -> Self {
        Self {
            type_name: type_name.into(),
            field_name: field_name.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct EnumVariantId {
    enum_name: EcoString,
    variant_name: EcoString,
}

impl EnumVariantId {
    pub(super) fn new(enum_name: &str, variant_name: &str) -> Self {
        Self {
            enum_name: enum_name.into(),
            variant_name: variant_name.into(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct ReferenceGraph {
    node_ids: FxHashMap<PackageItemId, NodeId>,
    nodes: Vec<Node>,
    unused_members: FxHashMap<MemberId, Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NodeId(u32);

#[derive(Debug)]
struct Node {
    id: PackageItemId,
    item: Option<TrackedItem>,
    edges: Vec<NodeId>,
}

const _: () = assert!(size_of::<NodeId>() == 4);

impl ReferenceGraph {
    fn node_id_or_insert(&mut self, id: &PackageItemId) -> NodeId {
        if let Some(node_id) = self.node_ids.get(id) {
            return *node_id;
        }
        let node_id = NodeId(u32::try_from(self.nodes.len()).expect("too many package items"));
        self.nodes.push(Node {
            id: id.clone(),
            item: None,
            edges: Vec::new(),
        });
        self.node_ids.insert(id.clone(), node_id);
        node_id
    }

    pub(super) fn insert_item(
        &mut self,
        id: PackageItemId,
        span: Span,
        kind: ItemKind,
        root_status: RootStatus,
    ) {
        let node = self.node_id_or_insert(&id);
        self.nodes[node.0 as usize].item = Some(TrackedItem {
            span,
            kind,
            is_root: root_status == RootStatus::Root,
        });
    }

    pub(super) fn insert_import(&mut self, id: PackageItemId, span: Span, statement_span: Span) {
        self.insert_item(
            id,
            span,
            ItemKind::Import { statement_span },
            RootStatus::NonRoot,
        );
    }

    pub(super) fn insert_reference(&mut self, from: &PackageItemId, to: PackageItemId) {
        let from = self.node_id_or_insert(from);
        let to = self.node_id_or_insert(&to);
        let edges = &mut self.nodes[from.0 as usize].edges;
        if !edges.contains(&to) {
            edges.push(to);
        }
    }

    pub(super) fn mark_as_root(&mut self, id: PackageItemId) {
        if let Some(node) = self.node_ids.get(&id)
            && let Some(item) = &mut self.nodes[node.0 as usize].item
        {
            item.is_root = true;
        }
    }

    pub(crate) fn compute_reachability(&self) -> Reachability<'_> {
        let mut reachable = vec![false; self.nodes.len()];
        let mut worklist = Vec::new();
        for (index, node) in self.nodes.iter().enumerate() {
            if node.item.as_ref().is_some_and(|item| item.is_root) {
                reachable[index] = true;
                worklist.push(NodeId(index as u32));
            }
        }
        while let Some(node) = worklist.pop() {
            for referenced in &self.nodes[node.0 as usize].edges {
                if !reachable[referenced.0 as usize] {
                    reachable[referenced.0 as usize] = true;
                    worklist.push(*referenced);
                }
            }
        }
        Reachability {
            graph: self,
            reachable,
        }
    }

    pub(super) fn insert_struct_field(&mut self, id: StructFieldId, span: Span) {
        self.unused_members.insert(MemberId::StructField(id), span);
    }

    pub(super) fn mark_struct_field_used(&mut self, id: StructFieldId) {
        self.unused_members.remove(&MemberId::StructField(id));
    }

    pub(super) fn insert_enum_variant(&mut self, id: EnumVariantId, span: Span) {
        self.unused_members.insert(MemberId::EnumVariant(id), span);
    }

    pub(super) fn mark_enum_variant_used(&mut self, id: EnumVariantId) {
        self.unused_members.remove(&MemberId::EnumVariant(id));
    }

    pub(super) fn unused_members(&self) -> impl Iterator<Item = (MemberKind, &Span)> {
        self.unused_members
            .iter()
            .map(|(id, span)| (id.kind(), span))
    }
}

pub(super) struct Reachability<'a> {
    graph: &'a ReferenceGraph,
    reachable: Vec<bool>,
}

impl<'a> Reachability<'a> {
    pub(super) fn unreachable_items(&self) -> impl Iterator<Item = (&PackageItemId, &TrackedItem)> {
        self.graph
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| {
                if self.reachable[index] {
                    return None;
                }
                node.item.as_ref().map(|item| (&node.id, item))
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum MemberId {
    StructField(StructFieldId),
    EnumVariant(EnumVariantId),
}

impl MemberId {
    fn kind(&self) -> MemberKind {
        match self {
            Self::StructField(_) => MemberKind::StructField,
            Self::EnumVariant(_) => MemberKind::EnumVariant,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberKind {
    StructField,
    EnumVariant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RootStatus {
    Root,
    NonRoot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ItemKind {
    Import { statement_span: Span },
    Type,
    Function,
    Constant,
}

#[derive(Debug, Clone)]
pub(super) struct TrackedItem {
    pub(super) span: Span,
    pub(super) kind: ItemKind,
    is_root: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(offset: u32) -> Span {
        Span::new(0, offset, 1)
    }

    #[test]
    fn references_make_added_items_reachable_without_a_second_node_index() {
        let mut graph = ReferenceGraph::default();
        let root = PackageItemId::definition("root");
        let child = PackageItemId::definition("child");
        graph.insert_item(root.clone(), span(0), ItemKind::Function, RootStatus::Root);
        graph.insert_item(
            child.clone(),
            span(1),
            ItemKind::Function,
            RootStatus::NonRoot,
        );
        graph.insert_reference(&root, child);

        assert!(
            graph
                .compute_reachability()
                .unreachable_items()
                .next()
                .is_none()
        );
    }

    #[test]
    fn using_member_removes_it_from_the_unused_candidates() {
        let mut graph = ReferenceGraph::default();
        let field = StructFieldId::new("package.Type", "field");
        let variant = EnumVariantId::new("Type", "Variant");
        graph.insert_struct_field(field.clone(), span(0));
        graph.insert_enum_variant(variant.clone(), span(1));

        graph.mark_struct_field_used(field);
        graph.mark_enum_variant_used(variant);

        assert_eq!(graph.unused_members().count(), 0);
    }

    #[test]
    fn equality_method_identity_does_not_collide_with_definition_names() {
        assert_ne!(
            PackageItemId::equality_method("Thing"),
            PackageItemId::definition("Thing#equals"),
        );
    }

    #[test]
    fn reachability_follows_early_edges_through_unadded_nodes_and_cycles() {
        let mut graph = ReferenceGraph::default();
        let root = PackageItemId::definition("root");
        let bridge = PackageItemId::definition("bridge");
        let child = PackageItemId::definition("child");
        let unused = PackageItemId::definition("unused");
        graph.insert_reference(&root, bridge.clone());
        graph.insert_reference(&root, bridge.clone());
        graph.insert_reference(&bridge, child.clone());
        graph.insert_reference(&child, root.clone());
        graph.insert_reference(&unused, unused.clone());
        graph.insert_item(root, span(0), ItemKind::Function, RootStatus::Root);
        graph.insert_item(child, span(1), ItemKind::Function, RootStatus::NonRoot);
        graph.insert_item(
            unused.clone(),
            span(2),
            ItemKind::Function,
            RootStatus::NonRoot,
        );

        let unreachable: Vec<_> = graph
            .compute_reachability()
            .unreachable_items()
            .map(|(id, _)| id.clone())
            .collect();
        assert_eq!(unreachable, [unused]);
    }

    #[test]
    fn marking_an_unadded_reference_target_does_not_make_it_a_root() {
        let mut graph = ReferenceGraph::default();
        let item = PackageItemId::definition("item");
        graph.insert_reference(&PackageItemId::definition("caller"), item.clone());
        graph.mark_as_root(item.clone());
        graph.insert_item(
            item.clone(),
            span(0),
            ItemKind::Function,
            RootStatus::NonRoot,
        );
        assert_eq!(graph.compute_reachability().unreachable_items().count(), 1);

        graph.mark_as_root(item);
        assert_eq!(graph.compute_reachability().unreachable_items().count(), 0);
    }

    #[test]
    fn adding_an_item_again_replaces_its_span_and_root_status() {
        let mut graph = ReferenceGraph::default();
        let item = PackageItemId::definition("item");
        graph.insert_item(item.clone(), span(0), ItemKind::Function, RootStatus::Root);
        graph.insert_item(
            item.clone(),
            span(1),
            ItemKind::Function,
            RootStatus::NonRoot,
        );

        let unreachable: Vec<_> = graph
            .compute_reachability()
            .unreachable_items()
            .map(|(id, item)| (id.clone(), item.span))
            .collect();
        assert_eq!(unreachable, [(item, span(1))]);
    }
}
