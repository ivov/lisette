use std::borrow::Cow;
use std::fmt;

use crate::ast::Annotation;
use crate::package_id::go_import_default_name;
use crate::package_id::is_internal_package_id;
use crate::package_id::{is_go_import, strip_go_prefix};
use crate::types::SimpleKind;
use crate::types::{Symbol, Type, TypeKind};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Qualifier {
    Package,
    Path,
}

impl Type {
    pub fn stringify(&self) -> String {
        self.stringify_as(Qualifier::Package)
    }

    pub fn stringify_pair(first: &Self, second: &Self) -> (String, String) {
        let (named, _) = Self::remove_vars(&[first, second]);
        let (first, second) = (&named[0], &named[1]);

        let (short_first, short_second) = (first.stringify(), second.stringify());
        if short_first != short_second {
            return (short_first, short_second);
        }

        let wide_first = first.stringify_as(Qualifier::Path);
        let wide_second = second.stringify_as(Qualifier::Path);
        if wide_first == wide_second {
            return (short_first, short_second);
        }

        (wide_first, wide_second)
    }

    fn stringify_as(&self, qualifier: Qualifier) -> String {
        let body = self.stringify_body(qualifier);
        if self.is_writable() {
            format!("mut {}", body)
        } else {
            body
        }
    }

    fn stringify_body(&self, qualifier: Qualifier) -> String {
        if let Some(spelling) = self.spelling() {
            let name = qualified_name(&spelling.alias, qualifier);
            if spelling.args.is_empty() {
                return name.into_owned();
            }
            let args = spelling
                .args
                .iter()
                .map(|argument| argument.stringify_as(qualifier))
                .collect::<Vec<_>>()
                .join(", ");
            return format!("{name}<{args}>");
        }
        match self.kind() {
            TypeKind::Nominal {
                id, params: args, ..
            } => {
                let args_formatted = args
                    .iter()
                    .map(|a| a.stringify_as(qualifier))
                    .collect::<Vec<_>>()
                    .join(", ");

                if !is_go_import(id)
                    && let Some(builtin) = builtin_nominal_text(id.last_segment(), &args_formatted)
                {
                    return builtin;
                }

                let name = qualified_name(id, qualifier);

                if args.is_empty() {
                    return name.into_owned();
                }

                format!("{}<{}>", name, args_formatted)
            }

            TypeKind::Var { id, hint } => match hint {
                Some(name) => format!("?{}", name),
                None => format!("?{}", id.index()),
            },

            TypeKind::Uninferred => "?uninferred".to_string(),

            TypeKind::Function(f) => {
                let args_formatted = f
                    .params
                    .iter()
                    .map(|param| param.ty.stringify_as(qualifier))
                    .collect::<Vec<_>>()
                    .join(", ");

                let ret_formatted = f.return_type.stringify_as(qualifier);

                format!("fn ({}) -> {}", args_formatted, ret_formatted)
            }

            TypeKind::Parameter(name) => name.to_string(),

            TypeKind::Never => "Never".to_string(),

            TypeKind::Tuple(elements) => {
                let formatted = elements
                    .iter()
                    .map(|e| e.stringify_as(qualifier))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("({})", formatted)
            }

            TypeKind::Array { length, element } => {
                format!("Array<{}, {}>", element.stringify_as(qualifier), length)
            }

            TypeKind::Error(_) => "<error>".to_string(),

            TypeKind::ImportNamespace(package_id)
                if package_id.as_str() == crate::ENTRY_PACKAGE_ID =>
            {
                crate::ROOT_IMPORT.to_string()
            }

            TypeKind::ImportNamespace(package_id) => {
                let path = strip_go_prefix(package_id).unwrap_or(package_id);
                path.rsplit('/').next().unwrap_or(package_id).to_string()
            }

            TypeKind::ReceiverPlaceholder => "self".to_string(),

            TypeKind::Simple(kind) => match kind {
                SimpleKind::Unit => "()".to_string(),
                _ => kind.leaf_name().to_string(),
            },

            TypeKind::Compound { kind, args, .. } => {
                let args_formatted = args
                    .iter()
                    .map(|a| a.stringify_as(qualifier))
                    .collect::<Vec<_>>()
                    .join(", ");
                if args.is_empty() {
                    kind.leaf_name().to_string()
                } else {
                    format!("{}<{}>", kind.leaf_name(), args_formatted)
                }
            }
        }
    }
}

fn builtin_nominal_text(leaf: &str, args_formatted: &str) -> Option<String> {
    match leaf {
        "Unit" => Some("()".to_string()),
        "bool" => Some("bool".to_string()),
        "Ref" => Some(format!("Ref<{}>", args_formatted)),
        _ if leaf.starts_with("Tuple") => Some(format!("({})", args_formatted)),
        _ => None,
    }
}

fn qualified_name(id: &Symbol, qualifier: Qualifier) -> Cow<'_, str> {
    if let Some(path) = strip_go_prefix(id) {
        if qualifier == Qualifier::Package
            && let Some(short) = go_package_qualified_name(path, id.last_segment())
        {
            return Cow::Owned(short);
        }
        return Cow::Borrowed(path);
    }

    if qualifier == Qualifier::Package {
        return Cow::Borrowed(id.last_segment());
    }

    match id.as_str().split_once('.') {
        Some((package, _))
            if package != crate::ENTRY_PACKAGE_ID && !is_internal_package_id(package) =>
        {
            Cow::Borrowed(id.as_str())
        }
        _ => Cow::Borrowed(id.last_segment()),
    }
}

pub fn type_display_name(id: &Symbol) -> String {
    qualified_name(id, Qualifier::Package).into_owned()
}

fn go_package_qualified_name(path: &str, leaf: &str) -> Option<String> {
    let package_path = path.strip_suffix(leaf)?.strip_suffix('.')?;
    let package = go_import_default_name(package_path);
    let is_identifier = package
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && package
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_');
    is_identifier.then(|| format!("{package}.{leaf}"))
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (types, _generics) = Self::remove_vars(&[self]);
        write!(f, "{}", types[0].stringify())
    }
}

pub fn annotation_to_string(annotation: &Annotation) -> String {
    match annotation {
        Annotation::Constructor {
            name,
            params,
            writable,
            ..
        } => {
            let rendered = if params.is_empty() {
                name.to_string()
            } else {
                format!(
                    "{}<{}>",
                    name,
                    params
                        .iter()
                        .map(annotation_to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };

            if *writable {
                format!("mut {}", rendered)
            } else {
                rendered
            }
        }
        Annotation::Function {
            params,
            return_type,
            ..
        } => {
            let params_text = params
                .iter()
                .map(annotation_to_string)
                .collect::<Vec<_>>()
                .join(", ");
            if matches!(return_type.as_ref(), Annotation::Unknown) {
                return format!("fn({})", params_text);
            }
            let return_text = annotation_to_string(return_type);
            if return_text == "Unit" || return_text == "()" {
                format!("fn({})", params_text)
            } else {
                format!("fn({}) -> {}", params_text, return_text)
            }
        }
        Annotation::Tuple { elements, .. } => {
            let inner = elements
                .iter()
                .map(annotation_to_string)
                .collect::<Vec<_>>()
                .join(", ");
            format!("({})", inner)
        }
        Annotation::Constant { value, text, .. } => {
            text.clone().unwrap_or_else(|| value.to_string())
        }
        Annotation::Unknown => "Unknown".to_string(),
        Annotation::Opaque { .. } => String::new(),
    }
}
