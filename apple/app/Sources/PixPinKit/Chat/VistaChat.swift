// **El chat de un proyecto**, como en Windows y el Mac (`Vistas.swift`):
// el papel de fondo, la cabecera en pastillas (el proyecto y la lupa), la
// conversacion por paginas y la isla de escribir abajo.
//
// La conversacion es una `LazyVStack`: solo existen las filas que se ven. Al
// abrir sale la ultima pagina y lo de antes llega detras, entero (como en
// Android y Telegram): al subir ya esta. Las fotos se miden y las cercanas
// se leen por delante (`Chat/PrecargaDelChat.swift`). Tras un
// salto (desde Buscar, el timeline, una cita) se carga solo la pagina del
// mensaje y lo de despues al bajar.
//
// En el iPad: un toque abre (la foto y el dibujo en el lienzo, la nota en su
// editor, la tabla en la hoja, un archivo en su visor), mantener pulsado
// saca el menu del mensaje (`MenuMensaje.swift`); se adjunta desde el clip
// (Fotos, Archivos, la camara, «Pegar»), soltando encima o con ⌘V.

import PhotosUI
import PixPinCore
import GameController
import SwiftUI
import UIKit
import UniformTypeIdentifiers

public struct VistaChat: View {
    @ObservedObject var almacen: Almacen
    let chat: String
    /// Estrecho (como el movil): la flecha de volver a la lista.
    var alVolver: (() -> Void)?
    @ObservedObject private var nav = Navegacion.compartida
    /// Lo que toca el menu de los mensajes: a quien se responde, lo
    /// elegido, la hoja de escribir y el aviso.
    @StateObject private var menu: ChatAbierto
    /// La lupa del chat (`Chat/BuscarEnChat.swift`).
    @StateObject private var buscador: BuscadorDelChat
    /// Compartido, el lado de cada burbuja (`Chat/ConversacionCompartida.swift`).
    @StateObject private var compartida: ConversacionDelChat
    @ObservedObject private var chapas = ChapasDeCompartidos.compartidas
    /// La escala del chat, en por ciento (`Chat/EscalaChat.swift`).
    @AppStorage(EscalaChat.clave) private var escala = EscalaChat.porDefecto
    @State private var borrador = ""
    /// Algo arrastrado encima del chat (para marcarlo).
    @State private var soltando = false
    /// El mensaje marcado tras un salto, y al que desplazarse.
    @State private var destacado: String?
    @State private var irA: String?
    /// Sube al llegar la pagina del salto: entonces se desplaza.
    @State private var saltos = 0
    /// Se esta viendo una pagina del medio: no se baja solo al final.
    @State private var enSalto = false
    /// Subido mas de un tercio de lo que se ve: sale el «↓» de Telegram
    /// (Windows 013cc70 y 2c5a3cf, `ventana_chat/al_final.rs`; Mac 94dd3e5).
    @State private var lejosDelFinal = false
    /// Sube para devolver el foco a la caja de escribir.
    @State private var focoCaja = 0
    @State private var eligiendoFotos = false
    @State private var fotos: [PhotosPickerItem] = []
    @State private var importando = false
    @State private var camara = false
    /// El escaner de documentos del sistema.
    @State private var escaner = false
    /// Grabando un mensaje de video corto; y la coleccion de stickers.
    @State private var grabandoVideo = false
    @State private var eligiendoSticker = false
    /// Las fotos elegidas, en el cuadro de enviar con su descripcion.
    @State private var porEnviar: LoteDeFotos?
    /// Elegir un proyecto o una pagina de un proyecto para adjuntar.
    @State private var eligiendoProyecto: Bool?
    /// ⇧ pulsada en el teclado del iPad: un toque marca el tramo.
    /// El panel Información del chat.
    @State private var verInfo = false
    @Environment(\.horizontalSizeClass) private var claseDeAncho
    private var estrecho: Bool { claseDeAncho == .compact }
    /// El ancho del chat: en estrecho (el iPhone) las burbujas no pasan del
    /// 86 % (`MedidasChatCompacto`).
    @State private var anchoChat: CGFloat = 0
    /// **El chat «Asignaturas»** (Windows d81934f8): sus chips, el elegido y
    /// desde cuando (lo puesto desde entonces es de ella).
    @State private var esDeAsignaturas = false
    @State private var chipsAsignaturas: [ChipAsignatura] = []
    @State private var asignaturaElegida: String?
    @State private var asignaturaDesde: Int64 = 0

    /// Compacto (el iPhone): las burbujas, relativas al ancho.
    @Environment(\.horizontalSizeClass) private var clase

    /// El ancho maximo de una burbuja (en el iPad, el de siempre).
    private var anchoBurbuja: CGFloat {
        clase == .compact ? MedidasChatCompacto.anchoBurbuja(anchoChat: anchoChat, f: f) : 560 * f
    }

    /// El lado de la IA de este chat (`EntornoDelChat`): se ve solo lo hablado
    /// con ella, y lo que se manda es para ella y se queda aqui.
    private let conIa: Bool
    /// Es el lado que se ve.
    private let activo: Bool
    /// Hay un lado de la IA: lo suyo no sale en la conversacion, y se va alli
    /// (a un mensaje, si se dice).
    private let aLaIa: ((String?) -> Void)?
    /// A las tareas de este chat, si tiene su lado.
    private let aTareas: (() -> Void)?
    /// Al que hay que ir en el lado de la IA.
    @Binding private var irEnLaIa: String?
    /// Desde cuando se esta en el (lo puesto desde entonces es de la IA).
    @State private var desdeLaIa: Int64 = .max
    @ObservedObject private var apariencia = AparienciaDeLaApp.compartida

    public init(almacen: Almacen, chat: String, alVolver: (() -> Void)? = nil) {
        self.init(almacen: almacen, chat: chat, alVolver: alVolver, conIa: false)
    }

    init(almacen: Almacen, chat: String, alVolver: (() -> Void)?, conIa: Bool, activo: Bool = true,
         aLaIa: ((String?) -> Void)? = nil, irEnLaIa: Binding<String?> = .constant(nil),
         aTareas: (() -> Void)? = nil) {
        self.conIa = conIa
        self.activo = activo
        self.aLaIa = aLaIa
        self.aTareas = aTareas
        _irEnLaIa = irEnLaIa
        self.almacen = almacen
        self.chat = chat
        self.alVolver = alVolver
        _menu = StateObject(wrappedValue: ChatAbierto(chat: chat, almacen: almacen))
        _buscador = StateObject(wrappedValue: BuscadorDelChat(chat: chat, nucleo: almacen.nucleo))
        _compartida = StateObject(wrappedValue: ConversacionDelChat(chat: chat, nucleo: almacen.nucleo))
    }

    /// La escala como factor.
    private var f: CGFloat { CGFloat(EscalaChat.valida(escala)) / 100 }

    private var ficha: FichaChat? { almacen.chats.first { $0.id == chat } }

    private var cargados: [MensajeChat] { almacen.mensajes[chat] ?? [] }
    @ObservedObject private var pendientes = PendientesDelChat.compartido

    /// El ultimo fijado de lo cargado («Mensaje fijado», arriba).
    private var fijado: MensajeChat? { hechas.fijado(cargados) }

    /// Lo que sale de la lista entera, contado una vez por lista.
    @State private var hechas = FilasHechas()
    /// Sujeta lo que se lee cuando entra lo de antes.
    @State private var ancla = AnclaDelChat()
    /// Elegir deslizando dos dedos (`Chat/ElegirConDosDedos.swift`).
    @State private var dosDedos = ElegirConDosDedos()
    /// Lo que cambia lo trae otro aparato: a quien lee arriba no se le baja.
    @State private var trayendo = false

    /// Aquel al que se responde, si sigue cargado.
    private var respondido: MensajeChat? {
        guard let id = menu.respondiendo else { return nil }
        return cargados.first { $0.id == id }
    }

    /// Lo que se ve: la conversacion cargada o, buscando, lo que casa. Lo
    /// de dentro de una carpeta no sale suelto (lo representa su tarjeta,
    /// Windows e1150e8), salvo con la lupa o al ir a el desde su carpeta.
    private var filas: [MensajeChat] {
        if buscador.enLista { return buscador.hallados.map(\.mensaje) }
        let todas = hechas.filas(cargados, salvo: destacado)
        // Con una asignatura elegida arriba, solo lo suyo (y lo recien puesto,
        // que aun no lleva la etiqueta).
        let asignatura = esDeAsignaturas && !conIa ? asignaturaElegida : nil
        guard conIa || aLaIa != nil || asignatura != nil else { return todas }
        return hechas.lado("\(conIa)|\(aLaIa != nil)|\(asignatura ?? "")|\(asignaturaDesde)", todas) { m in
            guard seVeAqui(m) else { return false }
            guard let a = asignatura else { return true }
            if let suya = m.asignatura { return FilaDeAsignaturas.misma(suya, a) }
            return m.cuando >= asignaturaDesde
        }
    }

    /// Lo que solo se ve en el lado de la IA. Un documento que hizo ella (un
    /// lienzo, una tabla) tambien es del chat.
    static func soloDeLaIa(_ m: MensajeChat) -> Bool {
        m.conLaIa && !(m.esDelAsistente && m.clase != "NOTA")
    }

    private func seVeAqui(_ m: MensajeChat) -> Bool {
        conIa ? m.conLaIa : aLaIa == nil || !Self.soloDeLaIa(m)
    }

    private static func ahoraMs() -> Int64 { Int64(Date().timeIntervalSince1970 * 1000) }

    /// Lo puesto desde el lado de la IA sin mencionarla (una foto, un archivo),
    /// suyo. Lo que ella crea mientras contesta es del chat.
    private func marcarLoDeLaIa() async {
        guard conIa, activo else { return }
        if AsistenteEnElChat.compartido.ocupado(chat) {
            desdeLaIa = Self.ahoraMs() + 1
            return
        }
        let (nucleo, chat, desde) = (almacen.nucleo, self.chat, desdeLaIa)
        let n = await Task.detached(priority: .userInitiated) {
            (try? nucleo.iaLoNuevoEsSuyo(chat: chat, desdeMs: desde)) ?? 0
        }.value
        if n > 0 { await almacen.abrir(chat: chat) }
    }

