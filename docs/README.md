# sii ドキュメント一覧

`sii` は Rust で書かれた `git worktree` 操作用の小さな CLI ツール。ソースコードは
`src/main.rs` 一枚のみで完結している（122行程度）。

## ドキュメント構成

- [overview.md](./overview.md) — プロジェクト全体の概要、目的、技術スタック
- [architecture.md](./architecture.md) — コード構造・関数ごとの役割の詳細解析
- [commands.md](./commands.md) — サブコマンド（list / add / remove / new / prune）の仕様と動作
- [dependencies.md](./dependencies.md) — 依存クレート（clap, owo-colors）の役割
- [history.md](./history.md) — git ログから見る開発の経緯

## 一言でいうと

`sii` は`git worktree` コマンドの薄いラッパー CLI。ブランチ名から自動的に `../<repo名>-worktrees/branch-<ブランチ名の16進表現>` という
ディレクトリ名を組み立てることで、`git worktree add/remove` を打つ際の定型的な手間を省略する。

zsh または bash では、以下をシェル設定ファイルに加えると `sii checkout <branch>`
で既存または新規の worktree へ直接移動できる。

```sh
eval "$(sii init zsh)"
```

詳細は [commands.md](./commands.md) を参照。

## インストール

Rust と Cargo を用意したうえで、リポジトリのルートから実行する。

```sh
cargo install --path .
```

これにより `sii` が Cargo のバイナリディレクトリ（通常は `~/.cargo/bin`）へ
インストールされる。未設定の場合は、そのディレクトリを `PATH` に追加する。

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

zsh 利用者は、インストール後に以下を `~/.zshrc` へ追加すると、`sii checkout`
で worktree に自動移動できる。

```sh
eval "$(sii init zsh)"
```

bash では `~/.bashrc` に `eval "$(sii init bash)"` を追加する。
