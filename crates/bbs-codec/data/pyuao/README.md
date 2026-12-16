# Big5-UAO tables

The two tables of pyUAO, rewritten as Rust arrays. Each comes from its own
source file; neither is derived from the other, because both directions map
several entries to one.

- Source: <https://github.com/eight04/pyUAO>
- Commit: `13be2837b0ad24cf9324e003c002b5a0a71aba28`
- License: MIT, copyright (c) 2018 eight; full text in `LICENSE`

| File | Source file | SHA-256 of the source file |
| --- | --- | --- |
| `b2u.rs` | `uao/b2u.py` | `d1cf601d216746ce3afc3e186d5d60a914a8441f3ef40a396c14a5b3ac90c3f7` |
| `u2b.rs` | `uao/u2b.py` | `62f31fb78ffccc1996178594f9a8183167f3a8ee58cde5852e48bbf2f148a6b5` |

`b2u.rs` has one line per lead byte (0x81 to 0xFE), one character per trail byte
(0x40 to 0x7E, then 0xA1 to 0xFE). No mapping was added, removed or changed.

`u2b.rs` has one line per character, sorted by code point. Some characters map
to two ASCII bytes, such as `©` to `c` and a space. One mapping was left out:
U+F8F8 to `00 FF`, which is not text in Big5-UAO. No other mapping was added,
removed or changed.

To generate both again from a folder holding the downloaded `b2u.py` and
`u2b.py`:

```
python3 -I generate-tables.py path/to/folder .
```
