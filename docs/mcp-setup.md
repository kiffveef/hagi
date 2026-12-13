# MCP導入ガイド

hagiが管理するMCPサーバーの設定・活用方法。

---

## MCPサーバー一覧

| MCP | 用途 | 実行方法 | デフォルト |
|-----|------|----------|-----------|
| context7 | 公式ドキュメント検索 | npx | ✅ 有効 |

Web検索は組み込みWebSearch/WebFetch、Git操作はBash経由のgitコマンド、
長期記憶は組み込みauto memoryを使用する(専用MCPは不要)。
Serenaなど他のサーバーが必要な場合は、`claude mcp add`で自分で追加する。

**前提条件:** Node.js v18以降が必要。

---

## セットアップ

```bash
# プロジェクトに.claude/mcp.jsonを配置
hagi install

# 有効化/無効化
hagi mcp enable context7
hagi mcp disable context7

# 状態確認
hagi mcp list
```

変更後はClaude Codeの再起動が必要。

---

## 各MCPサーバーの詳細

### context7

API keyなしで基本機能が使える。制限緩和にはAPI keyを設定する。

```json
"context7": {
  "env": {
    "CONTEXT7_API_KEY": "your_api_key_here"
  }
}
```

---

## 手動編集

`.claude/mcp.json`を直接編集しても良い。`.mcp.json`はシンボリックリンクなので同一ファイル。

```json
{
  "mcpServers": {
    "context7": {
      "disabled": false
    }
  }
}
```

問題が発生した場合は[トラブルシューティング](./troubleshooting.md#mcp関連の問題)を参照。
