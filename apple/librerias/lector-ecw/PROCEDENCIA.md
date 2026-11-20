# De dónde sale esta librería

`lector-ecw` es código **propio de PinDesk**, escrito desde cero en noviembre de 2026: una **implementación en sala
limpia a partir de una especificación escrita** (fuentes de esa especificación: documentación pública, la patente
caducada US 6,442,298 y el análisis de archivos).

1. Una primera fase redactó la especificación del formato con palabras propias, con vectores de prueba sintéticos.
2. Esta fase escribió el código **solo a partir de esa especificación**. Quien lo escribió no leyó código fuente de
   ninguna otra implementación de ECW (ni libecwj2 ni el SDK de Hexagon/ERDAS). El prototipo de la primera fase se
   usó solo como caja negra (ejecutándolo) para comparar salidas.

El codificador de rango sigue el algoritmo público de M. Schindler (1997-98). Las pruebas usan solo archivos
sintéticos generados en ellas (`tests/comun`) y los vectores de la especificación; ninguna muestra real va al
repositorio.

Propietaria, todos los derechos reservados.
