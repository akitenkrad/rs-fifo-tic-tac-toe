<p align="center"><img src="docs/assets/hero.svg" width="100%"></p>

[English](README.md) | **日本語**

# rs-fifo-tic-tac-toe

ターミナルで遊ぶ，古い手が消える三目並べです．各プレイヤーは盤に k 手までしか残せず，それより多く打つと自分の最も古い手が消えます（先入れ先出し）．手が消えるタイミング（3 つの規則）と，各自が残せる手の数（1〜4 または ∞）を選べます．CPU は後退解析で全局面を解いており，その結果を使って打ちます．`.fttrec` 形式の棋譜ファイルから対局を再生でき，録画にも使えます．表示は英語と日本語を切り替えられます．描画には [ratatui](https://ratatui.rs) を使っています．

## インストール

```sh
cargo install --git https://github.com/akitenkrad/rs-fifo-tic-tac-toe
```

クローンして実行する場合:

```sh
cargo run --release
```

80 × 24 以上の端末が必要です．True Color（24bit）対応の端末を推奨します．

## クイックスタート

```sh
rs-fifo-tic-tac-toe                                            # T3, both sides keep 3 marks
rs-fifo-tic-tac-toe --rule t2 --kx 2 --ko 2                    # another variant
rs-fifo-tic-tac-toe replay examples/records/t3-k3-x-wins.fttrec  # replay a game record
rs-fifo-tic-tac-toe graphics                                   # check terminal image support
```

タイトル画面で `a` を押すと，About 画面（ルール，消えるタイミング，操作，バージョン）を開きます．`--graphics auto|kitty|sixel|iterm2|off` で端末の画像表示方式を選べます（既定は `auto`）．詳しくは [遊び方](docs/gameplay.ja.md#端末での画像表示) を参照してください．

## ドキュメント

- [遊び方](docs/gameplay.ja.md) — ルール，消えるタイミング，残せる手の数，設定，操作
- [解析](docs/analysis.ja.md) — 全条件を解いた結果と，CPU の打ち方
- [棋譜とリプレイ](docs/replay.ja.md) — `.fttrec` 形式，リプレイのオプション，録画
- [開発者向け情報](docs/development.ja.md) — ソース構成とテスト

[rs-games](https://github.com/akitenkrad/rs-games)（Rust 製ターミナルゲームのコレクション）に収録しています．

## ライセンス

[MIT](LICENSE)
