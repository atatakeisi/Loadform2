# Loadform 2

[ブラウザで開く](https://atatakeisi.github.io/Loadform2/) ｜ [全体運用マニュアル（1枚説明書）](https://atatakeisi.github.io/Loadform2/manual.html) ｜ [Mac マスター版ダウンロード (v0.4.2)](https://github.com/atatakeisi/Loadform2/releases/download/v0.4.2/Loadform-2-Master-0.4.2-macOS-arm64.zip) ｜ [詳細操作ガイド](https://atatakeisi.github.io/Loadform2/guide.html) ｜ [形式検証の対象と限界](formal/README.md)

音響機材の積み込みと荷降ろしを、架空の車両と機材で試すブラウザアプリです。**試作・実運搬不可。** 床置きで、後方または左右いずれかの開口から直進する条件を扱います。固定方法、荷崩れ、軸重、人体動作、法令適合は判定しません。探索は有限回で、最適解や全数積載の可否を一般に保証しません。

通常の入口で役割を選びます。新規計画は「事務所で計画を作る」、発行済み案件は現在のマスターで「再開する」を選びます。[現場への引き継ぎ手順](docs/manual.html#handover-guide)も参照してください。`?mode=viewer` はサンプルを使った閲覧専用の動作確認です。Mac 版は IndexedDB への保存後、`~/Documents/Loadform2/cases` に案件 ID と版を含む個別の JSON を記録します。Mac 側で保存に失敗した場合は、画面の「Mac 保存失敗・再試行」を押してください。車番写真は Mac 版で選択したときだけ `photos` に保存します。

現場リンクの接続先は `docs/index.html` の `relay-origin` で確認できます。 [ローカル試験と本番設定](relay/README.md)を参照してください。ローカル試験は `node relay/local-dev.mjs` で起動できます。リンクの確認コードは URL と別経路で渡します。

![Rust で描画した荷室と機材、積み込み順の表示](docs/guide-plan.png)

## 試し方と保存先

1. 「事務所で計画を作る」を選ぶと架空の2台（16点と10点）の表紙が開きます。「案件・条件」で車両と数量を選び「反映して再計算」を押します。
2. 「積載計画」で機材をドラッグして位置を変え、回転ボタンか R で向きを変えます。「検証レポート」で違反や未評価項目を確認し、「作業手順書」で積み込み・荷降ろし順の一覧や PDF / CSV を出力します。
3. 「保存」でブラウザの IndexedDB に版を追加します。未発行の計画は「保存・履歴」で開き直せます。発行済み案件は入口の「再開する」を使ってください。

**旧版と同じブラウザ・同じオリジンの保存履歴は共通です。** 同じ https://atatakeisi.github.io 上では URL のパスが違っても、同じブラウザプロファイルで同じデータベースを参照します。どちらから削除しても両方の一覧から消えます。利用前に「完全 JSON 出力」でバックアップしてください。JSON 復元では指揮権は移りません。引き継ぎ用コードを利用してください。案件名や車番がファイル名にも入ります。機密情報や実車・個人のデータを公開場所に置かないでください。

## 実装

| 場所 | 担当 |
| --- | --- |
| [src](src) | Rust の探索、幾何・経路・順序の独立監査、CLI |
| [browser/src](browser/src) | Rust の UI、状態、入力検証、CSV、IndexedDB、履歴、Web Worker での候補生成と比較 |
| [graphics.rs](browser/src/graphics.rs) と [interaction.rs](browser/src/interaction.rs) | Rust による直交投影、WebGL、ピッキング、再生、SVG 作業図。シェーダーは GLSL |
| [formal](formal) | Lean 4 の定理と Rust 監査器の照合用データ |
| [docs](docs) | Pages で配信する HTML、CSS、画像、Wasm、ブラウザ接続コード |

起動と Worker の受け渡しには小さな JS モジュールを使います。docs/pkg の JS は wasm-bindgen が生成します。Three.js は不要です。Playwright と検算用 CSV パーサーは開発テスト専用です。中継機能を使わない場合、外部 API や CDN は不要です。

## ローカル実行

配信物はビルド済みです。リポジトリのルートで次のコマンドを実行し、[ローカル画面](http://127.0.0.1:8766/) を開きます。

```sh
python3 -m http.server 8766 --bind 127.0.0.1 --directory docs
```

## 再ビルドとテスト

Rust 1.100.1、Lean 4.36.0、Node.js 25、Chrome 159 で検証しています。Lean は elan と lean-toolchain を使います。Rust の依存はルート、browser、master の各 Cargo.lock で固定しています。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
sh verify.sh
sh build.sh
# Mac 版の保存テストは macOS で実行
cargo test --locked --manifest-path master/Cargo.toml
```

`verify.sh` は Lean の証明と 192 ケースの再生成、保存済み期待値との比較、Rust のテストと Clippy を実行します。`build.sh` は docs/pkg を更新します。ローカルサーバーを起動したまま別のターミナルで以下を実行します。

```sh
npm install --ignore-scripts --no-audit --no-fund
sh tests/browser.sh
```

ブラウザテストはシステムにインストール済みの Google Chrome と一時プロファイルを使い、画面記録を screens に出力します。`node tests/guide.mjs` は架空のサンプルからガイド画像を再生成します。Pages の配信元は main の /docs です。ワークフローを追加せずローカルでビルド・検証し、生成物も含めて更新します。

## 利用条件

[試用ライセンス](LICENSE) と [依存ライセンス](docs/third-party.txt) を参照してください。ソースの閲覧や手元でのビルド・形式検証・テスト確認は可能ですが、**実運搬や現場の作業指示への使用は禁止**しています。独自部分の改変、再配布、再公開には別途許可が必要です。
