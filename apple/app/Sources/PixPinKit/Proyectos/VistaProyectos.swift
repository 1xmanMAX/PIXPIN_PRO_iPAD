// **La seccion Proyectos**: la lista de chats a la izquierda y el chat a la
// derecha, como la ventana de Proyectos de Windows (`ventana_chat.rs`, el
// chat de estilo Telegram) y el Mac (`Vistas.swift`, `ListaProyectos.swift`).
//
// - Arriba de la lista, el interruptor Chat · Funciones (Windows 768b73f:
//   Funciones, `FuncionesDeLaLista.swift`, se pone en el sitio de la lista).
// - La lista: el boton redondo dorado de sincronizar (Tareas, la galeria y
//   el timeline pasaron a la pestana Funciones, Windows a274ac0), el
//   que gira mientras se sincroniza (`Sincro/GiroDeSincronizar.swift`,
//   Windows 0470294), el buscador en capsula, las filas de 62 con el avatar
//   de 46 y su foto (`Chat/FotoDelChat.swift`, Windows 22bf4dc), la ultima
//   linea y los sin leer; abajo, los archivados, la seccion «Mensajes» de
//   buscar en todos los chats (`Chat/BuscarEnTodosLosChats.swift`, Windows
//   d106969) y el boton redondo de proyecto nuevo (54) abajo a la derecha.
// - El chat, sobre su papel (`Chat/VistaChat.swift`).
// - Estrecho (el iPad en vertical con la barra lateral, Split View, Slide
//   Over): o la lista o el chat, con la flecha para volver, como el movil.
//
// El chat abierto es `Navegacion.compartida.chatAbierto`: Buscar, el
// timeline o un enlace lo cambian y aqui se ve (y `saltoAMensaje` lo
// atiende el chat).

import PhotosUI
import PixPinCore
import SwiftUI

public struct VistaProyectos: View {
    @ObservedObject var almacen: Almacen
    @ObservedObject private var nav = Navegacion.compartida
    /// El ancho de la lista (se recuerda; 260 a 540, como Windows).
    @AppStorage("proyectos.anchoLista") private var anchoLista: Double = 340
    @State private var anchoAlEmpezar: Double?
    /// No caben lista y chat (medido): se ve como el movil.
    @State private var estrechoMedido = false
    /// Compacto (el iPhone, Slide Over): siempre como el movil, desde el
    /// primer fotograma (sin esperar a medir).
    @Environment(\.horizontalSizeClass) private var clase
    /// No caben lista y chat: se ve como el movil.
    private var estrecho: Bool { estrechoMedido || clase == .compact }
    /// En el iPhone, el chat abierto ocupa la pantalla entera: sin la barra
    /// de navegacion (la cabecera del chat ya lleva la flecha) ni las pestanas.
    private var chatAPantallaEntera: Bool { clase == .compact && nav.chatAbierto != nil && !enFunciones }
    /// El proyecto que se va a borrar, mientras se pregunta.
    @State private var aBorrar: FichaChat?
    @ObservedObject private var logos = LogosProyecto.compartidos
    /// La hoja de la foto del chat (`Chat/FotoDelChat.swift`): la pide el
    /// menu de la fila.
    @ObservedObject private var pideFoto = PeticionDeFoto.compartida
    /// El proyecto al que se le cambia el nombre, y lo escrito.
    @State private var aRenombrar: FichaChat?
    @State private var nombreNuevo = ""
    /// La pestana Funciones del interruptor, en el sitio de la lista
    /// (`FuncionesDeLaLista`, Windows 768b73f).
    @State private var enFunciones = false

    public init(almacen: Almacen) { self.almacen = almacen }

