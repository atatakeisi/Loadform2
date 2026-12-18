# Lean 4 と Rust の対応

[Loadform.lean](Loadform.lean) は整数 mm・g を用いる数理モデルです。外部数学ライブラリ、独自公理、未証明の穴を使いません。定理の対象は仕様です。Rust のコンパイル結果や WebGL、ブラウザ、実車の安全性を形式証明したものではありません。

| 定理 | 対応する処理・前提 |
| --- | --- |
| overlap_symm | src/check.rs の hit。床置きで高さが正なら、XY の正の重なりは箱の順序に依存しない |
| clearance_exact、clearance_safe | 同じ監査器の SPACING。正の外寸で接触と貫入を分ける。4方向の離隔の最大値が非負の必要隙間以上なら非重複 |
| rotation_inside、rotation_four | 荷室と箱を同時に90度回転したときの包含と、4回の回転で元に戻る性質。手動回転時の補正や再探索は対象外 |
| grip_quarter | src/check.rs の access と browser/src/graphics.rs の local。機材上の局所点が90度回転後も寸法内にある |
| left_depth | src/search.rs の左側搬入。左右反転した奥行座標での境界条件 |
| capacity、mass_limit | 非負の機材重量を順に加算した途中重量と、300点・各10億 g 以下・補助具10億 g 以下の総和上限 |
| ordered_acyclic | すべての厳守辺に沿って順位が増加すれば閉路はない。ソート実装の完全性は対象外 |
| rear_sweep | 後方へ直進する箱の荷室内の点は掃引矩形に入る。旋回・側面経路や車外の余裕は対象外 |

## 実装との照合方法

`lean --run formal/Loadform.lean` は X・Y 各8位置と隙間3水準を組み合わせ、192ケースの境界違反、重なり、隙間不足の期待値を出します。`sh verify.sh` は [cases.csv](cases.csv) と照合します。[Rust テスト](../tests/model.rs) は全ケースを実際の監査器へ渡し、3種類の判定と CLI・ブラウザ用関数の一致を検査します。有限例での照合は仕様と実装の全入力での同値証明ではありません。

画面、GPU、ファイル選択、保存競合では、実際のイベント順やブラウザの挙動が結果に影響します。この部分は Playwright でテストします。