    /// Lo que se escribe para la IA del chat, sin la mencion delante: aqui ya
    /// se sabe para quien es.
    private func comoSeVe(_ m: MensajeChat) -> MensajeChat {
        guard conIa, !m.esDelAsistente, m.texto.lowercased().hasPrefix(Self.mencion) else { return m }
        var x = m
        x.texto = m.texto.dropFirst(Self.mencion.count).trimmingCharacters(in: .whitespacesAndNewlines)
        return x
    }

    static let mencion = "@asistente"

    /// Lee si este es el chat «Asignaturas» y sus chips.
    private func mirarAsignaturas() async {
        let nucleo = almacen.nucleo
        let chat = self.chat
        let (es, chips) = await Task.detached(priority: .utility) { () -> (Bool, [ChipAsignatura]) in
            let es = nucleo.chatDeAsignaturas() == chat
            return (es, es ? nucleo.chipsDeAsignaturas(desfaseMs: 0) : [])
        }.value
        esDeAsignaturas = es
        chipsAsignaturas = chips
    }

    /// Lo nuevo con un chip elegido es de esa asignatura (Windows
    /// `etiquetar_lo_nuevo`).
    private func etiquetarLoNuevo() {
        guard esDeAsignaturas, let a = asignaturaElegida else { return }
        let nucleo = almacen.nucleo
        let chat = self.chat
        let desde = asignaturaDesde
        let almacen = self.almacen
        Task {
            let n = await Task.detached(priority: .utility) {
                (try? nucleo.etiquetarLoNuevo(chat: chat, nombre: a, desdeMs: desde)) ?? 0
            }.value
            if n > 0 { await almacen.abrir(chat: chat) }
        }
    }

    /// El resultado elegido con ↑ ↓, buscando.
    private var elegidoEnBusqueda: String? {
        guard buscador.filtrando, let i = buscador.elegido else { return nil }
        return buscador.hallados[safe: i]?.id
    }

    private var idsCargados: [String] { cargados.map(\.id) }

    /// Sin los lados del chat (la clasica), las de todos.
    private static func aLasTareas() {
        guard Disponible.puede(Disponible.tareas) else { return Disponible.ofrecerPro(Disponible.tareas) }
        let nav = Navegacion.compartida, antes = nav.enFunciones
        nav.abrirFuncion(.tareas)
        nav.enFunciones = antes
    }

    /// La cabecera (aparte: junta en `body` es demasiado para el compilador).
    private var cabecera: some View {
        let biblioteca: (() -> Void)? = ficha?.esGuardados == true ? { [almacen] in BibliotecaAudio.abrir(almacen: almacen) } : nil
        return CabeceraChat(almacen: almacen, ficha: ficha, deLaIa: conIa, personas: chapas.personas[chat], alVolver: alVolver,
                     buscar: { buscador.abrir() }, elegir: { empezarAElegir() },
                     escala: $escala, avisar: { menu.avisar($0) },
                     biblioteca: biblioteca,
                     informacion: { verInfo = true },
                     nuevaCarpeta: { [almacen, chat, menu] in
                         // Como el Mac: nace con el nombre listo para
                         // escribirlo («Cuaderno» no dice nada).
                         _ = Task<Void, Never> { @MainActor in
                             guard let c = await AccionesCarpeta.crear(en: chat, con: nil, almacen: almacen) else { return }
                             menu.escritura = .renombrar(c)
                         }
                     },
                     figuras: { [almacen, chat] in VistaFiguras.abrir(almacen: almacen, chat: chat) },
                     aTareas: aTareas ?? { Self.aLasTareas() })
    }

    @ObservedObject private var panelLateral = PanelLateralDelChat.compartido
    @ObservedObject private var charla = CharlaALaVista.compartida

    public var body: some View {
        HStack(spacing: 0) {
            cuerpoDelChat
            // El panel lateral (Windows 6de38053, Android 0.256, Mac f37dd29):
            // chats, cuadernos, clases y reuniones; soltar ahi lo arrastrado.
            // Con el ancho del iPad (en el iPhone no cabe).
            if panelLateral.abierto, clase != .compact {
                Divider()
                VistaPanelLateral(almacen: almacen, chatAbierto: chat).frame(width: 300)
            }
        }
    }

