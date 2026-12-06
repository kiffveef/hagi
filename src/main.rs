use anyhow::{bail, Result};
use clap::{Parser, Subcommand};

mod commands;
mod templates;
mod utils;

#[derive(Parser)]
#[command(name = "hagi")]
#[command(about = "Claude Code setup tool for Rust/Shell environments", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Install hagi configuration (global or project-specific)
    Install {
        /// Install global configuration to ~/.claude/
        #[arg(short, long)]
        global: bool,

        /// Install chat mode configuration to ~/.chat/
        #[arg(long)]
        chat: bool,

        /// Dry run mode (show what would be done without making changes)
        #[arg(long)]
        dry_run: bool,

        /// Skip specific files/directories or special values: "git" (skip git init)
        #[arg(long = "skip", value_name = "PATH", num_args = 1..)]
        skip: Vec<String>,

        /// Install only specific categories (instructions, skills, hooks, config, docs, designs, agents)
        #[arg(long = "only", value_name = "CATEGORY", num_args = 1..)]
        only: Vec<String>,

        /// Re-apply all hagi-managed files to an already set up project (templates + git hooks)
        #[arg(long)]
        refresh: bool,
    },

    /// Uninstall hagi configuration
    Uninstall {
        /// Uninstall global configuration
        #[arg(short, long)]
        global: bool,

        /// Skip confirmation prompt
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// Show installation status
    Status,

    /// Update hagi itself to the latest release
    Update,

    /// `SessionStart` hook backend: warn when .claude/ was set up by a different hagi minor version or `TODO.md` is oversized or still has checkboxes
    #[command(hide = true)]
    VersionCheck,

    /// MCP server management commands
    Mcp {
        #[command(subcommand)]
        command: McpCommands,
    },

    /// Configuration management commands
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },

    /// Sync .claude directory across machines
    Sync {
        #[command(subcommand)]
        command: SyncCommands,
    },
}

#[derive(Subcommand)]
enum McpCommands {
    /// List installed MCP servers
    List,
    /// Show MCP server information
    Info { name: String },
    /// Enable MCP server(s)
    Enable {
        /// MCP server name(s) to enable
        names: Vec<String>,
        /// Enable in global configuration (~/.claude/mcp.json)
        #[arg(short, long)]
        global: bool,
    },
    /// Disable MCP server(s)
    Disable {
        /// MCP server name(s) to disable
        names: Vec<String>,
        /// Disable in global configuration (~/.claude/mcp.json)
        #[arg(short, long)]
        global: bool,
    },
}

#[derive(Subcommand)]
enum ConfigCommands {
    /// Show configuration
    Show {
        /// Configuration type: mcp, global, or hook
        #[arg(value_name = "TYPE")]
        config_type: String,
    },
    /// Edit configuration
    Edit {
        /// Configuration type: mcp, global, or hook
        #[arg(value_name = "TYPE")]
        config_type: String,
    },
    /// Validate configuration
    Validate {
        /// Configuration type: mcp, global, or hook
        #[arg(value_name = "TYPE")]
        config_type: String,
    },
}

#[derive(Subcommand)]
enum SyncCommands {
    /// Initialize .claude sync with a private Git repository
    Init {
        /// Remote repository URL (e.g., git@github.com:user/repo-claude.git)
        /// If not provided, will attempt to create repository using gh CLI
        remote_url: Option<String>,
        /// Commit message for the initial commit
        #[arg(short, long)]
        message: Option<String>,
    },
    /// Pull latest .claude changes from remote
    Pull,
    /// Push .claude changes to remote
    Push {
        /// Commit message
        #[arg(short, long)]
        message: Option<String>,
    },
    /// Show .claude sync status
    Status,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Install { global, chat, dry_run, skip, only, refresh } => {
            if !only.is_empty() && (global || chat) {
                bail!("--only cannot be used with --global or --chat");
            }
            if refresh && (global || chat || !only.is_empty()) {
                bail!("--refresh cannot be used with --global, --chat or --only");
            }

            // Validate and parse category names
            let categories = commands::install::parse_categories(&only)?;

            if global {
                commands::install::install_global(dry_run)?;
            } else if chat {
                commands::install::install_chat(dry_run)?;
            } else if refresh {
                let filter = templates::InstallFilter::new(Vec::new(), skip);
                commands::install::refresh_project(dry_run, &filter)?;
            } else {
                let filter = templates::InstallFilter::new(categories, skip);
                commands::install::install_project(dry_run, &filter)?;
            }
        }
        Commands::Uninstall { global, yes } => {
            if global {
                commands::uninstall::uninstall_global(yes)?;
            } else {
                commands::uninstall::uninstall_project(yes)?;
            }
        }
        Commands::Status => {
            commands::status::status()?;
        }
        Commands::Update => {
            commands::update::update()?;
        }
        Commands::VersionCheck => {
            commands::version_check::version_check()?;
        }
        Commands::Mcp { command } => match command {
            McpCommands::List => {
                commands::mcp::list()?;
            }
            McpCommands::Info { name } => {
                commands::mcp::info(&name)?;
            }
            McpCommands::Enable { names, global } => {
                commands::mcp::enable_multiple(&names, global)?;
            }
            McpCommands::Disable { names, global } => {
                commands::mcp::disable_multiple(&names, global)?;
            }
        },
        Commands::Config { command } => match command {
            ConfigCommands::Show { config_type } => {
                commands::config::show(&config_type)?;
            }
            ConfigCommands::Edit { config_type } => {
                commands::config::edit(&config_type)?;
            }
            ConfigCommands::Validate { config_type } => {
                commands::config::validate(&config_type)?;
            }
        },
        Commands::Sync { command } => match command {
            SyncCommands::Init { remote_url, message } => {
                commands::sync::sync_init(remote_url.as_deref(), message.as_deref())?;
            }
            SyncCommands::Pull => {
                commands::sync::sync_pull()?;
            }
            SyncCommands::Push { message } => {
                commands::sync::sync_push(message.as_deref())?;
            }
            SyncCommands::Status => {
                commands::sync::sync_status()?;
            }
        },
    }

    Ok(())
}
