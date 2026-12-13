# sii

`sii` は `git worktree` を使いやすくする小さなCLIです。zsh / bash integrationを
読み込むと、`sii checkout` でブランチの worktree を作成または開いて移動できます。

## Install

Rust と Cargo を用意し、リポジトリのルートで実行します。

```sh
cargo install --path .
```

インストール先の `~/.cargo/bin` が `PATH` にない場合は追加してください。

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

## Shell integration

zsh:

```sh
eval "$(sii init zsh)"
```

bash:

```sh
eval "$(sii init bash)"
```

上記をそれぞれ `~/.zshrc` / `~/.bashrc` に追加すると永続化できます。

## Usage

```sh
sii checkout feature/foo          # 既存ブランチの worktree へ移動（なければ作成）
sii checkout -b feature/foo main  # main から新規ブランチと worktree を作成して移動
```

自動作成先は、メインのリポジトリの隣にある `<repo名>-worktrees/` です。
既存の worktree は移動せず、そのまま利用できます。

詳細は [docs/commands.md](docs/commands.md) を参照してください。
