# De donde sale lector-nubes

Escrita para PinDesk (27-dic-2026) a partir de las normas y documentos publicos de cada formato. No lleva
codigo de otros, salvo el algoritmo que se dice abajo.

- **LAS** 1.0 a 1.4: la norma de la ASPRS.
- **LAZ**: el algoritmo de LASzip (Martin Isenburg, rapidlasso GmbH; Apache 2.0), reescrito aqui mirando
  LASzip y laz-rs (Thomas Montaigu; Apache 2.0): el descodificador aritmetico, sus modelos y las tablas de
  contextos por retorno son los suyos. Hay que nombrarlos en las licencias de la app.
- **E57**: ASTM E2807. **PLY**: Stanford. **PCD** y LZF: Point Cloud Library y libLZF.
- **PTS/PTX**: Leica. **splat/spz**: antimatter15 y Niantic. **glTF**: Khronos. **3MF**: 3MF Consortium.

Los ficheros de `tests/muestras` son de las pruebas de las-rs, laspy, laz-perf, e57 (MIT/BSD/Apache), PCL (BSD) y
las muestras de glTF de Khronos. Las pruebas contrastan cada punto con las bibliotecas `las` y `e57`, que no van
en la app.
