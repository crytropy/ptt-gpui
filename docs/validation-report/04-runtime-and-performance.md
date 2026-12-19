[← 回到驗證報告總覽](../validation-report.md)

# 04｜效能和執行

驗證自訂 Element 的效能與雙色字（V-04）、tokio 與 GPUI 共存（V-05）、啟動與記憶體資源用量（V-11），以及備援的 SSH 加 UTF-8 路線。

**本章內容**：[V-04 自訂 Element 效能](#v-04-自訂-element-的效能和彈性夠嗎) · [V-05 tokio 和 GPUI 共存](#v-05-tokio-和-gpui-能共存嗎) · [V-11 資源用量](#v-11-資源用量多少) · [附錄：SSH 加 UTF-8（#22）](#附錄ssh-加-utf-822)

---

## V-04 自訂 Element 的效能和彈性夠嗎？

> **結論**：**可以**（在一台很快的實體電腦上量的，慢的電腦沒有量過）  
> **重點**：規格要求的情境都超過 60 FPS、沒有掉幀，字畫過以後整頁重畫都在一幀內完成。**雙色字做得出來**。

### 關鍵結果：實體電腦（2026-12-17）

使用者照下方「要真人試的」在自己的電腦上量，commit bc69dc7，視窗看得到（`--show`）。AMD Ryzen 7 9800X3D、NVIDIA GeForce RTX 5090，120 Hz，視窗 1920 × 1440、縮放 200%。dev 和 release 各一次，格子裡依序是 dev、release。完整輸出見 [v04-person-windows-physical.txt](../validation/v04-person-windows-physical.txt)。

| 情境 | FPS | 掉幀 | 第一次最慢一幀 | 第一次超過 16.7 毫秒 | 之後：中位數 | 之後：最慢 | 之後超過 16.7 毫秒 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 連續翻頁 | 119.7、119.7 | 0、0 | 14.2、12.9 毫秒 | 0、0 幀（共 28） | 1.4、1.0 毫秒 | 4.8、4.0 毫秒 | 0、0 幀 |
| ANSI 圖（錄製檔） | 119.9、119.9 | 0、0 | 5.8、4.8 毫秒 | 0、0 幀（共 2） | 1.9、1.0 毫秒 | 2.9、1.8 毫秒 | 0、0 幀 |
| ANSI 圖（最密） | 119.9、119.9 | 0、0 | 7.0、3.5 毫秒 | 0、0 幀（共 8） | 4.7、1.4 毫秒 | 6.7、2.2 毫秒 | 0、0 幀 |
| 閃爍 | 119.9、119.9 | 0、0 | 3.5、2.2 毫秒 | 0、0 幀（共 13） | 1.5、0.3 毫秒 | 3.3、1.2 毫秒 | 0、0 幀 |
| 縮放 | 116.6、116.8 | 0、0 | 22.1、21.9 毫秒 | 9、7 幀（共 160） | 2.4、1.8 毫秒 | 5.8、4.6 毫秒 | 0、0 幀 |
| 全是新字 | 16.1、17.1 | 32、29 | 74.6、70.6 毫秒 | 13、13 幀（共 13） | 沒有 | 沒有 | 沒有 |

- 「掉幀」用 1/60 秒算，所以 0 是指跟得上 60 FPS，不是每次 120 Hz 的更新都畫了。
- 縮放時第一次畫的字還是慢，有 7～9 幀超過 16.7 毫秒，但沒有掉幀。
- 「全是新字」是極端情況，規格沒有要求。
- 連續翻頁的第一次沒有超過 16.7 毫秒的幀，所以維持下方的決定：不先把常用字算好。

### 雙色字

**做得出來**。用內容遮罩把同一個字左右各裁一次、畫兩次。依據：

- `crates/bbs-app/tests/screenshot.rs` 的 `the_replayed_pages_with_two_colored_characters_have_the_colors_in_their_snapshots` 和 `both_halves_of_a_replayed_two_colored_chinese_character_have_ink`：在 Windows 上重播錄製檔，七種視窗大小，逐格檢查左右半格的顏色，也檢查兩半都有筆畫。
- [V-02](01-rendering-and-testing.md#v-02-中文字型和格子對得齊嗎) 看過的截圖。
- 「ANSI 圖（最密）」那一列：整頁 920 個都是雙色字，虛擬機裡的中位數是 4～8 毫秒，安靜時沒有掉幀。

### 第一輪，虛擬機（2026-12-17，#15）

#### 指令與量測方式

一個指令量完，印出表格的所有數字，不連**站台**（加 `--release` 量正式版；dev profile 用的是 `opt-level = 3` 那組設定，見 [V-10](05-dev-and-ai-experience.md#v-10-開發體驗如何)；程式在 `crates/bbs-app/src/bin/ptt-performance/`）：

```bash
cargo measure-performance
```

做法：

- 開一個真的視窗，照螢幕更新的節奏，每次更新換一頁。預設把視窗真的顯示出來，但放在所有螢幕外面：位置選在主螢幕旁邊，讓最近的螢幕是主螢幕，縮放比例就跟在主螢幕上一樣；「縮放」情境把視窗變到最大、最小時也一樣。加 `--show` 才放在螢幕上。兩種都用不搶焦點的方式打開。普通的藏起來（`show: false`）不行，Windows 不會叫它畫。
- 為什麼螢幕外的視窗會被畫：[gpui#358](https://github.com/zed-industries/gpui/pull/358)（只在 main）之後，Windows 版只畫「`IsWindowVisible`、沒有最小化、沒被 DWM cloak」的視窗。螢幕外的視窗三項都過。#78 以前預設用 DWM cloak 把視窗隱形，升到含 #358 的版本就一幀都量不到，所以換掉；新舊量法的對照見下方「換量法（#78）」。
- 「一幀的時間」是視窗處理 `WM_PAINT` 花的時間：解碼、更新**畫面模型**、排版、產生畫圖指令、交給顯示卡。縮放時再加上處理 `WM_SIZE` 和它引起的重畫。
- 沒有量到的：顯示卡自己畫完要多久、DWM 合成、螢幕真的亮起來的時間。顯示卡如果跟不上，預期會反映在掉幀上，但沒有試過。
- 「掉幀」是兩次開始畫的間隔裡，少了幾個 1/60 秒。
- 讀 GPUI 0.3.0 的原始碼，它預設把沒有焦點的視窗限制在約 30 FPS。量的時候關掉這個限制，所以數字是有焦點時的能力；`bbs-app` 沒有改這個限制。

| 情境 | 每一幀畫什麼 |
| --- | --- |
| 連續翻頁 | 錄製檔裡的 28 個新**頁面**，照順序重播 |
| ANSI 圖（錄製檔） | 八卦板和 C_Chat 的進場圖輪流 |
| ANSI 圖（最密） | 23 列全是雙色字，每一格每一幀都換顏色 |
| 閃爍 | 23 列全是閃爍的字，每一幀都換字，同時每 0.5 秒消失、出現 |
| 縮放 | 看板列表不變，每一幀視窗寬度變 8 點（640～1280 點來回） |
| 全是新字 | 每一幀 920 個沒畫過的字，13 頁共 11,960 個。這是極端情況，規格沒有要求 |

#### 虛擬機量測數據

機器：Parallels 虛擬機（Windows 11，ARM，4 個執行緒），開在 Apple M5 Pro 的 Mac 上。顯示卡是 Parallels Display Adapter，60 Hz，視窗 1920 × 1440、縮放 200%、隱形。以下兩張表是 commit 91b64ce（#15～#20 都合在一起，也改完 code review）量的，Mac 上沒有別的編譯。dev 和 release 輪流，各三次，格子裡依序是三次的數字。「負載」是虛擬機裡其他程式的處理器用量。完整輸出見 [v04-round1-windows-vm-final.txt](../validation/v04-round1-windows-vm-final.txt)；開發途中量的（commit bc4fbf3）見 [v04-round1-windows-vm.txt](../validation/v04-round1-windows-vm.txt)。

**dev profile（`opt-level = 3`）**：

| 情境 | FPS | 掉幀 | 第一次最慢一幀 | 第一次超過 16.7 毫秒 | 之後：中位數 | 之後：99% | 之後：最慢 | 之後超過 16.7 毫秒 | 其他程式的負載 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 連續翻頁 | 59.8、59.9、60.0 | 2、1、1 | 39.3、30.1、29.3 毫秒 | 3、2、2 幀（共 28） | 3.4、3.4、3.4 毫秒 | 8.3、8.5、8.5 毫秒 | 8.7、9.2、8.8 毫秒 | 0、0、0 幀（共 588） | 1%、1%、3% |
| ANSI 圖（錄製檔） | 60.0、60.0、60.0 | 0、0、0 | 13.4、11.8、13.1 毫秒 | 0、0、0 幀（共 2） | 4.1、4.1、4.2 毫秒 | 5.1、5.0、5.1 毫秒 | 9.4、5.5、5.4 毫秒 | 0、0、0 幀（共 598） | 1%、1%、2% |
| ANSI 圖（最密） | 60.0、60.0、60.0 | 0、0、0 | 12.7、11.7、11.7 毫秒 | 0、0、0 幀（共 8） | 7.6、7.9、8.0 毫秒 | 8.1、8.6、8.7 毫秒 | 8.3、9.0、9.1 毫秒 | 0、0、0 幀（共 592） | 0%、1%、2% |
| 閃爍 | 60.0、60.0、60.0 | 0、0、0 | 6.0、8.1、6.3 毫秒 | 0、0、0 幀（共 13） | 3.4、3.5、3.3 毫秒 | 7.0、7.1、6.9 毫秒 | 8.2、10.7、8.8 毫秒 | 0、0、0 幀（共 598） | 3%、1%、3% |
| 縮放 | 58.8、59.3、59.4 | 15、8、8 | 43.0、56.7、58.9 毫秒 | 18、20、22 幀（共 160） | 2.9、3.0、3.0 毫秒 | 7.4、7.4、7.5 毫秒 | 11.5、12.4、12.2 毫秒 | 0、0、0 幀（共 480） | 16%、18%、17% |
| 全是新字 | 8.4、8.7、8.6 | 73、71、72 | 170.5、157.1、158.2 毫秒 | 13、13、13 幀（共 13） | 沒有 | 沒有 | 沒有 | 沒有 | 18%、17%、17% |

**release**：

| 情境 | FPS | 掉幀 | 第一次最慢一幀 | 第一次超過 16.7 毫秒 | 之後：中位數 | 之後：99% | 之後：最慢 | 之後超過 16.7 毫秒 | 其他程式的負載 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 連續翻頁 | 59.9、60.0、60.0 | 2、0、0 | 29.9、20.9、20.7 毫秒 | 2、2、2 幀（共 28） | 2.7、2.7、2.7 毫秒 | 7.2、7.1、7.2 毫秒 | 7.8、7.5、7.6 毫秒 | 0、0、0 幀（共 588） | 3%、3%、2% |
| ANSI 圖（錄製檔） | 60.0、60.0、60.0 | 0、0、0 | 7.9、7.2、7.0 毫秒 | 0、0、0 幀（共 2） | 3.0、3.0、3.0 毫秒 | 4.9、4.5、5.0 毫秒 | 5.4、5.0、5.4 毫秒 | 0、0、0 幀（共 598） | 2%、3%、2% |
| ANSI 圖（最密） | 60.0、60.0、60.0 | 0、0、0 | 5.7、5.7、5.6 毫秒 | 0、0、0 幀（共 8） | 4.1、4.0、4.0 毫秒 | 4.9、5.2、5.3 毫秒 | 5.5、5.8、6.0 毫秒 | 0、0、0 幀（共 592） | 2%、2%、1% |
| 閃爍 | 60.0、60.0、60.0 | 0、0、0 | 3.4、8.8、3.6 毫秒 | 0、0、0 幀（共 13） | 1.2、1.2、1.2 毫秒 | 4.3、3.4、3.2 毫秒 | 5.7、4.7、4.7 毫秒 | 0、0、0 幀（共 598） | 3%、3%、3% |
| 縮放 | 59.3、58.5、59.4 | 9、19、6 | 56.5、119.0、55.8 毫秒 | 19、26、21 幀（共 160） | 2.0、1.9、2.0 毫秒 | 5.8、5.5、6.1 毫秒 | 9.8、10.7、12.9 毫秒 | 0、0、0 幀（共 480） | 17%、19%、18% |
| 全是新字 | 8.5、9.0、8.5 | 73、66、71 | 167.1、163.1、167.9 毫秒 | 13、13、13 幀（共 13） | 沒有 | 沒有 | 沒有 | 沒有 | 18%、18%、22% |

FPS 和掉幀是整段的。「第一次」是字還沒畫過的那一輪，錄製檔的 ANSI 圖只有 2 幀。

#### 虛擬機觀察、最佳化做法與取捨

- **縮放沒有達到 60 FPS**：dev 58.8～59.4、掉 8～15 幀，release 58.5～59.4、掉 6～19 幀。連續翻頁六次裡有四次掉 1～2 幀。其他三個規格要求的情境都沒有掉幀。
- **字畫過以後皆在一幀內**：六次、五個情境的中位數是 1.2～8.0 毫秒，最慢 12.9 毫秒（門檻 16.7 毫秒）。
- **瓶頸在第一次出現的字**：全是新字時，一頁 920 個字的中位數是 104～113 毫秒，平均一個字約 0.12 毫秒。連續翻頁第一輪每次都有 2～3 幀超過。縮放時格子每變大一級，用到的字都要重新算圖，所以也會掉幀。
- **數字會被別的工作影響，而且影響很大**：Mac 上有別的編譯時量過五次（`v04-round1-windows-vm.txt` 的 Part 2），每次都有情境變差，有四次連字都畫過以後也有很慢的幀。當時只記了頭尾的負載，所以「是別的編譯造成的」是推測。安靜時量的十二次（Part 1 的六次和上面兩張表的六次）沒有再出現這種數字：

| 那一次 | 最差的情境 |
| --- | --- |
| dev 第一次 | 最密的 ANSI 圖掉 44 幀，有一幀 416 毫秒；縮放掉 40 幀 |
| release 第一次 | 縮放掉 46 幀（56.0 FPS） |
| dev 第二次 | 縮放掉 182 幀（47.0 FPS），字都畫過以後有一幀 412 毫秒；錄製檔的 ANSI 圖掉 19 幀，翻頁掉 13 幀 |
| dev 第三次 | 錄製檔的 ANSI 圖掉 81 幀（53.2 FPS），最密的掉 39 幀，縮放掉 72 幀，閃爍掉 8 幀 |
| release 第二次 | 連續翻頁掉 33 幀（57.0 FPS），字都畫過以後有一幀 354 毫秒；錄製檔的 ANSI 圖掉 10 幀 |

- **試過的最佳化**：
  - 把 `gpui_renderer_d3d11`、`gpui_platform_windows` 也設成 `opt-level = 3`，跟原本的輪流各量三次：「全是新字」的中位數從 159、160、166 毫秒變成 112、107、106 毫秒，縮放的掉幀從 26、26、25 變成 9、7、6。字都畫過以後沒有差別。已經加進 dev profile。
  - 用 release，整個程式都最佳化：畫新字還是 104～110 毫秒，縮放也還是掉幀。時間花在哪裡沒有再拆。
- **決定：不先把常用字算好**。理由：
  - 一個字約 0.12 毫秒，Big5 的 5,401 個常用字要在主執行緒算約 0.6 秒。
  - 算好的圖只能用在一種字級。字級跟著視窗大小走，所以視窗一變大小就要重算，最慢的縮放幫不到。
  - 記憶體：200% 縮放時一個字約 46 × 46 像素，每個像素 4 bytes 的話，5,401 個約 46 MB。閒置記憶體的門檻是 150 MB。這是估的，沒有量。
  - 不做的代價：每個視窗、每種字級，一個字慢一次。在虛擬機裡，連續翻頁的第一輪最慢一頁 dev 29～39 毫秒、release 21～30 毫秒，整段掉 0～2 幀。
  - 實體電腦量出來，如果「連續翻頁」的 first time 有超過 16.7 毫秒的幀，而且真人翻頁時感覺得到，再重新考慮。

### 換量法（#78），虛擬機（2026-12-19）

預設量法從 DWM cloak 換成把視窗放在所有螢幕外面（原因見上方「做法」）。在同一台 Parallels 虛擬機上，新舊量法輪流跑：舊的是 commit a0646b5（cloak），新的是 commit 9f97526（螢幕外）。兩個 commit 的畫圖程式一樣，只有量法不同。dev 和 release 各兩輪，順序是 dev 舊、dev 新、release 舊、release 新，再來一輪。兩種量法都印出 `window: 1920x1440 pixels at scale 2, display refresh 60.0 Hz`，所以放到螢幕外面以後縮放沒有變。完整輸出見 [v04-off-screen-windows-vm.txt](../validation/v04-off-screen-windows-vm.txt)。

格子裡依序是兩輪的數字，「→」左邊是 cloak，右邊是螢幕外。

**dev profile**：

| 情境 | 掉幀 | 第一次超過 16.7 毫秒 | 之後：中位數 |
| --- | --- | --- | --- |
| 連續翻頁 | 1、0 → 1、0 | 2、3 → 3、3 幀 | 3.5、3.5 → 3.5、3.5 毫秒 |
| ANSI 圖（錄製檔） | 0、0 → 0、0 | 1、1 → 0、1 幀 | 4.4、4.5 → 4.4、4.4 毫秒 |
| ANSI 圖（最密） | 0、0 → 0、0 | 0、1 → 0、1 幀 | 7.6、8.0 → 7.7、7.9 毫秒 |
| 閃爍 | 0、0 → 0、0 | 0、0 → 0、0 幀 | 4.0、3.8 → 3.8、3.7 毫秒 |
| 縮放 | 16、9 → 17、8 | 19、18 → 25、25 幀 | 3.1、3.1 → 2.7、2.8 毫秒 |
| 全是新字 | 69、67 → 73、68 | 13、13 → 13、13 幀 | 沒有 |

**release**：

| 情境 | 掉幀 | 第一次超過 16.7 毫秒 | 之後：中位數 |
| --- | --- | --- | --- |
| 連續翻頁 | 0、0 → 0、0 | 2、3 → 2、3 幀 | 3.0、2.9 → 2.9、2.8 毫秒 |
| ANSI 圖（錄製檔） | 0、0 → 0、0 | 0、0 → 0、0 幀 | 3.3、3.3 → 3.2、3.2 毫秒 |
| ANSI 圖（最密） | 0、0 → 0、0 | 0、0 → 0、0 幀 | 4.5、4.5 → 4.4、4.4 毫秒 |
| 閃爍 | 0、0 → 0、0 | 0、0 → 0、0 幀 | 1.6、1.6 → 1.6、1.5 毫秒 |
| 縮放 | 9、6 → 9、7 | 19、19 → 25、25 幀 | 2.1、2.2 → 1.6、1.6 毫秒 |
| 全是新字 | 67、68 → 68、67 | 13、13 → 13、13 幀 | 沒有 |

- 縮放以外的五個情境，兩種量法的數字差不多，差異在同一種量法兩輪之間的差異範圍內。
- **縮放不一樣**：螢幕外四次都是第一次有 25 幀超過 16.7 毫秒，cloak 是 18～19 幀；字畫過以後的中位數，螢幕外反而比較快（dev 2.7～2.8 對 3.1 毫秒，release 1.6 對 2.1～2.2 毫秒）。掉幀沒有差別（dev 8～17、release 6～9）。原因沒有查，可能是 DWM 處理螢幕外視窗改大小的方式不一樣。所以以後縮放這一列的新數字不能直接跟 cloak 量的舊表格比。
- V-04 的結論不變：結論看的是實體電腦那張表，那張表是 `--show` 量的，不受換量法影響，不用重量。
- 虛擬機的顯示卡是虛擬的，這裡只比兩種量法彼此的差異，不拿來判斷效能好不好。
- 跑「螢幕外」那次時截了虛擬機的整個桌面：畫面上沒有量測視窗，工作列多一個按鈕。
- **實體電腦也確認過（2026-12-20）**：使用者照下方「要真人試的（#78）」，在「關鍵結果：實體電腦」那台電腦上不加 `--show` 量了一次（commit 285e031，dev）。每個螢幕上都沒看到量測視窗，在記事本打字沒有被打斷。`window:` 那一行是 `scale 2`、120 Hz、`off the screen`，六段都有數字：前四段 118.5～119.9 FPS、0 掉幀、`after that` 都沒有超過 16.7 毫秒的幀。縮放第一輪有 15 幀超過 16.7 毫秒，`--show` 那次是 9 幀；這一點跟虛擬機上的差異放在 #82 一起查。完整輸出見 [v04-off-screen-person-windows-physical.txt](../validation/v04-off-screen-person-windows-physical.txt)。

### 要真人試的（#78）

<details>
<summary>不加 <code>--show</code> 量的時候，看不到視窗、焦點沒被搶（已驗證，2026-12-20）</summary>

2026-12-20 做過一次，結果在上面「換量法（#78）」的最後一點。換一台電腦時照同樣的步驟。

在有 Windows 11 的實體電腦上做（不是 Mac 裡的 Parallels），要有 Git 和 Rust。打開開始功能表的「Windows PowerShell」，整段貼上。第一次要編譯，可能要十幾分鐘；量一次約 1 分鐘：

```powershell
cd $env:TEMP
if (-not (Test-Path ptt-gpui-v04)) { git clone https://github.com/crytropy/ptt-gpui ptt-gpui-v04 }
cd ptt-gpui-v04
git fetch -q origin
git checkout -q --detach origin/main
cargo build --locked -p bbs-app --features performance --bin ptt-performance
Start-Process notepad
Start-Sleep -Seconds 2
.\target\debug\ptt-performance.exe
```

記事本打開以後，在量的那一分鐘裡點一下記事本，一直打字。

成功的樣子：

- 量的時候畫面上（每一個螢幕都算）沒有出現量測的視窗。工作列多一個按鈕是正常的。
- 打的字全部進了記事本，中間沒有被打斷。
- PowerShell 最後印出 6 個情境，最後一個是 `new characters only`；`window:` 那一行寫 `off the screen`，縮放跟你的主螢幕一樣。

看到視窗、字被打斷，或 PowerShell 印出 `could not finish measuring`，把 PowerShell 印的字和看到的情形交給 agent。

</details>

### 已驗證的真人步驟

<details>
<summary>要真人試的（已驗證，2026-12-17、#15）</summary>

2026-12-17 做過一次，結果在上面「關鍵結果：實體電腦」。換一台電腦量時照同樣的步驟。

在有 Windows 11 的實體電腦上做（不是 Mac 裡的 Parallels），要有 Git 和 Rust（能編這個專案就行）。筆電要插電。先關掉其他程式，尤其是正在編譯的。等這些改動合進 `main` 之後，打開開始功能表的「Windows PowerShell」，整段貼上。第一次要編譯，可能要十幾分鐘；量兩次，每次約 1 分鐘：

```powershell
cd $env:TEMP
if (-not (Test-Path ptt-gpui-v04)) { git clone https://github.com/crytropy/ptt-gpui ptt-gpui-v04 }
cd ptt-gpui-v04
git fetch -q origin
git checkout -q --detach origin/main
cargo build --locked -p bbs-app --features performance --bin ptt-performance
cargo build --locked --release -p bbs-app --features performance --bin ptt-performance
$result = Join-Path $env:TEMP 'ptt-gpui-v04.txt'
& {
  git rev-parse HEAD
  (Get-CimInstance Win32_Processor).Name
  .\target\debug\ptt-performance.exe --show
  .\target\release\ptt-performance.exe --show
} | Tee-Object $result
notepad $result
```

跑的時候會依序跳出 6 個視窗，跑兩輪。不要點、不要蓋住、不要最小化，也不要動滑鼠。

成功的樣子：記事本打開，裡面有兩段，一段開頭是 `build: dev profile`，一段是 `build: release`，每段都有 6 個情境，最後一個是 `new characters only`。`graphics:` 那一行是你的顯示卡，沒有寫 `emulated`。少了任何一段就是失敗，把 PowerShell 印的字留下來。

怎麼看結果：

- `paging`、`recorded ANSI art`、`dense ANSI art`、`blinking`、`zooming` 五段都是 59.5 FPS 以上（螢幕超過 60 Hz 時會更高）、`0 dropped`，而且 `after that` 都是 `0 over 16.7 ms`：效能過關，V-04 可以寫「可以」。
- 其他結果：先不下結論，把數字交給 agent。只有 `first time` 慢，就重新考慮要不要先算好常用字；`after that` 也慢，就要找別的原因。
- `new characters only` 一定比較慢，只供參考，不算失敗。
- 前四段的 `other programs` 超過 10% 就不算，關掉別的程式再跑一次。`zooming` 和 `new characters only` 在安靜的虛擬機裡也有 15～20%，不用管。

把記事本的內容交給 agent，由它寫進這一題。

</details>

---

## V-05 tokio 和 GPUI 能共存嗎？

> **結論**：**可以**（第一輪就過）  
> **依據**：CI 的 Windows runner 對本機假伺服器的測試，加上真人在 Windows 11 上連上正式**站台**一次；真人還沒試過重連、睡眠和拔網路線。

### 關鍵結果

- **主執行緒最長卡頓（dev profile）**：四種壓力情境都沒有當掉（Windows 是 CI run 49739551428；macOS 結果不算數，只供對照）：

| 情況 | Windows | macOS |
| --- | ---: | ---: |
| 反覆重連 50 次 | 21 毫秒 | 13 毫秒 |
| 一次送 16 MB | 19 毫秒 | 9 毫秒 |
| 不回話的站台 | 17 毫秒 | 8 毫秒 |
| 沒開的 port | 17 毫秒 | 6 毫秒 |

- **真人試過的（2026-12-16，Windows 11，Parallels 虛擬機，dev 版）**：連正式站台，連得上。只回報了這一件。

### 第一輪（2026-12-16，#10）

#### 做法

- 連線跑在自己的執行緒，裡面有一個單執行緒的 tokio runtime。GPUI 這邊沒有 tokio runtime。
- 收、送是兩條 tokio 的 `mpsc` channel。GPUI 主執行緒用 `cx.spawn` 開一個工作，直接 `await` 收的那條，不用輪詢，也不用轉接：tokio 的 channel 不靠 tokio runtime 也能等。
- 另外有一個只用一次的 `oneshot`，告訴主執行緒「連上了」，不用等站台送第一個字。
- 收到位元組後在主執行緒解碼、更新**畫面模型**，再通知重畫。
- 等連線執行緒結束的 `join` 會卡住呼叫的人，所以放到 GPUI 的背景執行緒等。連線執行緒結束時也不等還在跑的 DNS 查詢（`shutdown_background`）。
- 一次最多處理 4 KB，再大的一包也切開；每次處理完都先繞到 GPUI 的背景執行緒一趟，讓主執行緒去處理按鍵和重畫。沒有這樣做的時候，站台一次送 16 MB 會讓 macOS 的 debug 版卡 1.3 秒。
- 已連線時也可以按重連。舊的工作整個丟掉，還沒顯示的位元組也跟著丟，**畫面模型**清空後才連新的。連線中不能按。
- 連線中就關掉視窗，會馬上放棄連線，不會等到逾時。
- 站台 15 秒沒有回應就放棄。沒有這個上限的話，站台接了連線卻不回話時會一直停在「連線中」，也就不能按重連。

#### 測試

- `crates/bbs-app/tests/reconnecting_on_the_real_event_loop.rs`：用作業系統真正的事件迴圈和藏起來的視窗，對本機假伺服器連線、畫出登入頁、斷線，共 50 次；再讓站台一次送 16 MB（其中一包就有 8 MB），並在第二次送到一半時重連；再連一個不回話的站台和一個沒開的 port，各兩次。同時每 5 毫秒看一次主執行緒有沒有被卡住，卡超過 500 毫秒就紅。每次都會印出最長卡多久。
- `crates/bbs-app/tests/session.rs`：狀態列、手動重連、不自動重連、不自動送東西。用的是 GPUI 的測試排程器。

### 還沒驗到的

- 真人在 Windows 上連著正式站台時按重連、拔網路線、睡眠再醒來。網路斷掉但沒有人通知時，客戶端要等到下次送資料才會發現；程式不防閒置，所以不會自己去試，狀態列會一直寫「已連線」，這時要自己按重連。

---

## V-11 資源用量多少？

> **結論**：**可以**  
> **依據**：真人在實體 Windows 電腦上用正式版連 PTT 量過——視窗 **121～178 ms** 出現，閒置 30 秒後 working set 約 **103 MB**、private 約 **108 MB**，兩個門檻都過。虛擬機上看到「剛下載或剛編好的執行檔第一次開要 1～2 秒」，實體電腦這次沒有遇到；開機後第一次開還沒量。

### 關鍵結果

#### 實體電腦量測（2026-12-18，#59）

使用者的實體 Windows 11 電腦，CI run 50340437532 編的正式版（commit 7efb361），照下方「要真人試的」跑 `measure-start-up.ps1 -Runs 3 -IdleSeconds 30`，連的是設定裡第一個**站台**（PTT），停在登入頁。腳本印出的 commit 是 `7efb36165a9da3e5cad0b7569fc990ca3ffa8f8b`。

| 次 | 視窗出現 | working set | private | 最高 working set |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 178 ms | 103.0 MB | 107.8 MB | 108.8 MB |
| 2 | 121 ms | 103.3 MB | 108.2 MB | 109.4 MB |
| 3 | 132 ms | 103.3 MB | 108.9 MB | 109.6 MB |

- 跟虛擬機不一樣，private 比 working set 大，而且是虛擬機的兩倍（約 108 對 55 MB）。推測是實體顯示卡的驅動程式在這個程式裡配了記憶體，有一部分沒有放在實體記憶體裡；沒有查證。用哪一種算，都在 150 MB 以內。
- `Run 1` 是 178 ms，沒有出現虛擬機上「新檔案第一次開要 1～2 秒」的情況。不知道 `Run 1` 是不是這個檔案下載後第一次開（同一個資料夾已經有 `bbs-app.exe` 就不會重新下載）。

#### 虛擬機量測與執行檔大小總覽

| 項目 | 結果 | 門檻 |
| --- | --- | --- |
| 啟動到視窗出現（連線，檔案已在快取） | 117～146 ms | 冷啟動 1 秒內 |
| 剛放好的執行檔第一次開（`--fake-page`） | 977～1970 ms | 冷啟動 1 秒內 |
| 連線閒置 30 秒後的記憶體 | working set 120～122 MB，private 54～57 MB | 150 MB 以內 |
| release 執行檔，純執行檔 | 34,895,360 bytes（約 33.3 MB） | |
| release 執行檔，內嵌字型後 | 49,112,576 bytes（約 46.8 MB） | |

### 怎麼量的（2026-12-18，#23，commit 401fff1）

機器：Parallels 的 Windows 11 虛擬機（10.0.26300，4 個虛擬核心，16 GB），顯示卡是虛擬的。執行檔是虛擬機裡 `cargo build --release -p bbs-app` 編的 x86_64 版；CI 編的同一個 commit 是 49,115,136 bytes，差 2.5 KB。

- **執行檔大小**：內嵌的字型是 `SarasaMonoTC-Regular.ttf`，14,215,024 bytes，用 `include_bytes!` 原樣放進去。把字型檔換成空檔再編一次，得到「純執行檔」的大小。兩個差 14,217,216 bytes，就是字型加上對齊。
- **啟動時間和記憶體**（`scripts/measure-start-up.ps1`）：它開 `bbs-app.exe`，一直檢查這個程式有沒有看得見、沒被 DWM 藏起來的視窗，計時到視窗出現為止。計時從 PowerShell 叫 `Start-Process` 之前開始，每次檢查之間睡一下，Windows 的計時器約 15.6 ms 一格，所以數字最多多算十幾毫秒。量的是視窗出現，不是第一格畫完；再等一段時間，讀 working set（佔實體記憶體多少）和 private bytes（自己的、不跟別人共用的記憶體），最後結束程式。
- **冷啟動**：每次都是新開的程式，但檔案已經在快取裡，不是開機後第一次開。
- **連線閒置**：agent 不能連真的 PTT，所以在虛擬機裡跑 `cargo run -p bbs-net --example fake-ssh-server`（本機的假 SSH 站台，會送出錄下來的登入頁），把設定檔的第一個**站台**設成它印出來的位址，`APPDATA` 指到一個空資料夾。三次都連上、停在登入頁（假站台記到 `shell`，記錄檔寫 `connection: Connected`）。
- **剛放好的執行檔（2026-12-18，commit 172427b）**：把同一個 `bbs-app.exe` 編好或複製到新的資料夾以後，第一次開要 1970、1931、977 ms，第二次就回到 106～117 ms。這台虛擬機開著 Microsoft Defender 的即時保護，推測是第一次執行時在掃描這個 47 MB 的新檔案，沒有查證。使用者下載新版以後的第一次開會碰到。這幾次只閒置 3 秒，working set 是 130～143 MB，比閒置 30 秒時多 10～20 MB。
- **`--fake-page`（不連線）**：也量了 5 次，視窗出現 115～217 ms，閒置 30 秒後 working set 117.4～117.7 MB，private 54.0～54.2 MB。連線只多了幾 MB。

虛擬機三次連線明細：

| 次 | 視窗出現 | working set | private | 最高 working set |
| --- | ---: | ---: | ---: | ---: |
| 連線 1 | 146 ms | 121.9 MB | 56.9 MB | 128.2 MB |
| 連線 2 | 117 ms | 120.7 MB | 55.1 MB | 126.6 MB |
| 連線 3 | 119 ms | 120.1 MB | 54.4 MB | 126.3 MB |

working set 包含 D3D11、字型這些和別的程式共用的 DLL，所以比 private 大一倍。門檻沒說是哪一種，兩種都在 150 MB 以內。虛擬機的顯示卡是虛擬的，實體顯示卡的驅動程式會用掉多少記憶體、要多久，這裡量不到。

### 要真人試的

> **還沒做的**：最後一段「開機後第一次開」。前面那段 2026-12-18（#59）做完，結果見上方「實體電腦量測」。

照 AGENTS.md，虛擬機的數字不能定案效能的題目，所以要真人在實體電腦上連 PTT 量。2026-12-18 量過一次，結果在上面「實體電腦量測」。要再量就用下面這段。

等這些改動合進 `main` 之後，在有 Windows 11 的實體電腦上做（不是 Mac 裡的 Parallels），要先裝好 `gh` 並用 `gh auth login` 登入。先把開著的 `bbs-app` 都關掉。打開開始功能表的「Windows PowerShell」，整段貼上。它會下載 `main` 最新一次全綠的 CI 編的正式版和量測腳本，開三次 `bbs-app`，每次連上設定裡第一個**站台**，停在登入頁 30 秒，再自己關掉。不用打帳號：

```powershell
cd $env:TEMP
$run = gh run list -R crytropy/ptt-gpui --branch main --event push --workflow ci.yml --status success -L 1 --json databaseId -q '.[0].databaseId'
$folder = "ptt-gpui-v11-$run"
if (-not (Test-Path "$folder\bbs-app.exe")) { gh run download $run -R crytropy/ptt-gpui -n bbs-app-windows -D $folder }
$commit = gh run view $run -R crytropy/ptt-gpui --json headSha -q '.headSha'
$commit
Invoke-WebRequest "https://raw.githubusercontent.com/crytropy/ptt-gpui/$commit/scripts/measure-start-up.ps1" -OutFile "$folder\measure-start-up.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File "$folder\measure-start-up.ps1" -Exe "$folder\bbs-app.exe" -Runs 3 -IdleSeconds 30
```

成功的樣子：先印出一串 40 個字的 commit，再印三行 `Run 1: window appeared after … ms; after 30 s idle: working set …`，每行的 working set 都小於 150 MB，`Run 2`、`Run 3` 的毫秒數小於 1000。剛下載的那次，`Run 1` 可能要 1～2 秒（見上面「剛放好的執行檔」），照實貼回來就好。把 commit 和三行貼給 agent，由它記進這一題。印出 `Close bbs-app first` 就是有 `bbs-app` 還開著，關掉再貼一次。

想量開機後第一次開，就重開機後第一件事貼上面那段，只看 `Run 1` 那一行。

---

## 附錄：SSH 加 UTF-8（#22）

> **日期與路線**：2026-12-18。備援路線：SSH `bbsu@ptt.cc`，UTF-8。做法和原因見 [ADR 0006](../adr/0006-ssh-trusts-the-first-host-key-and-nothing-without-a-file.md) 與 [ADR 0008](../adr/0008-ambiguous-width-characters-take-two-cells.md)。

### 關鍵結果（真人試過的，2026-12-19，#24）

實體 Windows 11，CI run 50435537932 編的正式版（commit 5350a2c），口頭回報：

- 第 1～5 步都成功。第 4 步貼上 `測試😀` 沒有跳「有些字貼不上去」，emoji 在 PTT 變成問號。程式送出的是 UTF-8，換成問號的是站台那一邊，這是推論，沒有查站台的程式碼。
- 清單裡原本沒有 SSH 這一筆，第 1 步原本寫錯，已改成自己新增。
- `ssh-keygen` 印出的指紋：
  - RSA：`SHA256:9/gkjxWjuteMj//K0sRo1gj7h5qTp0HPIH3n7+e3Jqc`
  - ECDSA：`SHA256:3rvcAywUJszX7jPzC3JkbtxqnHiApB4tuwQ3swSYmSo`
  - ED25519：`SHA256:oTf7wY7klc9gi0FHhYQNHQu7aJfYGz/bFLSpdOxhbxg`
- 程式記在 `known_hosts` 的是 `ssh-ed25519` 金鑰，agent 從內容算出 `SHA256:oTf7wY7klc9gi0FHhYQNHQu7aJfYGz/bFLSpdOxhbxg`，跟 ED25519 那一行一樣。log 那一行沒有貼回來。

### 實作與測試

- **連線**：先要 80×24 的 `vt100` pty，成功了才開 shell。用 `russh` 寫的假伺服器測（`crates/bbs-net/tests/ssh.rs`），看得到兩個請求的順序；打的字原樣送出，不做 telnet 的 IAC 處理。
- **解碼**：跟 Big5-UAO 同一套狀態機（ADR 0001），只換「怎麼把幾個位元組湊成一個字」。寬度用 `unicode-width` 0.2 的 `width_cjk()`，再加上 Unicode 16 `EastAsianWidth.txt` 裡標 `A` 的字一律 2 格。
- **寬度模糊的字**：East Asian Width 是 `A` 的字一律佔 2 格，符號（`★☆─“±`）和字母（`α`、`é`、`Ж`、`ˇ`）都一樣，跟 Big5-UAO 路線相同。`width_cjk()` 0.2 把「寬度模糊但屬於字母」的字當成 1 格（它的文件「Rules for determining width」第 6 條），所以另外查 `A` 的表（`crates/bbs-codec/src/east_asian_ambiguous.rs`）。原因在 `docs/adr/0008-ambiguous-width-characters-take-two-cells.md`。
- **打字和貼上**：UTF-8 **站台**的每個字都送得出去，不會跳「有些字貼不上去」。貼上的切塊不會切在一個字的中間。
- **測試**：`crates/bbs-codec/tests/utf8_bytes_to_snapshot.rs`（文字快照、封包在每一個位置切開、包含切在多位元組字中間）、`crates/bbs-app/tests/session/over_ssh.rs`（假 SSH 伺服器送 UTF-8 的**頁面**、打字和貼上送出 UTF-8）。
- **主機金鑰**：第一次連記住，之後變了就拒絕；沒有地方記就不連。PTT 的金鑰指紋找不到站方公開的來源，所以沒有寫死，要真人第一次連的時候核對。

### 已驗證的真人步驟

<details>
<summary>要真人試的（已驗證，2026-12-19、#24）</summary>

agent 不能連正式**站台**，這一段要自己來。等這個改動進 `main`、CI 全綠之後，在有 Windows 11 的電腦上做，要先裝好 `gh` 並用 `gh auth login` 登入。打開開始功能表的「Windows PowerShell」，整段貼上：

```powershell
cd $env:TEMP
$run = gh run list -R crytropy/ptt-gpui --branch main --event push --workflow ci.yml --status success -L 1 --json databaseId -q '.[0].databaseId'
$folder = "ptt-gpui-ssh-$run"
if (-not (Test-Path "$folder\bbs-app.exe")) { gh run download $run -R crytropy/ptt-gpui -n bbs-app-windows -D $folder }
gh run view $run -R crytropy/ptt-gpui --json headSha -q '.headSha'
ssh-keyscan -t ed25519,ecdsa,rsa ptt.cc 2>$null | ssh-keygen -lf -
& ".\$folder\bbs-app.exe"
```

成功的樣子：PowerShell 印出一串 40 個字的 commit（記下來，寫進這份報告），再印出 PTT 的 SSH 金鑰指紋（`SHA256:` 開頭，一種金鑰一行），然後跳出 `ptt-gpui` 的視窗。

1. 打開設定，到「連線」，按「新增站台」：連線方式選 SSH，位址填 `ssh://bbsu@ptt.cc`，編碼選 UTF-8，按「儲存」。清單多一筆，下面寫「SSH・UTF-8」。按它的「連線」。成功：狀態列變成已連線，出現 PTT 的登入頁，中文沒有亂碼，框線對齊。
2. 在 PowerShell 整段貼上，看程式記下的指紋：

   ```powershell
   Select-String -Path "$env:LOCALAPPDATA\ptt-gpui\bbs-app.log" -Pattern 'remembered its SSH host key' | Select-Object -Last 1
   Get-Content "$env:APPDATA\ptt-gpui\known_hosts"
   ```

   成功：記錄檔那一行的 `SHA256:...`，跟一開始 `ssh-keygen` 印出的其中一行一樣。不一樣就是第一次連的時候被攔了：關掉程式，刪掉 `%APPDATA%\ptt-gpui\known_hosts`，不要登入，把兩個指紋告訴 agent。
3. 登入，進看板列表、一個看板、一篇文章。成功：每一**頁**都對齊，跟 WebSocket 那一筆看起來一樣（雙色字只會是單色，這是 UTF-8 的限制）。有希臘字母（`α`）的地方若沒對齊，**截圖**（Win+Shift+S）。
4. 打幾個中文字（例如在搜尋看板時打「八卦」），貼一段有 emoji 的字。成功：打的字正確出現；emoji 不會跳「有些字貼不上去」。
5. 登出，關掉程式。

</details>

---

[← 上一章：03 Windows 視窗和周邊介面](03-windows-shell-and-ui.md) · [回到總覽](../validation-report.md) · [下一章：05 開發體驗 →](05-dev-and-ai-experience.md)
