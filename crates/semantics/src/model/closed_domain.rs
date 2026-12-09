use ecow::EcoString;
use syntax::ast::Literal;
use syntax::lex::rune_codepoint;
use syntax::package_id::strip_go_prefix;
use syntax::types::{SimpleKind, TypeKind};

use crate::model::store::Store;

#[derive(Debug, Clone)]
pub(crate) struct ClosedMember {
    display_name: EcoString,
    literal: Literal,
}

impl ClosedMember {
    pub(crate) fn display_name(&self) -> &str {
        &self.display_name
    }

    pub(crate) fn literal(&self) -> &Literal {
        &self.literal
    }

    pub(crate) fn value(&self, base: SimpleKind) -> DomainValue {
        DomainValue::from_literal(&self.literal, base)
            .expect("closed-domain members have a literal compatible with their base")
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ClosedDomain {
    base: SimpleKind,
    type_display: EcoString,
    members: Vec<ClosedMember>,
}

impl ClosedDomain {
    pub(crate) fn base(&self) -> SimpleKind {
        self.base
    }

    pub(crate) fn type_display(&self) -> &str {
        &self.type_display
    }

    pub(crate) fn members(&self) -> &[ClosedMember] {
        &self.members
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DomainValue {
    Int(i128),
    Str(String),
}

impl DomainValue {
    pub(crate) fn from_literal(literal: &Literal, base: SimpleKind) -> Option<DomainValue> {
        match base {
            SimpleKind::Int32 => match literal {
                Literal::Char(text) => rune_codepoint(text).map(|cp| DomainValue::Int(cp as i128)),
                Literal::Integer { value, .. } => Some(DomainValue::Int(*value as i64 as i128)),
                _ => None,
            },
            SimpleKind::String => match literal {
                Literal::String { value, .. } => Some(DomainValue::Str(value.clone())),
                _ => None,
            },
            _ if is_unsigned_base(base) => match literal {
                Literal::Integer { value, .. } => Some(DomainValue::Int(*value as i128)),
                _ => None,
            },
            _ if base.is_signed_int() => match literal {
                Literal::Integer { value, .. } => Some(DomainValue::Int(*value as i64 as i128)),
                _ => None,
            },
            _ => None,
        }
    }
}

fn is_unsigned_base(base: SimpleKind) -> bool {
    base.is_unsigned_int() || base == SimpleKind::Uintptr
}

impl Store {
    pub(crate) fn closed_domain(&self, type_id: &str) -> Option<ClosedDomain> {
        let definition = self.get_definition(type_id)?;
        if !definition.is_closed_domain() {
            return None;
        }

        let base = self.underlying_simple_kind(&definition.ty.body)?;
        if base.is_float() {
            return None;
        }

        let declaring_package = self.package_for_qualified_name(type_id)?;
        let package = self.get_package(declaring_package)?;
        let mut members: Vec<ClosedMember> = package
            .definitions
            .iter()
            .filter_map(|(qualified_name, definition)| {
                let value = definition.const_value()?;
                let TypeKind::Nominal { id, .. } = definition.ty.body.kind() else {
                    return None;
                };
                if id != type_id {
                    return None;
                }
                let literal = value.to_literal()?;
                DomainValue::from_literal(&literal, base)?;
                Some(ClosedMember {
                    display_name: domain_display_name(qualified_name.as_str()).into(),
                    literal,
                })
            })
            .collect();
        if members.is_empty() {
            return None;
        }
        members.sort_by_key(|member| member.value(base));

        Some(ClosedDomain {
            base,
            type_display: domain_display_name(type_id).into(),
            members,
        })
    }
}

fn domain_display_name(qualified: &str) -> String {
    let Some((package, name)) = qualified.rsplit_once('.') else {
        return qualified.to_string();
    };
    match strip_go_prefix(package) {
        Some(go_module) => {
            let package = go_module.rsplit('/').next().unwrap_or(go_module);
            format!("{package}.{name}")
        }
        None => name.to_string(),
    }
}
