[English](replay.md) | **日本語**

# 棋譜とリプレイ

rs-fifo-tic-tac-toe はテキスト形式の棋譜ファイル（`.fttrec`）から対局を再生できます．棋譜は手で書いても，別のプログラムで生成しても，自分の対局から保存してもかまいません．リプレイは録画にも使えるように作ってあり，一定の間隔で自動再生し，最後まで再生したら自動で終了できます．

## 棋譜の再生

```sh
rs-fifo-tic-tac-toe replay examples/records/t3-k3-x-wins.fttrec
```

消えるタイミングと残せる手の数は，棋譜に書かれたものを使います．

| オプション | 説明 |
|---|---|
| `<FILE>` | 棋譜ファイル．`-` で標準入力から読む |
| `--interval <INTERVAL>` | 自動再生の 1 手あたりの間隔（ミリ秒．既定 `1500`） |
| `--paused` | 一時停止の状態で開始 |
| `--exit-on-end` | 終局した棋譜の最後まで再生したら，3 秒後に終了 |
| `--print` | TUI を起動せず，再生内容をテキストで出力 |
| `--lang <LANG>` | 表示言語．`en`（既定）か `ja`．`--print` の出力にも効く |

ファイルが読めない場合や棋譜に誤りがある場合は，TUI を起動する前に問題点（行番号付き）を標準エラーに出し，終了コード 1 で終わります．

### リプレイ中の操作

| キー | 動作 |
|---|---|
| `Space` | 再生 / 一時停止 |
| `→` / `l` | 1 手進む |
| `←` / `h` | 1 手戻る |
| `Home` / `g` | 先頭へ |
| `End` / `G` | 末尾へ |
| `+` / `-` | 速く / 遅く（1 段 250 ms） |
| `e` | 評価パネルの表示切替 |
| `t` | リプレイを抜けてタイトル画面へ（そこから `Enter` で既定の設定の普通の対局を始められる） |
| `q` / `Esc` / `Ctrl-C` | 終了 |

画面下の操作の欄には先頭・末尾のキーを `g/G` と表示します．`Home`・`End` でも同じです．

ヘッダには，再生中・一時停止・再生終了のどれか，手数（`k/N`），現在の間隔を表示します．状況欄には，規則，残せる手の数，各プレイヤーの手（古い順）を表示します．最後の手まで進むと，右の列が対局の終わりと同じ結果の枠になります（[結果画面](gameplay.ja.md#結果画面) を参照）．見出しには勝者の名前か引き分け，途中で終わる棋譜では「棋譜の終わり」を表示します．カードには手数と規則・残せる手の数を表示します（セッション戦績は表示しません）．評価の推移の帯は，棋譜には «あなた» がいないので **X の側から** 見ます．X の色は X が，O の色は O が勝ちを強制できる局面，紫は引き分けです．途中で終わる棋譜では，最後の区画は結果ではなく最後の局面の理論値です．キーは `←` 戻る，`t` タイトル，`q` 終了で，`←` で 1 手戻ると，状況欄と着手ログの表示に戻り，`t` でリプレイを抜けてタイトル画面へ移ります．

### テキスト出力

`--print` は棋譜を検査し，各手と，その手で消えた手（括弧内），その手の後の盤面を出力します．

```sh
rs-fifo-tic-tac-toe --lang ja replay examples/records/t3-k3-x-wins.fttrec --print
```

```text
...
手数 13: Alice X 1 (−3)
X O .
X O O
X . .
勝者: Alice
```

## 自分の対局を保存する

対局中または結果画面で `s` を押すと，現在の対局を `fttt-<unix 秒>.fttrec` として保存します．保存先はカレントディレクトリです．`--record-dir <DIR>` を付けて起動すると変えられます．

```sh
rs-fifo-tic-tac-toe --record-dir ~/fttt-records
```

保存した棋譜には既定の名前を書きません．そのため英語では You / CPU，日本語では あなた / CPU と表示されます．名前を付けるには `human` / `cpu` の行を追加します．

## `.fttrec` 形式

棋譜は UTF-8 のテキストで，`key = value` 形式のヘッダの後に，1 行 1 手で着手を並べます．

```text
# rs-fifo-tic-tac-toe record v1
rule  = t3         # t1 | t2 | t3            (default: t3)
kx    = 3          # 1 | 2 | 3 | 4 | inf    (default: 3)
ko    = 3          # 1 | 2 | 3 | 4 | inf    (default: 3)
first = human      # human | cpu            (default: human; the first player plays X)
human = Alice      # optional display name of the "human" side (default: You / あなた)
cpu   = Bob        # optional display name of the "cpu" side   (default: CPU)

2                  # move: a cell number 1-9 in reading order
7
```

規則:

- `#` 以降はコメント，空行は無視します．
- ヘッダのキーは最初の着手より前にだけ書けます．未知のキー・重複したキー，未知の規則，1〜4 と `inf` 以外の残せる手の数はエラーです．
- 着手は `first` から交互で，`first` が X を持ちます．消える手は書きません．規則と残せる手の数から決まります．
- `human` と `cpu` は 2 つの陣営を表すだけです．リプレイでは指定した名前で表示するので，任意の 2 人の対局を記録できます．
- 埋まっているマスへの着手と，終局後（一列，打てるマスがない，同じ局面の 3 回目）の着手はエラーです．終局前で終わる棋譜は許されます．

[`examples/records/`](../examples/records/) のサンプル棋譜:

| ファイル | 内容 |
|---|---|
| `t3-k3-x-wins.fttrec` | T3，k = 3 / 3．最善手どうしで X が 13 手目に勝つ |
| `t2-k2-x-wins.fttrec` | T2，k = 2 / 2．最善手どうしで X が 7 手目に勝つ |
| `t3-kx3-ko4-o-wins.fttrec` | T3，k = 3 / 4．最善手どうしで O が 10 手目に勝つ |
| `t1-k4-repetition-draw.fttrec` | T1，k = 4 / 4．最善手どうしが繰り返しに入り，3 回目の同じ局面で引き分け |
| `unfinished.fttrec` | 途中で終わる棋譜 |

## 録画する

リプレイを使えば同じ対局を何度でも再現できるので，録画のやり直しも簡単です．端末は 80 × 24 以上にしてください．

[asciinema](https://asciinema.org) の場合:

```sh
asciinema rec -c "rs-fifo-tic-tac-toe replay game.fttrec --exit-on-end" fttt.cast
```

[VHS](https://github.com/charmbracelet/vhs) の場合は，次のようなテープファイルを使います．

```text
Output fttt.gif
Set Width 900
Set Height 520
Type "rs-fifo-tic-tac-toe replay game.fttrec --interval 900 --exit-on-end --graphics off"
Enter
Sleep 20s
```

`--exit-on-end` は最終盤面と結果を 3 秒間表示してから終了するので，録画がきれいに終わります．VHS では必ず `--graphics off` を付けてください．VHS は Sixel 対応の端末と判定されますが，画像は録画に写りません．録画しながら手動で 1 手ずつ進めたい場合は，代わりに `--paused` を使ってください．
