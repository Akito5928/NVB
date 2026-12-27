<p align="center">
  <img src="assets/brand/nvb-lockup.svg" alt="NVB — Next VisualBasic. Free VB. Beyond Office." width="760">
</p>

<p align="center">
  <strong>Free VB. Beyond Office.</strong><br>
  Visual Basicに着想を得た、読みやすい構文。Officeの先へ。
</p>

<p align="center">
  <a href="https://github.com/Akito5928/NVB/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Akito5928/NVB/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/Akito5928/NVB/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Akito5928/NVB"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/License-MIT-blue.svg"></a>
</p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="docs/README.md">ドキュメント</a> ·
  <a href="https://github.com/Akito5928/NVB/releases">リリース</a> ·
  <a href="https://github.com/Akito5928/NVB/issues">Issue</a>
</p>

---

**NVB（Next VisualBasic）** は、Visual Basicに着想を得た独立した汎用プログラミング言語です。Visual Basicらしい読みやすさと親しみやすい構文を、Microsoft Officeに依存しないスタンドアロンのソフトウェア開発へ広げることを目指しています。

NVBはRustで開発されており、コンパイラ、バイトコード仮想マシン、標準ライブラリ、CLI、そして独立したGUI対応ランタイムを備えています。

> **現在のリリース: v1.0.0**
>
> v1.0では言語コア、コンパイラ、VM、CLI、標準ライブラリ、Graphics、GUIランタイムを提供しています。一方、Async/AwaitとThreadingは並列実行ではなく協調型であり、マルチファイルプロジェクトやスタンドアロン実行ファイルの生成など、未実装の機能もあります。正確な範囲は[実装状況](docs/STATUS.md)を確認してください。

## NVBが目指すもの

Visual Basicが大切にしてきた「読みやすく、扱いやすいプログラミング」という考え方に着想を得ながら、Officeのホスト環境に依存しない独立した言語を目指しています。

- **読みやすい構文** — Officeを必要としない、親しみやすく表現力のある構文。
- **静的型付け** — 明示的な型、ローカル変数の型推論、コンパイル時診断。
- **Null Safety** — Nullable型とフロー解析による安全なアクセス。
- **モダンな言語機能** — クラス、インターフェース、Generics、Enum、Lambda、コレクション。
- **標準ライブラリ** — JSON、日時、ネットワーク、SQLite、Webサーバー機能、ハッシュなど。
- **Graphics / GUI** — 描画APIと、独立したGUI対応実行ファイル。
- **クロスプラットフォーム** — 通常版CLIをWindows / Linux / macOSでCIビルド・テスト。

## NVBのコード

```vb
Module Main
    Sub Main()
        Dim language As String = "NVB"
        Print $"Hello, {language}!"

        Dim numbers As New List<Integer>()
        numbers.Add(10)
        numbers.Add(20)
        numbers.Add(30)

        Dim total As Integer = 0
        For Each number In numbers
            total += number
        Next

        Print $"Total: {total}"
    End Sub
End Module
```

## はじめよう

### 1. コンパイラを入手する

