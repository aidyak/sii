# 概要

## プロジェクト名
`sii`

## Cargo.toml の記述
```toml
[package]
name = "sii"
version = "0.1.0"
edition = "2024"

[dependencies]
clap = { version = "4.6.1", features = ["derive"] }
owo-colors = "4.3.0"
```

## 目的
`src/main.rs` の `#[command(about = "A tiny git worktree helper", long_about = None)]` という
記述が示す通り、本プロジェクトは **git worktree を扱うための小さなヘルパー CLI** である。

`git worktree` は、同じリポジトリに対して複数の作業ディレクトリ（ブランチごとの物理ディレクトリ）を
同時に持てるようにする git の機能。通常は以下のように、パスとブランチ名を毎回自分で指定して
使う必要がある。

```sh
git worktree add worktrees/feature-foo -b feature/foo
git worktree remove worktrees/feature-foo
```

`sii` は、ブランチ名から worktree の配置先ディレクトリ名を自動的に組み立てる（UTF-8 バイト列を16進表現にして
メインのリポジトリの隣の `<repo名>-worktrees/` 以下に配置する）ことで、この定型作業を簡略化する。

## 技術スタック
- **言語**: Rust（edition 2024）
- **CLIパーサー**: [clap](https://docs.rs/clap/) v4.6.1（`derive` フィーチャーを使用）
- **ターミナル装飾**: [owo-colors](https://docs.rs/owo-colors/) v4.3.0（出力に色付け）
- **実行方式**: 内部で `git` コマンドをサブプロセスとして呼び出すラッパー実装（git のライブラリ実装、
  例えば `git2` などは使用していない）

## 全体構成
```
.
├── Cargo.toml       # パッケージ定義・依存クレート定義
├── Cargo.lock       # 依存関係のロックファイル
├── src/
│   └── main.rs      # 全実装（エントリポイント、CLI定義、各サブコマンドの処理）
└── target/          # ビルド出力（gitignore 対象）
```

ソースファイルは `src/main.rs` の1ファイルのみで、モジュール分割は行われていない。
コード量・機能ともに小規模であるため、個人の開発ワークフローを補助するための
ローカルツールとして作られたものと推測される。
