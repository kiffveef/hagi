use anyhow::{Context, Result};
use colored::*;
use include_dir::{include_dir, Dir};
use std::fmt;
use std::fs;
use std::path::Path;
use std::str::FromStr;

use crate::utils;

/// Embedded template directory
pub static TEMPLATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/templates/.claude");

/// Embedded chat template directory
pub static CHAT_TEMPLATES: Dir = include_dir!("$CARGO_MANIFEST_DIR/templates/.chat");

/// CLAUDE.md filename (used across install, status, sync)
pub const CLAUDE_MD: &str = "CLAUDE.md";

/// TODO.md filename (used across install, sync)
pub const TODO_MD: &str = "TODO.md";

/// Records the hagi version that applied the templates (read by `hagi version-check` and status)
pub const HAGI_VERSION_FILE: &str = "hagi-version";

/// Project MCP config filename (also symlinked as /.mcp.json)
pub const MCP_JSON: &str = "mcp.json";

/// Project settings template; installed as-is in a project and as settings.json globally
pub const SETTINGS_LOCAL_JSON: &str = "settings.local.json";

/// Global settings filename under ~/.claude/
pub const SETTINGS_JSON: &str = "settings.json";

/// Delegation rules ship with the agents they refer to, not with the other instructions
pub const DELEGATION_MD: &str = "instructions/delegation.md";

// ============================================================================
// Category System
// ============================================================================

/// Template categories for selective installation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Instructions,
    Skills,
    Hooks,
    Config,
    Docs,
    Designs,
    Agents,
}

impl Category {
    /// All valid category names
    pub const ALL: &[Category] = &[
        Category::Instructions,
        Category::Skills,
        Category::Hooks,
        Category::Config,
        Category::Docs,
        Category::Designs,
        Category::Agents,
    ];

    /// Category name as string
    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Instructions => "instructions",
            Category::Skills => "skills",
            Category::Hooks => "hooks",
            Category::Config => "config",
            Category::Docs => "docs",
            Category::Designs => "designs",
            Category::Agents => "agents",
        }
    }

    /// Check if a template path belongs to this category
    fn matches_path(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();
        match self {
            Category::Instructions => {
                path_str.starts_with("instructions/") && path_str != DELEGATION_MD
            }
            Category::Skills => path_str.starts_with("skills/"),
            Category::Hooks => path_str.starts_with("hooks/"),
            Category::Config => path_str == MCP_JSON || path_str == SETTINGS_LOCAL_JSON,
            Category::Docs => {
                path_str == CLAUDE_MD || path_str == TODO_MD
            }
            Category::Designs => path_str.starts_with("designs/"),
            Category::Agents => path_str.starts_with("agents/") || path_str == DELEGATION_MD,
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for Category {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        Category::ALL
            .iter()
            .find(|c| c.as_str() == s)
            .copied()
            .ok_or_else(|| {
                let valid: Vec<&str> = Category::ALL.iter().map(|c| c.as_str()).collect();
                anyhow::anyhow!(
                    "Unknown category: '{}'\nValid categories: {}",
                    s,
                    valid.join(", ")
                )
            })
    }
}

/// Filter for selective template installation
#[derive(Debug, Clone, Default)]
pub struct InstallFilter {
    /// Only install these categories (empty = all)
    pub only: Vec<Category>,
    /// Skip these paths (applied on top of `only`)
    pub skip: Vec<String>,
}

impl InstallFilter {
    pub fn new(only: Vec<Category>, skip: Vec<String>) -> Self {
        Self { only, skip }
    }

    /// Whether `--only` was specified
    pub fn has_only(&self) -> bool {
        !self.only.is_empty()
    }

    /// Check if a category is included in the filter
    pub fn includes_category(&self, cat: Category) -> bool {
        if self.only.is_empty() {
            return true;
        }
        self.only.contains(&cat)
    }

    /// Check if a template path should be installed
    fn should_include(&self, path: &Path) -> bool {
        if should_skip(path, &self.skip) {
            return false;
        }

        if self.only.is_empty() {
            return true;
        }

        self.only.iter().any(|cat| cat.matches_path(path))
    }
}

// ============================================================================
// Template Access
// ============================================================================

/// Get a specific template file content
pub fn get_template(filename: &str) -> Result<&'static str> {
    TEMPLATES
        .get_file(filename)
        .and_then(|f| f.contents_utf8())
        .with_context(|| format!("Template not found: {}", filename))
}

