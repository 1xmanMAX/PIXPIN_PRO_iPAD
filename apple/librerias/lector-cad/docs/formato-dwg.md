# Notas del formato DWG (y DXF) para lector-cad

Notas propias, escritas al implementar `lector-cad`, de como se guarda un plano. Las fuentes son solo dos
documentos publicos:

- **[ODA]** Open Design Alliance, *Open Design Specification for .dwg files*, version 5.4.1 (PDF de descarga
  libre en opendesign.com, «guestdownloads»). Los numeros de capitulo de abajo son los suyos.
- **[DXF]** Autodesk, *DXF Reference* (AutoCAD 2012 y posteriores, publica en la ayuda de AutoCAD).

No se ha leido el codigo de ningun otro lector (ni LibreDWG ni opencadcodec). Lo de ACIS (SAT, SAB y el almacen
AcDs de 2013+) esta en `formato-acis.md`. opencadcodec se uso solo como
oraculo de caja negra, desde fuera, para comparar resultados (ver `../verificacion/README.md`).

Donde los ficheros reales no coinciden con [ODA], se dice abajo en **«Lo que dicen los ficheros»**: son cosas
comprobadas con planos de AutoCAD, bit a bit.

## 1. Versiones

Los seis primeros bytes dicen la version: `AC1012` R13, `AC1014` R14, `AC1015` 2000, `AC1018` 2004, `AC1021` 2007,
`AC1024` 2010, `AC1027` 2013 y `AC1032` 2018 (las posteriores siguen usando `AC1032`). `AC1009` y anteriores son
R12 o mas viejos y no se leen como DWG (un R12 en DXF si). Hay tres familias de **contenedor**:

| Versiones | Contenedor | Compresion | Bits de los objetos |
|---|---|---|---|
| R13, R14, 2000 | registros de seccion al principio [ODA 3] | ninguna | R13/R14 o 2000 |
| 2004, 2010, 2013, 2018 | paginas y mapas [ODA 4, 6-8] | LZ77 «2004» [ODA 4.7] | 2004 (2004) o 2007 (2010+) |
| 2007 | paginas con Reed-Solomon [ODA 5] | LZ77 «2007» [ODA 5.10] | 2007 |

De 2007 en adelante las cadenas de cada objeto van en UTF-16 y en un **flujo aparte** al final de sus datos, y los
handles en otro flujo. 2010+ cambia ademas como se guarda el tipo de objeto (2 bits y 1-2 bytes) y el tamano del
flujo de handles va al principio del objeto.

## 2. La lectura bit a bit [ODA 2]

Casi todo va empaquetado en bits, del bit alto al bajo de cada byte; los valores de varios bytes en little-endian.
Los codigos que usa la libreria (`dwg/bits.rs`):

- `B` un bit; `BB` dos; `RC`, `RS`, `RL`, `RD` crudos (8, 16, 32 bits, double).
- `BS` (2 bits: 00 RS, 01 un byte, 10 = 0, 11 = 256), `BL` (00 RL, 01 un byte, 10 = 0), `BD` (00 RD, 01 = 1.0,
  10 = 0.0).
- `DD`: un double con valor por defecto; 00 el defecto, 01 cambia sus 4 bytes bajos, 10 los bytes 5-6 y los 4
  bajos, 11 un RD entero.
- `BT` (grosor) y `BE` (extrusion): desde 2000 un bit a 1 significa «0» y «(0,0,1)».
- `MC` (modular char): 7 bits por byte con el alto de continuacion; en el ultimo byte el bit 0x40 es el signo.
  `MS` igual por palabras de 16 bits (15 utiles). Los tres ejemplos de [ODA 2.6-2.7] estan como prueba.
- `H` referencia: 4 bits de codigo, 4 de largo y el valor en big-endian. Los codigos 6, 8, A y C son relativos al
  handle del propio objeto (+1, -1, +n, -n).
- `TV`: hasta 2004 un BS de largo y bytes en la pagina de codigos del plano; desde 2007 `TU` (BS de caracteres y
  UTF-16) en el flujo de cadenas.
- `CMC`/`ENC` (color): hasta 2000 un BS con el indice. Desde 2004 en las tablas un BS, un BL con el color
  verdadero (byte alto C2 = RGB, C3 = indice, C0/C1 por capa/bloque) y nombres opcionales; en las entidades un BS
  cuyo byte alto lleva banderas (0x8000 sigue un RGB, 0x4000 un handle de color de libro, 0x2000 una
  transparencia).

> **Lo que dicen los ficheros.** `BLL` (2010+) no empieza con el `3B` variable de [ODA 2.4] sino con **3 bits fijos**
> con el numero de bytes. Con el `3B` fallan el tamano del dibujo de reserva de las entidades y la primera variable
> de la cabecera de 2013+.

