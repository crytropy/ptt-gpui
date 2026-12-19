[← 回到驗證報告總覽](../validation-report.md)

# 06｜API 問題清單

V-10 的一部分。整理自本報告、`docs/adr/` 與合併的 PR，僅列 GPUI 與 gpui-kit 本身的問題，不包含 Windows 與 PTT 的問題。

> **版本快照**：`gpui` 0.3.0、`gpui-kit` 1.0.0、Windows 11  
> **統計結果**：共 **32** 個問題——**26** 個已繞過、**6** 個沒繞（其中 **1** 個 app 改不到：`#5`；**5** 個未處理：`#10`、`#11`、`#13`、`#17`、`#19`）。

**「目前繞法」判定標準**：

- **繞了**：app 或測試多做了事，原本會碰到這個問題的地方現在照常。
- **沒繞（app 改不到）**：問題在 GPUI 裡面，app 這邊沒有辦法換掉。
- **沒繞（未處理）**：app 沒有處理，接受現況。只是減輕、問題還碰得到的，也算這一種。

### 分組總覽

| 分組 | 幾個 | 繞了 | 沒繞 |
| --- | ---: | ---: | ---: |
| [視窗、截圖與 Windows 平台](#視窗截圖與-windows-平台) | 10 | 9 | 1 |
| [繪圖、字型與算圖](#繪圖字型與算圖) | 7 | 5 | 2 |
| [輸入法與鍵盤事件](#輸入法與鍵盤事件) | 7 | 4 | 3 |
| [`gpui-kit` 周邊元件](#gpui-kit-周邊元件) | 6 | 6 | 0 |
| [其他 API 細節與建置相依](#其他-api-細節與建置相依) | 2 | 2 | 0 |
| **合計** | **32** | **26** | **6** |

---

## 視窗、截圖與 Windows 平台

| # | crate | 問題 | 目前繞法 | 記在哪裡 |
| ---: | --- | --- | --- | --- |
| 1 | `gpui` | Windows 沒有離屏算圖器（`current_headless_renderer()` 回 `None`），`HeadlessAppContext` 拍不到圖 | **繞了**｜開一個藏起來的真視窗，再叫 `render_to_image` | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#33、#34 |
| 2 | `gpui` | `render_to_image()` 要開 `test-support` 才有 | **繞了**｜開 `test-support`，CI 另外檢查正式版沒帶到 | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#34 |
| 3 | `gpui_platform_windows` | 藏起來的視窗不套用 `window_bounds`；沒有 API 可以指定縮放 | **繞了**｜自己 `SetWindowPos`，自己送 `WM_DPICHANGED` | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖) |
| 4 | `gpui` | 在 `WindowHandle<V>::update` 裡畫，根 view 已被借走，會 panic | **繞了**｜改用 `AsyncApp::update_window` | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#34 |
| 17 | `gpui` | 沒有焦點的視窗預設限在約 30 FPS | **沒繞（未處理）**｜量效能的程式關掉了這個限制，`bbs-app` 沒有關 | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎) |
| 18 | `gpui_platform_windows` | `show: false` 的視窗不會被叫去畫 | **繞了**｜量效能時改用 DWM cloak 把視窗隱形 | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎) |
| 29 | `gpui-kit` | `TitleBar` 預設高 34，125% 時不是整數像素；內距和底框線的地方拖不動 | **繞了**｜高度改成 32，內距移到文字上，拿掉框線 | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#46 |
| 30 | `gpui-kit` | `Dialog` 的遮罩算成拖曳區，對話框開著時標題列三個按鈕失效 | **繞了**｜用 `deferred` 畫標題列 | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#46 |
| 31 | `gpui`、`gpui-kit` | 沒有單一執行個體的功能 | **繞了**｜自己寫 Win32 mutex 加管道 | [V-09](03-windows-shell-and-ui.md#v-09-單一執行個體做得到嗎)、[ADR 0007](../adr/0007-one-window-per-launch-mode-through-a-win32-mutex-and-pipe.md)；#57 |
| 32 | `gpui_platform_windows`、`gpui-kit` | `show_window_menu` 在 Windows 上沒有做事，自繪標題列按右鍵叫不出系統選單 | **繞了**｜自己 `TrackPopupMenu` | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#64 |

---

## 繪圖、字型與算圖

| # | crate | 問題 | 目前繞法 | 記在哪裡 |
| ---: | --- | --- | --- | --- |
| 5 | `gpui`、`gpui_renderer_d3d11` | 字貼圖用線性取樣，縮放一變顏色差 1～2；標題列的字也會擠動其他字在貼圖裡的位置 | **沒繞（app 改不到）**｜取樣方式寫在 GPUI 的算圖器裡 | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)、[V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#56 |
| 6 | `gpui` | `paint_quad` 圓角半徑接近矩形大小時，弧線接不起來 | **繞了**｜改用 `PathBuilder` | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎) |
| 7 | `gpui` | 內容遮罩往外取整（`cover_bounds`），125% 時雙色字多蓋一排像素 | **繞了**｜先往內縮 0.25 px | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎)；#37 |
| 8 | `gpui` | GPUI 給的 ascent、descent 依平台讀不同的表；使用者的字型拿不到檔案路徑 | **繞了**｜行高從內附的字型檔自己算，使用者選的字型畫在內附字型的格子裡 | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎)、[ADR 0004](../adr/0004-chosen-fonts-are-drawn-in-the-bundled-grid.md)；#31 |
| 9 | `gpui` | 預設開 `calt`，`->`、`!=` 會變成連字 | **繞了**｜自己關掉 | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎) |
| 19 | `gpui`、`gpui_renderer_d3d11` | 新字第一次算圖約 0.12 ms 一個字，換字級要全部重算 | **沒繞（未處理）**｜dev profile 把 GPUI 幾個 crate 設成 `opt-level = 3`，只是讓 dev 接近 release，新字還是慢。V-04 決定不先把常用字算好 | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎)、[V-10](05-dev-and-ai-experience.md#v-10-開發體驗如何) |
| 24 | `gpui` | `all_font_names` 在 Windows 回在地化名稱（細明體，不是 MingLiU）；headless 平台在 Windows 上沒有字型 | **繞了**｜兩種名稱都認得；測試換一種寫法 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |

---

## 輸入法與鍵盤事件

| # | crate | 問題 | 目前繞法 | 記在哪裡 |
| ---: | --- | --- | --- | --- |
| 10 | `gpui` | 已轉換的組字，游標移到最前面時，GPUI 一律當成在最後（`should_use_ime_cursor_position`） | **沒繞（未處理）**｜游標線畫在最後面，接受現況 | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎) |
| 11 | `gpui` | 告訴輸入法的選字窗位置是格子正中間，不是底部 | **沒繞（未處理）**｜微軟注音和 0c輸入法會自己閃開，別的輸入法可能蓋住字，接受現況 | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎) |
| 12 | `gpui` | 沒有「取消組字」的 API | **繞了**｜多登記一個不收文字的輸入處理、維持一格時間，逼輸入法結束 | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎)；#46 |
| 13 | `gpui` | `accepts_text_input` 只有全開或全關 | **沒繞（未處理）**｜一直開著，微軟注音停在中文模式時，登入前要自己按 Shift 切英文，程式不會幫忙切 | [附錄：鍵盤](02-input-and-interaction.md#附錄鍵盤11) |
| 14 | `gpui_platform_windows` | `run_foreground_task` 做滿 10 ms 會先處理鍵盤，`WM_CHAR` 落後 | **繞了**｜一般的字在 key down 時送 | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md)、[附錄：鍵盤](02-input-and-interaction.md#附錄鍵盤11)；#39 |
| 15 | `gpui` | `intercept_keystrokes` 拿不到 `prefer_character_input`，分不出 dead key | **繞了**｜字不走 `intercept_keystrokes`，改在 `on_key_down` 送；dead key 走 `WM_CHAR` | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md) |
| 16 | `gpui-kit` | gpui-kit 在整個視窗綁了 Tab、Shift+Tab、Ctrl+C | **繞了**｜用 `intercept_keystrokes` 搶在前面 | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md) |