    public var body: some View {
        HStack(spacing: 0) {
            // Estrecha, como el movil: o la lista o el chat (con ← para
            // volver). Con Funciones puesta, la rejilla ocupa la pantalla
            // entera, como en Windows.
            if !estrecho || nav.chatAbierto == nil || enFunciones {
              VStack(spacing: 0) {
                // El interruptor Chat · Funciones (Windows c687285 y 768b73f).
                InterruptorChatFunciones(funciones: $enFunciones)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 6)
                    .background(Paleta.proyectos.lista)
                ListaProyectos(almacen: almacen, elegido: $nav.chatAbierto) { chat in
                    // Compartir con formatos: sus hojas en PDF, HTML, PNG...,
                    // los originales y el proyecto entero como `.pixpin`.
                    Button { HojaCompartir.abrir(.proyectos([chat]), almacen: almacen) } label: {
                        Label("Compartir…", systemImage: "square.and.arrow.up")
                    }
                    // «Cambiar foto del chat…» sustituye a «Poner imagen de
                    // logo…» (Windows 22bf4dc; esta en `ListaProyectos`). Un
                    // logo viejo de este aparato aun se puede quitar.
                    if !chat.esAsistente, logos.tiene(chat.id) {
                        Button {
                            _ = Task<Void, Never> { await logos.quitar(chat.id, nucleo: almacen.nucleo) }
                        } label: { Label("Quitar imagen de logo", systemImage: "circle.slash") }
                    }
                    if !chat.esGuardados, !chat.esAsistente {
                        // Cambiar el nombre y archivar (Windows,
                        // `ventana_chat/proyectos.rs`): el nombre viaja en su
                        // `proyecto.json` y el archivado tambien.
                        Button {
                            nombreNuevo = chat.nombre
                            aRenombrar = chat
                        } label: {
                            Label("Cambiar el nombre…", systemImage: "pencil")
                        }
                        Button { archivar(chat, !chat.archivado) } label: {
                            if chat.archivado {
                                Label("Desarchivar", systemImage: "tray.and.arrow.up")
                            } else {
                                Label("Archivar", systemImage: "archivebox")
                            }
                        }
                        Button(role: .destructive) { aBorrar = chat } label: {
                            Label("Borrar proyecto", systemImage: "trash")
                        }
                    }
                }
                // Funciones, encima de la lista (que sigue debajo con su
                // buscador como estaba).
                .overlay {
                    if enFunciones {
                        FuncionesDeLaLista(almacen: almacen, abierto: nav.chatAbierto) { enFunciones = false }
                    }
                }
              }
              .frame(width: estrecho ? nil : anchoLista)
              .frame(maxWidth: estrecho ? .infinity : nil)
            }
            if !estrecho {
                Paleta.proyectos.separador
                    .frame(width: 1)
                    .overlay { asaLista }
            }
            if !estrecho || (nav.chatAbierto != nil && !enFunciones) {
                ZStack {
                    PapelChat().ignoresSafeArea()
                    if let chat = nav.chatAbierto, almacen.chats.isEmpty || almacen.chats.contains(where: { $0.id == chat }) {
                        VistaChat(almacen: almacen, chat: chat,
                                  alVolver: estrecho ? { nav.chatAbierto = nil } : nil)
                            .id(chat)
                            // Estrecho, deslizar desde el borde izquierdo
                            // vuelve a la lista (como el atras del sistema).
                            .overlay(alignment: .leading) {
                                if estrecho { BordeParaVolver { nav.chatAbierto = nil } }
                            }
                    } else {
                        PildoraDelPapel(texto: "Elige un proyecto")
                    }
                }
                .frame(maxWidth: .infinity)
            }
        }
        .onGeometryChange(for: Bool.self) { $0.size.width < anchoLista + 400 } action: { estrechoMedido = $0 }
        // La franja de arriba de Windows: fina, del color de la barra, con
        // el boton de la barra lateral del sistema.
        .navigationTitle(nav.chatAbierto.flatMap { id in almacen.chats.first { $0.id == id }?.nombre } ?? "Proyectos")
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(Paleta.proyectos.barra, for: .navigationBar)
        .toolbarBackground(.visible, for: .navigationBar)
        .toolbar(chatAPantallaEntera ? .hidden : .automatic, for: .navigationBar)
        .toolbar(chatAPantallaEntera ? .hidden : .automatic, for: .tabBar)
        // `-PixPinSeccion funciones` (las capturas de la CI): con Funciones puesta.
        .onAppear {
            if nav.funcionesPedidas {
                enFunciones = true
                nav.funcionesPedidas = false
            }
        }
        // Como `confirmar_destructivo` de Windows: el borrado viaja.
        .confirmationDialog(aBorrar.map { "¿Borrar «\($0.nombre)»?" } ?? "",
                            isPresented: Binding(get: { aBorrar != nil }, set: { if !$0 { aBorrar = nil } }),
                            titleVisibility: .visible, presenting: aBorrar) { chat in
            Button("Borrar", role: .destructive) {
                if nav.chatAbierto == chat.id { nav.chatAbierto = nil }
                Task { await almacen.borrarProyecto(chat.id) }
            }
            Button("Cancelar", role: .cancel) {}
        } message: { _ in
            Text("Se borra también en tus otros aparatos la próxima vez que sincronices. "
                + "Queda una copia en la papelera de PixPin por si te arrepientes.")
        }
        .alert("Nombre del proyecto",
               isPresented: Binding(get: { aRenombrar != nil }, set: { if !$0 { aRenombrar = nil } })) {
            TextField("Nombre", text: $nombreNuevo)
            Button("Cancelar", role: .cancel) { aRenombrar = nil }
            Button("Guardar") {
                if let chat = aRenombrar { renombrar(chat, nombreNuevo) }
                aRenombrar = nil
            }
            .disabled(nombreNuevo.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        }
        .sheet(isPresented: Binding(get: { pideFoto.chat != nil }, set: { if !$0 { pideFoto.chat = nil } })) {
            if let chat = pideFoto.chat {
                HojaFotoDelChat(chat: chat, almacen: almacen) { pideFoto.chat = nil }
            }
        }
        .task {
            CompartirDelIPad.activar()
            await almacen.cargarChats()
            // El chat «Asistente», fijo detras de «Mensajes guardados».
            await almacen.asegurarAsistente()
        }
        .onChange(of: nav.chatAbierto) { _, visible in almacen.aligerar(visible: visible) }
        .onDisappear { almacen.nadaAlFrente() }
        .overlay(alignment: .bottom) {
            if let error = almacen.error {
                Text(error).font(.caption).padding(8)
                    .background(.red.opacity(0.15), in: RoundedRectangle(cornerRadius: 8))
                    .padding()
                    .onTapGesture { almacen.ponerError(nil) }
            }
        }
    }