// ============================================================================
// Template Copying (with filter)
// ============================================================================

/// Copy templates to target directory with category filter
pub fn copy_all_templates_filtered(target_dir: &Path, dry_run: bool, filter: &InstallFilter) -> Result<()> {
    copy_dir_recursive(&TEMPLATES, target_dir, dry_run, filter)
}

/// Recursively copy directory structure from embedded templates
fn copy_dir_recursive(dir: &Dir, target_base: &Path, dry_run: bool, filter: &InstallFilter) -> Result<()> {
    for entry in dir.entries() {
        match entry {
            include_dir::DirEntry::Dir(sub_dir) => {
                copy_sub_dir(sub_dir, target_base, dry_run, filter)?;
            }
            include_dir::DirEntry::File(file) => {
                copy_file_entry(file, target_base, dry_run, filter)?;
            }
        }
    }
    Ok(())
}


/// Copy a subdirectory entry from embedded templates
fn copy_sub_dir(sub_dir: &Dir, target_base: &Path, dry_run: bool, filter: &InstallFilter) -> Result<()> {
    let relative_path = sub_dir.path();

    if should_skip(relative_path, &filter.skip) {
        let msg = if dry_run { "Would skip directory:" } else { "Skipped directory:" };
        println!("{} {}", msg.yellow(), relative_path.display());
        return Ok(());
    }

    // When --only is active, skip entire directories that don't match any target category
    if filter.has_only() && !dir_has_matching_files(sub_dir, filter) {
        return Ok(());
    }

    let target_subdir = target_base.join(relative_path);
    if dry_run {
        println!("{} {}", "Would create:".yellow(), target_subdir.display());
    } else {
        utils::ensure_dir(&target_subdir)?;
    }

    copy_dir_recursive(sub_dir, target_base, dry_run, filter)
}

/// Check if any file in this directory (recursively) matches the filter
fn dir_has_matching_files(dir: &Dir, filter: &InstallFilter) -> bool {
    for entry in dir.entries() {
        match entry {
            include_dir::DirEntry::File(file) => {
                if filter.should_include(file.path()) {
                    return true;
                }
            }
            include_dir::DirEntry::Dir(sub_dir) => {
                if dir_has_matching_files(sub_dir, filter) {
                    return true;
                }
            }
        }
    }
    false
}

/// Copy a file entry from embedded templates
fn copy_file_entry(file: &include_dir::File, target_base: &Path, dry_run: bool, filter: &InstallFilter) -> Result<()> {
    let relative_path = file.path();

    if !filter.should_include(relative_path) {
        if should_skip(relative_path, &filter.skip) {
            let msg = if dry_run { "Would skip file:" } else { "Skipped file:" };
            println!("{} {}", msg.yellow(), relative_path.display());
        }
        return Ok(());
    }

    let target_file = target_base.join(relative_path);
    let content = file
        .contents_utf8()
        .context("Template file is not valid UTF-8")?;

    // User-owned files are seeded once and never replaced by later installs
    if is_create_only(relative_path) && target_file.exists() {
        println!("{} {}", "Kept existing:".dimmed(), target_file.display());
        return Ok(());
    }

    // JSON configs are merged so keys written by Claude Code or the user survive reinstalls
    if Category::Config.matches_path(relative_path) {
        return merge_config_template(relative_path, &target_file, &[], dry_run);
    }

    if !dry_run {
        utils::backup_file(&target_file)?;
    }
    utils::write_file(&target_file, content, dry_run)
}

