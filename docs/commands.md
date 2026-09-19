# サブコマンド仕様

## `sii list`

**内部処理**: `list_worktrees()` → `print_worktrees()`

現在のリポジトリの worktree 一覧を、`git worktree list --porcelain` の結果を解析して表示する。
git 自身の `git worktree list` と違い、ブランチ情報がある worktree だけを整形して見やすく表示する。

出力例:
```
Worktrees:
  feature/foo -> worktrees/feature-foo
  main -> /path/to/main/repo
```

worktree が存在しない場合:
```
No worktrees found.
```

## `sii add <path> <branch>`

**内部処理**: `run_git(["worktree", "add", path, branch])`

git の `git worktree add <path> <branch>` をそのまま実行する。パス・ブランチ名は
呼び出し側が明示的に指定する必要があり、`sii` による自動変換は行われない
（既存ブランチを任意のパスに worktree として追加する用途）。

## `sii remove <branch>`

**内部処理**:
1. `branch_to_dir_name(branch)` でブランチ名の `/` を `-` に変換
2. `worktrees/<変換後のブランチ名>` というパスを組み立てる
3. `git worktree remove <path>` を実行

例: `sii remove feature/foo` → 実際に実行されるのは
`git worktree remove worktrees/feature-foo`

**前提**: この worktree が `sii new` または同じ命名規則で作成されている必要がある。
任意のパスに置かれた worktree をこのコマンドで削除することはできない。

## `sii new <branch>`

**内部処理**:
1. `branch_to_dir_name(branch)` でブランチ名の `/` を `-` に変換
2. `worktrees/<変換後のブランチ名>` というパスを組み立てる
3. `git worktree add <path> -b <branch>` を実行（新規ブランチを作成しつつ worktree を追加）

例: `sii new feature/foo` → 実際に実行されるのは
`git worktree add worktrees/feature-foo -b feature/foo`

**注意**: `-b` オプションを使っているため、既存のブランチ名を指定するとブランチ作成に失敗し、
git 側のエラーがそのまま表示される（`run_git` は git の標準エラー出力をそのまま継承しているため）。

## コマンド間の関係性

- `new` は「ブランチ新規作成 + worktree 追加」をセットで行うショートカット。
- `remove` は `new` で作られた worktree を、同じ命名規則で逆算して削除するためのショートカット。
- `add` はより汎用的な操作（既存ブランチ・任意パス）を行うための、素の `git worktree add` への
  薄いラッパー。
- `list` のみ、git の出力をそのまま流さずに独自パースと整形表示を行う。
