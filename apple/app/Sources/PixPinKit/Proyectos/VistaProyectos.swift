// **La pantalla principal**, como la de Android (`ui/ListaDeChats.kt`,
// desde el 26-oct-2026 la pantalla de entrada: un proyecto es su chat):
//
// - Arriba, flotando en cristal: a la izquierda el interruptor
//   Chat · Funciones (`InterruptorChatFunciones`), y a la derecha la lupa
//   (solo en Chat) y «⋯». Sin titulo «Proyectos».
// - La lupa abre debajo el buscador con sus pestanas (Todo, Fotos,
//   Videos...: `BuscadorPrincipal.swift`): en Todo filtra los chats y debajo
//   salen los mensajes de todos los chats (`Chat/BuscarEnTodosLosChats.swift`);
//   en otra pestana, las cosas de esa clase de todos los chats.
// - Debajo, la lista de chats (todos: los archivados al final) o, con
//   Funciones puesta, la rejilla (`FuncionesDeLaLista.swift`).
// - Abajo, la barra con Chats, dos huecos, Sincronizar y Ajustes
//   (`BarraInferiorIPad.swift`) y, encima a la derecha, el «+» redondo de
//   cristal con el menu de chat nuevo (normal, compartido, unirse con un codigo: `MenuDeChatNuevo` de
//   Android) y, mientras un PC del grupo graba una clase, la camara a su
//   izquierda (`Raiz/CamaraDelPc.swift`).
//
// El chat se abre empujado encima (iPhone, `Raiz/RaizIPhone.swift`) o en la
// columna de la derecha (iPad, `Raiz/RaizIPad.swift`). El chat abierto es
// `Navegacion.compartida.chatAbierto`: Buscar, el timeline o un enlace lo
// cambian y alli se ve (y `saltoAMensaje` lo atiende el chat).

import PhotosUI
import PixPinCore
import SwiftUI

public struct VistaProyectos: View {
    @ObservedObject var almacen: Almacen
    /// Para «Unirse con un código» (los chats compartidos).
    let sincro: Sincronizador?
    @ObservedObject private var nav = Navegacion.compartida
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida
    @ObservedObject private var camara = CamaraDelPc.compartida
    /// El chat abierto se ve al lado (las dos columnas del iPad) y se marca
    /// en la lista; en el iPhone se ve encima, a pantalla entera. No vale la
    /// clase de tamano: la columna de la lista siempre es compacta.
    let alLado: Bool
    /// El proyecto que se va a borrar, mientras se pregunta.
    @State private var aBorrar: FichaChat?
    @ObservedObject private var logos = LogosProyecto.compartidos
    /// La hoja de la foto del chat (`Chat/FotoDelChat.swift`): la pide el
    /// menu de la fila.
    @ObservedObject private var pideFoto = PeticionDeFoto.compartida
    /// El proyecto al que se le cambia el nombre, y lo escrito.
    @State private var aRenombrar: FichaChat?
    @State private var nombreNuevo = ""
    /// Lo escrito en el buscador y la pestana puesta.
    @State private var filtro = ""
    @State private var pestana: SeccionFicha = .todo
    /// «Elegir varios» en la lista: sin el «+» debajo de su barra.
    @State private var marcando = false
    /// La barra de abajo a la vista: se esconde bajando por la lista.
    @State private var conBarra = true
    /// El chat nuevo: su nombre, y si es compartido.
    @State private var creando = false
    @State private var nuevo = ""
    @State private var nuevoCompartido = false
    /// Lo elegido fue «Chat compartido en la nube» (Windows c5c94e4, Mac
    /// a677632).
    @State private var nuevoEnLaNube = false
    @State private var nuevoPorICloud = false
    /// La nubecita de los chats que van por la nube (`Sincro/NubeIPad.swift`).
    @ObservedObject private var nube = NubeDelMac.compartida
    /// La edicion restringida (como Android): sin los chats en el catalogo
    /// la pantalla es Funciones, sin lupa, «+» ni sincronizar.
    @ObservedObject private var disponible = Disponible.compartido
    private var conChats: Bool { _ = disponible.version; return Disponible.ve(Disponible.chats) }
    /// «Unirse con un código»: los chats compartidos en una hoja.
    @State private var uniendose = false
    /// «No se pudo compartir el chat nuevo…», un rato.
    @State private var aviso: String?

    public init(almacen: Almacen, sincro: Sincronizador? = nil, alLado: Bool = false) {
        self.almacen = almacen
        self.alLado = alLado
        self.sincro = sincro
    }

    /// El chat que se marca en la lista: el de la columna de la derecha del
    /// iPad (si es el chat lo que se ve alli).
    private var marcado: String? {
        guard alLado, (nav.seccion ?? .proyectos) == .proyectos else { return nil }
        return nav.chatAbierto
    }

