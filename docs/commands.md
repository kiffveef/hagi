# コマンドリファレンス

---

## install

設定ファイルとテンプレートをインストールする。

### グローバルセットアップ

```bash
hagi install --global
hagi install -g
```

`~/.claude/settings.json`にパーミッション設定を配置する。hooks設定は配置しない(hookスクリプトはhagiを導入したプロジェクトにしか無いため)。既存のhooks設定はそのまま残る。依存関係(Node.js、uv、jq)を自動チェックし、不足時は警告を表示する。インストール処理は継続される。

| ツール | 必要なMCP | インストール |
|--------|-----------|-------------|
| Node.js | context7、memory | `curl -fsSL https://deb.nodesource.com/setup_18.x \| sudo -E bash -` |
| uv | serena | `curl -LsSf https://astral.sh/uv/install.sh \| sh` |
| jq | .claude/ git保護 | `sudo apt install jq` |

### プロジェクトセットアップ

```bash
cd /path/to/project
hagi install
```

**配置されるファイル:**
- `.claude/CLAUDE.md`, `instructions/`, `skills/`, `agents/` - テンプレート(委譲ルール `instructions/delegation.md` を含む)
- `.claude/mcp.json` - MCP設定
- `.claude/settings.local.json` - パーミッション設定
- `.mcp.json` → `.claude/mcp.json` (シンボリックリンク)
- `.gitignore` 更新(`/.claude/`, `/.serena/`)
- Git hooks(`pre-commit`, `commit-msg`)

非gitリポジトリの場合、自動的に`git init`を実行する。

### チャットモードセットアップ

```bash
hagi install --chat
```

`~/.chat/.claude/`に軽量設定を配置する(記憶は組み込みauto memoryを使用)。

### オプション

| オプション | 説明 |
|-----------|------|
| `--global`, `-g` | グローバルセットアップ |
| `--chat` | チャットモードセットアップ |
| `--dry-run` | 変更内容の確認のみ |
| `--only <CATEGORY>` | 指定カテゴリのみインストール(複数指定可) |
| `--refresh` | 導入済みプロジェクトでhagi管理ファイルを一括再適用 |
| `--skip <PATH>` | 指定ファイル/ディレクトリをスキップ(複数指定可) |

**`--refresh`(hagi更新後の追従):**

```bash
hagi install --refresh
```

全カテゴリのテンプレートとgit hooks(`pre-commit`, `commit-msg`)を再適用する。`--only`で何を指定するか考えずに、hagi更新のたびにこれだけ実行すればよい。
プロジェクト側の追記は失われない。JSON設定はマージし、CLAUDE.mdは管理セクションのみ更新し、TODO.mdは既存を維持する。
git初期化・`.gitignore`・`.mcp.json`シンボリックリンクは行わない(未導入のプロジェクトでは`hagi install`を使う)。`--global`/`--chat`/`--only`との併用不可。

フルインストールと`--refresh`は適用時のhagiバージョンを`.claude/hagi-version`に記録する(`--only`では更新しない)。
配布されるSessionStart hook(`hooks/check-hagi-version.sh`)は、セッション開始時に`hagi version-check`(隠しサブコマンド)を呼ぶ。この値と現在の`hagi`のマイナーバージョンを比較し、差があれば警告を表示する。hagiの方が新しければ`hagi install --refresh`を、記録の方が新しければ`hagi update`を促す。`hagi`が見つからない場合は何もしない。`hagi status`でも同じ比較結果を確認できる。
同じhookで`.claude/TODO.md`も確認する。全体が5,000文字を超える、1行が400文字を超える、チェックボックス(`- [ ]`/`- [x]`)が残っている、のいずれかに当てはまると、notesへの移動やチェックボックスの撤去を促す通知をモデルとユーザーに表示する。

注意点:
- `settings.local.json`の`hooks`配下の配列(`PreToolUse`、`SessionStart`)はテンプレートで置換される。プロジェクト独自のhookは別のイベント名か`~/.claude/settings.json`に置く
- hookスクリプトは`hooks`カテゴリ、その登録は`config`カテゴリに属する。`--only`で片方だけ入れるとセッション開始時にスクリプト不在のエラーが出るので、両方まとめて入れる`--refresh`を使う

**`--only`のカテゴリ:**

| カテゴリ | 対象 |
|---------|------|
| `instructions` | `instructions/`(`delegation.md` を除く)+ CLAUDE.md更新(プロジェクトセクション保持) |
| `skills` | `skills/` |
| `hooks` | `hooks/` |
| `config` | `mcp.json`, `settings.local.json`(既存ファイルへマージ。追加キーとMCPサーバーの有効状態は保持、配列はテンプレートで置換) |
| `docs` | CLAUDE.md更新(プロジェクトセクション保持), `TODO.md`(未作成時のみ) |
| `designs` | `designs/` |
| `agents` | `agents/`(サブエージェント定義: implementer/researcher/reviewer/writer)+ `instructions/delegation.md` + CLAUDE.md更新(プロジェクトセクション保持) |

