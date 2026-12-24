# UTF-8 裡寬度模糊的字一律佔 2 格

UTF-8 **站台**的一個字佔幾格，用 `unicode-width` 0.2 的 `width_cjk()`，再加一條：Unicode 的 East Asian Width 是 `A`（寬度模糊）的字，一律佔 2 格。`width_cjk()` 回 0 的字（組合用的符號、零寬字元）還是不佔格。

`width_cjk()` 0.2 把寬度模糊的符號（`★`、`─`、`“`）當 2 格，但寬度模糊的字母（希臘字母、西里爾字母、有重音的拉丁字母、`ˇ` 這類修飾字母）當 1 格（它的文件「Rules for determining width」第 6 條）。Big5-UAO 路線上這些字都佔 2 格，PTT 的**頁面**也是照 2 格排的，所以照 `width_cjk()` 的話，同一頁在 SSH 和 WebSocket 上會差一格。

`A` 的範圍放在 `crates/bbs-codec/src/east_asian_ambiguous.rs`，是從 Unicode 16.0.0 的 `EastAsianWidth.txt`（`https://www.unicode.org/Public/16.0.0/ucd/EastAsianWidth.txt`）取出所有標 `A` 的範圍、把相連的併在一起。`unicode-width` 0.2.3 用的是 Unicode 18.0.0；2026-12-24 用 `icu_properties` 2.4.0 裡的 18.0.0 資料比過，標 `A` 的字完全一樣，所以不用重新產生。

## Considered Options

- **照 `width_cjk()`**：不用多一張表，但有希臘字母、注音聲調的行會跟 Big5-UAO 路線差一格。
- **有 Big5-UAO 碼的字佔 2 格**：跟 Big5-UAO 路線完全一樣，但規格寫的是「寬度模糊字元」，而且 UAO 沒收的 `A` 字會變 1 格。
- **加一個 crate 查 East Asian Width**（例如 `icu_properties`）：資料比較新，但為了一個屬性多一大包相依。

## Consequences

- 升級 `unicode-width` 到新的 Unicode 版本時，要用同一版的 `EastAsianWidth.txt` 重新產生這張表。
- 私人使用區（U+E000～U+F8FF 等）也是 `A`，所以也佔 2 格。
