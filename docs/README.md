# sii ドキュメント一覧

`sii` は Rust で書かれた `git worktree` 操作用の小さな CLI ツール。ソースコードは
`src/main.rs` 一枚のみで完結している（122行程度）。

## ドキュメント構成

- [overview.md](./overview.md) — プロジェクト全体の概要、目的、技術スタック
- [architecture.md](./architecture.md) — コード構造・関数ごとの役割の詳細解析
- [commands.md](./commands.md) — サブコマンド（list / add / remove / new）の仕様と動作
- [dependencies.md](./dependencies.md) — 依存クレート（clap, owo-colors）の役割
- [history.md](./history.md) — git ログから見る開発の経緯

## 一言でいうと

`sii` は`git worktree` コマンドの薄いラッパー CLI。ブランチ名から自動的に `worktrees/<ブランチ名>` という
ディレクトリ名を組み立てることで、`git worktree add/remove` を打つ際の定型的な手間を省略する。