最新の[GitHub Actions CI](https://github.com/Akito5928/NVB/actions/workflows/ci.yml)から利用するOS向けのCLI成果物を取得するか、Rust環境でソースからビルドします。

```sh
git clone https://github.com/Akito5928/NVB.git
cd NVB
cargo build --release --workspace
```

実行ファイルは `target/release/nvb`（Windowsでは `target/release/nvb.exe`）に生成されます。

### 2. プロジェクトを作成・実行する

```sh
nvb new HelloWorld
cd HelloWorld
nvb run
```

`src/Main.nvb` を編集して、再度 `nvb run` を実行してください。通常は引数なしの `Sub Main()` をエントリーポイントとして使用します。トップレベルステートメントにも対応しています。

### 3. サンプルを試す

```sh
nvb run examples/basics.nvb
nvb test
nvb check
nvb fmt
```

詳しくは[Getting Started](docs/getting-started.md)を参照してください。

## v1.0の主な機能

| 分野 | 現在利用できる機能 |
|---|---|
| 言語 | 静的型付け、Null Safety、Module、Class、Interface、Enum、Generics、Lambda |
| ランタイム | バイトコードコンパイラとVM、例外、コレクション |
| 標準ライブラリ | ファイルI/O、JSON、DateTime/TimeSpan、HTTP/TCP/UDP/DNS、SQLite、HTTPサーバー、ハッシュ |
| Graphics | Bitmap操作と描画プリミティブ |
| GUI | Widgetモデルと独立したGUI対応実行ファイル |
| ツール | `new`、`init`、`run`、`build`（Listing出力）、`test`、`check`、`fmt`、`clean` |

### 重要な制限事項

NVB v1.0は正式な最初のリリースですが、計画されているすべての機能が完成したという意味ではありません。

- Async/AwaitとThreadingは**単一スレッドの協調型実行モデル**です。並列実行やTaskのサスペンドには対応していません。
- クラス内のAsyncメソッドは未実装です。
- マルチファイルプロジェクトは未実装です。現在は単一のエントリーファイルをコンパイルします。
- `nvb build` は `target/` にバイトコードListingを書き出します。スタンドアロン実行ファイルは生成しません。
- Package Manager、Debugger、Language Server、GUI Designerは未実装です。
- GUIウィンドウはWindowsで手動確認済みです。Linux / macOSはCIでビルドされますが、ウィンドウ表示は手動確認されていません。
- HTTPSクライアントは実装されていますが、開発中に実サーバーとの通信確認はできていません。

詳細は[実装状況と既知の制限](docs/STATUS.md)、[GUI / Runtimeの説明](docs/gui.md)を参照してください。

## プロジェクト構成

NVBはRust Workspaceとして構成されています。

| コンポーネント | 役割 |
|---|---|
| `nvb-syntax` | Lexer、AST、Parser、診断 |
| `nvb-semantic` | 名前解決、型チェック、Null Safety解析 |
| `nvb-compiler` | バイトコード定義とコード生成 |
| `nvb-vm` | 仮想マシンとランタイムライブラリ |
| `nvb-formatter` | ソースコード整形 |
| `nvb-cli` | `nvb` コマンドライン実行ファイル |
| `gui/nvb-gui` | 独立したGUI対応実行ファイルとウィンドウ描画 |

通常版CLIとGUI対応実行ファイルは意図的に分離されています。通常版ではネイティブウィンドウを開けません。

## ドキュメント

- [Getting Started](docs/getting-started.md) — 導入、プロジェクト作成、最初の実行。
- [Syntax Reference](docs/syntax.md) — 構文と対応している言語機能。
- [Standard Library](docs/standard-library.md) — 標準APIとNamespace。
- [CLI Reference](docs/cli.md) — コマンド、引数、終了コード。
- [GUI / Graphics / Async / Threading](docs/gui.md) — ランタイムの動作とプラットフォーム情報。
- [Language Design Notes](docs/language-spec.md) — 言語仕様上の実装判断。
- [Implementation Status](docs/STATUS.md) — 実装済み機能、制限事項、今後の作業。
- [v1.0 Acceptance Criteria](docs/ACCEPTANCE.md) — v1.0の受け入れ基準。
- [ドキュメント一覧](docs/README.md) — ドキュメントの目次。

## 今後のロードマップ

v1.0の基盤をもとに、言語機能の拡充、大規模プロジェクトへの対応、開発ツール、ランタイム機能の強化を検討しています。

- Structure、Overload、カスタムPropertyアクセサー、Event、ByRef。
- マルチファイルプロジェクトとユーザー定義例外。
- スタンドアロン成果物とシリアライズ可能なバイトコード。
- Package Manager、Debugger、Language Server。
- 真のAsyncサスペンドと並列実行。
- ランタイムの安全性、パフォーマンス、対応環境の検証。

ここに記載した項目は今後の検討領域であり、実装済み機能や確定した提供時期を示すものではありません。最新状況は[Implementation Status](docs/STATUS.md)を確認してください。

## コントリビューション

バグ報告、改善提案、開発への参加を歓迎します。IssueやPull Requestを作成する前に[CONTRIBUTING.md](CONTRIBUTING.md)を確認してください。セキュリティに関する報告は[SECURITY.md](SECURITY.md)を参照してください。

## ライセンス

NVBは[MIT License](LICENSE)のもとで公開されています。