## 3. R13, R14 y 2000 [ODA 3]

En 0x15 hay un RL con cuantos registros de seccion siguen; cada registro tiene numero (RC), posicion y tamano (RL).
El 0 es la cabecera, el 1 las clases y el 2 el mapa de objetos. Cabecera y clases empiezan con un centinela de 16
bytes y un RL con su tamano. Los objetos estan en posiciones absolutas del fichero.

## 4. 2004, 2010, 2013 y 2018 [ODA 4, 6-8]

- En 0x80 hay 0x6C bytes enmascarados con una secuencia pseudoaleatoria fija (un generador congruencial de
  semilla 1, [ODA 4.1]); desenmascarados empiezan por `AcFssFcAJMB` y dan, entre otras cosas, la direccion del
  **mapa de paginas** (+0x100) y el numero del **mapa de secciones**. El RL de 0x18 dice si el plano esta cifrado
  (bit 1): entonces se devuelve `Error::Cifrado`.
- Las paginas de sistema llevan una cabecera de 0x14 bytes (tipo, tamanos, compresion) y datos LZ77.
- El mapa de paginas son pares (numero, tamano); las direcciones se acumulan desde 0x100. Los numeros negativos son
  huecos (con 16 bytes mas).
- El mapa de secciones describe cada seccion logica (`AcDb:Header`, `AcDb:Classes`, `AcDb:Handles`,
  `AcDb:AcDbObjects`, `AcDb:Template`...): tamano, tamano maximo de pagina, si esta comprimida o cifrada, y sus
  paginas con su posicion dentro de la seccion.
- Cada pagina de datos tiene una cabecera de 32 bytes enmascarada con `0x4164536b ^ su direccion` [ODA 4.6]; de ahi
  sale el tamano comprimido. Las paginas que faltan son ceros.

**LZ77 de 2004** [ODA 4.7]: un largo de literales y despues grupos de (bytes a copiar, distancia hacia atras,
literales) segun el primer byte (0x10, 0x12-0x1F, 0x20, 0x21-0x3F, 0x40-0xFF); 0x11 termina. La distancia cuenta
desde el ultimo byte escrito (se le suma 1) y la copia puede solaparse con lo que se escribe.

## 5. 2007 [ODA 5]

- En 0x80 hay 0x3D8 bytes con **Reed-Solomon (255, 239) entrelazado de factor 3**: el byte j del bloque i esta en
  `j·3 + i`. No hace falta corregir errores: se toman los 239 bytes de datos de cada bloque. Dentro va la
  cabecera del fichero (0x110 bytes, comprimida con la LZ77 de 2007).
- El mapa de paginas y el de secciones son paginas de sistema: datos alineados a 8, repetidos «factor» veces y
  codificados en bloques de 255 entrelazados; la posicion es la de la cabecera mas 0x480.
- Las paginas de datos usan RS (255, 251), entrelazado si la seccion tiene codificacion 4.

**LZ77 de 2007** [ODA 5.10]: literales con un orden de bytes raro y copias con cuatro formas de instruccion segun
el nibble alto del codigo.

> **Lo que dicen los ficheros.**
> - Si el primer codigo es 0x2X, el largo de los primeros literales esta en el **cuarto** byte (indice 3) y los
>   literales empiezan en el quinto; la redaccion de [ODA 5.10] se lee como si fuera el tercero.
> - La tabla de orden de los literales de [ODA 5.10.1] es **recursiva**: cada trozo de mas de un byte se copia a su
>   vez con la fila de su tamano. Un trozo de 16 cambia sus dos mitades de 8; uno de 3 va al reves; uno de 4 o de 8
>   va en orden. Asi un bloque de 32 sale como sus cuatro octetos en orden inverso. Comprobado con los centinelas
>   conocidos de AcDb:Header y AcDb:Classes.

## 6. Clases [ODA 10, 5.8]

Lista de (numero, nombre de aplicacion, clase C++, **nombre DXF**, si es entidad 0x1F2 u objeto 0x1F3). Los
objetos con tipo 500+ se identifican por su clase: `LWPOLYLINE`, `HATCH`, `IMAGE`, `IMAGEDEF`, `LAYOUT`,
`MULTILEADER`, `ARC_DIMENSION`... Desde 2007 los nombres van en el flujo de cadenas de la seccion, que se localiza
con su tamano en bits, como en los objetos.

## 7. El mapa de objetos [ODA 23]

Trozos de hasta 2032 bytes: un RS big-endian con el tamano (que se cuenta a si mismo), pares (MC sin signo del
handle, MC con signo de la posicion) y un CRC. En 2004+ las posiciones son dentro de AcDb:AcDbObjects.

