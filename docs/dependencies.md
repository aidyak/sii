# 依存クレート解析

## clap (v4.6.1, feature: derive)

[clap](https://docs.rs/clap/) は Rust で最も広く使われているコマンドライン引数パーサー。

本プロジェクトでは `derive` フィーチャーを使い、構造体・enum に `#[derive(Parser)]` /
`#[derive(Subcommand)]` を付与するだけで CLI 定義を宣言的に記述している。

```rust
#[derive(Parser)]
#[command(name = "sii")]
#[command(about = "A tiny git worktree helper", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    List,
    Add { path: String, branch: String },
    Remove { branch: String },
    New { branch: String },
}
```

- `Cli::parse()` の呼び出し1つで、`argv` の解析・`--help`/`-h` の自動生成・
  引数不足時のエラー表示までを clap がすべて処理する。
- `Commands` enum の各バリアントの構造体的フィールド（例: `Add { path: String, branch: String }`）が
  そのまま位置引数（positional argument）としてマッピングされる。

## owo-colors (v4.3.0)

[owo-colors](https://docs.rs/owo-colors/) はターミナル出力に ANSI カラーコードで色付けを行うための
軽量なクレート。`.red()`, `.green()`, `.yellow()`, `.cyan()`, `.bold()`, `.dimmed()` のような
メソッドチェーンで文字列を装飾できる（`colored` クレートなどと同系統のAPI）。

本プロジェクトでの使用箇所:

| 箇所 | 色/装飾 | 用途 |
|---|---|---|
| `git_output()` のエラー出力 | 赤 (`.red()`) | git コマンド失敗時のエラーメッセージ |
| `print_worktrees()` の空メッセージ | 黄 (`.yellow()`) | worktree が0件のとき |
| `print_worktrees()` の見出し | 緑・太字 (`.green().bold()`) | "Worktrees:" 見出し |
| `print_worktrees()` のブランチ名 | シアン・太字 (`.cyan().bold()`) | 各worktreeのブランチ名 |
| `print_worktrees()` の矢印 | dimmed | "->" の区切り |
| `print_worktrees()` のパス | dimmed | worktreeのパス |

## その他

- 標準ライブラリの `std::process::{Command, ExitCode}` を使い、`git` バイナリを
  子プロセスとして呼び出している。git 操作用の専用ライブラリ（`git2` 等）は使っていないため、
  実行環境に `git` コマンドがインストールされていることが前提となる。
