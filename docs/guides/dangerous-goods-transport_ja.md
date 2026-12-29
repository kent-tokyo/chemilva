# 危険物の運搬を確認する：消防法と米国49 CFRのUN番号

[English](dangerous-goods-transport.md) | **日本語**

トラックの積荷を消防法の運搬の基準で確認したり、米国の危険物規則（49 CFR）の一覧で UN番号を調べたりできます。オフラインで動きます。

次の内容を `load.json` に保存します。

```json
{"id": "truck-1", "items": [
  {"id": "toluene", "category": "petroleum1", "water_soluble": false, "quantity": "200", "unit": "l"}
]}
```

```bash
chemilva transport load.json                     # Japan, Fire Service Act road load
echo '{"op":"lookup","number":"1090"}' | chemilva transport - --rules us49   # US 49 CFR
```

非水溶性の第一石油類 200 L では、指定数量の倍数1、危険等級II、注意表示「火気厳禁」、車両の措置が必要かが返ります。2つ目のコマンドは UN1090（アセトン）の項目（クラス3、容器等級II、旅客機・貨物機の数量限度）を返します。

`--rules jp-air` と `--rules jp-ship` は、航空・船舶の告示の一覧を引きます。

## 限界

法令適合の判定ではありません。品名の区分は利用者が指定します。情報が足りなければ `missing` や `undetermined` になり、「規制されていない」とは出しません。IMDG と IATA は対象外です。データの版と確認していない事項は [`chemilva-transport`](../../crates/chemilva-transport/README.md)（英語）を参照してください。

[ガイド一覧](README_ja.md)
