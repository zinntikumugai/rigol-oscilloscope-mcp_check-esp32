# MHO98 + rigol-oscilloscope-mcp での検証手順

前提: [wiring.md](wiring.md) どおりに配線済み。LA の有効化としきい値(1.65 V)は手順1で MCP から設定する。
デバイスは WiFi に接続済み(`curl http://rigol-check.local/api/status` が返る)。

## 0. デバイス単体のスモークテスト(オシロ不要)

```sh
mise run smoke -- http://rigol-check.local   # IP 直指定でも可
```

全モードを順に設定し、`frames_sent` が増えること・`last_error` が無いこと・不正パラメータが400になることを確認する。最後は idle に戻る。

## 1. 基本の流れ(AIに任せる場合)

AI(Claude等)に rigol-oscilloscope-mcp と、このデバイスの URL を渡して次のように指示する:

> `http://rigol-check.local/api` を読んで、uart モードにして、status の scope_hint どおりに
> オシロを設定し、get_decode_result の結果が expected と一致するか確認して

AIがやること:

1. `PUT /api/mode` でモードを設定
2. `GET /api/status` の `scope_hint.setup` を上から順に呼ぶ(`configure_logic_analyzer` → `configure_timebase` → `configure_trigger`)
3. `scope_hint.tool` に `scope_hint.args` を渡す(デコード系なら `configure_decode`、pwm は `measure`)
4. `get_decode_result`(必要なら先に `stop`)の結果を `expected` と突き合わせる

## 2. モード別の目安

時間軸は `scope_hint.setup[1]` にパラメータから計算した値が入る(1フレームが約4目盛り。parallel は1目盛り1値、pwm は1周期2目盛り)。
下表は既定パラメータでの値。「実機」列は MHO98 で確認した値(issue #3)。

| mode(既定値) | 1フレームの長さ | setup の時間軸 | 実機で確認した時間軸 | トリガ | 期待されるデコード |
|---|---|---|---|---|---|
| pwm 1 kHz 50% | 1 ms周期 | 500 µs/div | | D0 立ち上がり | `measure(channel="D0", ["frequency","duty"])` ≈ 1000 Hz / 0.5 |
| uart 115200 8N1 | 約0.52 ms | 200 µs/div | | D1 立ち下がり | `48 45 4C 4C 4F 0A`(HELLO\n) |
| i2c 100 kHz | 約0.45 ms(ビットバングのため実際はもっと長い) | 200 µs/div | 200 µs/div(50 µs/div では後半のバイトが切れる) | D3 立ち下がり | アドレス 0x50 W、`DE AD BE EF`、全バイト NACK |
| spi mode0 1 MHz | 約32 µs | 10 µs/div | 10 µs/div | D6 立ち下がり | MOSI `A5 5A 00 FF` |
| can 500 kbit/s | 約0.25 ms | 100 µs/div | 50 µs/div | D7 立ち下がり | ID 0x123, DLC 8, `01 02 … 08`, ACKエラー |
| lin 19200 | 約4.5 ms | 2 ms/div | | D1 立ち下がり | PID 0x50 (ID 0x10), `01 02 03 04`, チェックサム 0xA5 |
| parallel 1 kHz | 1 ms/値 | 1 ms/div | 1 ms/div | D0 立ち上がり | `00, 01, 02, …` と1ずつ増加(D8=bit0 … D15=bit7) |
- フレーム間の空きは既定 100 ms(`interval_ms`)。シングルショットで1フレームだけ取りたいときは `interval_ms` を大きくする

## 3. 確認チェックリスト(実機)

- [ ] 初回起動でAP `rigol-check-XXXX`(パスワード `rigolcheck`)が見え、`http://192.168.71.1/` が開ける
- [ ] Web画面からWiFi設定 → 再起動して STA 接続、`http://rigol-check.local/` が開ける
- [ ] 誤ったパスワードを保存 → 接続失敗後にセットアップAPへ戻る
- [ ] 起動後に BOOT ボタンを3秒押し続ける → 設定が消えて再起動、APで起動
- [ ] ルータ停止中に起動 → フォールバックAP → ルータ復帰後、5分以内に自動でSTA接続
- [ ] `mise run smoke` が all passed
- [ ] 上表の全モードで MHO98 のデコード結果が `expected` と一致