> **Lo que dicen los ficheros.** El handle y la posicion **vuelven a cero en cada trozo** (cada trozo empieza con
> valores absolutos). Acumulandolos a traves de los trozos, como sugiere [ODA 23.1], todo lo que esta despues del
> primer trozo apunta a cualquier sitio.

## 8. La cabecera [ODA 9]

Unas 200 variables en orden fijo con sus diferencias por version. La libreria las recorre todas hasta los
BLOCK_RECORD del modelo y el papel y guarda las que sirven para ver el plano: `$EXTMIN/$EXTMAX` del modelo y el
papel, `$LIMMIN/$LIMMAX`, `$INSBASE`, `$LTSCALE`, `$TEXTSIZE`, `$DIMSCALE`, `$ANGBASE/$ANGDIR`, `$PDMODE/$PDSIZE`,
`$TILEMODE`, `$LUNITS` e `$INSUNITS` (2000+). `$MEASUREMENT` esta aparte, en AcDb:Template [ODA 22]. Desde 2007
los handles van en su propio flujo, salvo `HANDSEED`, que esta en los datos.

## 9. Los objetos [ODA 20]

Cada objeto: MS con su tamano, (2010+) MC con los bits de su flujo de handles, el tipo, (2000-2007) un RL con el fin
de los datos en bits, su handle y sus datos extendidos (EED). Las **entidades** siguen con el dibujo de reserva
(proxy graphics, que se guarda para los tipos que no se interpretan: objetos de Civil 3D y otros), el modo (0 con
dueno, 1 papel, 2 modelo), reactores, diccionario, color, escala y banderas del tipo de linea, del estilo de
impresion y del material, sombras, visibilidad y grosor (un indice en la tabla de grosores normalizados: 0, 5, 9,
13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211 centesimas de mm; 29 por
capa, 30 por bloque, 31 el de por defecto). En el flujo de handles: dueno, reactores, diccionario, capa, tipo de
linea, material, estilo de impresion...

Como los handles van en su propio flujo, de muchas entidades basta leer el principio de sus datos (lo que hace falta
para dibujarlas): el resto se salta sin perder nada.

> **Lo que dicen los ficheros.**
> - En 2004+ las entidades **no tienen** el bit «sin enlaces» (previo/siguiente) que [ODA 20.4.1] pone como comun;
>   solo existe hasta 2000.
> - En 2007+ los registros de las tablas (capa, estilo, tipo de linea, bloque) no llevan las tres marcas (bit 64,
>   BS del indice de xref, bit de dependencia) de [ODA 20.4.54 y siguientes] sino **un solo BS** con todas, como el
>   70 del DXF.
> - INSERT/MINSERT: la cuenta de objetos poseidos (2004+) **solo esta si el INSERT tiene atributos**.
> - MULTILEADER (2010+): el contexto (MLeaderAnnotContext) va incrustado **sin** la cabecera de
>   AcDbObjectContextData (version, «tiene diccionario», «por defecto»); tras el BS de version de la MLEADER
>   empieza directamente con el numero de raices.
> - SPLINE 2013+: el escenario se deduce del parametro de nudos y de las banderas (1 = polos y nudos, 2 = puntos de
>   ajuste).
> - Las capas de R13/R14 llevan un bit de **apagada** (no de encendida) y no tienen grosor.
> - Los bloques anonimos se guardan como `*U`, `*D`, `*X`... sin numero; como en AutoCAD, el lector les pone uno
>   para que no se confundan.

Entidades interpretadas: LINE, POINT, CIRCLE, ARC, ELLIPSE, LWPOLYLINE, POLYLINE 2D y 3D con sus VERTEX (y las
mallas de caras y de M x N), SPLINE, TEXT, MTEXT, ATTRIB, ATTDEF, INSERT, MINSERT, las siete DIMENSION mas
ARC_DIMENSION y LARGE_RADIAL_DIMENSION (con su bloque anonimo, que es lo que se ve), HATCH (contornos de rectas,
arcos, elipses, splines y polilineas; patron y degradado), SOLID, TRACE, 3DFACE, LEADER, MULTILEADER (lineas,
texto o bloque), VIEWPORT, IMAGE (con la ruta de su IMAGEDEF), RAY y XLINE. Lo demas queda como
`Forma::Desconocida` con su nombre DXF y su dibujo de reserva.

### Lo 3D [ODA 20.4]

- **Espesor y extrusion**: LINE (tras sus puntos), POINT, CIRCLE, ARC, SOLID/TRACE y POLYLINE 2D llevan un `BT`
  (espesor) y un `BE` (extrusion); la LWPOLYLINE, un `BD` si su bandera 2 esta puesta. Quedan en `Entidad::tres_d`
  (`Geom3d::Espesor`).
