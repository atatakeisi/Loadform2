# Loadform 2 軽量中継サーバー（Cloudflare Workers）

マスター（Mac アプリ）と現場子機（iPad / スマホ）を 4G/5G 回線でつなぐための最小中継サーバーです。  
Cloudflare Workers の無料枠（KV ストレージ利用）で動作します。

## セットアップ（初回のみ）

```sh
cd relay
npx wrangler login
npx wrangler kv namespace create LOADFORM_SESSIONS
```

出力された `id` を `relay/wrangler.toml` の `REPLACE_WITH_YOUR_KV_NAMESPACE_ID` に貼り付け、デプロイします：

```sh
npx wrangler deploy
```

表示された URL（例：`https://loadform2-relay.xxxx.workers.dev`）を、Loadform 2 Master の「保存・履歴」タブにある「中継サーバー URL」へ入力すれば連携完了です。
