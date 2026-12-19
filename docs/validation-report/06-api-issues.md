[← 回到驗證報告總覽](../validation-report.md)

# API 問題清單

V-10 的一部分。版本：`gpui` 0.3.0、`gpui-kit` 1.0.0，Windows 11。

讀這份報告、`docs/adr/`、合併的 PR 整理出來的。只列 GPUI 和 gpui-kit 的問題，Windows 和 PTT 本身的問題不列。

| 分組 | 幾個 |
| --- | --- |
| [視窗、截圖與 Windows 平台](#視窗截圖與-windows-平台) | 10 |
| [繪圖、字型與算圖](#繪圖字型與算圖) | 7 |
| [輸入法與鍵盤事件](#輸入法與鍵盤事件) | 7 |
| [`gpui-kit` 周邊元件](#gpui-kit-周邊元件) | 6 |
| [其他 API 細節與建置相依](#其他-api-細節與建置相依) | 2 |
| 合計 | 32 |

## 視窗、截圖與 Windows 平台

| # | 問題 | crate | 記在哪裡 |
| --- | --- | --- | --- |
| 1 | Windows 沒有離屏算圖器（`current_headless_renderer()` 回 `None`），`HeadlessAppContext` 拍不到圖，只好開一個藏起來的真視窗再叫 `render_to_image` | gpui | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#33、#34 |
| 2 | `render_to_image()` 要開 `test-support` 才有，CI 另外檢查正式版沒帶到 | gpui | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#34 |
| 3 | 藏起來的視窗不套用 `window_bounds`，要自己 `SetWindowPos`；沒有 API 可以指定縮放，要自己送 `WM_DPICHANGED` | gpui_platform_windows | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖) |
| 4 | 在 `WindowHandle<V>::update` 裡畫，根 view 已被借走，會 panic，要改用 `AsyncApp::update_window` | gpui | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#34 |
| 17 | 沒有焦點的視窗預設限在約 30 FPS | gpui | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎) |
| 18 | `show: false` 的視窗不會被叫去畫，量效能只能用 DWM cloak | gpui_platform_windows | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎) |
| 29 | `TitleBar` 預設高 34，125% 時不是整數像素；內距和底框線的地方拖不動 | gpui-kit | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#46 |
| 30 | `Dialog` 的遮罩算成拖曳區，對話框開著時標題列三個按鈕失效，要用 `deferred` 畫標題列 | gpui-kit | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#46 |
| 31 | 沒有單一執行個體的功能，自己寫 Win32 mutex 加管道 | gpui、gpui-kit | [V-09](03-windows-shell-and-ui.md#v-09-單一執行個體做得到嗎)、[ADR 0007](../adr/0007-one-window-per-launch-mode-through-a-win32-mutex-and-pipe.md)；#57 |
| 32 | `show_window_menu` 在 Windows 上沒有做事，自繪標題列按右鍵叫不出系統選單，要自己 `TrackPopupMenu` | gpui_platform_windows、gpui-kit | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#64 |

## 繪圖、字型與算圖

| # | 問題 | crate | 記在哪裡 |
| --- | --- | --- | --- |
| 5 | 字貼圖用線性取樣，縮放一變顏色差 1～2；標題列的字也會擠動其他字在貼圖裡的位置。從 app 改不到 | gpui、gpui_renderer_d3d11 | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)、[V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#56 |
| 6 | `paint_quad` 圓角半徑接近矩形大小時，弧線接不起來，改用 `PathBuilder` | gpui | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎) |
| 7 | 內容遮罩往外取整（`cover_bounds`），125% 時雙色字多蓋一排像素，要先往內縮 0.25 px | gpui | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎)；#37 |
| 8 | GPUI 給的 ascent、descent 依平台讀不同的表，行高只能從字型檔自己算；使用者的字型拿不到檔案路徑 | gpui | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎)、[ADR 0004](../adr/0004-chosen-fonts-are-drawn-in-the-bundled-grid.md)；#31 |
| 9 | 預設開 `calt`，`->`、`!=` 會變成連字，要自己關 | gpui | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎) |
| 19 | 新字第一次算圖約 0.12 ms 一個字，換字級要全部重算；dev profile 要把 GPUI 幾個 crate 設成 `opt-level = 3` | gpui、gpui_renderer_d3d11 | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎)、[V-10](05-dev-and-ai-experience.md#v-10-開發體驗如何) |
| 24 | `all_font_names` 在 Windows 回在地化名稱（細明體，不是 MingLiU）；headless 平台在 Windows 上沒有字型 | gpui | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |

## 輸入法與鍵盤事件

| # | 問題 | crate | 記在哪裡 |
| --- | --- | --- | --- |
| 10 | 已轉換的組字，游標移到最前面時，GPUI 一律當成在最後（`should_use_ime_cursor_position`） | gpui | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎) |
| 11 | 告訴輸入法的選字窗位置是格子正中間，不是底部 | gpui | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎) |
| 12 | 沒有「取消組字」的 API，要多登記一個不收文字的輸入處理、維持一格時間，逼輸入法結束 | gpui | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎)；#46 |
| 13 | `accepts_text_input` 只有全開或全關 | gpui | [附錄：鍵盤](02-input-and-interaction.md#附錄鍵盤11) |
| 14 | `run_foreground_task` 做滿 10 ms 會先處理鍵盤，`WM_CHAR` 落後，所以字要在 key down 時送 | gpui_platform_windows | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md)、[附錄：鍵盤](02-input-and-interaction.md#附錄鍵盤11)；#39 |
| 15 | `intercept_keystrokes` 拿不到 `prefer_character_input`，分不出 dead key | gpui | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md) |
| 16 | gpui-kit 在整個視窗綁了 Tab、Shift+Tab、Ctrl+C，要用 `intercept_keystrokes` 搶在前面 | gpui-kit | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md) |

## `gpui-kit` 周邊元件

| # | 問題 | crate | 記在哪裡 |
| --- | --- | --- | --- |
| 22 | `SettingField::input` 每打一字就寫入，沒有驗證、沒有地方顯示錯誤 | gpui-kit | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 23 | 沒有選字型的元件，只能用 `all_font_names` 自己列、自己量 | gpui-kit | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 25 | `Dialog` 把 Enter 綁成確定，焦點在「取消」也一樣 | gpui-kit | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)、[附錄：貼上](02-input-and-interaction.md#附錄貼上17)、[ADR 0003](../adr/0003-a-paste-belongs-to-its-connection.md) |
| 26 | `DialogClose`、`DialogAction` 會撐滿空間；`Field::error` 只能掛在單一欄位 | gpui-kit | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)、[附錄：貼上](02-input-and-interaction.md#附錄貼上17) |
| 27 | 元件預設英文，要 `set_locale("zh-TW")` | gpui-kit | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 28 | 設定頁的元件疊太多層，Windows 1 MB 的主執行緒堆疊會爆，改成 8 MB | gpui-kit | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)；#46 |

## 其他 API 細節與建置相依

| # | 問題 | crate | 記在哪裡 |
| --- | --- | --- | --- |
| 20 | `gpui::TaskExt` 要自己 `use` 才叫得到 `detach_and_log_err` | gpui | [V-07](05-dev-and-ai-experience.md#v-07-能只靠-cratesio-裝起來嗎) |
| 21 | `gpui-macros` 0.3.0 要 rustc 1.100.1，`gpui` 沒宣告 `rust-version`，cargo 不會先警告 | gpui | [V-07](05-dev-and-ai-experience.md#v-07-能只靠-cratesio-裝起來嗎) |