    /// Cambia el nombre en el nucleo (indice y `proyecto.json`) y relee la
    /// lista; en blanco o igual no hace nada.
    private func renombrar(_ chat: FichaChat, _ nombre: String) {
        let limpio = nombre.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty, limpio != chat.nombre else { return }
        let (nucleo, almacen, id) = (self.almacen.nucleo, self.almacen, chat.id)
        Task {
            let r = await Task.detached(priority: .userInitiated) {
                Result { try nucleo.renombrarProyecto(ficha: id, nombre: limpio) }
            }.value
            if case let .failure(e) = r { almacen.ponerError("No se pudo cambiar el nombre: \(e)") }
            await almacen.cargarChats()
            // La sincronizacion sola cuenta su calma desde aqui.
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        }
    }

    /// Archiva o desarchiva y relee la lista (pasa a «Archivados» o vuelve).
    private func archivar(_ chat: FichaChat, _ si: Bool) {
        if si, nav.chatAbierto == chat.id, estrecho { nav.chatAbierto = nil }
        let (nucleo, almacen, id) = (self.almacen.nucleo, self.almacen, chat.id)
        Task {
            let r = await Task.detached(priority: .userInitiated) {
                Result { try nucleo.archivarProyecto(ficha: id, archivar: si) }
            }.value
            if case let .failure(e) = r { almacen.ponerError("No se pudo archivar: \(e)") }
            await almacen.cargarChats()
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        }
    }

