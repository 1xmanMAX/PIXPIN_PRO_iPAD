#!/usr/bin/env python3
# Genera src/texto/tablas.rs:   python3 -I herramientas/generar-tablas.py src/texto/tablas.rs
# Las codificaciones del Anexo D de ISO 32000-1, los nombres de glifo -> Unicode (construidos a partir de los nombres de
# Unicode, con la convención de nombres de glifo de Adobe) y el pliegue de la búsqueda (quitar tildes), de la
# descomposición de Unicode que trae Python (unicodedata).
import sys, unicodedata

salida = sys.argv[1]

nombres = {}
def pon(n, cp):
    nombres.setdefault(n, cp)

# ASCII
ascii_nombres = {
 0x20:'space',0x21:'exclam',0x22:'quotedbl',0x23:'numbersign',0x24:'dollar',0x25:'percent',0x26:'ampersand',
 0x27:'quotesingle',0x28:'parenleft',0x29:'parenright',0x2A:'asterisk',0x2B:'plus',0x2C:'comma',0x2D:'hyphen',
 0x2E:'period',0x2F:'slash',0x30:'zero',0x31:'one',0x32:'two',0x33:'three',0x34:'four',0x35:'five',0x36:'six',
 0x37:'seven',0x38:'eight',0x39:'nine',0x3A:'colon',0x3B:'semicolon',0x3C:'less',0x3D:'equal',0x3E:'greater',
 0x3F:'question',0x40:'at',0x5B:'bracketleft',0x5C:'backslash',0x5D:'bracketright',0x5E:'asciicircum',
 0x5F:'underscore',0x60:'grave',0x7B:'braceleft',0x7C:'bar',0x7D:'braceright',0x7E:'asciitilde',
}
for cp, n in ascii_nombres.items(): pon(n, cp)
for c in range(26):
    pon(chr(65+c), 65+c); pon(chr(97+c), 97+c)