/// Merge an embedded JSON template into `target_file` instead of overwriting it
///
/// Used for project configs and for the global settings.json (built from settings.local.json).
/// `omit_keys` are top-level template keys left out of the merge; the target's own values for them are kept.
pub fn merge_config_template(
    template_name: &Path,
    target_file: &Path,
    omit_keys: &[&str],
    dry_run: bool,
) -> Result<()> {
    let content = get_template(&template_name.to_string_lossy())?;
    let mut template: serde_json::Value = serde_json::from_str(content)
        .with_context(|| format!("Failed to parse template JSON: {}", template_name.display()))?;
    if let Some(obj) = template.as_object_mut() {
        for key in omit_keys {
            obj.remove(*key);
        }
    }

    if target_file.exists() {
        let existing = utils::read_json_file(target_file)?;
        keep_existing_server_state(&mut template, &existing);
    }

    if dry_run {
        let action = if target_file.exists() { "Would merge into:" } else { "Would create:" };
        println!("{} {}", action.yellow(), target_file.display());
        return Ok(());
    }

    if let Some(parent) = target_file.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
    }

    utils::merge_json_file(target_file, &template)
}

/// Drop `disabled` from template servers the target already has, so `hagi mcp enable` choices survive
fn keep_existing_server_state(template: &mut serde_json::Value, existing: &serde_json::Value) {
    let Some(existing_servers) = existing.get("mcpServers").and_then(|v| v.as_object()) else {
        return;
    };
    let Some(template_servers) = template.get_mut("mcpServers").and_then(|v| v.as_object_mut()) else {
        return;
    };
    for (name, server) in template_servers.iter_mut() {
        if existing_servers.contains_key(name)
            && let Some(obj) = server.as_object_mut()
        {
            obj.remove("disabled");
        }
    }
}

// ============================================================================
// Retired Items (removed by `install --refresh`)
// ============================================================================

/// Skills hagi used to ship; projects installed before their removal still carry the copies
pub const RETIRED_SKILLS: &[&str] = &["st", "serena"];

/// MCP servers hagi used to ship disabled; an entry the user enabled is theirs and is kept
pub const RETIRED_MCP_SERVERS: &[&str] = &["memory", "serena"];

/// Delete retired skill directories under `claude_dir/skills/` that the filter covers
pub fn remove_retired_skills(claude_dir: &Path, dry_run: bool, filter: &InstallFilter) -> Result<()> {
    for name in RETIRED_SKILLS {
        let relative = Path::new("skills").join(name);
        let dir = claude_dir.join(&relative);
        if !filter.should_include(&relative) || !dir.is_dir() {
            continue;
        }
        if dry_run {
            println!("{} {}", "Would remove:".yellow(), dir.display());
            continue;
        }
        fs::remove_dir_all(&dir)
            .with_context(|| format!("Failed to remove {}", dir.display()))?;
        println!("{} {}", "Removed:".green(), dir.display());
    }
    Ok(())
}

/// Remove retired servers that are still `"disabled": true` from `mcp.json`; untouched if none match
///
/// Must run after the template pass with the same filter. It only acts when that pass merged
/// mcp.json, and the merge backs up any existing file before writing, so that backup already
/// holds the pre-refresh content. A second backup here would rotate it out (`MAX_BACKUPS` = 1).
pub fn prune_retired_mcp_servers(mcp_json: &Path, dry_run: bool, filter: &InstallFilter) -> Result<()> {
    if !filter.should_include(Path::new(MCP_JSON)) || !mcp_json.exists() {
        return Ok(());
    }
    let mut config = utils::read_json_file(mcp_json)?;
    let removed = remove_disabled_servers(&mut config, RETIRED_MCP_SERVERS);
    if removed.is_empty() {
        return Ok(());
    }

    let label = if dry_run { "Would remove:".yellow() } else { "Removed:".green() };
    for name in &removed {
        println!("{} mcpServers.{} from {}", label, name, mcp_json.display());
    }
    if dry_run {
        return Ok(());
    }
    utils::write_json_file(mcp_json, &config)
}

