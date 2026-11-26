# rigol-check — ロジアナ検証用シグナルジェネレータ (ESP32-S3)

[rigol-oscilloscope-mcp](https://github.com/zinntikumugai/rigol-oscilloscope-mcp) の動作確認用に、
**既知の信号を出し続ける** ESP32-S3-WROOM-1 ファームウェア。RIGOL MHO98 のロジックアナライザ(D0〜D15)と
シリアルデコードを、AI からでも人間からでも検証できるようにする。

- 出力モード: `pwm` / `uart` / `i2c` / `spi` / `can` / `lin` / `parallel`(同時に1つ)
- WiFi: 初回起動はセットアップAP、設定後は既存ネットワークに参加(失敗時はAPに戻る)
- HTTP API: AI向けの自己記述API。**いま何をどのピンに流しているか・期待バイト列・MCPの `configure_decode` にそのまま渡せる引数**を返す
- Web画面: 状態表示・モード切替・WiFi設定

| ドキュメント | 内容 |
|---|---|
| [docs/wiring.md](docs/wiring.md) | **どのピンをどこに繋ぐか**(D0〜D15 固定割当) |
| [docs/api.md](docs/api.md) | API 仕様 |
| [docs/verification.md](docs/verification.md) | MHO98 + MCP での検証手順・チェックリスト |

## 構成

```
mise.toml        ツールとタスク(バージョンは全て固定)
core/            ホストでテストできる純ロジック(パラメータ検証、status/scope_hint 生成、LIN、I2C波形)
firmware/        ESP32-S3 ファームウェア(Rust + esp-idf-svc / ESP-IDF v5.5.5)
tools/smoke.py   実機に対するスモークテスト(標準ライブラリのみ)
```

固定しているバージョン: Rust 1.100.0(ホスト)、Xtensa Rust 1.97.0.0(espup)、Python 3.15.2、
espup 0.19.0、espflash 4.7.0、ldproxy 0.3.5、ESP-IDF v5.5.5、esp-idf-svc 0.54.1、mDNS コンポーネント 1.15.1。

## セットアップ(Linux / macOS / Windows 共通)

[mise](https://mise.jdx.dev/) を入れておく。

```sh
git clone <this repo> rc && cd rc
mise trust && mise install   # rust / python / espup / espflash / ldproxy
mise run setup               # Xtensa Rust ツールチェーン(espup)
mise run test                # ホスト単体テスト
mise run build               # ファームウェアビルド(初回は ESP-IDF を firmware/.embuild に取得、数十分)
```

OS別の注意:

| OS | 注意 |
|---|---|
| Linux | espflash のビルドに `pkg-config` と `libudev-dev`(Debian/Ubuntu)が必要。シリアルポートの権限: `sudo usermod -aG dialout $USER`(再ログイン) |
| macOS | Xcode Command Line Tools(`xcode-select --install`) |
| Windows | **リポジトリは短いパスに置く**(例 `C:\rc`。ESP-IDF のパス長制限)。`mise run setup` 後は**ターミナルを開き直す**(espup がユーザー環境変数 `LIBCLANG_PATH` を設定するため)。Git for Windows が必要 |

ビルドに必要な ESP-IDF・ツールチェーンは全て `firmware/.embuild/` 配下に自動取得される(システムにESP-IDFを入れる必要はない)。

## 書き込み

ESP32-S3 DevKit の USB ポート(`USB` / `UART` どちらでも可)をPCにつないで:

```sh
mise run flash      # ビルド → 書き込み → シリアルモニタ(Ctrl+C で終了)
mise run monitor    # モニタのみ
```

ポートが複数あるときは espflash が選択肢を出す。認識しない場合は BOOT を押したまま RESET(またはUSB挿し直し)でダウンロードモードに入れる。

## 初回起動と WiFi 設定

1. 書き込み後、AP **`rigol-check-XXXX`**(XXXX はMAC下位)が立つ。パスワード **`rigolcheck`**
2. そのAPに接続して **http://192.168.71.1/** を開き、「WiFi 設定」に SSID / パスワードを入れて保存
   (API なら `curl -X POST http://192.168.71.1/api/wifi -H 'Content-Type: application/json' -d '{"ssid":"lab","password":"..."}'`)
3. 再起動して指定ネットワークに参加。以後 **http://rigol-check.local/** (mDNS)か、シリアルログ/ルータに出るIPでアクセス
4. 参加に失敗した場合はセットアップAPに戻る(保存済み設定があれば、AP に誰も接続していない限り5分ごとに再起動して再接続を試みる)。
   設定を消すには Web画面の「設定を消去」、`DELETE /api/wifi`、または**起動後に BOOT ボタンを3秒押し続ける**
   (電源投入時に押していると書き込みモードに入るので、起動してから押す)

APモードのままでも全機能(API・モード切替)が使える。

## 使い方(例)

```sh
H=http://rigol-check.local
curl -s $H/api                       # 何ができるか(AIはまずここを読む)
curl -s -X PUT $H/api/mode -H 'Content-Type: application/json' -d '{"mode":"spi","params":{"mode":3}}'
curl -s $H/api/status                # 出力中の内容・期待値・scope_hint
mise run smoke -- $H                 # 全モード自動確認
```

## 安全・制約

- **API に認証は無い。** ラボ内の信頼できるネットワーク専用。ボディ付きの変更系API は `Content-Type: application/json` 必須(他サイトのページからのCSRF対策)
- セットアップAPのパスワードは全台共通の固定値(上記)。APが出ている間(初回・接続失敗時)は近くの誰でも設定を書き換えられる
- 出力は 3.3V ロジック。CAN / LIN はトランシーバ無しのロジックレベル信号で、実バスには接続しないこと
- MHO98 は非絶縁。ESP32 と オシロの GND 接続は [docs/wiring.md](docs/wiring.md) を参照
- I2C はビットバングのため上限 100 kHz、パラレルは 10 kHz。タイミングは WiFi 割り込みの影響で多少揺れる(デコードには影響しない範囲)
