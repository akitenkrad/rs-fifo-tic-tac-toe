[English](development.md) | **日本語**

# 開発者向け情報

## ビルド

```sh
cargo build --release
cargo run --release                      # play
cargo run --release -- replay FILE       # replay a record
```

rs-fifo-tic-tac-toe は Rust edition 2024 で，描画に [ratatui](https://ratatui.rs)，コマンドラインに [clap](https://docs.rs/clap) を使っています．構成は [rs-tic-tac-toe](https://github.com/akitenkrad/rs-tic-tac-toe) にならっています．

## ソース構成

| ファイル | 役割 |
|---|---|
| `build.rs` | ビルドした git コミットの短いハッシュを埋め込む（git が使えない場合は `unknown`） |
| `src/main.rs` | コマンドラインの解析，端末の初期化と復元（term-graphics の `terminal::init_terminal` を使う．終了時の kitty 画像の消去も crate が行う），イベントループ，`replay --print`，`graphics` サブコマンド |
| `src/lib.rs` | 以下のモジュールをライブラリとして公開する（結合テストのため） |
| `src/game.rs` | ルール．消えるタイミング T1〜T3，残せる手の数，手の順序，一列と繰り返しの判定．UI に依存しない |
| `src/solver.rs` | 局面の `u64` への詰め込み，到達できる局面のグラフの構築，後退解析 |
| `src/analysis.rs` | 結果画面の評価の推移の帯．各手を指した後の値を指定した側から見て並べる（`evaluation_trail`．`Solution::value_for` の手番の側から見た値を変換する）ことと，悪手の判定．UI に依存しない |
| `src/ai.rs` | 難易度，CPU の着手選択，小さな xorshift 乱数 |
| `src/record.rs` | `.fttrec` 棋譜の読み書き |
| `src/i18n.rs` | 画面に出るすべての文言の英語と日本語．画像表示方式の判定理由の文言（`GraphicsReasonText`）もここに置く |
| `src/graphics.rs` | `term_graphics::graphics`（端末の画像表示方式の判定．`--graphics`，tmux / screen，端末への問い合わせ，1 セルの画素数，試験画像）を `crate::graphics` として再エクスポートする |
| `src/build_info.rs` | タイトル画面と About 画面に出すバージョン文字列（整形は `term_graphics::version::short_version_for`） |
| `src/app.rs` | 画面遷移，入力，通常モードとリプレイモード，バックグラウンドでの解析（評価の推移の帯のため，対局やリプレイが終わったときにも依頼する），アニメーション，セッション戦績 |
| `src/ui/mod.rs` | 文字による描画（全画面と，画像を使わない場合の盤面），結果の枠の配置（見出し，縮図とカード，帯，凡例，キー）と画像を使わない場合の受け皿．画像は `term_graphics::image_cache::place_image` で置き，パーティクルは画像の領域（`ImageRegions`）に書かない |
| `src/ui/board_image.rs` | tiny-skia による盤面の画像（マス，X/O，枠，次に消える印の輪，アニメーション，勝ちの線，評価の輪，マス番号），マスごとの部品画像のキャッシュ，盤面の状態と 1 セルの画素数を鍵にした画像と画像プロトコルのキャッシュ．画像プロトコルのキャッシュは `term_graphics::image_cache::ImageCache` を使う |
| `src/ui/result_image.rs` | tiny-skia による結果画面の画像．最終盤面の縮図（`board_image.rs` の盤面の描き方を小さい大きさで使う．マス番号は描かない）と，悪手の三角つきの評価の推移の帯，長い帯の切り詰め方，画像と画像プロトコルのキャッシュ．画像プロトコルのキャッシュは `term_graphics::image_cache::ImageCache` を使う |
| `src/ui/title_image.rs` | tiny-skia と線画フォントによるタイトルロゴ（`FIFO` / `TIC TAC TOE`）の画像（光つき，文字のロゴと同じセル数の大きさ），1 セルの画素数とセル数を鍵にした画像と画像プロトコルのキャッシュ．画像プロトコルのキャッシュは `term_graphics::image_cache::ImageCache` を使う |

ほかの rs-games の端末ゲームと共通の画像まわりの部品は [term-graphics](https://github.com/akitenkrad/rs-term-graphics) から使います（`Cargo.toml` で git の revision を固定）．画像表示方式の判定（`graphics`），panic フックつきの端末の初期化と復元（`terminal`），ロゴとマス番号の線画フォント（`strokes`），画像プロトコルのキャッシュと画像の配置（`image_cache`），バージョンの整形（`version`）です．これらのテストは crate の側にあります．

ソルバは規則と残せる手の数の組み合わせごとに 1 回，別スレッドで動き，結果はセッション中キャッシュされます．CPU・ヒント・評価パネルは，その結果を待って使います．

## テスト

```sh
cargo test                                      # unit and integration tests
cargo test --release --test solver              # the solver tests, faster
cargo test -- --ignored --nocapture             # text dump of the screens and a full game against the CPU
cargo test --release -- --ignored --nocapture board_image  # time to build one board image
FIFO_RESULT_PNG_DIR=/tmp/fifo cargo test --lib -- --ignored dump_result_images  # write the result screen images as PNG
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

結合テストは `tests/` にあります．

| ファイル | 確かめること |
|---|---|
| `rules.rs` | T1 で空いたばかりのマスに打てること，T2 で消える手を一列に数えること，T3 で数えないこと，k = ∞，打てるマスがない場合，3 回の繰り返し |
| `solver.rs` | 局面の数，値，勝てる初手，13 手の最善手順，研究用のコード [exp-fifo-tic-tac-toe](https://github.com/akitenkrad/exp-fifo-tic-tac-toe) との 75 条件すべての照合 |
| `records.rs` | 全サンプル棋譜．終局する棋譜は最善手どうしで，ソルバの値と一致すること．T1 の棋譜は 3 回目の繰り返しで終わること．全棋譜の評価の推移の帯が `Solution::value_for` を手ごとに呼んだ値と一致し，最後が実際の結果で，最善手どうしの棋譜に悪手が無いこと．勝ち → 引き分けは悪手で，勝ちの手数が延びただけは悪手でないこと |
| `record_i18n.rs` | ヘッダの解析と行番号付きのエラー，往復，言語ごとの既定名 |
| `app_i18n.rs`，`i18n.rs` | タイトル画面の設定キー，全文言の翻訳，日本語の用語 |
| `regression.rs` | 境界値，パーサのエラー，全設定での手の順序と盤面の不変条件，キー操作による状態遷移，埋め込んだバージョン文字列（画像表示方式の判定は term-graphics でテストする） |

`tests/regression/ui_baseline/` には，タイトル・対局中・終局・リプレイの画面のテキストダンプを両言語で置いています．`src/ui/mod.rs` の単体テストが，画面がこれと一致することを確かめます．

盤面の画像は，マスごとの部品画像を並べて作ります．部品画像はキャッシュするので，アニメーションの 1 コマでは変わったマスだけを描き直し，残りは写すだけです．`board_image_render_time`（既定では実行しない）は，35 × 15 セル・1 セル 9 × 20 画素の盤面の画像 1 枚を作る時間を，部品画像のキャッシュの有無それぞれで表示し，release ビルドでキャッシュありの場合が 2 ms を超えると失敗します．