`--only`使用時はテンプレートコピーのみ実行し、git初期化・hooks設置等のセットアップステップはスキップされる。`--global`/`--chat`との併用不可。

`instructions`、`docs`、`agents`指定時、CLAUDE.mdはテンプレートから再生成されるが、`<!-- hagi:project:start/end -->`マーカーで囲まれたプロジェクト固有セクションは保持される。

```bash
# instructionsのみ更新
hagi install --only instructions

# 複数カテゴリを同時に更新
hagi install --only instructions skills

# --skipとの併用(カテゴリ内で更に絞り込み)
hagi install --only instructions --skip instructions/simplicity.md
```

**`--skip`の指定方法:**

| 指定 | 効果 |
|------|------|
| `CLAUDE.md` | `.claude/CLAUDE.md`をスキップ |
| `instructions` | `.claude/instructions/`全体をスキップ |
| `instructions/git-workflow.md` | 特定ファイルのみスキップ |
| `git` | git自動初期化をスキップ |

```bash
# カスタマイズ済みファイルを保持しつつ更新
hagi install --skip CLAUDE.md --skip instructions
```

### CLAUDE.mdの更新方式

`hagi install`実行時、CLAUDE.mdはテンプレートから再生成されるが、`<!-- hagi:project:start/end -->`マーカーで囲まれたプロジェクト固有セクションはそのまま保持される。CLAUDE.md自体が存在しない場合はテンプレートから新規作成する。マーカーがない場合は警告を表示しスキップする。

---

## uninstall

設定を削除する。

```bash
hagi uninstall           # プロジェクト設定(.claude/全体)
hagi uninstall --global  # グローバル設定(~/.claude/settings.json)
```

| オプション | 説明 |
|-----------|------|
| `--global`, `-g` | グローバル設定を削除 |
| `-y`, `--yes` | 確認プロンプトをスキップ |

---

## status

インストール状態を確認する。

```bash
hagi status
```

グローバル設定、プロジェクト設定、MCP設定、テンプレートの状態を表示する。

---

## update

hagiを最新版に更新する。

```bash
hagi update
```

GitHubから最新版を取得し`cargo install --force`で上書きする。

---

## mcp

MCPサーバーを管理する。プロジェクトごとの`.claude/mcp.json`を操作する。

### list

```bash
hagi mcp list
```

### info

```bash
hagi mcp info <SERVER_NAME>
```

### enable / disable

```bash
hagi mcp enable <SERVER_NAME> [SERVER_NAME...]
hagi mcp disable <SERVER_NAME> [SERVER_NAME...]
```

複数サーバーを同時に指定可能。存在しないサーバー名はエラーとなるが、他のサーバーは正常に処理される。変更後はClaude Codeの再起動が必要。

```bash
# 例
hagi mcp enable serena memory
hagi mcp disable serena
```

---

## config

設定ファイルを管理する。

### show

```bash
hagi config show <TYPE>   # mcp | global
```

| TYPE | 対象ファイル |
|------|-------------|
| `mcp` | プロジェクトの`.claude/mcp.json` |
| `global` | `~/.claude/settings.json` |

### validate

```bash
hagi config validate <TYPE>
```

JSON構文チェックを実行する。

### edit

```bash
hagi config edit <TYPE>
```

`$EDITOR`(未設定時はvim)で設定ファイルを開く。編集後は`hagi config validate`で構文チェックを推奨。

---

## sync

複数マシン間で`.claude`ディレクトリを同期する。プライベートGitリポジトリを使用。

### init

```bash
hagi sync init [-m <MESSAGE>]              # gh CLIで自動セットアップ
hagi sync init <REMOTE_URL> [-m <MESSAGE>] # 手動指定
```

`gh`コマンドがある場合、`<project>-claude`リポジトリを自動作成する。ない場合はリモートURLを手動指定する。
`-m`で初回コミットのメッセージを指定できる(省略時は`🌱 first: Initial .claude config`)。
リモートが空の場合はcloneのみ行い、初回コミットは`hagi sync push -m <MESSAGE>`で作成する。

### pull / push

```bash
hagi sync pull
hagi sync push [-m <MESSAGE>]
```

`pull`は`git pull --rebase`で取得。`push`は変更をステージング・コミット・pushする。

### status

```bash
hagi sync status
```

`.claude`のgit状態を表示する。

### ワークフロー

```bash
# 作業開始前
hagi sync pull

# 作業終了時
hagi sync push -m "Update TODO"
```

別マシンでの初回セットアップ:

```bash
git clone git@github.com:yourname/myproject.git && cd myproject
hagi sync init git@github.com:yourname/myproject-claude.git
```
