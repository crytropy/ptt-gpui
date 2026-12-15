import ast
import sys
import unicodedata

FIRST_LEAD, LAST_LEAD = 0x81, 0xFE
TRAILS = [*range(0x40, 0x7F), *range(0xA1, 0xFF)]


def literal(character):
    if character.isprintable() and not unicodedata.combining(character):
        return f"'{character}'"
    return f"'\\u{{{ord(character):x}}}'"


source_path, output_path = sys.argv[1:]
with open(source_path, encoding="utf-8") as source_file:
    source = source_file.read()
table = ast.literal_eval(source[source.index("{"):])

codes = [
    [lead << 8 | trail for trail in TRAILS]
    for lead in range(FIRST_LEAD, LAST_LEAD + 1)
]
assert set(table) == {code for row in codes for code in row}
assert all(len(text) == 1 for text in table.values())

with open(output_path, "w", encoding="utf-8", newline="\n") as output:
    output.write("[\n")
    for row in codes:
        output.write("[" + ",".join(literal(table[code]) for code in row) + "],\n")
    output.write("]\n")
