# Manual: marcadores con nombre y vínculos entre zonas, para Android, Windows, Linux y el Mac

Hecho en iPhone/iPad en la versión 102 (1-ene-2027). Ninguna de las dos cosas cambia el formato de lo que ya viaja:
una versión que no las conoce no pierde nada.

## 1. El nombre de un marcador

- Va **en el mismo trozo que el emoticono**, separado por `U+2063` (un signo que no se ve):
  `id:x:y:🔖<U+2063>Tema 1`. Vale para `.marcas` (PDF, hojas, lienzos, textos) y para el campo `nombre` de los
  marcadores de planos y modelos (`.vistas.json`).
- Por qué ahí y no en `.vistas.json`: Android y Windows reescriben ese fichero y tiran lo que no entienden; el
  emoticono, en cambio, todas las versiones lo guardan entero («lo que queda de la línea es suyo»).
- Sin `|` ni saltos de línea, 60 letras como mucho. Las cuentas: `pindesk_motor2d::marcas`
  (`emoji_y_nombre`, `con_nombre`, `SEPARA_EL_NOMBRE`).
- El verde de la voz (🟢) no lleva nombre: se reconoce comparando el emoticono.
- **Dónde se ve**: en la lista (⋯ → Cambiar el nombre; ordenar por su sitio o por nombre), en una pestaña al lado de
  su hoja, debajo de su miniatura, junto a su redondel en el lienzo y en la página web exportada.

## 2. Los vínculos

- Cada zona es un **rectángulo transparente** del dibujo (`strokeColor` con alfa 0, sin relleno) con
  `enlace = pindesk-vinculo:<par>:<a|b>:<1|2>`. `a` es la salida y `b` la llegada; `1`, de ida; `2`, de ida y vuelta.
- Las dos zonas comparten `par`. En un PDF cada una va en la tinta de **su hoja**: se buscan por `par` en todas, así
  que reordenar las hojas no rompe el vínculo.
- Si se tocó un elemento en vez de arrastrar, la zona va en su grupo (`groupIds`) y lo sigue al moverlo.
- Quien pinta el icono azul de «zona mandada al chat» tiene que **saltarse** los enlaces con ese prefijo.
- Las cuentas: `pindesk_motor2d::vinculo`. Lo que pide la pantalla: `pixpin-nucleo/src/vinculos.rs`.

### Al exportar

| Formato | Cómo sale |
|---|---|
| HTML | `<a data-va="<par>-b"><rect data-pv="<par>-a"/></a>` dentro del SVG; el guion de `armazon.js` lleva la vista |
| PDF | Enlaces internos del PDF, a la hoja y al sitio de la otra zona |
| SVG | El mismo `<a href="#pv-…">` |
| `.pindesk` | Tal cual: se sigue pudiendo editar |
| PNG, JPG | No hay enlaces en una foto |

No sale en planos, modelos, hojas de cálculo ni páginas web, ni al anotar una captura o un pin (salen como foto).