    /// **Lo de arriba y lo de abajo flotan** (el usuario, 24-dic, como
    /// Telegram): la conversacion ocupa toda la pantalla y pasa por detras,
    /// difuminada en el color del papel (`FundidoDelBorde`).
    /// (En dos trozos: junto con sus hojas y dialogos, el compilador no
    /// puede con ello.)
    private var conversacionAlDia: some View {
        conversacionDeslizable
            .safeAreaInset(edge: .top, spacing: 0) {
                VStack(spacing: 0) { arriba }
                    .background { bordeDelPapel(.top) }
            }
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if charla.si {
                    // La barra de conversar trae su caja.
                    Color.clear.frame(height: CharlaALaVista.alto)
                } else {
                    VStack(spacing: 0) { abajo }
                        .background { bordeDelPapel(.bottom) }
                }
            }
        .background(PapelChat().ignoresSafeArea())
        .task {
            if conIa {
                // Lo del chat ya esta cargado: aqui solo falta lo de antes.
                if almacen.mensajes[chat] == nil { await almacen.abrir(chat: chat) }
                await almacen.cargarAnteriores(chat: chat)
                return
            }
            // Si se vino por un salto, la carga es la suya.
            if atenderSalto() || enSalto { return }
            await almacen.abrir(chat: chat)
            await almacen.prepararFotos(chat: chat)
            await almacen.cargarAnteriores(chat: chat)
            await almacen.prepararFotos(chat: chat)
            await menu.recogerRestos()
        }
        .onReceive(nav.$saltoAMensaje) { _ in if !conIa { _ = atenderSalto() } }
        .onChange(of: irEnLaIa, initial: true) { _, id in
            guard conIa, let id else { return }
            irEnLaIa = nil
            // Recien nacida, que la lista este puesta.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { ir(a: id) }
        }
        .onChange(of: activo, initial: true) { _, si in if conIa, si { desdeLaIa = Self.ahoraMs() } }
        // Compartido, de quien es cada burbuja: al cambiar lo que se ve o
        // quien esta dentro (Windows b89c058).
        .task(id: FilasHechas.firma(filas)) { compartida.releer(filas) }
        .onChange(of: chapas.personas[chat]) { _, _ in compartida.releer(filas) }
        // Lo que trae otro aparato al sincronizar: se relee (si no se esta
        // en un salto, que se perderia).
        .onReceive(NotificationCenter.default.publisher(for: .pixpinTrajoCambios)) { _ in
            guard !enSalto, !conIa else { return }
            trayendo = true
            Task {
                await almacen.abrir(chat: chat)
                await almacen.prepararFotos(chat: chat)
                trayendo = false
            }
        }
        // Lo elegido que ya no esta cargado (borrado, otra pagina) se olvida.
        .task(id: chat) { await mirarAsignaturas() }
        .onChange(of: almacen.mensajes[chat]?.count) { _, _ in
            menu.eleccion.quedarse(con: Set(idsCargados))
            etiquetarLoNuevo()
            if conIa { Task { await marcarLoDeLaIa() } }
        }
        .onAppear(perform: alAparecer)
    }

    private func bordeDelPapel(_ borde: VerticalEdge) -> some View {
        FundidoDelBorde(borde: borde, papel: borde == .top ? Paleta.proyectos.papelArriba : Paleta.proyectos.papelAbajo)
    }

    private func alAparecer() {
        menu.irA = { id in ir(a: id) }
        buscador.cabe = seVeAqui
        // Lo de las capturas, en el chat.
        if conIa { return prepararDosDedos() }
        CompartirDelIPad.activar()
        prepararDosDedos()
        // Las capturas (`-PixPinModo buscar`).
        let d = UserDefaults.standard
        if d.string(forKey: "PixPinSeccion") == "chat", d.string(forKey: "PixPinModo") == "buscar" {
            buscador.abrir()
            buscador.texto = "a"
        }
        if d.string(forKey: "PixPinModo") == "fotos", let s = d.string(forKey: "PixPinFicha"), s == "YES" {
            verInfo = true
        } else if d.string(forKey: "PixPinModo") == "fotos" {
            DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { paraLasCapturas(d) }
        }
    }

    private func prepararDosDedos() {
        dosDedos.orden = { filas.map(\.id) }
        dosDedos.elegidos = { [menu] in menu.eleccion.ids }
        dosDedos.poner = { [menu] nuevos, ultimo in
            withAnimation(.easeOut(duration: 0.12)) { menu.eleccion.poner(nuevos, ultimo: ultimo) }
        }
        ancla.alTenerLista = { [dosDedos] s in dosDedos.ir(a: s) }
    }

    /// Lo que se ve en las capturas del chat (`-PixPinModo fotos`).
    private func paraLasCapturas(_ d: UserDefaults) {
        if d.string(forKey: "PixPinAvisos") == "YES" {
            // Un recordatorio y una llamada.
            borrador = "Revisar el encofrado"
            enviar(con: AvisoElegido(cuando: Date().addingTimeInterval(3600), forma: .notificacion))
            borrador = "Llamar al ingeniero Ramos"
            enviar(con: AvisoElegido(cuando: Date().addingTimeInterval(7200), forma: .llamada))
            // Y una nota de voz esperando en la caja.
            let t = FileManager.default.temporaryDirectory.appendingPathComponent("captura.m4a")
            try? Data([0]).write(to: t)
            var picos: [Int32] = []
            for i in 0 ..< 90 {
                let x = Double(i)
                let y: Double = sin(x / 3) * cos(x / 11)
                picos.append(Int32(200 + 180 * y))
            }
            PendientesDelChat.compartido.poner(t, como: "voz.m4a", .voz, duracionMs: 8400, picos: picos, en: chat)
            return
        }
        if let m = cargados.last(where: { $0.clase == "IMAGEN" }) { ir(a: m.id) }
        // Y un par elegidos, para ver la barra.
        if d.bool(forKey: "PixPinElegidos") {
            menu.eleccion.poner(Set(cargados.suffix(2).map(\.id)), ultimo: cargados.last?.id ?? "")
        }
    }

    private var cuerpoDelChat: some View {
        conversacionAlDia
        // Describir, cambiar el nombre o la hora de avisar.
        .sheet(item: $menu.escritura) { e in
            HojaEscritura(escritura: e, guardar: { menu.guardar(e, $0) },
                          recordar: { m, cuando in menu.recordar(m, en: cuando) })
        }
        .sheet(item: $menu.compartiendo) { c in
            ActividadCompartir(cosas: c.cosas).ignoresSafeArea()
        }
        .confirmationDialog(ConfirmarBorrar.titulo(cuantos: menu.aBorrar?.count ?? 1),
                            isPresented: Binding(get: { menu.aBorrar != nil },
                                                 set: { if !$0 { menu.aBorrar = nil } }),
                            titleVisibility: .visible, presenting: menu.aBorrar) { ids in
            Button(Lengua.t("chat-borrar"), role: .destructive) { borrar(ids) }
            Button(Lengua.t("chat-cancelar-caja"), role: .cancel) {}
        } message: { _ in
            Text(ConfirmarBorrar.aviso)
        }
        .confirmationDialog(menu.planBorrar.map { p in
                                p.nombre.trimmingCharacters(in: .whitespaces).isEmpty
                                    ? Lengua.t("borr-cont-pregunta-sin-nombre")
                                    : Lengua.t("borr-cont-pregunta", ["nombre": p.nombre])
                            } ?? "",
                            isPresented: Binding(get: { menu.planBorrar != nil },
                                                 set: { if !$0 { menu.planBorrar = nil } }),
                            titleVisibility: .visible, presenting: menu.planBorrar) { plan in
            Button(Lengua.t("borr-cont-borrar-todo"), role: .destructive) { borrarContenedor(plan, conservar: false) }
            if plan.hayFotos {
                Button(Lengua.t("borr-cont-conservar-fotos")) { borrarContenedor(plan, conservar: true) }
            }
            Button(Lengua.t("chat-cancelar-caja"), role: .cancel) {}
        } message: { plan in
            Text(Lengua.t("borr-cont-texto", ["n": plan.cuantos, "dias": 30]))
        }
        .overlay(alignment: .bottom) {
            if let t = menu.deshacer {
                AvisoDeDeshacer(texto: t) { menu.pulsarDeshacer() }.padding(.bottom, 70 * f)
            } else if let aviso = menu.aviso {
                AvisoDelChat(texto: aviso).padding(.bottom, 70 * f)
            }
        }
        .animation(.easeOut(duration: 0.15), value: menu.aviso)
        .animation(.easeOut(duration: 0.15), value: menu.deshacer)
        // Soltar ficheros o fotos en el chat los adjunta (se copian).
        .onDrop(of: EntradaDeFicheros.tipos, isTargeted: $soltando) { proveedores in
            // Una burbuja de PixPin soltada aqui mismo no se adjunta otra vez.
            if ArrastrarBurbuja.esDeUnaBurbuja(proveedores) { return false }
            let (chat, almacen) = (self.chat, self.almacen)
            Task { @MainActor in await EntradaDeFicheros.soltar(proveedores, en: chat, almacen: almacen) }
            return true
        }
        .overlay {
            if soltando {
                RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(Paleta.chat.enviar, style: StrokeStyle(lineWidth: 3, dash: [8, 5]))
                    .padding(4)
                    .allowsHitTesting(false)
            }
        }
        .photosPicker(isPresented: $eligiendoFotos, selection: $fotos, maxSelectionCount: 30,
                      matching: .any(of: [.images, .videos]))
        .onChange(of: fotos) { _, nuevas in
            guard !nuevas.isEmpty else { return }
            fotos = []
            adjuntarFotos(nuevas)
        }
        .fileImporter(isPresented: $importando, allowedContentTypes: [.item], allowsMultipleSelection: true) { r in
            guard case let .success(urls) = r, !urls.isEmpty else { return }
            adjuntarDeArchivos(urls)
        }
        .sheet(item: $porEnviar) { lote in
            HojaEnviarFotos(lote: lote, proyecto: ficha?.nombre ?? "") { fotos, descripcion in
                let (chat, almacen) = (self.chat, self.almacen)
                Task { await almacen.enviar(fotos: fotos, descripcion: descripcion, en: chat) }
            }
        }
        .sheet(isPresented: Binding(get: { eligiendoProyecto != nil }, set: { if !$0 { eligiendoProyecto = nil } })) {
            HojaElegirProyecto(almacen: almacen, chat: chat, conPaginas: eligiendoProyecto == true,
                               alElegirProyecto: { p in
                                   let (chat, almacen) = (self.chat, self.almacen)
                                   Task { await almacen.adjuntar(proyecto: p.id, en: chat) }
                               },
                               alElegirPagina: { p, pagina in
                                   let (chat, almacen) = (self.chat, self.almacen)
                                   Task { await almacen.adjuntar(pagina: pagina, de: p.id, en: chat) }
                               })
        }
        .fullScreenCover(isPresented: $camara) {
            CamaraChat(alHacer: { foto in
                guard let datos = foto.jpegData(compressionQuality: 0.9) else { return }
                let (chat, almacen) = (self.chat, self.almacen)
                Task { await almacen.adjuntar(datos: datos, formato: "jpg", en: chat) }
            }, alAcabar: { camara = false })
            .ignoresSafeArea()
        }
        .modifier(VideoYStickersDelChat(chat: chat, almacen: almacen, grabando: $grabandoVideo, eligiendo: $eligiendoSticker))
        .fullScreenCover(isPresented: $escaner) {
            EscanerDelChat { url in
                escaner = false
                guard let url else { return }
                let (chat, almacen) = (self.chat, self.almacen)
                Task {
                    await almacen.adjuntar(urls: [url], en: chat)
                    try? FileManager.default.removeItem(at: url)
                }
            }
            .ignoresSafeArea()
        }
        .background { atajos }
        // En el iPhone, a pantalla completa; en el iPad, en su hoja.
        .fullScreenCover(isPresented: Binding(get: { verInfo && estrecho }, set: { verInfo = $0 })) {
            VistaInfoChat(almacen: almacen, chat: chat, titulo: ficha?.nombre ?? "")
        }
        .sheet(isPresented: Binding(get: { verInfo && !estrecho }, set: { verInfo = $0 })) {
            VistaInfoChat(almacen: almacen, chat: chat, titulo: ficha?.nombre ?? "")
        }
    }

    // MARK: La conversacion

    /// La cabecera y las franjas que salen debajo de ella.
    @ViewBuilder private var arriba: some View {
        // Una sola barra, que es la de lo que se hace: con mensajes elegidos,
        // que hacer con ellos; buscando, la de buscar; si no, el nombre.
        ZStack {
            if !menu.eleccion.vacia {
                BarraDeElegidos(c: menu).transition(.opacity)
            } else if buscador.abierto {
                BarraBuscarEnChat(buscador: buscador, verEnContexto: verEnContexto).transition(.opacity)
            } else {
                cabecera.transition(.opacity)
            }
        }
        .animation(.easeOut(duration: 0.18), value: buscador.abierto)
        .animation(.easeOut(duration: 0.18), value: menu.eleccion.vacia)
        if ficha?.esAsistente == true, !buscador.abierto {
            CabeceraDelAsistente(almacen: almacen, chat: chat, compacta: apariencia.nueva)
        }
        if esDeAsignaturas, !conIa, !chipsAsignaturas.isEmpty {
            FilaDeAsignaturas(chips: chipsAsignaturas, elegida: asignaturaElegida) { cual in
                asignaturaElegida = cual
                asignaturaDesde = Int64(Date().timeIntervalSince1970 * 1000)
            }
        }
        // Con la IA no: lo fijado es del chat.
        if let fijado, !conIa, seVeAqui(fijado), !buscador.abierto {
            BarraDeFijado(fijado: fijado) { ir(a: fijado.id) }
        }
        // «Enviados» (Windows 72a39366): cuanto dura lo de aqui.
        if !conIa, chat == idDeEnviados() {
            FranjaDeEnviados(almacen: almacen, chat: chat)
        }
    }

    @ViewBuilder private var mensajesEnFila: some View {
        // Solo si se llega antes que la tanda. Con su `id`: si
        // sigue a la vista tras una, pide la otra (antes pedia
        // una sola vez y se quedaba girando).
        if !buscador.enLista, almacen.quedanAnteriores(chat: chat) {
            ProgressView().frame(maxWidth: .infinity)
                .task(id: almacen.inicioCargado(chat)) { await almacen.cargarAnteriores(chat: chat) }
        }
        let lista = filas
        ForEach(hechas.sitios(lista)) { sitio in
            let i = sitio.indice, m = lista[i]
            // El dia y su primer mensaje, en una pieza.
            VStack(alignment: .leading, spacing: 6 * f) {
                if !buscador.enLista, SeparadorDeDia.cambia(lista[safe: i - 1], m) {
                    SeparadorDeDia(cuando: m.cuando)
                }
                fila(m)
                    // Deslizar a la izquierda para responder, como
                    // Telegram (Windows 9b09dccf, Mac 6366624).
                    .modifier(DeslizarParaResponder(id: m.id, filas: dosDedos.filas) { menu.responder(m) })
            }
            .id(m.id)
            .onAppear { asoma(i, de: lista) }
        }
        if !buscador.enLista, almacen.quedanPosteriores(chat: chat) {
            ProgressView().frame(maxWidth: .infinity)
                .task(id: lista.count) { await almacen.cargarPosteriores(chat: chat) }
        }
    }

    private var conversacionDeslizable: some View {
        ScrollViewReader { lector in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 6 * f) { mensajesEnFila }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .background { SujetarElChat(ancla: ancla) }
            }
            .defaultScrollAnchor(.bottom)
            .onReceive(NotificationCenter.default.publisher(for: .pindeskEntranAntes)) { aviso in
                if aviso.object as? String == chat { ancla.guardar() }
            }
            .scrollDismissesKeyboard(.immediately)
            // Cuanto queda por debajo de lo que se ve (`al_final::se_ve`).
            .onScrollGeometryChange(for: Bool.self) { geo in
                geo.contentSize.height - geo.visibleRect.maxY > geo.containerSize.height / 3
            } action: { _, lejos in
                lejosDelFinal = lejos
            }
            .overlay(alignment: .bottomTrailing) {
                // El «↓»: vuelve al ultimo mensaje y lo deja pegado al final
                // (lo nuevo que llegue se sigue viendo).
                if lejosDelFinal || enSalto, !buscador.abierto {
                    BotonDeCristal("chevron.down", ayuda: "Ir al último mensaje") { alUltimo(lector) }
                        .padding(14)
                        .transition(.opacity)
                }
            }
            .overlay {
                // Buscando, que no hay nada lo dice la barra de abajo.
                if !buscador.enLista, apariencia.nueva, conIa || ficha?.esAsistente == true, filas.isEmpty {
                    EmpezarConLaIa(delAsistente: !conIa) { texto in
                        borrador = texto
                        enviar()
                    }
                } else if !buscador.enLista, sinNada {
                    PildoraDelPapel(texto: "Aún no hay nada aquí")
                }
            }
            .onChange(of: almacen.mensajes[chat]?.last?.id) { antes, ultimo in
                // Al abrir ya sale por el final.
                if let ultimo, antes != nil, !enSalto, !buscador.filtrando, !(trayendo && lejosDelFinal) {
                    ancla.soltar()
                    withAnimation(.easeOut(duration: 0.2)) { lector.scrollTo(filas.last?.id ?? ultimo, anchor: .bottom) }
                }
            }
            // La caja crece (algo espera para enviarse) o el ultimo gana su hora:
            // quien estaba al final sigue viendolo entero.
            .onChange(of: alturaDelFinal) { _, _ in
                guard !lejosDelFinal, !enSalto, !buscador.abierto, let ultimo = filas.last?.id else { return }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) {
                    ancla.soltar()
                    withAnimation(.easeOut(duration: 0.2)) { lector.scrollTo(ultimo, anchor: .bottom) }
                }
            }
            .onChange(of: saltos) { _, _ in
                guard let id = irA else { return }
                // Es de la IA: se ve en su lado.
                if let aLaIa, let m = cargados.first(where: { $0.id == id }), Self.soloDeLaIa(m) {
                    irA = nil
                    return aLaIa(id)
                }
                // Una vuelta despues: que la pila perezosa ya tenga la fila.
                // Sin animar: la pagina es otra, y lo de alrededor llega ya.
                DispatchQueue.main.async {
                    ancla.soltar()
                    lector.scrollTo(id, anchor: .center)
                }
            }
            // Buscando, lo elegido (al escribir o con ↑ ↓) se ve: en la lista
            // se desplaza; en la conversacion, a su pagina, cuando se deja de
            // teclear.
            .task(id: "\(elegidoEnBusqueda ?? "")|\(buscador.comoLista)") {
                guard let id = elegidoEnBusqueda else { return }
                if !buscador.comoLista {
                    try? await Task.sleep(for: .milliseconds(250))
                    guard !Task.isCancelled, let h = buscador.hallados.first(where: { $0.id == id }) else { return }
                    irAlHallado(h)
                    return
                }
                DispatchQueue.main.async {
                    ancla.soltar()
                    lector.scrollTo(id, anchor: .center)
                }
            }
        }
        .environment(\.font, .system(size: 15 * f))
        .environment(\.escalaChat, f)
        .environment(\.topeBurbujaChat, anchoBurbuja)
        .environment(\.agujaDelChat, buscador.filtrando ? buscador.texto : "")
        // Sin el relleno de los lados (12 y 12).
        .onGeometryChange(for: CGFloat.self) { max(0, $0.size.width - 24) } action: { anchoChat = $0 }
    }

    /// No hay nada que ver: el chat vacio, o todo lo suyo es de la IA.
    private var sinNada: Bool {
        if cargados.isEmpty { return almacen.totales[chat] == 0 }
        return aLaIa != nil && !almacen.quedanAnteriores(chat: chat) && filas.isEmpty
    }

    /// Cambia cuando lo hace el alto de lo del final sin que llegue nada nuevo.
    private var alturaDelFinal: String {
        "\(pendientes.porChat[chat]?.count ?? 0)|\(cargados.last?.recuerdaEn ?? 0)"
    }

    /// Lo de abajo: la barra de lo elegido, o de la
    /// respuesta, lo que suena y la isla.
    @ViewBuilder private var abajo: some View {
        if let respondido, !buscador.abierto {
            BarraDeRespuesta(citado: respondido) { menu.respondiendo = nil }
        }
        // Lo que suena, encima de la caja de escribir (D3).
        BarraReproductor().padding(.horizontal, MedidasIsla.margenX).padding(.top, 4)
        // Lo que se esta escuchando en voz alta («Escuchar» de un mensaje).
        BarraEscucharSuelta().padding(.horizontal, MedidasIsla.margenX).padding(.top, 4)
        if buscador.abierto {
            PieDeBuscarEnChat(buscador: buscador) { irAlHallado($0) }
        } else {
            isla
        }
    }

    private var isla: some View {
        IslaDeEscribir(borrador: $borrador, chat: chat, almacen: almacen, foco: focoCaja,
                       enviar: { enviar() }, enviarCon: { enviar(con: $0) }, escaparVacio: escaparVacio,
                       pegarAdjuntos: { [menu] campo in
                           // Con texto escrito, una foto va dentro de lo
                           // escrito: sale una sola nota (`Chat/NotaRica.swift`).
                           EntradaDeFicheros.pegarEnLaNota(en: chat, almacen: almacen, campo: campo,
                                                           avisar: { menu.avisar($0) })
                               || EntradaDeFicheros.pegar(en: chat, almacen: almacen)
                       },
                       adjuntar: adjuntar,
                       pista: conIa ? "Pregunta sobre este chat" : apariencia.nueva && ficha?.esAsistente == true ? "Pregunta algo" : nil,
                       // (En un chat compartido, lo hablado no es de los demas
                       // salvo que se hable desde el lado de la IA.)
                       hablar: apariencia.nueva && Disponible.ve(Disponible.asistente)
                           ? { [chat, deOtros = chapas.personas[chat] != nil && !conIa] in
                               AgenteGlobal.compartido.conversar(chat: deOtros ? nil : chat)
                           } : nil)
            .environment(\.escalaChat, f)
    }

    /// Una burbuja con lo suyo: la marca del salto o del resultado elegido,
    /// lo elegido, el toque y el menu.
    /// La burbuja y, si es de una asignatura, su chapa (Windows d81934f8).
    private func burbuja(_ m: MensajeChat) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            BurbujaChat(mensaje: comoSeVe(m), chat: chat, almacen: almacen,
                        citado: citado(por: m), irACita: { ir(a: m.respondeA ?? "") })
            if let a = m.asignatura { ChapaDeAsignatura(nombre: a).padding(.leading, 12) }
        }
    }

    private func fila(_ m: MensajeChat) -> some View {
        let elegida = menu.eleccion.ids.contains(m.id)
        let marcada = m.id == destacado || m.id == elegidoEnBusqueda
        // Compartido: lo mio a la derecha, lo de los demas a la izquierda
        // (`Chat/ConversacionCompartida.swift`); un chat normal, como siempre.
        let lado = compartida.lados[m.id]
        let mia = lado?.mio == true
        return HStack(alignment: .center, spacing: 8) {
            if !menu.eleccion.vacia {
                Image(systemName: elegida ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 22))
                    .foregroundStyle(elegida ? Paleta.chat.enviar : Color.white.opacity(0.8))
                    .transition(.move(edge: .leading).combined(with: .opacity))
            }
            if mia { Spacer(minLength: EnSuLado.margenContrario(f)) }
            burbuja(m)
                .overlay {
                    if marcada {
                        RoundedRectangle(cornerRadius: 17 * f, style: .continuous)
                            .strokeBorder(Paleta.chat.enviar, lineWidth: 2)
                    }
                }
                .contextMenu {
                    MenuDeMensaje(m: m, c: menu) { propias(m) }
                }
                // Llevarla a otra app (Split View, Slide Over): su fichero,
                // la foto con lo anotado, el lienzo en PNG o el texto.
                .onDrag { ArrastrarBurbuja.proveedor(m, chat: chat, almacen: almacen) }
                .modifier(EnSuLado(lado: lado, f: f))
                .frame(maxWidth: anchoBurbuja, alignment: mia ? .trailing : .leading)
            if !mia { Spacer(minLength: lado == nil ? 0 : EnSuLado.margenContrario(f)) }
        }
        .padding(.vertical, 1)
        .background {
            if elegida {
                Paleta.chat.enviar.opacity(0.16).padding(.horizontal, -12)
            } else if marcada {
                Paleta.proyectos.filaElegida.opacity(0.35).padding(.horizontal, -12)
            }
        }
        .contentShape(Rectangle())
        .onTapGesture { toque(m) }
    }

    /// Lo propio de cada burbuja en su menu (va con lo diario).
    @ViewBuilder private func propias(_ m: MensajeChat) -> some View {
        switch m.clase {
        case "IMAGEN":
            Button { abrir(m) } label: { Label(Lengua.t("v2menus-anotar-encima"), systemImage: "pencil.tip.crop.circle") }
            Button { vistaRapida(m) } label: { Label("Vista rápida", systemImage: "eye") }
            if !Stickers.es(m) {
                Button {
                    let (chat, almacen) = (self.chat, self.almacen)
                    Task {
                        guard let u = await resolverFichero(m, chat, almacen), let d = try? Data(contentsOf: u) else { return }
                        await almacen.hacerSticker(de: d, para: chat)
                    }
                } label: { Label("Crear sticker", systemImage: "face.smiling") }
            }
        case "ARCHIVO":
            Button { abrir(m) } label: { Label(Lengua.t("info-abrir"), systemImage: "arrow.up.right.square") }
            Button { vistaRapida(m) } label: { Label("Vista rápida", systemImage: "eye") }
        case "VOZ":
            Button { transcribir(m) } label: {
                Label(m.transcripcion?.isEmpty == false ? "Volver a pasar a texto" : "Pasar a texto",
                      systemImage: "captions.bubble")
            }
            // Una clase grabada: «Estudiar la clase» lo pone el menu comun
            // (`MenuDeMensaje`), tambien en sus capturas y su video.
        case "DIBUJO":
            Button { abrir(m) } label: { Label("Abrir en lienzo", systemImage: "pencil.and.scribble") }
        case "TABLA":
            Button { abrir(m) } label: { Label("Abrir la hoja", systemImage: "tablecells") }
        case "MINIAPP" where BurbujaTablaChat.esTabla(m):
            Button { abrir(m) } label: { Label("Abrir la hoja", systemImage: "tablecells") }
        case "MINIAPP" where BurbujaTareas.esTareas(m):
            Button { abrir(m) } label: { Label(Lengua.t("horario-abrir-tareas"), systemImage: "checklist") }
        case "PAGINA":
            Button { abrir(m) } label: { Label("Dibujar encima", systemImage: "pencil.tip.crop.circle") }
        case "PROYECTO":
            Button { abrir(m) } label: { Label("Abrir el proyecto", systemImage: "folder") }
        case "CROQUIS":
            Button { abrir(m) } label: { Label("Ver en 3D", systemImage: "cube") }
        default:
            EmptyView()
        }
        if VentanasDeVisor.sePuede, ChatAbierto.abreVisor(m) {
            Button { abrir(m, enOtraVentana: true) } label: {
                Label("Abrir en otra ventana", systemImage: "macwindow.on.rectangle")
            }
        }
    }

    /// Aquel al que responde `m`, si esta cargado.
    private func citado(por m: MensajeChat) -> MensajeChat? {
        guard let id = m.respondeA, !id.isEmpty else { return nil }
        return hechas.mensaje(id, en: cargados)
    }

    /// Una fila entra en pantalla: lo de sus vecinas se prepara ya, y si
    /// queda poco por encima se pide otra tanda.
    private func asoma(_ i: Int, de lista: [MensajeChat]) {
        guard !buscador.enLista else { return }
        let lado = EncajeDeFoto.hueco(escala: f, tope: anchoBurbuja).height
        PrecargaDelChat.alrededor(de: i, en: lista, chat: chat, almacen: almacen, lado: Int(lado * 2))
        guard i < (enSalto ? PrecargaDelChat.margenEnSalto : PrecargaDelChat.margen),
              almacen.quedanAnteriores(chat: chat) else { return }
        let (almacen, chat) = (self.almacen, self.chat)
        Task {
            await almacen.cargarAnteriores(chat: chat)
            await almacen.prepararFotos(chat: chat)
        }
    }

    // MARK: Tocar y abrir

    /// Un toque: con alguno elegido, lo alterna (Windows); si no, abre.
    private func toque(_ m: MensajeChat) {
        // ⇧ + toque (teclado del iPad): todo lo de entre el ultimo tocado y
        // este, como Mayus+clic en Windows (`marcar.rs`).
        if mayusPulsada() {
            withAnimation(.easeOut(duration: 0.15)) { menu.eleccion.tramo(hasta: m.id, en: idsCargados) }
            return
        }
        if !menu.eleccion.vacia {
            withAnimation(.easeOut(duration: 0.15)) { menu.eleccion.alternar(m.id) }
        } else if buscador.enLista, let i = buscador.hallados.firstIndex(where: { $0.id == m.id }) {
            // En la lista de lo encontrado, a su sitio en la conversacion.
            buscador.elegido = i
            withAnimation(.easeOut(duration: 0.18)) { buscador.comoLista = false }
        } else if !Stickers.es(m) {
            abrir(m)
        }
    }

    private func empezarAElegir() {
        guard let ultimo = cargados.last else { return }
        withAnimation(.easeOut(duration: 0.15)) { menu.eleccion.alternar(ultimo.id) }
    }

    /// **Abre un mensaje** con su visor, como el clic de Windows: la foto en
    /// su lienzo, el dibujo en el editor, la nota en el suyo, la tabla en la
    /// hoja y un archivo segun su tipo.
    private func abrir(_ m: MensajeChat, enOtraVentana: Bool = false) {
        let (chat, almacen) = (self.chat, self.almacen)
        // «Abrir en otra ventana»: el visor va a una ventana suya (Stage Manager).
        let nav = enOtraVentana ? VentanasDeVisor.navegacionAparte() : self.nav
        switch m.clase {
        case "IMAGEN":
            Task {
                guard let url = await resolverFichero(m, chat, almacen) else { return }
                nav.abrir(.lienzo(chat: chat, mensaje: m, foto: url))
            }
        case "DIBUJO":
            nav.abrir(.lienzo(chat: chat, mensaje: m, foto: nil))
        case "NOTA":
            nav.abrir(.nota(chat: chat, mensaje: m))
        case "TABLA":
            nav.abrir(.hoja(chat: chat, mensaje: m))
        case "MINIAPP" where BurbujaTablaChat.esTabla(m):
            nav.abrir(.hoja(chat: chat, mensaje: m))
        case "MINIAPP" where BurbujaTareas.esTareas(m):
            // Su lista, por su clave (no por su nombre, que la abria vacia).
            VistaTareas.abrir(lista: "\(chat)/\(m.id)")
        case "MINIAPP" where CarpetasDelChat.esGrabacion(m):
            CarpetasDelChat.abrirGrabacion(m, chat: chat, almacen: almacen)
        case "MINIAPP" where BurbujaCarpeta.esCarpeta(m):
            VistaCarpeta.abrir(chat: chat, carpeta: m.id, almacen: almacen)
        case "ARCHIVO":
            Task {
                guard let url = await resolverFichero(m, chat, almacen),
                      FileManager.default.fileExists(atPath: url.path) else {
                    menu.avisar("Este archivo no está en este \(esteAparato)")
                    return
                }
                nav.abrirFichero(url, titulo: m.nombre.isEmpty ? nil : m.nombre, chat: chat, mensaje: m)
            }
        case "VOZ":
            Task {
                guard let url = await resolverFichero(m, chat, almacen) else { return }
                ReproductorVoz.compartido.alternar(m.id, url: url, titulo: BurbujaVoz.titulo(de: m))
            }
        case "PAGINA":
            abrirPagina(m, nav: nav)
        case "PROYECTO":
            if let f = BurbujaProyecto.ficha(m, en: almacen) {
                nav.irAlChat(f.id)
            } else {
                menu.avisar("Este proyecto no está en este \(esteAparato)")
            }
        case "CROQUIS":
            abrirCroquis(m, nav: nav)
        default:
            break
        }
    }

    /// Como Windows al pulsar la hoja: en el lienzo, con la pagina de fondo,
    /// estrenando su dibujo si no lo tiene. Sin hoja en el proyecto, el
    /// documento en el lector.
    private func abrirPagina(_ m: MensajeChat, nav otra: Navegacion? = nil) {
        let (nucleo, chat, nav) = (almacen.nucleo, chat, otra ?? self.nav)
        let id = m.id
        Task {
            let dibujo = await Task.detached(priority: .userInitiated) {
                try? nucleo.estrenarDibujoDePagina(chat: chat, id: id)
            }.value ?? nil
            if let dibujo {
                nav.abrir(.lienzo(chat: chat, mensaje: mensajeDeLienzo(dibujo, como: m), foto: nil))
                return
            }
            let hoja = await Task.detached(priority: .userInitiated) {
                try? nucleo.hojaDePagina(chat: chat, id: id)
            }.value ?? nil
            if let pdf = hoja?.pdf {
                nav.abrirFichero(URL(fileURLWithPath: pdf), titulo: m.nombre.isEmpty ? nil : m.nombre,
                                 chat: chat, mensaje: m)
            } else {
                menu.avisar("Esta página no está en este \(esteAparato)")
            }
        }
    }

    /// Un croquis 3D en el visor 3D (lo que el nucleo dice que es su fichero).
    private func abrirCroquis(_ m: MensajeChat, nav otra: Navegacion? = nil) {
        guard let r = m.referencia, !r.isEmpty else { return }
        let (nucleo, chat, nav) = (almacen.nucleo, chat, otra ?? self.nav)
        Task {
            let ruta = await Task.detached(priority: .userInitiated) {
                nucleo.croquisDelChat(chat: chat, referencia: r)
            }.value
            guard let ruta else {
                menu.avisar("Este croquis aún no ha llegado a este \(esteAparato)")
                return
            }
            CroquisDelChatIPad.apuntar(ruta: ruta, chat: chat, referencia: r)
            nav.abrir(.modelo3d(url: URL(fileURLWithPath: ruta), titulo: BurbujaCroquis.titulo(m)))
        }
    }

    private func vistaRapida(_ m: MensajeChat) {
        let (chat, almacen, nav) = (self.chat, self.almacen, self.nav)
        Task {
            guard let url = await resolverFichero(m, chat, almacen),
                  FileManager.default.fileExists(atPath: url.path) else {
                menu.avisar("Este archivo no está en este \(esteAparato)")
                return
            }
            nav.abrir(.vistaRapida(url: url))
        }
    }

    private func transcribir(_ m: MensajeChat) {
        let (chat, almacen) = (self.chat, self.almacen)
        menu.avisar("Pasando a texto…")
        Task { await almacen.transcribir(m, en: chat) }
    }

    // MARK: Saltos

    /// Lleva a un mensaje cargado y lo marca (la cita, el fijado, el hilo).
    private func ir(a id: String) {
        guard !id.isEmpty, idsCargados.contains(id) else { return }
        marcar(id)
        irA = id
        saltos += 1
    }

    /// Marca un momento el mensaje (como el resalte de Windows).
    private func marcar(_ id: String?) {
        destacado = id
        guard let id else { return }
        Task {
            try? await Task.sleep(nanoseconds: 2_500_000_000)
            if destacado == id { withAnimation { destacado = nil } }
        }
    }

    /// Lleva a uno encontrado, sin cerrar la lupa: carga su pagina si no esta.
    private func irAlHallado(_ h: HalladoEnChat) {
        buscador.comoLista = false
        if idsCargados.contains(h.id) { ir(a: h.id) } else { saltar(a: h.id, posicion: h.posicion) }
    }

    /// «Ver en contexto»: apaga la lupa y salta al resultado elegido en su
    /// sitio (cargando su pagina si no esta).
    private func verEnContexto() {
        guard let salto = buscador.enContexto() else { return }
        if let id = salto.mensaje, idsCargados.contains(id) {
            ir(a: id)
        } else {
            saltar(a: salto.mensaje, posicion: salto.posicion)
        }
        focoCaja += 1
    }

    /// Toma el salto pedido (`Navegacion.saltoAMensaje`) si es de este chat:
    /// carga su pagina, marca el mensaje y se desplaza hasta el.
    private func atenderSalto() -> Bool {
        guard let s = nav.saltoAMensaje, s.chat == chat else { return false }
        let id = s.mensaje
        nav.saltoAMensaje = nil
        // Con la lupa puesta el mensaje podria estar escondido: se quita
        // (lo pulsado en «Mensajes» de la lista, Windows d106969).
        if buscador.abierto { buscador.cerrar() }
        if idsCargados.contains(id) {
            ir(a: id)
            return true
        }
        let (nucleo, chat) = (almacen.nucleo, chat)
        enSalto = true
        marcar(id)
        irA = id
        Task {
            let posicion = await Task.detached(priority: .userInitiated) {
                try? nucleo.posicionDeMensaje(chat: chat, mensaje: id)
            }.value ?? nil
            if let posicion {
                await almacen.abrir(chat: chat, en: posicion)
            } else {
                enSalto = false
                await almacen.abrir(chat: chat)
            }
            saltos += 1
        }
        return true
    }

    /// **El «↓»** (Windows 2c5a3cf): al ultimo mensaje. Desde una pagina del
    /// medio (un salto), primero se vuelve a abrir el final del chat.
    private func alUltimo(_ lector: ScrollViewProxy) {
        if enSalto || almacen.quedanPosteriores(chat: chat) {
            let (almacen, chat) = (self.almacen, self.chat)
            _ = Task<Void, Never> {
                enSalto = false
                destacado = nil
                await almacen.abrir(chat: chat)
                guard let ultimo = almacen.mensajes[chat]?.last?.id else { return }
                DispatchQueue.main.async {
                    ancla.soltar()
                    lector.scrollTo(ultimo, anchor: .bottom)
                }
            }
            return
        }
        guard let ultimo = filas.last?.id else { return }
        ancla.soltar()
        withAnimation(.easeOut(duration: 0.25)) { lector.scrollTo(ultimo, anchor: .bottom) }
    }

    private func saltar(a id: String?, posicion: UInt64) {
        enSalto = true
        marcar(id)
        irA = id
        let (almacen, chat) = (self.almacen, self.chat)
        Task {
            await almacen.abrir(chat: chat, en: posicion)
            saltos += 1
        }
    }

    // MARK: Escribir y adjuntar

    /// Esc con la caja vacia: suelta lo elegido, la lupa y, si no, la
    /// respuesta.
    private func escaparVacio() -> Bool {
        if !menu.eleccion.vacia {
            menu.eleccion.vaciar()
            return true
        }
        if buscador.abierto {
            buscador.cerrar()
            return true
        }
        if menu.respondiendo != nil {
            menu.respondiendo = nil
            return true
        }
        return false
    }

    /// `aviso`: con su hora, de recordatorio o de llamada.
    private func enviar(con aviso: AvisoElegido? = nil) {
        // A la IA de este chat se le habla mencionandola.
        let escrito = borrador.trimmingCharacters(in: .whitespacesAndNewlines)
        let texto = conIa && !escrito.isEmpty && !iaMencionaAlAsistente(texto: escrito) ? "\(Self.mencion) \(escrito)" : borrador
        let hayTexto = !texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let esperan = PendientesDelChat.compartido.porChat[chat] ?? []
        guard hayTexto || !esperan.isEmpty else { return }
        // Las notas de voz no gastan de lo gratis.
        if esperan.contains(where: { $0.clase != .voz }), !Compra.deja(.cosa) { return }
        let van = PendientesDelChat.compartido.tomar(chat)
        enSalto = false
        destacado = nil
        borrador = ""
        // Contestando a un mensaje (Responder): la nota lleva `respondeA`.
        let respondeA = menu.respondiendo
        menu.respondiendo = nil
        // Mencionada desde el chat: la conversacion con ella sigue en su lado.
        if let aLaIa, hayTexto, iaMencionaAlAsistente(texto: texto) { aLaIa(nil) }
        let (almacen, chat, menu) = (self.almacen, self.chat, self.menu)
        Task {
            @MainActor func nota(_ aviso: AvisoElegido?) async {
                guard hayTexto, let m = await almacen.escribir(nota: texto, en: chat, respondeA: respondeA) else { return }
                if let aviso { menu.recordar(m, aviso) }
                // Si era para el asistente (su chat, o `@asistente`), contesta.
                GanchosAlmacen.alEnviar?([m], chat, almacen)
            }
            // Con una foto o un archivo, lo escrito es su pie; con una nota de
            // voz, un video o un sticker, va aparte.
            // Para la IA, primero los archivos: cuando lee la pregunta ya estan.
            let conPie = conIa ? nil : van.first { $0.clase == .archivo }
            if conPie == nil, !conIa { await nota(van.isEmpty ? aviso : nil) }
            var hechos: [(PendienteDelChat, MensajeChat)] = []
            for p in van {
                guard let m = await almacen.enviar(p, en: chat) else { continue }
                hechos.append((p, m))
            }
            if conIa {
                if !hechos.isEmpty { await marcarLoDeLaIa() }
                await nota(van.isEmpty ? aviso : nil)
            }
            if let conPie {
                if hayTexto, let m = hechos.first(where: { $0.0 == conPie })?.1, m.sePuedeDescribir {
                    _ = await almacen.cambiar(mensaje: m.id, en: chat, .descripcion(texto: texto))
                } else {
                    await nota(nil)
                }
            }
            // La hora, a lo que habla; si no, a lo primero.
            if let aviso, let m = (hechos.first { $0.0.clase == .voz || $0.0.clase == .video } ?? hechos.first)?.1 {
                menu.recordar(m, aviso)
            }
            if !hechos.isEmpty { GanchosAlmacen.alEnviar?(hechos.map(\.1), chat, almacen) }
        }
    }

    /// Una clase o un cuaderno con todo lo suyo (Windows e1059c25), con su
    /// «Deshacer» (Windows deed61e8): antes de soltar las fotos, que vuelvan
    /// a su clase tal como eran.
    private func borrarContenedor(_ plan: PlanDeBorrar, conservar: Bool) {
        let ids = conservar ? plan.sinFotos : plan.todo
        let nombre = plan.nombre.trimmingCharacters(in: .whitespaces).isEmpty ? "…" : plan.nombre
        let texto = Lengua.t("borr-cont-borrado-con", ["nombre": nombre, "n": Int(plan.cuantos)])
        _ = try? almacen.nucleo.prepararDeshacer(chat: chat, ids: ids, sueltas: conservar ? plan.fotos : [])
        if conservar { try? almacen.nucleo.soltarFotosDeLaClase(chat: chat, ids: plan.fotos) }
        borrar(ids, texto: texto, preparado: true)
    }

    /// Pregunta hecha: borra (`Almacen.borrar`), con su «Deshacer».
    private func borrar(_ ids: [String], texto: String = Lengua.t("borr-cont-borrado"), preparado: Bool = false) {
        guard !ids.isEmpty else { return }
        if !preparado { _ = try? almacen.nucleo.prepararDeshacer(chat: chat, ids: ids, sueltas: []) }
        if let d = destacado, ids.contains(d) { destacado = nil }
        if let r = menu.respondiendo, ids.contains(r) { menu.respondiendo = nil }
        let (almacen, chat, menu) = (self.almacen, self.chat, self.menu)
        Task {
            let n = await almacen.borrar(mensajes: ids, en: chat)
            menu.eleccion.quedarse(con: Set((almacen.mensajes[chat] ?? []).map(\.id)))
            if n > 0 { menu.ofrecerDeshacer(texto) } else { almacen.nucleo.olvidarDeshacer() }
        }
    }

    /// Una entrada de la hoja del clip.
    private func adjuntar(_ accion: AccionAdjuntar) {
        enSalto = false
        let (almacen, chat, nav) = (self.almacen, self.chat, self.nav)
        // Las notas y las tareas no gastan de lo gratis.
        if ![.nota, .tareas, .videoCorto, .stickers].contains(accion), !Compra.deja(.cosa) { return }
        switch accion {
        case .videoCorto:
            grabandoVideo = true
        case .stickers:
            eligiendoSticker = true
        case .foto:
            eligiendoFotos = true
        case .archivo:
            importando = true
        case .camara:
            camara = true
        case .escanear:
            escaner = true
        case .lienzo:
            Task {
                guard let m = await almacen.crearLienzo(en: chat) else { return }
                nav.abrir(.lienzo(chat: chat, mensaje: m, foto: nil))
            }
        case .nota:
            // Windows abre el editor con una nota por nacer; aqui la nota
            // nace ya, con su titulo, y se abre en el editor de notas.
            Task {
                guard let m = await almacen.escribir(nota: "# Nota nueva", en: chat) else { return }
                nav.abrir(.nota(chat: chat, mensaje: m))
            }
        case .tareas:
            crear { nucleo in
                try nucleo.crearMiniapp(chat: chat, miniapp: "tareas", titulo: "Lista de tareas",
                                        moneda: Locale.current.currency?.identifier ?? "EUR")
            } despues: { _ in }
        case .tabla:
            crear { nucleo in try nucleo.crearTabla(chat: chat, nombre: "Tabla") } despues: { m in
                Compra.apuntar(.cosa)
                nav.abrir(.hoja(chat: chat, mensaje: m))
            }
        case .proyecto:
            eligiendoProyecto = false
        case .pagina:
            eligiendoProyecto = true
        case let .mini(miniapp):
            let titulo = DocumentoMini.nombre(miniapp)
            crear { nucleo in
                try nucleo.crearMiniapp(chat: chat, miniapp: miniapp, titulo: titulo,
                                        moneda: Locale.current.currency?.identifier ?? "EUR")
            } despues: { m in
                // Viva en un pin, como el panel flotante de Windows.
                GestorPinesIPad.compartido.pinearMiniapp(chat: chat, mensaje: m.id, miniapp: miniapp, documento: m.texto)
            }
        case let .pegar(proveedores):
            Task { await EntradaDeFicheros.soltar(proveedores, en: chat, almacen: almacen) }
        case let .voz(herramienta):
            VozEnElChat.abrir(herramienta, chat: chat, almacen: almacen, borrador: borrador)
        case .figura:
            FigurasChat.elegirParaAdjuntar(chat: chat, almacen: almacen, avisar: { [menu] in menu.avisar($0) },
                                           empezar: empezarCaja)
        case .pedirFigura:
            empezarCaja("Hazme una figura de ")
        case .carpeta:
            // Nace con el nombre listo para escribirlo, como el Mac.
            let menu = self.menu
            Task {
                guard let c = await AccionesCarpeta.crear(en: chat, con: nil, almacen: almacen) else { return }
                menu.escritura = .renombrar(c)
            }
        case .levantamiento:
            // El `.csv` de puntos con solo su cabecera, al chat, y se abre en
            // el replanteo para ir metiendo lo tomado (Windows 0.24.4).
            let (nucleo, menu) = (almacen.nucleo, self.menu)
            let desfase = Int64(TimeZone.current.secondsFromGMT()) * 1000
            Task {
                let hecho = await Task.detached(priority: .userInitiated) {
                    Result { try nucleo.nuevoLevantamiento(chat: chat, desfaseMs: desfase) }
                }.value
                guard case let .success(m) = hecho else {
                    menu.avisar(Lengua.t("replanteo-sin-puntos"))
                    return
                }
                almacen.anadir([m], en: chat)
                Compra.apuntar(.cosa)
                await almacen.cargarChats()
                guard let ruta = m.ruta, let url = await almacen.url(deRuta: ruta, en: chat) else { return }
                nav.abrir(.puntos(url: url, titulo: m.nombre))
            }
        }
    }

    /// Lo que empieza la caja (las figuras del asistente): solo si estaba
    /// vacia, y con el foco en ella.
    private func empezarCaja(_ texto: String) {
        if borrador.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { borrador = texto }
        focoCaja += 1
    }

    /// Crea un mensaje con el nucleo (fuera del hilo principal), lo pone al
    /// final y hace `despues` con el.
    private func crear(_ hacer: @escaping @Sendable (Nucleo) throws -> MensajeChat,
                       despues: @escaping (MensajeChat) -> Void) {
        let (almacen, chat) = (self.almacen, self.chat)
        let nucleo = almacen.nucleo
        Task {
            let r = await Task.detached(priority: .userInitiated) { () -> Result<MensajeChat, Error> in
                Result { try hacer(nucleo) }
            }.value
            switch r {
            case let .success(m):
                await almacen.alFinal(m, en: chat)
                despues(m)
            case let .failure(e):
                almacen.ponerError("\(e)")
            }
        }
    }

    /// Lo elegido en Fotos: los bytes tal cual (HEIC pasa a PNG, como
    /// Windows y Android lo entienden), uno a uno.
    private func adjuntarFotos(_ elegidas: [PhotosPickerItem]) {
        // Antes de meterlas, el cuadro con sus miniaturas y la descripcion
        // (`envio.rs` de Windows): se reordenan, se quitan o se anaden.
        Task {
            let fotos = await OrdenDeEnvio.leer(elegidas)
            guard !fotos.isEmpty else { return }
            porEnviar = LoteDeFotos(fotos: fotos)
        }
    }

    /// Lo elegido en Archivos (con su permiso de acceso mientras se copia).
    private func adjuntarDeArchivos(_ urls: [URL]) {
        let (almacen, chat) = (self.almacen, self.chat)
        Task {
            let accedidos = urls.map { ($0, $0.startAccessingSecurityScopedResource()) }
            await almacen.adjuntar(urls: urls, en: chat)
            for (u, a) in accedidos where a { u.stopAccessingSecurityScopedResource() }
        }
    }

    // MARK: El teclado del iPad

    /// ⌘F (la lupa del chat, como el Ctrl+F de Windows) y la escala (⌘+,
    /// ⌘−, ⌘0), con el teclado del iPad.
    private var atajos: some View {
        Group {
            Button("Buscar en el chat") { buscador.abrir() }
                .keyboardShortcut("f", modifiers: .command)
            Button("Más grande") { cambiarEscala("+") }
                .keyboardShortcut("+", modifiers: .command)
            Button("Más grande") { cambiarEscala("+") }
                .keyboardShortcut("=", modifiers: .command)
            Button("Más pequeño") { cambiarEscala("-") }
                .keyboardShortcut("-", modifiers: .command)
            Button("Tamaño normal") { cambiarEscala("0") }
                .keyboardShortcut("0", modifiers: .command)
            if buscador.abierto || !menu.eleccion.vacia {
                Button(Lengua.t("pin-cerrar")) { _ = escaparVacio() }
                    .keyboardShortcut(.escape, modifiers: [])
            }
        }
        .opacity(0)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private func cambiarEscala(_ tecla: String) {
        guard let pedida = EscalaChat.pedida(tecla: tecla, actual: escala) else { return }
        escala = pedida
        menu.avisar(EscalaChat.aviso(pedida))
    }
}

