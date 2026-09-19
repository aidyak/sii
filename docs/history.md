# 開発履歴（git log より）

```
845f819 Merge pull request #3 from aidyak/feature/mod-list
981e148 modify list subcommand
7622da5 Merge pull request #2 from aidyak/feature/mod-remove-subcommand
42ee104 modify remove subcommand
93c2486 Merge pull request #1 from aidyak/feature/add-gitignore
e6f7576 add .gitignore
f26e4f0 add "new" command
a5dc0a6 initial commit
```

## 各コミットの推測される内容

1. **a5dc0a6 initial commit**
   - プロジェクトの初期構成（Cargo.toml、`list` / `add` / `remove` コマンドなど基本骨格）が
     作られたと推測される。
2. **f26e4f0 add "new" command**
   - `New { branch }` サブコマンド（新規ブランチ作成 + worktree追加のショートカット）を追加。
3. **93c2486 (PR #1) add .gitignore**
   - `target/` ディレクトリなど、ビルド生成物を git 管理対象から除外する `.gitignore` を追加。
4. **42ee104 / 7622da5 (PR #2) modify remove subcommand**
   - `remove` サブコマンドの実装を修正。現在のコードでは `branch_to_dir_name` による
     パス自動算出ロジックが使われており、この時点で導入・調整されたと推測される。
5. **981e148 / 845f819 (PR #3) modify list subcommand**
   - `list` サブコマンドの実装を修正。`git worktree list --porcelain` のパース処理
     （`list_worktrees`）や表示整形（`print_worktrees`）が、この変更で洗練されたと推測される。

## 開発の傾向

- 各機能追加・修正が個別の feature ブランチ + Pull Request として取り込まれており、
  小規模ながら PR ベースの開発フローを踏んでいる。
- コミットの粒度は「サブコマンド単位」で区切られており、`list` → `remove` の順で
  改善が加えられている。`add` コマンドは初期実装のまま大きな変更を受けていない。