    /// El borde de la lista: se arrastra para estirarla (260 a 540, como
    /// `LISTA_MINIMA` y `LISTA_MAXIMA` de Windows).
    private var asaLista: some View {
        Color.clear
            .frame(width: 14)
            .contentShape(Rectangle())
            .hoverEffect(.highlight)
            .gesture(DragGesture(coordinateSpace: .global)
                .onChanged { g in
                    if anchoAlEmpezar == nil { anchoAlEmpezar = anchoLista }
                    anchoLista = min(max((anchoAlEmpezar ?? anchoLista) + g.translation.width, 260), 540)
                }
                .onEnded { _ in anchoAlEmpezar = nil })
    }
}

/// La franja del borde izquierdo que, al deslizar hacia la derecha, vuelve
/// atras (el chat a pantalla entera del iPhone, como el gesto del sistema).
struct BordeParaVolver: View {
    let volver: () -> Void

    var body: some View {
        Color.clear
            .frame(width: 16)
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 12, coordinateSpace: .local)
                .onEnded { g in
                    if g.translation.width > 70, abs(g.translation.height) < g.translation.width {
                        withAnimation(.easeOut(duration: 0.2)) { volver() }
                    }
                })
            .accessibilityHidden(true)
    }
}

// MARK: - La lista

/// La columna de los proyectos.
struct ListaProyectos<Menu: View>: View {
    @ObservedObject var almacen: Almacen
    @Binding var elegido: String?
    /// Lo que va en el menu de cada fila (lo pone la seccion).
    @ViewBuilder let menu: (FichaChat) -> Menu
    @State private var filtro = ""
    @State private var creando = false
    @State private var nuevo = ""
    /// El «+» pregunta primero: chat normal o compartido (Windows e3f1d60).
    @State private var eligiendoTipo = false
    @State private var nuevoCompartido = false
    /// «No se pudo compartir el chat nuevo…», un rato.
    @State private var aviso: String?
    @ObservedObject private var chapas = ChapasDeCompartidos.compartidas
    @State private var verArchivados = false
    /// «Elegir varios»: los marcados (para compartirlos o borrarlos juntos).
    @State private var marcando = false
    @State private var marcados: Set<String> = []
    @State private var preguntarBorrar = false
    @State private var verBorrados = false
    /// La seccion «Mensajes» de debajo: lo escrito, buscado en todos los
    /// chats (`Chat/BuscarEnTodosLosChats.swift`, Windows d106969).
    @StateObject private var enChats = MensajesDeLaLista()

    /// El «…» de la lista: elegir varios, proyectos borrados y la biblioteca de audio.
    private var menuMas: some View {
        SwiftUI.Menu {
            Button("Elegir varios", systemImage: "checkmark.circle") { empezarAMarcar(nil) }
            Button("Proyectos borrados…", systemImage: "trash.slash") { verBorrados = true }
            Button("Biblioteca de audio", systemImage: "music.note.list") {
                BibliotecaAudio.abrir(almacen: almacen)
            }
        } label: {
            Image(systemName: "ellipsis")
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(Paleta.chat.circuloIcono)
                .frame(width: 38, height: 38)
                .background(Paleta.chat.circulo, in: Circle())
                .contentShape(Circle())
        }
        .accessibilityLabel("Más")
    }
    @ObservedObject private var logos = LogosProyecto.compartidos

    /// Sin mirar mayusculas ni tildes, en el nombre o la ultima linea
    /// (`filtrar` de Windows, 02b3124).
    private func casa(_ c: FichaChat) -> Bool {
        let f = filtro.trimmingCharacters(in: .whitespaces)
        guard !f.isEmpty else { return true }
        return chatPasaElFiltro(nombre: c.nombre, resumen: c.resumen, aguja: f)
    }