- **REGION, 3DSOLID, BODY y las superficies** (PLANESURFACE, EXTRUDEDSURFACE, LOFTEDSURFACE, REVOLVEDSURFACE,
  SWEPTSURFACE, NURBSURFACE): «vacio» (B), un bit, la version (BS) y el modelo ACIS (version 1: trozos de SAT
  cifrado; version 2: SAB o SAT seguido). En 2013+ vienen vacios y el SAB esta en AcDb:AcDsPrototype_1b por handle.
  Todo en `formato-acis.md`.
- **MESH** (AcDbSubDMesh) no esta en [ODA]. Sus datos van en el orden de sus codigos DXF: version (BS), pliegue de
  fusion (B), nivel de suavizado (BL), vertices (BL + 3BD), la lista de caras (BL + BL: cuantos vertices y cuales),
  aristas (BL + pares de BL) y pliegues (BL + BD). Comprobado con MESH de todas las versiones (R14 a 2018) escritos
  por opencadcodec, igual que su DXF; **no** con un MESH escrito por AutoCAD.
- **ATTRIB/ATTDEF de varias lineas (2018+)** [ODA 20.4.4]: si el tipo de atributo es 2 o 4, sigue un MTEXT
  incrustado y despues la etiqueta y las banderas. El lector toma el MTEXT desde su punto de insercion (como el
  «Embedded Object» del DXF) y lo deja en `Atributo::mtext` solo si cuadra; sin una muestra de AutoCAD con atributos
  de varias lineas, no esta comprobado con ficheros.
- **MPOLYGON** no esta en [ODA]. **Lo que dicen los ficheros** (seis MPOLYGON de un DWG AC1027: cuadrados, uno con
  un hueco, uno con bulto, uno rayado con ANSI31 y uno que se cruza a si mismo; nov-2026): un `BL` de version (1) y
  despues los campos del HATCH con tres diferencias. No lleva el bit de «asociativo» tras el de relleno solido; cada
  contorno es siempre una polilinea **sin** banderas ni objetos de origen (`B` cerrada, `B` con bultos, `BL` cuenta
  y, por vertice, `2RD` y su bulto `BD` si los lleva); y tras los contornos va **un** solo `BS` (el estilo) antes del
  patron (angulo, escala, doble, lineas), no dos. Lo que sigue (color de relleno, desplazamiento, contornos
  degenerados) no se lee. Queda como `Forma::Sombreado`, igual que en DXF; si el patron no cuadra, queda el contorno.
  Comprobado solo con esa muestra de 2013: en otras versiones se aplica el mismo orden sin fichero que lo confirme.

Tablas y objetos: LAYER, LTYPE, STYLE (con la familia TrueType de los datos extendidos de «ACAD», [ODA 20.4.56]),
BLOCK_HEADER (nombre, punto base, xref y, en 2004+, la lista ordenada de sus entidades), LAYOUT e IMAGEDEF.

**Quien es de quien.** En 2004+ cada BLOCK_HEADER lista sus entidades en orden, y cada INSERT y POLYLINE sus
atributos y vertices. Antes se usan el modo (1 papel, 2 modelo) y el dueno del flujo de handles (para las
entidades de los bloques, los VERTEX y los ATTRIB).

## 10. DXF [DXF]

Pares (codigo de grupo, valor). En ASCII, dos lineas por par; en binario, tras el centinela
`AutoCAD Binary DXF\r\n\x1a\0`, un codigo de 2 bytes (1 byte en R12) y el valor segun el rango del codigo
(«Group Code Value Types»: cadenas terminadas en cero, doubles, enteros de 16, 32 y 64 bits, booleanos y trozos
binarios). Secciones HEADER (`$VARIABLE` y sus codigos), TABLES (LAYER, LTYPE, STYLE, BLOCK_RECORD), BLOCKS,
ENTITIES (con `67 = 1` las del papel) y OBJECTS (LAYOUT, IMAGEDEF). Los angulos van en grados, salvo los
parametros de ELLIPSE y el giro de MTEXT. Las POLYLINE llevan sus VERTEX detras hasta SEQEND; los INSERT con
`66 = 1`, sus ATTRIB. Los textos de antes de 2007 estan en la pagina de `$DWGCODEPAGE` (con `\U+XXXX` para lo que
no cabe); desde 2007, en UTF-8.

## 11. Colores

ACI (indice 1-255) con la paleta estandar: 1-9 fijos (rojo, amarillo, verde, cian, azul, magenta, blanco/negro,
gris 128 y gris 192); 10-249 son 24 tonos de 15 grados con cinco brillos (255, 165, 127, 76 y 38) en dos
saturaciones (las impares a media saturacion); 250-255 grises. El 7 es blanco sobre fondo oscuro y negro sobre
claro. Color verdadero: 420 en DXF, el BL del CMC/ENC en DWG.
