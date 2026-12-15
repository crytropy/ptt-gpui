# GPUI 驗證報告

每一題的結論只有三種：**可以**、**可以但要繞路**、**不行**。還沒驗的寫「未驗」。

截圖放 `docs/validation/`。

環境：Windows 11 Pro 10.0.26300，rustc 1.100.1（由 `rust-toolchain.toml` 鎖定）。

## V-01 能不能不搶焦點地測試和截圖？

結論：未驗

## V-02 中文字型和格子對得齊嗎？

結論：未驗（等 #6 在 Windows 上截圖判定）

### 第一輪（2026-12-15，#5）

做法：

- 先把**畫面模型**算成一份「畫圖清單」（背景矩形、框線圖形、文字段），座標全是整數裝置像素，再由自訂 Element 照著畫。格寬是 10 × 縮放比例後四捨五入，字級固定是格寬的兩倍，所以 125%、150% 縮放時格子也不會落在半個像素上。
- 行高用字型檔裡 OS/2 表的數字（上 0.965、下 0.285），寫死在程式裡，不問系統。同一個字型的 hhea 表寫的是下 0.215，macOS 讀的是這個，`g` 的尾巴（0.223）會超出去；各系統讀的表不一樣，寫死才會每台都一樣高。
- 文字：同色的連續字一次 shape，再用 `Window::paint_glyph` 一個字一個字放到自己的格子。關掉 `calt`，不然 `->`、`!=` 會變成連字。
- 更紗等寬黑體 TC 裡，Big5 標準字集有 204 個字只有半形寬（例如 `“”`、`±`、`α`、`Ⅳ`、`─`）。這些字照 Big5 佔 2 格，字放在 2 格的正中間。
- 框線、方塊（`▁`～`█`）、網點（`░▒▓`，用半透明色塊）、三角（`◢◣◤◥`）、斜線用程式畫，不用字型，所以會填滿整格。
- 雙色字用內容遮罩左右各裁一次、畫兩次。

碰到的問題：

- `paint_quad` 的圓角邊框，圓角半徑接近整個矩形時，弧線會變短，跟直線接不起來。`╭╮╰╯` 改用 `PathBuilder` 畫，就沒有縫了。

目前看到的：在 macOS 用離屏算圖看過 100%、125%、150%、200% 四種縮放，框線無縫、全形剛好 2 格、沒有字被裁切或重疊。Windows 用的是 DirectWrite 和另一個算圖器，還沒看過。

![macOS 125% 離屏算圖](validation/v02-round1-macos-125.png)

## V-03 中文輸入法能用嗎？

結論：未驗

## V-04 自訂 Element 的效能和彈性夠嗎？

結論：未驗

## V-05 tokio 和 GPUI 能共存嗎？

結論：未驗

## V-06 自繪標題列正常嗎？

結論：未驗

## V-07 能只靠 crates.io 裝起來嗎？

結論：可以

- `bbs-app` 直接相依 `gpui = "=0.3.0"` 和 `gpui-kit = "=1.0.0"`，全部從 crates.io 解析，`Cargo.lock` 沒有任何 `git+` 來源。CI 每次都檢查這件事。
- 沒有版本衝突。`gpui-kit` 要求 `gpui =0.3.0`、`gpui_platform =0.3.0`，跟我們鎖的版本一致。
- 同時用 `gpui` 和 `gpui-kit` 時，三種巨集寫法都能編譯，而且產生的是同一個 `gpui::Action` trait：`#[derive(gpui::Action)]`、`#[derive(gpui_kit::Action)]`、`gpui_kit::actions!`。原因是 `gpui-kit` 的巨集來自 `gpui-pre-macros`，展開時會把 `gpui::` 路徑改寫成 `gpui_kit::`，而 `gpui_kit::*` 就是 `gpui::*`。測試在 `crates/bbs-app/src/main.rs`。
- `gpui::TaskExt` 要自己 `use`，`detach_and_log_err` 才叫得到；`gpui_kit` 的範例用 `use gpui_kit::*` 所以看不出來。

注意事項：

- `gpui-macros 0.3.0` 用了 `str::trim_prefix`，在 rustc 1.99.1 是不穩定功能，編譯失敗；rustc 1.100.1 可以。`gpui` 沒有宣告 `rust-version`，所以 cargo 不會事先警告。repo 用 `rust-toolchain.toml` 鎖 `1.100.1`。
- 鎖檔裡有 `gpui-fast-*` 系列，那是 `gpui-kit` 的選用相依，Windows 上實際不會編譯。
- 相依總數約 474 個 crate（`cargo tree -e normal`，去重複）。

## V-08 gpui-kit 夠做本專案的周邊介面嗎？

結論：未驗

## V-09 單一執行個體做得到嗎？

結論：未驗

## V-10 開發體驗如何？

結論：未驗

### 編譯時間

機器：AMD Ryzen 7 9800X3D（8 核 16 緒）、64 GB RAM。rustc 1.100.1，dev profile，相依已先下載好（不含下載時間）。

| 項目 | 時間 | 備註 |
| --- | --- | --- |
| 第一次全量編譯 `cargo build --workspace` | 332 秒（5 分 31 秒） | 2026-12-14，`cargo clean` 之後，空視窗階段 |
| 增量編譯（改 `bbs-app/src/main.rs`） | 約 4 秒 | 同一天 |

`target/debug/bbs-app.exe` 大小：59,226,112 bytes（約 56 MB，dev 版）。

dev profile 把 `gpui`、`gpui_platform`、`gpui_renderer_wgpu`、`ttf-parser` 設成 `opt-level = 3`。Windows 上 `gpui_platform_windows` 用的是 `gpui_renderer_d3d11`，`gpui_renderer_wgpu` 不在 Windows 的相依樹裡，所以那一條目前沒有作用。量 V-04 前要決定要不要把 `gpui_renderer_d3d11`、`gpui_platform_windows` 也加進去。

## V-11 資源用量多少？

結論：未驗

## 附錄：第一次連正式站台（#4）

2026-12-15，真人用 `ptt-record` 連 `wss://ws.ptt.cc/bbs` 登入，錄製檔在 `recordings/ptt-login.masked.rec`。

- **Origin**：送 `https://term.ptt.cc` 可以連上，也能登入。沒有試其他值，所以不知道站台會不會拒絕別的 Origin。
- **telnet 協商**：站台送 WILL ECHO、WILL SGA，客戶端照規格回 DONT。實際上沒有問題：打的 ID 有回顯，也不用按 Enter 就有反應。
- **錄製檔內容**：登入頁、主選單、我的最愛、八卦板和 C_Chat 的文章列表，加上三篇文章內文（生日那篇有雙色字），還有看板進場的 ANSI 圖。沒有錄到登出。
- **遮罩**：帳號 ID（大小寫各一處）、上次登入 IP、三篇文章作者的發信 IP，都換成一樣寬的 `x`。檔案裡沒有信箱，也沒有私人通知。密碼不在檔案裡，因為錄製檔只有下行，站台也不會回顯密碼。
