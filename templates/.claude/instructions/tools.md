# Preferred Tools

Never write or edit files through Bash: no Python or other scripts, no heredoc or `cat > file` writes, no `sed -i`. Several edits go as parallel Edit calls in one message.
Deleting files is the user's step: never work around the denied `rm`. Leave temporary files in place; when a file must go, give the exact command for the user to run: `! rm <path>`.
