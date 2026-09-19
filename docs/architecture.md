# アーキテクチャ解析

`src/main.rs` に定義されている型・関数を上から順に解析する。

## 1. CLI 定義部分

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

- `Cli` 構造体は clap の `Parser` derive マクロによって、コマンドライン引数解析のエントリポイントになる。
- `Commands` enum は clap の `Subcommand` derive マクロによって、`sii list` / `sii add ...` などの
  サブコマンドとして解釈される。
- 各バリアントのフィールド（`path`, `branch` など）は、そのサブコマンドの必須位置引数として扱われる。

役割の対応:

| enum バリアント | CLIでの入力例 | 意味 |
|---|---|---|
| `List` | `sii list` | 現在の worktree 一覧を表示 |
| `Add { path, branch }` | `sii add <path> <branch>` | 任意のパス・既存ブランチで worktree を作成 |
| `Remove { branch }` | `sii remove <branch>` | ブランチ名から自動算出したパスの worktree を削除 |
| `New { branch }` | `sii new <branch>` | 新規ブランチを作成し、自動算出したパスに worktree を作成 |

## 2. データ構造

```rust
#[derive(Debug)]
struct Worktree {
    path: String,
    branch: String,
}
```

`git worktree list --porcelain` の出力を解析した結果を保持するための単純なデータ構造。
`path`（worktree のディレクトリパス）と `branch`（チェックアウトされているブランチ名）のみを保持する。

## 3. ユーティリティ関数

### `git_output(args: &[&str]) -> String`
```rust
fn git_output(args: &[&str]) -> String { ... }
```
- 指定した引数で `git` コマンドを実行し、**標準出力の内容を文字列として返す**。
- コマンドが失敗した場合、標準エラー出力を赤色（`owo_colors` の `.red()`）で表示し、
  git のプロセス終了コードそのままで `std::process::exit` する。
- なお、実際には現時点のコードでは呼び出し箇所が存在しない（未使用のユーティリティ、または将来の拡張用）。

### `branch_to_dir_name(branch: &str) -> String`
```rust
fn branch_to_dir_name(branch: &str) -> String {
    branch.replace("/", "-")
}
```
- ブランチ名に含まれる `/` を `-` に置換する。
- 例: `feature/foo` → `feature-foo`
- これは `git worktree add worktrees/feature/foo ...` のようにブランチ名をそのままパスに使うと、
  意図しないネストしたディレクトリ構造になってしまうのを避けるための変換処理。

### `list_worktrees() -> Vec<Worktree>`
```rust
fn list_worktrees() -> Vec<Worktree> { ... }
```
- `git worktree list --porcelain` を実行し、その出力をパースして `Vec<Worktree>` を構築する。
- `--porcelain` 形式の出力はワークツリーごとに空行区切りのブロックになっており、各ブロック内に
  `worktree <path>` 行と `branch refs/heads/<name>` 行が含まれる。この関数はそれぞれの行を
  `strip_prefix` で検出し、`path` と `branch` の両方が取得できたブロックのみ `Worktree` として採用する
  （detached HEAD の worktree など、branch 情報がないブロックは自然に除外される）。

### `print_worktrees()`
```rust
fn print_worktrees() { ... }
```
- `list_worktrees()` の結果を人間が読みやすい形式でターミナルに出力する。
- worktree が0件の場合は `"No worktrees found."` を黄色で表示。
- 1件以上ある場合は `"Worktrees:"` を緑・太字で表示し、各行を
  `<branch(シアン太字)> -> <path(dimmed)>` の形式でリスト表示する。

### `run_git(args: &[&str]) -> ExitCode`
```rust
fn run_git(args: &[&str]) -> ExitCode { ... }
```
- `git` コマンドをそのまま（標準入出力を継承した状態で）実行し、成功/失敗をプロセスの
  `ExitCode` に変換して返す。
- `git_output` と異なり、標準出力をキャプチャして自前で加工することはせず、git 自身の出力を
  ターミナルにそのまま流す（対話的な出力や git 自身のエラーメッセージをそのまま活用する設計）。

## 4. エントリポイント `main()`

```rust
fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::List => { print_worktrees(); ExitCode::SUCCESS }
        Commands::Add { path, branch } => run_git(&["worktree", "add", &path, &branch]),
        Commands::Remove { branch } => {
            let dir_name = branch_to_dir_name(&branch);
            let path = format!("worktrees/{}", dir_name);
            run_git(&["worktree", "remove", &path])
        }
        Commands::New { branch } => {
            let dir_name = branch_to_dir_name(&branch);
            let path = format!("worktrees/{}", dir_name);
            run_git(&["worktree", "add", &path, "-b", &branch])
        }
    }
}
```

- `Cli::parse()` でコマンドライン引数を解析。
- `match` で各サブコマンドに応じた処理を分岐し、そのまま `main` の戻り値（`ExitCode`）として返す。
  Rust の `main` が `ExitCode` を返せる仕組みを使い、プロセスの終了コードを git の実行結果と
  一致させている。

## 全体のデータフロー

```
ユーザー入力 (argv)
      │
      ▼
Cli::parse()  ──►  Commands enum
      │
      ├─ List    ──► list_worktrees() ──► print_worktrees() で整形表示
      ├─ Add     ──► run_git(["worktree","add",path,branch])
      ├─ Remove  ──► branch_to_dir_name() ──► run_git(["worktree","remove",path])
      └─ New     ──► branch_to_dir_name() ──► run_git(["worktree","add",path,"-b",branch])
```

いずれの分岐も最終的には子プロセスとして `git` バイナリを呼び出す。`sii` 自身は git の
リポジトリ操作を一切自前で実装しておらず、あくまで「引数組み立て + 表示整形」の
薄いラッパーとして機能している。
