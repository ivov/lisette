use syntax::ast::ImportAlias;

pub fn import_sort_key<'a>(name: &'a str, alias: Option<&'a ImportAlias>) -> &'a str {
    match alias {
        Some(ImportAlias::Named(alias, _)) => alias,
        Some(ImportAlias::Blank(_)) => "_",
        None => name.split_once(':').map_or(name, |(_, path)| path),
    }
}