// MARK: - La cabecera

/// La cabecera del chat, como Windows y Android: sobre el papel, flotando
/// en cristal (`Raiz/Cristal.swift`), a la izquierda la flecha de volver
/// (iPhone), en medio la pastilla del chat (el disco de la carpeta, el
/// nombre y cuantas hojas) y a la derecha la de la lupa y el menu.
struct CabeceraChat: View {
    let almacen: Almacen
    let ficha: FichaChat?
    /// El lado de la IA del chat: se dice en un globito, en la esquina del nombre.
    var deLaIa = false
    /// Compartido: cuantas personas (la chapa verde y «Compartido · N
    /// personas» delante, lo primero que hay que saber antes de escribir).
    var personas: UInt32?
    var alVolver: (() -> Void)?
    let buscar: () -> Void
    let elegir: () -> Void
    @Binding var escala: Int
    let avisar: (String) -> Void
    /// «Biblioteca de audio» (sale en «Mensajes guardados», como Windows).
    var biblioteca: (() -> Void)?
    /// El panel Información (Todo, Fotos, Archivos, Voz...).
    var informacion: (() -> Void)?
    @Environment(\.horizontalSizeClass) private var claseCabecera
    @ObservedObject private var panelLateral = PanelLateralDelChat.compartido
    /// «Carpeta de páginas» nueva y la galería de «Figuras» (Windows, 24 y
    /// 26-oct; `Chat/CarpetasChat.swift`, `Chat/FigurasChat.swift`).
    var nuevaCarpeta: (() -> Void)?
    var figuras: (() -> Void)?
    /// A las tareas de este chat (el anillo con las que quedan).
    var aTareas: (() -> Void)?

