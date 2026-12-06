use anyhow::{Context, Result};
use std::env;
use std::path::{Path, PathBuf};

use crate::templates;
use crate::utils::{self, VersionCheck};

/// Backend of the `SessionStart` hook: emit one hook payload for a hagi version mismatch and an untidy `TODO.md`
///
/// Prints nothing when there is nothing to act on, so a missing or odd `hagi-version` or `TODO.md` never disturbs a session.
/// Both checks share one payload because a hook's stdout is parsed as a single JSON object.
pub fn version_check() -> Result<()> {
    // Claude Code sets CLAUDE_PROJECT_DIR for hooks; fall back to cwd for manual runs
    let project_dir = match env::var_os("CLAUDE_PROJECT_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => env::current_dir().context("Failed to get current directory")?,
    };
    let claude_dir = project_dir.join(utils::CLAUDE_DIR_NAME);

    let mut system_messages = Vec::new();
    let mut contexts = Vec::new();
    if let Some((message, context)) = version_notice(&claude_dir) {
        system_messages.push(message);
        contexts.push(context);
    }
    if let Ok(todo) = std::fs::read_to_string(claude_dir.join(templates::TODO_MD))
        && let Some(notice) = utils::todo_notice(&todo)
    {
        system_messages.push(notice.summary);
        contexts.push(notice.context);
    }
    if contexts.is_empty() {
        return Ok(());
    }

    let mut payload = serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "SessionStart",
            "additionalContext": contexts.join("\n"),
        },
    });
    payload["systemMessage"] = system_messages.join("\n").into();
    println!("{payload}");
    Ok(())
}

/// (message for the user, context for the model) when .claude/ and this binary differ in minor version
fn version_notice(claude_dir: &Path) -> Option<(String, String)> {
    let recorded = std::fs::read_to_string(claude_dir.join(templates::HAGI_VERSION_FILE)).ok()?;
    let recorded = recorded.trim();
    let current = env!("CARGO_PKG_VERSION");

    let check = utils::check_version(recorded, current);
    let fix = check.fix()?;
    let verb = match check {
        VersionCheck::TemplatesBehind => "追従",
        _ => "更新",
    };

    Some((
        format!(
            "⚠ .claude/ は hagi {recorded} で配置されましたが、現在の hagi は {current} です。{fix} で{verb}できます。"
        ),
        format!(
            ".claude/ was set up by hagi {recorded} but hagi {current} is installed. Suggest running '{fix}' before other work."
        ),
    ))
}
