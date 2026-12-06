# Preferred Tools

File operations: use Read/Edit/Write/Grep/Glob tools. Never read, write, search or edit files through Bash: no Python or other scripts, no heredoc or `cat > file` writes, no `sed -i`. Several edits go as parallel Edit calls in one message.
Bash only for: system commands, package managers, git, build tools.
Deleting files is the user's step: never work around the denied `rm`. Leave temporary files in place; when a file must go, give the exact command for the user to run: `! rm <path>`.
