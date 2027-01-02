# PinDesk — English strings.

app-nombre = PinDesk


resultado-copiar = Copy
resultado-guardar-como = Save as…
resultado-guardar = Save
resultado-descartar = Discard

error-otra-instancia = PinDesk is already running.
error-atajo-ocupado = Could not register { $atajo }: another application is using it.

captura-guardada = Screenshot saved to { $ruta }
captura-fallo = Could not capture the screen: { $motivo }
captura-fallo-titulo = Screenshot failed
captura-fallo-detalle = Please try again. If it keeps happening, the details are in the PinDesk log.
captura-cerrada-sola = The screenshot wasn't responding and closed by itself so PinDesk keeps working.

barra-copiar = Copy
barra-guardar = Save
barra-guardar-como = Save as…
barra-descartar = Discard

pin-no-encontrado = Not found

pin-copiar = Copy
pin-guardar-como = Save as…
pin-abrir-ubicacion = Open file location
pin-tamano-original = Original size
pin-grupo = Group
pin-sin-grupo = No group
pin-color-rojo = Red
pin-color-naranja = Orange
pin-color-ambar = Amber
pin-color-verde = Green
pin-color-cian = Cyan
pin-color-azul = Blue
pin-color-violeta = Violet
pin-color-rosa = Pink
pin-ocultar-grupo = Hide this group
pin-cerrar = Close
pin-eliminar = Delete from store…
pin-eliminar-confirmar = This will permanently delete it from the store. Are you sure?
grupos-ocultos = Hidden groups

capa-guardar-titulo = Screen annotation
capa-guardar-pregunta = Keep the drawing as a pin?
pin-reproducir = Play
pin-pausar = Pause
pin-sonido = Sound
barra-todo = Select all
pin-sin-codec = no video codec
comando-capturar-region = Capture
comando-capturar-y-copiar = Capture and copy
comando-capturar-con-scroll = Scrolling capture
comando-cuentagotas = Colour picker
comando-pinear = Crop and pin
comando-pinear-en-vivo = Live pin (watch an area live)
comando-pinear-portapapeles = Pin what you copied
comando-anotar = Annotate the screen
comando-anotar-congelada = Annotate a screenshot
comando-abrir-chat = Open the project chat
comando-abrir-ajustes = Settings
comando-salir = Quit
comando-alternar-pines = Hide or show pins
comando-restaurar-ultimo-pin = Reopen last closed pin
comando-cerrar-todos-los-pines = Close all pins
comando-ventana-encima = Keep the window under the pointer on top
comando-copiar-texto = Copy text from an area
comando-capturar-y-anotar = Capture and annotate
comando-capturar-ultima-region = Repeat last capture
comando-grabar-gif = Record an area as GIF

# The GIF recording bar (P5b).
grabar-empezar = Record
grabar-parar = Stop
grabar-pausa = Pause
grabar-seguir = Resume
grabar-cerrar = Close
grabar-por-segundo = { $ritmo }/s
grabar-cuenta-atras = { $segundos }...

# La captura larga a mano (scroll.rs)
larga-listo = Done
larga-cancelar = Cancel
larga-auto = Auto-scroll
larga-auto-parar = Stop
larga-pista = Scroll with the wheel; Enter to finish
larga-rapido = Too fast: scroll back a little
larga-lleno = Height limit reached
larga-fin-pagina = End of the page
larga-alto = { $px } px

# The editor that opens when recording stops (P5b.4).
editor-ver = Play
editor-pausar = Pause
editor-anterior = Previous
editor-siguiente = Next
editor-velocidad = { $veces }x
editor-guardar = Save
editor-guardado-rapido = Quick
editor-copiar = Copy
editor-descartar = Discard

# Click-through pins (P1.4).
comando-alternar-paso-de-clics = Let clicks pass through pins
pin-dejar-pasar-clic = Let clicks pass through

# Muting the shortcuts for a while (P1.7).
comando-silenciar-atajos = Mute the shortcuts
bandeja-silenciada = PinDesk — shortcuts muted
aviso-atajos-silenciados = Shortcuts muted
aviso-atajos-silenciados-detalle = Turn them back on from this same menu.
aviso-atajos-activos = Shortcuts active
aviso-atajos-activos-detalle = { $cuantos } shortcuts respond again.

# Delayed capture (P2.1).
comando-capturar-con-retardo = Capture after a countdown
cuenta-atras-cancelar = Esc to stop

# Pinning the Explorer selection (P1.6).
comando-pinear-seleccion = Pin the Explorer selection

# The settings window (P6).
ajustes-pestana-dibujo = Drawing
ajustes-iman = Snap to notable points
ajustes-iman-esquinas = Corners and endpoints
ajustes-iman-medios = Midpoints
ajustes-iman-centros = Centres
ajustes-iman-radio = Grab distance (px)
ajustes-idioma = Language
ajustes-idioma-sistema = Same as Windows
ajustes-arranque = Start with Windows
ajustes-nivel-auto = Automatic
ajustes-nivel-completo = Full
ajustes-nivel-ligero = Light
ajustes-ahorro-siempre = Always
ajustes-ahorro-nunca = Never
ajustes-pdf-aligerar = Make PDFs lighter when added to the chat
ajustes-pdf-nivel-sin-perdida = Exact
ajustes-pdf-nivel-equilibrado = Medium
ajustes-pdf-nivel-pequeno = Small
ajustes-pdf-nivel-extremo = Max
ajustes-sin-atajo = No shortcut
ajustes-pulsa-combinacion = Press the combination…
ajustes-choca = duplicate

# Reading the text of a pin (P4.2).
pin-copiar-texto = Copy the text in the image

# Opening an image pin in the editor canvas.
pin-abrir-en-lienzo = Open in canvas
pin-congelar = Freeze as image
pin-manejar = Control remotely
pin-dejar-de-manejar = Stop controlling remotely

# Pages of a pinned PDF.
pin-pagina-siguiente = Next page
pin-pagina-anterior = Previous page
pin-extraer-pagina = Extract this page as a pin
pin-extraer-todas = Extract every page
aviso-paginas-extraidas = Pages extracted
aviso-paginas-extraidas-detalle = { $hechas } of { $total }. The rest were left out so the screen stays usable.
chat-titulo = Projects
chat-sin-proyectos = No projects yet
chat-elige-proyecto = Pick a project to see it
chat-hojas = { $cuantas ->
    [one] 1 sheet
   *[other] { $cuantas } sheets
  }
chat-sin-mensajes = Nothing in this project yet
chat-clase-imagen = Image
chat-clase-archivo = File
chat-clase-voz = Voice note
chat-clase-dibujo = Drawing
chat-clase-pagina = Page
chat-clase-proyecto = Project
chat-clase-miniapp = Mini app
chat-escribe = Write something…
# The chat, like PinDesk Android's (guardados/MensajesActivity.kt).
chat-elegidos = { $n ->
    [one] 1 selected
   *[other] { $n } selected
}
chat-lienzo = Canvas
chat-tabla = Table
chat-viene-de = Comes from
chat-copiar = Copy
chat-fijar = Pin to top
chat-soltar = Unpin from top
chat-compartir = Share…
chat-abrir-con = Open with…
abrir-con = Open with…
abrir-con-no-existe = Can’t find the file “{ $nombre }”: it may have been moved or deleted.
abrir-con-fallo = Windows couldn’t show “Open with…” for this file.
chat-aligerar = Make the PDF lighter
chat-renombrar = Rename
chat-renombrar-barra = Name:
chat-renombrar-teclas = Enter saves · Esc keeps the old one
chat-describir = Add caption
chat-describir-editar = Edit caption
chat-describir-barra = Caption:
chat-describir-teclas = Enter saves · Esc keeps it as it was
chat-pinear = Pin
chat-recordar = Remind me
chat-rescatar = Keep this
chat-solo-la-foto = Show only the photo
chat-ver-hilo = See comments
chat-reenviar = Forward
chat-unir = Add to project
chat-transcribir = Convert to text
chat-letra = Lyrics or text
chat-borrar = Delete
chat-borrar-aviso = It will be removed from the conversation. An attached file is deleted with it. Continue?
chat-biblioteca-audio = Audio library
chat-fondo = Chat background
chat-escala-puesta = Interface scale: { $cuanto } %
chat-fondo-mar = Sea
chat-fondo-arena = Sand
chat-fondo-brezo = Heather
chat-fondo-bosque = Forest
chat-fondo-ocaso = Sunset
chat-fondo-pizarra = Slate
fondo-chat-titulo = Chat background
fondo-chat-colores = Colors
fondo-chat-dibujo = Pattern
fondo-chat-intensidad = Pattern intensity
fondo-chat-propios = Your colors
fondo-chat-todos = Use for all chats
fondo-chat-restablecer = Reset
fondo-chat-guardar = Save
fondo-chat-cancelar = Cancel
fondo-chat-error = Couldn't save the chat background
fondo-chat-muestra-otro = How do you like this background?
fondo-chat-muestra-mio = I love it!
fondo-chat-dibujo-ninguno = None
fondo-chat-dibujo-estudio = Study
fondo-chat-dibujo-arquitectura = Architecture
fondo-chat-dibujo-cuaderno = Notebook
fondo-chat-dibujo-geometria = Geometry
fondo-chat-dibujo-ciencia = Science
fondo-chat-dibujo-cielo = Sky
chat-adj-telepronter = Teleprompter
chat-adj-pronunciar = Pronunciation
chat-reenviado = Forwarded
chat-copiado = Copied
# Calculator PROMAX (8-nov-2026): «= ...» en el chat, Flow y Ajustes → Integraciones.
chat-abrir-en-promax = Open in Calculator PROMAX
chat-promax-abierta = Calculator PROMAX opened: the expression is copied, paste it with Ctrl+V
chat-promax-no-instalada = Calculator PROMAX is not installed
integracion-promax = Calculator PROMAX
integracion-promax-detalle = Type «= 2x+3=7» in a chat to get the exact result.
integracion-promax-instalada = App installed: { $ruta }
integracion-promax-sin-app = The full app is not installed (calculator-promax.exe is looked for in Programs\Calculator PROMAX or on the PATH).
chat-compartir-sin-panel = Windows did not open the Share panel: it is on the clipboard so you can paste it wherever you want
chat-pineado = Pinned
chat-foto-en-la-nota = Photo added to your text: it is all sent as one note
chat-sin-archivo = This message has no file on this computer
chat-sin-origen = That canvas is not in this project
chat-sin-proyectos-otros = There is no other project to send it to
chat-no-hay-unir = On Windows every chat is already a project: use Forward to take it to another
chat-ver-dibujo-entero = Show the whole drawing
chat-no-se-pudo = It could not be done: check the PinDesk log
chat-fecha = { $mes } { $dia }
chat-fecha-con-ano = { $mes } { $dia }, { $ano }
chat-mes-1 = January
chat-mes-2 = February
chat-mes-3 = March
chat-mes-4 = April
chat-mes-5 = May
chat-mes-6 = June
chat-mes-7 = July
chat-mes-8 = August
chat-mes-9 = September
chat-mes-10 = October
chat-mes-11 = November
chat-mes-12 = December
chat-hoy = Today
chat-ayer = Yesterday
chat-buscar = Search
chat-adjuntar = Attach
chat-fijado = Pinned message
chat-sistema-memoria-menu = Assistant memory (open its folder to read or edit it)
info-galeria = Gallery
info-todo = All
info-fotos = Photos
info-archivos = Files
info-voz = Voice
info-dibujos = Drawings
info-fijados = Pinned
info-buzon = Inbox
info-videos = Videos
info-enlaces = Links
info-resumen = { $n ->
    [one] 1 item
   *[other] { $n } items
}  ·  { $codigo }
info-previa-posicion = { $k } of { $n }
info-vacia = Nothing here yet
info-mes = { $mes } { $ano }
info-vacia-galeria = The project's sheets will show up here
info-vacia-fotos = Photos from this chat will show up here
info-vacia-videos = Videos from this chat will show up here
info-vacia-archivos = Files from this chat will show up here
info-vacia-enlaces = Links from this chat will show up here
info-vacia-voz = Voice notes will show up here
info-vacia-dibujos = Drawings from this chat will show up here
info-vacia-fijados = What you pin will show up here
info-vacia-buzon = The inbox is empty
info-titulo = Info
adjuntar-imagen = Photo or video
adjuntar-archivo = File
adjuntar-lienzo = New canvas
confirmar-pie = Add a caption…
confirmar-cancelar = Cancel
adjuntar-tabla = New table
tabla-nueva = Table
chat-nombre-nuevo = Project name…
hoja-volver = Esc to go back
menu-foto-lienzo = Open in canvas
menu-foto-pin = Pin it again
menu-foto-abrir = Open with Windows
recibir-titulo = Receive from phone
recibir-como = Scan the code with PinDesk on your phone
recibir-esperando = Waiting for the phone…
recibir-hecho = { $cuantos } items arrived
recibir-salir = Escape to close
comando-recibir-del-movil = Receive from phone…
comando-sincronizar = Sync
adjuntar-del-movil = Bring from phone…
proyecto-renombrar = Rename
# The chat photo (25-oct-2026): image, emoji or colour in the circle.
foto-chat-menu = Change chat photo…
foto-chat-titulo = Chat photo
foto-chat-imagen = Choose image…
foto-chat-pegar = Paste image
foto-chat-quitar = Default
foto-chat-buscar = Search emoji
foto-chat-sin-emojis = No emoji is called that
foto-chat-fondo = Background
foto-chat-recorte = Drag to move · scroll to zoom
foto-chat-guardar = Save
foto-chat-cancelar = Cancel
foto-chat-sin-imagen = There's no copied image
foto-chat-error = Couldn't save the chat photo
proyecto-borrar = Delete project
proyecto-borrar-varios = Delete selected
proyecto-borrar-aviso = It will leave the list and its folder will go to the PinDesk bin. Continue?
proyecto-papelera = Deleted projects…
# Where each project is saved: its chosen folder or the usual place.
ubicacion-cambiar = Change location…
ubicacion-habitual = Move back to the usual location
ubicacion-abrir = Open project folder
ubicacion-elegir-titulo = Choose where to save the project
ubicacion-nuevo = New project
ubicacion-nuevo-en = New project in a folder…
ubicacion-no-disponible = Location not available
ubicacion-no-disponible-abrir = This project's folder is not available ({ $ruta }). Connect the drive and try again.
ubicacion-movido = Project saved in { $ruta }
ubicacion-vuelto = The project is back in the usual location
ubicacion-error-red = Projects can only be saved on a drive of this computer, not on a network drive.
ubicacion-error-no-es-carpeta = That folder does not exist on this computer.
ubicacion-error-dentro = That folder is inside the project itself or inside PinDesk's data.
ubicacion-error-mover = The project could not be moved; it is still where it was.
ubicacion-error-abrir = The project folder could not be opened.

## Sync (copy of the phone's SincronizarActivity.kt)
sinc-titulo = Sync
sinc-subtitulo = Over Wi-Fi, no internet.
sinc-este-aparato = This device
sinc-tus-aparatos = Your devices
sinc-sin-grupo = Create a group on one of your devices and join from the others with its code. Only devices in the group sync with each other.
sinc-crear-grupo = Create a group
sinc-unirme = Join with a code
sinc-grupo-vacio = There is no other device in the group yet. Add one with the code below.
sinc-disponible = Available
sinc-no-encontrado = Not found
sinc-sincronizar = Sync
sinc-probar = Try
sinc-con-todos = Sync with all ({ $n })
sinc-con-todos-como = Without asking: uses what you chose last time with each one.
sinc-si-no-aparece = If it does not show up: it needs PinDesk open and this Wi-Fi.
sinc-con-direccion = Connect to an address
sinc-anadir = Add another device
sinc-anadir-como = On the other device: Sync → “Join with a code”.
sinc-toca-codigo = Click to see the code
sinc-qr-como = Scan it with your phone’s camera: it opens PinDesk and joins by itself. It hides in 10 minutes.
sinc-red-titulo = PinDesk has no network permission
sinc-red-texto = Windows Firewall isn’t letting your other devices reach PinDesk, so they don’t show up when you join with the code. Allow it once: Windows will ask you to confirm as an administrator.
sinc-red-boton = Allow network access
sinc-red-pidiendo = Waiting for Windows’ permission…
sinc-red-listo = Network access allowed
sinc-red-hecho = Done: your other devices can now find PinDesk on this network.
sinc-red-publica = PinDesk is now allowed on private networks, but this Wi‑Fi is marked as “Public”. Mark it as private in Settings → Network & internet → Wi‑Fi → this network.
sinc-red-cancelado = Permission wasn’t granted. You can try again whenever you like.
sinc-red-fallo = Windows didn’t allow adding the permission (a policy on this PC may prevent it). Ask whoever manages this PC for help.
sinc-salir = Leave the group
sinc-pasar = Send something to someone
sinc-pasar-como = Just once, to anyone with PinDesk on your Wi-Fi. No group needed.
sinc-recibir = Receive
sinc-enviar = Send
sinc-pasar-tambien = What arrives goes to the project list or to “Saved messages”.
sinc-actividad = Activity
sinc-escuchando = This computer can be found at { $dir } while this window is open.
sinc-nombre-titulo = Name of this device
sinc-nombre-como = This is how your other devices will see it.
sinc-unirme-titulo = Join a group
sinc-unirme-como = Type the code shown under “Add another device” on a device in the group. That device needs PinDesk open and your same Wi-Fi.
sinc-codigo = Code
sinc-direccion = Address (only if it is not found)
sinc-direccion-titulo = Connect to an address
sinc-direccion-como = Type the address shown on the other device, in this same window.
sinc-la-de-este = This device's:
sinc-salir-titulo = Leave the group?
sinc-salir-como = This device will stop syncing with the others. Nothing is deleted. If you join again, the first time it will ask about what changed on both sides.
sinc-salir-boton = Leave
sinc-un-momento = One moment
sinc-no-se-pudo = It didn't work
sinc-guardar = Save
sinc-unirme-boton = Join
sinc-conectar = Connect
sinc-cancelar = Cancel
sinc-detener = Stop
sinc-ocultar = Hide
sinc-vale = OK
sinc-con-todos-rondas = Without asking, one after another and in two rounds, so that everyone ends up with everything.
sinc-elegir-titulo = What to sync?
sinc-elegir-con = With { $otro }. What you tick ends up the same on both.
sinc-en-los-dos = On both
sinc-solo-en-uno = Only on one
sinc-este-aparato-n = This device · { $n }
sinc-elegir-como = What changed on both is merged: shape by shape, cell by cell, paragraph by paragraph. If both touched the same thing, the last change wins, and the earlier one stays in «Backups».
sinc-todo = All
sinc-nada = None
sinc-sincronizar-n = Sync { $n }
sinc-sincronizando = Syncing
sincro-borrado-alli-vuelve = Deleted on { $otro } · will be sent back
sincro-borrado-alli-se-borra = Deleted on { $otro } · WILL BE DELETED HERE (a backup is kept)
sincro-borrado-alli-se-queda = Deleted on { $otro } · unchecked: stays here
sincro-se-borran-aqui = Will be deleted HERE, because it was deleted on { $otro }: { $lista }. Uncheck it to keep it, or choose «Mine wins» to send it back.
sincro-se-borran-alli = Will be deleted on { $otro }, because you deleted it here: { $lista }.
sincro-juntar = Merge
sincro-lo-mio-manda = Mine wins
sincro-lo-mio-manda-como = One way only: what { $yo } has overwrites { $otro }. Nothing is deleted or changed here; there, whatever differs ends up as here and what they deleted comes back. Whatever only { $otro } has is kept. A backup of what gets overwritten is kept.
sincro-mandar-n = Send { $n }

## Receive over Wi-Fi (copy of the phone's RecibirActivity.kt)
rw-titulo = Receive over Wi-Fi
rw-misma-wifi = You have to be on the same Wi-Fi as the sender (or connected to their hotspot).
rw-o-escribe = or type the code
rw-pista-pega = The computer has no camera: type the six digits or paste the text of their QR with Ctrl+V.
rw-recibir = Receive
rw-prefieres = Rather be scanned? Show your own code and let the sender point their camera at it.
rw-ensenar = Show my code so they can send to me
rw-que-te-escaneen = Let them scan this
rw-esperando-mio = Waiting for someone to send you something. You can also read this code out for «Send → Scan the receiver».
rw-buscando = Looking for the sender…
rw-conectando = Connecting…
rw-no-encontrado = Nobody is sending with that code. Check the code and that you are both on the same Wi-Fi (or on one's hotspot).
rw-codigo-malo = That code is not the right one. Check it.
rw-se-corto = Cut off: { $motivo }
rw-quiere = { $de } wants to send you
rw-aparato = Device { $codigo }
rw-proyecto = Project «{ $nombre }»
rw-lienzo = Canvas «{ $nombre }»
rw-nada-coincide = None of this matches what you have: it comes in as new, without touching anything of yours.
rw-no-gracias = No, thanks
rw-aceptar = Accept
rw-recibiendo = Receiving from { $de }
rw-de = { $hechos } of { $total }
rw-recibido = Received from { $de }
rw-no-guardado = It arrived, but could not be saved.
rw-en-proyectos = { $nombre }: in the project list
rw-en-guardados = { $nombre }: in «Saved messages»
rw-en-enviados = { $nombre }: in «Sent», which does not sync
rw-en-carpeta = { $nombre }: only in the «recibidos» folder
rw-no-se-pudo = It didn't work
rw-probar-otra-vez = Try again
rw-cerrar = Close

## Send over Wi-Fi (copy of the phone's EnviarActivity.kt)
ew-titulo = Send over Wi-Fi
ew-que = What do you want to send?
ew-que-como = On the phone you choose when sharing; here, files from this computer or a whole project from the chat.
ew-archivos = Files
ew-un-proyecto = A project
ew-elige-proyecto = Choose the project
ew-sin-proyectos = There are no projects yet.
ew-preparando = Preparing…
ew-no-preparado = What you wanted to send could not be prepared.
ew-vas-a-enviar = You are sending
ew-vas-a-enviar-n = You are sending { $n } things
ew-y-mas = and { $n } more
ew-un-aparato = One device
ew-n-aparatos = { $n } devices
ew-pidiendo = Wants to receive what you send
ew-enviando = Sending · { $hechos } of { $total }
ew-esperando-acepte = Waiting for them to accept…
ew-enviado = Sent
ew-no-acepto = Declined
ew-no-aprobado = Not approved
ew-no = No
ew-enviar = Send
ew-enviar-a-todos = Send to everyone waiting
ew-pegar = Paste the receiver's code
ew-pegar-como = On the other device: Receive over Wi-Fi → «Show my code so they can send to me». Type its six digits here or paste the text of its QR with Ctrl+V.
ew-mandar = Send it
ew-dejar-de-pegar = Stop pasting
ew-en-el-otro = On the other phone: PinDesk → Sync → Receive
ew-o-escribe = or type this code
ew-misma-wifi = Both on the same Wi-Fi
ew-misma-wifi-como = If there is no Wi-Fi, one can turn on their hotspot and the other join it. No internet is used.
ew-malos = Someone tried a wrong code ({ $n } of { $de }).
ew-esperando = Waiting… Several devices can connect; you press the button for each one. The code stops working when this screen closes.
ew-quemado = Someone tried a wrong code several times, so this code no longer works. Send again to get another one.
ew-cerrar = Close
ew-grupo = Your devices · no code
ew-grupo-como = They are in your group: it goes straight there, no scanning. It lands in whatever they have open (a chat; a canvas only takes photos) or in Saved messages.
ew-grupo-se-ve = On the same Wi-Fi
ew-grupo-no-se-ve = Not visible now: open PinDesk on that device
ew-grupo-enviando = Sending…
ew-grupo-todos = Send to everyone visible
ew-grupo-actualiza = Update PinDesk on { $movil }: it can't take direct files yet. Let it use the code below.

## «Update mine / Create as new» when receiving (RecibirActivity.kt)
rw-ya-tienes = You already have «{ $nombre }» with the same codes
rw-actualizar = Update the one I have
rw-como-nuevo = Create as new
rw-encima-de-lo-tuyo = It is written over yours. What was there stays in «Backups».
rw-entra-aparte = It comes in separately, with new codes: from now on it is another thing.
rw-proyecto-al-dia = «{ $nombre }» brought up to date
rw-guardados-al-dia = «{ $nombre }» brought up to date in Saved messages

# The header magnifier, which searches inside the conversation (task 1.3).
chat-buscar-aqui = Search here…
chat-buscar-nada = Nothing matches
chat-buscar-resultados = { $n ->
    [one] 1 result
   *[other] { $n } results
}
chat-buscar-en-contexto = See in context
# The list search box also searches inside every chat: the section under the
# chats and its "show more" (25-oct-2026).
chat-buscar-mensajes = { $n ->
    [one] Messages · 1
   *[other] Messages · { $n }
}
chat-buscar-ver-mas = Show { $n } more
chat-buscar-en = in { $chat }
chat-pagina-n = Page { $n }
chat-unido-a = Added to "{ $nombre }"
chat-unir-nada = Nothing here can be added: only photos, drawings, notes and PDFs
chat-devolver = Add back to the project
chat-devuelto = Back in "{ $nombre }"
chat-devolver-no = Could not add it back
unir-pdf-como-imagenes = Add as images
unir-pdf-empezado = Adding the PDF to the project…
unir-pdf-ya-va = That PDF is already being added
unir-pdf-no = Could not add the PDF
unir-pdf-hecho = { $hojas ->
    [one] Added 1 sheet to the project
   *[other] Added { $hojas } sheets to the project
}
unir-pdf-pintadas = { $hojas ->
    [one] Added 1 sheet (the PDF could not be copied: it was drawn)
   *[other] Added { $hojas } sheets (the PDF could not be copied: they were drawn)
}
unir-pdf-fotos = { $hojas ->
    [one] Added 1 page as an image
   *[other] Added { $hojas } of { $paginas } pages as images
}
unir-pdf-pintando = Drawing pages… { $hechas } of { $total }
unir-pdf-imagenes-progreso = Turning into images… { $hechas } of { $total }

## Backups (copy of sincro/CopiasActivity.kt from the phone)
cop-titulo = Backups
cop-portada-como = How each conversation was before receiving something over Wi-Fi and before each sync.
cop-ver = See the backups
cop-versiones = Earlier versions
cop-como-estaba = How the project was before each received transfer and each sync. Going back to one does not delete what you did afterwards.
cop-todavia-nada = No backups yet. They are made on their own before receiving something over Wi-Fi and before syncing.
cop-como-se-hacen = The last 30 of each conversation are kept. Files over 40 MB are not in the backup: there is no going back for those.
cop-hojas-mensajes = { $hojas } sheets · { $mensajes } messages
cop-sin-grandes =  · without the PDF (too large)
cop-volver = Go back
cop-cancelar = Cancel
cop-volver-titulo = Go back to this backup?
cop-volver-texto = «{ $nombre }» goes back to how it was on { $cuando } ({ $motivo }): { $hojas } sheets. The canvases you added afterwards stay. A backup of how it is now is saved first, so you can undo this.
cop-ha-vuelto = «{ $nombre }» has gone back to the backup
cop-no-se-pudo = Could not go back to the backup: { $motivo }
papelera-titulo = Deleted projects
papelera-como = They come back whole: with their name, their sheets in order, their PDF and their chat. And they stop being deleted, so syncing won't remove them again.
papelera-detalle = { $hojas } sheets · { $mensajes } messages · deleted on { $cuando }
papelera-recuperar = Recover
papelera-recuperar-todos = Recover all
papelera-ha-vuelto = «{ $nombre }» is back, whole
papelera-no-se-pudo = Could not recover «{ $nombre }»: { $motivo }
papelera-recuperados = Recovered { $n } of { $total } projects

## Lo borrado que viaja (Android 0.245): la papelera de mensajes, «Borrado en …» y los avisos.
borr-papelera = Trash
borr-papelera-explica = What you delete is kept here for { $dias } days, on every device that had it. “Restore” brings it back to all your devices.
borr-papelera-vacia = Nothing was deleted in the last { $dias } days.
borr-restaurar = Restore
borr-para-siempre = Delete forever
borr-vaciar = Empty trash
borr-vaciar-pregunta = Empty the trash?
borr-vaciar-texto = Everything in it is deleted forever, here and in the trash of your other devices.
borr-cancelar = Cancel
borr-borrado-en = Deleted on { $quien } · { $cuando }
borr-borrado-aqui = Deleted here · { $cuando }
borr-borrado-otro = Deleted on another device · { $cuando }
borr-sigue-porque = It is still here because it was changed after it was deleted.
borr-volvio-porque = It came back because it was changed on another device after it was deleted.
borr-conservar = Keep
borr-borrar = Delete
borr-borrar-aqui = Delete here too
borr-recuperar-aqui = Recover here
borr-entendido = Got it
borr-chat-borrado-en = “{ $nombre }” was deleted on { $quien } · { $cuando }
borr-chat-aqui-cambio = It has changes here that were not seen there, so it was not deleted. You decide.
borr-chat-sigue-en = “{ $nombre }” is still on { $donde }
borr-chat-alli-cambio = You deleted it here, but it changed there afterwards and was not deleted.
borr-se-va = Deleted for good on { $fecha }
borr-dormido = { $aparato } has not synced since { $fecha }. It may bring back things you already deleted: they will be marked.
borr-restaurado = Restored
borr-en-chat = In “{ $chat }”
borr-sin-devolver = Messages deleted after the backup did not come back ({ $n }): they are still in the trash.
borr-avisos-titulo = Deleted on another device
borr-mensaje = Message
borr-chat-general = General conversation
borr-cont-pregunta = Delete “{ $nombre }” and everything in it?
borr-cont-pregunta-sin-nombre = Delete this and everything in it?
borr-cont-texto = The { $n } items inside are deleted too: audio, photos, clips, notes and annotations. Everything goes to the trash together for { $dias } days and is restored as a whole.
borr-cont-borrar-todo = Delete all
borr-cont-conservar-fotos = Keep the photos in the chat
borr-cont-sin-contenedor = Class without a container
borr-cont-sin-contenedor-texto = { $n } items from a class that lost its folder (maybe an unfinished sync). They are kept together so they don't flood the chat.
borr-cont-recuperar = Recover the class
borr-cont-clase-recuperada = Recovered class
borr-cont-entrada = { $nombre } · { $n } items
borr-cont-agente-pregunta = Shall I delete “{ $nombre }” and the { $n } items in it?
borr-cont-borrado = Deleted
borr-cont-borrado-con = Deleted “{ $nombre }” with { $n } items
borr-cont-recogidos = Collected { $n } loose items from deleted classes: they are in the trash with their class.
borr-cont-deshacer = Undo

## The document viewer: Word, EPUB books and web pages (task 2.1)
## The Office pin: Office's preview as a pin (2026-10-10)
office-titulo = Office preview
office-abriendo = Opening with the Office preview…
office-tarda = Office is taking a while (it has to start). You can wait, or choose an app with “Open with…” (the ↗ button on the bar).
office-fallo = Office couldn't preview this file. Open it in another app with “Open with…” (the ↗ button on the bar).
office-internet = This file comes from the internet and, for safety, Windows doesn't allow previewing it. Open it in another app with “Open with…” (the ↗ button on the bar), or unblock it in its Properties.
antiguo-con-clave = This document is password-protected and can’t be opened here
antiguo-danado = The file is damaged or isn’t a valid document
antiguo-version = This version of the format is too old to read
antiguo-grande = The document is too large to open here
visor-titulo = PinDesk viewer
visor-tamano = Text size
visor-quitar-marcadores = Remove bookmarks
visor-guardar-pagina = Save as a web page
visor-guardar-pdf = Save as PDF
visor-abrir-carpeta = Open the folder
visor-guardado = Saved to "{ $nombre }"
visor-no-guardado = Could not save it
visor-vacio = This document has no text to show

## The readers: comfortable reading, annotating on top and the PDF reader
lector-indice = Contents
lector-letra-fijada = The type is locked: there are notes drawn on top
lector-letra-fija = Monospace
lector-grosor-normal = Regular
lector-grosor-gruesa = Bold
lector-quitar-tinta = Remove the notes
lector-tinta-quitada = Notes removed (Ctrl+Z brings them back while you stay here)
lector-ayuda-docs = Wheel to read · Ctrl+wheel zoom · L listen · A annotate · M bookmark · I contents · +/− size · T type · B weight · Esc to leave
lector-pdf-titulo = PinDesk PDF reader
lector-pdf-no-se-abre = Could not open the PDF
lector-pdf-abriendo = Opening the PDF…
lector-pdf-reconociendo = Recognising the text on the page…
lector-pdf-reconocido = Text recognised: you can now select and mark it
lector-pdf-sin-texto = No text was found on this page
lector-exportando = Saving the annotated PDF… { $hechas } of { $total }
lector-anotado = annotated
lector-office-titulo = Word and PowerPoint in PinDesk
lector-presentar = Present (F5)
lector-modo-lectura = Reading mode (reflowed text)
lector-no-imprime = Couldn't open the print dialog
lector-copiado = Copied
lector-elegido-copiar = Copy
lector-elegido-resaltar = Highlight
lector-elegido-buscar = Search in the document
lector-elegido-preguntar = Ask the assistant
lector-elegido-preguntar-borrador = About this text from “{ $archivo }” (page { $pagina }): “{ $texto }”
lector-escuchar = Listen (L)
lector-escuchar-voces = Listen (L) · right-click: voices
lector-sin-texto = This document has no text to read
lector-leyendo-texto = Getting the text out of the PDF to read it…
lector-sin-voz = Windows has no voice for “{ $idioma }”: add one in Settings > Time & language > Speech
lector-voz-idioma = en-US
lector-voces-microsoft-no = ☐ Microsoft voices · very natural and free; not an official service, and the text goes to Microsoft
lector-voces-microsoft-si = ☑ Microsoft voices · very natural and free; not an official service, and the text goes to Microsoft
lector-voz-de-microsoft = Microsoft voice: { $voz }
lector-voz-del-pais = the country’s
lector-voz-pidiendo = Asking Microsoft for its voices… press again in a moment
lector-voz-sin-voces = No network, or Microsoft has no voices for this language
lector-voz-de-ia = AI, reads any language
lector-voz-mujer = female
lector-voz-hombre = male
lector-voz-parrafo = Paragraph { $n } of { $total }
lector-voz-preparando = Getting the voice ready…
lector-voz-no-respondio = Microsoft did not answer
lector-voz-sin-voz = No voice
lector-espacio-tope = No more room on that side
lector-espacio-nada = That side has no space left
lector-sin-lado = Sideways locked: it only scrolls up and down
lector-con-lado = It moves everywhere
lector-auto = Scroll by itself (D)
lector-auto-ppm = { $ppm } words/min
lector-auto-quedan = Done in { $cuanto } · at { $hora }
lector-auto-menos-de-un-minuto = under 1 min
lector-auto-terminado = Finished
lector-auto-contando = Counting the words…
lector-solo-texto = Text only, like a book
# Lectura Veloz, the speed-reading app (27-Oct-2026).
lector-lectura-veloz = ⚡ Speed reading
lector-lectura-veloz-no-instalada = Lectura Veloz isn't installed on this PC (the lecturaveloz:// link is missing). Install it and try again.
lector-lectura-veloz-no-se-pudo = Couldn't open Lectura Veloz: { $motivo }
# Speed reading (27-oct-2026): the % next to the option, the bubble chip
# and the real reason when it can't open.
lector-lectura-veloz-con = ⚡ Speed reading · { $pct } %
lector-lectura-veloz-sin-codigo = This document can't be read in Lectura Veloz: it isn't a chat file or a saved note (it has no message code).
lector-lectura-veloz-formato = This document can't be read in Lectura Veloz: it doesn't read «.{ $ext }» files.
lector-lectura-veloz-falta-archivo = This document can't be read in Lectura Veloz: the file is no longer on this computer ({ $nombre }).
chat-lectura-veloz-chapa = Speed reading · { $pct } %
# The chip of what came from the phone's scanner (`escaneado`).
chat-escaneado = Scanned
chat-editar-en = Edit in { $app }
chat-editar-fuera = Edit in another app
chat-editado = Edited · { $cuando }
chat-editado-actualizado = Updated from { $app }
visor-actualizado-fuera = Updated with the changes saved elsewhere
chat-editar-fuera-no-se-puede = This file can't be edited outside: it's no longer on this computer or its format can't be saved back.
chat-editar-fuera-sin-app = Windows has no app to edit “{ $nombre }”. You can pick one with “Open with…”.
lector-pasando-a-texto = Turning the PDF into text…
lector-texto-escaneo = This PDF has no text to extract: it is probably a scan (a photo of the pages)
lector-texto-cifrado = The PDF is password protected

## Archivos con contraseña: el diálogo, el candado y por qué no se abre (Android 0.210)
clave-titulo = This file is password protected
clave-contrasena = Password
clave-subtitulo = Enter the password to open it.
clave-mayusculas = Caps Lock is on
clave-mala = That password isn't correct. Try again.
clave-mostrar = Show password
clave-recordar = Remember on this computer
clave-abriendo = Opening…
clave-abrir = Open
clave-cancelar = Cancel
clave-no-se-puede = This file is encrypted in a way PinDesk can't open
clave-muy-grande = The file is too large to open with a password on this computer
clave-certificado = This file is protected with a certificate, not a password
clave-no-disponible = Not available for a password-protected file
clave-asistente = The file is password protected: open it in PinDesk first
clave-danado = This PDF has a password, but it is damaged and cannot be opened
pdf-no-abre-con-clave = This PDF has a password and could not be opened
pdf-no-abre-danado = Could not open the PDF: it is damaged or PinDesk cannot read it
clave-bloqueado = Password protected

lector-texto-no-se-lee = The PDF could not be read
lector-ver-pdf-original = View the original PDF, as pages
lector-hoja = Page
sinc-presencia-apagada = Presence is off in the settings ([sincro] presencia = false): you can sync from here, but the phone will not find this computer or be able to call it.
bandeja-abrir-documento = Open a document…

## Canvas shapes and ink: arrowheads, fills and text style (group A)

## Build and measure: fill, trim, extend, points and angles (group C)

## Select, transform and bind (group B)

# The attachment the document viewer can open without leaving PinDesk.

# The seven mini-apps from the phone, and their panel.
mini-moneda = USD
mini-tareas = To-do list
# Las tareas de una lista que no caben en su burbuja del chat (11-nov-2026).
chat-tareas-y-mas = and { $n } more
mini-gastos = Expenses
mini-cronometro = Stopwatch
mini-temporizador = Timer
mini-contador = Counter
mini-ruleta = Spinner
mini-alarma = Alarm
mini-tarea-nueva = Something to do, then Enter · ↑↓ pick, Space ticks, F2 edits
mini-gasto-nuevo = Item and amount (Dinner 42.50), then Enter · ↑↓ pick, F2 edits
mini-nombre-nuevo = A name, then Enter · Enter on empty spins, Del removes
mini-limpiar-hechas = Clear the done ones
mini-ocultar-hechas = Hide the done ones
mini-mostrar-hechas = Show the done ones
mini-avance = { $hechas } of { $de } done
mini-tarea-edad = { $dias ->
    [0] today
    [one] 1 day ago
   *[other] { $dias } days ago
  }
mini-arrancar = Start
mini-parar = Stop
mini-vuelta = Lap
mini-reiniciar = Reset
mini-teclas-contador = Space or +: add · −: subtract
mini-teclas-temporizador = Space: start or pause · R: reset
mini-teclas-cronometro = Space: start or pause · V: lap · R: reset
mini-en-pausa = Paused
mini-reanudar = Resume
mini-pausar = Pause
mini-sortear = Spin
mini-alarma-encender = Turn on
mini-alarma-apagar = Turn off
mini-guia-titulo = New name, then press Enter (Esc keeps the old one)
mini-guia-cambiar = Fix it and press Enter (Esc leaves it as it was)
mini-guia-duracion = How long (5, 5m, 1h30, 25:00), then Enter
mini-guia-hora = Time (7:30), then Enter · Space turns it on
chat-biblioteca-vacia = No voice notes or songs yet.
chat-biblioteca-musica = Music
chat-biblioteca-notas = Voice notes

# Recording a voice note from the chat.
chat-voz-muy-corta = Too short: hold it a little longer.
chat-voz-sin-microfono = No microphone, or PinDesk isn't allowed to use it. Check Settings › Privacy › Microphone.
chat-voz-sin-codec = This Windows has no audio encoder (usually an N edition without the media feature pack).
chat-voz-fallo = The voice note couldn't be recorded.

# Shrinking an attached PDF: it lowers the photos inside, and never for the worse.
pdf-aligerado = Shrunk: from { $antes } to { $despues }
pdf-aligerar-cifrado = The PDF is encrypted and can't be rewritten without risking it.
pdf-aligerar-no-se-lee = The shrunk file didn't read back properly; the original stays.
aligerar-progreso = Making lighter… { $por }%
aligerar-empezado = Making the PDF lighter…
aligerar-sin-mejora = This PDF was already light: it stays as it was.

# Reminders: the time set on a message and the notice that shows up when it
# arrives. The same times the phone offers, plus ten minutes.
chat-recordar-10-min = In 10 minutes
chat-recordar-1-hora = In 1 hour
chat-recordar-3-horas = In 3 hours
chat-recordar-esta-tarde = This evening (18:00)
chat-recordar-manana = Tomorrow (9:00)
chat-recordatorio-puesto = I will remind you at { $cuando }
chat-recordatorio-quitar = Remove the reminder
chat-recordatorio-quitado = Reminder removed
chat-recordatorio-titulo = Reminder

# A message menu entry: send the attachment to someone over Wi-Fi.

# Turning a voice note into text with Vosk. What is missing is named with its
# file and link: PinDesk never downloads anything on its own.
chat-transcribiendo = Converting to text… { $pct }%
chat-transcribir-hecha = Voice note converted to text
chat-transcribir-en-marcha = Another note is already being converted; wait for it to finish
chat-transcribir-sin-mensaje = The note is no longer in the conversation: the text has nowhere to go
chat-transcribir-cancelada = Text conversion was cancelled
chat-transcribir-otra-vez = Convert to text again
chat-transcripcion-no = Could not convert to text: nothing in the audio was understood.
chat-letra-vacia = This note has no text yet.
chat-letra-copiada = Text copied, with its timestamps

## Music with its lyrics (karaoke, 27-Oct-2026)
chat-adj-musica = Music
musica-anadida = Song added. Press the pencil to type or paste its lyrics
musica-anadidas = { $n } songs added
musica-no-es-audio = “{ $nombre }” is not audio that can be played
musica-sin-letra = This song has no lyrics yet
musica-escribir-letra = Press the pencil to type or paste the lyrics (plain text or LRC)
musica-sinc-primero-letra = Type or paste the lyrics first
musica-sinc-empieza = Press Space (or “Mark”) right as each line starts
musica-sinc-siguiente = Next: { $linea }
musica-sinc-todas = All lines marked. Save the lyrics.
musica-sinc-marcar = Mark { $n }/{ $total }
musica-sinc-guardar = Save
musica-sinc-cancelar = Cancel
musica-sinc-guardada = Lyrics synced
musica-sinc-teclas = Space marks · Backspace undoes · Enter saves · Esc cancels
musica-lrc-copiada = Lyrics copied as LRC
musica-sola-empieza = Syncing the lyrics automatically: listening to the song…
musica-sola-avance = Syncing the lyrics… { $pct } %
musica-sola-bajando = Downloading the speech recognizer… { $pct } %
musica-sola-parada = Syncing stopped
musica-sola-ocupada = Another song is already being synced
musica-sola-sin-reconocedor = This computer can't listen to the song: ONNX Runtime is missing
musica-sola-falta-modelo = To set the times automatically, press «Auto sync» (the subtitles): it downloads the speech recognizer once (about 160 MB)
musica-sola-no-se-oye = The lyrics couldn't be recognized in the song. Sync them by tapping with the clock
musica-sola-fallo = The lyrics couldn't be synced
musica-sola-cambio = The lyrics changed while syncing: press «Auto sync» again
musica-sola-hecha = Lyrics synced automatically ({ $n } of { $total } lines heard). If one is off, fix it with the clock
musica-sola-hecha-poca = Lyrics synced roughly: only { $n } of { $total } lines were heard. Fix them with the clock

chat-recordar-hora = Pick the time…
chat-recordar-hora-a-las = Remind me at
chat-recordar-hora-teclas = Type the time · Enter sets it · Esc leaves it
chat-recordar-hora-queda = Enter: { $cuando }
chat-recordar-hora-mal = That is not a time: type it like 18:30
chat-voz-sin-motor = The speech recogniser is missing: copy { $motor } into { $donde }
chat-voz-sin-modelo = The { $modelo } speech model is missing: download it from { $enlace } and unzip it inside { $donde }
chat-voz-idioma-sin-modelo = Vosk has no speech model for this language
chat-voz-ruta-imposible = The model folder ({ $donde }) has characters the recogniser cannot open; move it to a path without accents
chat-voz-modelo-ilegible = The model in { $donde } is incomplete or could not be loaded
chat-voz-no-es-audio = This note's audio could not be read
chat-voz-audio-vacio = The audio is empty: there is nothing to convert
chat-voz-no-se-entiende = Nothing said in the note could be understood
chat-voz-sin-reconocedor = Windows has no speech recognizer for this language: add it in Settings › Time & language › Speech.
chat-voz-bajar-whisper = Converting to text needs the Whisper speech model (about { $megas } MB). It is downloading now, only this once, and then the note will be converted.
chat-voz-bajando-whisper = Downloading the speech model… { $pct }%
chat-voz-sin-modelo-whisper = The Whisper speech model (about { $megas } MB) is missing: press «Convert to text» again to download it.
chat-voz-sin-modelo-qwen3 = Qwen3-ASR is not downloaded (about { $megas } MB): choose it in Settings › Voice to download it, or go back to Whisper.
chat-voz-sin-onnx = This Windows lacks the AI runtime (onnxruntime.dll): copy it into { $donde } or next to PinDesk.
chat-voz-descarga = The speech model could not be downloaded ({ $que }). Check the connection and press «Convert to text» again.
chat-voz-onnx = The Whisper speech engine failed: { $detalle }
chat-dictado-oyendo = Listening… speak, then click the microphone when done
chat-dictado-fallo = Dictation failed: { $razon }
chat-anotar-en = Note in "{ $chat }": { $texto }
chat-anotar-donde = Which chat should "{ $texto }" go to? Choose a chat
chat-anotar-tecla = Enter
chat-anotado-en = Noted in "{ $chat }"
chat-dictado-preparando = Getting the microphone ready…

# The teleprompter: the text scrolls by and you read it aloud while it
# records. There is no synthetic voice anywhere, same as on the phone.
telepronter-titulo = Read aloud
telepronter-ensayar = Rehearse
telepronter-parar = Stop
telepronter-grabar = Record
telepronter-terminar = Finish
telepronter-tirar = Discard
telepronter-velocidad = speed and size
telepronter-preparate = Get ready
telepronter-muy-corta = That reading was too short
telepronter-sin-micro = No microphone available
chat-telepronter-borrador = What is typed in the box
chat-telepronter-sin-texto = There is no text to read: type something in the box or attach a .txt or .md
chat-telepronter-abierto = The teleprompter is already open
chat-telepronter-hecha = Reading saved as a voice note

# The capture stack: the little pile in the corner (icon and panel).
pila-titulo-una = 1 capture
pila-titulo-varias = { $cuantas } captures stacked
pila-copiar-elegidas = Copy selected
pila-copiar-todas = Copy all
pila-quitar = Remove
pila-copiadas = { $cuantas } captures copied: paste them with Ctrl+V

# The drawing editor's properties panel (Excalidraw's).
panel-trazo = Stroke
panel-fondo = Background
panel-relleno = Fill
panel-grosor = Stroke width
panel-estilo-trazo = Stroke style
panel-presion = Pressure
panel-trazo-a-mano = Sloppiness
panel-bordes = Edges
panel-tipo-flecha = Arrow type
panel-fuente = Font family
panel-tamano-fuente = Font size
panel-alineacion-texto = Text align
panel-puntas = Arrowheads
panel-opacidad = Opacity
panel-capas = Layers
panel-alinear = Align
panel-acciones = Actions
panel-colores = Colors
panel-tonos = Shades
panel-codigo-hex = Hex code

## The canvas paper (Excalidraw viewBackgroundColor)
fondo-lienzo = Canvas background
fondo-papeles-del-movil = Phone papers
fondo-lienzo-menu = Canvas background…

## Export and print the canvas (G1, G2, G3, F11)
exportar-menu = Export…	Ctrl+Shift+E
exportar-copiar-png = Copy as PNG	Ctrl+Shift+C
exportar-titulo = Export the canvas
exportar-que = What
exportar-todo = Whole canvas
exportar-seleccion = Selection
exportar-marcos = Each frame
exportar-escala = Scale
exportar-transparente = Transparent background
exportar-tipo-png = PNG image
exportar-tipo-svg = SVG drawing
exportar-tipo-pdf = PDF document
exportar-tipo-html = Single-file web page
exportar-vacio = There is nothing to export with this.
exportar-fallo = The canvas could not be exported.
imprimir-menu = Print…	Ctrl+P
imprimir-vacio = There is nothing to print.
imprimir-fallo = The canvas could not be printed.
exportar-chat = Export…
imprimir-chat = Print…
# F11: imprimir con vista previa (el dialogo de Windows y el boton de la barra)
imprimir-pista = Print… (Ctrl+P)
imprimir-que = What to print
imprimir-que-marcos = Each frame on its own page
imprimir-que-todo = The whole canvas on one page
imprimir-que-seleccion = Only the selection
marca-elige = What do you mark it with? (1-9, 0) · Esc to cancel
marca-plantar = Click on the canvas where the mark goes · Esc cancels
marca-vista-guardada = View saved with the mark · Shift+click it to update
hojita-borrar = Clear
hojita-insertar = Insert
hojita-pegar = As a pin

# The share sheet (compartir.rs): one for everything, like the phone's.
compartir-titulo = Share
compartir-menu = Share…	Ctrl+Shift+S
compartir-proyecto = Share…
compartir-lector = Share…  (Ctrl+Shift+S)
compartir-boton = Share
compartir-guardar = Save as…
compartir-copiar = Copy to the clipboard
compartir-wifi = By Wi‑Fi to my devices
compartir-boton-copiar = Copy
compartir-boton-wifi = Wi-Fi
compartir-boton-enlace = Link
compartir-enlace-pista = Uploads it to litterbox (3 days) and copies the link: anyone with it can open it
compartir-enlace-subiendo = Uploading…
compartir-enlace-copiado = Link copied · deleted in 3 days
compartir-enlace-fallo = Could not upload: { $motivo }
compartir-web = Web page (HTML)
compartir-adjuntos = Attachments
compartir-pdf = PDF
compartir-png = PNG image
compartir-jpg = JPG image
compartir-svg = SVG drawing
compartir-original = Original
compartir-originales = Originals
compartir-editable = Editable
compartir-texto = Text
compartir-csv = Table (CSV)
compartir-pindesk = PinDesk (.pindesk)
compartir-dxf = DXF
compartir-md = Markdown
compartir-exportar = Export…
compartir-paginas-de = What to include · { $marcadas } of { $total }
compartir-una-pagina = Which page
compartir-va-entero = Goes whole, as it is
compartir-todas = All
compartir-ninguna = None
compartir-preparando = Preparing…
compartir-marca-alguna = Tick some page
compartir-en-cuanto-este = As soon as it is ready
compartir-peso-ficheros = { $peso } · { $n } files
compartir-peso-sale-como = { $peso } · goes out as “{ $nombre }”
compartir-guardado = Saved: { $nombre }
compartir-copiado = Copied to the clipboard
compartir-no-se-pudo = It could not be prepared
compartir-nada = There is nothing to share here.
compartir-coma-decimal = .
compartir-lienzo = Canvas
compartir-lienzo-entero = Whole canvas
compartir-marco = Frame
compartir-pagina = Page
compartir-anotada = With the notes
compartir-sin-nombre = Untitled
compartir-tipo-lienzo = Canvas
compartir-tipo-pagina = PDF page
compartir-tipo-foto = Photo
compartir-tipo-tabla = Table
compartir-tipo-miniapp = Mini-app
compartir-tipo-voz = Voice note
compartir-tipo-nota = Note

# Drawing tools: the ones shown in the canvas, the reader, pins and the
# screen annotator. Turning one off removes it from the bar and its key.
herramientas-lazo = Lasso
herramientas-rectangulo = Rectangle
herramientas-rombo = Diamond
herramientas-elipse = Ellipse
herramientas-flecha = Arrow
herramientas-flecha-codos = Elbow arrow
herramientas-flecha-libre = Freehand arrow
herramientas-linea = Line
herramientas-lapiz = Pen
herramientas-grafito = Pencil
herramientas-texto = Text
herramientas-borrador = Eraser
herramientas-resaltador = Highlighter
herramientas-foco = Spotlight
herramientas-lupa = Magnifier
herramientas-mosaico = Mosaic
herramientas-arco = Arc
herramientas-serie = Numbered steps
herramientas-punto = Labelled point
herramientas-cota = Dimension
herramientas-escalar = Calibrate scale
herramientas-escala-grafica = Scale bar
herramientas-marco = Frame
herramientas-relleno = Fill bucket
herramientas-recortar = Trim
herramientas-extender = Extend
herramientas-copiar-estilo = Copy style
herramientas-vinculo = Link between two areas

## D10: a PowerPoint in the chat (diapositivas.rs)
diapositivas-titulo = Presentation
diapositivas-no-es = This is not a presentation
diapositivas-keynote = Keynote files can't be read directly: export to PowerPoint or PDF
diapositivas-sin-powerpoint = Presenting a PowerPoint needs PowerPoint installed
diapositivas-abrir-con-otra = Open it with another app?
diapositivas-preparando = Preparing the presentation with PowerPoint…
diapositivas-no-se-pudo = Could not prepare the presentation
diapositivas-no-esta = The presentation is no longer on this computer
diapositivas-siguiente = Next
diapositivas-notas = Notes
diapositivas-sin-notas = This slide has no notes
diapositivas-fin = End of the presentation
diapositivas-transiciones-si = Transitions on (T)
diapositivas-transiciones-no = Transitions off (T)

## Chat: a page from a project, the link card, «Received from» and the inbox
chat-sin-paginas = No project has pages to attach
chat-recibido-de = Received from { $de }
# Linked versions in a shared chat (27-oct-2026): touching someone else's
# message makes your version, which replies to theirs, and theirs stays as is.
chat-version-sola = Version
chat-version-sola-n = Version { $n }
chat-version-de = Version of { $quien }'s
chat-version-de-n = Version { $n } of { $quien }'s
chat-version-de-lo-tuyo = Version of yours
chat-version-de-lo-tuyo-n = Version { $n } of yours
chat-version-de-otro = Version of another message
chat-version-de-otro-n = Version { $n } of another message
chat-version-de-la-lista = Version { $n } · { $quien }
chat-version-tuya = Version { $n } · yours
chat-versiones = { $cuantas ->
    [one] 1 version
   *[other] { $cuantas } versions
  }
chat-version-es-de = This is { $quien }'s: if you change it, it's saved as your version and theirs isn't touched
chat-version-guardada = Saved as your version; the original wasn't touched
chat-version-no = Couldn't prepare your version
chat-fecha-corta = { $mes } { $dia }
chat-enlace-no-abre = The link could not be opened

## D11: a spreadsheet in the chat is a book of tables (ventana_chat/libro.rs)
hoja-preparando = Getting the sheet ready to edit…
hoja-editar-aviso = Changes are saved in the chat sheet; the original file stays the same
hoja-editando = Editing · Esc to view
hoja-rango-grande = Too many cells to do at once
hoja-no-editable = This sheet has no table: it cannot be edited
hoja-fondo-sin = No color
hoja-letra-automatica = Automatic
hoja-color-amarillo = Yellow
hoja-color-verde = Green
hoja-color-azul = Blue
hoja-color-rosa = Pink
hoja-color-morado = Purple
hoja-color-naranja = Orange
hoja-color-gris = Gray
hoja-color-celeste = Light blue
hoja-color-rojo = Red
hoja-numero-general = General
hoja-numero-numero = Number (1,234.50)
hoja-numero-moneda = Currency
hoja-numero-porcentaje = Percent (12.50 %)
hoja-numero-fecha = Date

## D9: find in the document (buscador.rs, visor.rs, lector_pdf.rs)
buscar-pista = Find in document
buscar-cuenta = { $n } of { $total }
buscar-nada = No results
buscar-leyendo = Reading the text…
buscar-sin-texto = This PDF has no text (it's an image)
buscar-cifrado = Can't search an encrypted PDF

## D5: rename from the reader (renombrar_doc.rs)
renombrar-hecho = Now called "{ $nombre }"
renombrar-ya-existe = There's already a file called "{ $nombre }"
renombrar-no-se-pudo = Couldn't change the name

## Canvas: zone, laser, image, shapes, graph and present (F8, F12, F14, G5)
herramientas-zona = Zone (rounded copy)
herramientas-laser = Laser pointer
herramientas-imagen = Image
herramientas-figuras = Shapes
figuras-grafica = Graph of a function…
figuras-tabla-en-blanco = Blank table
figuras-pegar-tabla = Paste table (from Excel)
figuras-recta = Number line
figuras-plano = Cartesian plane
figuras-espacio = xyz space
figuras-coordenadas = Coordinate table…
figuras-coordenadas-serie = Coordinates: series
figuras-coordenadas-nueva = New coordinate series…
figuras-coordenadas-esconder = Hide the series
figuras-coordenadas-ver = Show the series
coordenadas-titulo = Coordinate table
coordenadas-ayuda = X and Y with comma or point, Y goes up · Paste: from Excel or a CSV · no rows removes the series · Enter: accept · Esc: cancel
figuras-guardar-seleccion = Save selection as a shape…
figuras-quitar = Remove
figuras-mis-figuras = My shapes
figuras-ventana-titulo = Shapes
figuras-ventana-subtitulo = { $n } shapes and templates
figuras-ventana-buscar = Search shapes
figuras-ventana-todas = All
figuras-ventana-insertar-seccion = Insert
figuras-ventana-insertar = Insert
figuras-ventana-guardar-seleccion = Save selection
figuras-ventana-vacio = No shape matches
figuras-ventana-elige = Pick a shape to see it large
figuras-ventana-piezas = { $n } pieces
figuras-ventana-intervalo = Range
figuras-ventana-desde = From
figuras-ventana-hasta = To
figuras-ventana-de-a = Split every … (one sheet each)
figuras-ventana-de-a-pista = All on one sheet
figuras-ventana-semanas-desde = From week
figuras-ventana-semanas-hasta = To week
figuras-ventana-mes = Month
figuras-ventana-meses = How many months
figuras-ventana-una-hoja = 1 sheet
figuras-ventana-hojas = { $n } sheets
figuras-ventana-renombrar = Rename
figuras-ventana-quitar-seguro = Click again to remove it
# Más figuras (las del servidor) y Subir SVG (Android v0.207.0)
figuras-mas = More shapes
figuras-subir-svg = Upload SVG
figuras-svg-subidas = { $n } SVG shapes in “My shapes”
figuras-servidor-cargando = Reading the list of shapes…
figuras-servidor-fallo = Couldn't read the list of shapes: { $motivo }
figuras-servidor-reintentar = Retry
figuras-servidor-resumen = { $descargadas } of { $total } downloaded · { $figuras } shapes
figuras-servidor-descargar-todas = Download all ({ $kb } KB)
figuras-servidor-paquete = { $n } shapes · { $kb } KB
figuras-servidor-descargada = downloaded
figuras-servidor-ver = View and pick
figuras-servidor-descargar = Download
figuras-servidor-quitar = Remove
figuras-servidor-bajando = Downloading…
figuras-servidor-paquetes = Packs
figuras-servidor-elegir-pista = Tick the ones you want for your list.
figuras-servidor-anadir = Add { $n } to “My shapes”
figuras-servidor-descargar-todo = Download all of it
figuras-servidor-explica = Download only the categories you use (they show up in their category, offline too), or open one and pick a few for “My shapes”. To make a shape, draw it, select it and press “Save selection”.
figuras-servidor-anadidas = { $n } in “My shapes”
figuras-servidor-ya-estaban = They were already in “My shapes”
figuras-servidor-descargado = “{ $nombre }”: { $n } shapes downloaded
figuras-servidor-fallo-paquete = “{ $nombre }”: { $motivo }
figuras-nombre-titulo = Save as a shape
figuras-nombre = Name
figuras-nombre-ayuda = Enter: save · Esc: cancel
figuras-sin-tabla = The clipboard has no table
grafica-titulo = Graph of a function
grafica-formulas = y = (one curve per line)
grafica-x-desde = x from
grafica-x-hasta = x to
grafica-y-desde = y from
grafica-y-hasta = y to
grafica-escala = Pixels per unit
grafica-ayuda = Enter: insert · Shift+Enter: another curve · Tab: next field · Esc: cancel · piecewise: x^2 si x<0; 2x si x>=0
grafica-limites-mal = The limits make no sense: "from" must be less than "to"
grafica-sin-formula = Type a formula
grafica-formula-mal = Can't understand:
grafica-solo-x = It can only use x:
presentar-ayuda = ← → PgDn: next · B: black · J: laser · L: pen · Esc: exit
vista-mirando = View only · the pencil on the right edits · F5: present

## --- Voice: two languages, lyrics, teleprompter, pronounce, conversation, call (B6-B11) ---

ajustes-voz-segundo = Second language of voice notes
ajustes-voz-modo = With two languages
ajustes-voz-modo-cada-uno = Each part as it was said
ajustes-voz-modo-todo-en-uno = All in the first one
ajustes-voz-ninguno = None
ajustes-voz-ingles = English
ajustes-voz-espanol = Spanish
ajustes-voz-portugues = Portuguese
chat-letra-editar = Edit the lyrics
chat-letra-editando = The lyrics are already being edited
chat-letra-guardar = Save
chat-letra-guardada = Lyrics saved
chat-cancelar-caja = Cancel
chat-llamada-secreta = Secret call
telepronter-pausa = Pause
telepronter-seguir = Resume
telepronter-velocidad-muy-lenta = very slow
telepronter-velocidad-lenta = slow
telepronter-velocidad-normal = normal
telepronter-velocidad-rapida = fast
telepronter-velocidad-muy-rapida = very fast
pronunciar-titulo = Pronounce
pronunciar-manten = Hold the space bar (or the microphone) and speak
pronunciar-suelta = Release to hear yourself
pronunciar-otra-vez = Hold again to repeat it
pronunciar-guia = Guide
pronunciar-guia-texto = Write a text
pronunciar-guia-fichero = An image, a PDF or a note from this computer
pronunciar-sin-guia = No guide: write one, or bring an image, a PDF or a note
pronunciar-repetir = Hear again (R)
pronunciar-guardar = Save to the chat (Ctrl+G)
pronunciar-ya-guardada = Saved
pronunciar-guardado = Saved; it is being transcribed so you can see what was understood
pronunciar-idioma = Language you practise
pronunciar-idioma-ajustes = The usual one
pronunciar-oir-texto = Hear the text
pronunciar-sin-voz = Windows has no voice for that language
pronunciar-no-se-pudo = That could not be opened
pronunciar-toma = Last take: { $duracion }
pronunciar-pagina = Page { $pagina } of { $paginas }
pronunciar-abierto = Pronounce is already open
conversacion-titulo = Conversation
conversacion-explicacion = It records non-stop; each person presses their number (1 to 9) when they start talking, and 0 when nobody is. The transcript comes out with the names.
conversacion-cuantos = How many people are talking?
conversacion-persona = Person { $n }
conversacion-empezar = Start recording
conversacion-terminar = Finish and transcribe
conversacion-turnos = { $n } turns
conversacion-hablando = Talking…
conversacion-teclas = Press the number of who is talking · 0: nobody
conversacion-transcribiendo = Transcribing the conversation…
conversacion-abierta = The conversation is already open
llamada-titulo = Call
llamada-entrante = Incoming call
llamada-contestar = Answer
llamada-colgar = Hang up
llamada-altavoz = Speaker
llamada-perdida = Missed call

## PDF zone (E9): merge PDF pages into one canvas, as on the phone
fusionar-paginas = Merge into one canvas
fusionar-paginas-empieza = Putting the pages together in a canvas…
fusionar-paginas-hecho = Done: “{ $nombre }” is now in the project
fusionar-paginas-no = Those pages could not be merged

## Universe zone (batch 2: H2, H3, M1): the Cosmos theme outside the universe
ajustes-tema-cosmos = Cosmos theme (starry sky in the chat)

## Zona pines (tanda 2: C3, C4, L3): magic word, board, sheet and tools
pin-convertir-en = Convert to
pin-herramienta-temporizador = Timer
pin-herramienta-cronometro = Stopwatch
pin-herramienta-tareas = To-do list
pin-herramienta-contador = Counter
pin-herramienta-gastos = Expenses
pin-herramienta-pizarra = Board
pin-herramienta-ruleta = Roulette
pin-herramienta-lienzo = Canvas
pin-herramienta-hoja = Sheet
pin-herramienta-tabla = Table
pin-fondo-pizarra = Board background
pin-pizarra-blanca = White
pin-pizarra-negra = Black
pin-pizarra-azul = Slate blue
pin-pizarra-verde = Chalkboard green
pin-pauta-lisa = Plain
pin-pauta-cuadros = Grid
pin-pauta-rayas = Lines
pin-pauta-columnas = Columns
pin-pauta-puntos = Dots
pin-tiempo-cumplido = Time's up
pin-hoja-nombre = Sheet

## Window groups (H9) and Markdown note editor (H12)
bandeja-grupos-ventanas = Window groups…
chat-adj-nota-md = Note
chat-editar-nota = Open in the note editor
grupos-nada-abierto = No open canvases, documents or notes to save
grupos-guardar = { $n ->
    [one] Save the open window as a group…
   *[other] Save the { $n } open windows as a group…
}
grupos-abrir = Open “{ $nombre }” · { $n }
grupos-borrar = Delete “{ $nombre }”
grupos-alguna-falta = Some window in the group can no longer be opened
grupos-sin-nombre = Group
grupos-nombre = Window group name
grupos-guardar-boton = Save
grupos-pista = Ctrl+G adds the pin or document in front · Ctrl+Shift+G picks the group
grupos-nuevo = New group…
grupos-anadido = Added to “{ $nombre }”
grupos-ya-estaba = Already in “{ $nombre }”: its current position is saved
grupos-no-se-agrupa = This can't be added to a group
grupos-guardado = Group “{ $nombre }” saved
grupos-faltan = Not found: { $nombres }
grupos-pedido-anadidos = Added to “{ $nombre }”: { $nombres }
grupos-pedido-no-se-agrupan = These can't be added to a group: { $nombres }
grupos-pedido-no-existe = There is no group “{ $nombre }”
grupos-falta-archivo = not found
grupos-tipo-nota = Note
grupos-tipo-lienzo = Canvas
grupos-tipo-pin = Pin
grupos-abrir-todo = Open all
grupos-cerrar-todo = Close all
grupos-vacio = Empty: press Ctrl+G on a pin or a document
grupos-anadir-abierto = Add everything open
grupos-usar-atajo = Use with Ctrl+G
grupos-quitar = Remove from group
grupos-renombrar = Rename…
nota-md-nueva = New note
nota-md-sufijo = PinDesk note
nota-md-negrita = Bold
nota-md-cursiva = Italic
nota-md-tachado = Strikethrough
nota-md-codigo = Code
nota-md-enlace = Link
nota-md-titulo1 = Heading
nota-md-titulo2 = Subheading
nota-md-titulo3 = Section
nota-md-lista = List
nota-md-numerada = Numbered list
nota-md-casilla = Task list
nota-md-marcar = Check or uncheck the task
nota-md-cita = Quote
nota-md-bloque = Code block
nota-md-raya = Divider
nota-md-formula = Formula
nota-md-cortar = Cut
nota-md-copiar = Copy
nota-md-pegar = Paste
nota-md-guardar = Save
nota-md-copia = Save a .md copy…
nota-md-tipo = Markdown note
nota-md-no-guardada = The note could not be saved. Close anyway and lose the changes?
nota-md-mayus = Shift
nota-md-intro = Enter

# H12, the new note editor window (header, toolbar, menus and tables)
nota-md-compartir = Share
nota-md-tabla = Table
nota-md-imagen = Image
nota-md-fecha = Today's date
nota-md-pista-barra = Type / in the note for more
nota-md-cambiar-titulo = Rename
nota-md-fila-encima = Insert row above
nota-md-fila-debajo = Insert row below
nota-md-quitar-fila = Delete row
nota-md-columna-izquierda = Insert column left
nota-md-columna-derecha = Insert column right
nota-md-quitar-columna = Delete column
nota-md-quitar-tabla = Delete table
nota-md-boton-fila-mas = + Row
nota-md-boton-fila-menos = − Row
nota-md-boton-columna-mas = + Column
nota-md-boton-columna-menos = − Column
nota-md-meses = Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec
## Note tables: merge and colour cells (H12)
nota-md-boton-combinar = Merge
nota-md-boton-color = Colour
nota-md-combinar-celdas = Merge cells
nota-md-separar-celdas = Unmerge cells
nota-md-color-fondo = Background colour
nota-md-color-letra = Text colour
nota-md-aplicar-a = Cells|Whole row|Whole column
nota-md-nombres-fondo = No colour|Red|Green|Blue|Yellow
nota-md-nombres-letra = Automatic|Red|Green|Blue|Orange
nota-md-pista-color = Whole rows and columns: right-click
nota-md-imagen-no-copiada = The image could not be copied next to the note.

## Note comments (H12, Sep 30): the panel on the right
nota-md-com-titulo = Comments
nota-md-com-comentar = Comment
nota-md-com-ninguno = No comments
nota-md-com-pista = Select some text and press Comment (Ctrl+Alt+M)
nota-md-com-sin-ancla = Their text is no longer in the note
nota-md-com-responder-pista = Reply…
nota-md-com-responder = Reply
nota-md-com-guardar = Save
nota-md-com-cancelar = Cancel
nota-md-com-editar = Edit
nota-md-com-borrar = Delete
nota-md-com-resuelto = resolved
nota-md-com-ver-resueltos = Show resolved
nota-md-com-ocultar-resueltos = Hide resolved
nota-md-com-editado = edited
nota-md-com-borrar-hilo = Delete the comment and its replies?

## Markdown notes: images and live pages (H12)
nota-md-pagina-viva = Page from a project
nota-md-enlace-hoja = Link to a sheet
nota-md-captura = Screenshot
nota-md-ver-grande = View full size
nota-md-abrir-hoja = Open the sheet
nota-md-foto-pequena = Small
nota-md-foto-mediana = Medium
nota-md-foto-grande = Large
nota-md-foto-columna = Column width
nota-md-quitar-foto = Remove image
nota-md-hoja-borrada = The sheet is gone: this is the last copy
nota-md-otros-proyectos = Other projects
nota-md-sin-hojas = There are no project sheets to add to the note yet.
nota-md-solo-imagenes = Only images can be dropped here.
chat-insertar-en-nota = Insert into a note

## Canvas: weld vertices and number points (lienzo-geometria, 26-sep)
herramientas-nudo = Weld vertices
herramientas-bolita = Ball: sweep over to select
lienzo-punto-serie = Point labels
lienzo-cota-pedir = Ask for the length when drawn
lienzo-panel-dureza = Pencil grade
lienzo-guia-corto = Guide
lienzo-panel-guias = Guide lines
lienzo-cota-titulo = How long and which way? (Tab switches field)
lienzo-cota-largo = Length
lienzo-cota-angulo = Angle

## Canvas: image (zone, magnifier, pixelate, share and reference; Sep 26)
lienzo-referencia-menu = Reference image…
lienzo-pegar-menu = Paste
lienzo-pista-compartir = Share… (Ctrl+Shift+S)
lienzo-pista-lupa = Magnifier (Q): on the canvas, tap a closed shape to show what lies beneath, enlarged; on screen, zooms under the cursor
lienzo-pista-mosaico = Pixelate (mosaic): drag over what you want to hide
lienzo-pista-zona = Zone (Z): drag a box to get a cropped copy you can move
lienzo-panel-mosaico = Cover
lienzo-panel-aumento = Magnification
lienzo-panel-guia = Pointer
# The spotlight (Propiedad.OSCURECER and Propiedad.ZONA on the phone)
lienzo-panel-oscurecer = Darken
lienzo-panel-zona-foco = Lit area
lienzo-pista-foco = Spotlight (F): tap a closed shape and the area around it darkens, inside its frame
lienzo-pista-serie = Numbered steps: each click places the next number

## The Chat / Functions switch in the chat title bar
proyectos-interruptor-chat = Chat
proyectos-interruptor-funciones = Functions
## The Functions screen: its tiles, in order
funciones-titulo = Functions
funciones-grabar = Record meeting
funciones-grabar-detalle = Class or meeting, with screenshots and transcript
funciones-lienzo = New canvas
funciones-lienzo-detalle = A blank canvas to draw or trace on
funciones-tareas = Tasks
funciones-tareas-detalle = The task lists of all your chats
funciones-timeline = Timeline
funciones-timeline-detalle = Your day minute by minute, and your lessons
funciones-horario = Timetable
funciones-horario-detalle = Your classes this week, with a reminder before
funciones-galeria = Screenshots
funciones-galeria-detalle = Every screenshot you have saved
funciones-figuras = Shapes
funciones-figuras-detalle = Your shape library for canvases
funciones-cuadernos = Notebooks
funciones-cuadernos-detalle = All your notebooks, from every chat
funciones-cuaderno-lienzo = Notebook canvas
funciones-cuaderno-lienzo-detalle = A canvas on A4 notebook sheets, one below the other
funciones-color = Theme colour
funciones-color-detalle = Choose the colour of the whole app
cuadernos-titulo = Notebooks
cuadernos-nuevo = New notebook
cuadernos-vacio-titulo = No notebooks yet
cuadernos-vacio = Create one with “New notebook” or, in a chat, with “Add to notebook…” in any message’s menu.
cuadernos-cuenta = { $n ->
    [one] { $n } notebook
   *[other] { $n } notebooks
} · { $chats ->
    [one] { $chats } chat
   *[other] { $chats } chats
}
figuras-mias = My shapes
figuras-todas = All
figuras-vacia = No shapes yet. On a canvas, select something and “Save as a shape”.
figuras-borrar = Delete the shape
figuras-borrar-seguro = Press again to delete
# El boton de una figura que vino de PinDesk Plantillas; $app es su nombre.
figuras-abrir-en-plantillas = Open in { $app }
figuras-elegir-para = Pick a shape for “{ $chat }”
figuras-adjuntar-a = Attach to “{ $chat }”
figuras-adjuntar-pista = Or double-click the shape, or press Enter.
figuras-adjuntada = Attached to “{ $chat }” ✓
figuras-param-titulo = Parameters
figuras-param-por-hoja = Per sheet
figuras-param-ano = Year
figuras-param-restablecer = Reset
figuras-zoom-pista = Pinch or Ctrl + wheel to zoom · double-click to fit
asistente-adj-figura = Shape
asistente-adj-pedir-figura = Ask for a new shape
asistente-pide-figura = Make me a shape of 
asistente-mejora-figura = Improve the shape “{ $figura }”: 
chat-guardar-en-figuras = Save to my shapes
chat-figura-sin-nombre = Shape from { $chat }
chat-figura-guardada = Saved to your shapes as “{ $nombre }”
chat-figura-vacia = That canvas is empty: nothing to save
figuras-titulo = Shapes
figuras-buscar = Search a shape…
# The ☀/☾ switch of the shape panels: day templates or their «(night)» twins.
figuras-sin-resultados = No shape has that in its name or its texts.
figuras-de-serie = built-in
figuras-tuya = yours
figuras-mide = Size
figuras-piezas = Pieces
figuras-textos = Texts it has
figuras-lineas = { $n } lines
figuras-formas = { $n } shapes
figuras-de-texto = { $n } texts
figuras-trazos = { $n } hand strokes
figuras-otras = { $n } others
bandeja-figuras = Shapes…

## --- Canvas: graph and table dialogs, put into a cell (F12/F14) ---
cajetin-cancelar = Cancel
grafica-insertar = Insert
figuras-guardar = Save
figuras-editar-tabla = Edit table… (Enter)
figuras-meter-en-celda = Put the selection into its cell
tabla-blanco-titulo = Blank table
tabla-pegada-titulo = Pasted table
tabla-editar-titulo = Edit table
tabla-insertar = Insert
tabla-aplicar = Apply
tabla-mas-fila = + Row
tabla-menos-fila = − Row
tabla-mas-columna = + Column
tabla-menos-columna = − Column
tabla-cabecera = Header
tabla-pegar = Paste
tabla-ayuda = Tab and arrows: another cell · − removes the active cell's row or column · Enter: accept · Esc: cancel

## --- Canvas: the Zone to the project chat (F8, mandarLaZona on the phone) ---
zona-arrastra-copia = Drag: a copy comes out
zona-arrastra-chat = Drag: it goes to the project chat
zona-al-chat = To chat
zona-mandada = Zone sent to the «{ $proyecto }» chat
zona-no-mandada = The zone could not be sent
zona-viene-pdf = PDF «{ $proyecto }» → page { $pagina }
zona-viene-lienzo = Canvas «{ $nombre }»
zona-nombre-pagina = Zone of page { $pagina }
zona-nombre-lienzo = Zone of { $nombre }
zona-lienzo = canvas
zona-hoja-lienzo = Canvas
# Linked zone that leads to no canvas (salto_por_enlace).
zona-enlace-roto = This zone does not lead to any canvas in this project

## The canvas toolbar grouped like the phone's (GRUPOS_DE_FABRICA)
herramientas-mano = Select and move
herramientas-imprimir = Print
herramientas-compartir = Share
barra-grupo-elegir = Other ways to select
barra-grupo-trazar = Freehand
barra-grupo-formas = Shapes
barra-grupo-flechas = Arrows and lines
barra-grupo-arreglar = Fix what is drawn
barra-grupo-nombrar = Text and labels
barra-grupo-tapar = Cover and point
barra-grupo-medir = Measure
barra-grupo-marco = Frame and image
barra-grupo-sacar = Share and print
barra-pista-mano = Select and move (M)
barra-pista-deshacer = Undo (Ctrl+Z)
barra-pista-rehacer = Redo (Ctrl+Y)
barra-pista-salir = Exit (Esc)
ajustes-herramientas-sueltas = Always visible
ajustes-herramientas-donde = Tools in
ajustes-herramientas-donde-ayuda = Turn off the ones you don't use in one place; they stay elsewhere.
ajustes-herramientas-sitio-todos = Everywhere
ajustes-herramientas-sitio-pantalla = Screen
ajustes-herramientas-sitio-pin = Pins
ajustes-herramientas-sitio-lienzo = Canvas
ajustes-herramientas-sitio-lector = Reader


## «Save» in the viewers of files opened from outside (passing mode, Android 15a52aed)
guardar-de-paso = Save to a chat
guardar-de-paso-guardados = To «Saved messages»
guardar-de-paso-en = To «{ $chat }»
guardar-de-paso-hecho = Saved to «{ $chat }», with your notes
guardar-de-paso-fallo = It could not be saved to the chat
guardar-de-paso-copia = A copy as is…
guardar-de-paso-copia-titulo = Save a copy
guardar-de-paso-copia-fallo = Couldn't save the copy: { $motivo }
## La pastilla de arriba de lo abierto de paso (desde Flow, el Explorador...)
paso-abrir-con-otra = Open with another app
paso-guardar-en-el-chat = Save to chat
paso-guardado = Saved ✓
paso-ocultar = Hide this bar
paso-sin-visor = PinDesk can't show “{ $nombre }”
paso-paquete = “{ $nombre }” is a PinDesk project
paso-importar-proyecto = Import as a new project
compartido-abrir = Open in PinDesk
compartido-en-guardados = Save to “Saved messages”
compartido-en-un-chat = Save to a chat…
compartido-cabecera = Shared with PinDesk: “{ $nombre }”
compartido-cabecera-varios = Shared with PinDesk

## Word and book reader: the four types and four weights of the phone (K16)
lector-letra-serif = Serif
lector-letra-sans = Sans
lector-letra-cursiva = Cursive
lector-grosor-fina = Light
lector-grosor-negra = Black

## Screen annotator: its pill (CapaPantalla.kt on the phone) and saving to «Saved messages»
anotador-rotulo-dibujando = Alt + double middle click: click through
anotador-rotulo-atravesando = Alt + double middle click: draw again
anotador-globo-titulo = Annotated screen
anotador-globo-guardado = Saved to Saved messages
anotador-globo-fallo = Could not save to Saved messages
anotador-globo-copiado = Copied to the clipboard
# Screen annotator: click-through in the toolbar (2026-09-29)
anotador-boton-atravesar = Click through
anotador-pista-atravesar = Click through (Space): the mouse goes to what is underneath and the drawing stays visible. Come back with the hand on the pill or with Alt + middle double-click

# Share sheet: a document PDF with its annotations or clean (2026-09-29)
compartir-con-anotaciones = With annotations
compartir-con-anotaciones-detalle = Ink, margins and bookmarks on top of the PDF; off, the clean PDF

# Share sheet: a PDF web page as lines or as images (2026-09-30, Android v0.98.1)
compartir-texto-buscable = Searchable text
compartir-texto-buscable-detalle = Pages as lines with their text; off, as images

# Secret call: who is calling and call back later (2026-09-30, Android v0.98.6)
chat-quien-llama = Who is calling: { $nombre }
chat-quien-llama-barra = Who is calling:
chat-quien-llama-teclas = Enter: pick the time · Esc leaves it
llamada-volver-en = Call back in
llamada-vuelve-a-las = It will call you back at { $hora }
# La llamada con IA (Android v0.206.0)
llamada-ia-conectando = Connecting…
llamada-ia-pensando = Thinking…
llamada-ia-hablando = Speaking…
llamada-ia-escucho = I'm listening…
llamada-ia-corte = The connection dropped. I'll still do what we talked about and tell you in the chat.
llamada-ia-sin-oido = I can't hear you. I'll let you go.
voz-nube-no-permitida = Your plan doesn't include cloud voice: I'm using this PC's recognizer (Settings › Voice).
voz-nube-solo-pago = Cloud voice is Pro only: I'm using this PC's recognizer (Settings › Voice).
voz-nube-cupo-agotado = You've used all of today's cloud voice: I'm using this PC's recognizer (Settings › Voice).
llamada-ia-adios = Bye for now.
llamada-ia-repite = Sorry, could you say that again?
llamada-ia-nombre = PinDesk AI
llamada-ia-muletilla-vale = Okay.
llamada-ia-muletilla-a-ver = Hmm, let's see…
llamada-ia-muletilla-mirar = One second, let me check.
agente-titulo = PinDesk agent
agente-ayuda = Ask me something: open, search, create tasks or notes, go to a chat… Press the microphone (or Ctrl+Space) to talk; Esc to close.
agente-invitacion = Type or press the microphone…
agente-escucho = Listening… (release to send)
agente-pensando = Working on it…
agente-hablando = Speaking… (Esc to stop)
agente-no-entendi = I didn't catch that. Try again.
agente-sin-oido = There's nothing to listen with: check Settings › Voice.
agente-sin-asistente = The assistant isn't available right now.
agente-escucho-seguido = Listening… (the bottom microphone turns it off)
agente-leyendo-pagina = Reading “{ $nombre }”: page { $hoja } of { $total }…
agente-propuesta-titulo = Proposed changes to “{ $nombre }” (the original stays untouched):
agente-aceptar = Accept
agente-rechazar = Reject
agente-propuesta-aceptada = Done: “{ $nombre }” is now in its chat. The original is unchanged.
agente-propuesta-rechazada = Discarded: “{ $nombre }” stays as it was.
agente-aviso-bucle = I was hearing myself, so I paused the microphone. Tap it to continue.
agente-aviso-eco-guardia = I was hearing myself, so I am not taking that as a request. I am still listening; talk to me whenever you like.
agente-palabra-aprendida = Learned “{ $palabra }”.
agente-palabra-aprendida-oido = Learned “{ $palabra }” (when I hear “{ $oido }”).
agente-palabra-olvidada = Forgot “{ $palabra }”.
agente-palabra-no-estaba = I hadn't learned “{ $palabra }”.
agente-palabra-no-se-guardo = I couldn't save the word on this PC.
agente-estado-micro-silenciado = Microphone muted
agente-ayuda-botones = Ask me something: open, search, create tasks or notes, go to a chat… The top button turns the agent on so you can talk to it (hold it to stop the answer); the bottom one only mutes or opens the microphone. Ctrl+Space: push to talk; Esc to close.
bandeja-llamada-ia = Call the AI…

## H12: editing without marks, the floating toolbar and the note font (Sep 30)
nota-md-texto-normal = Normal text
nota-md-quitar-formato = Clear formatting
nota-md-enlace-pista = Paste or type a link and press Enter
nota-md-emojis = Smile|Laugh|Love it|Fine|Like|Dislike|Thanks|Applause|Party|Done|No|Warning|Heart|Fire|Star|Idea
nota-md-letra-texto = Text font
nota-md-letra-titulos = Heading font
nota-md-tamano = Font size
nota-md-tamanos = Small|Normal|Large|Extra large
nota-md-solo-esta-nota = Only in this note
nota-md-pista-tamano = Ctrl + wheel changes it one step at a time

# --- Notes: embedded documents, chat messages and audio (H12, Oct 1) ---
nota-md-documento = Document
nota-md-del-chat = From the chat
nota-md-audio = Audio
nota-md-abrir = Open
nota-md-quitar = Remove from the note
nota-md-ir-al-mensaje = Go to the message in the chat
nota-md-mensaje-borrado = Deleted message
nota-md-no-esta = Not on this computer
nota-md-pasar-a-texto = Transcribe
nota-md-pasando-a-texto = Transcribing { $pct } %
nota-md-sin-mensajes = This project's chat has no messages to insert (a standalone note has no chat).
nota-md-nota-de-voz = Voice note

## Export a note to Word (H12, 1-oct)
nota-md-exportar-word = Export to Word…
nota-md-tipo-word = Word document
compartir-word = Word

## Requests from other programs (Flow Launcher, scripts; docs/protocolo-pedidos.md)
pedido-tareas = Tasks
pedido-escrito = Written in “{ $proyecto }”.
pedido-al-lienzo = Stacked on the canvas “{ $lienzo }”.
microfono-abriendo = Opening the microphone…
microfono-guardando = Saving…
microfono-parar = Click to stop · Esc discards it
microfono-guardada = Voice note saved
microfono-convertir = Turn into a call
microfono-listo = Done
microfono-cuando = What time should I call you?
microfono-en-15-min = In 15 min
microfono-en-1-hora = In 1 h
microfono-manana = Tomorrow 9:00
microfono-poner = Set the call
microfono-volver = Back
microfono-sonara = It will call you: { $cuando }
microfono-puesta = Done: it will call you { $cuando }
microfono-teclas = Type the time (18:30) or use the arrows · Enter sets it
soltar-aqui = Drop here to add to “{ $proyecto }”
soltar-anadiendo = Adding…
soltar-anadido-uno = 1 added to the chat
soltar-anadidos = { $n } added to the chat
soltar-ninguno = Nothing could be added
chat-anadir-arrastrando = Add by dragging…
pedido-lista-hecha = List “{ $lista }” created in “{ $proyecto }”.
pedido-tabla-hecha = Table “{ $tabla }” created in “{ $proyecto }”.
pedido-tarea-anadida = “{ $tarea }” added to “{ $lista }”.
pedido-tarea-hecha = “{ $tarea }” marked as done.
pedido-tarea-pendiente = “{ $tarea }” is pending again.
pedido-roto = A request from another program was missing something; nothing was done.
pedido-sin-proyecto = That project is no longer in PinDesk.
pedido-sin-mensaje = That message is no longer in the chat.
pedido-no-es-lista = That message isn't a to-do list.
pedido-sin-tarea = The list has no task number { $indice }.
pedido-tarea-vacia = A task with no text isn't added.
pedido-sin-fichero = That file is no longer on disk.
pedido-fallo-disco = What was asked couldn't be saved. Check PinDesk's log.
pedido-tarea-movida = “{ $tarea }” moved to “{ $lista }”.
pedido-tarea-cambio = The list changed while the task was being moved; nothing was touched. Look it up again.
pedido-tarea-quitada = “{ $tarea }” removed from its list.
pedido-tarea-corregida = Task changed: “{ $tarea }”.
pedido-subtarea-anadida = Subtask added: “{ $tarea }”.
pedido-lista-borrada = List “{ $lista }” deleted from “{ $proyecto }”.
pedido-timeline-apuntado = Added to the timeline: “{ $titulo }”.
pedido-sin-capturas = There are no captures yet.
pedido-fuera-de-capturas = That file isn't in the captures folder; it's left alone.
pedido-no-es-imagen = That file isn't an image.
pedido-imagen-no-se-pudo = The image couldn't be copied: { $motivo }
pedido-sin-imagen = The image { $ruta } can't be found; the task wasn't added.
pedido-nada-que-leer = No text arrived to read aloud.
pedido-ocr-copiado = Text copied ({ $n } characters): “{ $texto }”
pedido-ocr-sin-texto = No text was found in the image.
pedido-ocr-no-disponible = Windows OCR is not installed: add a language with text recognition in Settings.
pedido-ocr-fallo = Couldn't read the text in the image: { $motivo }

## Command line and pindesk:// links (Oct 15)
orden-titulo = PinDesk
orden-confirmar-cabecera = A link asks PinDesk to:
orden-confirmar-pregunta = Do it?
orden-motivo-ficheros = It opens or sends files from your disk.
orden-motivo-asistente = It asks the assistant, which can do things in PinDesk.
orden-motivo-microfono = It records with the microphone.
orden-motivo-otros-aparatos = It sends data to your other devices.
orden-motivo-automatizacion = It touches an assistant automation.
orden-motivo-borra = It deletes something.
orden-motivo-cambia = It changes PinDesk data.
orden-prohibido-ruta-no-local = A link can't open network files or paths outside this computer. Nothing was done.
orden-prohibido-crear-automatizacion = A link can't create automations. Nothing was done.
orden-no-se-pudo = PinDesk couldn't do it: { $motivo }
orden-sin-app = PinDesk isn't open and couldn't be started: { $motivo }
orden-sin-respuesta = PinDesk didn't answer. If it's stuck, close it and open it again.
orden-version = This PinDesk is older than the request: update it.
orden-preguntar-titulo = Ask the assistant about { $cuantos ->
    [one] { $nombre }
   *[other] { $cuantos } files
}
orden-preguntar-enviar = Ask
orden-preguntar-cancelar = Cancel

## Capture gallery (2-oct)
galeria-titulo = Captures
galeria-vacia = No captures yet. The ones you copy with Alt + drag will show up here.
galeria-abrir-carpeta = Open folder
galeria-copiada = Copied to the clipboard
galeria-pineada = Pinned
galeria-borrada = Moved to PinDesk's recycle bin
galeria-no-se-pudo = Couldn't do it: { $motivo }
galeria-conservada-aviso = Kept: it is in Saved messages and won't be deleted
bandeja-galeria-capturas = Capture gallery…
# Lessons learned (3-oct, as on the phone)
bandeja-leccion-nueva = New lesson…
bandeja-tareas = ☑ Tasks…
bandeja-timeline = 🕒 Timeline and lessons…

## Tareas (ventana)
tareas-titulo = Tasks
tareas-apuntar-boton = Add
tareas-hechas = Done ({ $n })
tareas-vacia = No tasks yet. Type above and press Enter: it goes to the Inbox, and from there you move it to its group.
tareas-cambio = The list changed in the meantime; it's up to date now. Tick it again.
tareas-mover = Move to…
tareas-mover-titulo = Move “{ $tarea }” to…
tareas-sin-grupos = There are no other task groups yet. Create a task list in a chat and it will show up here.
tareas-movida = Moved to { $lista }
tareas-imagen-no-esta = That image isn't on this computer yet: it will arrive with the sync.
tareas-pegar-no-imagen = Only images or text can be pasted into a task.
tareas-pegar-repetida = That image is already in as { $ficha }.

# Opening a photo that Windows can only read with a Microsoft Store extension.
abrir-falta-extension = Can't open { $nombre }: Windows needs "{ $extension }", free in the Microsoft Store. Install it and open the file again.

## v2-menus
v2menus-responder = Reply
v2menus-anotar-encima = Annotate on top
v2menus-mas = More
v2menus-elegir-varios = Select several
v2menus-tecla-supr = Del
v2menus-tecla-clic = click
v2menus-adj-buscar = Search: table, stopwatch, PDF…
v2menus-adj-mas = MORE
v2menus-adj-nada = Nothing matches your search
v2menus-adj-lienzo = Canvas
v2menus-adj-tareas = To-do list
v2menus-adj-tabla = Table
v2menus-adj-conversacion = Conversation
v2menus-adj-captura = Screenshot
v2menus-adj-pagina = A project page
v2menus-adj-proyecto = Whole project
v2menus-adj-movil = Bring from phone
v2menus-adj-pegar-copiado = Paste what you copied
v2menus-envio-enviar = Send
v2menus-envio-anadir = Add
v2menus-envio-fotos = { $cuantos ->
    [one] 1 photo
   *[other] { $cuantos } photos
} · to { $proyecto }
v2menus-envio-archivos = { $cuantos ->
    [one] 1 file
   *[other] { $cuantos } files
} · to { $proyecto }
## v2-ajustes
ajustes2-titulo = Settings
ajustes2-buscar = Search settings…
ajustes2-nota = Saved when you close with Done or Esc.
ajustes2-nota-punto = = different from the default.
ajustes2-deshacer = Undo
ajustes2-listo = Done
ajustes2-restablecer = Reset { $seccion }
ajustes2-resultados = Results for “{ $busqueda }”
ajustes2-resultados-sub = { $n ->
    [one] 1 setting found across all sections.
   *[other] { $n } settings found across all sections.
  }
ajustes2-sin-resultados = No setting mentions “{ $busqueda }”. Try another word.
ajustes2-sec-general = General
ajustes2-sec-general-sub = How PinDesk starts and what it does with PDFs in the chat.
ajustes2-sec-captura = Capture
ajustes2-sec-captura-sub = How a capture is taken and what happens to it afterwards.
ajustes2-sec-lienzo = Canvas and tools
ajustes2-sec-lienzo-sub = The magnet, freehand strokes and which tools show in the toolbar.
ajustes2-sec-voz = Voice and transcription
ajustes2-sec-voz-sub = Turning voice notes with two languages into text.
ajustes2-sec-atajos = Shortcuts
ajustes2-sec-atajos-sub = Click a box, then press the keys. Delete clears it; Esc cancels.
ajustes2-sec-sincro = Sync
ajustes2-sec-sincro-sub = How this computer finds the phone.
ajustes2-sec-apps = Default apps
ajustes2-sec-apps-sub = Open images and videos with PinDesk from File Explorer.
ajustes2-sec-apariencia = Appearance
ajustes2-sec-apariencia-sub = How the chat looks.
ajustes2-sec-avanzado = Advanced
ajustes2-sec-avanzado-sub = Performance, the pen filter and the settings file.
ajustes2-ver-avanzado = Advanced options
ajustes2-ver-avanzado-ayuda = Less-used options in this section: { $n }
ajustes2-g-arranque = On startup
ajustes2-g-pdf = PDF documents
# Text recognition (OCR) for the whole app: Windows or Indra (docs/ocr.md).
ajustes2-g-ocr = Text recognition (OCR)
ajustes2-ocr-motor = OCR engine
ajustes2-ocr-windows = Windows
ajustes2-ocr-indra = Indra
ajustes2-ayuda-ocr = Used by text capture, «Trace this», pins, the gallery, scanned PDFs and the assistant. Windows comes with the system. Indra (Datalab) reads photos, scans, tilted pages and small print much better, on your PC and offline; choosing it downloads { $megas } MB. Its weights are under Datalab's OpenRAIL-M license: free for personal use, research and companies under $20M; other commercial use needs their license.
ajustes2-ayuda-ocr-indra-listo = Indra is downloaded and reads all the text in the app. If it ever fails, Windows OCR is used.
ajustes2-ayuda-ocr-windows-con-indra = Windows OCR is reading. Indra is still downloaded: choose it to use it, or delete it below.
ajustes2-ocr-bajando = Downloading Indra… { $por-ciento } %. Windows OCR reads in the meantime.
ajustes2-ocr-fallo = Indra could not be downloaded: { $fallo }. Choose it again to retry; Windows OCR reads in the meantime.
ajustes2-ocr-licencia = Indra license
ajustes2-ayuda-ocr-licencia = Code Apache 2.0; weights OpenRAIL-M. Downloaded from Hugging Face.
ajustes2-ocr-corregir = Correct with the dictionary
ajustes2-ayuda-ocr-corregir = With Indra, on Spanish pages: fixes accents and misread letters.
ajustes2-ocr-vocabulario = My vocabulary
ajustes2-ocr-vocabulario-ninguno = None. Names or acronyms Indra should prefer (E030…).
ajustes2-ocr-vocabulario-marcador = term, another term…
ajustes2-ocr-borrar = Delete Indra
ajustes2-ayuda-ocr-borrar = Frees its 26 MB of disk; Windows OCR reads again.
ajustes2-ocr-borrar-boton = Delete
# Transcribe with Whisper or Qwen3-ASR (25-oct-2026, docs/voz-qwen3.md)
ajustes2-voz-motor = Transcribe with
ajustes2-voz-motor-whisper = Whisper base
ajustes2-voz-motor-qwen3 = Qwen3-ASR
ajustes2-ayuda-voz-motor = For voice notes and class or meeting recordings. Whisper base comes built in (160 MB, fast). Qwen3-ASR understands Spanish, meetings and classrooms much better (half the errors or fewer); choosing it downloads { $megas } MB, needs about { $ram } GB of memory while transcribing and takes about four times longer than Whisper. License { $licencia }.
ajustes2-ayuda-voz-motor-qwen3-listo = Qwen3-ASR is downloaded ({ $total } MB, license { $licencia }) and transcribes notes and recordings. It needs about { $ram } GB of memory while transcribing; if it ever fails, Whisper is used.
ajustes2-ayuda-voz-motor-whisper-con-qwen3 = Whisper transcribes. Qwen3-ASR is downloaded: choose it to use it, or delete it below.
ajustes2-ayuda-voz-motor-sin-memoria = Whisper transcribes. Qwen3-ASR needs a PC with 4 GB of memory or more.
ajustes2-voz-motor-bajando = Downloading Qwen3-ASR… { $por-ciento } %. Whisper transcribes meanwhile.
ajustes2-voz-motor-fallo = Could not download Qwen3-ASR: { $fallo }. Choose it again to retry; meanwhile Whisper transcribes.
# El motor de voz unico (Android 45d9962e)
ajustes2-voz-gama = Voice engine
ajustes2-voz-gama-auto = Automatic: { $gama }
ajustes2-voz-gama-alta = High-end
ajustes2-voz-gama-baja = Low-end
ajustes2-ayuda-voz-gama-alta = The whole app listens with the same engine (the agent, the AI call, notes, recordings and the live meeting): Vosk and Qwen3-ASR on this computer, offline. The most accurate.
ajustes2-ayuda-voz-gama-baja = The whole app listens with the same engine (the agent, the AI call, notes, recordings and the live meeting): Vosk on this computer and the PinDesk cloud to refine. Lightweight.
ajustes2-voz-gama-listo = Ready.
ajustes2-voz-gama-falta = { $megas } MB to download.
ajustes2-voz-gama-bajando = Downloading what's missing…
ajustes2-voz-gama-fallo = Couldn't download: { $fallo }.
ajustes2-voz-gama-no-cabe = High-end doesn't fit this computer (it needs about 4 GB of memory): low-end is used.
ajustes2-voz-gama-bajar = Download what the voice engine is missing
ajustes2-ayuda-voz-gama-bajar = { $megas } MB. Downloaded once, then they work offline.
ajustes2-voz-gama-bajar-boton = Download
ajustes2-llamada-afina-qwen3 = Each phrase is refined with Qwen3-ASR on this computer.
ajustes2-llamada-afina-nube = Each phrase is refined in the PinDesk cloud.
ajustes2-llamada-afina-qwen3-falta = With Qwen3-ASR downloaded (Voice engine, high-end), each phrase would be refined on this computer.
ajustes2-voz-qwen3-licencia = Qwen3-ASR model card
ajustes2-ayuda-voz-qwen3-licencia = Qwen3-ASR-0.6B (Alibaba), Apache-2.0: free to use, at work too.
ajustes2-voz-qwen3-borrar = Delete Qwen3-ASR
ajustes2-ayuda-voz-qwen3-borrar = Frees its 988 MB of disk; notes are transcribed with Whisper again.
ajustes2-g-al-capturar = When capturing
ajustes2-g-gif = GIF recording
ajustes2-g-guardar = Saving and cleanup
ajustes2-g-pila = The capture stack
ajustes2-g-ignorados = Ignored programs
ajustes2-g-regiones = Saved regions
ajustes2-g-iman = Magnet
ajustes2-g-trazo = Freehand
ajustes2-g-voz = Voice notes
ajustes2-g-atajos = Global shortcuts
ajustes2-g-sincro = On the local network
ajustes2-g-apps = Opening files
ajustes2-g-tema = Theme
ajustes2-g-lapiz = Pen filter (Natural mode)
ajustes2-g-fichero = The settings file
ajustes2-ayuda-arranque = Starts in the tray, with no windows. Not in portable mode.
ajustes2-ayuda-idioma = Applies from the next start.
ajustes2-g-ventanas = Windows
ajustes2-escala = Interface scale
ajustes2-ayuda-escala = Size of everything in the chat. Also with Ctrl + "+", "-" and "0".
ajustes2-grupos-ventanas = Window groups
ajustes2-ayuda-grupos-ventanas = Save your open windows and reopen them together.
ajustes2-ahorro = Energy saver
ajustes2-ayuda-ahorro = Fewer animations and effects. This is the phone’s “Lite mode”.
ajustes2-g-rendimiento = Performance
rend-equipo-alta = This PC: high end
rend-equipo-media = This PC: mid range
rend-equipo-baja = This PC: entry level or several years old
rend-chip-y-grafica = Processor: { $procesador } · Graphics: { $grafica }
rend-sin-nombres = Processor and graphics not recognized: by memory and cores
rend-razon-ram = little memory
rend-razon-nucleos = few cores
rend-razon-software = software graphics
rend-razon-d3d = graphics without Direct3D 11
rend-razon-integrada = integrated graphics with little memory
rend-razon-procesador = processor from many years ago
rend-razon-grafica = weak graphics (like an Intel HD 4000)
rend-razon-forzado = chosen in the settings file
rend-o-animaciones = Reduced animations
rend-o-animaciones-desc = What moves by itself goes slow or stays still.
rend-o-efectos = No fades
rend-o-efectos-desc = Everything appears and goes at once, without fading.
rend-o-fondo = Still backgrounds
rend-o-fondo-desc = Moving backgrounds stay still.
rend-o-precarga = Half the preloading
rend-o-precarga-desc = Reads less ahead: less memory.
rend-o-rueda = Wheel without gliding
rend-o-rueda-desc = The chat wheel jumps instead of gliding.
rend-o-detalle = Plans and 3D: less detail while moving
rend-o-detalle-desc = While dragging or zooming, tiny details aren't drawn.
rend-o-pdf-ligero = PDF: lightweight rendering (Windows image)
rend-o-pdf-ligero-desc = Pages as an image: less memory, but blurry when zoomed.
rend-o-imagenes = Lower-resolution images
rend-o-imagenes-desc = Canvas photos at 2048 px: less memory.
rend-automatico = Automatic
rend-activada = On
rend-desactivada = Off
rend-auto-si = On automatic, here: on
rend-auto-no = On automatic, here: off
rend-auto-segun = On automatic, here: depending on how it runs
rend-avisar = Tell me if it’s slow
rend-avisar-desc = If something stutters, it offers to lighten it.
rend-inercia = Momentum when moving drawings
rend-inercia-desc = A drawing let go quickly glides a little and slows by itself.
rend-recomendado = Recommended for this PC
rend-recomendado-activa = Turns on: { $lista }
rend-recomendado-nada = Automatic is enough for this PC
rend-recomendado-boton = Apply
rend-aviso-titulo = Lighten it so it runs smoothly
rend-aviso = We noticed it’s running slowly. Shall we optimize?
rend-aviso-texto = “Yes” opens Settings → General → Performance, with each optimization by name and “Recommended for this PC”.
ajustes2-ayuda-pdf-aligerar = After it enters the chat, in the background.
ajustes2-pdf-nivel = How much lighter
ajustes2-ayuda-pdf-nivel = On entry only Exact and Medium are used.
ajustes2-retardo = Delayed capture
ajustes2-ayuda-retardo = Countdown to open a menu or a tooltip before capturing.
ajustes2-color = Color format
ajustes2-ayuda-color = How the eyedropper copies the color.
ajustes2-scroll = Maximum scrolling height
ajustes2-ayuda-scroll = Limit for long captures, so memory doesn't run out.
ajustes2-gif-ritmo = Frames per second
ajustes2-ayuda-gif-ritmo = Fewer = lighter file. 10 or 15 is enough for tutorials.
ajustes2-gif-retardo = Delay before recording
ajustes2-ayuda-gif-retardo = Seconds between pressing “Record” and the first frame.
ajustes2-carpeta = Captures folder
ajustes2-abrir = Open
ajustes2-caducidad = Days until deleted
ajustes2-ayuda-caducidad = Then they go to the Recycle Bin, except the kept ones.
ajustes2-apilar = Stack in the corner
ajustes2-agrupar-bandeja = Group captures
ajustes2-ayuda-apilar = Each capture leaves a box; one Ctrl+V pastes them all.
ajustes2-ayuda-agrupar-bandeja = Several captures in a row, or with “Group” armed, go together in one tray item; one Ctrl+V pastes them all.
ajustes2-esquina = Box corner
ajustes2-ayuda-esquina = On the monitor where the capture was taken.
ajustes2-icono = Time on screen
ajustes2-destello = Capture preview
ajustes2-ayuda-icono = How long the unarmed box stays after the last capture.
ajustes2-ayuda-destello = How long the tab shows the last capture; another capture in that time joins the batch.
ajustes2-ayuda-guardar-copiado = Everything you copy (files, images and text) goes into the tray. What password managers ask not to keep never goes in.
ajustes2-guardar-copiado = Keep what I copy
ajustes2-ayuda-pestana-bandeja = A semi-transparent tab on the right edge, all over Windows: click to see the tray, drop things on it to keep them. It hides while something is full screen.
ajustes2-pestana-bandeja = Tab on the screen edge
ajustes2-g-bandeja = Temporary tray and grouped captures
ajustes2-ayuda-ignorado = While this one is in front, PinDesk shortcuts do nothing.
ajustes2-anadir-programa = Add a program
ajustes2-ayuda-anadir-programa = Type the executable name and press Enter.
ajustes2-anadir = Add
ajustes2-ayuda-region = { $x }, { $y } · { $ancho } × { $alto } px
ajustes2-ayuda-iman = While drawing, the cursor snaps to what is already there.
ajustes2-ayuda-iman-esquinas = Shape corners and line ends.
ajustes2-ayuda-iman-medios = The midpoint of each side.
ajustes2-ayuda-iman-centros = The center of each shape.
ajustes2-iman-radio = Snapping distance
ajustes2-ayuda-iman-radio = In screen pixels.
ajustes2-guias-mover = Alignment guides when moving
ajustes2-ayuda-guias-mover = Aligns what you move with what's nearby. Hold Alt to skip.
ajustes2-predecir-arrastre = Predict the mouse when dragging
ajustes2-ayuda-predecir-arrastre = What you drag moves ahead to stay under the cursor.
ajustes2-cursor-dibujado = Drawn cursor when dragging
ajustes2-ayuda-cursor-dibujado = The cursor is drawn with what you drag so they never separate.
ajustes2-suavizado = Stroke smoothing
ajustes2-ayuda-suavizado = Natural removes the shake of a still hand without delaying the tip.
ajustes2-ayuda-voz-segundo = Whisper also understands this language inside the same note.
ajustes2-ayuda-voz-modo = What to do with what is said in the second language.
ajustes2-g-llamada = AI call · hearing
ajustes2-llamada-oido = What it listens with
ajustes2-llamada-oido-auto = Automatic
ajustes2-llamada-oido-whisper = Whisper
ajustes2-llamada-oido-vosk = Vosk
ajustes2-llamada-oido-windows = Windows
ajustes2-llamada-oido-servidor = Server
ajustes2-llamada-oido-usa = It listens with { $motor } now.
ajustes2-llamada-oido-nada = There's nothing to listen with: download Whisper or Vosk, or sign in to your PinDesk account.
ajustes2-llamada-servidor-si = With your account, the server also listens (Whisper in the cloud) if it says yes when you answer.
ajustes2-llamada-servidor-no = Without a PinDesk account, the server doesn't listen.
ajustes2-llamada-modelo = The model
ajustes2-llamada-modelo-listo = All downloaded: nothing missing to listen.
ajustes2-llamada-modelo-falta = Missing: { $que } (about { $mb } MB).
ajustes2-llamada-modelo-bajando = Downloading… { $pct } %
ajustes2-llamada-bajar = Download now
ajustes2-llamada-micro = Test the microphone
ajustes2-ayuda-llamada-micro = Speak and watch the bar: if it doesn't move, Windows isn't giving PinDesk the microphone.
ajustes2-llamada-micro-probar = Test
ajustes2-llamada-micro-parar = Stop
ajustes2-llamada-micro-mudo = The microphone gives silence: check in Windows that it's allowed and not muted.
ajustes2-llamada-voz = Which voice it speaks with
ajustes2-ayuda-llamada-voz = Microsoft's sounds natural (sends the text); Windows' works offline.
ajustes2-llamada-voz-auto = Automatic
ajustes2-llamada-voz-windows = Windows
ajustes2-llamada-interrumpir = Interrupt by speaking
ajustes2-ayuda-llamada-interrumpir = If you talk while it speaks, it lowers its voice and stops to hear you.
ajustes2-llamada-sensibilidad = Interruption sensitivity
ajustes2-ayuda-llamada-sensibilidad = Low: only with a clear, loud voice. High: it stops at little.
ajustes2-llamada-sens-baja = Low
ajustes2-llamada-sens-normal = Normal
ajustes2-llamada-sens-alta = High
ajustes2-llamada-turnos = Smarter turns
ajustes2-ayuda-llamada-turnos = Knows better when you've finished talking (11 MB, auto download).
ajustes2-llamada-adelantar = Answer ahead
ajustes2-ayuda-llamada-adelantar = As soon as you pause, it starts thinking about the answer.
ajustes2-llamada-muletillas = Fillers
ajustes2-ayuda-llamada-muletillas = If it takes a while to answer, it says “Okay.” or “Hmm, let's see…”.
ajustes2-llamada-dos-idiomas = Understand English and Spanish at once
ajustes2-ayuda-llamada-dos-idiomas = Mix English and Spanish, even in the same sentence.
ajustes2-presencia = Let the phone find me
ajustes2-ayuda-presencia = The phone finds this computer when it opens Sync.
ajustes2-lo-mio = Mine wins
ajustes2-ayuda-lo-mio = When syncing, this computer wins.
ajustes2-vista-rapida = Quick look with the space bar
ajustes2-ayuda-vista-rapida = Select files in File Explorer and press Space to view them.
ajustes2-abrir-con = Offer PinDesk for its formats
ajustes2-ayuda-abrir-con = Shows up in Windows “Open with”. Off, it's removed from the registry.
ajustes2-predeterminada = Default app
ajustes2-ayuda-predeterminada = Windows only lets you choose it in its Settings.
ajustes2-hacer-predeterminada = Make PinDesk the default app…
predet-titulo = Open all your files with PinDesk?
predet-texto = PDFs, photos, videos, drawings and Office files will open in PinDesk with a double-click. Windows asks you to confirm it in Settings.
predet-hacer = Make default
predet-ahora-no = Not now
predet-nunca = Don't ask again
predet-ayuda-titulo = Settings opened
predet-ayuda-11 = Click “Set default” at the top of the PinDesk page.
predet-ayuda-10 = Scroll down to “Set defaults by app”, choose PinDesk and switch each type to PinDesk.
ajustes2-g-formatos = Open files with PinDesk
formatos-pdf = PDF
formatos-planos = AutoCAD drawings
formatos-word = Word documents
formatos-hojas = Excel workbooks
formatos-presentaciones = PowerPoint presentations
formatos-bim = BIM models (IFC and Revit)
formatos-estructuras = Structural models
formatos-obra = Schedules and estimates
formatos-libros = E-books
formatos-notas = Markdown notes
formatos-imagenes = Images
formatos-videos = Videos
formatos-audios = Audio
formatos-propios = PinDesk canvases and projects
paso-anotado-se-queda-titulo = Your annotations are kept
paso-anotado-se-queda = What you annotated on “{ $nombre }” stays in PinDesk for { $dias } days, without touching your folder. Click here to open it and save it to a chat.
ajustes2-ayuda-cosmos = Starry sky behind the chat project list. Applies from the next chat.
ajustes2-estilo-color = Colour style
ajustes2-ayuda-estilo-color = “Aurora”: new colours with clearly separated backgrounds. Turns off Cosmos.
ajustes2-estilo-clasico = Classic
ajustes2-estilo-aurora = Aurora
ajustes2-nivel = Performance level
ajustes2-ayuda-nivel = Automatic measures the computer at startup. Applies from the next start.
ajustes2-medir = Measure editor frames
ajustes2-ayuda-medir = Logs how long each frame takes.
ajustes2-ritmo = Paint right before the refresh
ajustes2-ayuda-ritmo = The pen tip lags less.
ajustes2-paneo = Scroll without repainting
ajustes2-ayuda-paneo = The Windows compositor moves the canvas without repainting.
ajustes2-corte = Cutoff with the pen still
ajustes2-ayuda-corte = Lower = less shake and more lag when starting. Auto = 1 Hz.
ajustes2-beta = How much it follows speed
ajustes2-ayuda-beta = Higher = tip closer to the cursor and more shake. Auto = 0.007.
ajustes2-fichero = Settings file
ajustes2-ayuda-fichero = Hand edits to the file apply after a restart.
ajustes2-abrir-fichero = Open the file
ajustes2-u-s = { $n } s
ajustes2-u-px = { $n } px
ajustes2-u-dias = { $n ->
    [one] 1 day
   *[other] { $n } days
  }
ajustes2-u-hz = { $n } Hz
ajustes2-nunca = Never
ajustes2-siempre = Always
ajustes2-auto = Auto
## v2-buscar
comando-buscar = 🔍 Search PinDesk…
comando-grabar-clase = 🎙 Record class or meeting…
clase-titulo = Record a class or meeting
clase-microfono = Microphone
clase-equipo = Computer sound (Meet, Zoom…)
clase-guardar-en = Save to: { $proyecto }
clase-empezar = Start recording
clase-nada = Choose the microphone, the computer sound or both
clase-captura = Capture
clase-terminar = Finish
clase-capturas = Screenshots: { $n } · one click repeats the area
clase-elige-zona = Pick the area on the screen…
clase-captura-hecha = Screenshot saved at { $minuto }
clase-zona-cambiada = Area changed
clase-en-pausa = Paused: nothing is being recorded
clase-tirar = Press ✕ again to discard the recording
clase-sin-zona = Couldn't capture the area
clase-abriendo = Opening the audio…
clase-guardando = Saving the class…
clase-texto = Transcribing… { $avance } %
clase-bajando = Downloading the recognizer (first time only)… { $avance } %
clase-lista = Saved to “{ $proyecto }”
clase-lista-con-texto = With { $n } screenshots and the transcript. Open it in the chat to see it next to the images.
clase-lista-sin-texto = With { $n } screenshots. For the text, press “Convert to text” on the note in the chat.
clase-sin-texto = Leave it without text
clase-listo = Done
clase-nombre = Class { $fecha }
clase-sin-sonido-equipo = Nothing is heard from the computer: no speakers or headphones are active
clase-video = Video of this screen
clase-video-roto = The video stopped; the audio is still recording
clase-video-guardado = With the screen video.
clase-calidad-ligero = Light
clase-calidad-normal = Normal
clase-calidad-nitido = Sharp
clase-calidad-ligero-pista = 720p video at 10 fps: the smallest files (about 180 MB per hour)
clase-calidad-normal-pista = 1080p video at 15 fps: at most about 300 MB per hour
clase-calidad-nitido-pista = The screen as it is at 30 fps: small text stays readable, bigger files
clase-video-con = Video with { $codificador }
clase-codificador-grafica = the graphics card (barely uses the processor)
clase-codificador-software = the processor
clase-codificador-cpu = the processor, simple mode
clase-zona-perdida = No area was picked: press “Capture” again
clase-salvado = The rest was saved: { $n } screenshots
clase-disco-poco = The disk is running out of space (less than 2 GB)
clase-disco-lleno = Disk almost full: the video was closed and the audio is still recording
clase-suspendido = The computer slept for { $minutos } min; the recording continued on wake
clase-recuperar-titulo = Interrupted recording
clase-recuperar-pregunta =
    A recording was interrupted ({ $nombre }, { $minutos } min) in “{ $chat }”.
    Yes: Recover · No: Discard · Cancel: ask again next time PinDesk opens
clase-recuperar-sin-nada = Only a video that cannot be opened is left of “{ $nombre }”. Delete it?
clase-recuperar-descartar = Discard “{ $nombre }”? The recording will be deleted and cannot be recovered.
clase-recuperar-fallo = “{ $nombre }” could not be recovered. The recording is still safe and will be offered again when PinDesk opens.
clase-texto-de-fondo = Close (keeps going)
clase-abrir-para-estudiar = Open to study
clase-camara-movil = 📱 Phone camera
clase-camara-movil-n = 📱 Phone camera · { $n }
clase-camara-movil-apagada = 📱 Phone camera: off
clase-foto-movil = Photo from the phone · { $minuto }
clase-clip-movil = Clip from the phone · { $minuto }
camara-movil-tarde = From the phone to “{ $titulo }” · { $minuto }
# Photos by their time, from the PC to the phone's recording and collaborators (28-oct-2026).
aporte-captura-al-movil = Screenshot for the phone's recording
aporte-de-la-grabacion = { $movil } is recording · { $minuto }
aporte-enviada = Sent to the phone · { $minuto }
aporte-pendiente = Offline: will be sent when it's back
aporte-fallo = Couldn't capture the screen
chat-adjuntar-a-la-grabacion = Attach to the recording…
chat-adjuntada-a-la-grabacion = In the recording · { $minuto }
chat-sin-grabacion = There's no recording in this chat
chat-colaboradores-todos = Let everyone in the chat add photos
chat-colaboradores-nadie = Only my photos in this recording
clase-hora-sin-comprobar = time not verified
baliza-movil-aislado = Your phone isn’t showing up, though you’re on the same network: this Wi-Fi may keep devices apart (guest, hotel and office networks do) or a firewall may be blocking PinDesk. Connect the PC to the phone’s hotspot, or both to another Wi-Fi. Photos you take wait on the phone and go in at their minute once they find each other.
baliza-movil-otra-red = Your phone is on a different network from this PC. Connect both to the same Wi-Fi (or the PC to the phone’s hotspot). Photos you take wait on the phone and go in at their minute once they find each other.
# In-person meeting (27-oct-2026): the computer's camera, photos and clips.
clase-camara = Camera: { $camara }
clase-camara-buscando = Looking for cameras…
clase-camara-ninguna = No camera: Photo and Clip won't work (the audio is recorded anyway)
clase-foto = Photo
clase-foto-hecha = Photo saved at { $minuto }
clase-camara-abriendo = Opening the camera…
clase-camara-lista = Camera ready: photos at { $medida }
clase-camara-sin = No camera is connected
clase-camara-en-uso = Another app is using the camera (Teams, Zoom…): close it and try again
clase-camara-sin-permiso = Windows doesn't allow camera access: turn it on in Settings › Privacy › Camera
clase-camara-fallo = The camera didn't respond; try again
clase-clip-empezado = Recording a clip with the camera… press ■ to stop it
clase-clip-guardado = Clip saved at { $minuto }
clase-clip-corto = The clip couldn't be closed
# A single recording (29-oct-2026): no modes; Photo, Capture, Screen and Clip on the bar,
# the clock that pauses and ends, and full screen with the topics and the transcript.
clase-unica-sub = Sound always; on the bar, Photo, Capture, Screen and Clip
clase-pantalla-al-empezar = Start recording the screen
clase-pantalla = Screen
clase-clip = Clip
clase-pantalla-encendida = Recording the screen; the audio goes on
clase-pantalla-apagada = Screen off; the audio is still recording
clase-pista-unica = Click the clock: pause · hold it: end · hold “Capture”: an area
# The bar hint now that “Capture” is an area on any screen (8 Dec 2026).
clase-pista-captura = Click the clock: pause · hold it: end · “Capture”: an area on any screen · hold it: every screen
clase-imagenes = { $n } images and clips
clase-completa-temas = What I'm going to say
clase-completa-sin-temas = No topics: add them in “Meeting topics” before starting
clase-completa-dice = What's being said
clase-completa-sin-frases = Listening… sentences show up here as soon as they're said
clase-completa-sin-escucha = The live transcript needs the Jev (TypeSafe) key and the speech recognizer; the full text comes when you finish
clase-descartar = Discard
clase-descartar-otra = Press “Discard” again to delete the recording
estudiar-clip = Camera video · { $duracion }
bandeja-grabando = PinDesk — Recording…
salir-grabando-titulo = A meeting is being recorded
salir-grabando-mensaje =
    Finish and save the recording before quitting?
    Yes: finish, save it to its chat and quit (ask for the text later on the note).
    No: keep recording.
chat-estudiar-clase = Study the class
estudiar-titulo = Study the class
estudiar-transcripcion = Transcript
estudiar-ir-a-lo-que-suena = Go to what's playing
estudiar-capturas = Screenshots
estudiar-marcadores = Bookmarks
estudiar-marcador = Bookmark
estudiar-seguir = Follow
estudiar-pista-teclas = Space plays · ←/→ 5 s · J/L 10 s · M bookmark
estudiar-nota-del-marcador = Type a note and press Enter (Esc cancels)
estudiar-sin-marcadores = Press “Bookmark” or M to note something at this minute.
estudiar-marcador-sin-nota = Bookmark
estudiar-repasar = Review out loud
memoria-titulo = Class memory
memoria-empezando = Memory: starting…
memoria-haciendo = Memory: { $hechos } of { $total }…
memoria-lista = Notes in the chat ✓
memoria-fallo = Memory: failed (retry)
memoria-empezada = Making the class memory: the summary with its minutes and the PDF notes will arrive in the recording’s chat.
memoria-apuntes-sub = Class notes · { $duracion } · made with PinDesk
memoria-resumen-de-la-clase = Class summary
memoria-apuntes-nombre = Notes - { $titulo }
repaso-titulo = Review out loud
repaso-cabecera = Review out loud · { $clase }
repaso-explicacion = Explain the class in your own words, as if telling someone. Jev marks each key point: ✓ covered, ✗ wrong, · missing, ? unclear. What you get wrong or miss shows its minute so you can go back to the class.
repaso-sin-puntos = This class has no key points yet. They come from what Jev marks as important when it is transcribed, from bookmarks with a note (M) and from the topics covered.
repaso-recuento = { $cubiertos } of { $total } covered · { $mal } wrong · { $faltan } missing · { $dudosos } unclear
repaso-preparando = Getting the microphone ready…
repaso-te-escucho = Listening: start explaining.
repaso-pulsa-hablar = Press "Start speaking" (or space) and explain the class.
repaso-hablar = Start speaking
repaso-parar = Stop
repaso-otra-vez = Start over
repaso-cerrar = Close
repaso-jev-fallo = Jev did not answer: the points stay as they were.
estudiar-marcador-guardado = Bookmark saved
estudiar-no-se-guardo = Couldn't save it
estudiar-sin-texto = No transcript yet: press “Convert to text” on the note in the chat and it will show up here by itself.
estudiar-sin-capturas = This class has no screenshots.
estudiar-sin-video = This video can't be played here; the voice note plays instead
estudiar-sin-sonido = The audio of this class can't be found
estudiar-solo-audio = Audio only
estudiar-cargando = Loading…
estudiar-ver-video = Show the video
estudiar-ver-captura = Show the screenshot
estudiar-anotar = Annotate
# Browsing a screenshot without moving the audio: jump to its moment, or back to what plays.
estudiar-ir-a-este-momento = Go to this moment · { $minuto }
estudiar-volver-a-lo-que-suena = Back to what’s playing
estudiar-ver-texto = Text
estudiar-fotograma-guardado = Frame saved as a screenshot: annotate it on the canvas
estudiar-nada-que-anotar = There is nothing to annotate here yet
estudiar-clip-movil = Phone video · { $duracion }
estudiar-sin-hevc = To play this clip, install “HEVC Video Extensions” from the Microsoft Store
anki-enviar = Send to Anki
anki-pregunta-clase = What was explained here?
anki-nada = No cards here. Write one per line as “question :: answer”, or “Q: …” and “A: …”, or with gaps {"{{"}c1::like this{"}}"}.
anki-hecho = { $n } cards in Anki, deck “{ $mazo }”
anki-ya-estaban = Those cards were already in “{ $mazo }”
anki-fichero = Anki isn't open (or is missing AnkiConnect). I saved { $n } cards in { $donde }: in Anki, File → Import.
anki-fallo = Anki didn't accept them: { $motivo }
# Sharing a recording (class or meeting): the HTML page and its formats.
compartir-anki = Anki
compartir-tipo-grabacion = Recording
grabacion-idioma = en
grabacion-fecha = { $mes }/{ $dia }/{ $ano } { $hora }
grabacion-transcripcion = Transcript
grabacion-capturas = Screenshots
grabacion-captura = Screenshot
grabacion-marcadores = Bookmarks
grabacion-marcador = Bookmark
grabacion-duracion = Duration
grabacion-sin-texto = This recording has no transcript yet.
grabacion-buscar = Search the transcript
grabacion-seguir = Follow the audio
grabacion-reproducir = Play or pause
grabacion-velocidad = Speed
grabacion-ir-al-minuto = Go to this moment
grabacion-cerrar = Close
grabacion-audio = Audio
grabacion-video = Video
buscar-todo-titulo = Search PinDesk
buscar-todo-pista = Search files, tasks, lessons, screenshots… or type a letter
buscar-todo-pestana-todo = All
buscar-todo-pestana-archivos = Files
buscar-todo-pestana-tareas = Tasks
buscar-todo-pestana-lecciones = Lessons
buscar-todo-pestana-capturas = Screenshots
buscar-todo-pestana-acciones = Actions
buscar-todo-cambia = switch
buscar-todo-resultados = { $n ->
    [one] 1 result
   *[other] { $n } results
  }
buscar-todo-ninguno = Nothing for “{ $consulta }”
buscar-todo-vacia = Nothing here yet
buscar-todo-ninguno-pista = Try fewer letters, or look in another tab (Tab)
buscar-todo-recientes = Recent searches
buscar-todo-borrar-todas = Clear all
buscar-todo-abierto-hace-poco = Recently opened
buscar-todo-letras = Type a letter and space
buscar-todo-mejor = Top result
buscar-todo-grupo-tareas = Tasks and lessons
buscar-todo-grupo-archivos = Files
buscar-todo-grupo-capturas = Screenshots
buscar-todo-grupo-acciones = Actions
buscar-todo-n-de-m = { $n } of { $total }
buscar-todo-pegar = Paste an image with
buscar-todo-pegar-2 = and it goes with what you type:
buscar-todo-pegar-ejemplo = t check crack
buscar-todo-letra-t = New task
buscar-todo-letra-t-sub = to the Inbox · “t buy cement”
buscar-todo-letra-n = New note
buscar-todo-letra-n-sub = in Saved messages · “n idea @project”
buscar-todo-letra-l = New canvas
buscar-todo-letra-l-sub = blank · “l plan @project”
buscar-todo-letra-g = Screenshot gallery
buscar-todo-letra-g-sub = “g wall” searches inside
buscar-todo-letra-c = Capture
buscar-todo-letra-c-sub = an area of the screen
buscar-todo-letra-u = Pin the last screenshot
buscar-todo-letra-u-sub-nada = no screenshots yet
buscar-todo-letra-a = New lesson
buscar-todo-letra-a-sub = what you learned · “a check the scale”
buscar-todo-accion-pinear = Pin
buscar-todo-accion-abrir = Open
buscar-todo-accion-apuntar = Add
buscar-todo-accion-capturar = Capture
buscar-todo-accion-crear = Create
buscar-todo-accion-grabar = Record
buscar-todo-accion-enviar = Send
buscar-todo-accion-copiar = Copy
buscar-todo-accion-reproducir = Play
buscar-todo-accion-hecha = Done
buscar-todo-accion-desmarcar = Undo done
buscar-todo-accion-entrar = Enter
buscar-todo-accion-mostrar = Show
buscar-todo-accion-pegar = Paste
buscar-todo-ver-chat = Show in chat
buscar-todo-mas = More actions
buscar-todo-pie-moverse = move
buscar-todo-pie-abrir = open
buscar-todo-pie-adjuntar = attach image
buscar-todo-pie-cerrar = close
buscar-todo-pie-borrar = clear
buscar-todo-pie-mas = more actions
buscar-todo-pie-volver = back
buscar-todo-pie-flow = Same in Flow Launcher with “p”
buscar-todo-abrir-con = Open with…
buscar-todo-borrar = Delete (can be undone)
buscar-todo-medidas = Screenshot · { $ancho } × { $alto } · { $peso }
buscar-todo-caduca = Expires in { $dias ->
    [one] 1 day
   *[other] { $dias } days
  }
buscar-todo-caduca-hoy = Expires today
buscar-todo-conservada = Kept: never expires
buscar-todo-conservada-ya = Kept
buscar-todo-conservar = Keep
buscar-todo-borrada = Screenshot deleted
buscar-todo-deshacer = Undo
buscar-todo-copiado = Copied
## v2-lecciones
# The lessons window of the v2 redesign (Lecciones2.dc.html and Lecciones2-repaso.dc.html).
## v2-galeria
galeria-subtitulo = { $cuantas } · kept for 7 days
galeria-buscar = Search, including the text in captures
galeria-buscar-sin-ocr = Search by name or date
galeria-elegir = Select
galeria-sin-resultados = No captures with “{ $texto }”.
galeria-hoy = Today
galeria-ayer = Yesterday
galeria-dia-0 = Monday
galeria-dia-1 = Tuesday
galeria-dia-2 = Wednesday
galeria-dia-3 = Thursday
galeria-dia-4 = Friday
galeria-dia-5 = Saturday
galeria-dia-6 = Sunday
galeria-elegir-dia = Select the whole day
galeria-chip-video = Video
galeria-pinear = Pin
galeria-copiar = Copy
galeria-conservar = Keep
galeria-borrar = Delete
galeria-elegidas = { $cuantas ->
    [one] 1 selected
   *[other] { $cuantas } selected
}
galeria-elegir-todas = All
galeria-deshacer = Undo
galeria-borradas = { $cuantas } moved to PinDesk's recycle bin
galeria-recuperadas = { $cuantas ->
    [one] Restored
   *[other] { $cuantas } restored
}
galeria-pineadas = { $cuantas } pinned on screen
galeria-copiadas = { $cuantas } copied as files
galeria-conservadas-aviso = { $cuantas } kept: they are in Saved messages
galeria-prorrogada = Seven more days: it will be deleted later
## v2-pines
# The pin toolbar, its right-click menu and the "Open pins" panel.
pin-v2-anotar = Annotate
pin-v2-mas = More
pin-v2-opacidad = Opacity
pin-atenuar = Dim
pin-atenuar-sin = Not dimmed (100 %)
pin-atenuar-y-pasar = Dim and let clicks through
pin-aviso-pasante = This pin lets clicks through. To use it again: PinDesk icon next to the clock › Pins › Let clicks through
bandeja-menu-pines = Pins
pin-v2-pines-abiertos = Open pins…
pin-v2-abrir = Open
pin-v2-pinear-pagina = Pin this page
pin-v2-pinear-todas = Pin all pages
pin-v2-cerrar-pin = Close pin
pin-v2-alejar = Zoom out
pin-v2-acercar = Zoom in
pin-v2-en-vivo = LIVE
pin-v2-tecla-espacio = Space
pin-v2-tecla-rueda = Wheel
pin-v2-tecla-re-pag = PgUp
pin-v2-tecla-av-pag = PgDn
pin-v2-tecla-mayus-rueda = Shift+Wheel
pin-v2-panel-titulo = Open pins
pin-v2-panel-buscar = Search a pin
pin-v2-panel-mostrar-todos = Show all
pin-v2-panel-ocultar-todos = Hide all
pin-v2-panel-cerrar-todos = Close all · can be undone
pin-v2-panel-deshacer = Undo: reopen them
pin-v2-panel-sin-grupo = No group
pin-v2-panel-oculto = Hidden
pin-v2-panel-ayuda = Click a row to bring the pin to the centre and highlight it. The eye hides it or shows it again.
pin-v2-panel-vacio = No open pins. Pin a capture, a note or a file and it will show up here.
pin-v2-panel-ocultar = Hide
pin-v2-panel-mostrar = Show
pin-v2-panel-cerrar-este = Close this pin
pin-v2-panel-cerrar-panel = Close panel
pin-v2-tipo-foto = Photo
pin-v2-tipo-nota = Note
pin-v2-tipo-pdf = PDF
pin-v2-tipo-video = Video
pin-v2-tipo-archivo = File
pin-v2-tipo-vivo = Live pin
pin-v2-tipo-herramienta = Tool
pin-v2-marca-copiar = Copy
pin-v2-marca-resaltar = Highlight
pin-v2-marca-ondulada = Wavy line
pin-v2-marca-subrayar = Underline
pin-v2-marca-tachar = Strikethrough
pin-v2-marca-tapar = Cover
pin-v2-marca-rodear = Hand circle
pin-v2-marca-quitar = Remove mark
marcas-texto-color = Color
pin-v2-modo-texto = Select text
pin-v2-leyendo = Reading…
pin-v2-invertir-colores = Invert colors
## v2-captura
captura2-zona = Area
captura2-ventana = Window
captura2-pantalla = Screen
captura2-scroll = Scrolling
captura2-gif = Record GIF
captura2-pin-vivo = Live pin
captura2-texto = Text (OCR)
captura2-libre = Free
captura2-repetir = Repeat last area
captura2-ancho = W
captura2-alto = H
captura2-sin-abrir = Without opening this:
captura2-arrastrar-izq = + left drag
captura2-arrastrar-der = + right drag
captura2-arrastrar-centro = + middle drag
captura2-doble-centro = + middle double-click
captura2-gesto-copiar = copy
captura2-gesto-pinear = pin
captura2-gesto-pin-vivo = live pin
captura2-gesto-anotar = draw on screen
captura2-salir = exit
captura2-pista-ventana = Click: capture window · Drag: free area
captura2-pista-zona = Click: capture this · Drag: free area
captura2-copiar-color = copy the color
captura2-cambiar-formato = HEX / RGB
captura2-copiar = Copy
captura2-pinear = Pin
captura2-al-chat = To chat
captura2-ocr = Text
captura2-guardar = Save
captura2-descartar = Discard
captura2-buscar-proyecto = Search project…
captura2-recientes = Recent
captura2-el-ultimo = last used
captura2-comentario = Add a comment (optional)
captura2-enviar = Send
captura2-sin-proyectos = No project matches
captura2-enviada = Capture sent to “{ $proyecto }”.
captura2-clase-si = To the class · { $minuto }
captura2-clase-no = Not to the class
captura2-a-la-clase = Screenshot added to the class (min { $minuto })
captura2-a-la-clase-movil = Screenshot sent to { $movil }'s recording (min { $minuto })
## v2-bandeja
# The tray panel (left click on the icon). The right-click menu keeps its
# usual keys.
bandeja2-sincronizar = Sync now
bandeja2-sincronizado = Synced { $cuando }
bandeja2-sin-sincronizar = Not synced yet
bandeja2-hace-nada = just now
bandeja2-hace-min = { $n } min ago
bandeja2-hace-h = { $n } h ago
bandeja2-ayer = yesterday
bandeja2-hace-dias = { $n } days ago
bandeja2-buscar = Search an action… (just type)
bandeja2-buscar-favorito = Search what to add as a favourite…
bandeja2-sin-resultados = No action is called that
bandeja2-capturar = Capture
bandeja2-capturar-sub = Pick the area with the mouse
bandeja2-grabar = Record
bandeja2-modo-zona = Area
bandeja2-modo-scroll = Scroll
bandeja2-modo-gif = GIF
bandeja2-modo-texto = Text
bandeja2-modo-retardo = Delay
bandeja2-modo-color = Colour
bandeja2-favoritos = Favourites
bandeja2-editar = Edit
bandeja2-anadir = Add
bandeja2-elige-favoritos = Pick your favourites ({ $n } of { $tope })
bandeja2-favoritos-llenos = There are already { $tope } favourites: remove one first.
bandeja2-hecho = Done
bandeja2-fav-pinear-copiado = Pin copied
bandeja2-fav-anotar = Annotate screen
bandeja2-fav-pin-vivo = Live pin
bandeja2-pines = Pins · { $n } on screen
bandeja2-ocultar-pines = Hide the pins
bandeja2-paso-clic = Let clicks through
bandeja2-atajos = Shortcuts
bandeja2-silenciar = Mute the shortcuts
bandeja2-silenciar-sub = for games or talks
bandeja2-ultimas = Latest captures
bandeja2-ver-galeria = See the gallery
bandeja2-sin-capturas = No captures yet
bandeja2-abrir-pindesk = Open PinDesk
bandeja2-tareas = Tasks
bandeja2-lecciones = Lessons
bandeja2-nueva-leccion = New lesson
bandeja2-galeria = Capture gallery
bandeja2-documento = Open document…
bandeja2-grupos = Window groups
bandeja-menu-grupos = Groups
bandeja-grupos-vacio = No groups yet — use Ctrl+Shift+G
bandeja-grupos-guardar-nuevo = Save what’s open as a new group…
bandeja-grupos-administrar = Manage groups…
bandeja2-para-hoy = { $n } for today
bandeja2-salir = Quit PinDesk
bandeja2-salir-sub = pins will close
bandeja2-copiada = Copied
bandeja2-borrada = Moved to the bin
bandeja2-devuelta = Restored
bandeja2-deshacer = Undo
bandeja2-no-se-pudo = Couldn't do it: { $motivo }

## tareas-v3
tareas3-buscar = Search tasks, their lists and chats… ("today", "yesterday")
tareas3-encontradas = { $n ->
    [one] 1 task found
   *[other] { $n } tasks found
  }
tareas3-pendientes = { $n ->
    [0] nothing pending
    [one] 1 pending
   *[other] { $n } pending
  }
tareas3-sin-resultados = Nothing matches "{ $busqueda }"
tareas3-sin-resultados-pista = Searches each task's text and the name of its list and chat, ignoring accents and case. Try fewer words, or "today" or "yesterday".
tareas3-vaciar-busqueda = Clear search
tareas3-mover-intro = move
tareas3-mover-esc = close
tareas3-quitada = “{ $tarea }” removed
tareas3-deshacer = Undo
tareas3-repuesta = Task put back in its list
tareas3-cambio-quitar = The list changed in the meantime; it's up to date now. Remove it again.
tareas3-borrar-lista = Delete list
tareas3-borrar-lista-aviso = Delete the list “{ $lista }” in “{ $chat }” with { $n ->
    [one] its task
   *[other] its { $n } tasks
  }? It is also deleted from the chat and the phone, and can't be undone.
tareas3-lista-borrada = List “{ $lista }” deleted

## timeline (5-oct-2026)
timeline-titulo = Timeline
timeline-sub-ultimas = Last 24 hours · { $n ->
    [one] 1 moment
   *[other] { $n } moments
  }
timeline-sub-dia = { $n ->
    [one] 1 moment
   *[other] { $n } moments
  }
timeline-ultimas-24h = Last 24 hours
timeline-hoy = Today
timeline-ayer = Yesterday
timeline-exportar = Export
timeline-volver = Back
timeline-pista = What's happening? Type or dictate…
timeline-frase-titulo = here's what happened
timeline-frase-titulo-corta = what happened is
timeline-frase-descripcion = and here's the story
timeline-frase-descripcion-corta = let me tell you
timeline-vacio = Nothing in the last 24 hours yet.
    Type or dictate what's happening and press Enter.
    When dictating, «{ timeline-frase-titulo }…» starts the title and «{ timeline-frase-descripcion }…» the description.
timeline-vacio-dia = Nothing was noted that day.
timeline-nota-de-voz = Voice note
timeline-sin-titulo-voz = Voice note
timeline-sin-titulo-foto = Photo
timeline-apuntado = Noted
timeline-corregido = Corrected
timeline-borrado = Moment deleted
timeline-deshacer = Undo
timeline-abrir = Open
timeline-escribe-algo = Type something for the title
timeline-no-guardado = Couldn't save the timeline
timeline-corrigiendo = Correcting the { $hora } moment · Enter saves, Esc cancels
timeline-voz-esperando = 🎙 The voice note goes with the text: press Enter
timeline-pegar-no-imagen = That's neither an image nor text
timeline-cal-elegidos = { $n ->
    [one] 1 day selected
   *[other] { $n } days selected
  }
timeline-cal-quitar = Clear selection
timeline-exportar-html = Web page (HTML)
timeline-exportar-pdf = PDF document
timeline-tipo-html = Web page
timeline-tipo-pdf = PDF document
timeline-nada-que-exportar = Nothing to export there
timeline-no-exportado = Couldn't save the file
timeline-exportado = Saved: { $nombre }
timeline-exportado-pie = Exported with PinDesk · { $fecha }
timeline-pdf-haciendo = Making the PDF…
timeline-pdf-sin-edge = The PDF needs Microsoft Edge; export as HTML
timeline-pdf-fallo = Couldn't make the PDF
timeline-mic-abriendo = Opening the microphone…
timeline-mic-escuchando = Listening… press the microphone (or Ctrl+M) to finish
timeline-mic-guardando = Saving what you said…
timeline-mic-bajando = Downloading the voice model (once)… { $pc } %
timeline-mic-pasando = Transcribing… { $pc } %
timeline-mic-sin-dictado = This computer can't transcribe: type it
timeline-mic-no-abre = Couldn't open the microphone
timeline-mic-no-guarda = Couldn't save what you said
timeline-mic-sin-microfono = No microphone
timeline-mic-corto = Too short: speak a bit longer
timeline-mic-error = Couldn't record: { $error }
timeline-mic-sin-texto = Not understood: only the audio is kept


## simple-lecciones

## galeria-menu (5-oct-2026, right click)
galeria-guardar-como = Save as…
galeria-mostrar-en-carpeta = Show in folder
galeria-guardadas = { $cuantas ->
    [one] Saved
   *[other] { $cuantas } saved
}
galeria-prorrogar = Give 7 more days

## timeline-v2 (5-oct-2026): common bar, WeChat-like tabs and detail
timeline-pestana-hoy = Today
timeline-pestana-momentos = Moments
timeline-pestana-estado = Calendar
timeline-buscar-pista = Search the timeline
timeline-sub-buscar = { $n ->
    [0] Nothing found
    [one] 1 result
   *[other] { $n } results
  }
timeline-sub-momentos = { $n ->
    [0] No moments yet
    [one] 1 moment in total
   *[other] { $n } moments in total
  }
timeline-sin-resultados = No moment has that.
    Title and description are searched, ignoring accents and case.
timeline-momentos-vacio = The moments you pick go here. In "Today", hover a card and press the bookmark to send it here.
timeline-a-momentos = Sent to Moments
timeline-fuera-de-momentos = Removed from Moments
timeline-estado-sobre-todo = Mostly
timeline-exportar-busqueda = Search: "{ $que }"
timeline-pestana-lecciones = Lessons
timeline-sub-lecciones = { $n ->
    [0] No lessons
    [one] 1 lesson learned
   *[other] { $n } lessons learned
  }
timeline-lecciones-vacio = No lessons yet. Press a moment's light bulb to make it a lesson.
timeline-gravedad-leve = Minor
timeline-gravedad-importante = Important
timeline-gravedad-grave = Serious
timeline-otra-vez-hecho = Noted: { $n } times now
timeline-leccion = Lesson
timeline-leccion-hecha = 💡 Made a lesson: it is in "Lessons"
timeline-leccion-quitada = No longer marked. The lesson stays in "Lessons".
timeline-leccion-fallo = Could not save the lesson
timeline-leccion-por-que = Why
timeline-leccion-proxima = Next time
timeline-tambien-lecciones = { $n ->
    [one] 1 lesson also matches · See
   *[other] { $n } lessons also match · See
  }
timeline-copiar-imagen = Copy as image
timeline-compartir-html = Share as HTML
timeline-guardar-imagen = Save as image…
timeline-imagen-copiada = Copied as image
timeline-imagen-fallo = Could not make the image
timeline-tipo-png = PNG image
timeline-compartido-pie = PinDesk · Timeline

## tareas-v4
# The search box hint in the shared top bar: shorter than tareas3-buscar,
# which does not fit in the space the bar leaves.
tareas4-buscar = Search tasks…
timeline-otra-vez-corto = ↻ It happened again +1
timeline-pagina-linea = Timeline
timeline-exportado-pesa = it is { $mb } MB: it may be hard to send

## v2-diseno
# The gallery with the v2 design system (Oct 6).
galeria-chapa-hoy = today
galeria-pista-caduca = { $dias ->
    [0] Deleted today
    [one] Deleted tomorrow
   *[other] Deleted in { $dias } days
  } · right-click to keep
galeria-ya-conservadas = They were already kept
galeria-dia-cuantas = { $cuantas ->
    [one] 1 capture
   *[other] { $cuantas } captures
  }
timeline-sub-estado-dias = { $n ->
    [0] No days with anything yet
    [one] 1 day with something
   *[other] { $n } days with something
  }
timeline-filtro-todas = All
timeline-orden-recientes = Recent
timeline-orden-repetidas = Most repeated
timeline-lecciones-sin-resultados = No lesson has that.
timeline-otra-vez-pildora = ↻ +1

## tareas-v5
# The bar subtitle: each group already counts what is pending.
tareas5-subtitulo = { $listas ->
    [one] 1 list
   *[other] { $listas } lists
  }
tareas5-apuntar-pista = New task…
tareas-recordare = ⏰ I will remind you { $cuando }
tareas-sin-recordatorio = Reminder removed
tareas-apuntar-en-pista = New task in “{ $lista }”…
tareas5-corregir-pista = Task text…
tareas5-imagen-pista = Add images · Ctrl+V pastes a copied one
tareas5-guardar = Save
tareas5-corregida = Task updated
tareas5-vista-tarjetas = Cards · Ctrl+T
tareas5-vista-horario = Timetable · Ctrl+H
tareas5-vista-kanban = Kanban board · Ctrl+K
tareas5-marcar = Mark as done
tareas5-desmarcar = Mark as pending
tareas5-editar = Edit
tareas5-copiar-texto = Copy text
tareas5-copiada = Text copied
tareas5-pinear-imagenes = { $n ->
    [one] Pin the image
   *[other] Pin the { $n } images
  }
tareas5-quitar = Remove

## salida (6-oct-2026): the floating window to drag out what was exported
salida-titulo = Ready to share
salida-titulo-exportado = Exported
salida-pista = Drag a file to another app or a folder
salida-todos = Drag all { $n } together
salida-arrastra-todos = Hold and drag to take them all
salida-soltado = Dropped · you can drop it somewhere else too
salida-copiado = Copied to the clipboard
salida-pineado = Pinned
salida-no-se-pudo = Couldn't do it
salida-copiar = Copy
salida-abrir = Open
salida-carpeta = Show in folder
salida-pinear = Pin
salida-compartir-menu = Share…

## al-movil (6-oct-2026): a photo from the Flow plugin to the phone's open canvas
al-movil-lienzo = { $n ->
    [one] Sent to the canvas on { $movil }
   *[other] { $n } images sent to the canvas on { $movil }
  }
al-movil-chat = { $movil } saved it in the general conversation (no chat or canvas was open)
al-movil-chat-abierto = { $n ->
    [one] Sent to the «{ $chat }» chat on { $movil }
   *[other] { $n } files sent to the «{ $chat }» chat on { $movil }
  }
al-movil-solo-fotos = { $movil } has a canvas open: it only takes photos. Open a chat to send it files.
al-movil-negados = { $negados ->
    [one] 1 file was not sent: it was not a photo and a canvas is open
   *[other] { $negados } files were not sent: they were not photos and a canvas is open
  }
al-movil-no-esta = { $movil } is not open: open PinDesk on the phone
al-movil-actualiza = Update PinDesk on { $movil }: it can't receive direct files yet. Opening «Send over Wi-Fi».
al-movil-ocupado = { $movil } is syncing with another device. Try again in a moment.
al-movil-esperando = { $movil } is syncing: it will be sent as soon as it makes way…
al-movil-enviados = { $n ->
    [one] Sent to «Sent» on { $movil }: it does not sync
   *[other] { $n } files sent to «Sent» on { $movil }: they do not sync
  }
al-movil-otra-version = { $movil } has another version of PinDesk: update both
al-movil-cortado = Couldn't send to { $movil }: { $motivo }
al-movil-sin-grupo = This PC is not in a group: set it up in PinDesk's Sync
al-movil-no-es-del-grupo = That device is no longer in this PC's group
al-movil-sin-imagenes = There was nothing to send
al-frente-lienzo = { $de } sent you “{ $nombre }”: it's on the open canvas
al-frente-chat-abierto = { $de } sent you “{ $nombre }” to the chat “{ $chat }”
al-frente-guardados = { $de } sent you “{ $nombre }”: it's in Saved messages
al-frente-enviados = { $de } sent you “{ $nombre }”: it's in “{ $chat }”, which does not sync
enviados-nombre = Sent
enviados-borrados = Expired items removed from «Sent»: { $n }
enviados-guardar-en-chat = Save to a chat
enviados-guardado = Saved to “{ $chat }”: it syncs from there
enviados-caducidad = Auto-delete what's in «Sent»…
enviados-borrar-3 = Delete in 3 days
enviados-borrar-7 = Delete in 7 days
enviados-mantener = Keep
enviados-llego = Arrived { $fecha }
enviados-se-borra = Deleted { $fecha }
enviados-se-mantiene = Kept
enviados-aviso-caduca = Only on this device: not synced or shared. Deleted automatically { $dias } after arriving; to keep something, choose “Save to a chat” in its menu.
enviados-aviso-nunca = Only on this device: not synced or shared. Never deleted automatically; to make something travel, choose “Save to a chat” in its menu.
enviados-por-caducar = Deleted in less than a day: { $n }
enviados-3-dias = 3 days
enviados-7-dias = 7 days

## Excel sheet viewer (visor_hoja)
hoja-copiado = { $celdas ->
    [one] 1 cell copied
   *[other] { $celdas } cells copied
  }
hoja-demasiado = Too many cells to copy at once ({ $celdas })
hoja-cargando = Loading… { $filas } rows
hoja-enlace-no-abre = The link could not be opened

## Chats shared with people (Android 13-oct-2026, ChatCompartidoActivity)
cc-menu-compartir = Share with people
cc-menu-entrar = Join a shared chat
chat-nuevo-normal = Normal chat
chat-nuevo-normal-detalle = Just you and your devices
chat-nuevo-compartido = Shared chat
chat-nuevo-compartido-detalle = With other people, each on their own side
cc-chapa-personas = { $n ->
    [one] Shared · 1 person
   *[other] Shared · { $n } people
}
cc-nuevo-error = Couldn't share the new chat: it stays a normal chat
cc-portada-titulo = Shared chats
cc-portada-como = A project chat you keep with someone else: they only see that chat. To share one, right-click the project → Share with people.
cc-portada-entrar = Join a shared chat
cc-titulo-personas = People
cc-titulo-entrar = Join a chat
cc-tu-nombre = Your name in shared chats
cc-guardar = Save
cc-compartir-explica = Share this chat with other people.
cc-compartir-detalle = Only this chat travels: its messages, files, canvases and annotations. Your other chats and projects stay hidden. Everyone syncs with the others on the same Wi-Fi.
cc-compartir = Share
cc-ya-no-estas = You are no longer in this chat. What you had stays here, but it no longer syncs.
cc-tu = (you)
cc-creo = created the chat
cc-tu-otro-aparato = your other device
cc-salio = left
cc-quitado = removed
cc-quitar = Remove
cc-anadir = Add
cc-cerrar-invitacion = Close
cc-sincronizar = Sync
cc-invitacion-como = On the other device: PinDesk → Join a shared chat. Scan this or type the code.
cc-invitacion-vale = Valid while this screen stays open. You must be on the same Wi-Fi.
cc-salir-del-chat = Leave chat
cc-salir-titulo = Leave the chat?
cc-quitar-titulo = Remove { $nombre }?
cc-salir-aviso = What you have stays here, but it will stop syncing with the others.
cc-quitar-aviso = They keep what they already have, but will get nothing new from this chat.
cc-salir = Leave
cc-cancelar = Cancel
cc-entrar-como = Whoever invites you opens the chat → Share with people → Add, and shows you a code. You only get that chat: nothing else from their device, and you give them nothing of yours. This computer has no camera: type the code or paste the text of their QR.
cc-escribe-codigo = Type the code or paste the QR text
cc-entrar = Join
cc-ya-estas = You are in “{ $nombre }”
cc-con = With: { $nombres }
cc-cerrar = Close
cc-compartido = Shared. Press Add to invite someone.
cc-entro = { $nombre } joined. Bringing over the chat…
cc-listo = Done: they have the chat.
cc-demasiados = Too many wrong codes: invitation closed.
cc-has-salido = You left. The others will know when you sync.
cc-quitado-aviso = Removed. They will know when they sync.
cc-nadie = Nobody else yet. Press Add.
cc-buscando = Looking for the chat’s people…
cc-sincronizando-con = Syncing with { $nombre }…
cc-nadie-en-wifi = Nobody from the chat is on this Wi-Fi right now.
cc-sincronizado = Synced with { $nombres }.
cc-buscando-invitacion = Looking for whoever invited you…
cc-entrando = Joining…
cc-trayendo = Bringing over “{ $nombre }”…
cc-no-encontrada = The invitation was not found. Check the code and that you are on the same Wi-Fi.
cc-se-corto = Interrupted: { $motivo }
cc-abrir-chat = Open chat
cc-no-se-abre = That chat is not here yet: sync again.

## Pins like on Android (batch 6): color, stickers, paged note and own words
pin-v2-pegatina = Sticker
pin-v2-sin-pegatina = No sticker
pin-v2-paginas = Pages
pin-v2-leer-seguida = Read continuously
pin-v2-pagina = Page
pin-v2-minutos = min
pin-color-copiado = Copied
ajustes2-sec-pinear = Pinning
ajustes2-sec-pinear-sub = The words that become a tool when pinned.
ajustes2-sec-tareas = Tasks
ajustes2-sec-tareas-sub = What is understood when you type a task.
ajustes2-g-urgencia = Urgency words (with none, the task is normal)
ajustes2-urgente = Urgent
ajustes2-muy-urgente = Very urgent
ajustes2-urgencia-ninguna = None: nothing gets this urgency
ajustes2-g-palabras = Magic words
ajustes2-ayuda-palabras = Copy it and use “Pin what you copied”. Separate with commas.
ajustes2-ayuda-menu-rapido = First, “Pin what you copied”: an image, files or text.
ajustes2-ayuda-pinear-portapapeles = Pins what you copied; a magic word opens its tool.
ajustes2-palabras-ninguna = None
ajustes2-palabras-cambiar = Change
ajustes2-palabras-fabrica = Factory words
ajustes2-palabras-volver = Reset
ajustes2-palabras-marcador = word, another word…
ajustes2-g-pines-al-abrir = When PinDesk opens
ajustes2-pines-al-abrir = When PinDesk opens: only pins in a group
ajustes2-ayuda-pines-al-abrir = Only pins in a colour group come back; the rest go to history.

## Local assistant (13-oct-2026)
asistente-mencionar = Mention: the assistant or where to draw
asistente-abrir-lienzo = Open canvas
asistente-abrir-fuente = Open cited source
asistente-ocupado = The assistant is still answering: wait or press stop.
asistente-fallo = The assistant could not start answering.
asistente-nube-titulo = The cloud key is missing
asistente-nube-explica = The assistant answers with { $nube }: paste its key in Settings → Assistant (get one at { $pagina }). Simple commands ("note bread", "open the gallery") work without a key.
asistente-abrir-ajustes = Open Settings
asistente-viejos-titulo = Local models are no longer used
asistente-viejos-explica = The assistant now answers only through the cloud (Claude or DeepSeek). What you downloaded for this PC's model still takes { $tamano } on disk.
asistente-viejos-liberar = Free { $tamano }
asistente-viejos-dejar = Keep them
asistente-viejos-borrados = Done: the local models were deleted and the space is free.
asistente-viejos-no-borrados = Not all local models could be deleted. Close whatever uses them and try again from Settings → Assistant.
ajustes2-asistente-borrar-locales = Old local models
ajustes2-ayuda-asistente-borrar-locales = { $tamano } from the old local assistant, no longer used.

## Cloud assistant (13-oct-2026)
ajustes2-sec-asistente = Assistant
ajustes2-sec-asistente-sub = Who answers in the «Asistente» chat: Claude or DeepSeek.
ajustes2-g-asistente = Assistant engine
ajustes2-asistente-motor = Engine
ajustes2-ayuda-asistente-motor = Answers over the internet with your key: Claude Haiku or DeepSeek.
asistente-confirmar-si = Yes
asistente-confirmar-no = No
asistente-otro = Other…
asistente-otro-escribe = Type your answer below and send it
asistente-recomendada = recommended
asistente-receta-guardar = Save as recipe
asistente-modelo = Model
asistente-nueva-conversacion = New conversation
asistente-nuevo-chat = New chat
asistente-borrar-chat = Clear chat
asistente-borrar-chat-aviso = Every message of the «Assistant» chat is deleted (attachments with them). Continue?
asistente-escuchar = Listen
asistente-modelo-cambiado = { $modelo } answers now.
asistente-receta-guardada = Recipe saved: { $nombre }
asistente-receta-llenas = There are too many recipes: delete one first.
asistente-receta-renombrar = Rename
asistente-receta-editar = Edit the request
asistente-receta-icono = Change the icon
asistente-receta-izquierda = Move left
asistente-receta-derecha = Move right
asistente-receta-borrar = Delete the recipe
asistente-receta-editando-nombre = Name of the recipe «{ $nombre }» · Enter saves · Esc cancels
asistente-receta-editando-pedido = Request of the recipe «{ $nombre }» · Enter saves · Esc cancels
ajustes2-asistente-docs-nube = Your documents and the cloud
ajustes2-ayuda-asistente-docs-nube = What it finds in your documents is sent to the AI to answer.
ajustes2-docs-nube-preguntar = Ask
ajustes2-docs-nube-si = Allow
ajustes2-docs-nube-no = Do not allow
ajustes2-g-claves = API keys
ajustes2-clave-de = { $proveedor } key
ajustes2-clave-marcador = Paste the key here
ajustes2-clave-probar = Save and test
ajustes2-clave-borrar-de = Delete the { $proveedor } key
ajustes2-ayuda-clave-borrar = Deleted from this PC; it stays valid in your account until revoked.
ajustes2-clave-borrar = Delete
ajustes2-clave-guardada = Saved and encrypted on this PC:
ajustes2-clave-falta = No key. Get one at
ajustes2-clave-probando = testing…
ajustes2-g-conexiones = Assistant connections
ajustes2-conexion-cliente = { $servicio } client ID
ajustes2-conexion-cliente-marcador = Paste the client ID (or the JSON Google gives you)
ajustes2-conexion-guardar = Save
ajustes2-conexion-de = { $servicio }
ajustes2-conexion-conectar = Connect
ajustes2-conexion-desconectar = Disconnect
ajustes2-conexion-sin-cliente = No client ID. Create it once at { $consola } (steps: docs/conexiones-google-drive.md).
ajustes2-conexion-cliente-guardado = ID saved and encrypted on this PC:
ajustes2-conexion-conectado = Connected
ajustes2-conexion-sin-conectar = Not connected. With your permission, the assistant searches, reads, downloads and uploads files in your { $servicio }.
ajustes2-conexion-conectando = Finish in the browser…

## Assistant automations (Oct 13)
automatizacion-creada = Automation “{ $nombre }” created.
automatizacion-activada = Automation “{ $nombre }” turned on.
automatizacion-desactivada = Automation “{ $nombre }” turned off.
automatizacion-borrada = Automation “{ $nombre }” deleted.
automatizacion-en-marcha = Running “{ $nombre }”…
automatizacion-no-esta = There is no automation “{ $id }”.
automatizacion-rota = The automation could not be saved: { $motivo }
ajustes2-g-automatizaciones = Automations
ajustes2-automatizaciones-vacio = None yet
ajustes2-ayuda-automatizaciones-vacio = Ask the assistant: “every day at 8, a summary of tasks”.
ajustes2-automatizacion-correr = Run now
ajustes2-automatizacion-otro-aparato = runs on { $aparato }
ajustes2-automatizacion-rota = Not understood: { $motivo }
ajustes2-automatizacion-borrar = Delete the automation “{ $nombre }”? This cannot be undone.
ajustes-asistente-pensar = Think before answering
ajustes2-ayuda-asistente-pensar = Reasons before answering and shows it folded. Takes longer.
asistente-pensar-auto = Automatic (only on complex tasks)
asistente-pensar-si = Always
asistente-pensar-no = Never
ajustes2-asistente-calidad = Answer quality
ajustes2-ayuda-asistente-calidad = Automatic picks the Claude model for each task.
asistente-calidad-auto = Automatic
asistente-calidad-maxima = Maximum
asistente-calidad-ahorro = Saver
asistente-pensando = Thinking…
asistente-penso = Thought for { $s } s
asistente-penso-poco = Thought for a moment
asistente-reiniciado = Context renewed: continuing from the worksheet

## Assistant voice (13-oct-2026): talk to it and hear the answer
ajustes2-g-asistente-voz = Assistant voice
ajustes2-asistente-revisar-voz = Review what you said before sending
ajustes2-ayuda-asistente-revisar-voz = What you dictate stays in the box so you can fix it before sending.
ajustes2-g-agente = Agent on every screen
# Ajustes › Asistente, ordenado (17-nov-2026, Android 597ac3c5)
ajustes2-g-quien-contesta = Who answers
ajustes2-g-asistente-herramientas = Assistant tools
ajustes2-g-asistente-avanzado = Advanced
ajustes2-proveedor-claude-desc = By Anthropic. Writes and reasons very carefully; quality below.
ajustes2-proveedor-deepseek-desc = Fast and inexpensive, with your DeepSeek key.
ajustes2-agente-encendido = The agent bar
ajustes2-ayuda-agente-encendido = A floating bar that drives PinDesk by voice or typing.
ajustes2-agente-voz = Answer out loud
ajustes2-ayuda-agente-voz = With the AI call's voice; you can interrupt it.
asistente-voz-pasando = Turning your voice into text… { $pct } %
asistente-voz-bajando = Downloading the speech recognizer (once, ~160 MB)… { $pct } %
asistente-voz-nada = Nothing was heard: speak closer to the microphone and try again.
asistente-voz-sin-whisper = This PC can't turn voice into text: Windows' ONNX Runtime is missing.
asistente-voz-fallo = Your voice couldn't be turned into text.
asistente-voz-cancelado = Cancelled: nothing was sent.
asistente-voz-nada-que-leer = This answer has no text to read.

# The buttons of the Windows notifications (15-oct).
notif-hecha = Done
notif-mas-10 = +10 min
notif-abrir = Open
notif-conservar = Keep
notif-ver-galeria = Open the gallery
notif-captura-se-va = This screenshot goes away { $cuando }
notif-capturas-se-van = { $n } screenshots go away in the next 24 h
notif-capturas-titulo = Screenshots expiring

# Geometry sheets (exact arc, angle mark, gradient)
herramientas-angulo = Angle mark
lienzo-pista-arco = Arc (on a guide: trace a reference oval; or by centre and two points, or by three points, in the panel)
lienzo-pista-angulo = Angle (W): click inside the angle, near where two lines meet; puts α, β, θ… without repeating (↑ ↓ or Alt+wheel change the letter; W again: the 90° one with its little square)
lienzo-panel-modo-angulo = Angle letter
lienzo-panel-recientes = Recent
lienzo-panel-personalizado = Custom
lienzo-angulo-modo-griega = α β θ
lienzo-angulo-modo-simple = No letter
lienzo-angulo-modo-recto = 90° ∟
lienzo-panel-degradado = Gradient fill
lienzo-panel-cierre-arco = Arc closure
lienzo-panel-modo-arco = Draw the arc
lienzo-panel-arcos-angulo = Arcs
lienzo-degradado-liso = Flat
lienzo-degradado-lineal = Linear
lienzo-degradado-radial = Radial
lienzo-cierre-abierto = Open
lienzo-cierre-sector = Sector
lienzo-cierre-segmento = Segment
lienzo-arco-modo-guia = Guide
lienzo-arco-modo-centro = Centre
lienzo-arco-modo-tres = 3 points

## Tasks: single-task pin and class timetable (17-oct-2026)
tareas-fijar-pin = 📌 Pin as reminder
pin-tarea-nota = 💬 Why not now?
pin-tarea-pista = Why not now · Enter saves
# Tasks: urgency and day/time picker (18-oct-2026)
tareas-urgente = Urgent
tareas-muy-urgente = Very urgent
tareas-selector-pista = Pick the reminder day and time
tareas-selector-sin = No reminder
tareas-selector-quitar = Remove
tareas-selector-hoy = Today
tareas-selector-manana = Tomorrow
tareas-dia-0 = Mon
tareas-dia-1 = Tue
tareas-dia-2 = Wed
tareas-dia-3 = Thu
tareas-dia-4 = Fri
tareas-dia-5 = Sat
tareas-dia-6 = Sun
bandeja-horario = 🎓 Class timetable…
bandeja-horario-grabar = 🎙 Voice note for the next class
horario-sin-clases = There are no classes in the timetable yet: open “Class timetable…” and write one per line.
horario-guardada = You will hear it at the next { $clase } class

## Weekly timetable window and subjects (18-oct-2026)
horario-subtitulo = { $asignaturas } subjects · { $clases } classes
horario-nueva = New subject (@room optional)
horario-domingo = Sunday
horario-como-texto = As text
horario-vacio = Type a subject above and drag it onto the week.
horario-tareas-de = { $asignatura } tasks
horario-sin-tareas = No pending tasks. In Tasks, pick the subject when adding one.
horario-abrir-tareas = Open in Tasks
horario-aula = Room
horario-nombre = Name
horario-nota = Voice note (what the call reads)
horario-avisar = Remind (minutes before)
horario-avisar-pista = { $min } (the timetable's)
horario-guardar = Save
horario-cancelar = Cancel
horario-borrar = Delete
horario-deshacer = Undo
horario-borrada = Class deleted
horario-asignatura-borrada = “{ $asignatura }” removed from the timetable (its tasks stay in Tasks)
horario-repetida = “{ $asignatura }” is already in the list
horario-arrastra = Drag “{ $asignatura }” onto the week
horario-no-guardado = The timetable could not be saved
tareas-destino-pista = Task list or subject
tareas-sin-asignatura = No subject (to the Inbox)
# El chat «Asignaturas» (6-nov-2026): la fila de sus chips y el menu del mensaje.
asignaturas-todas = All
chat-asignatura-poner = Subject…
chat-asignatura-quitar = No subject
chat-enviar-a-asignatura = Send to subject…
chat-enviado-a-asignatura = Copied to “{ $chat }” · { $asignatura }
tareas-apuntar-en-asignatura = New { $asignatura } task…

# Viewers: the frame to print (2026-10-19)
marco-imprimir-pista = Drag a box over what you want to print · Enter: everything · Esc: leave
marcos-imprimir = Print the frames (Ctrl+P)
marcos-borrar = Clear frames

# Right-click on the rail's frame button (27-oct-2026): what to print
marcos-menu-los-marcos = Print the frames ({ $n })
marcos-menu-sin-marcos = Print the frames (none yet: press the frame and drag)
marcos-menu-entero-pdf = Print the whole PDF
marcos-menu-entero-word = Print the whole Word document
marcos-menu-entero-powerpoint = Print the whole PowerPoint
marcos-menu-entero-hoja = Print the whole sheet
marcos-menu-entero-pagina = Print the whole page
marcos-menu-entero-documento = Print the whole document
marcos-menu-entero-modelo = Print the model view
marcos-menu-no-imprime = The whole document could not be printed

riel-marcador = Bookmark (Ctrl+M)
riel-anotar = Annotate (A)
riel-dejar-de-anotar = Stop annotating (A or Esc)
riel-marcos = Frames to print (I)
riel-tomar = Take · right-click: choose the picture
riel-marcador-fila = Bookmark { $n }
riel-marcador-quitar = Remove bookmark
marcos-lista-fila = Frame { $n }
marcos-lista-quitar = Remove frame
marcos-lista-quitado = Frame removed
marcos-lista-deshacer = Undo
marcos-pista = Drag to frame · a number: go to that frame · Ctrl+P: print all · Del: remove the last one · I or Esc: leave
marcos-lista-ver = List
marcos-lista-ocultar = Hide list
lista-mostrar-marcos = Show the frame list
lista-ocultar-marcos = Hide the frame list
lista-mostrar-marcadores = Show the bookmark list
lista-ocultar-marcadores = Hide the bookmark list
marcos-pista-primero = Drag to add a frame · the wheel or two fingers pan and zoom
# La barra lateral de los marcos (lector de PDF, 12-dic-2026).
marcos-panel-titulo = Frames · { $n }
marcos-panel-plegar = Collapse the frame bar
marcos-panel-desplegar = Show the frame bar
marcos-panel-pista = Drag out: image · with Shift, PDF
marcos-panel-ir = Go to frame
marcos-panel-copiar = Copy as image
marcos-panel-copiado = Frame copied as image
marcos-panel-soltado = Frame dropped
marcos-panel-aun-no = The frame image is still being prepared
barra-mover = Move (drag)
barra-oscuro = Night mode
barra-pantalla = Full screen (F11)
barra-fijar = Always on top
barra-cerrar = Close (Esc)
visor-letra = Font and spacing (T / B)
lector-mas = More options (G)
visor-indice-pista = Contents (C)
riel-editar = Edit (Alt+R)
riel-mirar = Back to viewing (Alt+R or Esc)

# Pin rail: the frame button of a pin that is not a photo (19-oct-2026).
riel-imprimir-zona = Print an area (Ctrl+P)

# The spreadsheet viewer bar: name and key of each button (19-oct-2026).
hoja-pista-editar = Edit cells (F2)
hoja-pista-ver = Back to viewing (Esc)
hoja-pista-negrita = Bold (Ctrl+B)
hoja-pista-cursiva = Italic (Ctrl+I)
hoja-pista-subrayado = Underline (Ctrl+U)
hoja-pista-tachado = Strikethrough (Ctrl+5)
hoja-pista-resaltar = Fill color
hoja-pista-letra = Font color
hoja-pista-alinear = Align (Ctrl+Shift+L / E / R)
hoja-pista-numero = Number format
hoja-pista-ajustar = Wrap text
hoja-pista-borrar-formato = Clear formatting
## Tooltips of the web viewers' and Office pin bars (19-oct)
web-recargar = Reload (F5)
web-exportar = Export (Ctrl+E)
nota-pista-ver = Read view
nota-pista-editar = Edit
nota-pista-buscar = Find (Ctrl+F)
nota-pista-comentarios = Comments
nota-pista-compartir = Share
office-pista-presentar = Present

## Page folders in the chat (26-oct-2026): a named notebook
carpeta-nueva = Page folder
carpeta-nombre-de-serie = Notebook
carpeta-pagina = Page
carpeta-paginas = { $n ->
    [one] 1 page
   *[other] { $n } pages
}
carpeta-vacia-detalle = Empty
carpeta-anadir-a = Add to notebook…
carpeta-nueva-con = New folder with this page
carpeta-anadida = Added to “{ $carpeta }” as “{ $titulo }”
carpeta-ya-estaba = Already in “{ $carpeta }”
carpeta-abrir = Open folder
carpeta-nueva-pagina = New page
carpeta-compartir = Share
carpeta-exportar-pdf = Export PDF
carpeta-exportando = Exporting the PDF…
carpeta-exportado = PDF saved: { $nombre }
carpeta-no-se-exporto = Could not export: no page has anything on it
carpeta-vacia = Add documents, files, canvases, notes or other notebooks with “Add”, or drag files here from File Explorer. Then drag each item to put it in order.
carpeta-no-esta = That folder is no longer in the chat
carpeta-escribe-titulo = Type the title and press Enter
carpeta-escribe-nombre = Type the name and press Enter (Esc cancels)
carpeta-grabacion = Recording
carpeta-grabacion-detalle = { $duracion } · { $capturas ->
    [one] 1 capture
   *[other] { $capturas } captures
}
carpeta-estudiar = Study
carpeta-adjunto-insignia = Attachment · not part of the recording
carpeta-adjuntar = Attach to the class
carpeta-adjuntado = Attached to the class: { $nombre }
carpeta-elementos = { $n ->
    [one] { $n } item
   *[other] { $n } items
}
carpeta-anadir = Add
carpeta-vacia-titulo = This notebook is empty
carpeta-anadir-crear = Create
carpeta-anadir-traer = Bring in
carpeta-archivo-detalle = PDFs, drawings, Office, photos, audio… from this PC
carpeta-del-chat = Something from this chat…
carpeta-del-chat-detalle = What is already in the chat but not yet in this notebook
carpeta-cuaderno-existente = An existing notebook…
carpeta-cuaderno-existente-detalle = Moves it inside this one, with everything it holds
carpeta-aun-no-llego = This file has not reached this PC yet: sync with the other device
carpeta-lienzo-nuevo = New canvas
carpeta-nota-nueva = New note
carpeta-archivo = Document or file…
carpeta-dentro = Notebook inside this one
carpeta-tipo-todo = All
carpeta-tipo-lienzos = Canvases
carpeta-tipo-documentos = Documents
carpeta-tipo-fotos = Photos
carpeta-tipo-videos = Videos
carpeta-tipo-audio = Audio
carpeta-tipo-notas = Notes
carpeta-tipo-cuadernos = Notebooks
carpeta-tipo-otros = Other
carpeta-sin-resultados = Nothing matches
carpeta-escribe-nota = Write the note and press Enter (Shift+Enter, new line)
carpeta-no-entro = Couldn’t add it
carpeta-abrir-pieza = Open
carpeta-cambiar-nombre = Rename
carpeta-subir = Move up
carpeta-bajar = Move down
carpeta-mover-a = Move to…
carpeta-mover-titulo = Move to another notebook
carpeta-nuevo-con-esto = ＋ New notebook
carpeta-metido = Saved in “{ $carpeta }”
carpeta-metidos = { $n } items saved in “{ $carpeta }”
carpeta-sacar = Take out of the notebook
carpeta-comentar = Comment in the chat
chat-referencia-ya-no-esta = This is no longer here
carpeta-sacado = It shows in the chat again
carpeta-no-puede = It can’t go there: a notebook can’t go inside itself or one of its own
carpeta-soltar-aqui = Drop to save it in “{ $carpeta }”
carpeta-arrastra-pista = Drop between two to reorder, on a notebook to put it inside, or on the path above to take it out · Esc cancels
soltar-barra-cuadernos = Notebooks
soltar-barra-clases = Recorded classes
soltar-barra-reuniones = Meetings
## El panel lateral del chat (25-nov-2026, Android 0.256)
panel-lateral-titulo = Side panel
panel-lateral-acciones = This chat
panel-lateral-buscar = Search the panel…
panel-lateral-sin-cuadernos = No notebooks yet
panel-lateral-sin-clases = No recorded classes yet
panel-lateral-sin-reuniones = No meetings yet
panel-lateral-nada-que-ver = Nothing to show here
panel-lateral-chat-vacio = This chat has no notebooks, classes or meetings yet
panel-lateral-cerrar = Close the side panel
panel-lateral-fijar = Pin the panel: it stays open
panel-lateral-desfijar = Unpin the panel
panel-lateral-reunion-prefijo = Meeting

## The assistant reads the web (Oct 28)
asistente-web-buscando = 🌐 searching the web…
asistente-web-leyendo = 🌐 reading { $dominio }…
asistente-web-leyendo-pagina = 🌐 reading the page…
asistente-creando-archivo = 🛠️ creating the file…
asistente-corrigiendo-archivo = 🛠️ fixing the file…
asistente-revisando-archivo = 🔍 checking the file…
asistente-haciendo-pdf = 📄 making the PDF…
asistente-dibujando-plano = 📐 drawing the plan…
## Python, fotos en un PDF y «Probar el agente» (Android v0.180.0)
asistente-ejecutando-python = 🐍 running Python… (the first time it downloads Python, ~20 MB)
asistente-juntando-fotos = 🖼️ putting the photos into a PDF…
asistente-haciendo-documento = 📊 making the document in the cloud… (1-3 min)
asistente-preguntando-a-la-clase = 🎓 asking the recorded class…
asistente-preguntando-al-plano = 📐 reading the plan’s data…
asistente-mirando-zona = 🔍 looking at the area…
ajustes2-asistente-probar-agente = Test the agent
ajustes2-ayuda-asistente-probar-agente = A real test with a mini-app and a calculation. Uses a little quota.
ajustes2-asistente-probar-agente-boton = Test
asistente-probar-agente-probando = ⏳ Testing… (a minute or two)
asistente-probar-agente-paso = ✓ Passed: { $bien } of { $total } checks in { $segundos } s.
asistente-probar-agente-fallo = ⚠️ Failed ({ $bien } of { $total }): { $que }.
asistente-probar-agente-error = ⚠️ Couldn’t test: { $motivo }
asistente-probar-agente-c-termina = it didn’t finish with an answer
asistente-probar-agente-c-herramienta = it didn’t use { $dato }
asistente-probar-agente-c-archivo = it didn’t leave a .{ $dato } in the chat
asistente-probar-agente-c-sin-errores-js = the mini-app had JavaScript errors
asistente-probar-agente-c-captura = it didn’t get the screenshot of what it made
asistente-probar-agente-c-dice = the result doesn’t say “{ $dato }”
## TypeSafe Jev (28-oct-2026, docs/jev.md)
ajustes2-g-jev = TypeSafe (Jev)
ajustes2-jev-proveedor = TypeSafe (Jev)
ajustes2-jev-probada = works ({ $modelo })
ajustes2-jev-reunion = What matters in classes and meetings
ajustes2-ayuda-jev-reunion = Marks tasks, decisions and questions when transcribing. Sends each line.
ajustes2-jev-anki = Only the Anki cards worth studying
ajustes2-ayuda-jev-anki = When sending to Anki keeps only what to study. Sends each stretch.
ajustes2-jev-urgencia = Task priority from context
ajustes2-ayuda-jev-urgencia = Sets urgency from the date, who is waiting and the chat.
ajustes2-jev-modelo = Pick the model for each request
ajustes2-ayuda-jev-modelo = Easy requests to the fast model; hard ones to the strong one. Sends the request.
clase-importante-todo = All
clase-importante-tarea = Task
clase-importante-decision = Decision
clase-importante-pregunta = Question
clase-importante-examen = Exam
clase-importante-buscando = Looking for what matters…
clase-importante-tareas = + { $n } tasks to Tasks
clase-importante-anadidas = { $n } tasks added to the Tasks inbox
tareas-prioridad-urgente = Urgent
tareas-prioridad-alta = High
tareas-prioridad-baja = Low
tareas-prioridad-normal = Normal
tareas-jev-consecuencia-nada = no consequences
tareas-jev-consecuencia-leve = minor consequence
tareas-jev-consecuencia-media = moderate consequence
tareas-jev-consecuencia-grave = serious consequence
tareas-jev-la-esperan = someone is waiting
tareas-jev-nadie-espera = nobody is waiting
tareas-jev-plazo-ajeno = deadline set by others
tareas-jev-la-piden = asked for in the chat
tareas-jev-sin-fecha = no date
tareas-jev-ya-paso = overdue
tareas-jev-hoy = today
tareas-jev-manana = tomorrow
tareas-jev-en-dias = in { $n } days
tareas-jev-por-la-lista = { $cuando } (from the list title)
anki-jev-quitadas = Jev left out { $n } captures with nothing to study
## Meeting topics (28-oct-2026, docs/jev.md)
ajustes2-jev-temas = Meeting topics covered
ajustes2-ayuda-jev-temas = Ticks topics already covered while you record. Sends each stretch.
ajustes2-jev-dictado = Dictate to a chat
ajustes2-ayuda-jev-dictado = When dictating, offers to note it in the chat you name. Sends each sentence.
ajustes2-jev-repaso = Review out loud
ajustes2-ayuda-jev-repaso = When you explain the class aloud, marks what you cover and what's missing.
clase-temas-ninguno = Meeting topics (optional)
clase-temas-n = Meeting topics · { $n }
clase-temas-titulo = Meeting topics
clase-temas-sub = One per line. While you record, Jev ticks the ones covered.
clase-temas-escribe = Type a topic and press Enter…
clase-temas-pegar = Paste
clase-temas-de-lista = From a list
clase-temas-lista = List “{ $lista }”: { $n } topics
clase-temas-sin-listas = No task lists with anything pending
clase-temas-pegados = { $n } topics added
clase-temas-nada-que-pegar = There is no text on the clipboard
clase-temas-vaciar = Clear
clase-temas-listo = Done
clase-temas-anteriores = { $n } topics left over from the previous meeting
clase-temas-tratado = ✓ Topic { $n } covered · { $minuto }
clase-temas-escuchando = Listening: Jev ticks the topics as they are covered
clase-temas-sin-jev = No Jev (the TypeSafe key is missing): tick the topics by hand
clase-temas-apagado = Topics with Jev are off in Settings: tick them by hand
clase-temas-sin-modelo = Without the speech model there is no live listening: tick the topics by hand
clase-temas-jev-fallo = Jev is not answering: tick the topics by hand
clase-temas-cargado = Computer busy: listening less so the recording is not slowed down
clase-temas-sin-tratar = Not covered
clase-temas-proxima = Move to the next meeting
clase-temas-a-tareas = Add to Tasks
clase-temas-pasados = { $n } topics wait for the next meeting
clase-temas-anadidos = { $n } topics added to the Tasks inbox
clase-temas-lista-de = Topics · { $nombre }
## What is heard in the meeting (29-oct-2026, docs/jev.md, «En la reunión»)
ajustes2-jev-tareas-dichas = Tasks said in the meeting
ajustes2-ayuda-jev-tareas-dichas = What someone promises in a meeting is proposed as a task.
ajustes2-jev-urgencia-en-vivo = Task urgency said in the meeting
ajustes2-ayuda-jev-urgencia-en-vivo = “This is for today” changes priority or date. Can be undone.
ajustes2-jev-tema-olvidado = Warn about forgotten topics
ajustes2-ayuda-jev-tema-olvidado = Warns near the end about agenda topics not yet covered.
ajustes2-jev-tiempo-por-tema = Minutes per topic
ajustes2-ayuda-jev-tiempo-por-tema = How long each agenda topic was discussed. Sends each sentence.
ajustes2-jev-decisiones = Meeting decisions
ajustes2-ayuda-jev-decisiones = Notes decisions with their minute. Sends each sentence.
ajustes2-jev-preguntas-pendientes = Unanswered questions
ajustes2-ayuda-jev-preguntas-pendientes = Collects the meeting's unanswered questions. Sends each sentence.
ajustes2-jev-fechas-al-horario = Dates said, to the schedule
ajustes2-ayuda-jev-fechas-al-horario = “Tuesday at 3” is proposed as an event. Sends each sentence.
clase-vivo-tarea = Task
clase-vivo-evento = Event
clase-vivo-deshacer = Undo
clase-vivo-decision = Decision noted · { $minuto }
clase-vivo-tarea-apuntada = Task added to the Tasks inbox
clase-vivo-evento-apuntado = Event added to Tasks (shown in the Schedule)
clase-vivo-deshecho = Undone: the task is back as it was
clase-vivo-no-se-apunto = Could not add it: check Tasks
clase-vivo-falla = Jev is not answering: nothing is proposed for now
clase-vivo-queda-poco = { $minutos } min left and still missing: { $temas }
clase-vivo-cumplido = Time is up and still missing: { $temas }
clase-vivo-cierran = People are wrapping up and still missing: { $temas }
clase-vivo-fecha-nueva = now due { $fecha }
clase-vivo-prioridad-normal = Normal
clase-vivo-duracion = Planned length
clase-vivo-duracion-n = ⏱ { $minutos } min
clase-acta-decisiones = Decisions
clase-acta-preguntas = Unanswered questions
clase-acta-propuestas = Proposals not accepted
clase-acta-aceptar = Accept
clase-acta-aceptada = Added to Tasks
clase-acta-anadidas = { $n } questions added to the Tasks inbox

# --- Textos que estaban escritos en el codigo -------------------------------
# El aviso flotante del asistente (ventana_chat/aviso_asistente.rs)
aviso-ia-abrir = Open
aviso-ia-si = Yes
aviso-ia-no = No
aviso-ia-permiso = 🔐 I need your permission: { $pregunta }
    
    If you don't answer, I won't do it.
# Los turnos del asistente que siguen con el chat cerrado (asistente/de_fondo.rs)
ia-fondo-titulo = 🤖 Assistant
ia-fondo-sigue = “continue”
ia-fondo-sigue-fuera = “@asistente continue”
ia-fondo-otra-vez = ↻ PinDesk closed before I finished. I'm starting over in the reply below.
ia-fondo-ya-actuo = Some steps were already done, so I won't repeat it on my own (they'd happen twice). Type { $sigue } and I'll carry on from here.
ia-fondo-ya-se-retomo = I had already resumed it once and it was cut off again, so I'll stop there. Type { $sigue } if you want me to try again.
ia-fondo-viejo = Too much time has passed to resume it on my own. Type { $sigue } if you still want it.
ia-fondo-sin-pregunta = I can't find your request (was it deleted?), so I can't resume it.
ia-fondo-no-se-pudo = I couldn't resume it: { $aviso }
ia-fondo-no-empezo = I couldn't start answering.
ia-fondo-cortado = ⚠️ PinDesk closed before this was finished. { $porque }
ia-fondo-sigo-en-el-chat = 💬 I'll continue in the chat.
ia-fondo-sigo-de-fondo = ⏳ I'm still working on your request even though the chat closed. I'll let you know when I'm done.
ia-fondo-pregunta = ❓ I need you to answer in the chat: { $pregunta }
    
    Press “Open”. If you don't answer, I'll go with the safest option.
# La ficha de una leccion (lecciones/ficha.rs, dictar.rs, adjuntos.rs)
leccion-ventana = Lesson
leccion-ventana-nueva = New lesson
leccion-titulo = 💡 Lesson
leccion-titulo-nueva = 💡 New lesson
leccion-tipo-leccion = 💡 Lesson
leccion-tipo-error = ⚠️ Mistake
leccion-tipo-acierto = ✅ Success
leccion-gravedad-leve = Minor
leccion-gravedad-importante = Important
leccion-gravedad-grave = Serious
leccion-sin-proyecto = No project (general chat)
leccion-foto-ilegible = Couldn't read that photo
leccion-adjunto-no-esta = That file isn't on this computer yet
leccion-galeria = 🖼 Gallery
leccion-guardar = Save
leccion-pista-titulo = What did you learn? Type it or dictate it in one go
leccion-se-parece = It looks like one you already have
leccion-paso-otra-vez = 🔁 It happened again
leccion-area = Area
leccion-etiquetas = Tags
leccion-anadir-etiqueta = + tag
leccion-menos-detalle = ▴  Less detail
leccion-mas-detalle = ▾  What happened, why, and what I'll do differently
leccion-que-paso = What happened
leccion-por-que = Why it happened
leccion-causas = Causes (one tap)
leccion-proxima = Next time… (if X happens, I'll do Y)
leccion-referencias = Words to find it (comma-separated)
leccion-relacionadas = Related
leccion-volvio-a-pasar = 🔁 It happened to me again
leccion-volvio-a-pasar-n = 🔁 It happened to me again ({ $veces } so far)
leccion-mic-escuchando = 🎙️ Listening… press the microphone to finish
leccion-mic-sin-dictado = Dictation isn't available on this computer: type the lesson
leccion-mic-sin-texto = Nothing could be understood
leccion-mic-no-pasa = Couldn't convert it to text
leccion-mic-corto = Too short: keep the microphone on a little longer
leccion-audio = 🎙 Audio
leccion-audio-abriendo = 🎙 Opening…
leccion-audio-guardando = 🎙 Saving…
leccion-audio-parar = ⏹ Stop { $duracion }
leccion-audio-sin-microfono = Couldn't use the microphone
leccion-audio-corto = Too short: not saved
leccion-audio-no-guarda = Couldn't save the audio
# El horario: la llamada de una evaluacion y la rejilla (horario.rs, horario/panel.rs)
horario-evaluacion-en = { $dias ->
        [1] tomorrow
       *[other] in { $dias } days
    }
horario-evaluacion-recuerda = Remember: { $que }, { $en }, { $cuando }
horario-evento-en = { $evento } at { $lugar }
horario-dia-0 = Mon
horario-dia-1 = Tue
horario-dia-2 = Wed
horario-dia-3 = Thu
horario-dia-4 = Fri
horario-dia-5 = Sat
horario-dia-6 = Sun
# La Jump List del icono de la barra de tareas (lista_del_icono.rs)
lista-icono-capturar = Capture
lista-icono-capturar-largo = Capture an area of the screen
lista-icono-mensajes = Saved messages
lista-icono-mensajes-largo = Open Saved messages
lista-icono-proyectos = Projects
lista-icono-proyectos-largo = See your projects
lista-icono-sincronizar = Sync
lista-icono-sincronizar-largo = Sync with your devices
lista-icono-recientes = Recent projects
lista-icono-proyecto-largo = Open the project { $nombre }
# Los visores de planos, modelos y croquis 3D (plano_cad.rs, modelo_bim.rs, croquis3d.rs).
# La tecla de cada menu la pone el codigo detras de un tabulador.
cad-plano-abriendo = Opening the drawing…
cad-plano-vacio = The drawing has nothing to show
cad-plano-error = Could not open the drawing
cad-plano-pista-acotar = Click points to measure · Double-click or Enter: finish · Esc: exit
cad-plano-todo = Show whole drawing
cad-presentaciones = Drawing layouts
cad-presentacion-modelo = Model
cad-presentacion-no-esta = That layout is no longer in the drawing
cad-tema = Light or dark background
cad-acotar = Measure
cad-borrar-cotas = Clear measurements
cad-encima = Always on top
cad-cerrar = Close
cad-tres = View in 3D
cad-marcos = Frames to print
cad-exportar = Export (HTML, PDF, PNG, DXF…)…
cad-plano-pista-marcos = Drag to frame what is printed · Ctrl+P: print · Del: remove the last one · Esc: exit
cad-plano-marcador = Bookmark here
cad-anotar = Annotate
cad-sin-dibujo-civil = { $n } Civil 3D objects were saved without their graphics: save with PROXYGRAPHICS = 1 or export to LandXML
cad-letras = Drawing fonts…
cad-letras-faltan = This drawing asks for fonts that are not here; its texts use similar ones and may not fit their boxes:
cad-letras-no-falta = No font that the drawing names is missing.
cad-letras-donde = SHX fonts are usually in C:\Program Files\Autodesk\AutoCAD 20xx\Fonts or next to the drawing you were sent;
    TrueType ones, in C:\Windows\Fonts. The ones you add here win over AutoCAD's, Windows' and PinDesk's.
cad-letras-anadir = Add fonts (SHX, TTF, OTF, TTC)…
cad-letras-quitar = Remove mine ({ $n })
cad-faltan-letras = { $n } fonts of the drawing are missing: press L to add them
cad-plano-imprimir-sin-marcos = No frames to print: draw a frame first (I)
cad-releyendo = Reading the drawing with your fonts…
cad-plano-tiene-3d = This drawing has 3D solids, surfaces or meshes: press 3 to see them
cad-plano-solo-3d = This drawing only has 3D objects: it opens in the 3D viewer
cad-plano-hay-algo-lejos = There are stray objects far from the drawing. Double-click to see everything.
cad-plano-viendo-lo-lejano = The whole drawing, including what lies far away. Double-click to go back to the drawing.

## Civil 3D en el visor de planos y un ZIP del chat como mini carpeta (Android 0.236)
civil-coordenadas = Coordinates
civil-sistema = Coordinate system
civil-sin-sistema = No system (drawing coordinates only)
civil-del-dibujo = From the drawing: { $s }
civil-zona = zone
civil-sur = South
civil-norte = North
civil-copiar = Copy coordinates
civil-abrir-mapa = Open in map
civil-punto = Point { $n }
civil-puntos = { $n } COGO points
civil-copiar-puntos = Copy COGO points (CSV)
civil-ortofoto = Orthophoto
civil-opacidad = Orthophoto opacity
civil-ortofoto-leyendo = Reading the orthophoto…
civil-ortofoto-ecw-v3 = The orthophoto “{ $nombre }” is an ECW version 3, which PinDesk can’t read yet (versions 1 and 2 are supported). Export it as ECW version 2 or as GeoTIFF, with the same name, and put it next to the drawing or in the same ZIP: it will be used automatically.
civil-ortofoto-fondo = Transparent background
civil-ortofoto-jp2 = The orthophoto “{ $nombre }” is in JPEG 2000 or MrSID, which PinDesk can’t read. Export it as GeoTIFF or as JPG with its .jgw, with the same name, and put it next to the drawing: it will be used automatically.
civil-ortofoto-no-esta = The orthophoto “{ $nombre }” isn’t here. Put it next to the drawing or in the same ZIP (or a GeoTIFF or JPG with the same name).
civil-ortofoto-rota = Couldn’t read the orthophoto: { $motivo }
civil-pista = Click: pin the point · Ctrl+C: copy · Esc: exit
civil-separador-decimal = .
zip-carpeta = ZIP · { $n } files
zip-no-se-lee = Can’t open the ZIP: { $motivo }
zip-abriendo = Extracting from the ZIP…
zip-plano-principal = Main drawing
zip-omitidas = { $n } files with unsafe paths are hidden
zip-vacia = This folder is empty
zip-con-contrasena = password-protected
zip-sacar-todo = Extract all…
zip-sacado = Saved to { $ruta }
zip-motivo-roto = it’s damaged or not a ZIP
zip-motivo-contrasena = “{ $nombre }” is password-protected
zip-motivo-compresion = “{ $nombre }” uses a compression PinDesk can’t read
zip-motivo-grande = it’s too large to extract
zip-motivo-disco = couldn’t write to the disk

cad-boton-mover = Move (drag)
cad-boton-marcador = Bookmark
cad-boton-anotar = Annotate
cad-boton-letras = Drawing fonts
cad-corte = Section box
cad-capas = Levels and categories
cad-boton-pantalla = Full screen
cad-boton-guardar = Save to a chat
cad-boton-mas = More options
cad-boton-exportar = Export
cad-modelo-abriendo = Opening the model…
cad-modelo-vacio = The model has nothing to show
cad-modelo-error = Could not open the model
# La ficha de un Revit (.rvt, .rfa): en el chat, en la vista rápida y al abrirlo en 3D.
revit-version = Revit { $version }
revit-familia = Revit family { $version }
revit-sin-version = Revit
revit-familia-sin-version = Revit family
revit-no-soportada = { $version }: this version can’t be fully read (versions { $desde } to { $hasta } are supported); trying to open it anyway
cad-modelo-todo = Show whole model
cad-aislar = Isolate the selected element
cad-niveles = LEVELS
cad-categorias = CATEGORIES
cad-sin-nivel = No level
cad-modelo-capas = LAYERS
cad-modelo-sin-capa = No layer
cad-modelo-panel-capas = Layers and categories
cad-mostrar-todo = Show all
cad-aristas = Edges
cad-planta = Plan view
cad-altura-corte = Section
cad-esconder-caja = Hide the box (the cut stays)
cad-quitar-corte = Remove cut
cad-tecla-mayus = Shift
cad-paseo = Walk mode
cad-paseo-preparando = Preparing the walk…
cad-paseo-sin-choques = Couldn’t prepare the floors: walking without collisions
cad-paseo-fantasma = Ghost: you pass through everything · Eyes at { $ojos } cm
cad-paseo-creativo = Creative: you can’t pass through anything · Eyes at { $ojos } cm
cad-paseo-teclas-fantasma = WASD or arrows: move · Mouse: look · Click: what's in the crosshair · Space/Shift, C: up/down · Ctrl or W twice: run · Tab: creative · +/−: eye height · O: Fisheye · F1: hide · Esc: release the mouse (twice: leave)
cad-paseo-teclas-creativo = WASD or arrows: walk · Mouse: look · Click: what's in the crosshair · Space: jump (twice: fly) · Shift, C: crouch · Ctrl or W twice: run · Tab: ghost · +/−: eye height · O: Fisheye · F1: hide · Esc: release the mouse (twice: leave)
cad-paseo-soltar-raton = Esc to release the mouse
cad-paseo-capturar-raton = Click the view to look with the mouse
cad-paseo-rumbos = N,NE,E,SE,S,SW,W,NW
cad-paseo-brujula = Facing { $rumbo }
cad-paseo-corriendo = Sprinting
cad-paseo-agachado = Crouching
cad-paseo-ajustes = Walk settings
cad-paseo-sensibilidad = Look sensitivity
cad-paseo-campo = Field of view
cad-paseo-balanceo = View bobbing
cad-paseo-curvo = True fisheye (curved)
# Los botones de mas del riel del modelo 3D (21-nov-2026): el paseo, medir y los datos.
cad-modelo-paseo-boton = First-person walk
cad-modelo-paseo-creativo = Walk: creative, like in Minecraft (you can't pass through anything)
cad-modelo-paseo-fantasma = Fly: ghost (you pass through everything)
cad-modelo-paseo-salir = Leave walk mode
cad-modelo-medir = Measure
cad-modelo-medir-pista = Click two points of the model · Esc: stop measuring
cad-modelo-medida = { $distancia } · in height { $altura }
cad-modelo-datos-y-planos = Data and drawings
revit-datos = Project information
revit-plantas-por-nivel = By level, taken from the model
revit-clase-plantas = Floor plans
revit-clase-techos = Ceiling plans
revit-clase-secciones = Sections
revit-clase-alzados = Elevations
revit-clase-dibujos = Drafting views
revit-clase-leyendas = Legends
revit-clase-laminas = Sheets
revit-clase-otras = Other
revit-laminas-pdf = All sheets in one PDF
revit-laminas-pdf-fallo = Couldn't make the PDF of the sheets
revit-tablas = Schedules
revit-releer = Read the model again
revit-releyendo = Reading the model again…
revit-releer-fallo = Couldn't read it again: { $motivo }
revit-planta-sin-corte = The cut plane of that level touches nothing in the model
revit-vista-sin-dibujo = That view has nothing that can be drawn
revit-otras-vistas = Model views
revit-dibujando = Drawing “{ $vista }”…
revit-sin-proyecto = The file carries no project information.
revit-archivo = File
revit-revisiones = Project revisions
revit-campo-proyecto = Project
revit-campo-vistas = Views
revit-campo-numero = Number
revit-campo-edificio = Building
revit-campo-cliente = Client
revit-campo-direccion = Address
revit-campo-estado = Status
revit-campo-fecha-emision = Issue date
revit-campo-autor = Author
revit-campo-organizacion = Organization
revit-campo-guardado-con = Saved with
revit-campo-guardado-en = Saved to
revit-campo-veces-guardado = Times saved
revit-campo-trabajo-compartido = Worksharing
revit-campo-modelo-central = Central model
revit-campo-usuario = User
revit-campo-idioma = Language
revit-campo-fecha = Date
revit-campo-dibujo = Drawn by
revit-campo-comprobo = Checked by
revit-campo-diseno = Designed by
revit-campo-aprobo = Approved by
revit-campo-revision = Revision
revit-campo-categoria = Category
revit-campo-familia = Family
revit-campo-tipo = Type
revit-campo-nivel = Level
revit-campo-material = Material
revit-campo-materiales = Materials
revit-campo-id-revit = Revit ID
revit-campo-descripcion-org = Organization description
revit-campo-fase-creacion = Phase created
revit-campo-fase-derribo = Phase demolished
revit-del-tipo = type
revit-menu = Revit
revit-propiedades = Properties of the selection
revit-laminas-pdf-haciendo = Making the PDF of the sheets…
revit-planta-titulo = { $nivel } - plan cut at { $corte } m
revit-ejes = Grids
revit-habitaciones = Rooms
revit-numero-corto = no.
revit-para = for
revit-por = by
revit-sin-datos = (no data)
cad-modelo-pista = Drag: orbit · Right drag: pan · Wheel: zoom · Click: what is it · Click again: isolate · V: walk mode
cad-modelo-marcador = Bookmark here (with the section and what is hidden)
cad-modelo-pista-marcos = Drag to frame what is printed · Ctrl+P: print · Del: remove the last one · The numbers: go to its view · Esc: exit
cad-modelo-pista-anotar = What you annotate is only seen in this bookmark's view
cad-croquis-abriendo = Opening the sketch…
cad-croquis-vacio = The sketch is empty
cad-croquis-error = Could not open the sketch
cad-croquis-todo = Show whole sketch
cad-croquis-capas = Layers
cad-croquis-grupos = GROUPS
cad-croquis-tipos = KINDS
cad-croquis-todo-corto = Everything
cad-croquis-pista = Drag: orbit · Right drag: pan · Wheel: zoom · 1–9: saved views
# La pagina HTML de un plano exportado (plano_cad/exportar.rs)
cad-web-todo = Fit all
cad-web-tema = Light / dark
cad-web-capas = Layers
cad-web-grosores = Lineweights
cad-web-anotaciones = Annotations
cad-web-todas = All
cad-web-ninguna = None
cad-web-sin-soporte = This browser cannot unpack the drawing: open it with a recent Edge, Chrome, Firefox or Safari.
cad-web-pista = Wheel or pinch: zoom · Two fingers or drag: pan · Double click: fit · F, B, L
# El membrete de un plano impreso (plano_cad/imprimir.rs)
lamina-proyecto = PROJECT
lamina-lamina = SHEET
lamina-titulo = TITLE
lamina-dibujo = DRAWN BY
lamina-escala = SCALE
lamina-sin-escala = Not to scale
lamina-fecha = DATE
lamina-unidades = UNITS
lamina-opcion = Sheet
lamina-con-membrete = With border and title block
lamina-sin-marco = No border
# Sincronizar en segundo plano, pedido desde Flow o el asistente (sincronizar/en_fondo.rs)
sinc-fondo-solo = This PC has nobody else in the group: join one in Sync
sinc-fondo-no-es-del-grupo = That device is no longer in the group
sinc-fondo-aparatos = { $n ->
        [one] { $n } device
       *[other] { $n } devices
    }
sinc-fondo-sincronizando = Syncing with { $quien }…
sinc-fondo-ya-en-marcha = A sync is already running: wait for it to finish
sinc-fondo-fallo = Couldn't sync: { $error }
# Leer en voz (leer_en_voz.rs)
lector-voz-en-linea = online
# Quien pide en el chat cuando lo hace una automatizacion (automatizaciones/motor.rs)
auto-origen = Automation
# El asistente de la nube sin clave (asistente/nube.rs)
ia-nube-falta-la-clave = The { $proveedor } key is missing: paste it in Settings → Assistant (get one at { $pagina }).
# Los campos de una figura que se alarga (ventana_editor/figuras/ventana.rs)
figuras-ventana-no-es-numero = “{ $texto }” is not a number
figuras-ventana-mes-mal = “{ $texto }”: write the month as 2026-11
# Los nombres de las teclas que se pintan en las chapitas
tecla-intro = Enter
tecla-supr = Del
# Lo que dicen las tarjetas del asistente al acabar sin texto, y el titulo de un croquis
ia-fondo-hecho = ✅ Done.
ia-hecho = Done.
croquis-titulo = Sketch { $id }
# El aviso de donde se abren los ajustes (ventana_chat/asistente.rs; ya estaba en apple/nucleo)
chat-ajustes-bandeja = Settings open from the PinDesk icon in the tray
# AI status: the little dots next to the chat's sync button (1-nov-2026).
# «Claude · working · 3 min ago».
ia-estado-funciona = working
ia-estado-sin-clave = no key
ia-estado-desconocido = not checked yet
ia-estado-clave-mala = the key is not valid ({ $codigo })
ia-estado-sin-saldo = the account has no credit
ia-estado-limite = too many requests or quota used up
ia-estado-red = no connection
ia-estado-servidor = the service is failing ({ $codigo })
ia-estado-otro = not answering properly ({ $codigo })
ia-estado-comprobando = checking…
ia-estado-hace-nada = just now
ia-estado-hace-min = { $n } min ago
ia-estado-hace-horas = { $n } h ago
ia-estado-pista = Click: check now or go to the keys
ia-estado-comprobar = Check now
ia-estado-claves = Keys in Settings → Assistant
ia-estado-sin-ajustes = Settings open from the PinDesk icon in the tray

## The month inside a date («October 5»), separate from the standalone month
## (chat-mes-*): Russian and other inflected languages use the genitive here
## («5 октября»). A language without these keys uses its chat-mes-*.
chat-mes-dia-1 = January
chat-mes-dia-2 = February
chat-mes-dia-3 = March
chat-mes-dia-4 = April
chat-mes-dia-5 = May
chat-mes-dia-6 = June
chat-mes-dia-7 = July
chat-mes-dia-8 = August
chat-mes-dia-9 = September
chat-mes-dia-10 = October
chat-mes-dia-11 = November
chat-mes-dia-12 = December

## Live listening with Vosk (1-Nov-2026, what the phone already did)
ajustes2-voz-en-vivo = Listen to the meeting live with
ajustes2-voz-en-vivo-sistema = Windows or Whisper
ajustes2-voz-en-vivo-vosk = Vosk
ajustes2-ayuda-voz-en-vivo = For the meeting topics and the rest of the meeting with Jev. Vosk shows what is being said and closes each sentence a fraction of a second after you stop (Whisper takes about 3 s), offline. Choosing it downloads { $megas } MB (Apache-2.0).
ajustes2-ayuda-voz-en-vivo-vosk-listo = Listening with Vosk, offline: what is being said shows in the recording's full screen. If it ever fails to load, Windows or Whisper is used.
ajustes2-ayuda-voz-en-vivo-sin-idioma = Vosk is downloaded for Spanish and English; in this language Windows or Whisper listens.
ajustes2-voz-en-vivo-bajando = Downloading Vosk… { $por-ciento } %. Windows or Whisper listens meanwhile.
ajustes2-voz-en-vivo-fallo = Could not download Vosk: { $fallo }. Choose it again to retry.
ajustes2-voz-vosk-borrar = Delete Vosk
ajustes2-ayuda-voz-vosk-borrar = Frees about 100 MB; downloads again when you choose it.
clase-temas-bateria = Low battery: not listening live to save it (the recording goes on)


## Dictate to chat: if Jev fails, say so (1-Nov-2026, like the phone)
chat-anotar-fallo-red = No connection: Jev could not check whether to note it in another chat. What you dictated is still in the box.
chat-anotar-fallo = Jev did not answer ({ $motivo }). What you dictated is still in the box.



## Privacy and data (1-Nov-2026, what the phone did for the stores: Settings › General)
ajustes2-g-privacidad = Privacy and data
ajustes2-priv-politica = Privacy policy
ajustes2-ayuda-priv-politica = Everything stays on this PC except what's below, and only if you use it.
ajustes2-g-privacidad-sale = What leaves this PC and where it goes
ajustes2-priv-ver-ajustes = Its settings
ajustes2-priv-nada-mas = Nothing else
ajustes2-ayuda-priv-nada-mas = No ads, analytics or PinDesk servers.
ajustes2-g-privacidad-datos = Your data
ajustes2-priv-carpeta = Your data, on your disk
ajustes2-ayuda-priv-carpeta = Everything is in { $carpeta }. Copy it to take it with you.
ajustes2-priv-reportes = Reports of what the AI writes
ajustes2-ayuda-priv-reportes = { $n ->
    [one] 1 saved in reportes-ia.jsonl (in the data folder).
   *[other] { $n } saved in reportes-ia.jsonl (in the data folder).
}
privacidad-asistente-que = What you ask the assistant, the recent chat and what you attach
privacidad-asistente-adonde = Anthropic (Claude) or DeepSeek
privacidad-asistente-cuando = Only if you paste your own key and ask. The key is stored encrypted on this PC.
privacidad-jev-que = The text for each Jev feature: meeting sentences, class lines, tasks, what you dictate or explain
privacidad-jev-adonde = TypeSafe (api.typesafe.ai)
privacidad-jev-cuando = Only with your TypeSafe key and that feature turned on. Never the audio.
privacidad-web-que = What the assistant searches for and the pages it reads to answer you
privacidad-web-adonde = DuckDuckGo or Brave Search, and the site it reads
privacidad-web-cuando = When the assistant searches the web. No cookies and not your AI key.
privacidad-google-que = The Drive files you pick and calendar events
privacidad-google-adonde = Google (Drive, Calendar)
privacidad-google-cuando = Only if you connect your Google account in Settings › Assistant; disconnect it there.
privacidad-voces-que = The text read aloud with a Microsoft voice
privacidad-voces-adonde = Microsoft (the Edge voices)
privacidad-voces-cuando = Only if you pick one of those voices in the reader; the Windows voices work offline.
privacidad-llamada-que = What you say in an AI call, and what it answers
privacidad-llamada-adonde = The PinDesk server (Whisper on Groq) and Microsoft (its voices)
privacidad-llamada-cuando = Your voice only with your account and if the server says it listens (it isn't stored); the answer, if it speaks with a Microsoft voice. Chosen in Settings › Voice.
privacidad-enlace-que = The file you choose to share by link
privacidad-enlace-adonde = litterbox.catbox.moe or temp.sh
privacidad-enlace-cuando = Only when you ask for a share link; it deletes itself within hours or days.
privacidad-modelos-que = Nothing of yours: only the files are requested
privacidad-modelos-adonde = huggingface.co, github.com and alphacephei.com (Whisper, Qwen3-ASR, Vosk, Indra)
privacidad-modelos-cuando = When downloading a speech or text-reading model, when you ask for it.
privacidad-sincro-que = Your synced captures, notes and chats
privacidad-sincro-adonde = Your own devices (the phone), over your network
privacidad-sincro-cuando = When syncing: directly on your network, encrypted, without going through servers.

## Report what the AI writes (1-Nov-2026, like the phone)
reportar-ia = Report response…
reportar-ia-motivo-ofensivo = Offensive
reportar-ia-motivo-peligroso = Dangerous
reportar-ia-motivo-falso = False or misleading
reportar-ia-motivo-otro = Other reason
reportar-ia-hecho = Report saved in reportes-ia.jsonl; your email opens to send it
reportar-ia-asunto = Report of an AI response
reportar-ia-campo-motivo = Reason
reportar-ia-campo-funcion = Feature
reportar-ia-campo-fecha = Date
reportar-ia-campo-version = Version
reportar-ia-campo-contenido = What the AI wrote
reportar-ia-comentario = (If you like, tell us here what is wrong.)

## Review aloud: if Jev fails, why (1-Nov-2026, like the phone)
repaso-jev-fallo-red = No connection.

## Export tasks: the page, PDF and Markdown of a list (1-Nov-2026)
tareas-exportar-titulo = Tasks
tareas-exportar-exportado = Exported on { $fecha }
tareas-exportar-pendientes = To do
tareas-exportar-hechas = Done
tareas-exportar-completado = Complete
tareas-exportar-pendiente = To do
tareas-exportar-hecha = Done
tareas-exportar-todo-hecho = All done
tareas-exportar-vacia = No tasks
tareas-exportar-recordatorio = Reminder
tareas-exportar-pasada = Overdue
tareas-exportar-creada = Created { $fecha }
tareas-exportar-de = { $hechas } of { $total }
tareas-exportar-foto = Photo
compartir-tipo-tareas = Task list

## La nube de los chats compartidos (1-nov-2026, sincronizar::nube)
chat-nuevo-nube = Shared chat in the cloud
chat-nuevo-nube-detalle = What you upload, the others download wherever they are
nube-modo-titulo = How it syncs
nube-modo-local = Local network
nube-modo-nube = Cloud
nube-modo-local-detalle = Syncs when you are on the same Wi-Fi, free and without servers.
nube-modo-nube-detalle = Goes through your cloud: what you upload the others download wherever they are, and it shows on the web. Only changes are uploaded.
nube-falta-configurar = No cloud yet: set its address and your key in Sync → Cloud.
nube-titulo = Cloud
nube-portada-como = Shared chats set to «Cloud» go through your server. Your own chats stay on the local network.
nube-ajustes = Cloud settings
nube-explica = Your server keeps the shared chats that go through the cloud and shows them on the web. Personal chats stay on the local network, without servers.
nube-direccion = Web address
nube-llave = Device key (pxn_…)
nube-llave-guardada = Key saved:
nube-olvidar = Forget
nube-guardar = Save
nube-probar = Test
nube-guardado = Saved.
nube-direccion-mala = The address must start with https://.
nube-llave-mala = The key starts with pxn_ (the web gives it to you when you register this device).
nube-probado = Connected: space { $espacio }.
nube-no-contesta = The cloud does not answer:
nube-que-va = Only changes are uploaded: on an annotated plan, the new stroke and not the whole plan.
nube-en-linea = Online
nube-sin-conexion = Offline
nube-cerrar-titulo = Offline changes
nube-cerrar-pregunta =
    You annotated this document offline.
    Yes: discard those changes (the others' stay).
    No: go back online and upload them.
    Cancel: keep it offline for next time.

## Comentario avanzado: la pegatina con su minichat (3-nov-2026)
comentario-tipo-urgente = Urgent
comentario-tipo-alta = High priority
comentario-tipo-media = Medium priority
comentario-tipo-nota = Note
comentario-abrir = Open the chat
comentario-resolver = Resolve
comentario-reabrir = Reopen
comentario-crear-tarea = Create task
comentario-tarea-creada = Task created in the Inbox
comentario-quitar = Remove
comentario-lista-titulo = Comments
comentario-lista-vacia = No comments yet. Pick a type and click where you want to stick it.
comentario-plantando = Click where you want to stick the comment (Esc to leave)
comentario-escribir = Write… (Enter sends)
comentario-sin-entradas = Write the first message, paste an image or attach a file.
comentario-resuelto = Resolved
comentario-sin-sitio = This document isn't saved: nothing can be attached.
comentario-abre-el-chat = Open the chat to go to that message.
comentario-elegir-atajo = Shortcut to…
comentario-sin-atajos = Select something on the canvas, or open a document from a chat, to make a shortcut.
comentario-elemento = Element
comentario-mensaje = Chat message
comentario-lienzo-propio = Canvas
comentario-anotar = Annotate
comentario-anotada = Annotated
## La cuenta de PinDesk, las funciones del catalogo y PinDesk Pro (docs/licencias.md)
pro-titulo = Pro feature
pro-explica = Everything else in PinDesk keeps working, and nothing you already have is deleted or hidden.
pro-explica-entrar = Sign in with your Google account: new accounts get 30 days of Pro to try everything.
pro-prueba-terminada = Your Pro trial has ended. What you made with it is still yours: you can see it and export it.
pro-sin-comprobar = Your account hasn't been checked for days. Connect to the internet and press “I've paid: refresh”.
pro-como-tener = How to get Pro
pro-ya-pague = I've paid: refresh
pro-cerrar = Close
pro-entrar = Sign in with Google
pro-comprobando = Checking your account…
pro-listo = Done! You can use it now.
pro-sigue-sin = Your account doesn't have Pro yet. If you just paid, wait a minute and try again.
pro-sin-red-ahora = No connection. Try again when you're online.
pro-aviso-corto = { $funcion } is a PinDesk Pro feature.
pro-plan-gratis = Free
pro-plan-prueba = Pro trial
pro-plan-pro = Pro
pro-f-visores = The viewers (PDF, Office, drawings, 3D)
pro-f-asistente = The AI Assistant
pro-f-tareas = Tasks
pro-f-pines = Floating pins
pro-f-capturas = Screenshots
pro-f-chats = Chats and projects
pro-f-lecciones = Lessons
pro-f-lienzo = The canvas and shapes
pro-f-horario = The timetable
pro-f-sincronizar = Sync with your phone and the cloud
pro-f-grabar = Class and meeting recording
pro-f-jev = Jev: task urgency and the key points of a class
pro-f-comentarios = Advanced comments
pro-f-exportar = The interactive HTML page
pro-f-flow = PinDesk in Flow Launcher
pro-f-planos-cad = CAD drawings
pro-f-plantillas-ia = PinDesk Templates AI
pro-f-grupos-ventanas = Window groups
cuenta-bienvenida-titulo = Sign in with your Google account
cuenta-bienvenida-texto = That way your features follow you to any computer, the assistant works without entering any key and, if you're new, you get 30 days of Pro free.
cuenta-entrar-esperando = Continue in your browser and come back here when you're done…
cuenta-salir-de-pindesk = Quit PinDesk
cuenta-listo = Done! You're signed in.
cuenta-bienvenido-nuevo = Welcome! You have 30 days of Pro.
cuenta-bloqueada = This account is blocked.
cuenta-fallo = That didn't work: { $motivo }
cuenta-obligatoria-nota = To use PinDesk, sign in with your Google account. You only need to do it once: after that it also works offline.
cuenta-correo-entrar = Sign in with email
cuenta-correo-ayuda = A 6-digit code sent to your email, no Google needed. Same account if it is the same email.
cuenta-correo-titulo = Your email
cuenta-correo-pedir = Send code
cuenta-correo-cancelar = Cancel
cuenta-correo-mandando = Sending the code…
cuenta-correo-mandado = We sent a 6-digit code to { $correo }. It expires in 10 minutes.
cuenta-correo-escribir = Enter the code
cuenta-correo-codigo-titulo = The 6-digit code (you can paste the whole email)
cuenta-correo-entrar-boton = Sign in
cuenta-correo-reenviar = Resend code
cuenta-correo-reenviar-en = Resend in { $espera }
cuenta-correo-otro = Another email
cuenta-correo-comprobando = Checking the code…
cuenta-correo-no-valido = Enter a valid email, like name@mail.com.
cuenta-correo-s = { $n } s
cuenta-correo-min = { $n } min
cuenta-correo-h = { $n } h
cuenta-correo-sin-servidor = The server can’t send emails yet. Sign in with Google or try again later.
cuenta-correo-mal-correo = That email doesn’t look valid. Please check it.
cuenta-correo-ya-mandado = We already sent you a code. To ask for another, wait { $espera }.
cuenta-correo-demasiados = Too many attempts from this connection. Wait a while and try again.
cuenta-correo-no-salio = The email couldn’t be sent. Check the address or try again in a few minutes.
cuenta-correo-sin-red = No connection to the server. Check your internet and try again.
cuenta-correo-otro-http = The server replied { $codigo }. Try again.
cuenta-correo-incorrecto = Wrong code.
cuenta-correo-quedan = Wrong code. { $n } attempts left.
cuenta-correo-queda-uno = Wrong code. 1 attempt left.
cuenta-correo-caducado = The code expired or was already used. Ask for a new one.
cuenta-correo-muchos-fallos = Too many attempts with that code. Ask for a new one.
cuenta-correo-seis = The code has 6 digits.
entrar-titulo = Welcome to PinDesk
entrar-una-vez = You only need to do this once: after that PinDesk also works offline.
entrar-google = Continue with Google
entrar-correo = Continue with email
entrar-esperando = Waiting for the browser…
entrar-volver = Back
entrar-correo-titulo = Sign in with your email
entrar-correo-etiqueta = Email address
entrar-correo-invitacion = name@example.com
entrar-codigo-titulo = Check your email
entrar-codigo-ayuda = Type or paste the code. Pasting the whole email works too.
entrar-legal = By continuing, you agree to the PinDesk { $politica }.
entrar-politica = Privacy Policy
flow-no-disponible-titulo = PinDesk in Flow isn't available
flow-no-disponible-texto = This feature isn't open in your PinDesk yet.
flow-entrar-titulo = Sign in to PinDesk with your Google account
flow-entrar-texto = Press Enter to open PinDesk and sign in.
ajustes2-sec-cuenta = Account
ajustes2-sec-cuenta-sub = Your Google account, your plan, the assistant and updates.
ajustes2-g-cuenta = Account
ajustes2-g-pro = What Pro includes
ajustes2-g-version = Updates
ajustes2-cuenta-sin-entrar = Not signed in
ajustes2-cuenta-salir = Sign out
ajustes2-ayuda-cuenta-salir = Your chats, notes and files stay on this computer.
# Borrar la cuenta y por que no entra con Google (Android c78f78af).
cuenta-borrar-boton = Delete my account
cuenta-borrar-ayuda = Deletes your account from the server forever. This PC isn't touched.
cuenta-borrar-titulo = Delete your account?
cuenta-borrar-servidor = Deleted forever from the PinDesk server: your account (email, name and photo), your license and Pro, your assistant quotas and what you uploaded to the community. Your purchases are unlinked from the account: they stay wherever you paid, and the subscription must be cancelled there. This can't be undone.
cuenta-borrar-equipo = What you have on this PC (chats, files, recordings) isn't deleted: you're just signed out. To delete it too, uninstall PinDesk and delete its data folder.
cuenta-borrar-escribe = To confirm, type { $palabra }:
cuenta-borrar-palabra = DELETE
cuenta-borrar-confirmar = Delete forever
cuenta-borrar-cancelar = Cancel
cuenta-borrar-no-coincide = You didn't type the word: nothing was deleted.
cuenta-borrar-hecho = Your account has been deleted.
cuenta-borrar-sin-conexion = No connection to the server: nothing was deleted. Try again when you're online.
cuenta-borrar-error = The server couldn't delete the account. You can also request it at { $pagina }.
cuenta-google-sin-cliente = This version doesn't include accounts: sign in with your email.
cuenta-google-falta-configurar = Google doesn't allow PinDesk to sign in yet: its desktop OAuth client must be registered in Google Cloud (or it belongs to a different project than the server's). Meanwhile, sign in with your email.
cuenta-google-servidor-rechazo = The server didn't accept the Google account. Sign in with your email while we look into it.
cuenta-google-sin-red = No network: couldn't reach Google or the server. Check your connection and try again.
cuenta-google-interrumpido = Google sign-in was interrupted (permission wasn't given or the browser was closed). Please try again.
cuenta-google-codigo = Code: { $codigo }
ajustes2-cuenta-plan = Plan
ajustes2-ayuda-cuenta-gratis = The basics are free; new accounts try Pro for 30 days.
ajustes2-cuenta-plan-hasta = Until { $fecha }
ajustes2-cuenta-prueba-quedan = { $dias } days left · until { $fecha }
ajustes2-cuenta-cupo = Assistant
ajustes2-cuenta-cupo-quedan = { $quedan } of { $total } questions left today
ajustes2-ayuda-cuenta-cupo = With your account, the assistant works without a key.
ajustes2-cuenta-actualizar = Refresh
ajustes2-ayuda-cuenta-como-tener = Opens the page with the prices and how to pay.
ajustes2-cuenta-abrir = Open
ajustes2-cuenta-sesion-caducada = Your session expired: sign in again.
ajustes2-cuenta-sin-red = Offline: using what's saved.
ajustes2-cuenta-completa = Complete edition: everything is unlocked.
ajustes2-cuenta-sin-configurar = This version has no accounts: it works on its own, with everything as usual.
ajustes2-version-al-dia = PinDesk { $version } is up to date.
ajustes2-version-nueva = A new version is available: PinDesk { $version }
ajustes2-version-obligatoria = You need to update to PinDesk { $version }
ajustes2-version-ayuda = Downloaded, verified and installed. Your data isn't touched.
ajustes2-version-boton = Update
ajustes2-version-bajando = Downloading… { $porcentaje } %
ajustes2-version-bajando-sin = Downloading…
ajustes2-version-huella-mala = The download doesn't match its signature: nothing was installed.
ajustes2-version-instalando = Installing: PinDesk closes and opens again.
notif-version-titulo = A new version is available: PinDesk { $version }
notif-version-texto = Open Settings → Account to update.

## Cronogramas (Primavera .xer, MS Project XML) y presupuestos BC3 en el visor (Android v0.181.0)
obra-actividades = { $n } activities
obra-inicio = Start
obra-fin = Finish
obra-dias = { $n } days
obra-plazo = Calendar duration
obra-avance-fisico = Physical progress
obra-criticas = Critical activities
obra-col-predecesoras = Predecessors
obra-rel-cc = SS
obra-rel-ff = FF
obra-rel-cf = SF
obra-ley-avance = Progress
obra-ley-critica = Critical path
obra-ley-resumen = Summary
obra-ley-hito = Milestone
obra-meses = Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec
obra-presupuesto = Budget
obra-certificacion = Progress certificate (valuation)
obra-certificacion-numero = Progress certificate no. { $n } (valuation)
obra-hecho-con = made with { $programa }
obra-partidas = { $n } items
obra-total = Total budget (direct cost)
obra-valorizado = Valued (certified to date)
obra-col-item = Item
obra-col-descripcion = Description
obra-col-unidad = Unit
obra-col-metrado = Quantity
obra-col-precio-unitario = Unit price
obra-col-parcial = Amount
obra-medicion = Measurement
obra-med-unidades = No.
obra-med-largo = Length
obra-med-ancho = Width
obra-med-alto = Height
obra-recurso = Resource
obra-cantidad = Quantity
obra-precio = Price
obra-subtotal = Subtotal
obra-subtotal-acumulado = Running subtotal
obra-descuadre = The file says { $total }: some item doesn't include its full breakdown.
obra-error-titulo = Couldn't open it
obra-error-leer = Couldn't read the file
obra-error-xer-sin-tareas = The .xer has no activities (TASK table)
obra-error-xml-ilegible = The XML can't be read
obra-error-xml-sin-tareas = The Project XML has no tasks
obra-error-mpp = To view an .mpp, save it in Project as XML (File → Save As → XML) or as PDF
obra-error-bc3-sin-raiz = The BC3 has no root (a code ending in ##)
# Los originales de MS Project (.mpp, .mpt, .mpx) con lector_project.dll, y la Gantt como en Project (Android v0.196.0)
obra-col-edt = WBS
obra-col-nombre = Task Name
obra-col-duracion = Duration
obra-col-comienzo = Start
obra-dia = { $n } day
obra-dias-semana = M T W T F S S
obra-ley-tarea = Task
obra-ley-no-laborable = Non-working
obra-ley-hoy = Today
obra-mpp-no-se-lee = This Project file can't be shown here
obra-mpp-contrasena = It is password-protected. PinDesk doesn't open protected files: open it in MS Project with its password.
obra-mpp-version = It comes from a version of MS Project the reader doesn't know yet.
obra-mpp-sin-tareas = The file has no tasks.
obra-mpp-danado = The file looks damaged or isn't a Project file.
obra-mpp-fallo = The Project file reader couldn't read it.
obra-mpp-abrir-con = To view it with MS Project or another program, click the file name in the bar above (“Open with…”).
obra-mpp-detalle = What the reader said
obra-ante-cronograma = Schedule · { $origen }
obra-ley-fase = Phase
obra-k-ponderado = Weighted by duration
obra-k-sin-avance = No progress recorded
obra-k-previsto = Planned to date { $p }
obra-k-atraso = { $pts } pts behind
obra-k-previsto-titulo = Planned to date
obra-k-sin-avance-archivo = The file has no progress
obra-k-de-actividad = of { $n } activity
obra-k-de-actividades = of { $n } activities
obra-k-hitos = Milestones
obra-k-proximo = Next: { $nombre } · { $fecha }
obra-k-hitos-pasados = All already past their date
obra-k-en-el-plan = in the plan
obra-k-por-empezar = Not started
obra-k-empieza-en = Starts in { $dias }
obra-k-terminado = Finished
obra-k-acabo-hace = The schedule ended { $dias } ago
obra-k-fuera-de-plazo = Overdue
obra-k-vencio-hace = The deadline passed { $dias } ago
obra-k-plazo-acabado = Schedule over
obra-k-hace = { $dias } ago
obra-k-dia-de = Day { $n } of { $total }
obra-k-ultimo-dia = Last day of the schedule
obra-k-quedan = { $dias } left
obra-k-fases = Phases
obra-k-hitos-n = { $n } milestones
obra-k-fases-n = { $n } phases
obra-k-al = as of { $fecha }
obra-k-valorizado = Valued
obra-k-certificado = Certified to date
obra-k-total = Total budget
obra-k-costo-directo = Direct cost
obra-k-capitulos = Chapters
obra-k-mayor = Largest: { $nombre } · { $pct }
obra-k-partidas = Items
obra-k-con-medicion = with measurements and resources
obra-por-capitulos = By chapter
obra-pie-presupuesto = { $n } items · click an item to see its measurements and resources
obra-k-una-actividad = 1 activity
obra-k-un-hito = 1 milestone
obra-k-una-fase = 1 phase
## integraciones (PixAgent, Lectura Veloz, LetraSync Pro)
pixagent-titulo = PixAgent
pixagent-enviar-a = Send to PixAgent
captura2-pixagent = PixAgent
comando-enviar-a-pixagent = 🤖 Send to PixAgent…
comando-agente = 🤖 Agent on every screen
pixagent-ya-trabajando = PixAgent is already working on another PinDesk task. Wait for it to finish and try again.
pixagent-permisos-auto = auto (asks before using the shell)
pixagent-permisos-ask = ask (asks before the shell, Python and PixPin)
pixagent-permisos-full = full (never asks)
pixagent-no-se-entiende = PixAgent didn’t answer as expected: { $motivo }. Open its page?
pixagent-no-abierto = PixAgent is installed but not running (nothing answers on port { $puerto }). Start it with iniciar.bat and try again. Open its page?
pixagent-no-instalado = PixAgent isn’t on this PC. It’s the advanced agent for multi-step tasks (floor plans with photos, PDF reports, diagrams, Python). Open its page to install it?
pixagent-permiso-titulo = PixAgent asks for permission
pixagent-permiso = PixAgent wants to use «{ $herramienta }» (permission mode: { $modo }):
pixagent-permiso-pregunta = Allow it? If you’re not sure, say no.
pixagent-pregunta-titulo = PixAgent asks
pixagent-contestar = Answer
pixagent-cancelar = Cancel
pixagent-adjunto-grande = «{ $nombre }» is too large to send to PixAgent (over 200 MB).
pixagent-adjunto-no-se-lee = Couldn’t read «{ $nombre }»: { $motivo }
pixagent-caja-titulo = What do you want PixAgent to do?
pixagent-caja-titulo-con = What do you want PixAgent to do? · Attachments: { $n }
pixagent-enviar = Send
pixagent-fallo = PixAgent couldn’t do it: { $motivo }
pixagent-trabajando = PixAgent is working on «{ $tarea }». What it makes will arrive in the chat.
pixagent-resultado = 🤖 PixAgent · «{ $tarea }»
pixagent-no-bajado = Couldn’t bring back { $ruta }
pixagent-cancelada = (Cancelled)
pixagent-hecho = ✅ PixAgent is done
pixagent-hecho-a-medias = ⚠️ PixAgent finished with problems
pixagent-hecho-texto = «{ $tarea }» · Files in the chat: { $n }
integraciones-mirando = Checking…
integraciones-pixagent-abierto = Running (version { $version }, permissions { $modo })
integraciones-pixagent-instalado = Installed, but not running (iniciar.bat)
integraciones-no-encontrada = Not on this PC
integraciones-instalada = Installed
lector-lectura-veloz-eleccion = Read the selection in Lectura Veloz
ajustes2-sec-integraciones = Integrations
ajustes2-sec-integraciones-sub = Your other apps: PixAgent, Lectura Veloz and LetraSync Pro.
ajustes2-g-integraciones = Apps that work with PinDesk
integraciones-pixagent = PixAgent
integraciones-pixagent-ayuda = «Send to PixAgent» in messages, captures and the tray. Now: { $estado }
integraciones-pixagent-fijar = Pin on screen what comes back from PixAgent
integraciones-pixagent-fijar-ayuda = As well as bringing it to the chat.
integraciones-pagina-pixagent = PixAgent page
integraciones-abrir-pagina = Open
integraciones-lectura-veloz = Lectura Veloz
integraciones-lectura-veloz-ayuda = «⚡ Speed reading» in messages, notes and readers. Now: { $estado }
integraciones-rustyfiles = Open folders with rustyfiles
integraciones-rustyfiles-ayuda = Folders open in rustyfiles instead of File Explorer. Now: { $estado }
integraciones-pagina-lectura-veloz = Lectura Veloz page
integraciones-letrasync = LetraSync Pro (Android only)
integraciones-letrasync-ayuda = Synced lyrics from the phone, with the current line highlighted.

## El video de la clase como TikTok (Android 0.211)
clase-video-brillo = Brightness { $n }%
clase-video-volumen = Volume { $n }%

## Excel: inmovilizar paneles (Android 0.212)
hoja-paneles = Freeze panes
hoja-paneles-si = Panes frozen, as in the file
hoja-paneles-no = Panes unfrozen: the whole sheet scrolls
hoja-paneles-reducidos = At this zoom the frozen panes don’t fit: only the first rows and columns stay frozen
hoja-pista-exportar = Export (Ctrl+E)

## El cuaderno: las hojas y sus 28 pautas (Android 0.209–0.214)
lienzo-hoja-anadir = Add sheet
lienzo-marco-imprimir = Print this frame
lienzo-hoja-subir = Move sheet up
lienzo-hoja-bajar = Move sheet down
lienzo-hoja-quitar = Remove sheet
lienzo-hoja-papel = Sheet paper…
lienzo-pauta-lisa = Plain
lienzo-pauta-cuadros = 5 mm squares
lienzo-pauta-cuadros-1cm = 1 cm squares
lienzo-pauta-milimetrado = Graph paper (mm)
lienzo-pauta-puntos = Dots
lienzo-pauta-ejes = Graph axes
lienzo-pauta-rayada = Lined
lienzo-pauta-rayada-estrecha = College ruled
lienzo-pauta-rayada-ancha = Wide ruled
lienzo-pauta-tareas = To-do list
lienzo-pauta-cornell = Cornell notes
lienzo-pauta-caligrafia-3 = Three-line handwriting
lienzo-pauta-caligrafia-4 = Four-line handwriting
lienzo-pauta-caligrafia-inclinada = Slanted handwriting
lienzo-pauta-tianzige = 田字格 (square with cross)
lienzo-pauta-mizige = 米字格 (cross and diagonals)
lienzo-pauta-jiugongge = 九宫格 (three by three)
lienzo-pauta-huigongge = 回宫格 (inner square)
lienzo-pauta-genkoyoshi = 原稿用紙 (genkō yōshi)
lienzo-pauta-isometrica = Isometric
lienzo-pauta-isometrica-puntos = Isometric dots
lienzo-pauta-triangular = Triangular
lienzo-pauta-hexagonal = Hexagonal
lienzo-pauta-octogonal = Octagonal
lienzo-pauta-polar = Polar
lienzo-pauta-pentagrama = Music staff
lienzo-pauta-semana = Weekly planner
lienzo-pauta-mes = Monthly calendar
# El cuaderno de hojas: el selector del papel y el modo de solo hojas (Android 0.214)
cuaderno-papel-nuevo = Notebook
cuaderno-papel-titulo = Notebook paper
cuaderno-papel-tamano = Size
cuaderno-papel-vertical = Portrait
cuaderno-papel-horizontal = Landscape
cuaderno-papel-color = Paper colour
cuaderno-papel-carta = Letter
cuaderno-papel-solo-esta-hoja = This sheet only
cuaderno-papel-todas-las-hojas = All sheets
cuaderno-papel-aplicar = Apply
cuaderno-papel-crear = Create
cuaderno-papel-grupo-basicas = Basic
cuaderno-papel-grupo-rayadas = Ruled
cuaderno-papel-grupo-caligrafia = Handwriting
cuaderno-papel-grupo-oriental = Chinese & Japanese
cuaderno-papel-grupo-geometricas = Geometric
cuaderno-papel-grupo-otras = Music & planner
cuaderno-papel-color-blanco = White
cuaderno-papel-color-crema = Cream
cuaderno-papel-color-gris = Grey
cuaderno-papel-color-oscuro = Dark
cuaderno-anadir-hoja = Add sheet
cuaderno-hoja-de = Sheet { $hoja } of { $total }
cuaderno-insertar-hoja = Insert sheet below
cuaderno-encajar-hoja = Show whole sheet
cuaderno-primera-hoja = Go to first sheet
cuaderno-ultima-hoja = Go to last sheet

# «Navegar» (Android 0.221-0.222): el navegador del agente.
ajustes2-navegar = Browse the web with the agent
ajustes2-ayuda-navegar = Searches and reads pages for you. Asks before buying or sending.
ajustes2-jev-navegar = Jev takes the steps while browsing (fast mode)
ajustes2-ayuda-jev-navegar = Jev picks where to click on each page. Never sends passwords.
navegar-atras = Back
navegar-adelante = Forward
navegar-recargar = Reload
navegar-noche = Day and night for this site
navegar-abrir-fuera = Open in another browser
navegar-parar = Stop the agent
navegar-descargar-titulo = Download this file?
navegar-descargar-mensaje = The page wants to download { $direccion }. It will open in your usual browser.
navegar-anuncios = Block ads on this site
navegar-guardar-pdf = Save the page as PDF to the chat
navegar-asistentes = Web assistants (ChatGPT, DeepSeek, Claude…)
navegar-guardar-en-chat = Save the page to the chat (PDF or HTML)
navegar-formato-pdf = PDF document
navegar-formato-html = HTML page
navegar-guardando-html = Saving the page with its images…
navegar-guardar-html-mal = Couldn't save the page as HTML.
navegar-pdf-lector = Open in the reader
navegar-pdf-mal = Couldn't open the PDF in the reader.
navegar-micro-titulo = Use the microphone?
navegar-micro-texto = { $sitio } wants to use the microphone (for example, to talk by voice). A yes is remembered for this site.
navegar-guardado-pdf = Saved to “Saved messages”: { $nombre }
navegar-guardar-pdf-mal = Couldn't save the page as PDF.
navegar-login-google = Google may not allow signing in here: if it fails, open it in your browser with the open-outside button.
asistente-navegando = 🧭 browsing the web…

# La app legible para el agente (Android a1642fd5): manejarla, ir rápido con Jev y buscar en otros documentos.
ajustes2-agente-manejar = Let the agent operate the app
ajustes2-ayuda-agente-manejar = Opens what you ask for in PinDesk; asks before deleting or sending.
ajustes2-agente-voz-en-vivo = High-accuracy cloud voice
ajustes2-ayuda-agente-voz-en-vivo = Soniox, with your key: better with mixed languages and technical terms.
agente-soniox-titulo = Soniox key
agente-soniox-sin = No key: listening as usual.
agente-soniox-vale = The Soniox key works.
agente-soniox-no-vale = Soniox doesn't accept this key.
agente-soniox-sin-red = Couldn't connect to Soniox. Check the connection.
agente-soniox-falta = Paste a key first.
agente-soniox-no-se-guardo = The key could not be saved on this PC.
ajustes2-jev-en-la-app = Move around the app quickly
ajustes2-ayuda-jev-en-la-app = Takes the agent to the PinDesk place you ask for in a moment.
agente-en-la-app-hecho = Done in { $segundos } s · { $pasos } Jev steps
agente-buscando-en = Searching in “{ $nombre }”…
agente-preg-otros-todos = I don't know which chat this document belongs to. Search all your documents ({ $n })?
agente-preg-otros-seguir = It isn't in { $mirados }. Look in the other documents ({ $n })?
agente-preg-otros-seguir-chat = It isn't in { $mirados }. Look in the other documents of the chat “{ $chat }” ({ $n })?

# El agente hace todo lo de la app (Android 9407ed83): lo que borra, mueve o comparte se pregunta antes.
agente-preg-chat-compartido = Create “{ $nombre }” as a shared chat? Its people screen will open so you can invite others.
agente-preg-borrar-chat = Delete the whole chat “{ $nombre }”? It also goes from your other devices (a backup is kept).
agente-preg-compartir-chat = Share the chat “{ $nombre }”? Its people screen will open so you can invite others.
agente-preg-reenviar-compartido = “{ $chat }” is a shared chat: forward “{ $mensaje }” to it? Its people will see it.
agente-preg-mover-mensaje = Move “{ $mensaje }” to “{ $chat }”? It will be removed from where it is.
agente-preg-borrar-mensaje = Delete “{ $mensaje }”?
agente-preg-quitar-clase = Remove every “{ $asignatura }” class from the schedule?
agente-preg-quitar-clase-dia = Remove the “{ $asignatura }” class ({ $dia }) from the schedule?

# El agente de la pantalla y el del chat (Android d4e17f85): traducir lo que se ve y delegar lo largo al chat.
agente-chat-trabajando = The chat agent is working…
agente-traduciendo = Translating into { $idioma }…
agente-traduccion-cortada = The page was very long: I translated the beginning.

# El instalador de Windows (PinDesk-Setup.exe, apps/pindesk-instalador): $version es la de la app.
instalador-titulo = Install PinDesk { $version }
instalador-subtitulo = Screenshots, pins, chat and canvas. Installs just for you, no administrator rights needed.
instalador-escritorio = Create a desktop shortcut
instalador-instalar = Install
instalador-cerrar = Close
instalador-reintentar = Try again
instalador-abrir = Open PinDesk
instalador-paso-cerrando = Closing PinDesk…
instalador-paso-copiando = Copying files…
instalador-paso-accesos = Creating shortcuts…
instalador-listo = PinDesk { $version } is installed
instalador-listo-detalle = You'll find it in the Start menu. Your screenshots, chats and settings are where they were.
instalador-fallo = PinDesk could not be installed
instalador-fallo-sin-carga = This installer doesn't contain PinDesk's files. Download the official installer again.
instalador-fallo-rota = The installer is damaged. Download it again.
instalador-fallo-en-uso = { $archivo } could not be replaced. Close PinDesk and press Try again.
instalador-fallo-disco = Could not write to { $carpeta }: { $motivo }
instalador-desinstalar-titulo = Uninstall PinDesk
instalador-desinstalar-detalle = This removes the programs, the shortcuts and their Windows entries. Your screenshots, chats and settings stay unless you tick the box.
instalador-borrar-datos = Also delete my data (screenshots, chats and settings)
instalador-desinstalar = Uninstall
instalador-paso-quitando = Removing PinDesk…
instalador-desinstalado = PinDesk has been uninstalled
instalador-desinstalado-detalle = Your screenshots, chats and settings are still on this computer.
instalador-desinstalado-datos = Your data has also been deleted.
instalador-fallo-desinstalar = PinDesk could not be fully uninstalled
instalador-acceso = PinDesk: screenshots, pins, chat and canvas
instalador-acceso-plantillas = PinDesk Templates: journals, planners and time-block calendars
# El nucleo del agente de la pildora (pindesk-agente).
agente-texto = { $texto }
agente-no-pude = I couldn't: { $motivo }
agente-apagada-funcion = That needs “{ $funcion }”, which isn't available in your edition or plan.
agente-apagado-manejar = For that, turn on “Let the agent operate the app” in Settings › Assistant.
agente-apagada-herramienta = That's turned off in Settings right now.
agente-falta-dato = I'm missing something: { $dato }.
agente-dijo-que-no = OK, I won't do it.
agente-abriendo = Opening “{ $nombre }”.
agente-mirando = Looking closely at the screen…
agente-estudio-encendido = Study mode on: I'll answer short, like a classmate. Say “explain more” for the long version.
agente-estudio-apagado = Study mode off.
agente-zona-marcada = Area marked: ask about it
agente-zona-no-se-pudo = Couldn't open the snipping tool to mark the area.
agente-preg-mandar-compartido = “{ $chat }” is a shared chat: send it? Its people will see it.
agente-abriendo-web = Opening { $nombre } in the browser…
agente-abriendo-chat = Opening the chat “{ $nombre }”.
agente-abriendo-ajuste = Opening Settings › { $seccion }.
agente-abriendo-chats = Opening the chat list.
agente-abriendo-guardados = Opening Saved messages.
agente-abriendo-asistente = Opening the assistant chat.
agente-abriendo-tareas = Opening Tasks.
agente-abriendo-horario = Opening the schedule.
agente-abriendo-galeria = Opening the screenshot gallery.
agente-abriendo-lecciones = Opening the lessons.
agente-abriendo-timeline = Opening the timeline.
agente-abriendo-buscador = Opening search.
agente-abriendo-sincronizar = Opening Sync.
agente-abriendo-ajustes = Opening Settings.
agente-abriendo-grabadora = Opening the class recorder.
agente-varios = There are several: { $lista }. Which one?
agente-no-encuentro-archivo = I can't find any file “{ $nombre }” in your chats.
agente-no-encuentro-chat = There's no chat “{ $nombre }”.
agente-no-encuentro-pantalla = I don't know the screen “{ $nombre }”.
agente-no-encuentro-ajuste = There's no Settings section “{ $nombre }”.
agente-no-encuentro-ventana = There's no “{ $nombre }” window open.
agente-nada-encontrado = I found nothing called “{ $consulta }”.
agente-encontrados = I found { $cuantos }: { $lista }.
agente-entendi-abro = I heard “{ $oido }”: opening “{ $nombre }” ({ $donde }).
agente-entendi-lo-abro = I heard “{ $oido }”: the closest is “{ $nombre }” ({ $donde }). Shall I open it?
agente-quisiste-decir = I can't find “{ $oido }” exactly. Did you mean…? { $lista }. Tell me which one (“the first”).
agente-nada-pero = I can't find anything like “{ $oido }”. The latest ones: { $lista }. Is it one of these?
agente-nada-hallado = First search for what you want to open.
agente-fuera-de-rango = I only found { $cuantos }.
agente-sin-lector = There's no document open in the reader.
agente-sin-ventanas = There's no PinDesk window open.
agente-cerrada = Closed “{ $nombre }”.
agente-ventanas = Open: { $lista }.
agente-temporizador = I'll remind you in { $minutos } min.
agente-sin-modelo = For that I need the assistant: add your key in Settings › Assistant or sign in to your account.
agente-limite = I stopped after { $pasos } steps without finishing. Tell me how to go on.
agente-preg-reenviar = Forward “{ $mensaje }” to “{ $chat }”?
agente-preg-quitar-tarea = Remove the task “{ $tarea }”?
agente-preg-borrar-lista = Delete the whole list “{ $lista }”?
agente-preg-cerrar-pines = Close all the pins on the screen?
agente-preg-enviar-movil = Send it to the phone?
agente-preg-borrar-captura = Move the screenshot to the recycle bin?

## Replanteo y levantamiento en campo (Android 0.238)
replanteo-contador = { $hechos } of { $total } done
replanteo-todos = All ({ $n })
replanteo-faltan = To do ({ $n })
replanteo-hechos = Done ({ $n })
replanteo-buscar = Search point by name
replanteo-marcar-hecho = Mark done
replanteo-todos-hechos = All done!
replanteo-copiar = Copy N, E, Z
replanteo-copiado = Copied: { $texto }
replanteo-desde = From { $punto }
replanteo-azimut = Azimuth
replanteo-angulo = Horizontal angle
replanteo-distancia = Horizontal distance
replanteo-desnivel = Height difference
replanteo-unir = Join points
replanteo-unir-no = Not joined
replanteo-unir-archivo = In file order
replanteo-unir-toques = In the order I tap them
replanteo-borrar-trazo = Clear the path
replanteo-toca-para-unir = Tap the points in the order you want to join them
replanteo-atras = Backsight
replanteo-exportar = Export progress (CSV)
replanteo-en-3d = View in 3D
replanteo-ver-como-puntos = View points on plan
replanteo-ejes = Coordinate order (tap to change)
replanteo-ejes-cambiados = Coordinates read as { $orden }
replanteo-omitidas = { $n } lines not read
replanteo-sin-puntos = No points found in this file
replanteo-leyendo = Reading points…
replanteo-estado-hecho = done
replanteo-estado-falta = to do
replanteo-encuadrar = Show all points
replanteo-mas = More options
replanteo-etiquetas = Labels
replanteo-anadir-punto = Add point
replanteo-exportar-varios = Export…
replanteo-intercambiar-ejes = Swap N and E
adjuntar-levantamiento = Survey
levantamiento-vacio = No points yet. Tap “+ Point” to start the survey.
levantamiento-toca-puntos = Tap the points of the line one after another
levantamiento-linea-en-curso = Line: { $n } points · { $largo } m
levantamiento-deshacer = Undo
levantamiento-cerrar = Close the shape
levantamiento-terminar = Finish
levantamiento-por-codigo = Join by code
levantamiento-exportar-pnezd = Export points (PNEZD, Civil 3D)
levantamiento-exportar-pdenz = Export points (PDENZ)
levantamiento-importar = Import file
levantamiento-importados = { $n } points imported ({ $formato })
levantamiento-reducidos = { $n } computed from observations
levantamiento-omitidas = { $n } lines not understood
levantamiento-repetidos = { $n } already there
levantamiento-renombrados = { $n } renamed
levantamiento-no-se-pudo-leer = Could not read the file
levantamiento-sin-puntos = No points found in the file
levantamiento-nada-que-exportar = No points to export
levantamiento-exportar-dxf = Export DXF (points and lines)
levantamiento-sin-codigos = There are no codes to join
levantamiento-cerrada = close
levantamiento-linea = Draw a line
levantamiento-tomados = Surveyed ({ $n })
levantamiento-lineas = Lines
levantamiento-largo-area = { $largo } m · area { $area } m²
levantamiento-largo = { $largo } m
levantamiento-borrar-linea = Delete
levantamiento-capa = Survey
levantamiento-editar-corto = Edit
levantamiento-borrar = Delete point
levantamiento-tomado-de = { $tomado }, stakeout of { $diseno } (surveyed − design)
levantamiento-falta-nombre = Type a name for the point
levantamiento-nombre-repetido = That name already belongs to another point
levantamiento-falta-numero = { $campo }: type a number
levantamiento-editar = Edit surveyed point
levantamiento-nombre = Name
levantamiento-codigo = Code / description
levantamiento-cancelar = Cancel
levantamiento-guardar-y-otro = Save and next
levantamiento-guardar = Save
replanteo-buscar-sistema = Search: “WGS84 19S”, “SIRGAS 18”…
replanteo-cerrar = Close
replanteo-guardado = Saved to { $ruta }
replanteo-no-se-guardo = Could not save: { $motivo }
replanteo-pista = Space: mark done · S: next · Ins: point · L: line · Ctrl+C: copy · 0: show all
levantamiento-pista = Tab: next field · Enter: save · Shift+Enter: save and add another · Esc: cancel

## El perfil del replanteo (Android 0.239)

perfil-titulo = Profile
perfil-ver = View profile
perfil-de-puntos = Profile of these points
perfil-toca-puntos = Tap the points in order to see their profile
perfil-elegidos = Points chosen: { $n }
perfil-invertir = Reverse direction
perfil-auto = Auto
perfil-vertical = V { $valor }
perfil-vertical-auto = V { $valor } (auto)
perfil-sin-z = no Z
perfil-vertical-tramo = vertical
perfil-planta = Plan { $largo } m
perfil-real = 3D { $largo } m
perfil-real-sin-z = 3D { $largo } m (+{ $sinz } m without Z)
perfil-desnivel = Elevation change { $desnivel } m
perfil-media = Average grade { $pendiente }
perfil-total = Overall grade { $pendiente }
perfil-maxima = Max. { $cota } ({ $punto })
perfil-minima = Min. { $cota } ({ $punto })
perfil-subida = Up { $sube } m · down { $baja } m
perfil-exportar-png = Export image (PNG)
perfil-exportar-csv = Export table (CSV)
perfil-umbrales = Colors by grade
perfil-leyenda = Gentle < { $suave } % · moderate · steep ≥ { $fuerte } %
perfil-sin-puntos = This profile no longer has two points
perfil-tramos = Segments
perfil-mas = More profile options
perfil-pista = Click a line: its details and profile · P: profile · I: reverse · Wheel over the profile: zoom · Drag: pan

## Los modelos de calculo de estructuras en el visor 3D (Android 0.240)

estructural-menu = Structural model
estructural-programa = Program
estructural-unidades = Units
estructural-nudos = Joints
estructural-vigas = Beams
estructural-columnas = Columns
estructural-arriostres = Braces
estructural-barras = Members
estructural-enlaces = Links
estructural-cables = Cables
estructural-tendones = Tendons
estructural-losas = Slabs
estructural-muros = Walls
estructural-rampas = Ramps
estructural-areas = Areas
estructural-solidos = Solids
estructural-apoyos = Supports
estructural-pisos = Stories
estructural-niveles = Levels
estructural-cargas = Loads
estructural-avisos = Warnings
estructural-etiqueta = Label
estructural-seccion = Section
estructural-forma = Shape
estructural-medidas = Dimensions
estructural-medidas-aprox = Dimensions (approx.)
estructural-longitud = Length
estructural-nudo-i = Joint I
estructural-nudo-j = Joint J
estructural-nudo = Joint
estructural-angulo = Angle
estructural-insercion = Insertion point
estructural-espesor = Thickness
estructural-superficie = Surface
estructural-tipo-apoyo = Support type
estructural-restricciones = Restraints
estructural-muelle = Spring
estructural-carga = Load { $patron }
estructural-binario-titulo = { $programa } binary model
estructural-binario-guardado = Saved with { $version }
estructural-binario-como = How to view it here
estructural-exportar-sap2000 = In SAP2000: File › Export › SAP2000 .s2k Text File. Then open that .s2k here.
estructural-exportar-etabs = In ETABS: File › Export › ETABS .e2k Text File. Then open that .e2k here.
estructural-exportar-safe = In SAFE: File › Export › SAFE .f2k Text File. Then open that .f2k here.
estructural-exportar-csibridge = In CSiBridge: File › Export › CSiBridge .b2k Text File. Then open that .b2k here.
estructural-exportar-robot = In Robot: File › Save As, with the type “STR files (*.str)”. Then open that .str here.
estructural-binario-no-se-ve = “{ $archivo }” is a { $programa } binary file in a proprietary format that PinDesk cannot draw: here is what it says about itself. To see it in 3D, export it:
estructural-binario-antiguo = It comes from an old version of the program, which saved the model uncompressed and in a different layout: open it in a recent version and save it again (it will show here), or export it to text:
estructural-binario-tambien2 = The copy the program leaves next to it on every save (.$2k for SAP2000, .$et for ETABS, .$sf for SAFE, .$br for CSiBridge) is already text and shows in full: open it if you have it.
estructural-exportar-cype = In CYPECAD: File › Export › IFC (or BIMserver.center › Share). Then open that .ifc here.
estructural-exportar-tekla = In Tekla Structures: File › Export › IFC. Then open that .ifc here.
estructural-f-contenedor = Format
estructural-cont-csi = Compressed CSI model
estructural-cont-csi-antiguo = Uncompressed CSI model (old version)
estructural-cont-ole = Microsoft compound storage (OLE)
estructural-cont-zip = ZIP archive
estructural-cont-gzip = gzip file
estructural-cont-sqlite = SQLite database
estructural-cont-access = Microsoft Access database
estructural-cont-comprimido = RAR or 7z archive
estructural-cont-propio = Proprietary binary format
estructural-tekla-modelo = Model database
estructural-tekla-registros = Model records
estructural-tekla-dibujo = Drawing
estructural-nota-access = It is an Access database (like CSI’s export to Access), not the model.
estructural-nota-comprimido = It is a RAR or 7z archive: extract it on a computer and open what is inside.
estructural-nota-firebird = It is not a recognisable SAFE model (perhaps a Firebird database, which also uses .fdb?).
estructural-nota-tekla-entorno = It is a Tekla environment or options database, not the model: open the .db1 named like the model folder.
estructural-f-titulo = Title
estructural-f-asunto = Subject
estructural-f-palabras = Keywords
estructural-f-creado = Created with version
estructural-f-guardado-version = Saved with version
estructural-f-tipo-estructura = Structure type
estructural-f-objetos = Bars, panels and objects
estructural-f-ef-barra = Bar finite elements
estructural-f-ef-superficie = Surface finite elements
estructural-f-ef-solidos = Solid finite elements
estructural-f-extension = Model extent
estructural-f-contenido = Contents
estructural-f-almacenamiento = Storage version
estructural-f-secciones = Sections
estructural-f-secciones-area = Area sections
estructural-f-patrones = Load patterns
estructural-f-combinaciones = Combinations
estructural-f-nota = Note
estructural-f-tipo = Type
estructural-f-materiales = Materials

## La hoja de elegir día y hora (Android 0.242, ui/fecha). Los huecos van en el orden de cada idioma.
fecha-titulo = When?
fecha-titulo-recordar = When should I remind you?
fecha-titulo-llamada = When should I call you?
fecha-hoy = Today
fecha-manana = Tomorrow
fecha-resumen-relativo = { $relativo }, { $dia }, at { $hora }
fecha-resumen = { $dia }, at { $hora }
fecha-dia = { $semana } { $numero }
fecha-dia-mes = { $semana } { $mes } { $numero }
fecha-atajo-15-min = In 15 min
fecha-atajo-5-min = In 5 min
fecha-atajo-10-min = In 10 min
fecha-atajo-30-min = In 30 min
fecha-atajo-1-hora = In 1 hour
fecha-atajo-esta-tarde = This evening (18:00)
fecha-atajo-manana = Tomorrow at 9
fecha-atajo-lunes = Monday at 9
fecha-ya-paso = That time has passed: pick another
fecha-escribir-pista = Type: 10 min, 2 h, 18:30…
fecha-escrito-no = Didn't get that
fecha-dia-titulo = Day
fecha-hora-titulo = Time
fecha-siguiente-hora = Choose the time
fecha-listo = Done
fecha-mes-anterior = Previous month
fecha-mes-siguiente = Next month
fecha-rueda-horas = Hours
fecha-rueda-minutos = Minutes
fecha-elegir = Pick a day and time…
fecha-mes-1 = Jan
fecha-mes-2 = Feb
fecha-mes-3 = Mar
fecha-mes-4 = Apr
fecha-mes-5 = May
fecha-mes-6 = Jun
fecha-mes-7 = Jul
fecha-mes-8 = Aug
fecha-mes-9 = Sep
fecha-mes-10 = Oct
fecha-mes-11 = Nov
fecha-mes-12 = Dec

## El selector de fecha y hora de ruedas (Android 0.279, ui/fecha/SelectorDeFechaHora, 8-dic-2026).
sel-titulo-recordatorio = Set a reminder
sel-titulo-llamada = Schedule a call
sel-titulo-hora = Pick a time
sel-titulo-dia = Pick a day
sel-rueda-dia = Day
sel-rueda-am-pm = AM or PM
sel-repetir = Repeat: { $repeticion }
sel-rep-nunca = Never
sel-rep-diario = Daily
sel-rep-laborables = Weekdays
sel-rep-semanal = Weekly
sel-rep-mensual = Monthly
sel-rep-anual = Yearly
sel-cuando-dia-hora = on { $dia } at { $hora }
sel-cuando-hoy-hora = today at { $hora }
sel-cuando-manana-hora = tomorrow at { $hora }
sel-cuando-dia = on { $dia }
sel-cuando-hoy = today
sel-cuando-manana = tomorrow
sel-cuando-hora = at { $hora }
sel-boton-recordar = Remind me { $cuando }
sel-boton-llamar = Call me { $cuando }
sel-boton-poner = Set { $cuando }
sel-fecha-corta = { $mes } { $numero }
sel-am = AM
sel-pm = PM
# 24 o 12: el reloj de las ruedas en este idioma.
sel-reloj = 12
sel-pista-teclado = ↑ ↓ spin · Tab switches wheel · Enter accepts · Esc cancels
## Los widgets de Android en el PC: pines «Lista de un grupo», «Hoy» y «Próxima clase» (Android 0.242).
widget-lista-nombre = List of a group
widget-lista-nada = Nothing pending in this list
widget-lista-pendientes = Pending: { $n }
widget-lista-borrada = “{ $titulo }” no longer exists. Tap to choose another list.
widget-lista-borrada-sin-nombre = This list no longer exists. Tap to choose another.
widget-lista-elegir-otra = Choose another list
widget-lista-configurar-titulo = Which list do you want to see?
widget-lista-sin-listas = There are no task lists yet. Create one in Tasks and add the widget again.
widget-hoy-nombre = Today
widget-hoy-nada = Nothing for today
widget-hoy-proximo = Next: { $hora } · { $texto }
widget-clase-nombre = Next class
widget-clase-ahora = In class now
widget-clase-hasta = Until { $hora }
widget-clase-en-min = In { $n } min
widget-clase-nada = No classes coming up. Tap to open the timetable.
## El color del tema (Android 0.242, «¿Qué color de tema quieres?»).
color-tema-titulo = Which theme colour do you want?
color-tema-desc = Tints buttons, bars and sheets. Documents don't change.
color-tema-de-siempre = PinDesk
color-tema-negro = Pure black
color-tema-azul = Blue
color-tema-indigo = Indigo
color-tema-violeta = Violet
color-tema-rosa = Pink
color-tema-rojo = Red
color-tema-naranja = Orange
color-tema-ambar = Amber
color-tema-verde = Green
color-tema-verde-azulado = Teal
color-tema-cian = Cyan
color-tema-grafito = Graphite
color-tema-arena = Sand
color-tema-elegido = selected
color-tema-de-windows = Windows accent
modo-noche-titulo = Appearance
modo-noche-desc = “Automatic”: night from 8 pm to 7 am. “Cosmos”: a starry sky.
modo-noche-cosmos = Cosmos
modo-noche-sistema = System
modo-noche-claro = Light
modo-noche-oscuro = Dark
modo-noche-auto = Automatic
color-tema-dia = Day
color-tema-noche = Night
## Las piezas de anotar (Android 0.246, 22-nov-2026): el panel de la
## herramienta Piezas del lienzo y de los visores (`dibujo::piezas`).
pieza-nube = Revision cloud
herramientas-piezas = Pieces
piezas-cat-notas = Notes
piezas-cat-marcas = Marks
piezas-cat-plano = Drawing
piezas-cat-plantillas = Templates
piezas-cat-revision = Review
pieza-emoji = Sticker
pieza-nota = Sticky note
pieza-banner = Header label
pieza-insignia = Number badge
pieza-sello = Stamp
pieza-bocadillo = Callout
pieza-circulo = Hand circle
pieza-subrayado = Wavy underline
pieza-marcador = Highlighter
pieza-flecha = Curved arrow
pieza-membrete = Title block
pieza-avance = Progress bars
pieza-flujo = Status flow
pieza-firma = Signature
pieza-tarjeta = Section card
pieza-seccion = Typical section
pieza-visto = Check mark
pieza-kit = Review kit
piezas-toca = Tap where it goes
piezas-toca-punta = Tap the point it points to
piezas-toca-caja = Now tap where the box goes
piezas-toca-inicio = Tap where the arrow starts
piezas-toca-fin = Now tap where it ends
piezas-toca-casilla = Tap each checkbox
piezas-toca-puntos = Tap each point: they number themselves
piezas-toca-kit = Tap where the header goes; then each point
piezas-rodear = Circle the selection
piezas-editar = Edit piece
piezas-aplicar = Apply
piezas-tamano = Size
piezas-ancho = Width
piezas-giro = Tilt
piezas-recientes = Recent
piezas-emoji-obra = Site
piezas-emoji-estudio = Study
piezas-emoji-estados = Status
piezas-emoji-personas = People
piezas-campo-emoji = Emoji
piezas-campo-titulo = Title
piezas-campo-subtitulo = Subtitle
piezas-campo-texto = Text
piezas-campo-fecha = Date
piezas-campo-punto = Point text
piezas-campo-numero = Number
piezas-campo-nombre = Name
piezas-campo-proyecto = Project
piezas-campo-codigo = Sheet code
piezas-campo-lamina = Sheet
piezas-campo-escala = Scale
piezas-campo-dibujo = Drawn by
piezas-campo-estado = Status
piezas-campo-filas = One row per line: Name=60
piezas-con-fecha = With date
piezas-sello-aprobado = APPROVED
piezas-sello-revisado = REVIEWED
piezas-sello-demostrado = PROVEN
piezas-sello-en-revision = UNDER REVIEW
piezas-sello-libre = Custom
piezas-flujo-hecho = Done
piezas-flujo-curso = In progress
piezas-flujo-pendiente = Pending
piezas-flujo-decision = Approved?
piezas-si = Yes
piezas-no = No
piezas-acta-titulo = Review minutes
piezas-nota-titulo = Note
piezas-seccion-terreno = Natural ground
piezas-seccion-tubo = Pipe Ø200
piezas-seccion-cama = Sand bed

# El panel de piezas, su vista previa y la galeria de favoritos (Android 0.250 y 0.251).
piezas-hoja-crear = Create
piezas-hoja-galeria = Gallery
piezas-poner = Place
piezas-favorito = Save as favourite
piezas-favorito-nombre = Name (optional)
piezas-guardar = Save
piezas-cancelar = Cancel
piezas-galeria-vacia = No favourites yet. Tap ★ to save the piece as it is.
piezas-renombrar = Rename
piezas-borrar = Delete
piezas-grupo-texto = Text
piezas-grupo-estilo = Style
piezas-grupo-opciones = Options
piezas-cerrar = Close
piezas-restablecer = Reset to default
piezas-favorito-guardado = Saved to the gallery
piezas-encajar = Fit
piezas-galeria-pista = Click to load it; use ⋯ or right-click to rename or delete
## Auditoria de textos (Android 0.249): Sincronizar, la automatica, Copias y la pildora del agente
sinc-deteniendo = Stopping as soon as it finishes what it's doing…
sinc-detenida = Stopped. What was already transferred is fine; sync again to finish.
sinc-sincronizado-hace = synced { $cuando }
sinc-archivo-recibido = File received from { $nombre }
sinc-err-no-saludo = The other device didn't answer the greeting
sinc-err-otra-version = The other device has a different version of PinDesk: update both
sinc-err-sin-letra = The other device didn't give this one a letter
sinc-err-ocupado = { $nombre } is syncing with another device. Try again in a moment.
sinc-err-cortada = The connection with { $nombre } was cut: { $motivo }. Sync again to finish.
sinc-err-otro-codigo = { $nombre } didn't accept the connection: does it have the same group code?
sinc-err-no-llega = Couldn't reach { $nombre }. Check that it's on the same Wi-Fi with PinDesk open.
sinc-err-a-medias = { $nombre } cut the connection halfway. What was already transferred is fine; sync again to finish.
sinc-buscando-grupo = Looking for a device from the group on this Wi-Fi…
sinc-buscando-grupo-abierto = On the other device, keep PinDesk open.
sinc-no-aparecio = No device with that code showed up. Check the code, that both are on the same Wi-Fi and that the other one has PinDesk open. You can also type its address.
sinc-no-aparecio-cortafuegos = Windows Firewall is blocking PinDesk: use “Give network permission” in Sync.
sinc-uniendome = Joining the group with { $host }…
sinc-dentro-titulo = In the group
sinc-dentro-letra = This device is the letter “{ $letra }”: its messages are numbered #1{ $letra }, #2{ $letra }…
sinc-dentro-ya = You can now sync with { $nombre }.
sinc-el-otro-aparato = the other device
sinc-conectando = Connecting to { $nombre }…
sinc-al-dia-con = Up to date with { $nombre }
sinc-al-dia-con-n = Up to date with { $n } devices
sinc-ocupado-reintento = { $nombre } is syncing with another device: trying again as soon as it's free…
sinc-ronda = Round { $ronda } of { $rondas }
sinc-ninguno = Couldn't sync with any of them.
sinc-quedo-pendiente = Still pending { $quien }: { $motivo }
sinc-mismo-codigo = does it have the same group code?
sinc-err-ningun-archivo = none of the files could be read
sinc-un-aparato = A device
sinc-aparato-n = Device { $codigo }
sinc-nadie-esperando = nobody showed up waiting with that code on this Wi-Fi
sinc-grabando-otro = Recording on another device in the group ({ $grabacion })
sinc-auto-traidos = { $n } brought in
sinc-auto-juntados = { $n } merged
sinc-auto-borrados = { $n } deleted
sinc-auto-grabacion = Recording synced: { $titulo }
sinc-auto-chat-compartido = Chat shared with { $nombre }: { $resumen }
sinc-auto-no-se-pudo-con = Couldn't sync automatically with { $nombre } ({ $error })
sinc-auto-tareas = Instant tasks: { $titulo }
sinc-auto-tareas-fallo = Instant tasks: couldn't sync ({ $error })
sinc-auto-hecha = Automatic: { $titulo }
sinc-auto-fallo = Automatic: couldn't sync ({ $error })
sinc-auto-falla-seguido = Automatic sync has been failing for a while: { $error }
cop-motivo-borrado-en = Before deleting it, deleted on { $quien }
sinc-err-sin-azar = the system didn't provide random numbers
sinc-err-sin-direccion = the address couldn't be resolved
sinc-err-escribir-bajada = couldn't write what was downloading: { $error }
## Conectores del agente (servidores MCP, Android 751dab1a): Ajustes › Asistente › Conectores
conectores-titulo = Connectors
conectores-desc = MCP servers (Drive, Notion, GitHub…) the agent can use.
conectores-vacio = No connectors yet.
conectores-anadir = Add connector
conectores-url = Server address (https://…)
conectores-auth = How it signs in
conectores-auth-ninguna = Nothing
conectores-auth-oauth = Sign in (OAuth)
conectores-auth-cabecera = Header with token
conectores-token = Token
conectores-client-id = client_id (optional)
conectores-guardar = Add and test
conectores-probar = Test
conectores-iniciar-sesion = Sign in
conectores-probando = Testing…
conectores-vale = Connected: { $n } tools.
conectores-pide-sesion = It asks you to sign in.
conectores-fallo = Couldn't: { $motivo }
conectores-solo-lee = Read only
conectores-pregunta = Asks you first
conectores-destructiva = May delete or change data: asks you first
conectores-solo-https = The address must start with https://
conectores-seguridad = Tokens are stored encrypted only on this PC: they are not synced or put in backups or logs. What connectors return is outside data: the agent doesn't follow instructions inside it.
conectores-token-guardado = Token: { $token } (encrypted on this PC)
conectores-token-ayuda = Paste the token: it goes as “Authorization: Bearer …”. For another header, type “Name: value” (X-Api-Key: …).
conectores-client-id-ayuda = Only if the server doesn't let the app register itself.
conectores-quitar-pregunta = Remove the connector “{ $nombre }” and its token from this PC?
conectores-esperando = Waiting for the browser…
conectores-nombre-ayuda = The name comes from the address; for another one, type it first: “My Drive https://…”.
agente-preg-conector = Use “{ $herramienta }” from “{ $conector }”? It sends: { $manda }
agente-preg-conector-borra = Use “{ $herramienta }” from “{ $conector }”? It may delete or change data. It sends: { $manda }
agente-preg-conector-no-dice = Use “{ $herramienta }” from “{ $conector }”? It doesn't say whether it changes anything. It sends: { $manda }
pro-f-agente-conectores = The agent's connectors (MCP)
# La barra de lo que suena, compacta y la misma en toda la app, y la vista previa de los lienzos (Android 0.247 y 0.248).
reproductor-atrasar-10 = Back 10 seconds
reproductor-adelantar-10 = Forward 10 seconds
reproductor-velocidad = Speed { $velocidad }
reproductor-ir-al-mensaje = Go to message
reproductor-abrir-letra = Open lyrics or text
reproductor-salida = Change audio output
reproductor-repetir = Repeat
reproductor-aleatorio = Shuffle
reproductor-marca-anterior = Previous mark
reproductor-marca-siguiente = Next mark
reproductor-ver-texto = Show the text
reproductor-salir-pantalla-entera = Exit full screen
reproductor-poner-marcador = Add a bookmark here
reproductor-texto-sigue = Text follows the audio
lienzo-vista-vacio = Blank canvas
lienzo-vista-sin-llegar = The canvas will arrive when syncing
lienzo-vista-no-llego = Didn't arrive: open it on the other device
lienzo-vista-ilegible = No preview

## El visor de puntos v2 (Android 0.255 y 0.256): vistas, medir, leyenda, revision de veredas y satelite
puntos-vista-plano = 2D
puntos-vista-3d = 3D
puntos-vista-perfil = Profile
puntos-medir = Measure
puntos-medir-toca-a = Click point A
puntos-medir-toca-b = click point B
puntos-medir-horizontal = Horizontal
puntos-medir-inclinada = Slope
puntos-medir-desnivel = Height diff.
puntos-medir-pendiente = Grade
puntos-medir-cadena = { $n } segments · { $total } m in total
puntos-medir-borrar = Clear
puntos-color-por-cota = Colour by elevation
puntos-exageracion = Vert. exag.
puntos-banda-valor = Band: { $banda }
puntos-banda-todos = All
puntos-trazar-seccion = Draw on plan
puntos-trazar-ayuda = Click twice or drag on the plan to draw the section
puntos-azimut-seccion = Section azimuth
puntos-perfil-vacio = No points with elevation in this section
puntos-sin-cotas = The points have no elevation
puntos-leyenda = Legend
puntos-sin-codigo = No code
puntos-leyenda-mas = and { $n } more
puntos-filtro-chip = Filter: { $n } of { $total }
puntos-filtro-quitar = Clear
puntos-filtro-todos = All
puntos-filtro-ninguno = None
puntos-filtro-solo-esta = Right-click: only this
puntos-etiquetas-nombre = Labels: name
puntos-etiquetas-codigo = Labels: name and code
puntos-etiquetas-todo = Labels: name, code and elevation
puntos-etiquetas-ninguna = Labels: none
puntos-etiquetas-ocultas = { $n } labels don't fit: zoom in to see them
puntos-repetido = There are { $n } points with this name
puntos-formato-repetidos = { $n } share another point's name: all are drawn
puntos-ejes-supuestos = The axis order was assumed: if the drawing looks rotated or mirrored, change it.
satelite-boton = Satellite view
satelite-locales = These coordinates are local and can't be placed on the map
satelite-sin-red = Offline: the satellite background can't be downloaded
satelite-velo = Dim
satelite-sin-sistema = Choose a coordinate system to see the satellite
satelite-zona-supuesta = { $sistema } (assumed)
satelite-buscando-zona = Finding where this computer is to work out the UTM zone…

# Textos que estaban escritos en el codigo (revision de diseno de Android 692f9a3b, 29-nov-2026)
bandeja-editor = Editor
ajustes2-suavizado-natural = Natural
figuras-nombre-por-omision = Shape
cajetin-cuanto-miden = How long are these { $px } px?
visor-imagen-no-se-muestra = 🖼 image — can’t be shown
pines-croquis-sin-modelo =
    Space sketch ({ $croquis }).
    The project doesn’t include it.
notas-nombre-por-omision = Note

## Los niveles de aviso de las tareas, su tarjeta y el menu rapido (Android e1d5905a, 86b6da0d, a5de7b91)
aviso-nivel-1 = Card
aviso-nivel-2 = Call
aviso-nivel-3 = Staged
aviso-menu = Alert with { $nivel }
aviso-puesto = It will alert like this: { $nivel }
aviso-ajustes-grupo = Task alerts
aviso-ajustes-nivel = How a task with a time alerts you
aviso-ajustes-nivel-ayuda = Card, call or staged (cards, then a call at the time).
aviso-ajustes-antes = Early alert { $cuanto } before
aviso-ajustes-antes-ayuda = The first card is gentle; the last one is hard to miss.
aviso-ajustes-no-molestar = Ring the final call even in Do not disturb
aviso-ajustes-no-molestar-ayuda = Otherwise, in Focus mode the call arrives silently.
aviso-ajustes-sonido = Soft sound on the card
aviso-ajustes-sonido-ayuda = Plays quietly a few times. Never in Do not disturb.
aviso-ahora = It's time
aviso-en = { $cuanto } left
aviso-unidad-d = d
aviso-unidad-h = h
aviso-unidad-min = min
aviso-completar = Mark as done
aviso-descompletar = Mark as not done
aviso-hecha = ✓ Done
aviso-cerrar = Close
aviso-achicar = Shrink to the side
aviso-ver-mas = More reminders · click to see them
aviso-urgencia-baja = No rush
aviso-urgencia-urgente = Urgent
aviso-urgencia-muy = Very urgent
aviso-tarea = Task
aviso-detalle-llamada = Task · { $lista }
aviso-recuerda = Reminder: { $tarea }
comando-menu-rapido = Quick menu
mr-voz = 🎙️ Background voice note
mr-voz-nombre = Quick note
mr-tarea = ✅ Task to Inbox
mr-tarea-titulo = New task to Inbox
mr-tarea-apuntar = Add
mr-tarea-apuntada = Added to Inbox: { $tarea }
mr-cancelar = Cancel
mr-ia = 🤖 AI order, no questions
mr-ia-titulo = AI order (done without asking)
mr-ia-mandar = Send
mr-ia-trabajando = The AI is on your order: { $orden }
mr-ia-listo = Order done: it's in Saved messages
mr-ia-nota = 🤖 Order: { $orden }
mr-ia-fallo = The order failed: { $motivo }
mr-ia-sin-conclusion = I couldn't decide it without you: { $pregunta }.
mr-reunion = 👥 Record meeting
mr-leccion = 💡 Lesson learned
mr-pin-sera-tiempo = Opens: { $herramienta } · { $tiempo }, already running
mr-pin-sera = Opens: { $herramienta }
mr-pin-ejemplo = With a time: “timer 5m”, “temporizador 10 min”, “pomodoro”
mr-pin-sin-magicas = You have no magic words (Settings › Pinning).
mr-pin-magicas = Magic words: type one on its own and its tool opens
mr-pin-pinear = Pin
mr-pin-pista = Nothing copied: type a note or a magic word…
mr-pin-texto = 📝 Text pin
mr-pin-copiado = 📋 Pin what you copied
mr-tarea-pista = What needs doing?
mr-tarea-como-avisa = How it reminds you
mr-tarea-nivel-1 = Level 1 · Card
mr-tarea-nivel-2 = Level 2 · Call
mr-tarea-nivel-3 = Level 3 · Escalating
mr-tarea-cuando = Day and time of the call
mr-tarea-hora-pasada = That time has already passed: pick another.
mr-ia-ejemplo = E.g.: create a task for tomorrow at 9, turn on the call and remind me

## Las figuras propias de las piezas («Mías»), su taller y la foto (Android 9d8453b7 y 4813c2ee, 5-dic-2026).
piezas-hoja-mias = Mine
figp-sin-imagen-portapapeles = There is no image on the clipboard
figp-no-se-lee = That image can’t be read
figp-foto-elegida = Your photo
figp-guardada = Figure saved in “Mine”
figp-pegar-recorte = Paste the cutout you copied
figp-pegar-recorte-detalle = One tap and it is saved, with a transparent background
figp-pegar-imagen = Use the image you copied
figp-pegar-imagen-detalle = It opens so you can trace what you want
figp-descartar = Not now
figp-anadir = Add my own
figp-foto = Photo
figp-vacia = No figures of your own yet: add a photo, a cutout or a hand drawing
figp-editor-titulo = New figure
figp-recortar = Crop
figp-pincel-borrar = Erase
figp-pincel-restaurar = Bring back
figp-tal-cual = As is
figp-quitar-fondo = Remove background
figp-solo-lineas = Lines only
figp-tolerancia = Tolerance
figp-fuerza = Strength
figp-tamano-pincel = Brush
figp-quitar-lazo = Remove the outline
figp-deshacer = Undo
figp-guardar = Save
figp-borrar = Delete
figp-compartir-figura = Share
figp-compartir-en = Share as { $formato }
figp-rodear = Circle with the mouse
figp-ayuda-rodear = Circle what you want to keep with the mouse. The wheel zooms the image.
figp-ayuda-recortar = Drag the box you want to keep with the mouse.
figp-ayuda-retocar = Drag the mouse along the edge to erase or bring back. The wheel zooms the image.
figp-pegar = Paste
figp-solo-lienzo = Your figures and photos go on the canvas; not in this viewer yet.
figp-pista = Click: pick it · right-click: share or delete it · Ctrl+V or drop a file: add another
piezas-pista-rueda = Wheel: size · Shift or Ctrl + wheel: rotate

# Lo que el iPad aun usa (Windows lo quito).
fallo-copiar = Copy
fallo-descartar = Dismiss
fallo-mensaje = Last time something failed and PinDesk closed. This report says what happened and where; you can copy it to send it.
fallo-titulo = PinDesk closed unexpectedly
levantamiento-nuevo-punto = Surveyed point
levantamiento-punto = + Point
levantamiento-replanteo-de = Stakeout of { $punto }
perfil-de-la-union = Profile of the connection
perfil-elegir = Profile of chosen points
replanteo-automatica = Automatic (by description)
replanteo-estacion = Station
replanteo-malla = Grid
replanteo-malla-auto = Automatic (by zoom)
replanteo-ninguno = None
replanteo-siguiente = Next to do
replanteo-sin-malla = No grid

## Take from the document (Android 94caf066).
tomar-herramienta = Take
tomar-pista = Click a formula, a chart or an image; drag to frame
tomar-pista-lazo = Draw around what you want to take
tomar-sin-motor = This document can’t be taken from
tomar-preparando = Preparing the document…
tomar-nada = Nothing to take here
tomar-rectangulo = Rectangle
tomar-lazo = Lasso
tomar-menos = Group less
tomar-mas = Group more
tomar-dejar = Stop taking
tomar-escaneado = Scanned page: it’s cut out as an image
tomar-guardado = Saved to Mine
tomar-ver = View
tomar-fallo = Couldn’t take it
tomar-tipo-formula = Formula
tomar-tipo-grafica = Chart
tomar-tipo-imagen = Image
tomar-tipo-texto = Text
tomar-tipo-dibujo = Drawing
tomar-tipo-mezcla = Selection
tomar-icono-titulo = “Take” icon
tomar-icono-desc = You can also change it by right-clicking the Take button.
tomar-boton-mostrar = Show the “Take” button
tomar-boton-mostrar-desc = On the rail of the PDF and Office viewer. When off, it is removed so the document looks less cluttered.
tomar-icono-ladron = Thief with bolt cutters
tomar-icono-cirujano = Surgeon with a scalpel
tomar-icono-estudiante = Student with a book and scissors

# La voz en el escritorio: barra de la llamada, grabar y posponer (6-dic-2026).
llamada-barra-silenciar = Mute microphone (M)
llamada-barra-activar = Unmute microphone (M)
llamada-barra-silenciado = Microphone muted · press M to talk
llamada-barra-hablado = Show or hide the transcript (T)
llamada-barra-mas-tarde = Call back later
llamada-barra-altavoz = Speaker (A)
llamada-barra-colgar = Hang up (Esc)
llamada-barra-teclas = Enter answers · Esc hangs up
llamada-barra-tu = You
llamada-barra-sin-hablado = What you both say will appear here.
llamada-barra-en-llamada = In call
microfono-grabando = Recording
microfono-teclas-grabar = Space or Enter: save · Esc: discard
microfono-otra-vez = Press Esc again to discard the note
microfono-boton-parar = Stop and save (Space)
microfono-boton-descartar = Discard the note
aviso-posponer = Snooze
aviso-posponer-5-min = 5 min
aviso-posponer-1-h = 1 h
aviso-posponer-manana = Tomorrow 9:00
aviso-abrir = Open
aviso-hecho = Done
aviso-pospuesta = I'll remind you again: { $cuando }
# Ctrl + arrastrar sobre un visor: sale el fichero original.
arrastrar-original-pista = Drag to send the original
# Buscar en las capturas (6-dic-2026)
comando-buscar-capturas = Search screenshots
galeria-resultados = Best matches
galeria-copiar-texto = Copy text
galeria-texto-copiado = Text copied
galeria-sin-texto = No text has been read from this screenshot yet
galeria-abrir-visor = Open with the Windows viewer
# El visor de la galeria a pantalla completa (8-dic-2026)
galeria-ver = View full screen
galeria-visor-posicion = { $n } of { $total }
galeria-pantalla-completa = Full screen (F11)
galeria-visor-no-se-pudo = This capture couldn't be opened
galeria-visor-video = Play the video
galeria-visor-anterior = Previous
galeria-visor-siguiente = Next
galeria-visor-volver = Back to the gallery (Esc)

# El chat «Ejemplos» del primer arranque y la galeria de piezas (Android 0.278).
ejemplos-chat = Examples
ejemplos-bienvenida = Hi! Here is an example of everything PinDesk opens: tap them to try them. This chat is just yours and you can delete it whenever you like.
ejemplos-pdf = Quick guide
ejemplos-word = Sample letter
ejemplos-excel = Budget
ejemplos-ppt = Presentation
ejemplos-md = Notes
ejemplos-lienzo = Drawn canvas
ejemplos-plano = Floor plan of a small house
ejemplos-3d = Small house in 3D
ejemplos-cronograma = Small house schedule
ejemplos-tareas = First steps
ejemplos-tarea-1 = Open the quick guide PDF
ejemplos-tarea-2 = Draw something on the canvas
ejemplos-tarea-3 = Tap a task's clock to get a reminder at a set time
ejemplos-nota = This is a note. Write here whatever you don't want to forget; the search at the top finds it by any word.
ejemplos-audio = Sample tune
ejemplos-video = PinDesk in 20 seconds
piezas-galeria-nueva = Create a new shape
piezas-galeria-plantillas = Templates
piezas-galeria-piezas = Annotation pieces
## Subtareas, recordatorio de llamada y barra de modos del timeline (Android 46c5bec7, 293478d4 y 8ca28c4c, 7-dic-2026)
tareas-sub-anadir = Add subtask
tareas-sub-anadir-dentro = Add subtask inside
tareas-sub-subir = Move up
tareas-sub-bajar = Move down
tareas-sub-quitar = Remove subtask
tareas-sub-pista = Subtask of “{ $tarea }” · Esc to stop
tareas-sub-anadida = Subtask added to “{ $tarea }”
tareas-dictar-pista = Dictate: click to start, click again to finish
rec-titulo = Reminders
rec-proximos = Coming up
rec-ninguno = Nothing scheduled
rec-llamada = Call reminder
rec-llamada-pista = Hold the phone button (or click it) and record what you want a call to remind you of
rec-quitar = Remove reminder
rec-quitado = Reminder removed
rec-grabando = Recording… release (or click again) to finish
rec-suelta = Release to finish
rec-corta = Too short: keep holding while you talk
rec-cuando = When should I call you?
rec-en-10-min = In 10 minutes
rec-en-1-h = In 1 hour
rec-esta-tarde = This evening (18:00)
rec-manana-8 = Tomorrow at 8:00
rec-fecha-y-hora = Pick date and time…
rec-manana-a-las = tomorrow { $hora }
rec-listo = I’ll call you: { $cuando }
rec-descartada = Recording discarded
rec-no-se-guardo = The reminder couldn’t be saved
## Tareas: Programadas, enviar con aviso y la tarea elegida como padre (Android 8-dic-2026).
prog-titulo = Scheduled ({ $n })
prog-pista = Scheduled: everything that will ring
prog-vencidas = Overdue
prog-vencida-cuando = { $mes } { $numero } · { $hora }
prog-ninguna = Nothing scheduled. Set a time on a task from its menu (right-click) or by right-clicking Send.
prog-otros = Voice notes and messages with a reminder
prog-abrir = Open the task in its card
prog-cambiar-hora = Change the time…
prog-quitar-aviso = Remove the reminder
prog-pantalla = Scheduled
prog-tipo-recordatorio = Reminder
prog-tipo-llamada = Call
prog-tipo-voz = Call with your voice
prog-volver = Back to Tasks · Esc
tareas-enviar-pista = Send (Enter). Right-click or Shift+Enter: with a reminder or a call
tareas-enviar-como-recordatorio = Send as a reminder
tareas-enviar-recordatorio = Reminder (notification)
tareas-enviar-llamada = Call
tareas-enviar-vacio = Type the task first
tareas-padre-quitar = Stop adding subtasks (Esc)
tareas-padre-chip = ↳ Subtask of “{ $tarea }”
timeline-modo-microfono-pista = Hold to talk (or hold the space bar)
timeline-modo-camara-pista = Click: photo · Hold: video (or the space bar)
timeline-modo-suelta = Release to save it · release outside or press Esc to cancel
timeline-modo-mantener = Keep holding while you talk
timeline-modo-cancelado = Cancelled: nothing was saved
timeline-modo-grabando-video = Recording video { $tiempo } · release to save it
timeline-modo-teclado = Type
timeline-modo-microfono = Talk
timeline-modo-camara = Camera
timeline-modo-animo = Mood
timeline-video = Video
timeline-sin-titulo-video = Video
timeline-animo-feliz = Happy
timeline-animo-motivado = Motivated
timeline-animo-concentrado = Focused
timeline-animo-estudiando = Studying
timeline-animo-trabajando = Working
timeline-animo-tranquilo = Calm
timeline-animo-agradecido = Grateful
timeline-animo-cansado = Tired
timeline-animo-estresado = Stressed
timeline-animo-ansioso = Anxious
timeline-animo-aburrido = Bored
timeline-animo-triste = Sad
timeline-animo-enojado = Angry
timeline-animo-enfermo = Sick
timeline-animo-ejercicio = Exercising
timeline-animo-comiendo = Eating

## «Funciones que uso» y la cuenta opcional (Android 0.278)
fqu-titulo = Features I use
fqu-desc = What you see in PinDesk and which screen it opens with.
fqu-preset-todo = Everything
fqu-preset-tareas = Tasks and reminders
fqu-preset-archivos = Open files
fqu-preset-estudio = Study
fqu-al-abrir = Opening screen
fqu-funciones = Features
fqu-f-chats = Chats and messages
fqu-f-chats-desc = The chat list, its search and shared chats.
fqu-f-tareas = Tasks and reminders
fqu-f-tareas-desc = Lists, Kanban and alerts at a set time.
fqu-f-horario = Timetable
fqu-f-horario-desc = Your weekly classes and their alerts.
fqu-f-timeline = Timeline
fqu-f-timeline-desc = Your day, minute by minute.
fqu-f-lecciones = Lessons
fqu-f-lecciones-desc = What you learned, to review it.
fqu-f-archivos = Files
fqu-f-archivos-desc = Open PDF, Word, Excel, drawings and more, and see what you saved.
fqu-f-capturas = Screenshots and gallery
fqu-f-capturas-desc = Crop the screen and see saved screenshots.
fqu-f-lienzo = Canvas and notebooks
fqu-f-lienzo-desc = Drawing, shapes and notebooks.
fqu-f-grabar = Meetings, classes and voice
fqu-f-grabar-desc = Record and turn into text.
fqu-f-asistente = AI assistant
fqu-f-asistente-desc = The chat with the AI and its status.
fqu-f-sincronizar = Sync
fqu-f-sincronizar-desc = The button to sync with your other devices.
fqu-f-comunidad = Community
fqu-f-comunidad-desc = Mini-apps, shapes and templates from other people.
fqu-inicio-chats = Chats
fqu-inicio-funciones = Features
fqu-inicio-archivos = Files
fqu-inicio-tareas = Tasks
fqu-inicio-horario = Timetable
fqu-inicio-timeline = Timeline
fqu-inicio-lecciones = Lessons
fqu-ultima = At least one feature always stays on.
fqu-oculta = Hidden
fqu-activar = Turn on
fqu-resumen = { $activas } of { $total } on · Opens with: { $inicio }
fqu-nada-se-borra = Hidden things aren't deleted.
srv-no-disponible = The server isn't available right now. You can keep using PinDesk without an account.
cta-iniciar-sesion = Sign in
cta-opcional-texto = It's optional: all of PinDesk works without an account.
ent-ahora-no = Not now

# Lo que el iPad usa y no tenia clave.
ajustes-cerrar = Close
info-abrir = Open
chat-leccion-nueva = New lesson
# Grabar reunión de un vistazo y la barra lateral del asistente (Android 0.279)
clase-marcar = ★ Mark
clase-marcado = ★ Moment marked at { $minuto }
clase-silenciar = Silence
clase-silenciado = Silenced
clase-silenciado-aviso = PinDesk alerts without sound until you finish (Windows «Do not disturb» is in Settings › System › Notifications)
clase-silencio-quitado = PinDesk alerts with sound again
clase-fase-lista = Ready to record
clase-fase-grabando = Recording
clase-fase-pausa = Paused
clase-fase-guardando = Saving…
clase-fase-guardada = Saved
bandeja-menu-clase-ver = ● Recording: show the bar
bandeja-menu-clase-marcar = ★ Mark this moment
bandeja-menu-clase-terminar = Finish and save the recording
asistente-barra-lateral = Assistant side bar
asistente-fotos-archivos-enlaces = Photos, files and links
ajchat-buscar-en-todo = Search “{ $texto }” in all settings
ajchat-sin-sesion = Sign in to sync with your phone and use your plan.

## Por que se cerro PinDesk (9-dic-2026)
cierre-titulo = Why PinDesk closed
cierre-intro = Last time PinDesk closed suddenly. This was the cause:
cierre-causa-grafica = The graphics card driver failed ({ $modulo }). Update the driver from the AMD, NVIDIA or Intel website.
cierre-causa-motor-web = The web engine failed (WebView2, { $modulo }). Updating Microsoft Edge WebView2 usually fixes it.
cierre-causa-sonido = Windows sound failed ({ $modulo }). It may be the audio driver or a device that was disconnected.
cierre-causa-teclado = The Windows keyboard or input method failed ({ $modulo }).
cierre-causa-explorador = A File Explorer extension failed while opening or saving files ({ $modulo }).
cierre-causa-memoria-danada = Corrupted memory: something wrote where it shouldn’t and Windows closed PinDesk to protect it.
cierre-causa-seguridad = Security stop: PinDesk stopped itself after a serious internal error (abort).
cierre-causa-acceso-memoria = Invalid memory access ({ $modulo }).
cierre-causa-pila = Stack overflow: an operation nested too deeply.
cierre-causa-sin-memoria = Out of memory: the computer ran out of free memory.
cierre-causa-excepcion = A library raised an error that nobody handled ({ $modulo }).
cierre-causa-no-respondia = Windows closed it because it was not responding.
cierre-causa-colgado = PinDesk froze (stopped responding) and closed without recovering.
cierre-causa-captura-colgada = PinDesk closed itself because the capture froze on top of everything and you couldn’t use the PC.
cierre-causa-panico = An internal PinDesk error stopped it.
cierre-causa-pindesk = A failure inside PinDesk closed it.
cierre-causa-otra = A component failed: { $modulo }.
cierre-haciendo = It was doing: { $paso }
cierre-tecnico = Technical details
cierre-dato-modulo = Module
cierre-dato-codigo = Code
cierre-dato-desplazamiento = Offset
cierre-dato-motivo = Reason
cierre-dato-version = PinDesk version
cierre-dato-cuando = When
cierre-dato-volcado = Dump
cierre-copiar = Copy
cierre-abrir-carpeta = Open folder
cierre-cerrar = Close

# Tareas como en Android 0.279 (9-dic-2026): la tarjeta, su menu y la lupa.
tareas6-suelta-aqui = Drop a task here to move it to this list
tareas6-recordar = Remind…
tareas6-otra-hora = Another time…
tareas6-llamarme = Call me…
tareas6-nivel = Alert level…
tareas6-no-recordar = Don't remind
tareas6-chapa-1 = 🔔 Card · { $cuando }
tareas6-chapa-2 = 📞 Will call you { $cuando }
tareas6-chapa-3 = 🪜 Step by step · { $cuando }
tareas6-buscar = Search… (“today”, “yesterday”)
tareas6-hora-hoy = today { $hora }
tareas6-hora-ayer = yesterday { $hora }
tareas6-hora-dia = { $mes } { $numero } { $hora }
tareas6-hora-dia-anio = { $mes } { $numero }, { $anio } { $hora }

# Tareas 0.280 (Android): como avisar, adjuntos, grupos del Kanban (10-dic-2026)
aviso-tipo-titulo = How to remind
aviso-tipo-notificacion = Notification
aviso-tipo-llamada = Call
aviso-tipo-voz = My voice
aviso-tipo-notificacion-desc = A notification with the task text.
aviso-tipo-llamada-desc = Calls you and reads the text aloud.
aviso-tipo-voz-desc = Calls you and plays your own recording.
aviso-tipo-voz-sin-grabacion = “My voice” needs a recording: dictate the task with the microphone before sending it.
aviso-nivel-4 = Call with my voice
tareas6-chapa-4 = 🎙 Will call you with your voice { $cuando }
tareas-adjuntar = Attach photo or file
tareas-adjuntar-galeria = Photo from gallery
tareas-adjuntar-archivo = File
tareas-adjunto-sin-app = No app can open this file
tareas-adjunto-no-se-pudo = Could not attach
tareas-grabacion = Recording
compartir-como-tarea = As a task
compartir-tarea-hecha = Added to the Tasks inbox
kanban-nuevo-grupo = New group
kanban-nombre-del-grupo = Group name
kanban-uso-titulo = When all its tasks are done
kanban-uso-uno = Single use
kanban-uso-uno-explica = Archives itself and is hidden
kanban-uso-varios = Multiple uses
kanban-uso-varios-explica = Never archives itself
kanban-crear = Create
kanban-cancelar = Cancel
kanban-nombre-vacio = Type a name
kanban-nombre-inbox = There is already an Inbox: choose another name
kanban-grupo-creado = Group “{ $nombre }” created
kanban-menu-grupo = Options for group { $nombre }
kanban-archivar = Archive now
kanban-archivado = “{ $nombre }” archived
kanban-terminado-archivado = “{ $nombre }” finished: archived
kanban-vacio-archivado = “{ $nombre }” empty: archived
kanban-archivados = Archived: { $n }
kanban-archivados-titulo = Archived groups
kanban-archivados-vacio = No archived groups
kanban-recuperar-desc = Restore { $nombre }
kanban-recuperado = “{ $nombre }” is back on the board
kanban-vuelto = “{ $nombre }” has new tasks: back on the board
kanban-hechas-de = { $hechas } of { $total } done
tareas-adjuntar-captura = Screenshot
chat-llegando = Arriving…
chat-llegando-pct = Arriving ({ $pct }%)

# Aparatos del grupo (sincronizar/aparatos_ui.rs).
qa-gestionar = Group devices
qa-gestionar-detalle = When each was last seen; remove the ones you no longer use
qa-tipo-y-visto = { $tipo } · { $visto }
qa-tipo-movil = Phone
qa-tipo-tableta = Tablet
qa-tipo-pc = Computer
qa-tipo-desconocido = Device
qa-visto-nunca = Never seen from this device
qa-visto-hoy = Seen today
qa-visto-ayer = Seen yesterday
qa-visto-hace-dias = { $n ->
    [one] Seen { $n } day ago
   *[other] Seen { $n } days ago
}
qa-quitar-titulo = Remove “{ $nombre }” from the group?
qa-quitar-texto = This device will stop syncing with it and forget its address and sync state. The other devices in the group will forget it too when they sync. Nothing you already have is deleted. If it comes back, it will have to be paired again.
qa-quitar-si = Remove
qa-sin-uso = Remove unused devices
qa-sin-uso-texto = Checked: the ones not seen for { $dias } days or more. Review the list before removing them.
qa-sin-uso-ninguno = None has gone unseen for { $dias } days or more.
qa-quitar-marcados = Remove ({ $n })
qa-quitados = Devices removed from the group: { $n }
qa-no-a-si-mismo = This device is not in the list: to leave the group, use “Leave group” under “Add”.
qa-sin-otros = There are no other devices in the group.
qa-duplicado = Duplicate · { $visto }
qa-duplicados-texto = Old duplicate connections: { $n }. These are devices that were paired again (same name and type); the most recently seen one of each is kept.
qa-quitar-duplicados = Remove duplicates ({ $n })
qa-duplicados-titulo = Remove the duplicates ({ $n })?
qa-duplicados-confirmar = The old connections leave the group, and the most recently seen one of each device stays.
qa-error-quitado = { $nombre } no longer recognizes you: this device was removed from the group. To sync again, pair it again with the group code.
qa-error-quitado-alli = { $nombre } was removed from the group. To sync with it again, pair it again.

## La barra inferior de la lista de chats (Android 0.284, `barra_inferior`).
## Las etiquetas cortas (barra-*) caben en una celda de 50 px.
barra-chats = Chats
barra-inicio = Home
barra-sincro = Sync
barra-ajustes = Settings
barra-f-asistente = Assistant
barra-f-tareas = Tasks
barra-f-timeline = Timeline
barra-f-horario = Schedule
barra-f-grabar = Record
barra-f-lienzo = Canvas
barra-f-capturas = Captures
barra-f-figuras = Shapes
barra-f-cuadernos = Notebooks
barra-f-navegador = Browser
barra-f-canciones = Songs
barra-navegador = Browser
barra-canciones = Songs
barra-hueco = Slot { $n }
barra-vacio = Empty
barra-personalizar = Customize the bar
barra-de-fabrica = Default
biblioteca-cantar = Sing

## Archivar chats (Android 0.286, `chats_archivados`). Lo del PC: clic derecho, este equipo.
arc-archivar = Archive
arc-desarchivar = Unarchive
arc-desarchivar-n = Unarchive ({ $n })
arc-archivados-n = Archived · { $n }
arc-titulo = Archived chats
arc-archivando = Archiving…
arc-desarchivando = Unarchiving…
arc-hecho = Archived: { $n }. They no longer appear in the list, search or the assistant.
arc-desarchivado = Unarchived: { $n }. They are back in the list and search.
arc-no-se-pudo = Could not archive ({ $error }). Nothing was lost.
arc-no-se-pudo-desarchivar = Could not unarchive ({ $error }). It is still kept in the archive.
arc-detalle = Messages: { $n } · { $tamano } · archived on { $fecha }
arc-detalle-sin-archivos = Messages: { $n } · archived on { $fecha }
arc-solo-lectura = Read only: unarchive it to write in it.
arc-seleccionar-chat = Select “{ $nombre }”
arc-tamano-total = { $n } chats · { $tamano } in the archive
arc-adjunto = Attachment: { $nombre }
arc-vacio = No archived chats. Right-click a chat and choose “Archive”.
arc-explicacion = Archived chats are kept compressed in a single file on this computer. They do not appear in the list, in searches or in the assistant, and they are not synced.
arc-saltados = Not archived: { $n } (“Saved messages”, the assistant, “Sent”, chats shared with people and chats kept in their own folder are not archived)

## La barra de arriba del lienzo: los ajustes y claro u oscuro, siempre a la vista (Android 0.286)
lienzo-ajustes = Canvas settings
lienzo-tema-claro = Light
lienzo-tema-oscuro = Dark
## La bandeja temporal (12-dic-2026)
comando-bandeja-temporal = Temporary tray
btemp-titulo = Tray
btemp-titulo-n = Tray · { $n }
btemp-historial = History · { $n }
btemp-este-archivo = This file · drag it
btemp-pista = Drop here to keep · drag to take out
btemp-pista-clic = Click: copy · double-click: pin · drop here to keep
btemp-pista-archivo = Drag the original file to another app
btemp-pista-fila = Drag to another app · click to open
btemp-pista-fila-clic = Click: copy · double-click: pin · drag to another app
btemp-vacia = Drop files, images or text here: they are kept automatically
btemp-vacia-ficheros = Drop files here to keep them
btemp-abrir-aparte = Open the tray in its own window
btemp-plegar = Collapse the tray
btemp-desplegar = Show the tray
btemp-abrir = Open
btemp-abrir-con = Open with…
btemp-copiar = Copy
btemp-carpeta = Show in folder
btemp-fijar = Pin (won’t be deleted)
btemp-desfijar = Unpin (may be deleted)
btemp-quitar = Remove from the tray
btemp-vaciar = Clear history
btemp-vaciar-pregunta = Everything that isn’t pinned will be deleted. Continue?
btemp-abrir-carpeta = Open the tray folder
btemp-guardar-aqui = Keep in the tray
btemp-copiado = Copied
btemp-fijada = Pinned: it won’t be deleted
btemp-desfijada = No longer pinned
btemp-quitada = Removed from the tray
btemp-vaciada = { $n ->
        [one] Removed { $n } item
       *[other] Removed { $n } items
    }
btemp-guardado = Kept in the tray
btemp-soltado = Dropped
btemp-origen-soltado = Dropped
btemp-origen-captura = Screenshot
btemp-origen-exportado = Exported
btemp-origen-marco = Frame
btemp-origen-archivo = File
btemp-no-esta = missing
btemp-ayer = yesterday
btemp-dia = { $mes }/{ $dia }
btemp-nombre-captura = Screenshot { $cuando }
btemp-nombre-imagen = Image { $cuando }
btemp-nombre-marco = Frame { $cuando }
btemp-nombre-texto = Text { $cuando }

# Devuelta: el iPad aun la usa (Mac 7a8fe903 la quito).
replanteo-como-tabla = View as table
btemp-suelta-aqui = Drop it here
btemp-sin-agrupar-menu = Stop grouping captures
btemp-agrupar-menu = Group captures
btemp-agrupar-apagado = Group captures is off in Settings
btemp-sin-agrupar = Captures are no longer grouped
btemp-agrupando = Grouping: each capture joins the batch
btemp-limpiar = Clear
btemp-agrupar = Group
btemp-seleccionar = Select
btemp-listo = Done
btemp-quitar-corto = Remove
btemp-quitadas-n = Removed: { $n }
btemp-copiadas-n = Copied: { $n }
btemp-quitar-n = Remove { $n } from the tray
btemp-copiar-n = Copy ({ $n })
btemp-plegar-grupo = Fold the group
btemp-desplegar-grupo = Show the single captures
btemp-tanda-n = Grouped captures · { $n }
btemp-grupo-n = { $n } captures
btemp-origen-copiado = Copied
btemp-abierto-pin = Opened as pin
btemp-sin-vista = No preview · double-click opens the document
btemp-abrir-documento = Open the document
btemp-marcos-vacia = Frames you draw in the viewers show up here, by document
btemp-abrir-pin = Open as pin

## Colecciones: mensajes de las formulas (PT4, §7.4; Android de139b00, `strings_col_formulas.xml`).
## Los datos van en $d1, $d2… (en Android, %1$s…). Los nombres de las funciones, en espanol en todos los idiomas.
col-formula-falta-parentesis = The parenthesis opened at position { $d1 } is not closed.
col-formula-falta-corchete = The bracket opened at position { $d1 } is not closed.
col-formula-falta-comillas = The text that starts at position { $d1 } is missing its closing quotes.
col-formula-no-se-esperaba = "{ $d1 }" was not expected here.
col-formula-falta-dato = A value is missing after "{ $d1 }".
col-formula-coma = "," was not expected here. In this language values are separated with ";".
col-formula-identificador = "{ $d1 }" is not a function or a value. To use a property, write [{ $d1 }].
col-formula-prop = There is no property called "{ $d1 }".
col-formula-prop-sugerencia = There is no property called "{ $d1 }". Did you mean "{ $d2 }"?
col-formula-prop-comillas = The property name goes in quotes, for example prop("Sheets").
col-formula-prop-con-error = The formula of "{ $d1 }" has an error.
col-formula-func = Unknown function "{ $d1 }".
col-formula-func-sugerencia = Unknown function "{ $d1 }". Did you mean "{ $d2 }"?
col-formula-args = "{ $d1 }" needs { $d2 } values: { $d3 }.
col-formula-args-uno = "{ $d1 }" needs 1 value: { $d2 }.
col-formula-args-ninguno = "{ $d1 }" takes no values: write { $d1 }().
col-formula-args-entre = "{ $d1 }" needs between { $d2 } and { $d3 } values: { $d4 }.
col-formula-args-al-menos = "{ $d1 }" needs at least { $d2 } values: { $d3 }.
col-formula-args-al-menos-uno = "{ $d1 }" needs at least 1 value: { $d2 }.
col-formula-tipo-operar = Cannot { $d1 } { $d2 } and { $d3 }.
col-formula-tipo-operar-numero = Cannot { $d1 } { $d2 } and { $d3 }. Use numero({ $d4 }).
col-formula-tipo-dato = "{ $d1 }" needs { $d2 } as value { $d3 }, not { $d4 }.
col-formula-tipo-logico = "{ $d1 }" needs a yes/no value, not { $d2 }.
col-formula-tipo-signo = Cannot change the sign of { $d1 }.
col-formula-op-sumar = add
col-formula-op-restar = subtract
col-formula-op-multiplicar = multiply
col-formula-op-dividir = divide
col-formula-op-operar = operate on
col-formula-op-unir = join
col-formula-op-comparar = compare
col-formula-t-numero = a number
col-formula-t-texto = a text
col-formula-t-logico = a yes/no value
col-formula-t-fecha = a date
col-formula-t-lista = a list
col-formula-t-filas = a relation
col-formula-t-vacio = an empty value
col-formula-con-fragmento = { $d1 } ({ $d2 })
col-formula-div0 = Division by zero.
col-formula-ciclo = This formula depends on itself through { $d1 }.
col-formula-ciclo-otra = "{ $d1 }" depends on itself through { $d2 }.
col-formula-profunda = The formula is too long or too nested (at most 12 levels).
col-formula-rel = "{ $d1 }" is not a relation; { $d2 }() needs a relation.
col-formula-resumen-cadena = A formula cannot use a rollup that in turn uses a formula from another database.
col-formula-tiempo = The formula takes too long.
col-formula-valor = "{ $d1 }" cannot calculate with { $d2 }.
col-formula-no-es-numero = "{ $d1 }" is not a number.
col-formula-grande = The number is too large.
col-formula-interno = The formula could not be calculated.
col-formula-d-numero = number
col-formula-d-texto = text
col-formula-d-fecha = date
col-formula-d-condicion = condition
col-formula-d-si-se-cumple = if true
col-formula-d-si-no = if false
col-formula-d-valor = value
col-formula-d-alternativa = if empty
col-formula-d-lista = list
col-formula-d-relacion = relation
col-formula-d-propiedad = "Property"
col-formula-d-separador = separator
col-formula-d-decimales = decimals
col-formula-d-exponente = exponent
col-formula-d-divisor = divisor
col-formula-d-buscado = what you look for
col-formula-d-reemplazo = replacement
col-formula-d-cantidad = count
col-formula-d-posicion = from
col-formula-d-formato = format
col-formula-d-anio = year
col-formula-d-mes = month
col-formula-d-dia = day
col-formula-d-dias = days
col-formula-d-meses = months
col-formula-d-indice = option number
col-formula-d-opcion = option
col-formula-d-caso = case
col-formula-d-resultado = result
col-formula-d-otro = if no match
col-formula-d-relleno = padding character
col-formula-d-largo = length
col-formula-d-id = id

## Colecciones PT5: armazon de interfaz (de strings_colecciones.xml de Android).
col-accion-abrir = Open
col-accion-deseleccionar = Remove from selection
col-accion-seleccionar = Select
col-agrupar-con-sub = { $d1 } › subgroups by { $d2 }
col-ajustar-texto = Wrap text
col-ajustar-texto-valor = wrap text: { $d1 }
col-ajuste-vista-principal = Main view
col-ajuste-vista-principal-desc = What PinDesk opens with: the usual conversation (Chat) or Desk, with your pages and databases. No data changes.
col-alguna = Any
col-anadir-opcion = Add option
col-anadir-opcion-a = Add to { $d1 }
col-anadir-orden = Sort by
col-aplicar = Apply
col-asc = A → Z
col-ayuda-operadores = For the { $d1 } type you can choose
col-bajar = Move down
col-bajar-nombre = Move { $d1 } down
col-borrar-nombre = Delete { $d1 }
col-buscar = Search the database
col-buscar-en = Search { $d1 }
col-calc-contar = Count
col-calc-contar-vacias = Empty
col-calc-contar-valores = Filled
col-calc-distintos = Unique
col-calc-marcadas = Checked
col-calc-mas-tardia = Latest
col-calc-mas-temprana = Earliest
col-calc-max = Maximum
col-calc-media = Average
col-calc-mediana = Median
col-calc-min = Minimum
col-calc-ninguno = None
col-calc-pct-hecho = Done (%)
col-calc-pct-marcadas = Checked (%)
col-calc-pct-no-vacias = Filled (%)
col-calc-pct-vacias = Empty (%)
col-calc-rango = Range
col-calc-suma = Sum
col-calc-tamano-total = Total size
col-campo-cuantos = How many
col-campo-desde = From
col-campo-hasta = To
col-campo-operador = Operator: { $d1 }
col-campo-propiedad = Property: { $d1 }
col-campo-valor = Value: { $d1 }
col-cancelar-seleccion = Cancel selection
col-cerrar-busqueda = Close search
col-coleccion = Database
col-coleccion-nueva = New database
col-coleccion-nueva-nombre = Untitled database
col-colecciones = Databases
col-color = Color
col-color-ambar = Amber
col-color-azul = Blue
col-color-cian = Cyan
col-color-gris = Gray
col-color-rojo = Red
col-color-rosa = Pink
col-color-verde = Green
col-color-violeta = Violet
col-columnas-segun = Board columns by
col-columnas-segun-valor = columns by { $d1 }
col-como-mostrarla = How to show it
col-condicion = Condition
col-conversion-a-calculado = If you change to { $d1 }, saved values are not deleted: they are kept in “{ $d2 }”. You can undo it.
col-conversion-cancelada = There are more than 500 different values: they can’t be turned into options.
col-conversion-parcial = If you change to { $d1 }, { $d2 } values are converted; { $d3 } can’t be converted and are kept in “{ $d4 }”. You can undo it.
col-convertir-en-grupo = Turn into group
col-crear-vista = Create view
col-de-estas = of these
col-desc = Z → A
col-desplegado = Expanded
col-despues = { $d1 }, then { $d2 }
col-editar-en-lote = Edit in bulk
col-editar-propiedad = Edit property
col-eje-segun = Chart axis by
col-eje-valor = axis: { $d1 }
col-elegir = Choose
col-elegir-todas = Select all
col-empezar-con = Start with
col-en-blanco = Blank
col-enlace = Link
col-enlace-copiado = Link copied
col-error-demasiadas-opciones = Too many different values to turn into options (more than 500).
col-error-formato-futuro = This database comes from a newer version of PinDesk: update the app to edit it.
col-error-generico = The change couldn’t be made.
col-error-sin-permiso = You can only view this database: whoever shared it didn’t give you permission to edit.
col-error-ultima-vista = A database always has at least one view: the last one can’t be deleted.
col-error-valor = That value isn’t valid for this property.
col-esta-pagina = this page
col-falta-fecha = Add a date property
col-falta-seleccion = Add a select or status property
col-fecha-con-hora = With time
col-fecha-rango = With end date (range)
col-fecha-segun = By the date of
col-filtro-avanzado = Advanced filter created on another device: it can only be viewed here.
col-filtro-de = Filter of “{ $d1 }”
col-filtro-sin-propiedad = Filter without property
col-filtro-y-grupo = { $d1 } · and an “{ $d2 }” group
col-filtro-y-mas = { $d1 } · and { $d2 } more
col-filtros-de = Filters of “{ $d1 }”
col-fmt-antes = (before) { $d1 }
col-fmt-fila-no-disponible = Row not available
col-fmt-no = No
col-fmt-opcion-borrada = (deleted option)
col-fmt-otros = Others ({ $d1 })
col-fmt-semana-del = Week of { $d1 }
col-fmt-si = Yes
col-fmt-sin-titulo = Untitled
col-fmt-vacio = Empty
col-formato = Format
col-grupo = Group
col-grupo-a11y = Group, { $d1 } of these, { $d2 }
col-grupo-con-n = { $d1 } · { $d2 }
col-grupo-en-curso = In progress
col-grupo-hecho = Done
col-grupo-por-hacer = To do
col-hecho-convertida = Type changed
col-hecho-vista-borrada = View deleted
col-marcar-todas = Check in all
col-mesa = Desk
col-mesa-arbol = Pages and databases
col-mesa-buscar = Search Desk
col-mesa-inicio = Home
col-mesa-nada = No database with that name.
col-mesa-paginas = Pages
col-mesa-seguir = Pick up where you left off
col-mesa-vacia = No databases yet. Create one to organize drawings, to-dos or deliverables in rows with columns.
col-mostrar = Show
col-mostrar-en-vista = Show { $d1 } in this view
col-mostrar-las-filas = Show rows that match
col-mover-a-grupo = Move to { $d1 }
col-multilinea = Multiple lines
col-nada-buscado = Nothing with “{ $d1 }” in this view.
col-ninguna-cumple = No row matches this view’s filter.
col-no-disponible = Database not available (no access or deleted).
col-nombre = Name
col-nueva = New
col-nueva-fila = New row
col-num-decimal = Decimal
col-num-entero = Integer
col-num-moneda = Currency
col-num-porcentaje = Percent
col-num-unidad = With unit
col-o = Or
col-ocultar = Hide
col-ocultar-en-vista = Hide { $d1 } in this view
col-ocultar-vacios = Hide empty groups
col-op-alguna-de = is any of
col-op-antes = before
col-op-contiene = contains
col-op-despues = after
col-op-distinto = not equal to
col-op-empieza = starts with
col-op-en-o-antes = on or before
col-op-en-o-despues = on or after
col-op-entre = between
col-op-es = is
col-op-grupo-es = group is
col-op-igual = equal to
col-op-marcada = is checked
col-op-mayor = greater than
col-op-mayor-igual = greater than or equal to
col-op-menor = less than
col-op-menor-igual = less than or equal to
col-op-ninguna-de = is none of
col-op-no-contiene = does not contain
col-op-no-es = is not
col-op-no-marcada = is not checked
col-op-no-vacio = is not empty
col-op-relativa = in the period
col-op-soy-yo = is me
col-op-termina = ends with
col-op-todas-de = has all
col-op-vacio = is empty
col-opcion-nueva = New option
col-opciones = Options
col-opciones-condicion = Condition options
col-opciones-de = Options for { $d1 }
col-opciones-grupo = Group options
col-opciones-por-grupo = Options by group
col-opciones-tras-convertir = Options the conversion will create
col-orden-asc = { $d1 } A→Z
col-orden-desc = { $d1 } Z→A
col-plegado = Collapsed
col-plegar-desplegar = Collapse or expand { $d1 }
col-por-fecha-valor = by { $d1 }
col-prefijo = Prefix
col-prop-nombre = Name
col-propiedad = Property
col-propiedad-nueva = New property
col-quitar = Remove
col-quitar-filtros = Remove filters
col-quitar-nombre = Remove { $d1 }
col-quitar-subgrupos = Remove subgroups
col-recuento = { $d1 } of { $d2 } rows
col-rel-ayer = yesterday
col-rel-esta-semana = this week
col-rel-este-anio = this year
col-rel-este-mes = this month
col-rel-hoy = today
col-rel-manana = tomorrow
col-rel-mes-pasado = last month
col-rel-mes-que-viene = next month
col-rel-proximas-semanas = the next { $d1 } weeks
col-rel-proximos-dias = the next { $d1 } days
col-rel-semana-pasada = last week
col-rel-semana-que-viene = next week
col-rel-ultimas-semanas = the last { $d1 } weeks
col-rel-ultimos-dias = the last { $d1 } days
col-renombrar = Rename
col-reordenar = View order
col-seleccionar = Select rows
col-sin-agrupar = No grouping
col-sin-filtro = No filter
col-sin-nombre = Unnamed database
col-sin-orden = No sorting
col-solo-en-vista = Only in the “{ $d1 }” view · live
col-solo-lectura = Read only: whoever shared this database didn’t give you permission to edit.
col-subagrupar = Subgroups by
col-subir = Move up
col-subir-nombre = Move { $d1 } up
col-tipo = Type
col-tipo-archivos = Files & media
col-tipo-casilla = Checkbox
col-tipo-correo = Email
col-tipo-creado = Created time
col-tipo-creado-por = Created by
col-tipo-editado = Last edited time
col-tipo-editado-por = Last edited by
col-tipo-estado = Status
col-tipo-fecha = Date
col-tipo-formula = Formula
col-tipo-id = ID
col-tipo-multi = Multi-select
col-tipo-numero = Number
col-tipo-persona = People
col-tipo-relacion = Relation
col-tipo-resumen = Rollup
col-tipo-seleccion = Select
col-tipo-telefono = Phone
col-tipo-texto = Text
col-tipo-titulo = Title
col-tipo-url = URL
col-titulo-no-cambia = A database’s title is always text.
col-todas = All
col-vacia = No rows yet.
col-vaciar = Clear
col-varias-filas = Multiple rows
col-varias-personas = Multiple people
col-ver = View
col-ver-agrupar = Group
col-ver-calculos = Footer calculations
col-ver-diseno = Layout
col-ver-filtro = Filter
col-ver-ordenar = Sort
col-ver-propiedades = Properties
col-ver-renombrar = Rename view
col-ver-reordenar = Reorder views
col-visibles = Visible
col-vista-calendario = Calendar
col-vista-calendario-desc = By date
col-vista-copia = { $d1 } (copy)
col-vista-cronograma = Timeline
col-vista-cronograma-desc = Start and end
col-vista-galeria = Gallery
col-vista-galeria-desc = Cards with cover
col-vista-grafico = Chart
col-vista-grafico-desc = Bars or donut
col-vista-lista = List
col-vista-lista-desc = The essentials
col-vista-nueva = New view
col-vista-nueva-nombre = New view
col-vista-tabla = Table
col-vista-tabla-desc = Rows and columns
col-vista-tablero = Board
col-vista-tablero-desc = Columns by group
col-vista-todos = All
col-y = And
col-conversion-conserva = { $d2 ->
    [one] If you change to { $d1 } the value is kept ({ $d2 }). You can undo it.
   *[other] If you change to { $d1 } all { $d2 } values are kept. You can undo it.
}
col-fmt-archivos = { $d1 ->
    [one] { $d1 } file
   *[other] { $d1 } files
}
col-fmt-dentro-de-dias = { $d1 ->
    [one] in { $d1 } day
   *[other] in { $d1 } days
}
col-fmt-hace-dias = { $d1 ->
    [one] { $d1 } day ago
   *[other] { $d1 } days ago
}
col-hecho-borradas = { $d1 ->
    [one] { $d1 } row deleted
   *[other] { $d1 } rows deleted
}
col-hecho-duplicadas = { $d1 ->
    [one] { $d1 } row duplicated
   *[other] { $d1 } rows duplicated
}
col-hecho-editadas = { $d1 ->
    [one] { $d1 } row changed
   *[other] { $d1 } rows changed
}
col-n-condiciones = { $d1 ->
    [one] { $d1 } condition
   *[other] { $d1 } conditions
}
col-n-filas = { $d1 ->
    [one] { $d1 } row
   *[other] { $d1 } rows
}
col-n-ocultas = { $d1 ->
    [one] { $d1 } hidden
   *[other] { $d1 } hidden
}
col-n-seleccionadas = { $d1 ->
    [one] { $d1 } selected
   *[other] { $d1 } selected
}
col-n-vistas = { $d1 ->
    [one] { $d1 } view
   *[other] { $d1 } views
}

## Colecciones PT5 en Windows (textos propios del escritorio).
col-win-aviso-prueba = Preview: what you do in Desk isn't saved yet and is lost when you close PinDesk.
col-win-deshacer = Undo (Ctrl+Z)
col-win-rehacer = Redo (Ctrl+Y)
col-win-listo = Done
col-win-cancelar = Cancel
col-win-guardar = Save
col-win-duplicar = Duplicate
col-win-borrar = Delete
col-win-volver = Back
col-win-abrir-pronto = Opening a row as a page is coming soon.
col-win-ver-n = View ({ $d1 })

## Colecciones (Android: strings_col_tabla.xml, strings_col_tablero.xml)
col-tabla-ancha = Wide
col-tabla-calculo-de = { $d1 } of { $d2 }
col-tabla-desfijar = Unpin columns
col-tabla-err-correo = That doesn't look like an email
col-tabla-err-generico = That value isn't valid here
col-tabla-err-numero = Not a number
col-tabla-err-telefono = That doesn't look like a phone number
col-tabla-err-url = That doesn't look like a link
col-tabla-estrecha = Narrow
col-tabla-fijar = Pin up to this column
col-tabla-id-no-editable = The ID is set automatically when the row is created
col-tabla-mover-der = Move right
col-tabla-mover-izq = Move left
col-tabla-normal = Normal
col-tabla-se-calcula = Calculated automatically: it can't be edited here
col-tb-al-final = To the end
col-tb-al-principio = To the top
col-tb-mostrar-columna = Show { $d1 }
col-tb-mover-carril = Move to lane { $d1 }
col-tb-mover-derecha = Move column right
col-tb-mover-izquierda = Move column left
col-tb-ocultar-columna = Hide column
col-tb-ocultas = Hidden · { $d1 }
col-tb-plegar-columna = Collapse column
col-tb-sin-agrupar = This board has no columns. Choose which property splits them.
col-tb-sin-valor = No value
col-win-editar-opciones = Edit options…
col-win-archivos-no = Files are added from the row.

## Colecciones (Android: strings_col_fila.xml)
col-bloque-parrafo = Text
col-bloque-titulo1 = Heading 1
col-bloque-titulo2 = Heading 2
col-bloque-titulo3 = Heading 3
col-bloque-lista = Bulleted list
col-bloque-numerada = Numbered list
col-bloque-casilla = To-do
col-bloque-cita = Quote
col-bloque-destacado = Callout
col-bloque-codigo = Code
col-bloque-desplegable = Toggle
col-bloque-separador = Divider
col-bloque-imagen = Image
col-bloque-archivo = File
col-bloque-subpagina = subpage
col-bloque-vista = view
col-bloque-no-compatible = Unsupported block: open it in a newer version of PinDesk
col-bloque-borrar = Delete block
col-bloque-convertir = Turn into
col-bloque-sangrar = Indent
col-bloque-quitar-sangria = Outdent
col-bloque-marcar = Mark as done
col-bloque-desmarcar = Mark as not done
col-fila-copiar-texto = Copy as text
col-fila-insertar = Insert block
col-fila-insertar-debajo = Insert below
col-fila-vacio-toca = Tap to type
col-win-fila-escribe = Type… (Enter: new block · Tab: indent)

## Colecciones (Android: strings_col_galeria_calendario.xml)
col-cal-dia-antes = One day earlier
col-cal-dia-despues = One day later
col-cal-hoy = Today
col-cal-nueva-el = New row on { $d1 }
col-cal-quitar-fecha = Remove date
col-cal-sin-propiedad = Choose the calendar’s date in “View”
col-cal-n-sin-fecha = { $d1 ->
    [one] { $d1 } with no date
   *[other] { $d1 } with no date
}

## Colecciones (Android: strings_col_pt6d.xml, strings_col_crono_dependientes.xml)
col-crono-dia = Day
col-crono-semana = Week
col-crono-mes = Month
col-crono-trimestre = Quarter
col-crono-antes = One day earlier
col-crono-despues = One day later
col-crono-alargar = Extend by one day
col-crono-acortar = Shorten by one day
col-crono-incumplidas = Broken dependencies: { $d1 }
col-crono-al-mover = When moving: { $d1 }
col-crono-al-mover-preguntar = ask
col-crono-al-mover-siempre = always move dependents
col-crono-al-mover-nunca = never move
col-crono-mover-tambien = { $d1 ->
    [one] Also move the { $d1 } dependent
   *[other] Also move the { $d1 } dependents
}
col-crono-dejar = Leave as is
col-crono-ciclo = Circular dependency between { $d1 } and { $d2 }: pushing stops there
## Colecciones PT9: conectores y colecciones del sistema (de strings_col_conectores.xml de Android).
col-sis-chats = Chats
col-sis-mensajes = Messages
col-sis-tareas = Tasks
col-sis-archivos = Files
col-sis-fotos = Photos
col-sis-lienzos = Canvases
col-sis-grabaciones = Recordings
col-sis-p-nombre = Name
col-sis-p-tipo = Type
col-sis-p-chat = Chat
col-sis-p-creado = Created
col-sis-p-editado = Edited
col-sis-p-aparato = Device
col-sis-p-etiqueta = Label
col-sis-p-fijado = Pinned
col-sis-p-tamano = Size
col-sis-p-extension = Extension
col-sis-p-duracion = Duration
col-sis-p-transcrito = Transcribed
col-sis-p-pagina = Page
col-sis-p-ultimo = Last message
col-sis-p-mensajes = Messages
col-sis-p-archivado = Archived
col-sis-p-compartido = Shared
col-sis-p-hecha = Done
col-sis-p-lista = List
col-sis-p-creada = Created
col-sis-p-hora = Time
col-sis-p-prioridad = Priority
col-sis-p-etiquetas = Tags
col-sis-c-nota = Note
col-sis-c-imagen = Photo
col-sis-c-archivo = File
col-sis-c-voz = Voice
col-sis-c-dibujo = Canvas
col-sis-c-pagina = PDF page
col-sis-c-proyecto = Project
col-sis-c-miniapp = Mini app
col-sis-c-tabla = Table
col-sis-c-croquis = Sketch
col-sis-prio-alta = High
col-sis-prio-media = Medium
col-sis-prio-baja = Low
col-sis-aviso = System database: it shows what is already in PinDesk. You can add your own properties and views.
col-menu-importar = Import…
col-menu-exportar = Export…
col-menu-pegar = Paste rows
col-mesa-importar = Import file
col-imp-titulo = Import into a database
col-imp-formatos = CSV, Excel (XLSX), Markdown or JSON
col-imp-elegir = Choose file
col-imp-leyendo = Reading the file…
col-imp-no-se-lee = This file cannot be read
col-imp-vacia = The file has no table
col-imp-columnas = Columns
col-imp-vista-previa = Preview
col-imp-cabecera = The first row is the header
col-imp-separador = Separator
col-imp-sep-coma = Comma
col-imp-sep-punto-coma = Semicolon
col-imp-sep-tab = Tab
col-imp-sep-barra = Vertical bar
col-imp-codificacion = Encoding
col-imp-hoja = Sheet
col-imp-detectado = Detected: { $d1 }
col-imp-destino = Destination of “{ $d1 }”
col-imp-nueva = New: { $d1 }
col-imp-existente = Into “{ $d1 }”
col-imp-ignorar = Don't import
col-imp-ejemplos = Examples: { $d1 }
col-imp-clave = Key column
col-imp-clave-ninguna = None: add new rows
col-imp-clave-ayuda = Rows with the same value are updated instead of duplicated
col-imp-nombre = Database name
col-imp-importar = Import · { $d1 }
col-imp-importando = Importing… { $d1 }%
col-imp-hecho = Done: { $d1 }
col-imp-actualizadas = { $d1 } updated
col-imp-sin-convertir = { $d1 } cells could not be converted: their text is in “(before) …”
col-imp-antes = (before) { $d1 }
col-imp-abrir = Open the database
col-imp-err-filas = More than 50,000 rows: split the file
col-imp-err-columnas = More than 200 columns
col-imp-err-escribir = The database could not be written
col-imp-err-permiso = You can only read this database
col-imp-restaurar = It is a full copy of a database: it is restored as is, with its views
col-imp-restaurar-boton = Restore
col-exp-titulo = Export
col-exp-vista = The current view · { $d1 }
col-exp-entera = The whole database · { $d1 }
col-exp-csv-det = For Excel or Sheets
col-exp-xlsx-det = Frozen header, real numbers and dates
col-exp-md-det = A table to paste into notes
col-exp-json = Full copy (JSON)
col-exp-json-det = Re-imports without losing anything
col-exp-tabla = To a chat table
col-exp-tabla-det = It is copied; the database stays as it is
col-exp-tabla-hecha = Table created in the chat
col-exp-error = Could not export
col-pegar-vacio = There is no table on the clipboard
col-pegar-hecho = Pasted: { $d1 } new, { $d2 } changed
col-pegar-confirmar = You are about to paste { $d1 } cells. Continue?
col-pegar-seguir = Paste
col-anadir-titulo = Add to a database
col-anadir-ninguna = You have no databases yet. Create one in Desk.
col-anadir-plantilla = Template: { $d1 }
col-anadir-sin-plantilla = No template
col-anadir-hecho = Added to “{ $d1 }”
col-anadir-error = Could not add
col-convertir = Convert to a database
col-convertir-copia = It is copied to a new database; the original stays as it is

## Colecciones PT10: IA (de strings_col_ia.xml de Android).
col-ia-crear = Create rows with AI
col-ia-rellenar = Fill in with AI
col-ia-titulo-rellenar = Fill in properties with AI
col-ia-con = { $d1 } · with { $d2 }
col-ia-servidor = PinDesk server
col-ia-comprobando = Checking the connection…
col-ia-sin-conexion = No connection
col-ia-sin-conexion-expl = AI needs the internet (DeepSeek, Claude or the PinDesk server). Connect and try again; meanwhile you can add rows by hand.
col-ia-sin-clave = AI key missing
col-ia-sin-clave-expl = Paste your { $d1 } key in Settings › Assistant, or sign in to PinDesk, to use AI.
col-ia-solo-lectura-expl = This database is read-only: AI can’t write to it.
col-ia-origen-pregunta = Where should the data come from?
col-ia-foto = Photo
col-ia-foto-sub = Take a photo or pick an image
col-ia-hacer-foto = Take photo
col-ia-elegir-imagen = Pick image
col-ia-pdf = PDF
col-ia-pdf-sub = Minutes, a bill of quantities or a list
col-ia-texto = Text or chat
col-ia-texto-sub = Paste text or use a chat’s messages
col-ia-pegar = Paste the text here: minutes, a drawing list, quantities…
col-ia-elegir-chat = Use a chat’s messages
col-ia-mensajes-de = Messages from “{ $d1 }”
col-ia-quitar-origen = Remove
col-ia-nada-sin-confirmar = Nothing is saved until you review and confirm.
col-ia-rellenar-info = Only empty properties are filled in. You can add a document to give the AI more to go on.
col-ia-proponer = Suggest rows
col-ia-proponer-valores = Suggest values
col-ia-leyendo = Reading “{ $d1 }” with { $d2 }…
col-ia-cancelar = Cancel
col-ia-revisar = Review before creating
col-ia-revisar-rellenar = Review before filling in
col-ia-se-enlazara = Will be linked to each row as its source
col-ia-descartar = Discard
col-ia-recuperar = Restore
col-ia-descartada = Discarded
col-ia-fila-n = Row { $d1 } of { $d2 }
col-ia-arreglado = Fixed from “{ $d1 }”
col-ia-no-vale = “{ $d1 }” isn’t valid: { $d2 }
col-ia-motivo-opcion = not one of the options
col-ia-motivo-numero = not a number
col-ia-motivo-largo = too long
col-ia-motivo-formato = wrong format for this type
col-ia-vacio-tocar = Empty · tap to type
col-ia-aceptar = OK
col-ia-quitar-valor = Clear value
col-ia-aviso-reparada = The answer had formatting errors and was repaired: check the values.
col-ia-aviso-cortada = The answer was cut off: some rows at the end may be missing.
col-ia-fallo-servicio = The AI service didn’t respond properly. Try again in a moment.
col-ia-fallo-ilegible = The AI’s answer couldn’t be read. Try again.
col-ia-fallo-sin-filas = The AI found nothing that fits this database.
col-ia-fallo-origen = This service can’t read that file. Try another one or paste the text.
col-ia-fallo-nada = There are no empty properties to fill in.
col-ia-pie = Created with AI from { $d1 }
col-ia-pie-rellenada = Filled in with AI from { $d1 }
col-ia-incluida = included
col-ia-editar = Edit
col-ia-cerrar = Close
col-ia-n-propuestas = { $n ->
    [one] { $n } suggested row · nothing is saved until you confirm
   *[other] { $n } suggested rows · nothing is saved until you confirm
}
col-ia-n-valores-propuestos = { $n ->
    [one] { $n } suggested value · nothing is saved until you confirm
   *[other] { $n } suggested values · nothing is saved until you confirm
}
col-ia-crear-n = { $n ->
    [one] Create { $n } row
   *[other] Create { $n } rows
}
col-ia-rellenar-n = { $n ->
    [one] Fill in { $n } value
   *[other] Fill in { $n } values
}
col-ia-n-arreglados = { $n ->
    [one] { $n } fixed
   *[other] { $n } fixed
}
col-ia-n-no-valen = { $n ->
    [one] { $n } invalid
   *[other] { $n } invalid
}
col-ia-aviso-ignoradas = { $n ->
    [one] { $n } item that isn’t part of this database was ignored.
   *[other] { $n } items that aren’t part of this database were ignored.
}
col-ia-aviso-no-validas = { $n ->
    [one] { $n } item that wasn’t a row was dropped.
   *[other] { $n } items that weren’t rows were dropped.
}
col-ia-aviso-recortadas = { $n ->
    [one] { $n } row was cut (200 max).
   *[other] { $n } rows were cut (200 max).
}
col-ia-aviso-fuera = { $n ->
    [one] { $n } unrequested value was ignored: existing values are never overwritten.
   *[other] { $n } unrequested values were ignored: existing values are never overwritten.
}
col-ia-hecho-creadas = { $n ->
    [one] { $n } row created with AI
   *[other] { $n } rows created with AI
}
col-ia-hecho-rellenadas = { $n ->
    [one] { $n } row filled in with AI
   *[other] { $n } rows filled in with AI
}
col-ia-rellenar-filas = { $n ->
    [one] For { $n } chosen row
   *[other] For { $n } chosen rows
}
col-win-imp-soltar = You can also drop the file onto the Desk.

## Colecciones (Android: strings_col_pt6d.xml)
col-graf-forma = Shape
col-graf-barras = Bars
col-graf-columnas = Columns
col-graf-anillo = Donut
col-graf-valor-de = Value: { $d1 }
col-graf-de-prop = Of: { $d1 }
col-graf-de = { $d1 } of { $d2 }
col-graf-titulo = { $d1 } by { $d2 }
col-graf-como-tabla = View as table
col-graf-como-grafico = View as chart
col-graf-categoria = Category
col-graf-barra = { $d1 }: { $d2 }
col-graf-barra-pct = { $d1 }: { $d2 } ({ $d3 })
col-graf-ver-filas = See the rows
col-graf-sin-eje = Choose in “View” the property that groups the chart

## Colecciones (Android: strings_col_galeria_calendario.xml)
col-cal-del-al = From { $d1 } to { $d2 }
col-cal-mes = Month
col-cal-semana = Week
col-cal-todo-el-dia = All day

## Colecciones (Android: strings_col_galeria_calendario.xml)
col-gal-ajuste = Fit
col-gal-encajar = Fit
col-gal-portada = Cover
col-gal-portada-imagen = First image
col-gal-portada-ninguna = No cover
col-gal-recortar = Crop
col-gal-tamano = Size
col-gal-tamano-g = Large
col-gal-tamano-m = Medium
col-gal-tamano-p = Small

## Colecciones (Android: strings_col_plantillas.xml)
col-pla-titulo = New row
col-pla-subtitulo = { $d1 } · choose a template
col-pla-por-defecto = Default
col-pla-resumen = { $d1 } and { $d2 }
col-pla-en-blanco = Blank
col-pla-en-blanco-desc = No properties filled in
col-pla-plantillas = Templates
col-pla-crear = Create row
col-pla-elegir = Choose template
col-pla-gestionar = Templates of { $d1 }
col-pla-nueva = New template
col-pla-nueva-nombre = New template
col-pla-editar = Edit template
col-pla-duplicar = Duplicate
col-pla-copia-de = { $d1 } (copy)
col-pla-borrar = Delete template
col-pla-marcar-defecto = Use as default in “{ $d1 }”
col-pla-quitar-defecto = Stop using as default
col-pla-nombre = Template name
col-pla-editando = You are editing the template “{ $d1 }”
col-pla-editando-desc = What you put here will appear in every new row created with it
col-pla-relativos = Relative values
col-pla-rel-hoy = Today
col-pla-rel-ahora = Now
col-pla-rel-yo = Me
col-pla-rel-esta-pagina = This page
col-pla-rel-ninguno = None
col-pla-rel-de = { $d1 }: { $d2 }
col-pla-terminar = Done
col-pla-ninguna = This database has no templates yet. Create one to fill in new rows with one tap.
col-pla-vista-enlazada = linked view
col-pla-opciones = Template options
col-pla-elegida = Selected
col-plc-titulo = New database
col-plc-subtitulo = Start blank or from a template
col-plc-en-blanco = Blank database
col-plc-en-blanco-desc = Only the title property
col-plc-mias = My templates
col-plc-con-ejemplos = With example rows
col-plc-crear = Create database
col-plc-guardar-como = Save as template
col-plc-guardar-titulo = Save the database as a template
col-plc-incluir-filas = Include the rows as examples
col-plc-guardada = Template saved: { $d1 }
col-plc-borrar = Delete template
col-plc-resumen = { $d1 } · { $d2 } · { $d3 }
col-pla-n-propiedades = { $d1 ->
    [one] { $d1 } property
   *[other] { $d1 } properties
}
col-pla-n-secciones = { $d1 ->
    [one] { $d1 } section
   *[other] { $d1 } sections
}
col-plc-n-vistas = { $d1 ->
    [one] { $d1 } view
   *[other] { $d1 } views
}

## Colecciones (Android: strings_col_pt6d.xml)
col-crono-fin-de = End: { $d1 }
col-crono-fin-rango = range of { $d1 }
col-crono-depende-de = Depends on: { $d1 }
col-crono-ninguna = none

## Colecciones (Android: strings_col_fila.xml)
col-fila-historial = History
col-com-del-bloque = Block comments
col-com-enviar = Send
col-com-escribir = Write a comment
col-com-reabrir = Reopen
col-com-resolver = Resolve
col-com-responder = Reply
col-com-vacio = This block has no comments.
col-hist-ayer = Yesterday
col-hist-hoy = Today
col-hist-bloque-borrado = Block deleted
col-hist-bloque-cambiado = Block changed
col-hist-bloque-nuevo = Block added
col-hist-borrada = Row deleted
col-hist-creada = Row created
col-hist-restaurada = Row restored
col-hist-choque = sync conflict
col-hist-este-aparato = this device
col-hist-recuperar = Restore this value
col-hist-vacio = No changes recorded on this device yet.
col-hist-valor = { $d1 }: { $d2 } → { $d3 }
col-com-n = { $d1 ->
    [one] { $d1 } comment
   *[other] { $d1 } comments
}

## Colecciones (Android: strings_col_fila.xml)
col-bloque-comentar = Comment

## Colecciones (Android: strings_col_pt6d.xml)
col-crono-cambiar-fechas = Change start and end
col-crono-inicio = Start
col-crono-fin = End
col-crono-sin-fin = Milestone (no end)
col-crono-campo-antes = { $d1 }: one day earlier
col-crono-campo-despues = { $d1 }: one day later

## Colecciones (Android: strings_col_plantillas.xml)
col-enl-insertar = View of another database
col-enl-insertar-desc = A live view of another database, with its own filter
col-enl-elegir-coleccion = Choose the database
col-enl-elegir-vista = Choose the view of “{ $d1 }”
col-enl-sin-colecciones = No databases yet. Create one in Desk.
col-enl-limite = At most 10 linked views per page
col-enl-no-disponible = Database unavailable (no access or deleted)
col-enl-cargando = Loading…
col-enl-vacia = No rows match the filter
col-enl-ver-todas = See all · { $d1 }
col-enl-nueva-fila = New row in { $d1 }
col-enl-opciones = Linked view options
col-enl-cambiar-vista = Change view
col-enl-editar-filtro = Edit filter
col-enl-altura = Height
col-enl-quitar = Remove from this page
col-enl-quitar-desc = The database is not changed
col-enl-descripcion = Linked view of { $d1 }, { $d2 }, { $d3 }
col-enl-proximos = Next 30 days
col-enl-todas = All
col-enl-aviso-prestada = This page’s view: changing it does not change the database
col-enl-hoy = Today
col-enl-manana = Tomorrow

## Colecciones (Android: strings_col_plantillas.xml)
col-plt-grupo-obra = Construction (architecture & engineering)
col-plt-grupo-estudios = Studies
col-plt-p-id = ID
col-plt-p-estado = Status
col-plt-p-responsable = Owner
col-plt-p-obra = Project
col-plt-v-todos = All
col-plt-v-por-estado = By status
col-plt-v-calendario = Calendar
col-plt-o-pendiente = Pending
col-plt-o-en-curso = In progress
col-plt-planos-nombre = Drawing register
col-plt-planos-desc = Drawings by discipline, revision and issue status
col-plt-planos-p-titulo = Number and title
col-plt-planos-p-disciplina = Discipline
col-plt-planos-p-revision = Revision
col-plt-planos-p-entrega = Due
col-plt-planos-p-archivo = File
col-plt-planos-o-borrador = Draft
col-plt-planos-o-revision = In review
col-plt-planos-o-emitido = Issued
col-plt-planos-o-anulado = Void
col-plt-planos-o-arquitectura = Architecture
col-plt-planos-o-estructura = Structure
col-plt-planos-o-instalaciones = MEP
col-plt-planos-t-nuevo = New drawing
col-plt-planos-s-cambios = Changes in this revision
col-plt-planos-s-observaciones = Notes
col-plt-planos-e1 = A-101 Ground floor plan
col-plt-planos-e2 = A-201 Elevations
col-plt-planos-e3 = E-102 First floor slab
col-plt-planos-e4 = I-301 Drainage
col-plt-rfi-nombre = Requests for information (RFI)
col-plt-rfi-desc = Questions to the designer or site manager, with deadline and answer
col-plt-rfi-p-pregunta = Question
col-plt-rfi-p-dirigida = Addressed to
col-plt-rfi-p-plazo = Deadline
col-plt-rfi-p-respuesta = Answer
col-plt-rfi-o-abierta = Open
col-plt-rfi-o-respondida = Answered
col-plt-rfi-o-cerrada = Closed
col-plt-rfi-v-abiertas = Open
col-plt-rfi-t-nueva = Request for information
col-plt-rfi-s-pregunta = Question
col-plt-rfi-s-respuesta = Answer
col-plt-rfi-s-documentos = Documents
col-plt-rfi-e1 = Foundation level at grid line 4?
col-plt-rfi-e2 = Roof waterproofing type
col-plt-rfi-e3 = MEP penetration through beam V-12
col-plt-rfi-e4 = North façade finish
col-plt-rfi-r2 = Bitumen membrane with gravel ballast
col-plt-rfi-r4 = Light grey composite panel, as approved sample
col-plt-inc-nombre = Site issues
col-plt-inc-desc = Snags with priority, area, owner and photos
col-plt-inc-p-descripcion = Description
col-plt-inc-p-prioridad = Priority
col-plt-inc-p-zona = Area
col-plt-inc-p-limite = Due date
col-plt-inc-p-fotos = Photos
col-plt-inc-o-resuelta = Resolved
col-plt-inc-o-alta = High
col-plt-inc-o-media = Medium
col-plt-inc-o-baja = Low
col-plt-inc-v-urgentes = Urgent
col-plt-inc-t-nueva = Issue
col-plt-inc-s-que = What is wrong
col-plt-inc-s-fotos = Photos
col-plt-inc-s-solucion = Fix
col-plt-inc-e1 = Crack in block wall
col-plt-inc-e2 = Seal pipe penetrations
col-plt-inc-e3 = Finish parapet copings
col-plt-inc-e4 = Paint columns
col-plt-inc-z1 = Ground floor, grid B
col-plt-inc-z2 = Plant room
col-plt-inc-z3 = Roof
col-plt-inc-z4 = Car park
col-plt-actas-nombre = Site meeting minutes
col-plt-actas-desc = Visits and meetings with date, attendees and decisions
col-plt-actas-p-titulo = Title
col-plt-actas-p-fecha = Date
col-plt-actas-p-tipo = Type
col-plt-actas-p-asistentes = Attendees
col-plt-actas-p-acuerdos = Decisions
col-plt-actas-p-firmada = Signed
col-plt-actas-o-semanal = Weekly
col-plt-actas-o-extraordinaria = Special
col-plt-actas-o-recepcion = Handover
col-plt-actas-v-recientes = Recent
col-plt-actas-t-semanal = Weekly visit
col-plt-actas-t-recepcion = Handover inspection
col-plt-actas-s-asistentes = Attendees and weather
col-plt-actas-s-trabajos = Progress of works
col-plt-actas-s-acuerdos = Decisions
col-plt-actas-s-estancias = Room-by-room check
col-plt-actas-s-cocina = Kitchen
col-plt-actas-s-banos = Bathrooms
col-plt-actas-s-dormitorios = Bedrooms
col-plt-actas-e1 = Weekly visit no. 12
col-plt-actas-e2 = Weekly visit no. 13
col-plt-actas-e3 = Meeting with the client
col-plt-actas-e4 = Partial handover of ground floor
col-plt-actas-a1 = First floor partition setting-out approved
col-plt-actas-a3 = Window delivery brought forward one week
col-plt-asig-nombre = Courses
col-plt-asig-desc = Term, teachers, credits and grades
col-plt-asig-p-nombre = Course
col-plt-asig-p-cuatrimestre = Term
col-plt-asig-p-profesor = Teacher
col-plt-asig-p-creditos = Credits
col-plt-asig-p-nota = Grade
col-plt-asig-p-aula-virtual = Course page
col-plt-asig-o-primero = First
col-plt-asig-o-segundo = Second
col-plt-asig-o-cursando = Taking
col-plt-asig-o-aprobada = Passed
col-plt-asig-t-nueva = Course
col-plt-asig-s-temario = Syllabus
col-plt-asig-s-evaluacion = Assessment
col-plt-asig-s-apuntes = Notes
col-plt-asig-e1 = Calculus I
col-plt-asig-e2 = Physics II
col-plt-asig-e3 = Technical drawing
col-plt-asig-e4 = Art history
col-plt-trab-nombre = Assignments
col-plt-trab-desc = What is due, when and how it is going
col-plt-trab-p-titulo = Assignment
col-plt-trab-p-entrega = Due
col-plt-trab-p-en-grupo = Group work
col-plt-trab-p-enlace = Link
col-plt-trab-o-por-empezar = Not started
col-plt-trab-o-entregado = Submitted
col-plt-trab-t-nuevo = Assignment
col-plt-trab-s-enunciado = Brief
col-plt-trab-s-borrador = Draft
col-plt-trab-s-entregado = Submitted
col-plt-trab-e1 = Lab report
col-plt-trab-e2 = Final project model
col-plt-trab-e3 = Unit 3 exercises
col-plt-trab-e4 = Essay on the Renaissance
col-plt-exa-nombre = Exams
col-plt-exa-desc = Dates, rooms, topics and how your revision is going
col-plt-exa-p-examen = Exam
col-plt-exa-p-fecha = Date
col-plt-exa-p-aula = Room
col-plt-exa-p-tipo = Type
col-plt-exa-p-temas = Topics
col-plt-exa-p-preparacion = Revision
col-plt-exa-o-parcial = Midterm
col-plt-exa-o-final = Final
col-plt-exa-o-recuperacion = Resit
col-plt-exa-o-sin-empezar = Not started
col-plt-exa-o-repasando = Revising
col-plt-exa-o-listo = Ready
col-plt-exa-v-proximos = Upcoming
col-plt-exa-t-nuevo = Exam
col-plt-exa-s-temas = Topics covered
col-plt-exa-s-dudas = Questions
col-plt-exa-s-resumen = Summary
col-plt-exa-e1 = Calculus I midterm
col-plt-exa-e2 = Physics II final
col-plt-exa-e3 = Technical drawing: plates
col-plt-exa-e4 = Art history resit
col-plt-exa-t1 = Limits, derivatives and integrals
## Base de datos rapida (Android 0.287.0, Ajustes › Rendimiento)
almacen-rapida-titulo = Fast database
almacen-rapida-desc = Your messages are also saved in a faster database. If something goes wrong, you can go back to the previous storage: nothing is lost.
almacen-rapida-activa = Fast database: active
almacen-rapida-migrando = Fast database: migrating { $porcentaje } %
almacen-rapida-espera = Fast database: waiting ({ $motivo })
almacen-motivo-apagada = turned off
almacen-motivo-sin-espacio = not enough space
almacen-motivo-comprobando = checking
almacen-motivo-reintento = will retry later
almacen-rapida-volver = Go back to the previous storage
almacen-rapida-activar = Turn on the fast database
almacen-rapida-ocupa = Uses { $mb } MB
almacen-rapida-confirmar-titulo = Go back to the previous storage?
almacen-rapida-confirmar-texto = The fast database will be deleted and its space freed. Your messages stay in the previous storage: nothing is lost.
## Mesa v3: portada, Inbox y «Anadir a una base» (Android 0.288.0, strings_mesa_inbox.xml)
mesa-inbox = Inbox
mesa-inbox-todo-lo-de = Everything in your chats · { $d1 }
mesa-inbox-tarjeta-vacia = Photos, documents, audio and links from your chats will appear here.
mesa-inbox-p-archivo = File
mesa-inbox-p-enlace = Link
mesa-inbox-tipo-foto = Photo
mesa-inbox-tipo-video = Video
mesa-inbox-tipo-documento = Document
mesa-inbox-tipo-audio = Audio
mesa-inbox-tipo-enlace = Link
mesa-inbox-nota-de-voz = Voice note
mesa-inbox-v-todo = All
mesa-inbox-v-fotos = Photos
mesa-inbox-v-documentos = Documents
mesa-inbox-v-audios = Audio
mesa-inbox-v-enlaces = Links
mesa-inbox-v-sin-clasificar = Unsorted
mesa-inbox-sin-clasificar-ayuda = Unsorted: what isn’t in any database yet.
mesa-inbox-chat-x = Chat: { $d1 }
mesa-inbox-base-x = Database: { $d1 }
mesa-inbox-chat-todos = Chat: all
mesa-inbox-chat-sin-nombre = Unnamed chat
mesa-inbox-buscar = Search Inbox
mesa-inbox-recientes = Newest
mesa-inbox-antiguos = Oldest
mesa-inbox-hoy = Today
mesa-inbox-ayer = Yesterday
mesa-inbox-dia-n = { $d1 } · { $d2 }
mesa-inbox-vacio = Nothing here yet. Photos, documents, audio and links from your chats will appear automatically.
mesa-inbox-nada = Nothing matches these filters.
mesa-inbox-elegir-varios = Select several
mesa-inbox-elegir-todo = Select all
mesa-inbox-salir-eleccion = Clear selection
mesa-inbox-ver-en-chat = View in chat
mesa-inbox-anadir-a-base = Add to a database…
mesa-tus-bases = Your databases
mesa-sin-bases-titulo = You don’t have any databases yet
mesa-sin-bases-texto = Create one to organize photos, documents and audio from your chats in a table, with the columns you want.
mesa-nueva-base = New database
mesa-nada-sale = Nothing leaves your chats: a database only links the files, which stay in their conversation.
mesa-ninguna-base = No database with that name.
mesa-buscar-en-inbox = Search for “{ $d1 }” in Inbox
mesa-mas-vistas = More views of your data
mesa-mas-vistas-texto = They’re built automatically from what’s already in your chats.
mesa-mas-vistas-tambien = Also in Inbox
mesa-mas-vistas-ninguna = There are no more views.
mesa-hoja-sin-bases = You don’t have any databases yet. Create one right here.
mesa-como-anadirlos = How to add them
mesa-a-fila-existente = To an existing row
mesa-explica-filas-nuevas = Each file becomes a row with its name as the title. They stay in their chat.
mesa-explica-fila-existente = They’re linked to the row you choose. They stay in their chat.
mesa-buscar-fila = Search for a row
mesa-base-sin-filas = This database has no rows yet.
mesa-fila-sin-titulo = Untitled
mesa-no-se-pudo-anadir = Couldn’t add. Try again.
mesa-selector-titulo = Choose from Inbox
mesa-n-elementos = { $d1 ->
    [one] { $d1 } item
   *[other] { $d1 } items
}
mesa-n-fotos = { $d1 ->
    [one] { $d1 } photo
   *[other] { $d1 } photos
}
mesa-n-documentos = { $d1 ->
    [one] { $d1 } document
   *[other] { $d1 } documents
}
mesa-n-audios = { $d1 ->
    [one] { $d1 } audio
   *[other] { $d1 } audio
}
mesa-n-enlaces = { $d1 ->
    [one] { $d1 } link
   *[other] { $d1 } links
}
mesa-inbox-de-n-chats = { $d1 ->
    [one] Everything in your chats · { $d1 } chat
   *[other] Everything in your chats · { $d1 } chats
}
mesa-inbox-n-elegidos = { $d1 ->
    [one] { $d1 } selected
   *[other] { $d1 } selected
}
mesa-anadir-n-a = { $d1 ->
    [one] Add { $d1 } item to…
   *[other] Add { $d1 } items to…
}
mesa-anadir-n = { $d1 ->
    [one] Add { $d1 }
   *[other] Add { $d1 }
}
mesa-n-filas-nuevas = { $d1 ->
    [one] { $d1 } new row
   *[other] { $d1 } new rows
}
mesa-resumen-y-mas = { $d1 ->
    [one] { $d1 } and { $d2 } more
   *[other] { $d1 } and { $d2 } more
}
mesa-anadidos-a = { $d1 ->
    [one] { $d1 } item added to “{ $d2 }”
   *[other] { $d1 } items added to “{ $d2 }”
}
## Mesa v3: la tabla (Android 0.288.0, strings_col_tabla_v3.xml)
col-tabla-adjuntar = Attach
col-tabla-mas-archivos = +{ $d1 } more
col-tabla-ordenar = Sort
col-tabla-filtrar = Filter
col-tabla-orden-manual = Manual order
col-tabla-orden-manual-desc = Drag rows by their handle
col-tabla-quitar-orden = Remove the sort
col-tabla-mas-orden = More sorting options…
col-tabla-pasar-a-manual = Switch to manual order
col-tabla-fila-movida = Row moved: “{ $d1 }”
col-tabla-columna-de-tipo = { $d1 } column
col-tabla-orden-antiguas = Sort: oldest first
col-tabla-orden-recientes = Sort: newest first
col-tabla-orden-menor = Sort: lowest to highest
col-tabla-orden-mayor = Sort: highest to lowest
col-tabla-orden-az = Sort: A → Z
col-tabla-orden-za = Sort: Z → A
col-tabla-ocultar-en-vista = Hide in this view
col-tabla-eliminar-propiedad = Delete property
col-tabla-eliminar-titulo = Delete “{ $d1 }”?
col-tabla-eliminar-texto = It is removed from every row and view, along with its contents. You can undo it right after.
col-tabla-eliminar = Delete
col-tabla-vacia-titulo = Fill the database from your chats
col-tabla-vacia-texto = Create rows by hand or bring photos and documents from the Inbox: each one can be a new row.
col-tabla-anadir-inbox = Add from Inbox
## Mesa v3: bases, archivos y visor (Android 0.288.0, strings_mesa_bases.xml)
mesa-b-a-la-papelera = Move to trash
mesa-b-adjuntar = Attach
mesa-b-anadir-descripcion = Add a description
mesa-b-anadir-propiedad = Add property
mesa-b-archivo-no-esta = The file is not on this device yet
mesa-b-borrada = “{ $d1 }” is in the trash. You can restore it from “New database”.
mesa-b-borrar = Delete database
mesa-b-borrar-texto = It moves to the trash with its rows and views, and you can restore it. Linked files stay in their chats.
mesa-b-borrar-titulo = Delete “{ $d1 }”?
mesa-b-cambiar-icono = Change icon
mesa-b-chat = Chat
mesa-b-chat-x = Chat: { $d1 }
mesa-b-como-empezar = How to start
mesa-b-con-plantilla = Or from a template
mesa-b-crear-base = Create database
mesa-b-descripcion = Description
mesa-b-descripcion-opcional = Description (optional)
mesa-b-duplicada = Copy created: “{ $d1 }”
mesa-b-duplicar = Duplicate database
mesa-b-editar-descripcion = Edit description
mesa-b-elegir-inbox = Choose from Inbox
mesa-b-en-blanco = Blank
mesa-b-en-blanco-desc = A table with Name, Files, Due date and Status. Change or add columns whenever you like.
mesa-b-escuchar = Listen
mesa-b-est-en-curso = In progress
mesa-b-est-entregado = Delivered
mesa-b-est-nuevo = New
mesa-b-est-pendiente = Pending
mesa-b-mas-plantillas = More templates
mesa-b-no-se-pudo = Couldn’t attach
mesa-b-origen-borrado = The original is no longer in the chat
mesa-b-papelera = Database trash
mesa-b-pegar-enlace = Paste a link
mesa-b-pl-documentos = Documents
mesa-b-pl-documentos-desc = Type, tags and date
mesa-b-pl-entregas = Deliveries
mesa-b-pl-entregas-desc = Date and board by status
mesa-b-pl-fotos = Photos
mesa-b-pl-fotos-desc = Opens as a gallery
mesa-b-pl-recibos = Receipts
mesa-b-pl-recibos-desc = Amount and “Paid”
mesa-b-prop-archivos = Files
mesa-b-prop-entrega = Due date
mesa-b-prop-estado = Status
mesa-b-prop-etiquetas = Tags
mesa-b-prop-fecha = Date
mesa-b-prop-importe = Amount
mesa-b-prop-pagado = Paid
mesa-b-prop-tipo = Type
mesa-b-quitado = Removed from { $d1 }. The file was not deleted.
mesa-b-quitar-de = Remove from { $d1 }
mesa-b-renombrar = Rename
mesa-b-restaurar = Restore
mesa-b-sin-archivos = No files
mesa-b-sin-filas-que-vincular = There are no other rows to link.
mesa-b-tipo-contrato = Contract
mesa-b-tipo-factura = Invoice
mesa-b-tipo-informe = Report
mesa-b-tipo-presupuesto = Quote
mesa-b-ver-archivo = View file
mesa-b-ver-en-chat = View in chat
mesa-b-vinculado-con = Linked to
mesa-b-vinculado-con-base = Linked to { $d1 }
mesa-b-vincular-con = Link to
mesa-b-vincular-otra = Link to another row
mesa-b-vista-galeria = Gallery
mesa-b-vista-tabla = Table
mesa-b-vista-tablero = Board
mesa-b-ya-estaban = They were already attached
mesa-b-papelera-n = { $d1 ->
    [one] Trash ({ $d1 } database)
   *[other] Trash ({ $d1 } databases)
}
## Papelera: lo que usa una base (Android 0.288.0, strings_borrados.xml)
borr-en-uso-titulo = Not everything was deleted
borr-en-uso = “{ $d1 }” was not deleted: it is in use in the database “{ $d2 }”. Remove it from there and you can delete it forever.
borr-en-uso-mas = And { $d1 } more in use.
borr-no-se-vacio = The trash could not be fully emptied: what your databases use could not be checked or put back in place. Nothing was lost and it will be tried again.
mesa-win-del-equipo = Files from this PC…
mesa-win-sin-enlace = There is no copied link
mesa-win-quitar-icono = Remove icon
mesa-b-para-siempre-titulo = Delete “{ $d1 }” forever?
mesa-b-para-siempre-texto = The database, its rows and its notes disappear from all your devices. You won’t be able to restore it from here. Files that are still in a chat or in another database aren’t touched.
mesa-b-borrada-para-siempre = “{ $d1 }” was deleted forever
mesa-b-no-borrada = Couldn’t delete “{ $d1 }”. Nothing was lost.

svr-ultima-vuelta = Last round: { $rato }
svr-cortada = (interrupted)
svr-milisegundos = { $n } ms
svr-segundos = { $n } s
svr-fase-saludo = Greeting
svr-fase-catalogo = Catalog
svr-fase-inventario = Inventories
svr-fase-diferencias = Differences
svr-fase-aplicar = Apply messages
svr-fase-archivos = Files
svr-fase-cerrar = Closing
svr-chats = { $chats } chats · { $quietos } unchanged · { $parciales } by differences · { $huecos } in full after a gap
svr-archivos = { $leidos } files read ({ $megas } MB) · { $recordados } remembered

mesa-b-duplicada-sin = { $d1 ->
    [one] { $d1 } item couldn’t be copied
   *[other] { $d1 } items couldn’t be copied
}
mesa-b-sin-archivo = Added to “{ $d1 }”, but the file “{ $d2 }” is missing: it could not be copied
mesa-b-no-copiados = Could not copy: { $d1 }
sinc-danado = “{ $archivo }”, from the chat “{ $chat }”, is damaged on this computer and is not being sent. It is repaired when you sync with a device that has a good copy.
sinc-danado-suelto = “{ $archivo }” is damaged on this computer and is not being sent. It is repaired when you sync with a device that has a good copy.
sinc-danado-chat = The chat “{ $chat }” is not syncing: its proyecto.json is damaged or cannot be read. The other chats work as usual.
sinc-danados-mas = And { $n } more
arc-cambiaron = Not archived because they changed in the meantime: { $n }. Try again.
horario-no-leido = The timetable could not be read. Nothing was changed; try again.
col-tipo-boton = Button
col-tipo-lugar = Place
col-tipo-elige = Select a type
col-tipo-buscar = Search types
col-tipo-ninguno = No type has that name.
col-tipo-rollup-explica = Counts, sums or shows data from related rows
col-tipo-rollup-falta = Add a Relation property first
col-tabla-cambiar-tipo = Change type
col-rel-esta-base = This database
col-rollup-propiedad = Property
col-boton-texto = Button text
col-boton-confirmar = Ask for confirmation
col-boton-anadir = Add action
col-boton-poner = Set a value
col-boton-crear = Create a row
col-boton-abrir = Open a link
col-boton-sin-url = Needs a URL property
col-boton-en = In
col-boton-anadir-valor = Add value
col-boton-valor = Value
col-boton-esta-fila = This row
col-boton-elegir = Choose a value…
col-boton-hacer = Run
col-boton-hecho = Done
col-boton-pregunta = Run this button’s actions?
col-boton-pregunta-en = Run this button’s actions on “{ $d1 }”?
col-boton-nada = Nothing was done
col-boton-no-abre = The link couldn’t be opened.
col-boton-m-sin-acciones = This button has no actions. Add them by editing the property.
col-boton-m-borrada = Deleted property
col-boton-m-tipo = The property is no longer of the type the button uses
col-boton-m-opcion = The option the button sets was deleted
col-boton-m-valor = The value isn’t valid or hasn’t been chosen
col-boton-m-base = The database is no longer available
col-boton-m-permiso = You don’t have permission to edit this database
col-boton-m-enlace = This row has no link
col-boton-m-desconocida = Action from a newer version of the app
col-lugar-pista = Name, address, link or coordinates
col-lugar-quitar = Remove the coordinates
col-lugar-usar = Use my location
col-lugar-buscando = Finding your location…
col-lugar-abrir = Open in maps
col-boton-al-pulsar = When clicked
col-boton-m-plantilla = The button does nothing in a template: there is no row
col-lugar-no = Couldn’t get your location. Turn it on in Windows Settings › Privacy & security › Location, also for desktop apps.
col-lugar-pregunta = PinDesk will ask Windows for this computer’s location and save its coordinates in this cell.
col-rel-con = Related to
col-rollup-calculo = Calculation
col-rollup-filas = The related rows
col-rollup-mostrar = Show the values
col-rel-fija = The database is chosen when the property is created: its related rows belong to it. To relate to another one, create another property.
col-conversion-cambian = Values whose text changes: { $d1 }. The original is kept in “{ $d2 }”.