    public var body: some View {
        principal
            .safeAreaInset(edge: .top, spacing: 0) { cabecera }
            .overlay(alignment: .bottom) {
                // Buscando, el sitio es del teclado y de lo encontrado.
                if !marcando, nav.enFunciones || !nav.buscando { abajo }
            }
            .overlay(alignment: .bottom) {
                if let aviso { AvisoDelChat(texto: aviso).padding(.bottom, 150) }
            }
            .animation(.easeOut(duration: 0.15), value: aviso)
            .animation(.easeOut(duration: 0.2), value: nav.buscando)
            .background(Paleta.proyectos.lista.ignoresSafeArea())
            .modifier(DialogosDeLaLista(almacen: almacen, aBorrar: $aBorrar, aRenombrar: $aRenombrar,
                                        nombreNuevo: $nombreNuevo, alRenombrar: renombrar))
            .sheet(isPresented: Binding(get: { pideFoto.chat != nil }, set: { if !$0 { pideFoto.chat = nil } })) {
                if let chat = pideFoto.chat {
                    HojaFotoDelChat(chat: chat, almacen: almacen) { pideFoto.chat = nil }
                }
            }
            .sheet(isPresented: $uniendose) { hojaUnirse }
            .alert(nuevoEnLaNube ? TextosNube.chatNuevo
                   : nuevoCompartido ? TextosCompartido.compartido : "Chat nuevo", isPresented: $creando) {
                TextField("Nombre", text: $nuevo)
                Button(Lengua.t("chat-cancelar-caja"), role: .cancel) { nuevo = "" }
                Button(Lengua.t("buscar-todo-accion-crear"), action: crear)
                    .disabled(nuevo.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .task {
                CompartirDelIPad.activar()
                await almacen.cargarChats()
                // El chat «Asistente», fijo detras de «Mensajes guardados».
                await almacen.asegurarAsistente()
                atenderChatPedido()
            }
            // Buscar y el Asistente ya no son secciones: la lupa y su chat.
            .onChange(of: nav.seccion, initial: true) { _, s in
                if let r = s?.reconducida { nav.atender(r) }
            }
            // Sin chats (la restringida, Android 7-nov-2026): Funciones.
            .onChange(of: conChats, initial: true) { _, si in
                if !si { nav.enFunciones = true; nav.buscando = false }
            }
            .onChange(of: nav.enFunciones) { _, f in
                conBarra = true
                if !f, !conChats { nav.enFunciones = true }
            }
            .onReceive(nav.$chatPedido) { _ in atenderChatPedido() }
            .onReceive(almacen.$chats) { _ in atenderChatPedido() }
            .onChange(of: nav.buscando) { _, abierta in
                if !abierta {
                    filtro = ""
                    pestana = .todo
                }
            }
            .onChange(of: nav.chatAbierto) { _, visible in
                almacen.aligerar(visible: visible)
                // Sin chat delante, lo que llegue suelto va a «Guardados».
                if visible == nil { almacen.nadaAlFrente() }
            }
            .overlay(alignment: .bottom) {
                if let error = almacen.error {
                    Text(error).font(.caption).padding(8)
                        .background(.red.opacity(0.15), in: RoundedRectangle(cornerRadius: 8))
                        .padding()
                        .padding(.bottom, 140)
                        .onTapGesture { almacen.ponerError(nil) }
                }
            }
            // Atajos de teclado (iPad): ⌘N chat nuevo, ⌘F la lupa.
            .background {
                Group {
                    Button("") { pedirNombre(compartido: false) }
                        .keyboardShortcut("n", modifiers: .command)
                    Button("") { nav.enFunciones = false; nav.buscando = true }
                        .keyboardShortcut("f", modifiers: [.command, .shift])
                    Button("") { AgenteGlobal.compartido.abrir() }
                        .keyboardShortcut(.space, modifiers: [.command, .shift])
                }
                .opacity(0)
                .accessibilityHidden(true)
            }
    }

    // MARK: Lo de en medio

    /// La lista, las cosas de la pestana buscada o Funciones.
    @ViewBuilder private var principal: some View {
        if nav.enFunciones {
            FuncionesDeLaLista(almacen: almacen, abierto: nav.chatAbierto) { nav.enFunciones = false }
                .padding(.bottom, apariencia.sencilla ? 0 : 84)
        } else if nav.buscando, pestana != .todo {
            ResultadosDePestana(almacen: almacen, seccion: pestana, buscado: filtro)
        } else {
            ListaProyectos(almacen: almacen, elegido: marcado, filtro: nav.buscando ? filtro : "",
                           marcando: $marcando, conBarra: $conBarra, abrir: { nav.irAlChat($0) }) { chat in
                menuDeFila(chat)
            }
        }
    }

    /// Lo que va en el menu de cada fila, ademas de abrir y la foto (como
    /// `accionesDeLaFila` de Android).
    @ViewBuilder private func menuDeFila(_ chat: FichaChat) -> some View {
        // Compartir con formatos: sus hojas en PDF, HTML, PNG..., los
        // originales y el proyecto entero como `.pixpin`.
        Button { HojaCompartir.abrir(.proyectos([chat]), almacen: almacen) } label: {
            Label(Lengua.t("chat-compartir"), systemImage: "square.and.arrow.up")
        }
        // Un logo viejo de este aparato aun se puede quitar.
        if !chat.esAsistente, logos.tiene(chat.id) {
            Button {
                _ = Task<Void, Never> { await logos.quitar(chat.id, nucleo: almacen.nucleo) }
            } label: { Label("Quitar imagen de logo", systemImage: "circle.slash") }
        }
        if !chat.esGuardados, !chat.esAsistente {
            Button {
                nombreNuevo = chat.nombre
                aRenombrar = chat
            } label: {
                Label("Cambiar el nombre…", systemImage: "pencil")
            }
            // Un solo «Archivar» (sin duplicar): apartarlo en «Archivados»
            // o, si se puede, guardarlo comprimido y fuera de la
            // sincronizacion (Windows 0.25.21, Mac 7a8fe903).
            if chat.archivado {
                Button { archivar(chat, false) } label: {
                    Label("Desarchivar", systemImage: "tray.and.arrow.up")
                }
            } else if almacen.nucleo.sePuedeArchivar(ficha: chat.id) {
                Menu {
                    Button { archivar(chat, true) } label: {
                        Label("Apartar en «Archivados»", systemImage: "archivebox")
                    }
                    Button { comprimir(chat.id) } label: {
                        Label("Comprimir y dejar de sincronizar", systemImage: "archivebox.fill")
                    }
                } label: {
                    Label(Lengua.t("arc-archivar"), systemImage: "archivebox")
                }
            } else {
                Button { archivar(chat, true) } label: {
                    Label(Lengua.t("arc-archivar"), systemImage: "archivebox")
                }
            }
            Button(role: .destructive) { aBorrar = chat } label: {
                Label(Lengua.t("chat-borrar"), systemImage: "trash")
            }
        }
    }

    // MARK: La cabecera

    /// El «⋯» de la cabecera: lo que se usa de vez en cuando. Sincronizar,
    /// Ajustes y la cuenta van en la barra de abajo.
    private var menuMas: some View {
        Menu {
            // El agente en todas las pantallas (Windows a5204aeb, Mac ed3ec1d).
            if Disponible.ve(Disponible.asistente) {
                Button { AgenteGlobal.compartido.abrir() } label: {
                    Label(Lengua.t("agente-invitacion"), systemImage: "sparkles")
                }
            }
            // La bandeja temporal (Windows 0.25.21, Mac 7a8fe903; ⌃⌥B).
            Button { BandejaTemporal.compartida.abierta = true } label: {
                Label(Lengua.t("btemp-titulo"), systemImage: "tray.full")
            }
            Divider()
            // Un toque y cambia toda la app.
            MenuDeApariencia()
            if apariencia.sencilla {
                // Sin la barra de siempre, los ajustes van aqui.
                Button { nav.seccion = .ajustes } label: { Label(Lengua.t("barra-ajustes"), systemImage: "gearshape") }
            } else {
                PersonalizarLaBarra()
            }
        } label: {
            Image(systemName: "ellipsis")
                .font(.system(size: 40 * 0.42, weight: .semibold))
                .foregroundStyle(Color.primary)
                .frame(width: 40, height: 40)
                .contentShape(Circle())
        }
        .cristal(Circle(), interactivo: true)
        .accessibilityLabel(Lengua.t("v2menus-mas"))
    }

    /// La fila de arriba (interruptor a la izquierda, botones a la derecha)
    /// y, con la lupa, el buscador y sus pestanas.
    @ViewBuilder private var cabecera: some View {
        if apariencia.sencilla { cabeceraSencilla } else { cabeceraDeSiempre }
    }

    /// En la sencilla: el titulo, sincronizar y «⋯». Lo demas, abajo.
    private var cabeceraSencilla: some View {
        VStack(spacing: 8) {
            HStack(spacing: 6) {
                Text(nav.enFunciones ? "Funciones" : Lengua.t("barra-chats"))
                    .font(.system(size: 30, weight: .semibold))
                    .foregroundStyle(Paleta.proyectos.texto)
                    .accessibilityAddTraits(.isHeader)
                Spacer(minLength: 4)
                if Disponible.ve(Disponible.sincronizar) { AnilloDeSincronizar() }
                menuMas
            }
            if nav.buscando, !nav.enFunciones {
                BuscadorPrincipal(texto: $filtro, pestana: $pestana) { nav.buscando = false }
                    .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .padding(.horizontal, 20)
        .padding(.top, 8)
        .padding(.bottom, 10)
        .background { FundidoDelBorde(borde: .top, papel: Paleta.proyectos.lista, asoma: 26) }
    }

    /// **Lo de abajo en la sencilla**: una caja (chat nuevo, buscar y hablar)
    /// y los cuatro iconos.
    private var abajoSencilla: some View {
        VStack(spacing: 8) {
            if conChats, !nav.enFunciones {
                HStack(spacing: 4) {
                    menuDeChatNuevo
                    Button { nav.buscando = true } label: {
                        Text("Buscar en tus chats")
                            .foregroundStyle(Paleta.proyectos.apagado)
                            .frame(maxWidth: .infinity, minHeight: 46, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    if camara.grabando {
                        Button { camara.abrir() } label: {
                            Image(systemName: "camera.fill").foregroundStyle(Paleta.proyectos.texto).frame(width: 42, height: 46)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Foto para la reunión del PC")
                    }
                    if Disponible.ve(Disponible.asistente) {
                        Button { AgenteGlobal.compartido.conversar() } label: {
                            Image(systemName: "waveform")
                                .font(.system(size: 17, weight: .bold))
                                .foregroundStyle(Paleta.v2.fondo)
                                .frame(width: 38, height: 38)
                                .background(Paleta.v2.texto, in: Circle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Conversar con la IA")
                    }
                }
                .padding(.horizontal, 7)
                .padding(.vertical, 3)
                .background(Paleta.v2.caja, in: RoundedRectangle(cornerRadius: 26, style: .continuous))
                .padding(.horizontal, 14)
                .frame(maxWidth: 620)
            }
            CuatroIconos(iconos: IconosDeLaApp.todos(nav.enFunciones ? .funciones : .chats, almacen: almacen))
        }
        .padding(.top, 8)
        .padding(.bottom, 4)
        .frame(maxWidth: .infinity)
        .background { FundidoDelBorde(borde: .bottom, papel: Paleta.proyectos.lista) }
    }

    private var cabeceraDeSiempre: some View {
        VStack(spacing: 8) {
            GrupoDeCristal {
                HStack(spacing: 8) {
                    if conChats {
                        InterruptorChatFunciones(funciones: Binding(get: { nav.enFunciones }, set: { nav.enFunciones = $0 }))
                    }
                    Spacer(minLength: 4)
                    if !nav.enFunciones, conChats {
                        BotonDeCristal(nav.buscando ? "xmark" : "magnifyingglass",
                                       ayuda: nav.buscando ? "Cerrar la búsqueda" : "Buscar") {
                            nav.buscando.toggle()
                        }
                    }
                    menuMas
                }
            }
            if nav.buscando, !nav.enFunciones {
                BuscadorPrincipal(texto: $filtro, pestana: $pestana) { nav.buscando = false }
                    .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .padding(.horizontal, 14)
        .padding(.top, 6)
        .padding(.bottom, 8)
        // Lo que pasa por debajo se desvanece (el borde de la barra de iOS 26).
        .background {
            if apariencia.nueva {
                FundidoDelBorde(borde: .top, papel: Paleta.proyectos.lista, asoma: 26)
            } else {
                LinearGradient(stops: [.init(color: Paleta.proyectos.lista, location: 0),
                                       .init(color: Paleta.proyectos.lista.opacity(0.85), location: 0.7),
                                       .init(color: Paleta.proyectos.lista.opacity(0), location: 1)],
                               startPoint: .top, endPoint: .bottom)
                    .ignoresSafeArea(edges: .top)
                    .allowsHitTesting(false)
            }
        }
    }

    // MARK: Abajo: la barra y, encima, el «+» y la camara

    @ViewBuilder private var abajo: some View {
        if apariencia.sencilla { abajoSencilla } else { abajoDeSiempre }
    }

    private var abajoDeSiempre: some View {
        VStack(alignment: .trailing, spacing: 12) {
            if conChats, !nav.enFunciones { botonesDeAbajo.padding(.trailing, 16) }
            if conBarra {
                BarraInferiorIPad(almacen: almacen, alLado: alLado)
                    .frame(maxWidth: .infinity)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .frame(maxWidth: .infinity, alignment: .trailing)
        .padding(.bottom, 6)
        .animation(.spring(duration: 0.3), value: conBarra)
    }

    private var botonesDeAbajo: some View {
        GrupoDeCristal(espacio: 16) {
            HStack(spacing: 16) {
                // **La camara para la reunion del PC**, junto al «+»: solo
                // mientras un PC del grupo graba (Android 29-oct-2026).
                if camara.grabando {
                    BotonDeCristal("camera.fill", ayuda: "Foto para la reunión del PC", tamano: 56,
                                   tinte: Color.accentColor) { camara.abrir() }
                        .transition(.scale.combined(with: .opacity))
                }
                menuDeChatNuevo
            }
        }
        .animation(.spring(duration: 0.3), value: camara.grabando)
    }

    private var menuDeChatNuevo: some View {
                MenuDeChatNuevo(
                    normal: { pedirNombre(compartido: false) },
                    compartido: { pedirNombre(compartido: true) },
                    porICloud: ChatsPorICloud.disponible ? { pedirNombre(compartido: true, porICloud: true) } : nil,
                    // La nube propia (un servidor) solo se ofrece junto a
                    // iCloud a quien la tiene puesta: son dos nubes parecidas.
                    enLaNube: !ChatsPorICloud.disponible || almacen.nucleo.nubeAjustes().configurada
                        ? { pedirNombre(compartido: true, enLaNube: true) } : nil,
                    unirse: { uniendose = true },
                    suelto: !apariencia.sencilla)
    }

    /// «Unirse con un código»: los chats compartidos (entrar con el codigo o
    /// el QR de quien invita), con su «Cerrar».
    private var hojaUnirse: some View {
        NavigationStack {
            VistaCompartidos(almacen: almacen, sincro: sincro)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button(Lengua.t("pin-cerrar")) { uniendose = false }
                    }
                }
        }
        .presentationDetents([.large])
    }

    // MARK: Hacer

    /// El chat pedido (el arranque, el Asistente), en cuanto haya lista.
    private func atenderChatPedido() {
        guard let pedido = nav.chatPedido, !almacen.chats.isEmpty else { return }
        let id: String?
        switch pedido {
        case .primero:
            // Las capturas del chat (`fotos`, `buscar`): el de las muestras.
            let deMuestras = ["fotos", "buscar"].contains(UserDefaults.standard.string(forKey: "PixPinModo") ?? "")
                ? almacen.chats.first { $0.nombre == AbrirAlArrancar.nombreDelChat } : nil
            id = (deMuestras ?? almacen.chats.first { !$0.archivado })?.id
        case .asistente: id = almacen.chats.first(where: \.esAsistente)?.id
        }
        // El Asistente aun no esta: nace con `asegurarAsistente` y se vuelve
        // a mirar al cambiar la lista.
        guard let id else { return }
        nav.chatPedido = nil
        nav.irAlChat(id)
    }

    /// Elegido normal o compartido: se pide el nombre.
    private func pedirNombre(compartido: Bool, enLaNube: Bool = false, porICloud: Bool = false) {
        nuevoPorICloud = porICloud
        nuevoCompartido = compartido
        nuevoEnLaNube = enLaNube
        // El aviso del nombre, cuando el menu ya se fue.
        _ = Task<Void, Never> {
            try? await Task.sleep(for: .milliseconds(250))
            creando = true
        }
    }

    private func crear() {
        let nombre = nuevo.trimmingCharacters(in: .whitespaces)
        nuevo = ""
        guard !nombre.isEmpty, Compra.deja(.proyecto) else { return }
        if nuevoCompartido {
            let (enLaNube, porICloud) = (nuevoEnLaNube, nuevoPorICloud)
            _ = Task<Void, Never> { await crearCompartido(nombre, enLaNube: enLaNube, porICloud: porICloud) }
            return
        }
        let almacen = self.almacen
        _ = Task<Void, Never> {
            let antes = Set(almacen.chats.map(\.id))
            await almacen.crearChat(nombre: nombre)
            // El nuevo, abierto (como Windows y Android al crearlo).
            if let f = almacen.chats.first(where: { !antes.contains($0.id) }) { nav.irAlChat(f.id) }
        }
    }

    /// **Chat compartido**: nace en `compartidos.json` conmigo dentro, se
    /// abre y «Chats compartidos» (en Aparatos) ya invita a el (el codigo y
    /// el QR), como Windows al ponerle nombre. Si no se pudo compartir queda
    /// normal y se dice.
    /// `enLaNube`: «Chat compartido en la nube», que ademas va por la nube
    /// (`sincro/nube/chats.json`).
    /// `porICloud`: «Chat compartido por iCloud», que abre la hoja del sistema
    /// para invitar.
    private func crearCompartido(_ nombre: String, enLaNube: Bool = false, porICloud: Bool = false) async {
        let nucleo = almacen.nucleo
        do {
            let r = try await Task.detached(priority: .userInitiated) {
                try enLaNube ? nucleo.crearChatCompartidoEnLaNube(nombre: nombre)
                    : nucleo.crearChatCompartido(nombre: nombre)
            }.value
            Compra.apuntar(.proyecto)
            if enLaNube { nube.releer() }
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            await almacen.cargarChats()
            nav.irAlChat(r.ficha.id)
            ChapasDeCompartidos.compartidas.releer(nucleo)
            if r.compartido, porICloud {
                await ChatsPorICloud.compartidos.invitar(ficha: r.ficha.id)
            } else if r.compartido {
                PeticionDeInvitar.compartida.ficha = r.ficha.id
                nav.seccion = .aparatos
            } else {
                avisar(TextosCompartido.nuevoError)
            }
        } catch {
            avisar(textoDeError(error))
        }
    }

    private func avisar(_ texto: String) {
        aviso = texto
        _ = Task<Void, Never> {
            try? await Task.sleep(for: .seconds(4))
            if aviso == texto { aviso = nil }
        }
    }

    /// Cambia el nombre en el nucleo (indice y `proyecto.json`) y relee la
    /// lista; en blanco o igual no hace nada.
    private func renombrar(_ chat: FichaChat, _ nombre: String) {
        let limpio = nombre.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !limpio.isEmpty, limpio != chat.nombre else { return }
        let (nucleo, almacen, id) = (self.almacen.nucleo, self.almacen, chat.id)
        _ = Task<Void, Never> {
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
    /// Archiva de verdad (comprimido, fuera de la lista, del buscador y de
    /// la sincronizacion), con el aviso al empezar y al acabar.
    private func comprimir(_ id: String) {
        // El abierto se cierra: ya no esta en la lista (como el Mac).
        if nav.chatAbierto == id { nav.chatAbierto = nil }
        CuadrosIPad.avisar(Lengua.t("arc-archivando"))
        Task { CuadrosIPad.avisar(await almacen.archivar([id])) }
    }

    private func archivar(_ chat: FichaChat, _ si: Bool) {
        if si, nav.chatAbierto == chat.id, !alLado { nav.chatAbierto = nil }
        let (nucleo, almacen, id) = (self.almacen.nucleo, self.almacen, chat.id)
        _ = Task<Void, Never> {
            let r = await Task.detached(priority: .userInitiated) {
                Result { try nucleo.archivarProyecto(ficha: id, archivar: si) }
            }.value
            if case let .failure(e) = r { almacen.ponerError("No se pudo archivar: \(e)") }
            await almacen.cargarChats()
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
        }
    }
}

/// Las preguntas de la lista (borrar, cambiar el nombre), aparte para que
/// el compilador no se atasque con `body`.
private struct DialogosDeLaLista: ViewModifier {
    let almacen: Almacen
    @Binding var aBorrar: FichaChat?
    @Binding var aRenombrar: FichaChat?
    @Binding var nombreNuevo: String
    let alRenombrar: (FichaChat, String) -> Void

    func body(content: Content) -> some View {
        content
            // Como `confirmar_destructivo` de Windows: el borrado viaja.
            .confirmationDialog(aBorrar.map { "¿Borrar «\($0.nombre)»?" } ?? "",
                                isPresented: Binding(get: { aBorrar != nil }, set: { if !$0 { aBorrar = nil } }),
                                titleVisibility: .visible, presenting: aBorrar) { chat in
                Button(Lengua.t("chat-borrar"), role: .destructive) {
                    let nav = Navegacion.compartida
                    if nav.chatAbierto == chat.id { nav.chatAbierto = nil }
                    _ = Task<Void, Never> { await almacen.borrarProyecto(chat.id) }
                }
                Button(Lengua.t("chat-cancelar-caja"), role: .cancel) {}
            } message: { _ in
                Text("Se borra también en tus otros aparatos la próxima vez que sincronices. "
                    + "Queda una copia en la papelera de PinDesk por si te arrepientes.")
            }
            .alert("Nombre del chat",
                   isPresented: Binding(get: { aRenombrar != nil }, set: { if !$0 { aRenombrar = nil } })) {
                TextField("Nombre", text: $nombreNuevo)
                Button(Lengua.t("chat-cancelar-caja"), role: .cancel) { aRenombrar = nil }
                Button(Lengua.t("chat-letra-guardar")) {
                    if let chat = aRenombrar { alRenombrar(chat, nombreNuevo) }
                    aRenombrar = nil
                }
                .disabled(nombreNuevo.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
    }
}

/// **El «+» de los chats** (`MenuDeChatNuevo` de Android, del PC
/// `e3f1d60`): un chat normal, uno compartido con otras personas o unirse
/// al de otro con su codigo. Debajo, lo que en el iPad iba en la barra
/// lateral: capturar y los pines abiertos.
struct MenuDeChatNuevo: View {
    let normal: () -> Void
    let compartido: () -> Void
    /// «Chat compartido por iCloud» (la version de la App Store).
    let porICloud: (() -> Void)?
    /// «Chat compartido en la nube» (Windows c5c94e4).
    let enLaNube: (() -> Void)?
    let unirse: () -> Void
    /// El boton redondo que flota, o el «+» dentro de la caja.
    var suelto = true

    var body: some View {
        Menu {
            Section {
                Button(action: normal) {
                    Label(TextosCompartido.normal, systemImage: "bubble.left")
                    Text(TextosCompartido.normalDetalle)
                }
                if let porICloud {
                    Button(action: porICloud) {
                        Label("Chat compartido por iCloud", systemImage: "person.2.badge.plus")
                        Text("Con otras personas, también lejos de la Wi‑Fi")
                    }
                }
                Button(action: compartido) {
                    Label(TextosCompartido.compartido, systemImage: "person.2")
                    Text(TextosCompartido.compartidoDetalle)
                }
                if let enLaNube {
                    Button(action: enLaNube) {
                        Label(TextosNube.chatNuevo, systemImage: "icloud")
                        Text(TextosNube.chatNuevoDetalle)
                    }
                }
                Button(action: unirse) {
                    Label("Unirse con un código", systemImage: "qrcode.viewfinder")
                    Text("Al chat compartido de otra persona")
                }
            }
            Section {
                BotonCapturar()
                Button { GestorPinesIPad.compartido.panelAbierto.toggle() } label: {
                    Label("Pines abiertos", systemImage: "pin")
                }
            }
        } label: {
            if suelto {
                Image(systemName: "plus")
                    .font(.system(size: 24, weight: .semibold))
                    .foregroundStyle(.white)
                    .frame(width: 56, height: 56)
                    .contentShape(Circle())
                    .cristal(Circle(), interactivo: true, tinte: Color.accentColor)
            } else {
                Image(systemName: "plus")
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundStyle(Paleta.proyectos.texto)
                    .frame(width: 38, height: 38)
                    .background(Paleta.v2.cajaElegida, in: Circle())
                    .contentShape(Circle())
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Chat nuevo")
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

/// **La lista de chats**: todos, «Mensajes guardados» y el Asistente
/// arriba, los archivados al final (plegados), y con algo buscado la
/// seccion «Mensajes» de todos los chats debajo.
struct ListaProyectos<MenuFila: View>: View {
    @ObservedObject var almacen: Almacen
    /// El que se ve en la columna de la derecha (iPad), marcado.
    let elegido: String?
    /// Lo escrito en la lupa (vacio sin ella).
    let filtro: String
    @Binding var marcando: Bool
    /// La barra de abajo a la vista (la mueve el desplazamiento).
    @Binding var conBarra: Bool
    @State private var seguidor = SeguidorDeLaBarra()
    @ObservedObject private var huecos = HuecosDeLaBarra.compartidos
    @ObservedObject private var nav = Navegacion.compartida
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida
    let abrir: (String) -> Void
    /// Lo que va en el menu de cada fila (lo pone la pantalla principal).
    @ViewBuilder let menu: (FichaChat) -> MenuFila
    @ObservedObject private var chapas = ChapasDeCompartidos.compartidas
    /// La nubecita de los chats que van por la nube (`Sincro/NubeIPad.swift`).
    @ObservedObject private var nube = NubeDelMac.compartida
    @State private var verArchivados = false
    /// «Elegir varios»: los marcados (para compartirlos o borrarlos juntos).
    @State private var marcados: Set<String> = []
    @State private var preguntarBorrar = false
    @State private var verBorrados = false
    /// La seccion «Mensajes» de debajo: lo escrito, buscado en todos los
    /// chats (`Chat/BuscarEnTodosLosChats.swift`, Windows d106969).
    @StateObject private var enChats = MensajesDeLaLista()
    @ObservedObject private var logos = LogosProyecto.compartidos
    /// Cuantos chats hay **archivados de verdad** (comprimidos, fuera de la
    /// sincronizacion; Windows 0.25.21, Mac 7a8fe903). No son los
    /// «Archivados» plegables de arriba, que solo se apartan de la lista.
    @State private var comprimidos = 0
    @State private var verComprimidos = false

    /// Sin mirar mayusculas ni tildes, en el nombre o la ultima linea
    /// (`filtrar` de Windows, 02b3124).
    private func casa(_ c: FichaChat) -> Bool {
        let f = filtro.trimmingCharacters(in: .whitespaces)
        guard !f.isEmpty else { return true }
        return chatPasaElFiltro(nombre: c.nombre, resumen: c.resumen, aguja: f)
    }

    /// Con el Asistente en la barra de abajo, su chat no sale tambien aqui
    /// (Windows 6e5054f3); buscando, si.
    private func repetido(_ c: FichaChat) -> Bool {
        c.esAsistente && (huecos.conAsistente || apariencia.sencilla) && filtro.trimmingCharacters(in: .whitespaces).isEmpty
    }

    private var visibles: [FichaChat] { almacen.chats.filter { !$0.archivado && casa($0) && !repetido($0) } }
    private var archivados: [FichaChat] { almacen.chats.filter { $0.archivado && casa($0) } }
    /// Buscando, los archivados salen sin plegar (como Android: todos).
    private var archivadosAbiertos: Bool { verArchivados || !filtro.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        ScrollViewReader { lector in
            lista
                .onChange(of: nav.subirArriba) { _, _ in
                    withAnimation { lector.scrollTo(Self.arriba, anchor: .top) }
                }
        }
    }

    private static var arriba: String { "arriba-del-todo" }

    private var lista: some View {
        ScrollView {
            LazyVStack(spacing: 0) {
                Color.clear.frame(height: 1).id(Self.arriba)
                ForEach(visibles, id: \.id) { chat in fila(chat) }
                if !archivados.isEmpty || hayComprimidos { filaArchivados }
                if archivadosAbiertos {
                    ForEach(archivados, id: \.id) { chat in fila(chat) }
                    // Dentro de «Archivados», los comprimidos (una fila, su hoja).
                    if hayComprimidos { filaComprimidos }
                }
                // Debajo de los chats, los mensajes de todos que llevan
                // lo escrito.
                SeccionMensajes(mensajes: enChats, chats: almacen.chats) { e in
                    Navegacion.compartida.irAlChat(e.chat, mensaje: e.mensaje)
                }
                if visibles.isEmpty, archivados.isEmpty, enChats.encontrados.isEmpty, !filtro.isEmpty {
                    Text("Nada con «\(filtro)»")
                        .font(.system(size: 14))
                        .foregroundStyle(Paleta.proyectos.apagado)
                        .padding(.top, 24)
                }
                if filtro.isEmpty, !marcando {
                    Button("Chats borrados…") { verBorrados = true }
                        .font(.system(size: 13))
                        .foregroundStyle(Paleta.proyectos.apagado)
                        .padding(.top, 18)
                }
                // Que el ultimo no quede debajo de la barra ni del «+».
                Color.clear.frame(height: 150)
            }
        }
        .scrollDismissesKeyboard(.immediately)
        .onScrollGeometryChange(for: SeguidorDeLaBarra.Sitio.self) { g in
            SeguidorDeLaBarra.Sitio(y: g.contentOffset.y + g.contentInsets.top,
                                    tope: g.contentSize.height + g.contentInsets.top + g.contentInsets.bottom - g.containerSize.height)
        } action: { _, sitio in
            if let v = seguidor.seVe(sitio), v != conBarra { conBarra = v }
        }
        .refreshable { await almacen.cargarChats() }
        // Con el tema Cosmos, el cielo detras de la lista (`Sistema/CieloCosmos.swift`).
        .fondoCosmos(Paleta.proyectos.lista.ignoresSafeArea())
        .safeAreaInset(edge: .bottom) {
            if marcando { barraDeMarcados }
        }
        .confirmationDialog(marcados.count == 1 ? "¿Borrar 1 chat?" : "¿Borrar \(marcados.count) chats?",
                            isPresented: $preguntarBorrar, titleVisibility: .visible) {
            Button("Borrar los marcados", role: .destructive, action: borrarMarcados)
            Button(Lengua.t("chat-cancelar-caja"), role: .cancel) {}
        } message: {
            Text("Se borran también en tus otros aparatos la próxima vez que sincronices. "
                + "Queda una copia en la papelera de PinDesk por si te arrepientes.")
        }
        .sheet(isPresented: $verBorrados) {
            NavigationStack {
                VistaCopias(nucleo: almacen.nucleo) { [almacen] in Task { await almacen.cargarChats() } }
                    .navigationTitle("Chats borrados")
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button(Lengua.t("pin-cerrar")) { verBorrados = false }
                        }
                    }
            }
        }
        .sheet(isPresented: $verComprimidos) {
            HojaArchivados(almacen: almacen) { texto in CuadrosIPad.avisar(texto) }
        }
        // La chapa de compartido: al cambiar la lista (un chat nuevo, uno
        // que llego al entrar en un compartido) se vuelve a mirar.
        .onReceive(almacen.$chats) { _ in
            comprimidos = Int(almacen.nucleo.cuantosChatsArchivados())
            chapas.releer(almacen.nucleo)
            // Llego algo (o cambio un chat): la busqueda puesta se repite.
            enChats.releer()
        }
        // Tambien al nacer con algo escrito (de vuelta de otra pestana).
        .onChange(of: filtro, initial: true) { antes, texto in
            if texto != antes || !texto.isEmpty { enChats.escrito(texto, nucleo: almacen.nucleo) }
        }
    }

    /// Los comprimidos solo se ofrecen sin buscar (no entran en la busqueda).
    private var hayComprimidos: Bool {
        comprimidos > 0 && filtro.trimmingCharacters(in: .whitespaces).isEmpty && !marcando
    }

    /// «Chats archivados · N» dentro de «Archivados»: abre su hoja.
    private var filaComprimidos: some View {
        Button { verComprimidos = true } label: {
            HStack(spacing: 12) {
                Image(systemName: "archivebox.fill")
                    .font(.system(size: 16))
                    .foregroundStyle(Paleta.proyectos.apagado)
                    .frame(width: 46, height: 46)
                Text(Lengua.t("arc-titulo"))
                    .font(.system(size: 15))
                    .foregroundStyle(Paleta.proyectos.texto)
                Spacer()
                Text("\(comprimidos)")
                    .font(.system(size: 13))
                    .foregroundStyle(Paleta.proyectos.apagado)
                Image(systemName: "chevron.right")
                    .font(.system(size: 12))
                    .foregroundStyle(Paleta.proyectos.apagado)
            }
            .padding(.horizontal, 14)
            .frame(height: 54)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    /// «Archivados · N», que pliega o despliega los archivados.
    private var filaArchivados: some View {
        Button {
            withAnimation(.easeOut(duration: 0.15)) { verArchivados.toggle() }
        } label: {
            HStack(spacing: 12) {
                Image(systemName: "archivebox")
                    .font(.system(size: 18))
                    .foregroundStyle(Paleta.proyectos.texto)
                    .frame(width: 46, height: 46)
                    .background(Paleta.proyectos.buscador, in: Circle())
                Text("Archivados")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(Paleta.proyectos.texto)
                Spacer()
                Text("\(archivados.count + (hayComprimidos ? comprimidos : 0))")
                    .font(.system(size: 13))
                    .foregroundStyle(Paleta.proyectos.apagado)
                Image(systemName: archivadosAbiertos ? "chevron.up" : "chevron.down")
                    .foregroundStyle(Paleta.proyectos.apagado)
            }
            .padding(.horizontal, 14)
            .frame(height: 62)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private func fila(_ chat: FichaChat) -> some View {
        let marcado = marcados.contains(chat.id)
        return HStack(spacing: 0) {
            if marcando {
                Image(systemName: marcado ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 22))
                    .foregroundStyle(marcado ? Color.accentColor : Paleta.proyectos.apagado)
                    .padding(.leading, 12)
                    .opacity(sePuedeMarcar(chat) ? 1 : 0.3)
            }
            FilaProyecto(chat: chat, elegida: !marcando && chat.id == elegido, logo: logos.logo(chat.id),
                         compartido: chapas.personas[chat.id] != nil,
                         nube: nube.estados[chat.id])
        }
        .id(chat.id)
        .contentShape(Rectangle())
        .onTapGesture {
            if marcando {
                guard sePuedeMarcar(chat) else { return }
                if marcado { marcados.remove(chat.id) } else { marcados.insert(chat.id) }
            } else {
                abrir(chat.id)
            }
        }
        .onAppear { logos.mirar(chat.id, nucleo: almacen.nucleo) }
        .contextMenu {
            Button { abrir(chat.id) } label: { Label(Lengua.t("info-abrir"), systemImage: "bubble.left") }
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

    /// La barra de lo marcado, abajo y flotando en cristal: cuantos,
    /// Compartir, Borrar y Cancelar.
    private var barraDeMarcados: some View {
        HStack(spacing: 18) {
            Text(marcados.count == 1 ? "1 marcado" : "\(marcados.count) marcados")
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(.primary)
            Spacer(minLength: 4)
            Button {
                HojaCompartir.abrir(.proyectos(fichasMarcadas), almacen: almacen)
            } label: { Label(Lengua.t("compartir-titulo"), systemImage: "square.and.arrow.up") }
                .disabled(marcados.isEmpty)
            Button(role: .destructive) { preguntarBorrar = true } label: {
                Label("Borrar los marcados", systemImage: "trash")
            }
            .foregroundStyle(.red)
            .disabled(marcados.isEmpty)
            Button(action: dejarDeMarcar) { Label(Lengua.t("chat-cancelar-caja"), systemImage: "xmark") }
                .keyboardShortcut(.cancelAction)
        }
        .labelStyle(.iconOnly)
        .font(.system(size: 17))
        .padding(.horizontal, 18)
        .frame(height: 50)
        .cristal()
        .padding(.horizontal, 14)
        .padding(.bottom, 8)
    }

    /// «Borrar los marcados» (`proyecto-borrar-varios`): uno tras otro, y si
    /// el abierto estaba entre ellos, se cierra.
    private func borrarMarcados() {
        let ids = fichasMarcadas.filter(sePuedeMarcar).map(\.id)
        let nav = Navegacion.compartida
        if let e = nav.chatAbierto, ids.contains(e) { nav.chatAbierto = nil }
        dejarDeMarcar()
        let almacen = self.almacen
        _ = Task<Void, Never> {
            for id in ids { await almacen.borrarProyecto(id) }
        }
    }
}

/// Una fila de la lista: el avatar con su foto (o sus iniciales), el nombre y debajo
/// la ultima linea (o cuantas hojas tiene); elegida (iPad), en la pastilla
/// del color de lo puesto con el texto blanco.
struct FilaProyecto: View {
    let chat: FichaChat
    let elegida: Bool
    /// La imagen de logo, si tiene (`LogoProyecto.swift`).
    var logo: UIImage?
    /// Un chat compartido con otras personas lleva su chapa verde.
    var compartido = false
    /// Y si va por la nube, la nubecita arriba con su estado.
    var nube: EstadoNube?
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida

    /// Cuando fue lo ultimo: la hora de hoy, «ayer», el dia de la semana o la
    /// fecha (las apariencias nuevas).
    static func cuando(_ ms: Int64, ahora: Date = Date(), calendario c: Calendar = .current) -> String {
        guard ms > 0 else { return "" }
        let d = Date(timeIntervalSince1970: Double(ms) / 1000)
        if c.isDate(d, inSameDayAs: ahora) { return d.formatted(date: .omitted, time: .shortened) }
        let dias = c.dateComponents([.day], from: c.startOfDay(for: d), to: c.startOfDay(for: ahora)).day ?? 99
        if dias == 1 { return "ayer" }
        if (2 ..< 7).contains(dias) { return d.formatted(.dateTime.weekday(.abbreviated)) }
        return d.formatted(.dateTime.day().month(.abbreviated))
    }

    /// En las nuevas, la fila elegida va en gris con su letra de siempre.
    private var enBlanco: Bool { elegida && !apariencia.nueva }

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
            AvatarProyecto(chat: chat, logo: logo, lado: 50)
                .overlay(alignment: .bottomTrailing) {
                    if compartido {
                        ChapaCompartido(avatar: 50, aro: elegida ? Paleta.proyectos.filaElegida : Paleta.proyectos.lista)
                    }
                }
                .overlay(alignment: .topTrailing) {
                    if compartido, let nube {
                        ChapaNube(avatar: 50, aro: elegida ? Paleta.proyectos.filaElegida : Paleta.proyectos.lista,
                                  estado: nube)
                    }
                }
            VStack(alignment: .leading, spacing: 4) {
                Text(chat.nombre)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(enBlanco ? Color.white : Paleta.proyectos.texto)
                Text(Self.debajo(chat))
                    .font(.system(size: 14))
                    .foregroundStyle(enBlanco ? Color.white.opacity(0.85) : Paleta.proyectos.apagado)
            }
            .lineLimit(1)
            Spacer(minLength: 0)
            VStack(alignment: .trailing, spacing: 5) {
                if apariencia.nueva {
                    Text(Self.cuando(chat.tocado)).font(.system(size: 12.5)).foregroundStyle(Paleta.proyectos.apagado)
                }
                if chat.sinLeer > 0 {
                    Text("\(chat.sinLeer)")
                        .font(.system(size: 12, weight: .bold))
                        .foregroundStyle(enBlanco ? Paleta.proyectos.filaElegida : .white)
                        .padding(.horizontal, 6)
                        .frame(minWidth: 21, minHeight: 21)
                        .background(enBlanco ? Color.white : Paleta.proyectos.contador, in: Capsule())
                }
            }
            .fixedSize()
        }
        .padding(.horizontal, 12)
        .frame(height: 66)
        .background {
            if elegida {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(apariencia.nueva ? Paleta.v2.caja : Paleta.proyectos.filaElegida)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
            }
        }
        .contentShape(Rectangle())
        .hoverEffect(.highlight)
    }
}
