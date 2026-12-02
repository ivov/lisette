use ecow::EcoString;

const UNEXPORTED_PREFIX: &str = "#unexported:";

pub(crate) fn seal_key_from_identity(id: &str) -> EcoString {
    format!("{UNEXPORTED_PREFIX}{id}").into()
}

pub(crate) fn is_seal_key(key: &str) -> bool {
    key.starts_with(UNEXPORTED_PREFIX)
}
