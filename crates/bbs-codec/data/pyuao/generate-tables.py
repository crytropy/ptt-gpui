import ast
import pathlib
import sys
import unicodedata

FIRST_LEAD, LAST_LEAD = 0x81, 0xFE
TRAILS = [*range(0x40, 0x7F), *range(0xA1, 0xFF)]
NOT_TEXT = {"\uf8f8": b"\x00\xff"}


def literal(character):
    if character.isprintable() and not unicodedata.combining(character):
        return f"'{character}'"
    return f"'\\u{{{ord(character):x}}}'"


def read_table(path):
    source = path.read_text(encoding="utf-8")
    return ast.literal_eval(source[source.index("{"):])


def write_rows(path, rows):
    with open(path, "w", encoding="utf-8", newline="\n") as output:
        output.write("[\n")
        output.writelines(f"{row},\n" for row in rows)
        output.write("]\n")


source_folder, output_folder = map(pathlib.Path, sys.argv[1:])

b2u = read_table(source_folder / "b2u.py")
codes = [
    [lead << 8 | trail for trail in TRAILS]
    for lead in range(FIRST_LEAD, LAST_LEAD + 1)
]
assert set(b2u) == {code for row in codes for code in row}
assert all(len(text) == 1 for text in b2u.values())
write_rows(
    output_folder / "b2u.rs",
    ("[" + ",".join(literal(b2u[code]) for code in row) + "]" for row in codes),
)

u2b = read_table(source_folder / "u2b.py")
assert all(len(text) == 1 and not text.isascii() for text in u2b)
assert all(len(code) == 2 for code in u2b.values())
assert NOT_TEXT.items() <= u2b.items()
write_rows(
    output_folder / "u2b.rs",
    (
        f"({literal(text)},[0x{code[0]:02x},0x{code[1]:02x}])"
        for text, code in sorted(u2b.items())
        if text not in NOT_TEXT
    ),
)
