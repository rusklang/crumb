# Crumb

Crumb は、複数のプログラミング言語から利用できる低水準の中間表現（IR）です。単体のコンパイラで、1 つの `.crumb` ファイルを解析・検証し、x86-64 Linux 向けの LLVM IR を出力できます。

[リリース](https://github.com/rusklang/crumb/releases) · [ドキュメント](https://rusklang.github.io/crumb/) · [開発版](https://rusklang.github.io/crumb/dev/) · [命令一覧](https://rusklang.github.io/crumb/latest/instructions/)

## ライセンス

Crumb 本体には [MIT License](LICENSE) を適用します。生成した LLVM IR やそこから作るオブジェクトファイル・実行ファイルに含まれる Crumb 提供コードは、[MIT-0](LICENSE-MIT-0) の条件でも利用できます。入力や第三者のコードにはそれぞれの利用条件が適用されます。

## ドキュメントサイト

[入門ガイド](docs/start.md)、[サンプル集](docs/examples.md)、[Rust API](docs/rust.md) と言語仕様を MkDocs Material でまとめています。Python 3.11 以降を使い、Crumb のルートで実行します。

```sh
python3 -m venv target/docs-env
target/docs-env/bin/python -m pip install -r requirements-docs.txt
target/docs-env/bin/python -m mkdocs build --strict
target/docs-env/bin/python tools/check_docs.py
target/docs-env/bin/python -m mkdocs serve
```

ローカルプレビューは [localhost:8000](http://127.0.0.1:8000/)、静的サイトの出力先は `target/site/` です。検査では内部リンク、検索インデックス、掲載したソースと実ファイルの一致を調べ、Crumb と Rust の入門コードもビルドします。Rust の外部依存はありません。

### バージョン別のプレビュー

```sh
target/docs-env/bin/python tools/test_versions.py
target/docs-env/bin/python tools/build_versioned_docs.py
target/docs-env/bin/python -m http.server 8000 --bind 127.0.0.1 --directory target/docs-site
```

[バージョン別ビルド](tools/build_versioned_docs.py)では手元の作業ツリーを `dev` に、各リリースタグの内容を `vX.Y.Z` などの個別のディレクトリに出力します。各タグの MkDocs フックを実行するため、信頼できる履歴とタグが揃ったクローンで実行します。トップと `latest/` は最新安定版に転送され、安定版がなければ `dev/` に転送されます。プレリリースは選択できますが、既定の版にはなりません。

[Documentation ワークフロー](.github/workflows/docs.yml) はプルリクエストでビルド・検査し、main とバージョンタグへの push で全版を再生成します。タグの追加時も `dev` は main から生成します。

## ビルドと実行

Rust 2024 に対応するツールチェーンを使用します。Rust の外部クレートや Rusk への依存はありません。LLVM IR の生成には Rust と Cargo だけで足ります。生成結果の検証と実行には Clang 21、Linux の C ライブラリ、数学ライブラリを使用します。

```sh
cargo build --release --offline --locked
target/release/crumb examples/write.crumb -o target/write.ll
clang -Xclang -llvm-verify-each -O2 target/write.ll -lm -o target/write
target/write
```

この例は「日本」と改行を出力し、終了コード 0 で終了します。`@main` を持たないモジュールも変換でき、Clang の `-c` でオブジェクトファイルを生成できます。

- CLI は `crumb [INPUT.crumb|-] [-o OUTPUT.ll|-]` です。入力と出力は、それぞれ省略時または `-` 指定時に標準入力と標準出力を使います。解析・検証のエラーは標準エラーに報告し、出力ファイルを開く前に終了します。
- Rust からは `crumb::compile(source)` で LLVM IR を文字列として取得できます。`crumb::compile_detailed(source)` のエラーには診断種別、UTF-8 バイト位置、メッセージ、取得できた場合の `loc` が含まれます。`crumb::parse` と `crumb::verify` を順に呼ぶと検証済み IR を参照できます。
- 必要なランタイム補助関数は生成した LLVM IR に含めます。実行形式のリンク時には `-lm` を指定してください。

## Linux 配布候補

x86-64 Linux で Python 3.12 以上、Git、Rust stable（rust-docs を含む）、Clang を用意します。

```sh
python3 tools/candidate.py
cd target/candidates
sha256sum --check *.sha256
```

配布候補には `crumb`、サンプル、`LICENSE`、`LICENSE-MIT-0`、Rust 標準ライブラリのライセンス通知、ビルド情報を記録した `candidate.json` が含まれます。未コミットの変更があるとファイル名に `-dev` が付きます。スクリプトはアーカイブを展開して版表示、ファイルと標準入出力での変換、LLVM の検証、サンプルの実行結果を確認します。

CI は配布候補と SHA-256 ファイルを保存します。タグのビルドでは `python3 tools/candidate.py --tag vX.Y.Z` で Cargo の版、タグと HEAD の一致、未コミットの変更がないことを確認します。

## テスト

```sh
cargo fmt --all -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked
```

`CLANG` でテストに使う実行ファイルを指定できます。既定は `clang` です。[LLVM の統合テスト](tests/llvm.rs)では初期命令一覧とテスト入力の命令集合を照合し、全 93 命令と組み込み関数 65 シグネチャを変換します。生成例を `-O0` と `-O2` で LLVM の検証に通し、実行結果、入出力、エラー時の停止を確認します。

## 現在の制約

- ターゲットは x86-64 Linux 固定です。入力の型・定数の入れ子には深さ 128 の上限があります。LLVM の表現に合わせ、グローバルとスタックのアライメントが 2^32 バイトを超える場合や、集約操作の添字が 32 ビットの符号なし整数に収まらない場合はバックエンドが診断を返します。
- 実装範囲は LLVM IR 出力までです。Crumb テキストへの整形再出力、独自の最適化、他言語との統合は未実装です。下記の最適化に関する規則は設計方針です。

## 設計目標

- テキストで書いたプログラムと、コンパイラが生成したプログラムを同じ規則で検証・最適化する。
- 型体系、命令セット、メモリモデルを定義し、特定の言語に固有の操作は各フロントエンドで変換する。
- 最初の出力先として LLVM IR をサポートする。

[Rusk](https://github.com/rusklang/rusk) は Crumb の利用を予定している言語の一つです。Crumb 自体は Rusk に依存せず、単独で開発・テストできるようにします。

## 内部表現

[関数内の型付き ID](docs/representation.md#関数内の型付き-id) で基本ブロック、通常命令、SSA 値を参照します。命令の実行順を格納場所から独立させることで、命令を移動しても参照を維持できます。

## 検証のタイミング

すべてのビルドで、最適化の前後に Crumb モジュールを検証します。

1. テキストの解析またはフロントエンドによる IR 生成が完了した時点で、入力モジュールを検証します。
2. 最適化パスを実行します。デバッグビルドでは、各パスの直後にも検証します。
3. 最適化後のモジュールを検証し、検証を通った場合だけコード生成に進みます。

例えば定数条件の分岐を簡約した直後の検証では、[到達可能性](docs/control-flow.md#到達可能性の判定)を簡約後の制御フローグラフで判定します。各パスの直後に検証すると、どの変換で規則違反が生じたかを特定しやすくなります。

## 検証エラーの報告

検証器は、独立して判定できるエラーを可能な限りまとめて報告します。同じ原因から派生する診断は抑えます。例えば未定義の `%x` を使った演算では、未定義の参照を報告し、`%x` の型が不明なために生じる型不一致の報告は省きます。ほかのブロックで終端命令が欠けていれば併せて報告します。

- 入力時の検証に失敗した場合は検証エラーとして報告し、最適化に進みません。
- 入力時の検証を通ったモジュールが各最適化パスの直後または最適化全体の終了後に検証に失敗した場合は、コンパイラ内部エラー（ICE）として報告し、以降の処理を停止します。

テキスト入力では `.crumb` 上の位置を主な報告位置とし、命令に [`loc`](docs/syntax.md#ソース位置) があれば元のソース位置を補足します。

```text
example.crumb:5:12: error: undefined SSA value '%x'
main.rusk:12:5: note: source location
example.crumb:12:1: error: missing terminator
```

ライブラリ API は診断の一覧を構造化して返します。呼び出し側は各診断の種別、メッセージ、取得できた `.crumb` 上の位置と元のソース位置を個別に参照できます。

## テキスト形式

[テキスト形式](docs/syntax.md) に入力時の字句規則と命令の構文をまとめています。[再出力時の正規化](docs/syntax.md#テキスト出力の正規化)では、SSA 値と基本ブロックの名前を保持し、空白やリテラルの表記をそろえます。

## 制御フロー

[SSA と基本ブロック](docs/control-flow.md) に、値の参照規則、分岐先への引数の渡し方、ループの表現をまとめています。
[エラーモデル](docs/control-flow.md#エラーモデル) では、検証エラー、トラップによる停止、未定義動作を区別します。

## 関数

[通常関数と組み込み関数](docs/functions.md) は共通の `call` で呼び出します。組み込み関数の意味や副作用は処理系の一覧で管理します。

## 型体系

[型体系](docs/types.md) では整数、浮動小数点数、不透明ポインタ、固定長配列、構造体を定義します。
[ポインタ演算](docs/types.md#ポインタ演算) では、バイト単位の移動、配列の要素、構造体のフィールドにそれぞれ専用の命令を使います。

## 命令の設計方針

[算術演算](docs/arithmetic.md) では整数の折り返し、除算・剰余、シフト量などの規則を定めています。不正なメモリ操作などには未定義動作を許容し、命令の前提条件は Crumb を生成する側が保証します。

ヒープ領域の確保・再確保・解放は、最適化器が領域の生存期間を把握できるように組み込み命令で表現します。
[未初期化メモリ](docs/memory.md) のコピーでは、コピー先に初期化状態も引き継ぎます。

### アライメント

[アライメントの指定](docs/memory.md#アライメントの指定)は定義や命令の末尾に `, align N` と書きます。[`memcpy` と `memmove`](docs/memory.md#領域のコピーと初期化) ではコピー先に `dst_align N`、コピー元に `src_align N` を使います。`N` はバイト単位のコンパイル時整数定数で、1 以上の 2 のべき乗です。自然アライメントはターゲットのデータレイアウトに従います。

| 定義・命令 | 省略時のアライメント |
|---|---|
| `global`、`const` | 定義した型の自然アライメント |
| `alloc`、[`calloc`](docs/memory.md#ゼロ埋めを伴うヒープ確保)、[`realloc`](docs/memory.md#ヒープ領域の再確保) | ターゲットの標準ヒープアライメント |
| `alloca` | 確保する型の自然アライメント |
| `load` | 読み取る型の自然アライメント |
| `store` | 書き込む型の自然アライメント |
| `memcpy`、`memmove` | コピー先・コピー元それぞれ 1 バイト |
| `memset` | 1 バイト |

確保時には、処理系が返す領域の先頭アドレスに対して指定のアライメントを保証します。読み書きの際には、命令の生成側がアクセス先のアドレスについてその保証を与えます。実際のアドレスがこの条件を満たさないアクセスは未定義動作です。

自然アライメントを保証できない場所でも、`align 1` を指定して読み書きできます。アクセスに必要なバイト数や領域の生存期間に関する条件は変わりません。

### 確保失敗時の動作

`alloc`、`calloc`、`realloc` が失敗したら、[`trap`](docs/control-flow.md#エラーモデル) と同じく標準エラー出力にメッセージを報告し、終了コード 1 で直ちに停止します。呼び出し側で失敗を判定する必要はありません。

[`on_fail`](docs/memory.md#確保失敗時のメッセージ) で命令ごとにメッセージを指定できます。既定値は `"memory allocation failed"` です。

### ゼロバイト確保と `null`

空の動的配列を `{ null, 0, 0 }` で表せるように、以下の規則を適用します。サイズ 0 で返る `null` は正常な結果で、確保失敗の診断は発生しません。

| 操作 | 動作 |
|---|---|
| `alloc 0` | 領域を確保せず `null` を返す |
| [`alloca T`（`sizeof(T) = 0`）](docs/memory.md#ゼロサイズ型のメモリ操作) | 領域を確保せず `null` を返す |
| `calloc 0, n`、`calloc n, 0` | 領域を確保せず `null` を返す |
| `free null` | 何もしない |
| `realloc null, n` | `alloc n` と同じ |
| `realloc p, 0` | `free p` を実行し、`null` を返す |

`realloc null, 0` はどちらの規則でも、確保も解放も行わず `null` を返します。

[再確保に成功した後](docs/memory.md#ヒープ領域の再確保) は、同じアドレスが返っても新しいポインタから要素の位置を計算し直します。

### 最適化による確保失敗の回避

最適化で実行に必要なメモリ量が減った結果、最適化前に起こり得た確保失敗を回避して実行を続けることを許容します。実際に確保を試みて失敗した場合には、通常の失敗処理に従います。

例えば、確保した領域を使わずにすぐ解放する場合、確保と解放をまとめて削除できます。ただし、確保サイズの計算に伴う出力や整数オーバーフロー検査などは、確保が不要になったことだけを理由に省略できません。