---

## `gpui-kit` 周邊元件

| # | crate | 問題 | 目前繞法 | 記在哪裡 |
| ---: | --- | --- | --- | --- |
| 22 | `gpui-kit` | `SettingField::input` 每打一字就寫入，沒有驗證、沒有地方顯示錯誤 | **繞了**｜位址用 `SettingField::render` 自己放 `Input`，按 Enter 或關掉設定頁才檢查和存 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 23 | `gpui-kit` | 沒有選字型的元件 | **繞了**｜用 `all_font_names` 自己列、自己量 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 25 | `gpui-kit` | `Dialog` 把 Enter 綁成確定，焦點在「取消」也一樣 | **繞了**｜`on_ok` 回 `false`，再用 `NoAction` 把 Enter 還給有焦點的按鈕 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)、[附錄：貼上](02-input-and-interaction.md#附錄貼上17)、[ADR 0003](../adr/0003-a-paste-belongs-to-its-connection.md) |
| 26 | `gpui-kit` | `DialogClose`、`DialogAction` 會撐滿空間；`Field::error` 只能掛在單一欄位 | **繞了**｜改用一般的 `Button` 加 `window.close_dialog`；整張表單的錯誤自己用 `Alert` 放 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)、[附錄：貼上](02-input-and-interaction.md#附錄貼上17) |
| 27 | `gpui-kit` | 元件預設英文 | **繞了**｜`set_locale("zh-TW")` | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 28 | `gpui-kit` | 設定頁的元件疊太多層，Windows 1 MB 的主執行緒堆疊會爆 | **繞了**｜堆疊改成 8 MB | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)；#46 |

---

## 其他 API 細節與建置相依

| # | crate | 問題 | 目前繞法 | 記在哪裡 |
| ---: | --- | --- | --- | --- |
| 20 | `gpui` | `detach_and_log_err` 要先 `use gpui::TaskExt` 才叫得到，gpui-kit 的範例看不出來 | **繞了**｜自己 `use` | [V-07](05-dev-and-ai-experience.md#v-07-能只靠-cratesio-裝起來嗎) |
| 21 | `gpui` | `gpui-macros` 0.3.0 要 rustc 1.100.1，`gpui` 沒宣告 `rust-version`，cargo 不會先警告 | **繞了**｜`rust-toolchain.toml` 鎖 1.100.1 | [V-07](05-dev-and-ai-experience.md#v-07-能只靠-cratesio-裝起來嗎) |

---

[← 上一章：05 開發體驗](05-dev-and-ai-experience.md) · [回到總覽](../validation-report.md) · [下一章：07 真人測試和範圍 →](07-manual-checks-and-scope.md)
