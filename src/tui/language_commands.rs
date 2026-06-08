use crate::language_core::language_world_from_json_text;

use super::app::AppState;
use super::language_bridge::LanguageDialogBridge;

const IMPORT_LANGUAGE_COMMAND: &str = "/import-language";
const DEFAULT_LANGUAGE_DATASET: &str = "language-grounding.jsonl";

pub fn apply_language_command(app: &mut AppState, text: &str) -> bool {
    parse_import_language(text).is_some_and(|path| {
        import_language_dataset(app, path);
        true
    })
}

fn import_language_dataset(app: &mut AppState, path_arg: Option<&str>) {
    let path = path_arg
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| app.workspace.language_dataset(DEFAULT_LANGUAGE_DATASET));
    match std::fs::read_to_string(&path)
        .map_err(|error| error.to_string())
        .and_then(|text| language_world_from_json_text(&text).map_err(|error| error.to_string()))
    {
        Ok(world) => install_language_world(app, world, &path),
        Err(error) => app.trace.push(format!(
            "language import failed from {}: {error}",
            path.display()
        )),
    }
}

fn install_language_world(
    app: &mut AppState,
    world: crate::language_core::LanguageGroundingWorld,
    path: &std::path::Path,
) {
    let train = world.train_items().len();
    let holdout = world.holdout_items().len();
    app.language_dialog = LanguageDialogBridge::train_from_world(&world, 5);
    app.trace.push(format!(
        "language dataset imported from {} train={} holdout={} rows={}",
        path.display(),
        train,
        holdout,
        app.language_dialog.learned_rows()
    ));
    app.chat.push(format!(
        "language grounding dataset loaded: {train} train / {holdout} holdout"
    ));
}

fn parse_import_language(text: &str) -> Option<Option<&str>> {
    text.strip_prefix(IMPORT_LANGUAGE_COMMAND)
        .filter(|rest| rest.is_empty() || rest.starts_with(' '))
        .map(str::trim)
        .map(|rest| (!rest.is_empty()).then_some(rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_language_command_accepts_optional_path() {
        assert_eq!(parse_import_language("/import-language"), Some(None));
        assert_eq!(
            parse_import_language("/import-language data.jsonl"),
            Some(Some("data.jsonl"))
        );
        assert_eq!(parse_import_language("/import-languagex"), None);
    }
}
