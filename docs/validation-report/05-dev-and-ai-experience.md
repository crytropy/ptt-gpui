[← 回到驗證報告總覽](../validation-report.md)

# 05｜開發體驗

V-07 只靠 crates.io 安裝，以及 V-10 的編譯時間、套件升級與 agent 寫 GPUI 的錯誤率。V-10 的 32 個 API 問題獨立整理於 [06 API 問題清單](06-api-issues.md)。

**本章內容**：[V-07 只靠 crates.io 安裝](#v-07-能只靠-cratesio-裝起來嗎) · [V-10 開發體驗](#v-10-開發體驗如何)

---

## V-07 能只靠 crates.io 裝起來嗎？

> **結論**：**可以**  
> **依據**：`Cargo.lock` 全數由 crates.io 解析，CI 每次檢查。

### 關鍵結果

- **零 `git+` 相依**：`bbs-app` 直接相依 `gpui = "=0.3.0"` 和 `gpui-kit = "=1.0.0"`，全部從 crates.io 解析，`Cargo.lock` 沒有任何 `git+` 來源。CI 每次都檢查這件事。
- **無版本衝突**：`gpui-kit` 要求 `gpui =0.3.0`、`gpui_platform =0.3.0`，跟我們鎖的版本一致。
- **巨集相容**：同時用 `gpui` 和 `gpui-kit` 時，三種巨集寫法都能編譯，而且產生的是同一個 `gpui::Action` trait：`#[derive(gpui::Action)]`、`#[derive(gpui_kit::Action)]`、`gpui_kit::actions!`。原因是 `gpui-kit` 的巨集來自 `gpui-pre-macros`，展開時會把 `gpui::` 路徑改寫成 `gpui_kit::`，而 `gpui_kit::*` 就是 `gpui::*`。測試在 `crates/bbs-app/src/main.rs`。
- **相依規模**：相依總數約 474 個 crate（`cargo tree -e normal`，去重複）。鎖檔裡有 `gpui-fast-*` 系列，那是 `gpui-kit` 的選用相依，Windows 上實際不會編譯。

### 注意事項

- `gpui-macros 0.3.0` 用了 `str::trim_prefix`，在 rustc 1.99.1 是不穩定功能，編譯失敗；rustc 1.100.1 可以。`gpui` 沒有宣告 `rust-version`，所以 cargo 不會事先警告。repo 用 `rust-toolchain.toml` 鎖 `1.100.1`。
- `gpui::TaskExt` 要自己 `use`，`detach_and_log_err` 才叫得到；`gpui_kit` 的範例用 `use gpui_kit::*` 所以看不出來。

---

## V-10 開發體驗如何？

> **結論**：**可以但要繞路**  
> **編譯時間**：在 Mac 的容器裡全量編譯快（dev 44.5 秒、release 61 秒）；增量編譯 10.8～11.8 秒，比門檻 10 秒多約 1 秒，多半花在連結。Windows 實體電腦上的約 4 秒是 2026-12-14 只有空視窗時量的，現在的程式還沒在實體電腦上重量。  
> **API 缺口**：[API 問題清單](06-api-issues.md)列了 32 個：26 個繞了（很多要讀 GPUI 的原始碼才知道怎麼繞）；6 個沒繞（1 個 app 改不到、5 個未處理）。  
> **Agent 錯誤率**：CI 看得到的錯誤不多（9 個 PR 裡 2 個因為用錯 GPUI 而紅），但用錯 GPUI 的地方大多在本機或 code review 就修掉了，所以真正的錯誤率比這個高。

### agent 寫 GPUI 的錯誤率

**調查方法**：抓 `ci.yml` 全部 102 次 CI run（到第一次 push 都還在），13 次失敗，13 次的 log 都讀了，一次一次分類。再讀 #25 到 #57 每個合併 PR 的 commit 和 review。合併的 PR 有 32 個，改到 `crates/bbs-app/src`（有 GPUI 程式碼）的有 9 個：#31、#33、#34、#37、#39、#43、#46、#50、#57。

**關鍵數字**：

- **因為用錯 GPUI 而 CI 紅的 PR：2／9（約 22%）**。按 run 算是 2／12，算上有爭議的那次是 3／12。
- **至少有一處看得見的 GPUI 錯誤的 PR：6／9**（#31、#33、#34、#37、#39、#46；#34 是合進 #33 的子 PR，跟分母一樣分開算），來源是 CI、修 GPUI 錯誤的 commit、code review。#43 有爭議，算進去是 7／9。
- commit 訊息直接寫到在修 GPUI 錯誤的有 8 個，這 9 個 PR 一共 141 個 commit，約 6%。
- code review 在 #46 另外抓到 2 個：對話框擋住標題列、組字到一半離開**格子畫面**。

**CI 失敗原因分類**（紅掉的 CI run 扣掉 1 次故意埋錯的，剩 12 次）：

| 原因 | 次數 | PR |
| --- | --- | --- |
| 用錯 GPUI 或 gpui-kit | 2 | #34（`WindowHandle::update` 重入 panic）、#46（`TitleBar` 的邊不算拖曳區） |
| 跟 GPUI 有關，算不算用錯有爭議 | 1 | #46（gpui-kit 設定頁讓堆疊溢位） |
| GPUI 貼圖取樣差 1～2，超過測試容許值（不是用錯） | 3 | #43、#46、#50 |
| 其他程式或測試的錯 | 4 | main、#43、#46 兩次 |
| 不穩定或 runner 太慢 | 2 | #43、main |
| 格式、lint、不准加註解 | 0 | 都在本機 `scripts/check.sh` 擋掉了 |

**統計限制**：

- **本機修掉的編譯錯誤看不到**。CI 只在 PR 和 main 上跑，`check.sh` 也在本機先擋掉了。所以上面是下限。
- 分類是讀 log 判斷的，沒有讀 agent 的對話紀錄。「用錯」和「GPUI 本身就這樣」的界線是主觀的，例如堆疊溢位、貼圖差 1。
- 修這些錯花了多少時間：不知道。

### 編譯時間

#### 收尾時重量（2026-12-18，#23，commit 401fff1）

現在 agent 在 Mac 上的 Docker 容器裡寫程式（OrbStack，Debian 12 arm64，18 核，48 GB），所以開發時的編譯時間量的是這裡。相依已先下載好，目標資料夾是空的。編出來的是 Linux 版，不是 Windows 版。

| 項目 | 時間 | 備註 |
| --- | --- | --- |
| 全量編譯 `cargo build --workspace`（dev） | 44.5 秒 | 空的目標資料夾 |
| 增量編譯，改 `bbs-app/src/main.rs` | 11.8、10.9 秒 | 兩次；只重編一個小檔，時間幾乎都花在連結約 900 MB 的 dev 執行檔 |
| 增量編譯，改 `bbs-app/src/lib.rs` | 10.8、11.3 秒 | 兩次；整個 `bbs-app` 重編再連結 |
| 全量編譯 `cargo build --release -p bbs-app` | 61 秒 | |

- Windows 11 虛擬機（Parallels，Apple Silicon 上 4 個虛擬核心，用模擬跑 x86_64 的工具鏈）全量編譯 release 要 6 分 20 秒。模擬很慢，這個數字不代表實體 Windows 電腦。
- 增量編譯在容器裡超過門檻 10 秒。原因是連結：Debian 預設的 `ld` 連一個 dev 版的大執行檔就要 10 秒左右。Windows 實體電腦上的約 4 秒是只有空視窗時量的，要用現在的程式重量才知道還在不在門檻內。要再快，可以在容器裡改用 `lld` 或 `mold` 連結，這次沒有試。

#### 初期實體電腦量測（2026-12-14，空視窗階段）

機器：AMD Ryzen 7 9800X3D（8 核 16 緒）、64 GB RAM。rustc 1.100.1，dev profile，相依已先下載好（不含下載時間）。

| 項目 | 時間 | 備註 |
| --- | --- | --- |
| 第一次全量編譯 `cargo build --workspace` | 332 秒（5 分 31 秒） | 2026-12-14，`cargo clean` 之後，空視窗階段 |
| 增量編譯（改 `bbs-app/src/main.rs`） | 約 4 秒 | 同一天 |

- `target/debug/bbs-app.exe` 大小：59,226,112 bytes（約 56 MB，dev 版）。
- dev profile 把 `gpui`、`gpui_platform`、`gpui_renderer_wgpu`、`ttf-parser` 設成 `opt-level = 3`。`gpui_renderer_wgpu` 不在 Windows 的相依樹裡，在 Windows 上沒有作用；Windows 用的是 `gpui_renderer_d3d11` 和 `gpui_platform_windows`。#15 決定把這兩個也加進去：在虛擬機裡，第一次畫新字的時間少了約三分之一，接近 release（數字在 [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎)）。上面的編譯時間是加進去之前量的。

### 升級 gpui 和 gpui-kit

- 2026-12-18 查 crates.io：`gpui` 最新是 0.3.0（2026-12-09 發布），`gpui-kit` 最新是 1.0.0（2026-12-14 發布），`gpui_platform` 和 `gpui-component` 也一樣。專案 2026-12-14 開始時就是用這兩版，所以「升一次最新版」的改動量是 **0 行**：沒有新版可以升。`cargo update --dry-run` 也沒有任何 `gpui` 開頭的 crate 要更新。
- 也就是說，這個報告還沒有量到「GPUI 改版時要改多少程式」。`gpui` 0.2.2 到 0.3.0 隔了將近兩個月，`gpui-kit` 一週出一版（0.12.0、0.13.0、1.0.0），下一版出來時要再記一次。

### API 問題清單

32 個問題獨立整理於 [06 API 問題清單](06-api-issues.md)。

---

[← 上一章：04 效能和執行](04-runtime-and-performance.md) · [回到總覽](../validation-report.md) · [下一章：06 API 問題清單 →](06-api-issues.md)
