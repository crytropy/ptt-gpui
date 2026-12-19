[← 回到驗證報告總覽](../validation-report.md)

# 07｜真人測試和範圍

記錄尚未涵蓋的系統與無障礙邊界，以及真人在實體 Windows 上連線實測的完整紀錄。

**本章內容**：[附錄：無障礙（#23）](#附錄無障礙23) · [附錄：Windows 10（#23）](#附錄windows-1023) · [附錄：第一次連正式站台（#4）](#附錄第一次連正式站台4) · [附錄：手動測試清單（#24）](#附錄手動測試清單24)

---

## 附錄：無障礙（#23）

> **現況（2026-12-18）**：**GPUI 有無障礙的底層，但這個 app 的螢幕報讀器幾乎什麼都讀不到**。

### 調查結果

- `gpui` 0.3.0 內建 AccessKit；在 Windows 上 `gpui_platform_windows` 用 `accesskit_windows` 接到 UI Automation（Windows 給螢幕報讀器用的介面）。元素可以標 `role`、`accessibility_label`，`gpui` 附了一個 `a11y` 範例。
- gpui-kit 1.0.0 帶的 `gpui-component`、`gpui-base` 有 81 個檔案標了 role，按鈕、對話框、核取方塊等都有。
- 我們的程式只有站台清單的按鈕加了 `accessibility_label`。**格子畫面**是自訂的 Element，沒有給任何無障礙資訊，BBS 的內容讀不到。
- 在虛擬機上用 UI Automation 列出 `bbs-app --fake-page` 視窗裡的所有東西，只有三個：「最小化」「最大化」「關閉」。狀態列的「設定」「站台」按鈕也沒有出現。原因沒有查。
- 沒有用「朗讀程式」（Narrator）或 NVDA 實際聽過。

### 範圍說明

要支援的話，至少要讓**格子畫面**把每一列的文字交給 AccessKit，再查狀態列的按鈕為什麼沒出現。這不在 MVP 的範圍內（`docs/spec.md`）。

---

## 附錄：Windows 10（#23）

> **現況（2026-12-18）**：**沒有實際試過**。手邊沒有 Windows 10 的電腦或虛擬機。照程式碼看應該開得起來，條件是 Windows 10 1703（Creators Update）以後。

### 程式碼層面檢查

- `gpui` 的 manifest 宣告支援 Windows 10。
- `gpui_platform_windows` 0.3.0 用的 `IDWriteInMemoryFontFileLoader` 要 Windows 10 1703 以後，所以文字系統在更舊的版本會起不來。
- Windows 11 才有的功能都先看系統版本：視窗外框顏色（22000 以後）、背景材質（22621 以後）、視窗合成屬性（17763 以後）。版本不夠就跳過，不會出錯。
- 我們自己呼叫的 Win32（具名 mutex 和管道、DWM cloak、認證管理員）Windows 10 都有。

### 待驗證項目

Windows 10 上自繪標題列（[V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎)）、Snap Layouts 和輸入法的樣子會不一樣，也還沒看過。有 Windows 10 的電腦時，下載 CI 的 `bbs-app-windows`，跑 `bbs-app.exe --fake-page`，看得到假**頁面**就算開得起來。

---

## 附錄：第一次連正式站台（#4）

> **時間與錄製檔**：2026-12-15，真人用 `ptt-record` 連 `wss://ws.ptt.cc/bbs` 登入，錄製檔在 `recordings/ptt-login.masked.rec`。

- **Origin**：送 `https://term.ptt.cc` 可以連上，也能登入。沒有試其他值，所以不知道站台會不會拒絕別的 Origin。
- **telnet 協商**：站台送 WILL ECHO、WILL SGA，客戶端照規格回 DONT。實際上沒有問題：打的 ID 有回顯，也不用按 Enter 就有反應。
- **錄製檔內容**：登入頁、主選單、我的最愛、八卦板和 C_Chat 的文章列表，加上三篇文章內文，還有看板進場的 ANSI 圖。雙色字只出現在主選單和兩張看板進場圖，文章內文裡沒有。沒有錄到登出。
- **遮罩**：帳號 ID（大小寫各一處）、上次登入 IP、三篇文章作者的發信 IP，都換成一樣寬的 `x`。檔案裡沒有信箱，也沒有私人通知。密碼不在檔案裡，因為錄製檔只有下行，站台也不會回顯密碼。

---

## 附錄：手動測試清單（#24）

> **時間與版本**：2026-12-19，真人在實體 Windows 11 上連正式**站台**走一遍。先用 CI run 50352133395 編的正式版（commit e1a85c4），修了 Alt+F4（#63）之後換 CI run 50435537932（commit 5350a2c）。皆為口頭回報。

| 項目 | 回報 | 細節 |
| --- | --- | --- |
| WebSocket 連上 PTT，登入 → 進看板 → 讀文章 → 推文 → 在 Test 板發文 → 登出 | 成功 | |
| **格子畫面**和中文顯示 | 沒有明顯錯誤 | |
| 微軟注音推文、發文 | 正常 | 其他輸入法沒裝，沒試；細項見 [V-03](02-input-and-interaction.md#v-03-中文輸入法能用嗎) |
| 標題列拖曳、最大化、貼齊 | 正常 | 標題列右鍵沒有系統選單（#64）；見 [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎) |
| 多螢幕 100% 與 150% | 正常 | 見 [V-06](03-windows-shell-and-ui.md#v-06-自繪標題列正常嗎) |
| 關窗前問一次、單一執行個體 | 正常 | e1a85c4 按「取消」後就不再問，#63 修好後重測正常；見 [V-09](03-windows-shell-and-ui.md#v-09-單一執行個體做得到嗎) |
| SSH 加 UTF-8 | 正常 | 主機指紋核對過；見「[附錄：SSH 加 UTF-8（#22）](04-runtime-and-performance.md#附錄ssh-加-utf-822)」 |

---

[← 上一章：06 API 問題清單](06-api-issues.md) · [回到總覽](../validation-report.md)
