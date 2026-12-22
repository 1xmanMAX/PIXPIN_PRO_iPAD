# Checklist: lo de Windows en el Mac

Cada commit de Windows (`origin/main` de PIXPIN_PRO_WINDOWS, sin las
fusiones) y su estado en el Mac. Se revisa cada media hora: lo nuevo entra
aquí abajo, se porta y se marca. El último commit de Windows revisado está
en `windows-portado.txt`.

- `[x]` hecho en el Mac
- `[n]` llega con el núcleo (Rust compartido), sin interfaz propia
- `[ ]` pendiente
- `[-]` no aplica en el Mac (solo Windows)

## Windows 0.25.16–0.25.21 (7051f5e..d3ca82e)

- [x] 87d79ee6 Hojas, Editar fuera y fechas de 0.280 (fotos y PDF se editan fuera)
- [ ] 5d7ac779 Asistente: modo Estudio, ir al ejercicio del tema y guardar/apuntar
- [n] 4862174b Agente: páginas del lector, de_voz y prompts con idiomas mezclados
- [n] d251de6d Sincro por trozos (trozos1)
- [ ] e766ffbd Tareas de Android 0.280–0.282 (voz, adjuntos, cómo avisar, grupos y archivados)
- [ ] 0b005076 Navegador: sin anuncios, página en PDF al chat, vídeo a pantalla completa
- [n] b69f9653 Sincro por trozos: previas JPEG en los manifiestos
- [ ] f10f2759 Imágenes de la sincro por trozos en pantalla (previa, «pásala delante», «Llegando 40 %»)
- [ ] c781e4f6 Imágenes rápidas: escalera de tamaños y caché de previas de 150 MB
- [ ] 2c79041f GIF animados en el chat, la galería y su visor
- [-] ee76e64a «Modo ligero» del móvil = «Ahorro de energía» del PC
- [n] 26b7dbe9 Chats largos: el cuaderno grande en varios hilos
- [ ] a6992fea Asistente de estudio: «Marcar zona» y «guárdalo»
- [x] db5a3b72 «abre ChatGPT» abre su web (en el navegador del Mac)
- [-] 34cd6710 Manual de la sincro (documentación)
- [ ] 8e846557 Navegador: guardar la página en HTML y los PDF de la web al lector
- [ ] befd6f7d Navegador: micrófono por sitio y ventanas de inicio de sesión propias
- [ ] 918d926d Visores: «Editar» en la barra de los propios visores
- [-] 233d1076 Versión 0.25.16
- [-] e56dab92 Visores: la caja de buscar bajo la pastilla «Abrir con» (Win32)
- [-] 27f5e020 Ajustes: rueda del panel táctil al píxel (Win32)
- [n] ade85036 Pedidos: anadir_subtarea
- [ ] dd25aa98 Tareas: la cabecera y la caja de apuntar de Android
- [-] 3cd1ddc9 Auditoría de Tareas (documentación)
- [-] f7796fed Ajustes: nombre de las tarjetas con dibujo (ajustes pintados de Windows)
- [-] 934c53bd Ajustes dentro del chat: atrás (en el Mac, Ajustes es su ventana)
- [-] 062c55e8 Chat «Asistente»: su título abre sus ajustes dentro del chat
- [n] 7e589007 Lienzo: medida de la apertura y lienzos ya leídos
- [-] fa80c242 Chat «Asistente»: el título según la edición
- [ ] e358b279 Lienzo: abre sin esperar a las fotos y reabre lo ya leído
- [-] eeb41575 Paleta de las ventanas de Windows con el tema
- [ ] fbafea84 Ajustes: explicaciones cortas y «Opciones avanzadas» plegadas
- [x] 7736949e Funciones: fuera «Abrir un archivo» de la rejilla
- [n] 45aaf4fb Cuaderno: el papel de Android en el motor
- [-] dad957af Ventanas de las funciones con el tema del chat (Windows)
- [-] 3415b9dc Tema del chat en más ventanas (Windows)
- [ ] de727cc9 Cuaderno: elegir el papel al crear un cuaderno
- [-] 96e40149 Ventanitas de voz: contraste (Windows)
- [ ] 7e14a5c6 Cuaderno: el modo de solo hojas en el editor
- [-] 001a774b Sincronizar y Estudiar la clase con el día/noche del chat (Windows)
- [-] 495de017 Versión 0.25.17
- [n] c0cf42ef IAs al lado: lógica pura (luego quitado en Windows)
- [ ] b8d50fb9 Tareas: grupos de un solo uso vacíos se archivan solos
- [-] dae3dda1 IAs al lado de los visores (quitado en fbaf0fd8)
- [-] 1aee74e9 IAs al lado: clippy
- [x] 27904d70 Sincronizar: quitar del grupo los aparatos que ya no se usan
- [x] df6c7cf2 Barra inferior de la lista de chats (Windows): en el iPad y el iPhone, `BarraInferiorIPad.swift`
- [-] 023480c7 Versión 0.25.18
- [-] fbaf0fd8 Quitar «IAs al lado de los visores»
- [-] 4c66b502 Versión 0.25.19
- [x] bf7910b6 Barra inferior flotante (Windows): en el iPad y el iPhone, `BarraInferiorIPad.swift`
- [-] 2333ce93 Lector de PDF de Windows: primera hoja sin esperar
- [ ] 4cfbc29a Visor de PDF: el libro abierto (solo texto, como un EPUB)
- [-] 06d851c5 Paseo 3D con el ratón de juego (Win32)
- [x] 0480efed Tareas: la campana con Programadas (secciones en el popover)
- [ ] a5e7701e Visor de PDF: barra lateral de los marcos (miniaturas, ir, ordenar, sacar)
- [-] 666db1e8 Visores: fuera lo repetido de los «⋮» (menús de Windows)
- [x] 6e5054f3 Chats: el Asistente fuera de la lista con la barra inferior (Windows): en el iPad y el iPhone, `BarraInferiorIPad.swift`
- [ ] 716218c5 Visores: «Abrir con…» también en fotos, vídeos y audio
- [x] e0f5b009 Sincronizar: los aparatos duplicados se ven y se quitan
- [-] 76ef9d67 Versión 0.25.20
- [x] 8d54e877 Usuario dentro de Ajustes (barra inferior de Windows): en el iPad y el iPhone, `BarraInferiorIPad.swift`
- [ ] 1a81db3e Pin anotado: el punto del lápiz pegado al borde del pin
- [x] 8b826636 Marcar texto: «rodear»
- [ ] 36e192f9 Lienzo: claro u oscuro y ajustes en la barra de arriba
- [-] 6754db5e Auditoría de los menús de los visores (documentación)
- [x] f94ab416 Archivar chats
- [ ] 9e6e1109 Tareas: la hoja del chat sin iconos, menú con clic derecho y subtarea en la elegida
- [x] 9a74b9fe Al abrir, el chat (vuelve una vez a los chats)
- [x] 96a1fac6 Bandeja temporal
- [-] d3ca82ee Versión 0.25.21
