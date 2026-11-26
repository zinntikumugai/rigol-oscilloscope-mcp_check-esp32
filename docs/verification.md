# MHO98 + rigol-oscilloscope-mcp での検証手順

前提: [wiring.md](wiring.md) どおりに配線済み、オシロ前面パネルで LA D0〜D15 を有効化・しきい値 1.65 V。
デバイスは WiFi に接続済み(`curl http://rigol-check.local/api/status` が返る)。

## 0. デバイス単体のスモークテスト(オシロ不要)

```sh
mise run smoke -- http://rigol-check.local   # IP 直指定でも可
```

全モードを順に設定し、`frames_sent` が増えること・`last_error` が無いこと・不正パラメータが400になることを確認する。最後は idle に戻る。

## 1. 基本の流れ(AIに任せる場合)

AI(Claude等)に rigol-oscilloscope-mcp と、このデバイスの URL を渡して次のように指示する:

> `http://rigol-check.local/api` を読んで、uart モードにして、status の scope_hint どおりに
> configure_decode を設定し、get_decode_result の結果が expected と一致するか確認して

AIがやること:

1. `PUT /api/mode` でモードを設定
2. `GET /api/status` の `scope_hint.args` をそのまま MCP の `configure_decode` に渡す
3. 下表のタイムベース/トリガを設定し `get_decode_result`(必要なら先に `stop`)
4. デコード結果を `expected` と突き合わせる

## 2. モード別の目安

| mode(既定値) | 1フレームの長さ | タイムベース目安 | トリガ | 期待されるデコード |
|---|---|---|---|---|
| pwm 1 kHz 50% | 1 ms周期 | 500 µs/div | D0 立ち上がり | `measure(channel="D0", ["frequency","duty"])` ≈ 1000 Hz / 0.5 |
| uart 115200 8N1 | 約0.52 ms | 100 µs/div | D1 立ち下がり | `48 45 4C 4C 4F 0A`(HELLO\n) |
| i2c 100 kHz | 約0.45 ms | 50 µs/div | D3 立ち下がり | アドレス 0x50 W、`DE AD BE EF`、全バイト NACK |
| spi mode0 1 MHz | 約32 µs | 5 µs/div | D6 立ち下がり | MOSI `A5 5A 00 FF` |
| can 500 kbit/s | 約0.25 ms | 50 µs/div | D7 立ち下がり | ID 0x123, DLC 8, `01 02 … 08`, ACKエラー |
| lin 19200 | 約4.5 ms | 1 ms/div | D1 立ち下がり | PID 0x50 (ID 0x10), `01 02 03 04`, チェックサム 0xA5 |
| parallel 1 kHz | 1 ms/値 | 2 ms/div | D0 立ち上がり | `00, 01, 02, …` と1ずつ増加(D8=bit0) |

- トリガのソースに D チャンネルを MCP から指定できない場合は前面パネルで設定する
- フレーム間の空きは既定 100 ms(`interval_ms`)。シングルショットで1フレームだけ取りたいときは `interval_ms` を大きくする

## 3. 確認チェックリスト(実機)

- [ ] 初回起動でAP `rigol-check-XXXX`(パスワード `rigolcheck`)が見え、`http://192.168.71.1/` が開ける
- [ ] Web画面からWiFi設定 → 再起動して STA 接続、`http://rigol-check.local/` が開ける
- [ ] 誤ったパスワードを保存 → 接続失敗後にセットアップAPへ戻る
- [ ] 起動後に BOOT ボタンを3秒押し続ける → 設定が消えて再起動、APで起動
- [ ] ルータ停止中に起動 → フォールバックAP → ルータ復帰後、5分以内に自動でSTA接続
- [ ] `mise run smoke` が all passed
- [ ] 上表の全モードで MHO98 のデコード結果が `expected` と一致
