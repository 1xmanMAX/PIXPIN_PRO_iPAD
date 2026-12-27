# Sincronizar más rápido y sin quedarse a medias (27-dic-2026)

Lo que pidió el usuario: que con Android deje de fallar, que lo primero sean las tareas y que no sea lento.

## Lo que se vio en su iPhone

Vuelta con el Android: 37,1 s y cortada, tres veces seguidas («failed to fill whole buffer»).

| Fase | Tiempo | Qué hacía |
|---|---|---|
| Saludo y catálogo | 0,6 s | |
| Inventarios y diferencias | 7,0 s | comparar los mensajes de 27 chats |
| Aplicar | 0,7 s | juntar lo que cambió |
| Archivos | 17,4 s | releer 836 MB para comprobarlos |
| Cierre | 11,5 s | volver a preguntar lo mismo y guardar lo acordado |

Ningún chat salió «sin cambios»: tocaba la verificación entera del día y, como la vuelta moría antes de acabar,
**se repetía entera cada vez**.

## Por qué fallaba

- «failed to fill whole buffer» es que el otro aparato **cerró la conexión**. En Android, cualquier fallo de disco al atender
  (un archivo que no se puede leer o escribir) se trataba como un corte de red: cerraba sin decir nada.
- La vuelta va siempre en el mismo orden, así que moría siempre en el mismo sitio y lo de detrás no llegaba nunca.
- Un «no puedo» del otro con un solo archivo también paraba la vuelta entera.

## Reglas nuevas

1. **Las tareas, lo primero.** Los chats con listas de tareas van delante y se enseñan en cuanto están iguales, sin esperar al
   resto (`Hito::Tareas`). Después los mensajes de todos (`Hito::Mensajes`), luego los archivos pequeños y al final lo pesado.
2. **Un corte no tumba la vuelta** (`tras_corte.rs`). Se vuelve a conectar y se sigue. Lo que corta dos veces se aparta, se
   pasa lo demás y se dice qué quedó fuera; en la vuelta siguiente se intenta otra vez.
3. **Un «no puedo» solo salta ese archivo o ese chat.**
4. **Cerrar sin volver a preguntar.** Si en un chat no hubo nada que juntar, se cierra con lo que ya se sabía. Lo que alguien
   toque mientras tanto sale en la vuelta siguiente: el cursor que se guarda es el de antes de mirar.
5. **La verificación entera, al final.** Una vez al día, con todo ya pasado, y nunca en la vuelta que alguien espera delante.
6. **Los archivos pequeños, sin esperar uno a uno.** Se piden 32 de seguido y luego se leen las respuestas. No cambia el
   protocolo: quien responde ya leía en orden, así que un PinDesk de antes lo entiende igual.

Lo que no se toca: el orden de los bytes, el cifrado, el sello de lo acordado y las reglas de fusión.

## Medido

Dos aparatos de prueba con el protocolo de verdad y una red simulada (`diario_de_verdad/medir.rs`): 27 chats, 300 fotos de
60 KB. No es una Wi-Fi: sirve para comparar, no como cifra de un aparato real.

| Primera vuelta | Antes (una a una) | Ahora (seguidas) |
|---|---|---|
| 5 ms de retraso en cada sentido, total | 20,4 s | 12,8 s |
| … solo los archivos | 9,5 s | 2,8 s |
| 20 ms de retraso, total | 44,2 s | 19,2 s |
| … solo los archivos | 28,9 s | 4,2 s |

- Sin cambios: 0,2 s (5 ms) y 0,5 s (20 ms).
- Un mensaje nuevo el día que toca verificar: se ve a los 0,9 s (5 ms) o 1,4 s (20 ms); lo demás es la verificación, detrás.

## Seguir al salir (iPhone y iPad)

`SeguirAlSalir.swift`. iOS duerme una app a los ~30 s de salir. Con un sonido en silencio en marcha sigue despierta los minutos
elegidos (No, 5, 10 o 30; de entrada, 10) y sincroniza como abierta. Se para con la batería por debajo del 15 % sin cargar y en
bajo consumo. Si el usuario quita la app del selector, iOS la cierra: eso no se puede evitar. En la versión de la tienda no
está: la App Store no lo admite.

## En cada sistema

- **iPhone, iPad, Mac, Windows**: el mismo núcleo (`pindesk-sincro`), con todo lo de arriba.
- **Android**: un fallo de disco se contesta como error en vez de cerrar la conexión; lo que no se puede leer no cuenta como suyo
  y no para el chat. Y se presenta con su modelo en vez de «Este aparato».
- **Linux**: la app nativa aún no tiene sincronización (ni grupo, ni red). Es trabajo aparte.