    private var visibles: [FichaChat] { almacen.chats.filter { !$0.archivado && casa($0) } }
    private var archivados: [FichaChat] { almacen.chats.filter { $0.archivado && casa($0) } }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                CapsulaBuscar(texto: $filtro)
                // Como la cabecera de Windows: solo sincronizar (Tareas, la
                // galeria y el timeline estan en la pestana Funciones,
                // Windows a274ac0).
                // Gira mientras hay una vuelta y marca en rojo si fallo
                // (`Sincro/GiroDeSincronizar.swift`, Windows 0470294).
                BotonSincronizar { Navegacion.compartida.seccion = .aparatos }
                menuMas
            }
            .padding(.horizontal, 7)
            .padding(.vertical, 7)
            Paleta.proyectos.separador.frame(height: 1)
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(visibles, id: \.id) { chat in fila(chat) }
                    if !archivados.isEmpty {
                        Button {
                            withAnimation(.easeOut(duration: 0.15)) { verArchivados.toggle() }
                        } label: {
                            HStack(spacing: 12) {
                                Image(systemName: "archivebox")
                                    .font(.system(size: 18))
                                    .foregroundStyle(.white)
                                    .frame(width: 46, height: 46)
                                    .background(Paleta.proyectos.apagado, in: Circle())
                                Text("Archivados")
                                    .font(.system(size: 15, weight: .semibold))
                                    .foregroundStyle(Paleta.proyectos.texto)
                                Spacer()
                                Text("\(archivados.count)")
                                    .font(.system(size: 13))
                                    .foregroundStyle(Paleta.proyectos.apagado)
                                Image(systemName: verArchivados ? "chevron.up" : "chevron.down")
                                    .foregroundStyle(Paleta.proyectos.apagado)
                            }
                            .padding(.horizontal, 10)
                            .frame(height: 62)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        if verArchivados {
                            ForEach(archivados, id: \.id) { chat in fila(chat) }
                        }
                    }
                    // Debajo de los chats, los mensajes de todos que llevan
                    // lo escrito.
                    SeccionMensajes(mensajes: enChats, chats: almacen.chats) { e in abrirMensaje(e) }
                    if visibles.isEmpty, archivados.isEmpty, enChats.encontrados.isEmpty, !filtro.isEmpty {
                        Text("Ningún proyecto con «\(filtro)»")
                            .font(.system(size: 14))
                            .foregroundStyle(Paleta.proyectos.apagado)
                            .padding(.top, 24)
                    }
                    // Que el ultimo no quede debajo del boton redondo.
                    Color.clear.frame(height: 80)
                }
            }
            .refreshable { await almacen.cargarChats() }
        }
        // Con el tema Cosmos, el cielo detras de la lista (`Sistema/CieloCosmos.swift`).
        .fondoCosmos(Paleta.proyectos.lista.ignoresSafeArea())
        .overlay(alignment: .bottomTrailing) {
            if !marcando {
                BotonProyectoNuevo { eligiendoTipo = true }
                    .padding(16)
                    // Primero dos opciones (Windows e3f1d60, el usuario: «que
                    // primero salgan dos opciones»): normal o compartido con
                    // otras personas; despues, su nombre.
                    .popover(isPresented: $eligiendoTipo, arrowEdge: .bottom) {
                        VStack(alignment: .leading, spacing: 2) {
                            OpcionChatNuevo(simbolo: "folder", titulo: TextosCompartido.normal,
                                            detalle: TextosCompartido.normalDetalle) { pedirNombre(compartido: false) }
                            OpcionChatNuevo(simbolo: "person.2", titulo: TextosCompartido.compartido,
                                            detalle: TextosCompartido.compartidoDetalle) { pedirNombre(compartido: true) }
                        }
                        .padding(8)
                        .presentationCompactAdaptation(.popover)
                    }
            }
        }
        .safeAreaInset(edge: .bottom) {
            if marcando { barraDeMarcados }
        }
        .confirmationDialog(marcados.count == 1 ? "¿Borrar 1 proyecto?" : "¿Borrar \(marcados.count) proyectos?",
                            isPresented: $preguntarBorrar, titleVisibility: .visible) {
            Button("Borrar los marcados", role: .destructive, action: borrarMarcados)
            Button("Cancelar", role: .cancel) {}
        } message: {
            Text("Se borran también en tus otros aparatos la próxima vez que sincronices. "
                + "Queda una copia en la papelera de PixPin por si te arrepientes.")
        }
        .sheet(isPresented: $verBorrados) {
            NavigationStack {
                VistaCopias(nucleo: almacen.nucleo) { [almacen] in Task { await almacen.cargarChats() } }
                    .navigationTitle("Proyectos borrados")
                    .navigationBarTitleDisplayMode(.inline)
            }
        }
        .overlay(alignment: .bottom) {
            if let aviso { AvisoDelChat(texto: aviso).padding(.bottom, 90) }
        }
        .animation(.easeOut(duration: 0.15), value: aviso)
        // La chapa de compartido: al cambiar la lista (un chat nuevo, uno
        // que llego al entrar en un compartido) se vuelve a mirar.
        .onReceive(almacen.$chats) { _ in
            chapas.releer(almacen.nucleo)
            // Llego algo (o cambio un chat): la busqueda puesta se repite.
            enChats.releer()
        }
        .onChange(of: filtro) { _, texto in enChats.escrito(texto, nucleo: almacen.nucleo) }
        .alert(nuevoCompartido ? TextosCompartido.compartido : "Proyecto nuevo", isPresented: $creando) {
            TextField("Nombre", text: $nuevo)
            Button("Cancelar", role: .cancel) { nuevo = "" }
            Button("Crear", action: crear)
                .disabled(nuevo.trimmingCharacters(in: .whitespaces).isEmpty)
        }
    }

    private func fila(_ chat: FichaChat) -> some View {
        let marcado = marcados.contains(chat.id)
        return HStack(spacing: 0) {
            if marcando {
                Image(systemName: marcado ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 22))
                    .foregroundStyle(marcado ? Paleta.proyectos.filaElegida : Paleta.proyectos.apagado)
                    .padding(.leading, 10)
                    .opacity(sePuedeMarcar(chat) ? 1 : 0.3)
            }
            FilaProyecto(chat: chat, elegida: !marcando && chat.id == elegido, logo: logos.logo(chat.id),
                         compartido: chapas.personas[chat.id] != nil)
        }
        .id(chat.id)
        .contentShape(Rectangle())
        .onTapGesture {
            if marcando {
                guard sePuedeMarcar(chat) else { return }
                if marcado { marcados.remove(chat.id) } else { marcados.insert(chat.id) }
            } else {
                elegido = chat.id
            }
        }
        .onAppear { logos.mirar(chat.id, nucleo: almacen.nucleo) }
        .contextMenu {
            Button { elegido = chat.id } label: { Label("Abrir", systemImage: "bubble.left") }
            // Windows 22bf4dc: sustituye a «Poner/Quitar imagen de logo».
            Button { PeticionDeFoto.compartida.chat = chat.id } label: {
                Label(TextosFoto.actuales.menu, systemImage: "person.crop.circle")
            }
            menu(chat)
            if sePuedeMarcar(chat) {
                Button { empezarAMarcar(chat.id) } label: { Label("Elegir varios", systemImage: "checkmark.circle") }
            }
        }
    }

    /// **Abre el chat de un mensaje encontrado** llevado a el y resaltado:
    /// el mismo salto que «Ver en el chat».
    private func abrirMensaje(_ e: MensajeEncontrado) {
        Navegacion.compartida.irAlChat(e.chat, mensaje: e.mensaje)
    }

    /// «Mensajes guardados» y el asistente no se borran ni se marcan.
    private func sePuedeMarcar(_ c: FichaChat) -> Bool { !c.esGuardados && !c.esAsistente }

    private func empezarAMarcar(_ id: String?) {
        withAnimation(.easeOut(duration: 0.15)) {
            marcando = true
            marcados = id.map { [$0] } ?? []
        }
    }

    private func dejarDeMarcar() {
        withAnimation(.easeOut(duration: 0.15)) {
            marcando = false
            marcados = []
        }
    }

    /// Los marcados, en el orden de la lista.
    private var fichasMarcadas: [FichaChat] { almacen.chats.filter { marcados.contains($0.id) } }

    /// La barra de lo marcado, abajo: cuantos, Compartir y Borrar.
    private var barraDeMarcados: some View {
        HStack(spacing: 14) {
            Text(marcados.count == 1 ? "1 marcado" : "\(marcados.count) marcados")
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(Paleta.proyectos.texto)
            Spacer()
            Button {
                HojaCompartir.abrir(.proyectos(fichasMarcadas), almacen: almacen)
            } label: { Label("Compartir", systemImage: "square.and.arrow.up") }
                .disabled(marcados.isEmpty)
            Button(role: .destructive) { preguntarBorrar = true } label: {
                Label("Borrar los marcados", systemImage: "trash")
            }
            .foregroundStyle(.red)
            .disabled(marcados.isEmpty)
            Button("Cancelar", action: dejarDeMarcar)
                .keyboardShortcut(.cancelAction)
        }
        .labelStyle(.iconOnly)
        .font(.system(size: 17))
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .background(Paleta.proyectos.lista)
        .overlay(alignment: .top) { Paleta.proyectos.separador.frame(height: 1) }
    }

    /// «Borrar los marcados» (`proyecto-borrar-varios`): uno tras otro, y si
    /// el abierto estaba entre ellos, se cierra.
    private func borrarMarcados() {
        let ids = fichasMarcadas.filter(sePuedeMarcar).map(\.id)
        if let e = elegido, ids.contains(e) { elegido = nil }
        dejarDeMarcar()
        let almacen = self.almacen
        Task {
            for id in ids { await almacen.borrarProyecto(id) }
        }
    }

    /// Elegido normal o compartido: se cierra el globo y se pide el nombre.
    private func pedirNombre(compartido: Bool) {
        nuevoCompartido = compartido
        eligiendoTipo = false
        // El aviso del nombre, cuando el globo ya se fue.
        _ = Task<Void, Never> {
            try? await Task.sleep(for: .milliseconds(350))
            creando = true
        }
    }

    private func crear() {
        let nombre = nuevo.trimmingCharacters(in: .whitespaces)
        nuevo = ""
        guard !nombre.isEmpty else { return }
        if nuevoCompartido {
            _ = Task<Void, Never> { await crearCompartido(nombre) }
            return
        }
        let almacen = self.almacen
        Task {
            let antes = Set(almacen.chats.map(\.id))
            await almacen.crearChat(nombre: nombre)
            // El nuevo, abierto (como Windows al crearlo).
            if let f = almacen.chats.first(where: { !antes.contains($0.id) }) { elegido = f.id }
        }
    }
}