otros = {
 'exclamdown':0xA1,'cent':0xA2,'sterling':0xA3,'currency':0xA4,'yen':0xA5,'brokenbar':0xA6,'section':0xA7,
 'dieresis':0xA8,'copyright':0xA9,'ordfeminine':0xAA,'guillemotleft':0xAB,'guillemetleft':0xAB,'logicalnot':0xAC,
 'sfthyphen':0xAD,'registered':0xAE,'macron':0xAF,'degree':0xB0,'plusminus':0xB1,'twosuperior':0xB2,
 'threesuperior':0xB3,'acute':0xB4,'mu':0xB5,'paragraph':0xB6,'periodcentered':0xB7,'middot':0xB7,'cedilla':0xB8,
 'onesuperior':0xB9,'ordmasculine':0xBA,'guillemotright':0xBB,'guillemetright':0xBB,'onequarter':0xBC,
 'onehalf':0xBD,'threequarters':0xBE,'questiondown':0xBF,'AE':0xC6,'Eth':0xD0,'multiply':0xD7,'Oslash':0xD8,
 'Thorn':0xDE,'germandbls':0xDF,'ae':0xE6,'eth':0xF0,'divide':0xF7,'oslash':0xF8,'thorn':0xFE,
 'nbspace':0xA0,'nonbreakingspace':0xA0,
 'dotlessi':0x131,'Lslash':0x141,'lslash':0x142,'OE':0x152,'oe':0x153,'Dcroat':0x110,'dcroat':0x111,
 'IJ':0x132,'ij':0x133,'kgreenlandic':0x138,'Eng':0x14A,'eng':0x14B,'napostrophe':0x149,'longs':0x17F,
 'Ldot':0x13F,'ldot':0x140,'Hbar':0x126,'hbar':0x127,'Tbar':0x166,'tbar':0x167,'Idotaccent':0x130,
 'florin':0x192,'circumflex':0x2C6,'caron':0x2C7,'breve':0x2D8,'dotaccent':0x2D9,'ring':0x2DA,'ogonek':0x2DB,
 'tilde':0x2DC,'hungarumlaut':0x2DD,
 'endash':0x2013,'emdash':0x2014,'quoteleft':0x2018,'quoteright':0x2019,'quotesinglbase':0x201A,
 'quotedblleft':0x201C,'quotedblright':0x201D,'quotedblbase':0x201E,'dagger':0x2020,'daggerdbl':0x2021,
 'bullet':0x2022,'ellipsis':0x2026,'perthousand':0x2030,'guilsinglleft':0x2039,'guilsinglright':0x203A,
 'fraction':0x2044,'Euro':0x20AC,'euro':0x20AC,'trademark':0x2122,'minus':0x2212,'fi':0xFB01,'fl':0xFB02,
 'ff':0xFB00,'ffi':0xFB03,'ffl':0xFB04,'st':0xFB06,'Ohm':0x2126,'Omega':0x3A9,'Delta':0x394,'mu1':0xB5,
 'infinity':0x221E,'lessequal':0x2264,'greaterequal':0x2265,'notequal':0x2260,'approxequal':0x2248,
 'partialdiff':0x2202,'summation':0x2211,'product':0x220F,'radical':0x221A,'integral':0x222B,'lozenge':0x25CA,
 'arrowleft':0x2190,'arrowup':0x2191,'arrowright':0x2192,'arrowdown':0x2193,'arrowboth':0x2194,
 'degreesign':0xB0,'numero':0x2116,'afii61352':0x2116,'estimated':0x212E,'figuredash':0x2012,'hyphentwo':0x2010,
 'quotereversed':0x201B,'minute':0x2032,'second':0x2033,'exclamdbl':0x203C,'colonmonetary':0x20A1,
 'franc':0x20A3,'lira':0x20A4,'peseta':0x20A7,'dong':0x20AB,'twodotenleader':0x2025,'onedotenleader':0x2024,
 'checkmark':0x2713,'filledbox':0x25A0,'H22073':0x25A1,'whitesquare':0x25A1,'circle':0x25CB,'blackcircle':0x25CF,
 'triagup':0x25B2,'triagdn':0x25BC,'triagrt':0x25BA,'triaglf':0x25C4,'heart':0x2665,'club':0x2663,'spade':0x2660,
 'diamond':0x2666,'universal':0x2200,'existential':0x2203,'emptyset':0x2205,'gradient':0x2207,'element':0x2208,
 'notelement':0x2209,'suchthat':0x220B,'asteriskmath':0x2217,'proportional':0x221D,'angle':0x2220,
 'logicaland':0x2227,'logicalor':0x2228,'intersection':0x2229,'union':0x222A,'therefore':0x2234,'similar':0x223C,
 'congruent':0x2245,'equivalence':0x2261,'propersubset':0x2282,'propersuperset':0x2283,'reflexsubset':0x2286,
 'reflexsuperset':0x2287,'circleplus':0x2295,'circlemultiply':0x2297,'perpendicular':0x22A5,'dotmath':0x22C5,
 'periodcentered.loclCAT':0xB7,'space.tab':0x20,'uni00A0':0xA0,'apostrophe':0x27,'quotesinglebase':0x201A,
 'ampersand.alt':0x26,'Tcommaaccent':0x162,'tcommaaccent':0x163,'Scommaaccent':0x218,'scommaaccent':0x219,
 'Gcommaaccent':0x122,'gcommaaccent':0x123,'Kcommaaccent':0x136,'kcommaaccent':0x137,'Lcommaaccent':0x13B,
 'lcommaaccent':0x13C,'Ncommaaccent':0x145,'ncommaaccent':0x146,'Rcommaaccent':0x156,'rcommaaccent':0x157,
 'commaaccent':0xF6C3,'Lcaron':0x13D,'lcaron':0x13E,'dcaron':0x10F,'tcaron':0x165,
}
for n, cp in otros.items(): pon(n, cp)

diac = {'ACUTE':'acute','GRAVE':'grave','CIRCUMFLEX':'circumflex','TILDE':'tilde','DIAERESIS':'dieresis',
        'RING ABOVE':'ring','CEDILLA':'cedilla','CARON':'caron','MACRON':'macron','BREVE':'breve','OGONEK':'ogonek',
        'DOT ABOVE':'dotaccent','DOUBLE ACUTE':'hungarumlaut','STROKE':'slash','DOT BELOW':'dotbelow',
        'HOOK ABOVE':'hookabove','HORN':'horn'}
