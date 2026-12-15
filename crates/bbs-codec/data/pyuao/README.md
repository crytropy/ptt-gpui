# Big5-UAO `b2u` table

`b2u.rs` is the `b2u` table of pyUAO, rewritten as a Rust array. One line per
lead byte (0x81 to 0xFE), one character per trail byte (0x40 to 0x7E, then 0xA1
to 0xFE). No mapping was added, removed or changed.

- Source: <https://github.com/eight04/pyUAO>, file `uao/b2u.py`
- Commit: `13be2837b0ad24cf9324e003c002b5a0a71aba28`
- SHA-256 of `uao/b2u.py`: `d1cf601d216746ce3afc3e186d5d60a914a8441f3ef40a396c14a5b3ac90c3f7`
- License: MIT, copyright (c) 2018 eight; full text in `LICENSE`

To generate it again from a downloaded `b2u.py`:

```
python3 -I generate-b2u.py path/to/b2u.py b2u.rs
```
