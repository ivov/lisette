use rustc_hash::FxHashMap;

#[derive(Debug, Clone, Copy)]
enum InterfaceMatch {
    Structural,
    SpellingPinned,
}

#[derive(Debug, Default)]
pub struct InterfaceSatisfactions {
    impl_types: FxHashMap<String, InterfaceMatch>,
}

impl InterfaceSatisfactions {
    pub(super) fn record(&mut self, impl_type_name: String, matches_by_source_name: bool) {
        let match_kind = if matches_by_source_name {
            InterfaceMatch::SpellingPinned
        } else {
            InterfaceMatch::Structural
        };
        self.impl_types
            .entry(impl_type_name)
            .and_modify(|existing| {
                if matches_by_source_name {
                    *existing = InterfaceMatch::SpellingPinned;
                }
            })
            .or_insert(match_kind);
    }

    pub(super) fn merge(&mut self, other: Self) {
        for (impl_type_name, match_kind) in other.impl_types {
            self.record(
                impl_type_name,
                matches!(match_kind, InterfaceMatch::SpellingPinned),
            );
        }
    }

    pub fn impl_type_names(&self) -> impl Iterator<Item = &str> {
        self.impl_types.keys().map(String::as_str)
    }

    pub(crate) fn matches_by_source_name(&self, impl_type_name: &str) -> bool {
        matches!(
            self.impl_types.get(impl_type_name),
            Some(InterfaceMatch::SpellingPinned)
        )
    }
}
