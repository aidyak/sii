# サブコマンド仕様

## Shell integration

`sii checkout` は worktree のパスを解決・作成するコマンドである。実行中の
CLI プロセスは親シェルを移動できないため、自動で `cd` するには最初に shell
integration を読み込む。

```sh
eval "$(sii init zsh)"   # zsh
# または
eval "$(sii init bash)"  # bash
```

この設定は `sii` という shell 関数を定義する。`checkout` の成功時だけ、CLI が
返した worktree パスへ移動する。失敗時は現在のディレクトリを維持する。

## `sii checkout <branch>`

`git checkout <branch>` に慣れた利用者向けの worktree ナビゲータ。

1. `git worktree list` から、指定ブランチを checkout している worktree を探す。
   `sii add` で任意の場所に作った worktree も対象になる。
2. 見つかればその worktree を返し、shell integration がそこへ移動する。
3. 見つからなければ、既存ブランチを新しい worktree として標準パスへ追加して移動する。

標準パスはメインのリポジトリと同じ親ディレクトリにある
`<repo名>-worktrees/branch-<UTF-8 bytes in hex>` である。
例: `/projects/sii` なら `/projects/sii-worktrees/branch-…`。
サブディレクトリや別の worktree から実行しても、同じ作成先を使用する。
この可逆なエンコードにより、旧規則では衝突した `feature/a-b` と
`feature-a/b` も別々のパスになる。既存の旧形式 worktree はリネームせず、
ブランチ名から検出して利用する。

shell integration を読み込まない場合、成功時には移動先のパスだけを標準出力へ
表示する。たとえば `cd "$(sii checkout feature/foo)"` として利用できる。

## `sii checkout -b <branch> [<start-point>]`

新規ブランチとその worktree を作成して移動する。`start-point` を省略した場合は
現在の `HEAD` を基点にする。

```sh
sii checkout -b feature/foo
sii checkout -b feature/foo main
```

同名のローカルブランチ、または同ブランチの worktree がすでにある場合はエラーにする。
作成先の衝突、git の失敗、共有リソースのリンク失敗時には移動しない。作成済みの
worktree は自動削除しないため、表示されたエラーを解消して `sii sync <path>` を
実行して復旧できる。

## `sii list`

**内部処理**: `list_worktrees()` → `print_worktrees()`

現在のリポジトリの worktree 一覧を、`git worktree list --porcelain` の結果を解析して表示する。
git 自身の `git worktree list` と違い、ブランチ情報がある worktree だけを整形して見やすく表示する。

出力例:
```
Worktrees:
  feature/foo -> /projects/repo-worktrees/branch-666561747572652f666f6f
  main -> /projects/repo
```

worktree が存在しない場合:
```
No worktrees found.
```

## `sii prune`

現在のリポジトリに登録されている worktree を探索し、各ブランチの最新の GitHub PR が
マージ済み（`MERGED`）なら `git worktree remove` で削除する。任意のパスにある worktree も対象。
GitHub CLI (`gh`) のインストールと認証が必要。

- `gh pr list --head <branch> --state all --search sort:created-desc --limit 1` で最新 PR を確認する。
- PR がない、未マージ、マージせずクローズされたブランチは残す。
- メイン worktree、コマンド実行中の worktree、detached HEAD の worktree は対象外。
- 強制削除はしない。未コミット変更・未追跡ファイルやロックがある worktree は Git が削除を拒否する。
- ローカルブランチは削除しない。
- 削除失敗時は残りの worktree の処理を続け、終了コードを非ゼロにする。
  PR の問い合わせに失敗した場合はエラーを表示して停止する。

## `sii add <path> <branch>`

**内部処理**: `run_git(["worktree", "add", path, branch])`

git の `git worktree add <path> <branch>` をそのまま実行する。パス・ブランチ名は
呼び出し側が明示的に指定する必要があり、`sii` による自動変換は行われない
（既存ブランチを任意のパスに worktree として追加する用途）。

## `sii remove <branch>`

`git worktree list` から指定ブランチの worktree を探し、登録されているパスを
`git worktree remove -- <path>` で削除する。旧配置や `sii add` で指定した任意のパスも対象。
見つからなければエラーになる。強制削除はせず、未コミット変更などは Git が保護する。

## `sii new <branch>`

`checkout` と同じ標準パスを使い、`git worktree add <path> -b <branch>` を実行する。
新規ブランチを作成しつつ、メインのリポジトリの隣に worktree を追加する。

**注意**: `-b` オプションを使っているため、既存のブランチ名を指定するとブランチ作成に失敗し、
git 側のエラーがそのまま表示される（`run_git` は git の標準エラー出力をそのまま継承しているため）。

## コマンド間の関係性

- `new` は「ブランチ新規作成 + worktree 追加」をセットで行うショートカット。
- `remove` はブランチ名から登録済み worktree を探して削除するためのショートカット。
- `add` はより汎用的な操作（既存ブランチ・任意パス）を行うための、素の `git worktree add` への
  薄いラッパー。
- `list` は worktree 一覧を整形表示し、`prune` は PR の状態に基づいて worktree を削除する。
