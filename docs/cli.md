# コマンドライン

`crumb` は Crumb のテキストを読み込み、検証したモジュールを LLVM IR に変換します。[インストール](index.md#インストールする)していない場合は、`crumb` の代わりに `target/release/crumb` を使います。

## 使い方

```text
crumb [INPUT.crumb|-] [-o OUTPUT.ll|-]
```

| 指定 | 動作 |
| --- | --- |
| 入力ファイル名 | 1 ファイルを 1 モジュールとして読み込む |
| 入力を省略、または `-` | 標準入力を読み込む |
| `-o 名前.ll` | 検証成功後にファイルへ書き込む |
| `-o` を省略、または `-o -` | 標準出力へ LLVM IR を書き込む |
| `-V`、`--version` | Crumb 自身のパッケージバージョンを表示する |
| `-h`、`--help` | 使い方を表示する |

## Linux 版をダウンロードして確認する

[GitHub Releases](https://github.com/rusklang/crumb/releases) から x86-64 Linux 用のアーカイブと同名の `.sha256` ファイルをダウンロードし、同じディレクトリに置きます。次の例では `archive` を手元のファイル名に合わせてください。

```sh
archive=crumb-0.1.0-x86_64-unknown-linux-gnu.tar.gz
sha256sum --check "$archive.sha256"
mkdir -p crumb-install
tar -xzf "$archive" -C crumb-install
./crumb-install/crumb --version
./crumb-install/crumb crumb-install/examples/write.crumb -o write.ll
```

`candidate.json` の `compilers.crumb` には版、ビルド元のコミット、作業ツリーの変更の有無、実行ファイルの SHA-256 が入ります。

## ライセンス

Crumb 本体のライセンスは [MIT](https://github.com/rusklang/crumb/blob/main/LICENSE) です。生成した LLVM IR やそこから作るオブジェクトファイル・実行ファイルに含まれる Crumb 提供コードには、[MIT-0](https://github.com/rusklang/crumb/blob/main/LICENSE-MIT-0) も選べます。対象にはランタイム補助関数や出力用のコード断片が含まれます。入力や第三者のコードにはそれぞれの利用条件が適用されます。

配布アーカイブの `LICENSE` と `LICENSE-MIT-0` に各ライセンスの全文を収録しています。

## ファイルから変換する

```sh
crumb main.crumb -o main.ll
```

解析や検証に失敗すると標準エラーに診断を出して終了します。`-o` で指定したファイルは検証に成功してから開きます。

## 標準入出力を使う

```sh
crumb < main.crumb > main.ll
```

シェルのリダイレクトでは、コマンドの実行前に出力ファイルが開かれます。検証に失敗したときに以前の出力を残したい場合は `-o` を使ってください。

## LLVM IR を検証する

```sh
clang -Xclang -llvm-verify-each -O2 main.ll -lm -o main
```

`@main` を定義しないライブラリは、`clang -c main.ll -o main.o` でオブジェクトファイルに変換できます。