for cp in list(range(0xC0, 0x250)) + list(range(0x1E00, 0x1F00)):
    try: un = unicodedata.name(chr(cp))
    except ValueError: continue
    for caso, pre in (('LATIN SMALL LETTER ', False), ('LATIN CAPITAL LETTER ', True)):
        if un.startswith(pre and 'LATIN CAPITAL LETTER ' or 'LATIN SMALL LETTER '):
            resto = un[len('LATIN CAPITAL LETTER ') if pre else len('LATIN SMALL LETTER '):]
            if ' WITH ' in resto:
                letra, d = resto.split(' WITH ', 1)
                if len(letra) == 1 and d in diac:
                    pon((letra if pre else letra.lower()) + diac[d], cp)
greek = {}
for cp in range(0x370, 0x400):
    try: un = unicodedata.name(chr(cp))
    except ValueError: continue
    for pre, cap in (('GREEK SMALL LETTER ', False), ('GREEK CAPITAL LETTER ', True)):
        if un.startswith(pre):
            resto = un[len(pre):]
            tonos = resto.endswith(' WITH TONOS')
            base = resto.replace(' WITH TONOS', '')
            if ' ' in base: continue
            n = base.lower()
            n = {'lamda':'lambda'}.get(n, n)
            if cap: n = n[0].upper() + n[1:]
            if tonos: n += 'tonos'
            pon(n, cp)
pon('sigma1', 0x3C2); pon('theta1', 0x3D1); pon('phi1', 0x3D5); pon('omega1', 0x3D6); pon('Upsilon1', 0x3D2)

def cp_de(n):
    return nombres.get(n)

standard = {
 0x27:'quoteright',0x60:'quoteleft',0xA1:'exclamdown',0xA2:'cent',0xA3:'sterling',0xA4:'fraction',0xA5:'yen',
 0xA6:'florin',0xA7:'section',0xA8:'currency',0xA9:'quotesingle',0xAA:'quotedblleft',0xAB:'guillemotleft',
 0xAC:'guilsinglleft',0xAD:'guilsinglright',0xAE:'fi',0xAF:'fl',0xB1:'endash',0xB2:'dagger',0xB3:'daggerdbl',
 0xB4:'periodcentered',0xB6:'paragraph',0xB7:'bullet',0xB8:'quotesinglbase',0xB9:'quotedblbase',
 0xBA:'quotedblright',0xBB:'guillemotright',0xBC:'ellipsis',0xBD:'perthousand',0xBF:'questiondown',0xC1:'grave',
 0xC2:'acute',0xC3:'circumflex',0xC4:'tilde',0xC5:'macron',0xC6:'breve',0xC7:'dotaccent',0xC8:'dieresis',
 0xCA:'ring',0xCB:'cedilla',0xCD:'hungarumlaut',0xCE:'ogonek',0xCF:'caron',0xD0:'emdash',0xE1:'AE',
 0xE3:'ordfeminine',0xE8:'Lslash',0xE9:'Oslash',0xEA:'OE',0xEB:'ordmasculine',0xF1:'ae',0xF5:'dotlessi',
 0xF8:'lslash',0xF9:'oslash',0xFA:'oe',0xFB:'germandbls',
}
std = [0]*256
for c in range(0x20, 0x7F): std[c] = c
for c, n in standard.items(): std[c] = cp_de(n)
win = [0]*256
for c in range(256):
    if c < 0x20: continue
    try: win[c] = ord(bytes([c]).decode('cp1252'))
    except UnicodeDecodeError: win[c] = 0
win[0x7F] = 0
mac = [0]*256
for c in range(0x20, 256):
    mac[c] = ord(bytes([c]).decode('mac_roman'))
mac[0x7F] = 0; mac[0xDB] = 0xA4; mac[0xF0] = 0
pdfdoc = list(range(256))
for c in range(0x18):
    pdfdoc[c] = c
