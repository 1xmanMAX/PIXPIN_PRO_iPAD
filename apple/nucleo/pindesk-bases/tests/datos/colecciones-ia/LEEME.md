# Documentos de prueba de la IA de Colecciones (PT10)

**Todo es inventado**: obras, personas, cifras y fechas. Ningún archivo real de nadie.

Cada documento `docNN-*.txt` va con:
- `docNN-esperado.json`: la colección de destino y las filas correctas (claves = nombres de propiedad; valores en forma
  canónica: opciones por su nombre, números con punto, fechas AAAA-MM-DD, casillas `true`, personas por su nombre);
- `docNN-respuesta.txt`: lo que devuelve el **proveedor falso** de las pruebas, imitando respuestas reales de un modelo,
  incluidas las malformadas (bloque de código, frase delante, comas colgando, comillas tipográficas, respuesta cortada,
  tipos equivocados, opciones mal escritas, claves que no existen).

`PrecisionDeCamposTest` mide la precisión con el falso; `PrecisionConProveedorRealTest` hace lo mismo con DeepSeek o
Claude de verdad si se le da una clave por variable de entorno (si no, se salta). Ver `docs/bases-de-datos/notas-pt10.md`.
