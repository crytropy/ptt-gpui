[← 回到驗證報告總覽](../validation-report.md)

# 06｜API 問題清單

V-10 的一部分。整理自本報告、`docs/adr/` 與合併的 PR，僅列 GPUI 與 gpui-kit 本身的問題，不包含 Windows 與 PTT 的問題。

> **版本快照**：`gpui` 0.3.0、`gpui-kit` 1.0.0、Windows 11  
> **統計結果**：共 **32** 個問題——**26** 個已繞過、**6** 個沒繞（其中 **1** 個 app 改不到：`#5`；**5** 個未處理：`#10`、`#11`、`#13`、`#17`、`#19`）。

**「目前繞法」判定標準**：

- **繞了**：app 或測試多做了事，原本會碰到這個問題的地方現在照常。
- **沒繞（app 改不到）**：問題在 GPUI 裡面，app 這邊沒有辦法換掉。
- **沒繞（未處理）**：app 沒有處理，接受現況。只是減輕、問題還碰得到的，也算這一種。

「上游」那一欄：2026-12-19 查了 [zed-industries/gpui](https://github.com/zed-industries/gpui)、[zed-industries/zed](https://github.com/zed-industries/zed)（GPUI 以前在這裡）、[longbridge/gpui-kit](https://github.com/longbridge/gpui-kit) 的 issue、PR、文件，也讀了兩邊 main 上的原始碼。那天 crates.io 上最新的還是 `gpui` 0.3.0、`gpui-kit` 1.0.0，所以「只在 main」的修正我們還用不到。寫法：

- **已修（只在 main）**：上游合併了修正，還沒發版。
- **有 issue**：上游有人回報或有 PR，還沒修好。
- **官方寫法**：上游的文件或 API 教的做法。
- **沒找到**：沒有對得上的 issue 或 PR。上游刻意這樣設計的，也寫在這裡。

### 分組總覽

| 分組 | 幾個 | 繞了 | 沒繞 |
| --- | ---: | ---: | ---: |
| [視窗、截圖與 Windows 平台](#視窗截圖與-windows-平台) | 10 | 9 | 1 |
| [繪圖、字型與算圖](#繪圖字型與算圖) | 7 | 5 | 2 |
| [輸入法與鍵盤事件](#輸入法與鍵盤事件) | 7 | 4 | 3 |
| [`gpui-kit` 周邊元件](#gpui-kit-周邊元件) | 6 | 6 | 0 |
| [其他 API 細節與建置相依](#其他-api-細節與建置相依) | 2 | 2 | 0 |
| **合計** | **32** | **26** | **6** |

### 上游查到的

| 上游 | 幾個 | 哪幾個 |
| --- | --- | --- |
| 已修（只在 main） | 4 | #1、#3、#25、#32 |
| 有 issue | 6 | #5、#11、#12、#18、#19、#21 |
| 官方寫法 | 9 | #9、#15、#17、#20、#22、#23、#26、#27、#28 |
| 沒找到 | 13 | #2、#4、#6、#7、#8、#10、#13、#14、#16、#24、#29、#30、#31 |

查到後要處理的事，見「[查上游發現的事](#查上游發現的事)」。

---

## 視窗、截圖與 Windows 平台

| # | crate | 問題 | 目前繞法 | 上游 | 記在哪裡 |
| ---: | --- | --- | --- | --- | --- |
| 1 | `gpui` | Windows 沒有離屏算圖器（`current_headless_renderer()` 回 `None`），`HeadlessAppContext` 拍不到圖 | **繞了**｜開一個藏起來的真視窗，再叫 `render_to_image` | 已修（只在 main）：[gpui#282](https://github.com/zed-industries/gpui/pull/282) 加了 D3D11 的離屏算圖器，只在 `test-support` 等 feature 下有；字不跟機器的 ClearType 設定 | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#33、#34 |
| 2 | `gpui` | `render_to_image()` 要開 `test-support` 才有 | **繞了**｜開 `test-support`，CI 另外檢查正式版沒帶到 | 沒找到：main 上還是只在 `test-support` 下，看起來是刻意的。main 把回傳型別改成 `BgraImage`，升版要跟著改 | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#34 |
| 3 | `gpui_platform_windows` | 藏起來的視窗不套用 `window_bounds`；沒有 API 可以指定縮放 | **繞了**｜自己 `SetWindowPos`，自己送 `WM_DPICHANGED` | 已修（只在 main）：[gpui#350](https://github.com/zed-industries/gpui/pull/350) 建視窗時就用 `window_bounds`；[gpui#551](https://github.com/zed-industries/gpui/pull/551) 加了 `Window::set_bounds`。縮放可以用 0.3.0 就有的 `simulate_window_scale_factor_change`，但要等 #1 的離屏算圖器才拍得到 | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖) |
| 4 | `gpui` | 在 `WindowHandle<V>::update` 裡畫，根 view 已被借走，會 panic | **繞了**｜改用 `AsyncApp::update_window` | 沒找到：上游的測試也用 `update_window`，跟我們一樣 | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)；#34 |
| 17 | `gpui` | 沒有焦點的視窗預設限在約 30 FPS | **沒繞（未處理）**｜`bbs-app` 刻意不關，省電；量效能的程式才關（#79）。只限沒焦點時，畫面沒變本來就不畫，30 只是上限；使用者看不出差別 | 官方寫法：`WindowOptions::inactive_frame_interval` 設成 `None` 就不限（[zed#62628](https://github.com/zed-industries/zed/pull/62628)，0.3.0 就有） | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎) |
| 18 | `gpui_platform_windows` | `show: false` 的視窗不會被叫去畫 | **繞了**｜量效能時把視窗顯示在所有螢幕外面（#78）。螢幕外的視窗改完大小 Windows 不叫它重畫，所以「縮放」要加 `--show` 量（#82） | 有 issue：上游定成設計如此。[gpui#358](https://github.com/zed-industries/gpui/pull/358)（只在 main）讓 cloak 失效：只畫「看得見、沒最小化、沒被 cloak」的視窗。螢幕外的視窗三項都過，不受影響 | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎) |
| 29 | `gpui-kit` | `TitleBar` 預設高 34，125% 時不是整數像素；內距和底框線的地方拖不動 | **繞了**｜高度改成 32，內距移到文字上，拿掉框線 | 沒找到：main 上還是高 34、有內距和底框線 | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#46 |
| 30 | `gpui-kit` | `Dialog` 的遮罩算成拖曳區，對話框開著時標題列三個按鈕失效 | **繞了**｜用 `deferred` 畫標題列 | 沒找到：遮罩算成拖曳區是 [gpui-kit#1865](https://github.com/longbridge/gpui-kit/pull/1865) 刻意加的，沒有人回報按鈕失效 | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#46 |
| 31 | `gpui`、`gpui-kit` | 沒有單一執行個體的功能 | **繞了**｜自己寫 Win32 mutex 加管道 | 沒找到 | [V-09](03-windows-shell-and-ui.md#v-09-單一執行個體做得到嗎)、[ADR 0007](../adr/0007-one-window-per-launch-mode-through-a-win32-mutex-and-pipe.md)；#57 |
| 32 | `gpui_platform_windows`、`gpui-kit` | `show_window_menu` 在 Windows 上沒有做事，自繪標題列按右鍵叫不出系統選單 | **繞了**｜自己 `TrackPopupMenu` | 已修（只在 main）：[gpui#457](https://github.com/zed-industries/gpui/issues/457) 是同一個問題，[gpui#483](https://github.com/zed-industries/gpui/pull/483) 修好。它等輸入處理完才叫 `TrackPopupMenu` | [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#64 |

---

## 繪圖、字型與算圖

| # | crate | 問題 | 目前繞法 | 上游 | 記在哪裡 |
| ---: | --- | --- | --- | --- | --- |
| 5 | `gpui`、`gpui_renderer_d3d11` | 字貼圖用線性取樣，縮放一變顏色差 1～2；標題列的字也會擠動其他字在貼圖裡的位置 | **沒繞（app 改不到）**｜取樣方式寫在 GPUI 的算圖器裡 | 有 issue：[gpui#113](https://github.com/zed-industries/gpui/issues/113) 要求改成最近點取樣，還開著；維護者認為字畫在整數座標上，兩種取樣沒有差別。[zed#57781](https://github.com/zed-industries/zed/pull/57781) 改 macOS 的取樣，沒被合併 | [V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)、[V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)；#56 |
| 6 | `gpui` | `paint_quad` 圓角半徑接近矩形大小時，弧線接不起來 | **繞了**｜改用 `PathBuilder` | 沒找到：0.3.0 的文件寫明半徑超過短邊一半時交會處會變尖，要用 `Corners::clamp_radii_for_quad_size` 收在範圍內 | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎) |
| 7 | `gpui` | 內容遮罩往外取整（`cover_bounds`），125% 時雙色字多蓋一排像素 | **繞了**｜先往內縮 0.25 px | 沒找到：main 上的 `cover_bounds` 沒變，註解寫明是刻意往外取 | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎)；#37 |
| 8 | `gpui` | GPUI 給的 ascent、descent 依平台讀不同的表；使用者的字型拿不到檔案路徑 | **繞了**｜行高從內附的字型檔自己算，使用者選的字型畫在內附字型的格子裡 | 沒找到：沒有人回報各平台行高不同。[gpui#571](https://github.com/zed-industries/gpui/pull/571)（只在 main）加了 `PlatformTextSystem::font_data`，拿得到字型檔的位元組，但從 `cx.text_system()` 叫不到 | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎)、[ADR 0004](../adr/0004-chosen-fonts-are-drawn-in-the-bundled-grid.md)；#31 |
| 9 | `gpui` | 預設開 `calt`，`->`、`!=` 會變成連字 | **繞了**｜自己關掉 | 官方寫法：`FontFeatures::disable_ligatures()`，我們用的就是它。main 上 Windows 預設還多開 `liga`、`clig`（[gpui#430](https://github.com/zed-industries/gpui/pull/430)），升版要再關 | [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎) |
| 19 | `gpui`、`gpui_renderer_d3d11` | 新字第一次算圖約 0.12 ms 一個字，換字級要全部重算 | **沒繞（未處理）**｜dev profile 把 GPUI 幾個 crate 設成 `opt-level = 3`，只是讓 dev 接近 release，新字還是慢。V-04 決定不先把常用字算好 | 有 issue，但講的是記憶體：[gpui#110](https://github.com/zed-industries/gpui/issues/110) 每個字各上傳一次貼圖，[gpui#351](https://github.com/zed-industries/gpui/pull/351) 改成整頁一次，還沒合併。沒找到講速度的 | [V-04](04-runtime-and-performance.md#v-04-自訂-element-的效能和彈性夠嗎)、[V-10](05-dev-and-ai-experience.md#v-10-開發體驗如何) |
| 24 | `gpui` | `all_font_names` 在 Windows 回在地化名稱（細明體，不是 MingLiU）；headless 平台在 Windows 上沒有字型 | **繞了**｜兩種名稱都認得；測試換一種寫法 | 沒找到：main 上還是先回使用者語系的名稱。[gpui#327](https://github.com/zed-industries/gpui/pull/327)、[gpui#312](https://github.com/zed-industries/gpui/pull/312)（只在 main）讓更多字型列得出來，沒改這點 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |

---

## 輸入法與鍵盤事件

| # | crate | 問題 | 目前繞法 | 上游 | 記在哪裡 |
| ---: | --- | --- | --- | --- | --- |
| 10 | `gpui` | 已轉換的組字，游標移到最前面時，GPUI 一律當成在最後（`should_use_ime_cursor_position`） | **沒繞（未處理）**｜游標線畫在最後面，接受現況 | 沒找到：這段是 [zed#46545](https://github.com/zed-industries/zed/pull/46545) 刻意加的，因為日文輸入法有時回報很遠的位置 | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎) |
| 11 | `gpui` | 告訴輸入法的選字窗位置是格子正中間，不是底部 | **沒繞（未處理）**｜微軟注音和 0c輸入法會自己閃開，別的輸入法可能蓋住字，接受現況 | 有 issue：[gpui#165](https://github.com/zed-industries/gpui/issues/165) 是同一個問題，還開著；[zed#67841](https://github.com/zed-industries/zed/pull/67841) 改用 `CFS_EXCLUDE`，還沒合併 | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎) |
| 12 | `gpui` | 沒有「取消組字」的 API | **繞了**｜多登記一個不收文字的輸入處理、維持一格時間，逼輸入法結束 | 有 issue：[gpui#218](https://github.com/zed-industries/gpui/issues/218) 提議加 `Window::cancel_ime`，還在談；[gpui-kit#4181](https://github.com/longbridge/gpui-kit/issues/4181) 在等它 | [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎)；#46 |
| 13 | `gpui` | `accepts_text_input` 只有全開或全關 | **沒繞（未處理）**｜一直開著，微軟注音停在中文模式時，登入前要自己按 Shift 切英文，程式不會幫忙切 | 沒找到 | [附錄：鍵盤](02-input-and-interaction.md#附錄鍵盤11) |
| 14 | `gpui_platform_windows` | `run_foreground_task` 做滿 10 ms 會先處理鍵盤，`WM_CHAR` 落後 | **繞了**｜一般的字在 key down 時送 | 沒找到：main 改寫了這段，行為一樣 | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md)、[附錄：鍵盤](02-input-and-interaction.md#附錄鍵盤11)；#39 |
| 15 | `gpui` | `intercept_keystrokes` 停掉一個鍵，就連快捷鍵也不比對，沒辦法「快捷鍵照跑、只擋 `WM_CHAR`」 | **繞了**｜有名字的鍵在 `intercept_keystrokes` 送；字和保留鍵在 `on_key_down`（比對快捷鍵之後）送或停；dead key、AltGr 走 `WM_CHAR` | 官方寫法：0.3.0 的 `KeystrokeEvent` 有 `input_preference`（[zed#64859](https://github.com/zed-industries/zed/pull/64859)），攔截器分得出 dead key 和 AltGr，Windows 上實測過，見下面。改寫後的問題（停掉就不比對快捷鍵）沒查上游 | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md)；#77 |
| 16 | `gpui-kit` | gpui-kit 在整個視窗綁了 Tab、Shift+Tab、Ctrl+C | **繞了**｜用 `intercept_keystrokes` 搶在前面 | 沒找到 issue。gpui 0.3.0 的 `keymap.rs` 文件寫了別的做法：在更深一層的 `key_context` 重綁，或用 `NoAction` 拿掉 | [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md) |

---

## `gpui-kit` 周邊元件

| # | crate | 問題 | 目前繞法 | 上游 | 記在哪裡 |
| ---: | --- | --- | --- | --- | --- |
| 22 | `gpui-kit` | `SettingField::input` 每打一字就寫入，沒有驗證、沒有地方顯示錯誤 | **繞了**｜位址用 `SettingField::render` 自己放 `Input`，按 Enter 或關掉設定頁才檢查和存 | 官方寫法：[設定頁文件](https://github.com/longbridge/gpui-kit/blob/main/website/component/settings.md)教的就是 `SettingField::render`。[gpui-kit#3099](https://github.com/longbridge/gpui-kit/pull/3099) 只修了數字欄每打一字就改掉的問題 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 23 | `gpui-kit` | 沒有選字型的元件 | **繞了**｜用 `all_font_names` 自己列、自己量 | 官方寫法：[字型文件](https://github.com/longbridge/gpui-kit/blob/main/website/docs/fonts.md)教的就是 `all_font_names` | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 25 | `gpui-kit` | `Dialog` 把 Enter 綁成確定，焦點在「取消」也一樣 | **繞了**｜`on_ok` 回 `false`，再用 `NoAction` 把 Enter 還給有焦點的按鈕 | 已修（只在 main）：[gpui-kit#4554](https://github.com/longbridge/gpui-kit/pull/4554)、[#4854](https://github.com/longbridge/gpui-kit/pull/4854)、[#4864](https://github.com/longbridge/gpui-kit/pull/4864)，跟我們同一招。單行 `Input` 按 Enter 還是會確定 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)、[附錄：貼上](02-input-and-interaction.md#附錄貼上17)、[ADR 0003](../adr/0003-a-paste-belongs-to-its-connection.md) |
| 26 | `gpui-kit` | `DialogClose`、`DialogAction` 會撐滿空間；`Field::error` 只能掛在單一欄位 | **繞了**｜改用一般的 `Button` 加 `window.close_dialog`；整張表單的錯誤自己用 `Alert` 放 | 官方寫法：[對話框文件](https://github.com/longbridge/gpui-kit/blob/main/website/component/dialog.md)的範例就是一般 `Button` 加 `close_dialog`。沒有整張表單的錯誤 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)、[附錄：貼上](02-input-and-interaction.md#附錄貼上17) |
| 27 | `gpui-kit` | 元件預設英文 | **繞了**｜`set_locale("zh-TW")` | 官方寫法：[i18n 文件](https://github.com/longbridge/gpui-kit/blob/main/website/docs/i18n.md)就是 `set_locale` | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎) |
| 28 | `gpui-kit` | 設定頁的元件疊太多層，Windows 1 MB 的主執行緒堆疊會爆 | **繞了**｜堆疊改成 8 MB | 官方寫法：gpui-kit 自己也設 8 MB（[gpui-kit#228](https://github.com/longbridge/gpui-kit/pull/228)），Zed 的 `build.rs` 也是，安裝文件沒提 | [V-08](03-windows-shell-and-ui.md#v-08-gpui-kit-夠做本專案的周邊介面嗎)；#46 |

---

## 其他 API 細節與建置相依

| # | crate | 問題 | 目前繞法 | 上游 | 記在哪裡 |
| ---: | --- | --- | --- | --- | --- |
| 20 | `gpui` | `detach_and_log_err` 要先 `use gpui::TaskExt` 才叫得到，gpui-kit 的範例看不出來 | **繞了**｜自己 `use` | 官方寫法：[GPUI 的 async 文件](https://github.com/zed-industries/gpui/blob/main/docs/src/concepts/async.md)寫了要 `use gpui::TaskExt`；`use gpui::prelude::*` 也有 | [V-07](05-dev-and-ai-experience.md#v-07-能只靠-cratesio-裝起來嗎) |
| 21 | `gpui` | `gpui-macros` 0.3.0 要 rustc 1.100.1，`gpui` 沒宣告 `rust-version`，cargo 不會先警告 | **繞了**｜`rust-toolchain.toml` 鎖 1.100.1 | 有 issue：[gpui-kit#4331](https://github.com/longbridge/gpui-kit/issues/4331) 回報同一件事，[gpui-kit#4332](https://github.com/longbridge/gpui-kit/pull/4332) 只改文件。兩個 repo 到 main 都還沒宣告 `rust-version` | [V-07](05-dev-and-ai-experience.md#v-07-能只靠-cratesio-裝起來嗎) |

---

## 查上游發現的事

這幾件要另外開票處理，這一章只記下來。

- **第 15 件原本的說法錯了，#77 已改寫。** 原本寫「`intercept_keystrokes` 拿不到 `prefer_character_input`，分不出 dead key」。0.3.0 的 `KeystrokeEvent` 就有 `input_preference`，在 Windows 上實測（Parallels 的 Windows 11 VM，commit `7b02c9f`，德文鍵盤）：
  - `^`（dead key）是 `CharacterInput`；接著按的空白鍵、`b` 是 `KeyBindings`（字是 `^`、`^b`）。
  - `AltGr+Q`（`@`）、`AltGr+7`（`{`）是 `CharacterInput`。
  - 一般的 `a` 是 `KeyBindings`。

  所以攔截器分得出 dead key 和 AltGr。字還是沒有改走攔截器，因為保留鍵和輸入法重設那一格還是要靠 `on_key_down`，見 [ADR 0002](../adr/0002-site-keys-first-characters-at-key-down.md)。鍵盤測試的 `interceptors_tell_keys_still_becoming_characters` 會在 GPUI 升版改了這個行為時變紅。
- **升版前要知道的。** gpui-kit 的 main 還鎖 `gpui = "=0.3.0"`，所以 GPUI 的修正要等兩個 crate 都發新版。升上去之後：
  - #1、#3、#32 的繞法可以拿掉。
  - #18 的繞法不受影響：#78 已經從 DWM cloak 改成把視窗放在螢幕外面，#358 只停掉被 cloak 的視窗。升版後跑一次 `cargo measure-performance`，每段都有數字就在第 18 件的「上游」欄記下「升到 x.y.z 後確認過」；印出「Windows drew no frames」就是上游連螢幕外的視窗也不畫了，那時再考慮離屏算圖器。
  - #25 的 `NoAction` 可以拿掉；位址欄靠 `on_ok` 回 `false` 擋 Enter 的那段要留。
  - #2 的截圖型別、#9 的字型功能要改寫法。
- **#17 有現成的開關，決定不關（#79）。** `bbs-app` 開視窗時把 `inactive_frame_interval` 設成 `None` 就不限 30 FPS。2026-12-20 決定維持預設：
  - `gpui` 0.3.0 只在有東西要畫時才出幀（`window.rs` 的 `has_frame_demand`），這個限制只是讓兩幀至少隔 33.3 ms，畫面靜止時關不關都一樣。
  - BBS 一秒變不了幾次，使用者看不出沒焦點時的幀數差別。
  - 關掉只在畫面一直變時多耗電、耗 GPU，換不到看得出的好處。

  以後要改，就是在 `crates/bbs-app/src/titled_window.rs` 的 `options` 加這一行。
- **#5 有證據可以給上游。** [gpui#113](https://github.com/zed-industries/gpui/issues/113) 的維護者認為兩種取樣沒有差別；我們在 CI runner 的軟體算圖上量過：線性取樣 208 個像素不同，只把那一行改成最近點就是 0 個（[V-01](01-rendering-and-testing.md#v-01-能不能不搶焦點地測試和截圖)，CI run 50212540729、50213858420）。
- **gpui-kit 的標題列可能還有一個問題**（不在 32 個裡，沒驗證）：[gpui-kit#4598](https://github.com/longbridge/gpui-kit/issues/4598) 說關閉鈕上緣約 8 px 會被當成調整大小的邊。

---

[← 上一章：05 開發體驗](05-dev-and-ai-experience.md) · [回到總覽](../validation-report.md) · [下一章：07 真人測試和範圍 →](07-manual-checks-and-scope.md)