    /// Compartirlo con otras personas por iCloud, o ver quien esta.
    @ViewBuilder private var compartirPorICloud: some View {
        if ChatsPorICloud.disponible, let ficha, !ficha.esGuardados, !ficha.esAsistente {
            Button { Task { await ChatsPorICloud.compartidos.invitar(ficha: ficha.id) } } label: {
                if ChatsPorICloud.compartidos.de(ficha: ficha.id) != nil {
                    Label("Personas del chat", systemImage: "person.2")
                } else {
                    Label("Compartir por iCloud", systemImage: "person.2.badge.plus")
                }
            }
        }
    }

    var body: some View {
        HStack(spacing: 10) {
            if let alVolver {
                // La flecha de volver: un boton redondo de cristal.
                BotonDeCristal("chevron.left", ayuda: "Volver a los chats", tamano: 44, accion: alVolver)
            }
            // El nombre, suelto sobre el degradado (como en Claude).
            HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(ficha?.nombre ?? "")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(Color.primary)
                    if !subtitulo.isEmpty {
                        Text(subtitulo)
                            .font(.system(size: 11.5))
                            .foregroundStyle(Color.secondary)
                    }
                }
                .lineLimit(1)
                .shadow(color: Paleta.proyectos.papelArriba.opacity(0.9), radius: 5)
                if deLaIa {
                    Label("IA", systemImage: "sparkles").labelStyle(.titleAndIcon)
                        .font(.system(size: 11, weight: .bold)).imageScale(.small)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 7).frame(height: 20)
                        .background(Paleta.v2.azulLleno, in: Capsule())
                        .fixedSize()
                }
            }
            .padding(.leading, alVolver == nil ? 8 : 2)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            // Tocar el nombre abre la ficha del chat (como el Mac y Telegram:
            // proyectos, fotos, videos, archivos y enlaces).
            .contentShape(Rectangle())
            .onTapGesture { informacion?() }
            .hoverEffect(.highlight)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(informacion != nil ? .isButton : [])
            .accessibilityHint(informacion != nil ? "Fotos, vídeos, archivos y enlaces del chat" : "")
            HStack(spacing: 2) {
                // El panel lateral del chat (Windows 6de38053), con el ancho del iPad.
                if claseCabecera != .compact {
                    Button { PanelLateralDelChat.compartido.alternar() } label: {
                        Image(systemName: "sidebar.right")
                            .foregroundStyle(panelLateral.abierto ? Color.accentColor : Color.primary)
                            .frame(width: 40, height: 40).contentShape(Rectangle())
                    }
                    .accessibilityLabel(Lengua.t("panel-lateral-titulo"))
                }
                // Buscar va en «⋯» (y con ⌘F).
                if let aTareas, Disponible.ve(Disponible.tareas) {
                    AnilloDeTareas(almacen: almacen, chat: ficha?.id ?? "", abrir: aTareas)
                }
                Menu {
                    Button(action: buscar) { Label("Buscar en el chat", systemImage: "magnifyingglass") }
                    Button(action: elegir) { Label("Elegir varios", systemImage: "checkmark.circle") }
                    if let informacion {
                        Button(action: informacion) { Label("Información", systemImage: "info.circle") }
                    }
                    if let biblioteca {
                        Button(action: biblioteca) { Label(Lengua.t("chat-biblioteca-audio"), systemImage: "music.note.list") }
                    }
                    if let nuevaCarpeta {
                        Button(action: nuevaCarpeta) { Label(Lengua.t("carpeta-nueva"), systemImage: "book") }
                    }
                    if let figuras {
                        Button(action: figuras) { Label("Figuras", systemImage: "square.on.square") }
                    }
                    compartirPorICloud
                    Section("Tamaño del chat") {
                        Button { cambiar("+") } label: { Label("Más grande", systemImage: "plus.magnifyingglass") }
                        Button { cambiar("-") } label: { Label("Más pequeño", systemImage: "minus.magnifyingglass") }
                        Button { cambiar("0") } label: { Label("Tamaño normal", systemImage: "1.magnifyingglass") }
                    }
                } label: {
                    Image(systemName: "ellipsis").frame(width: 40, height: 40).contentShape(Rectangle())
                }
                .accessibilityLabel(Lengua.t("v2menus-mas"))
            }
            .buttonStyle(.plain)
            .font(.system(size: 17, weight: .medium))
            .foregroundStyle(Color.primary)
            .padding(.horizontal, 4)
            .frame(height: 44)
            .cristal()
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
    }

    private var subtitulo: String {
        guard let ficha else { return "" }
        if ficha.esAsistente { return "Asistente" }
        // «0 hojas» no dice nada.
        let hojas = ficha.hojas == 0 ? nil : ficha.hojas == 1 ? "1 hoja" : "\(ficha.hojas) hojas"
        return [personas.map { TextosCompartido.chapa($0) }, hojas].compactMap { $0 }.joined(separator: " · ")
    }

    private func cambiar(_ tecla: String) {
        guard let pedida = EscalaChat.pedida(tecla: tecla, actual: escala) else { return }
        escala = pedida
        avisar(EscalaChat.aviso(pedida))
    }
}

