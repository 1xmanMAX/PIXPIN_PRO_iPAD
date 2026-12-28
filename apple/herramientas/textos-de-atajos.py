# Apple rechaza la app (90626) si el texto de un atajo de Siri nombra a Apple.
# Mira titulos, descripciones, parametros y frases. Desde `apple/`; callado = bien.
import pathlib
import re
import sys

TEXTO = r'"((?:[^"\\]|\\.)*)"'
SITIO = re.compile(
    r'(?:IntentDescription\(|LocalizedStringResource\s*=|TypeDisplayRepresentation\s*=|@Parameter\(|'
    r'requestValueDialog:|shortTitle:|Summary\(|DisplayRepresentation\(title:|phrases:)[^"]{0,60}' + TEXTO)
malos = []
for f in [*pathlib.Path("app/Sources").rglob("*.swift"), *pathlib.Path("xcode").rglob("*.swift")]:
    s = f.read_text(encoding="utf-8")
    if "AppIntent" not in s and "AppShortcut" not in s:
        continue
    for m in SITIO.finditer(s):
        if re.search(r"apple|siri", m[1], re.I):
            malos.append(f"{f}:{s.count(chr(10), 0, m.start()) + 1}: {m[1]}")
if malos:
    print("::error::Un atajo nombra a Apple o a Siri y Apple rechaza la app:", *malos, sep="\n")
    sys.exit(1)
