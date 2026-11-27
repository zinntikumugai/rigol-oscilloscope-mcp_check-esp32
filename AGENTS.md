# AGENTS.md

ESP32-S3-WROOM-1 用のテスト信号ジェネレータ。[rigol-oscilloscope-mcp](https://github.com/zinntikumugai/rigol-oscilloscope-mcp) が
RIGOL MHO98 のロジックアナライザ(D0〜D15)とシリアルデコードを正しく扱えるかを検証するために、既知の信号を出し続ける。
全体像は README.md、配線は docs/wiring.md、API は docs/api.md、実機手順は docs/verification.md。

## コマンド(すべて mise 経由)

```sh
mise install && mise run setup   # ツール導入 + Xtensa Rust(espup)
mise run test                    # core/ のホストテスト
mise run build                   # firmware/ のビルド(初回は ESP-IDF を firmware/.embuild に取得)
mise run flash                   # 書き込み + モニタ(実機が必要)
mise run smoke -- http://<ip>    # 稼働中の実機に対するスモークテスト
```

`cargo` を直接叩く場合、firmware/ では `RUSTUP_TOOLCHAIN=esp` が必要
(mise の rust 固定が `RUSTUP_TOOLCHAIN` を設定し、firmware/rust-toolchain.toml を上書きするため)。

## 構成

- `core/`(crate `sigcore`): ESP 非依存の純ロジック。モードとパラメータの検証、status / `scope_hint` 生成、LIN フレーム、I2C ビットバング波形、ピン表、`/api` の自己記述。**ロジックはここに置き、テストを書く**
- `firmware/`: 薄いハード層。`gen.rs`(コア1で動く生成スレッド。モード変更のたびにドライバを作り直す)、`http.rs`(ハンドラは core に委譲)、`net.rs`(AP / STA、NVS に保存した認証情報)、`state.rs`(HTTP と生成スレッドの共有状態)
- `tools/smoke.py`: 標準ライブラリだけで書いた実機スモークテスト

## ルール

- **バージョンは厳密に固定する。** mise.toml のツール、espup の `--toolchain-version`、`ESP_IDF_VERSION`、`=` 付きのクレート。`stable` / `latest` は使わない。上げるときは最新の安定版にし、README のバージョン一覧も更新する
- **TDD:** core/ を変えるときはテストを先に書く。firmware/ はホストでテストできないので、ロジックは core に寄せる
- **ピン割当は2か所にある:** `core/src/pins.rs`(API とドキュメント用)と `firmware/src/gen.rs` / `main.rs`(実際の GPIO)。変えるときは両方と docs/wiring.md を一緒に直す
- **パラメータ範囲や status の形を変えたら**、core/src/api.rs と docs/api.md も直す。`scope_hint`(`setup` を含む)のキーは rigol-oscilloscope-mcp のツール(`configure_logic_analyzer` / `configure_timebase` / `configure_trigger` / `configure_decode` / `measure`)のスキーマに合わせる
- 守るべき不変条件:
  - 1フレームはワイヤ上で 1 秒以内(モード切替は現在のフレームが終わるまで待つ)
  - `PUT /api/mode` は `applied` を待ってから返す
  - タイムアウトは tick 数でなくミリ秒から計算する(FreeRTOS tick は 1 kHz)
  - ボディ付きの変更系 API は `Content-Type: application/json` 必須(CSRF 対策)
- 使ってはいけない GPIO: 0 / 3 / 45 / 46(ストラップ)、19 / 20(USB)、26〜37(Flash / PSRAM)、43 / 44(コンソール)。`pins.rs` のテストで検査している
- 開発環境に実機は無い。実機での確認は別の端末で行う。ハードウェアの動作を「確認済み」と書かない
- ドキュメントは日本語
- Git: 作業ごとにブランチを切り、`main` へ `--no-ff` でマージする