/// Drop `names` from `mcpServers` when they are disabled; returns the names removed
fn remove_disabled_servers(config: &mut serde_json::Value, names: &[&str]) -> Vec<String> {
    let Some(servers) = config.get_mut("mcpServers").and_then(|v| v.as_object_mut()) else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for name in names {
        let disabled = servers
            .get(*name)
            .and_then(|s| s.get("disabled"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        if disabled {
            servers.remove(*name);
            removed.push((*name).to_string());
        }
    }
    removed
}

/// Check if a template is created only when missing (never overwritten)
fn is_create_only(path: &Path) -> bool {
    path == Path::new(TODO_MD)
}

/// Check if a path should be skipped based on skip_paths
fn should_skip(path: &Path, skip_paths: &[String]) -> bool {
    for skip in skip_paths {
        let skip_path = Path::new(skip);

        // Match exact file name or directory name
        if path == skip_path {
            return true;
        }

        // Match if path starts with skip_path (directory prefix)
        if path.starts_with(skip_path) {
            return true;
        }

        // Match file name only (for convenience)
        if let Some(file_name) = path.file_name()
            && file_name.to_string_lossy() == skip.as_str()
        {
            return true;
        }
    }
    false
}

// ============================================================================
// CLAUDE.md Update (preserve project section)
// ============================================================================

const PROJECT_START: &str = "<!-- hagi:project:start -->";
const PROJECT_END: &str = "<!-- hagi:project:end -->";

/// Extract project section with byte range from CLAUDE.md
fn extract_project_section(content: &str) -> Option<(usize, usize, &str)> {
    let start = content.find(PROJECT_START)?;
    let end = content.find(PROJECT_END)?;
    if start < end {
        let end_pos = end + PROJECT_END.len();
        Some((start, end_pos, &content[start..end_pos]))
    } else {
        None
    }
}

/// Update CLAUDE.md: preserve project section, replace everything else from template
///
/// Returns true if updated, false if no markers found.
pub fn update_claude_md(claude_md_path: &Path, dry_run: bool) -> Result<bool> {
    let template = get_template(CLAUDE_MD)?;

    if !claude_md_path.exists() {
        utils::write_file(claude_md_path, template, dry_run)?;
        return Ok(true);
    }

    let existing = fs::read_to_string(claude_md_path)
        .with_context(|| format!("Failed to read {}", claude_md_path.display()))?;

    // Extract project section from existing file
    let project_section = match extract_project_section(&existing) {
        Some((_, _, section)) => section.to_string(),
        None => {
            println!(
                "{} CLAUDE.md has no project section markers. Skipping update.",
                "⚠".yellow()
            );
            return Ok(false);
        }
    };

    // Replace project section placeholder in template with existing project content
    let new_content = match extract_project_section(template) {
        Some((start, end, _)) => {
            format!("{}{}{}", &template[..start], project_section, &template[end..])
        }
        None => return Ok(false),
    };

    if existing == new_content {
        println!("{} CLAUDE.md already up to date", "✓".green());
        return Ok(true);
    }

    if dry_run {
        println!("{} CLAUDE.md (preserving project section)", "Would update:".yellow());
        return Ok(true);
    }

    utils::backup_file(claude_md_path)?;
    utils::write_file(claude_md_path, &new_content, false)?;
    println!("{} CLAUDE.md (project section preserved)", "Updated:".green());
    Ok(true)
}

// ============================================================================
// Chat Templates (unchanged)
// ============================================================================

/// Copy chat templates to target directory
pub fn copy_chat_templates(target_dir: &Path, dry_run: bool) -> Result<()> {
    let filter = InstallFilter::default();
    copy_dir_recursive(&CHAT_TEMPLATES, target_dir, dry_run, &filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy_todo_template(dir: &Path) {
        let file = TEMPLATES.get_file(TODO_MD).expect("TODO.md template missing");
        copy_file_entry(file, dir, false, &InstallFilter::default()).unwrap();
    }

    #[test]
    fn test_existing_todo_md_is_kept() {
        let dir = std::env::temp_dir().join(format!("hagi-test-keep-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let todo = dir.join(TODO_MD);
        fs::write(&todo, "user tasks").unwrap();

        copy_todo_template(&dir);

        assert_eq!(fs::read_to_string(&todo).unwrap(), "user tasks");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_missing_todo_md_is_created() {
        let dir = std::env::temp_dir().join(format!("hagi-test-new-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        copy_todo_template(&dir);

        assert!(dir.join(TODO_MD).exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    fn copy_config_template(dir: &Path, name: &str) -> serde_json::Value {
        let file = TEMPLATES.get_file(name).expect("config template missing");
        copy_file_entry(file, dir, false, &InstallFilter::default()).unwrap();
        utils::read_json_file(&dir.join(name)).unwrap()
    }

    #[test]
    fn test_settings_merge_keeps_user_keys_and_replaces_lists() {
        let dir = std::env::temp_dir().join(format!("hagi-test-settings-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(SETTINGS_LOCAL_JSON),
            r#"{"enabledMcpjsonServers":["context7"],"permissions":{"allow":["Bash(old:*)"]}}"#,
        )
        .unwrap();

        let merged = copy_config_template(&dir, SETTINGS_LOCAL_JSON);

        assert_eq!(merged["enabledMcpjsonServers"][0], "context7");
        assert!(merged["attribution"].is_object());
        let allow = merged["permissions"]["allow"].as_array().unwrap();
        assert!(!allow.iter().any(|r| r == "Bash(old:*)"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_settings_merge_omits_keys_and_keeps_existing_ones() {
        let dir = std::env::temp_dir().join(format!("hagi-test-omit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join(SETTINGS_JSON);
        fs::write(&target, r#"{"hooks":{"Stop":[]}}"#).unwrap();

        merge_config_template(Path::new(SETTINGS_LOCAL_JSON), &target, &["hooks"], false).unwrap();

        let merged = utils::read_json_file(&target).unwrap();
        assert!(merged["permissions"]["allow"].is_array());
        assert!(merged["hooks"]["Stop"].is_array());
        assert!(merged["hooks"].get("PreToolUse").is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_mcp_merge_keeps_enabled_state_of_existing_servers() {
        // Fixture servers, not the shipped template, so the test survives template changes
        let mut template = serde_json::json!({
            "mcpServers": {
                "enabled": {"disabled": true, "command": "npx"},
                "absent": {"disabled": true, "command": "npx"}
            }
        });
        let existing = serde_json::json!({"mcpServers": {"enabled": {"command": "npx"}}});

        keep_existing_server_state(&mut template, &existing);

        assert!(template["mcpServers"]["enabled"].get("disabled").is_none());
        assert_eq!(template["mcpServers"]["absent"]["disabled"], true);
    }

    #[test]
    fn test_mcp_merge_keeps_user_servers() {
        let dir = std::env::temp_dir().join(format!("hagi-test-mcp-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(MCP_JSON),
            r#"{"mcpServers":{"custom":{"command":"npx","args":[]}}}"#,
        )
        .unwrap();

        let merged = copy_config_template(&dir, MCP_JSON);

        assert!(merged["mcpServers"]["custom"].is_object());
        assert!(merged["mcpServers"]["context7"].is_object());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_retired_mcp_server_removed_only_when_disabled() {
        let mut config = serde_json::json!({
            "mcpServers": {
                "memory": {"disabled": true, "command": "npx"},
                "serena": {"disabled": false, "command": "uvx"},
                "custom": {"disabled": true, "command": "npx"}
            },
            "other": 1
        });

        let removed = remove_disabled_servers(&mut config, &["memory", "serena"]);

        assert_eq!(removed, vec!["memory".to_string()]);
        assert!(config["mcpServers"].get("memory").is_none());
        assert!(config["mcpServers"]["serena"].is_object());
        assert!(config["mcpServers"]["custom"].is_object());
        assert_eq!(config["other"], 1);
    }

    #[test]
    fn test_retired_mcp_server_without_disabled_is_kept() {
        let mut config = serde_json::json!({"mcpServers": {"memory": {"command": "npx"}}});

        let removed = remove_disabled_servers(&mut config, &["memory"]);

        assert_eq!(removed, Vec::<String>::new());
        assert!(config["mcpServers"]["memory"].is_object());
    }

    #[test]
    fn test_prune_retired_mcp_servers_leaves_file_alone_when_absent() {
        let dir = std::env::temp_dir().join(format!("hagi-test-prune-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join(MCP_JSON);
        let original = r#"{"mcpServers":{"context7":{"command":"npx"}}}"#;
        fs::write(&target, original).unwrap();

        prune_retired_mcp_servers(&target, false, &InstallFilter::default()).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), original);
        let backups = fs::read_dir(&dir).unwrap().count();
        assert_eq!(backups, 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_prune_retired_mcp_servers_rewrites_file() {
        let dir = std::env::temp_dir().join(format!("hagi-test-prune-rw-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join(MCP_JSON);
        fs::write(
            &target,
            r#"{"mcpServers":{"serena":{"disabled":true},"context7":{"command":"npx"}}}"#,
        )
        .unwrap();

        prune_retired_mcp_servers(&target, false, &InstallFilter::default()).unwrap();

        let pruned = utils::read_json_file(&target).unwrap();
        assert!(pruned["mcpServers"].get("serena").is_none());
        assert!(pruned["mcpServers"]["context7"].is_object());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_refresh_merge_and_prune_keep_pre_refresh_backup() {
        let dir = std::env::temp_dir().join(format!("hagi-test-prune-bk-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join(MCP_JSON);
        let original = r#"{"mcpServers":{"memory":{"disabled":true,"command":"npx"}}}"#;
        fs::write(&target, original).unwrap();
        let filter = InstallFilter::default();

        // Same order as refresh_project: template merge, then prune
        copy_config_template(&dir, MCP_JSON);
        prune_retired_mcp_servers(&target, false, &filter).unwrap();

        assert!(utils::read_json_file(&target).unwrap()["mcpServers"].get("memory").is_none());
        let backups: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p != &target)
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read_to_string(&backups[0]).unwrap(), original);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_prune_retired_mcp_servers_honours_filter() {
        let dir = std::env::temp_dir().join(format!("hagi-test-prune-skip-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join(MCP_JSON);
        let original = r#"{"mcpServers":{"memory":{"disabled":true}}}"#;
        fs::write(&target, original).unwrap();

        let skip = InstallFilter::new(Vec::new(), vec![MCP_JSON.to_string()]);
        prune_retired_mcp_servers(&target, false, &skip).unwrap();
        let only_skills = InstallFilter::new(vec![Category::Skills], Vec::new());
        prune_retired_mcp_servers(&target, false, &only_skills).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), original);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_remove_retired_skills() {
        let dir = std::env::temp_dir().join(format!("hagi-test-skills-{}", std::process::id()));
        let skills = dir.join("skills");
        fs::create_dir_all(skills.join("st")).unwrap();
        fs::write(skills.join("st").join("SKILL.md"), "old").unwrap();
        fs::create_dir_all(skills.join("design")).unwrap();
        let filter = InstallFilter::default();

        remove_retired_skills(&dir, true, &filter).unwrap();
        assert!(skills.join("st").exists());

        let skip = InstallFilter::new(Vec::new(), vec!["skills".to_string()]);
        remove_retired_skills(&dir, false, &skip).unwrap();
        let only_config = InstallFilter::new(vec![Category::Config], Vec::new());
        remove_retired_skills(&dir, false, &only_config).unwrap();
        assert!(skills.join("st").exists());

        remove_retired_skills(&dir, false, &filter).unwrap();
        assert!(!skills.join("st").exists());
        assert!(skills.join("design").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn test_every_category_name_parses() {
        for cat in Category::ALL {
            assert_eq!(cat.as_str().parse::<Category>().unwrap(), *cat);
        }
    }

    #[test]
    fn test_every_template_path_has_a_category() {
        let mut stack = vec![&TEMPLATES];
        while let Some(dir) = stack.pop() {
            for entry in dir.entries() {
                match entry {
                    include_dir::DirEntry::Dir(sub) => stack.push(sub),
                    include_dir::DirEntry::File(file) => {
                        let path = file.path();
                        assert!(
                            Category::ALL.iter().any(|c| c.matches_path(path)),
                            "template has no category: {}",
                            path.display()
                        );
                    }
                }
            }
        }
    }
}