/// **Las tareas que quedan en el chat**: cuantas, dentro de un anillo que se
/// llena con las hechas. Sin ninguna tarea no sale.
struct AnilloDeTareas: View {
    let almacen: Almacen
    let chat: String
    let abrir: () -> Void
    @State private var cuenta: (quedan: Int, todas: Int) = (0, 0)
    @State private var contando: Task<Void, Never>?

    private func contar() {
        contando?.cancel()
        contando = Task {
            try? await Task.sleep(for: .milliseconds(350))
            if Task.isCancelled { return }
            let (nucleo, chat, desfase) = (almacen.nucleo, self.chat, desfaseLocalMs())
            let c = await Task.detached(priority: .utility) { () -> (Int, Int) in
                let suyas = ((try? nucleo.tareas(desfaseMs: desfase)) ?? []).filter { $0.chat == chat }
                return (suyas.reduce(0) { $0 + Int($1.pendientes) }, suyas.reduce(0) { $0 + $1.tareas.count })
            }.value
            if Task.isCancelled { return }
            withAnimation(.easeOut(duration: 0.3)) { cuenta = c }
        }
    }

    var body: some View {
        Group {
            if cuenta.todas > 0 {
                Button(action: abrir) {
                    ZStack {
                        Circle().stroke(Color.primary.opacity(0.14), lineWidth: 2.6)
                        Circle()
                            .trim(from: 0, to: CGFloat(cuenta.todas - min(cuenta.quedan, cuenta.todas)) / CGFloat(cuenta.todas))
                            .stroke(Color.accentColor, style: StrokeStyle(lineWidth: 2.6, lineCap: .round))
                            .rotationEffect(.degrees(-90))
                        if cuenta.quedan == 0 {
                            Image(systemName: "checkmark").font(.system(size: 11, weight: .bold)).foregroundStyle(Color.accentColor)
                        } else {
                            Text(cuenta.quedan > 99 ? "99+" : "\(cuenta.quedan)")
                                .font(.system(size: cuenta.quedan > 99 ? 9 : 12, weight: .semibold).monospacedDigit())
                                .contentTransition(.numericText())
                        }
                    }
                    .frame(width: 29, height: 29)
                    .frame(width: 42, height: 42)
                    .contentShape(Rectangle())
                }
                .accessibilityLabel(cuenta.quedan == 1 ? "1 tarea pendiente" : "\(cuenta.quedan) tareas pendientes")
                .transition(.opacity)
            } else {
                Color.clear.frame(width: 0, height: 0)
            }
        }
        .onAppear(perform: contar)
        .onReceive(almacen.objectWillChange) { _ in contar() }
        .onReceive(NotificationCenter.default.publisher(for: .pixpinTareasCambiadas)) { _ in contar() }
    }
}

