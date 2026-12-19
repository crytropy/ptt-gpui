# 站台的鍵排在快捷鍵前面，字在按下時就送

PTT 用 Ctrl+字母和 Tab 當指令，而 gpui-kit 在整個視窗綁了 Tab、Shift+Tab、Ctrl+C。所以**站台**認得的有名字的鍵和 Ctrl+字母，我們用 `App::intercept_keystrokes` 在比對快捷鍵之前就拿走。代價是 Ctrl+Q 不會關程式，Ctrl+C、Ctrl+V 也不能拿來複製貼上。

一般的字在**格子畫面**的 `on_key_down` 就送，不等 Windows 的 `WM_CHAR`。前景工作做滿 10 毫秒後，GPUI 會先處理鍵盤輸入，還排在佇列裡的 `WM_CHAR` 就比較晚。在 Windows 上實測，主執行緒忙的時候快速打 `a`、Enter，送出去的是 Enter、`a`。登入時帳號、Enter、密碼連著打就會壞掉。

只有兩種情況走文字輸入介面（`replace_text_in_range`）：按下時還不知道是什麼字的（AltGr、dead key），和根本沒有按鍵事件的（輸入法確認的字、Alt 加數字鍵盤打的字）。等它送來之前，後面打的一般的字也走同一條路，順序才不會亂。

## Considered Options

- **全部用元件的 `on_key_down`**：排在快捷鍵後面，Tab 和 Ctrl+C 會先被 gpui-kit 拿走。
- **字也用 `intercept_keystrokes`**：它分得出 dead key 和 AltGr，`KeystrokeEvent` 的 `input_preference` 是 `CharacterInput`（在 Windows 11 VM 上實測，見 API 問題清單第 15 件）。但攔截器一停，GPUI 就不比對快捷鍵。保留鍵要等貼上、複製的快捷鍵跑完才停，只能在 `on_key_down`，所以 `on_key_down` 省不掉，字搬過去也沒有比較簡單。另外，輸入法重設的那一格不收文字，`input_preference` 一律是 `KeyBindings`，攔截器要自己看重設的狀態才分得出 dead key（讀原始碼推的）。現在的做法看的是按鍵本身的 `prefer_character_input`，那一格的 dead key 照樣交給文字輸入介面，送來的字被丟掉。
- **字全部等 `WM_CHAR`**：最簡單，也是原本的做法，但上面那個測試 40 次錯 40 次。
- **有名字的鍵也排進 Windows 的訊息佇列**：順序全對，但要自己呼叫 Win32，還要借一個字元碼當記號。

## Consequences

- 輸入法要的鍵在 Windows 上是 `VK_PROCESSKEY`，GPUI 不發按鍵事件，所以不會被這裡拿走。確認的字從 `replace_text_in_range` 進來。組字時輸入法不要的鍵不排隊。微軟注音碰到 Ctrl+X 會先確認組字中的字，再把鍵放過來，所以字在前、鍵在後。如果鍵放過來時還在組字，就丟掉，不送給**站台**。
- 保留鍵有對應的字時（Ctrl+空白鍵、Win+字母），`on_key_down` 要把它停掉，不然 Windows 會再送一個 `WM_CHAR`。只按 Alt 的組合不停，留給 Windows。
- 走文字輸入介面的字後面緊接著有名字的鍵或 Ctrl+字母，主執行緒又剛好在忙，順序還是可能反過來。這是讀原始碼推出來的，AltGr 和 dead key 沒有測。微軟注音測過：主執行緒忙的時候連打「你好」、確認、Enter、上、Ctrl+X，40 次順序都對。別的輸入法沒有測。
- 快捷鍵不要綁單獨一個字：字排在快捷鍵後面，會被搶走。