extension ListaProyectos {
    /// **Chat compartido**: nace en `compartidos.json` conmigo dentro, se
    /// abre y «Chats compartidos» (en Aparatos) ya invita a el (el codigo y
    /// el QR), como Windows al ponerle nombre. Si no se pudo compartir queda
    /// normal y se dice.
    func crearCompartido(_ nombre: String) async {
        let nucleo = almacen.nucleo
        do {
            let r = try await Task.detached(priority: .userInitiated) {
                try nucleo.crearChatCompartido(nombre: nombre)
            }.value
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            await almacen.cargarChats()
            elegido = r.ficha.id
            chapas.releer(nucleo)
            if r.compartido {
                PeticionDeInvitar.compartida.ficha = r.ficha.id
                Navegacion.compartida.seccion = .aparatos
            } else {
                avisar(TextosCompartido.nuevoError)
            }
        } catch {
            avisar(textoDeError(error))
        }
    }

    func avisar(_ texto: String) {
        aviso = texto
        _ = Task<Void, Never> {
            try? await Task.sleep(for: .seconds(4))
            if aviso == texto { aviso = nil }
        }
    }
}

/// El buscador de la lista: una capsula del color del buscador de Windows.
struct CapsulaBuscar: View {
    @Binding var texto: String

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 14))
                .foregroundStyle(Paleta.proyectos.apagado)
            TextField("", text: $texto, prompt: Text("Buscar").foregroundStyle(Paleta.proyectos.apagado))
                .textFieldStyle(.plain)
                .font(.system(size: 15))
                .foregroundStyle(Paleta.proyectos.texto)
                .autocorrectionDisabled()
                .submitLabel(.search)
            if !texto.isEmpty {
                Button { texto = "" } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(Paleta.proyectos.apagado)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Vaciar")
            }
        }
        .padding(.horizontal, 12)
        .frame(height: 38)
        .background(Paleta.proyectos.buscador, in: Capsule())
    }
}

