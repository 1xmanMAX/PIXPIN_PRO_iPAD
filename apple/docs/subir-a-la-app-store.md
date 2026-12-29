# Subir PinDesk a la App Store sin Mac

GitHub Actions compila la versión de la App Store, la firma con tu cuenta y la sube a App Store Connect
(`.github/workflows/tienda.yml`). Tú haces una vez lo de abajo, todo desde el navegador.

## 1. En developer.apple.com › Account › Identifiers

1. **App Groups**, «+»: `group.io.github.1xmanmax.pindesk`.
2. **App IDs**, «+», tipo *App*, *Explicit*. Estos cinco, cada uno con la casilla **App Groups** marcada y,
   en *Configure*, el grupo de arriba elegido:

| Descripción | Bundle ID |
|---|---|
| PinDesk | `io.github.1xmanmax.pindesk` |
| PinDesk Compartir | `io.github.1xmanmax.pindesk.compartir` |
| PinDesk Widgets | `io.github.1xmanmax.pindesk.widgets` |
| PinDesk Navegador | `io.github.1xmanmax.pindesk.navegador` |
| PinDesk Vista previa | `io.github.1xmanmax.pindesk.vistaprevia` |

El primero, **PinDesk**, lleva marcadas además estas cuatro casillas: **Time Sensitive Notifications**,
**Increased Memory Limit**, **Extended Virtual Addressing** y **Group Activities** (dibujar juntos en una llamada). Sin ellas la firma falla.

## 2. En appstoreconnect.apple.com

1. **Apps › «+» › Nueva app**: iOS, idioma Español, el Bundle ID `io.github.1xmanmax.pindesk` y un SKU
   cualquiera (`pindesk`). El identificador no se puede cambiar después de publicar.
   En su ficha, la política de privacidad es `https://mairumax.me/pindesk-ios-privacidad.html` y la página de
   ayuda (*Support URL*), `https://mairumax.me/pindesk-ios-condiciones.html`.
2. **Usuarios y acceso › Integraciones › Team Keys › Generar clave**, con acceso **Admin** (con uno menor
   puede no dejar firmar en la nube). Se descarga un `.p8`: guárdalo, puede que solo deje bajarlo una vez.

## 3. En GitHub › Settings › Secrets and variables › Actions › New repository secret

| Nombre | Qué se pega |
|---|---|
| `APPSTORE_CLAVE_P8` | El texto entero del `.p8` (ábrelo con el Bloc de notas) |
| `APPSTORE_CLAVE_ID` | El *Key ID* de esa clave |
| `APPSTORE_EMISOR` | El *Issuer ID*, encima de la lista de claves |
| `APPLE_EQUIPO` | El *Team ID*: developer.apple.com › Account › Membership details |

No se los des a nadie ni los escribas en un chat. GitHub no los enseña ni los pasa a copias del repositorio.

## 4. Dos variables más (la pestaña *Variables*, no *Secrets*)

- `PINDESK_CLAVE_ESRI`: la clave del mapa de satélite. El servidor abierto de Esri es para uso personal; una
  app que se vende usa su clave de **ArcGIS Location Platform** (location.arcgis.com, gratis hasta 2 millones
  de trozos de mapa al mes). Sin ella, la versión de la App Store no ofrece el satélite.
- `PINDESK_NUBE_APPLE` = `YES`: la IA grande de Apple (Private Cloud Compute), gratis para ti y para quien usa la app.
  1. Inscríbete en el **App Store Small Business Program** (hace falta, y menos de 2 millones de primeras descargas).
  2. Pide el permiso en developer.apple.com/contact/request/private-cloud-compute/ (con la cuenta titular).
  3. Cuando lo den, márcalo en el App ID **PinDesk** y pon la variable. Antes, la firma fallaría.
  Funciona en TestFlight. Pide iOS 27 y un aparato con Apple Intelligence; cada persona tiene un tope al día que Apple
  no publica. Sin permiso, sin tope o sin iOS 27, contesta la del aparato.

- `PINDESK_ICLOUD` = `YES`: cuando hayas hecho el apartado siguiente.

## 5. Sincronizar con iCloud

1. *Identifiers › iCloud Containers*, «+»: `iCloud.io.github.1xmanmax.pindesk`. **No se puede borrar ni renombrar.**
2. En el App ID **PinDesk**, marca **iCloud** (con *CloudKit*), elige ese contenedor en *Configure*, y marca también
   **Push Notifications** (son los avisos silenciosos con los que iCloud despierta tus otros aparatos).
3. En **icloud.developer.apple.com** › CloudKit Database › ese contenedor › *Development* › Schema: importa
   `apple/docs/icloud-esquema.ckdb`, o crea a mano los tipos `Chat` y `Pieza`, los dos con los mismos tres campos:
   `cabeza` (*Encrypted String*), `datos` (*Encrypted Bytes*) y `fichero` (*Asset*). El fichero trae además
   `cloudkit.share`, el tipo de Apple para las invitaciones: comprueba que sale en la lista. Si la consola no lo acepta
   en el fichero, importa solo los otros dos; Apple crea ese tipo al compartir por primera vez en *Development*.
4. **Deploy Schema Changes** a *Production*. Sin este paso, TestFlight y la App Store dicen que el tipo no existe.
5. La variable `PINDESK_ICLOUD` = `YES`.

Con esto salen dos cosas: **Sincronizar con iCloud** (tus aparatos) y **Chat compartido por iCloud** (con otras
personas, hasta 100, en iPhone y iPad). Lo compartido ocupa el iCloud de quien lo comparte. Para probarlo hacen falta
dos cuentas de iCloud distintas, las dos con la app de TestFlight.

## 6. Subir

*Actions › App Store › Run workflow*, con la versión y **subir** marcado. Sin marcar es un ensayo: compila y
prepara todo, pero no firma ni sube. Al rato sale en **TestFlight**; pruébala en tu iPhone antes de enviarla.