// MARK: - Piezas del papel

/// La pildora que separa los dias («Hoy», «Ayer», «26 sept»), como Windows.
struct SeparadorDeDia: View {
    let cuando: Int64

    /// Si entre `antes` y `m` cambia el dia (o `m` es el primero).
    static func cambia(_ antes: MensajeChat?, _ m: MensajeChat) -> Bool {
        guard let antes else { return true }
        let c = Calendar.current
        return !c.isDate(fecha(antes.cuando), inSameDayAs: fecha(m.cuando))
    }

    static func fecha(_ ms: Int64) -> Date { Date(timeIntervalSince1970: TimeInterval(ms) / 1000) }

    /// «Hoy», «Ayer» o la fecha («26 sept», con el año si no es este).
    static func rotulo(_ ms: Int64, ahora: Date = Date(), calendario: Calendar = .current) -> String {
        let d = fecha(ms)
        if calendario.isDate(d, inSameDayAs: ahora) { return "Hoy" }
        if let ayer = calendario.date(byAdding: .day, value: -1, to: ahora), calendario.isDate(d, inSameDayAs: ayer) {
            return "Ayer"
        }
        let f = DateFormatter()
        f.locale = Locale(identifier: "es_ES")
        f.calendar = calendario
        f.timeZone = calendario.timeZone
        let mismoAno = calendario.component(.year, from: d) == calendario.component(.year, from: ahora)
        f.setLocalizedDateFormatFromTemplate(mismoAno ? "d MMM" : "d MMM y")
        return f.string(from: d)
    }