/// Los botones redondos de junto al buscador: el disco dorado del movil
/// (`circulo` y `circulo_icono` de Windows).
struct BotonRedondoLista: View {
    let simbolo: String
    let ayuda: String
    let accion: () -> Void

    var body: some View {
        Button(action: accion) {
            Simbolo(nombre: simbolo, lado: 18)
                .foregroundStyle(Paleta.chat.circuloIcono)
                .frame(width: 38, height: 38)
                .background(Paleta.chat.circulo, in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .hoverEffect(.lift)
        .accessibilityLabel(ayuda)
    }
}

/// El boton redondo de proyecto nuevo, abajo a la derecha de la lista.
struct BotonProyectoNuevo: View {
    let accion: () -> Void

    var body: some View {
        Button(action: accion) {
            Image(systemName: "plus")
                .font(.system(size: 26, weight: .light))
                .foregroundStyle(.white)
                .frame(width: 56, height: 56)
                .background(Paleta.proyectos.contador, in: Circle())
                .shadow(color: .black.opacity(0.2), radius: 3, y: 1)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .hoverEffect(.lift)
        .accessibilityLabel("Proyecto nuevo")
        .keyboardShortcut("n", modifiers: .command)
    }
}

/// Una fila de la lista: el avatar con su foto (o sus iniciales), el nombre y debajo
/// la ultima linea (o cuantas hojas tiene); elegida, en azul con el texto
/// blanco.
struct FilaProyecto: View {
    let chat: FichaChat
    let elegida: Bool
    /// La imagen de logo, si tiene (`LogoProyecto.swift`).
    var logo: UIImage?
    /// Un chat compartido con otras personas lleva su chapa verde.
    var compartido = false

    /// La segunda linea: la ultima del chat, sin la sintaxis de la nota
    /// (`# `, `**`, `- [ ]`) ni caracteres de control; si no hay, las hojas.
    static func debajo(_ chat: FichaChat) -> String {
        let r = String(textoConFormato(chat.resumen).characters)
            .replacingOccurrences(of: "\n", with: " ")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        if !r.isEmpty { return r }
        return chat.hojas == 1 ? "1 hoja" : "\(chat.hojas) hojas"
    }

    var body: some View {
        HStack(spacing: 12) {
            AvatarProyecto(chat: chat, logo: logo, lado: 46)
                .overlay(alignment: .bottomTrailing) {
                    if compartido {
                        ChapaCompartido(avatar: 46, aro: elegida ? Paleta.proyectos.filaElegida : Paleta.proyectos.lista)
                    }
                }
            VStack(alignment: .leading, spacing: 5) {
                Text(chat.nombre)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(elegida ? Color.white : Paleta.proyectos.texto)
                Text(Self.debajo(chat))
                    .font(.system(size: 14))
                    .foregroundStyle(elegida ? Color.white.opacity(0.85) : Paleta.proyectos.apagado)
            }
            .lineLimit(1)
            Spacer(minLength: 0)
            if chat.sinLeer > 0 {
                Text("\(chat.sinLeer)")
                    .font(.system(size: 12, weight: .bold))
                    .foregroundStyle(elegida ? Paleta.proyectos.filaElegida : .white)
                    .padding(.horizontal, 6)
                    .frame(minWidth: 21, minHeight: 21)
                    .background(elegida ? Color.white : Paleta.proyectos.contador, in: Capsule())
            }
        }
        .padding(.horizontal, 10)
        .frame(height: 62)
        .background(elegida ? Paleta.proyectos.filaElegida : .clear)
        .contentShape(Rectangle())
        .hoverEffect(.highlight)
    }
}