over = {0x18:0x2D8,0x19:0x2C7,0x1A:0x2C6,0x1B:0x2D9,0x1C:0x2DD,0x1D:0x2DB,0x1E:0x2DA,0x1F:0x2DC,
 0x80:0x2022,0x81:0x2020,0x82:0x2021,0x83:0x2026,0x84:0x2014,0x85:0x2013,0x86:0x192,0x87:0x2044,0x88:0x2039,
 0x89:0x203A,0x8A:0x2212,0x8B:0x2030,0x8C:0x201E,0x8D:0x201C,0x8E:0x201D,0x8F:0x2018,0x90:0x2019,0x91:0x201A,
 0x92:0x2122,0x93:0xFB01,0x94:0xFB02,0x95:0x141,0x96:0x152,0x97:0x160,0x98:0x178,0x99:0x17D,0x9A:0x131,
 0x9B:0x142,0x9C:0x153,0x9D:0x161,0x9E:0x17E,0x9F:0,0xA0:0x20AC,0xAD:0}
for k, v in over.items(): pdfdoc[k] = v

# Pliegue: minúsculas y sin marcas.
pliegue = {}
rangos = list(range(0xC0, 0x250)) + list(range(0x370, 0x400)) + list(range(0x400, 0x500)) + list(range(0x1E00, 0x1F00)) + list(range(0x1F00, 0x2000))
for cp in rangos:
    ch = chr(cp)
    d = unicodedata.normalize('NFD', ch)
    base = ''.join(c for c in d if unicodedata.category(c) != 'Mn').lower()
    if base and base != ch.lower():
        pliegue[cp] = base
extra = {0xDF:'ss',0xC6:'ae',0xE6:'ae',0x152:'oe',0x153:'oe',0xD8:'o',0xF8:'o',0x141:'l',0x142:'l',0x110:'d',0x111:'d',
 0xFB00:'ff',0xFB01:'fi',0xFB02:'fl',0xFB03:'ffi',0xFB04:'ffl',0xFB05:'st',0xFB06:'st',0x131:'i',0x2018:"'",0x2019:"'",
 0x201C:'"',0x201D:'"',0x2010:'-',0x2011:'-',0x2012:'-',0x2013:'-',0x2014:'-',0x2212:'-',0xA0:' ',0x2009:' ',0x202F:' ',
 0x200A:' ',0x2002:' ',0x2003:' ',0x00AD:'', 0x200B:'', 0x0132:'ij', 0x0133:'ij', 0x017F:'s'}
for k, v in extra.items(): pliegue[k] = v

with open(salida, 'w') as f:
    f.write('//! Tablas generadas (no editar a mano): las codificaciones del Anexo D de ISO 32000-1, los nombres de glifo\n')
    f.write('//! de la convención de Adobe (construidos a partir de los nombres de los caracteres de Unicode) y el pliegue de\n')
    f.write('//! la búsqueda (minúsculas y sin tildes, de la descomposición de Unicode).\n\n')
    for nom, t in (('STANDARD', std), ('WIN_ANSI', win), ('MAC_ROMAN', mac), ('PDF_DOC', pdfdoc)):
        f.write(f'pub static {nom}: [u16; 256] = [\n')
        for i in range(0, 256, 16):
            f.write('    ' + ', '.join(str(x or 0) for x in t[i:i+16]) + ',\n')
        f.write('];\n\n')
    items = sorted(nombres.items())
    f.write(f'pub static NOMBRES: [(&str, u32); {len(items)}] = [\n')
    for n, cp in items:
        f.write(f'    ("{n}", {cp}),\n')
    f.write('];\n\n')
    items = sorted(pliegue.items())
    f.write(f'pub static PLIEGUE: [(u32, &str); {len(items)}] = [\n')
    for cp, s in items:
        e = s.replace('\\', '\\\\').replace('"', '\\"')
        f.write(f'    ({cp}, "{e}"),\n')
    f.write('];\n')
print(len(nombres), len(pliegue))
