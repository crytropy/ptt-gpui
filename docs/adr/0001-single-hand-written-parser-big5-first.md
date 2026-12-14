# 只寫一套自己的解析器，Big5-UAO 優先，不用 vte

PTT 的雙色字把色碼插在一個全形字的兩個位元組中間（`[LeadByte][ESC ... m][TrailByte]`），所以控制序列解析和 Big5 解碼分不開；`vte` 印字時假設 UTF-8，做不到這件事。我們決定在 `bbs-codec` 只寫一套位元組層級的狀態機，Big5-UAO 和 UTF-8 共用，並且第一週就走 WebSocket 加 Big5-UAO 這條正式路線，SSH 加 UTF-8 排到最後當備援。

## Considered Options

- **UTF-8 用 `vte`、Big5 自己寫**：兩套解析器，bug 和畫面快照測試都要兩份，而且生死題 V-02 會先在非正式的編碼上驗。
- **第一週先走 SSH 加 UTF-8**：原本是為了避開對照表的授權問題；查到有 MIT 授權的表之後，這個理由不成立。
- **依賴 `uao-rs` crate**：2020 年後沒有維護，只拿來對答案。

## Consequences

- Big5-UAO 對照表取自 [eight04/pyUAO](https://github.com/eight04/pyUAO)（MIT 授權），`b2u` 和 `u2b` 兩張表都轉成編譯期靜態資料放進 `bbs-codec`。兩張表各自保留，不從一張反推另一張，因為兩個方向各有多對一的映射。
- 表的來源與 MIT 授權聲明要跟著資料檔一起放進 repo。