    var body: some View {
        Text(Self.rotulo(cuando))
            .font(.system(size: 13, weight: .medium))
            .foregroundStyle(Paleta.chat.textoSeparador)
            .padding(.horizontal, 10)
            .padding(.vertical, 3)
            .background(Paleta.chat.separadorDia, in: Capsule())
            .frame(maxWidth: .infinity)
            .padding(.vertical, 6)
    }
}

/// Un texto en pildora sobre el papel («Elige un proyecto», «Nada con eso»).
struct PildoraDelPapel: View {
    let texto: String

    var body: some View {
        Text(texto)
            .font(.system(size: 14, weight: .medium))
            .foregroundStyle(.white)
            .padding(.horizontal, 12).padding(.vertical, 5)
            .background(.black.opacity(0.25), in: Capsule())
    }
}

/// El papel del chat, en degradado como en Windows y el movil (el «mar»).
struct PapelChat: View {
    var body: some View {
        LinearGradient(colors: [Paleta.proyectos.papelArriba, Paleta.proyectos.papelAbajo],
                       startPoint: .top, endPoint: .bottom)
    }
}

/// Si el teclado del iPad tiene Mayus pulsada ahora mismo (⇧+toque marca un
/// tramo, como ⇧-clic en Windows). En iOS SwiftUI no da los modificadores al
/// tocar; el teclado fisico si los dice por GameController.
@MainActor
func mayusPulsada() -> Bool {
    guard let teclado = GCKeyboard.coalesced?.keyboardInput else { return false }
    return teclado.button(forKeyCode: .leftShift)?.isPressed == true
        || teclado.button(forKeyCode: .rightShift)?.isPressed == true
}

extension ChatAbierto {
    /// Si tocar `m` abre un visor (y por tanto puede ir a otra ventana).
    static func abreVisor(_ m: MensajeChat) -> Bool {
        switch m.clase {
        case "IMAGEN", "DIBUJO", "NOTA", "TABLA", "ARCHIVO", "PAGINA", "CROQUIS": return true
        case "MINIAPP": return BurbujaTablaChat.esTabla(m)
        default: return false
        }
    }
}

/// **La franja de «Enviados»** (Windows 72a39366, Mac 6366624): «Borrar en
/// 3 días», «Borrar en 7 días» y «Mantener», con el elegido marcado.
/// Cambiarla borra al momento lo que ya tocaba, con un aviso de cuántos se
/// fueron.
struct FranjaDeEnviados: View {
    @ObservedObject var almacen: Almacen
    let chat: String
    @State private var dias: Int = 7
    @State private var aviso: String?

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                Image(systemName: "tray.and.arrow.down").foregroundStyle(.secondary)
                ForEach([(3, "enviados-borrar-3"), (7, "enviados-borrar-7"), (0, "enviados-mantener")], id: \.0) { d, clave in
                    Button(Lengua.t(clave)) { poner(d) }
                        .buttonStyle(.bordered).controlSize(.small)
                        .tint(dias == d ? Color.accentColor : nil)
                }
                if let aviso { Text(aviso).font(.caption).foregroundStyle(.secondary) }
            }
            .padding(.horizontal, 12).padding(.vertical, 6)
        }
        .onAppear {
            dias = almacen.nucleo.caducidadDeEnviados().map(Int.init) ?? 0
            // Al abrirlo tambien se limpia lo caducado.
            let n = almacen.nucleo.limpiarLoCaducadoDeEnviados()
            if n > 0 {
                aviso = Lengua.t("enviados-borrados", ["n": n])
                Task { await almacen.abrir(chat: chat) }
            }
        }
    }

    private func poner(_ d: Int) {
        let n = (try? almacen.nucleo.ponerCaducidadDeEnviados(dias: d == 0 ? nil : UInt32(d))) ?? 0
        dias = d
        aviso = n > 0 ? Lengua.t("enviados-borrados", ["n": n]) : nil
        if n > 0 { Task { await almacen.abrir(chat: chat) } }
    }
}

/// **Deslizar para responder** (Windows 9b09dccf, Mac 6366624, como
/// Telegram): hacia la izquierda sobre un mensaje lo corre y asoma la
/// flecha; soltando pasado el umbral (50 puntos, el de
/// `pindesk_ui::deslizar`) se le contesta; antes, vuelve a su sitio.
/// Con `PanDeLado` y no con un `DragGesture`: en cada fila, ese le quitaba
/// el dedo a la lista y el chat no se desplazaba.
struct DeslizarParaResponder: ViewModifier {
    /// El mensaje, y donde se apunta su sitio (elegir con dos dedos).
    let id: String
    let filas: FilasALaVista
    let responder: () -> Void
    static let umbral: CGFloat = 50
    @State private var corrido: CGFloat = 0

    func body(content: Content) -> some View {
        content
            .offset(x: -corrido)
            .background { SondaDeVista { filas.apuntar(id, $0) } }
            .overlay(alignment: .trailing) {
                if corrido > 4 {
                    let r = min(1, corrido / Self.umbral)
                    Image(systemName: "arrowshape.turn.up.left.circle.fill")
                        .font(.title2)
                        .foregroundStyle(Color.accentColor)
                        .opacity(Double(r))
                        .scaleEffect(r >= 1 ? 1.15 : 0.85)
                        .padding(.trailing, 6)
                        .allowsHitTesting(false)
                }
            }
            .gesture(PanDeLado(sentidos: .izquierda) { dx in
                corrido = min(max(-dx, 0), Self.umbral * 1.4)
            } alSoltar: { dx in
                if -dx >= Self.umbral {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    responder()
                }
                withAnimation(.spring(duration: 0.25)) { corrido = 0 }
            })
    }
}
