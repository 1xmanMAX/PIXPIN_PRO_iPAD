// **El menu de un mensaje del chat**, el de Windows (`menu_de_mensaje` de
// `ventana_chat.rs`, la v2 de los menus) con su orden, traido del Mac
// (`Chat/MenuMensaje.swift`) al iPad: sale al **mantener pulsada** una
// burbuja (o con el clic secundario del trackpad).
//
// - encima, la fila de etiquetas (⭐ ✅ ⏳ 💡 💰 📍): pulsar la puesta la
//   quita;
// - lo diario: Responder, Copiar, Pinear, Añadir o editar la descripcion,
//   Abrir en el editor de notas y lo propio de cada burbuja (Pasar a texto
//   en una nota de voz, Abrir...);
// - mandarlo a otro sitio y acordarse: Reenviar (a que proyecto), Compartir…
//   (la hoja con formatos, `Compartir/HojaCompartirIPad.swift`), Imprimir…
//   y Recordarmelo (o Quitar el recordatorio);
// - Escuchar: el mensaje en voz alta (`Voz/LeerEnVoz.swift`);
// - «Mas»: Cambiar el nombre, Fijar arriba, Guardar esto (lo del buzon),
//   Ver comentarios y Elegir varios;
// - Borrar, en rojo y aparte, preguntando antes.
//
// Lo que se escribe en el cuaderno pasa por el nucleo
// (`Nucleo.cambiarMensaje`, `reenviarMensajes`, `borrarMensajes`): los mismos
// campos que Windows y el movil (`fijado`, `emoji`, `texto`, `nombre`,
// `recuerdaEn`, `enBuzon`, `respondeA`), para que viajen igual.

import PixPinCore
import SwiftUI
import UIKit
import UserNotifications

/// Lo que otras partes de la app ponen para el chat sin depender de el (si
/// no lo ponen, la entrada no sale).
@MainActor
public enum GanchosChat {
    /// «Pinear» un fichero del chat (lo pone la capa de pines).
    public static var pinearFichero: ((URL, String) -> Void)?
    /// «Pinear» una lista de tareas viva (chat, mensaje, documento).
    public static var pinearTareas: ((String, String, String) -> Void)?
    /// «Hacer lección» con un mensaje (chat, mensaje).
    public static var hacerLeccion: ((String, MensajeChat, Almacen) -> Void)?
}

/// Lo comun del menu que no es una vista.
enum MenuMensaje {
    /// Las etiquetas del movil y de Windows, en su orden
    /// (`chats::ETIQUETAS` del nucleo).
    static let etiquetas = ["\u{2B50}", "\u{2705}", "\u{23F3}", "\u{1F4A1}", "\u{1F4B0}", "\u{1F4CD}"]

    /// Las del nucleo (`Nucleo.etiquetasDeMensaje`, el orden de verdad), una
    /// vez; si no da ninguna, las de arriba.
    @MainActor private static var delNucleo: [String]?

    @MainActor static func etiquetas(de nucleo: Nucleo) -> [String] {
        if let hechas = delNucleo { return hechas }
        let leidas = nucleo.etiquetasDeMensaje()
        let v = leidas.isEmpty ? etiquetas : leidas
        delNucleo = v
        return v
    }

    /// Si lo escribio el asistente (su codigo acaba en `·IA`, como Windows).
    static func esDelAsistente(_ m: MensajeChat) -> Bool {
        m.codigoChat?.hasSuffix("·IA") ?? false
    }
}

/// La pregunta antes de borrar, con los textos de Windows (`chat-borrar`,
/// `chat-borrar-aviso`).
enum ConfirmarBorrar {
    static let aviso = "Se quitará de la conversación. Un archivo adjunto se borra con él. ¿Seguir?"

    /// El titulo con cuantos son, si es mas de uno.
    static func titulo(cuantos: Int) -> String {
        cuantos > 1 ? "Borrar \(cuantos) mensajes" : "Borrar"
    }
}

// MARK: - Lo elegido

/// **Los mensajes elegidos de un chat** y como cambian (puro, sin vistas:
/// se prueba solo).
struct EleccionChat: Equatable {
    private(set) var ids: Set<String> = []
    /// El ultimo tocado: desde el sale el tramo.
    private(set) var ancla: String?

    var vacia: Bool { ids.isEmpty }

    /// Un toque con alguno elegido (o «Elegir varios»): lo pone o lo quita.
    mutating func alternar(_ id: String) {
        if ids.remove(id) == nil { ids.insert(id) }
        ancla = id
    }

    /// ⇧-toque (con teclado): todo lo de entre el ancla y `id` (en el orden
    /// de `orden`). Sin ancla que se vea, solo `id`.
    mutating func tramo(hasta id: String, en orden: [String]) {
        guard let ancla, let a = orden.firstIndex(of: ancla), let b = orden.firstIndex(of: id) else {
            alternar(id)
            return
        }
        ids.formUnion(orden[min(a, b)...max(a, b)])
        self.ancla = id
    }

    /// Los elegidos en el orden del chat (los que ya no estan, fuera).
    func enOrden(_ orden: [String]) -> [String] {
        orden.filter { ids.contains($0) }
    }

    /// Olvida los que ya no estan cargados (borrados, otra pagina).
    mutating func quedarse(con presentes: Set<String>) {
        ids.formIntersection(presentes)
        if let a = ancla, !presentes.contains(a) { ancla = nil }
    }

    /// Los que deja el gesto de los dos dedos; `ultimo`, por donde va.
    mutating func poner(_ nuevos: Set<String>, ultimo: String) {
        ids = nuevos
        ancla = ultimo
    }

    mutating func vaciar() {
        ids = []
        ancla = nil
    }
}

/// Lo que se esta escribiendo en la hoja de una linea: la descripcion, el
/// nombre o la hora de avisar (la barra de Windows encima de la caja).
enum EscrituraMensaje: Identifiable, Equatable {
    case describir(MensajeChat)
    case renombrar(MensajeChat)
    case hora(MensajeChat)

    var id: String {
        switch self {
        case let .describir(m): "d" + m.id
        case let .renombrar(m): "r" + m.id
        case let .hora(m): "h" + m.id
        }
    }
}

// MARK: - El estado del chat abierto

/// **El estado del chat abierto que toca el menu**: a quien se responde,
/// la hoja de escribir, el aviso de abajo y las acciones que escriben.
@MainActor
final class ChatAbierto: ObservableObject {
    let chat: String
    let almacen: Almacen
    /// El mensaje al que se contesta (la barra encima de la caja).
    @Published var respondiendo: String?
    @Published var escritura: EscrituraMensaje?
    /// Lo que se dice un momento abajo («Copiado», «Reenviado»...).
    @Published private(set) var aviso: String?
    /// Los mensajes elegidos («Elegir varios»).
    @Published var eleccion = EleccionChat()
    /// Lo que se va a compartir (abre la hoja del sistema).
    @Published var compartiendo: CosasACompartir?
    /// Los que se van a borrar, mientras se pregunta.
    @Published var aBorrar: [String]?
    /// **Borrar un contenedor con lo que contiene** (Windows e1059c25, Mac
    /// b590ce9): una clase o un cuaderno se van con todo lo suyo.
    @Published var planBorrar: PlanDeBorrar?
    private var turnoAviso = 0
    /// «Borrado «…» con N elementos · Deshacer» (Windows deed61e8): el
    /// texto mientras se puede devolver lo ultimo borrado.
    @Published private(set) var deshacer: String?
    private var turnoDeshacer = 0

    /// Saltar a un mensaje cargado (lo pone `VistaChat`).
    var irA: (String) -> Void = { _ in }

    init(chat: String, almacen: Almacen) {
        self.chat = chat
        self.almacen = almacen
        // Comentar algo de un cuaderno (Windows 6c345dd4): responder a su
        // mensaje, con el chat recien abierto o ya abierto.
        if let r = ResponderEnChat.pendiente, r.chat == chat {
            respondiendo = r.id
            ResponderEnChat.pendiente = nil
        }
        vigia = NotificationCenter.default.addObserver(forName: .pixpinResponderEnChat, object: nil, queue: .main) {
            [weak self] n in
            guard let par = n.object as? [String], par.count == 2 else { return }
            MainActor.assumeIsolated {
                guard let self, par[0] == self.chat else { return }
                self.respondiendo = par[1]
                ResponderEnChat.pendiente = nil
            }
        }
    }

    private var vigia: Any?

    var cargados: [MensajeChat] { almacen.mensajes[chat] ?? [] }

    /// Los elegidos en el orden del chat.
    func elegidos() -> [String] { eleccion.enOrden(cargados.map(\.id)) }

    func avisar(_ texto: String) {
        aviso = texto
        turnoAviso += 1
        let turno = turnoAviso
        Task {
            try? await Task.sleep(nanoseconds: 2_200_000_000)
            if turno == turnoAviso { aviso = nil }
        }
    }

    /// Los ids sobre los que actua una entrada: si el mensaje esta entre
    /// los elegidos, todos los elegidos (como en Windows); si no, el.
    func sobre(_ m: MensajeChat) -> [String] {
        let todos = elegidos()
        return todos.contains(m.id) ? todos : [m.id]
    }

    /// El fichero del mensaje en este iPad, si ya se resolvio y esta.
    func fichero(_ m: MensajeChat) -> URL? {
        guard let ruta = m.ruta, !ruta.isEmpty,
              let url = almacen.urlResuelta(deRuta: ruta, en: chat),
              FileManager.default.fileExists(atPath: url.path) else { return nil }
        return url
    }

    // MARK: Lo diario

    func responder(_ m: MensajeChat) {
        respondiendo = m.id
    }

    /// Copia el texto (sin espacios de los lados), como `Accion::Copiar`;
    /// una foto sola, la foto.
    func copiar(_ ids: [String]) {
        let mensajes = cargados.filter { ids.contains($0.id) }
        let texto = ChatAbierto.textoParaCopiar(mensajes)
        if texto.isEmpty, mensajes.count == 1, mensajes[0].clase == "IMAGEN",
           let url = fichero(mensajes[0]), let foto = UIImage(contentsOfFile: url.path) {
            UIPasteboard.general.image = foto
            avisar(Lengua.t("chat-copiado"))
            return
        }
        guard !texto.isEmpty else { return }
        UIPasteboard.general.string = texto
        avisar(Lengua.t("chat-copiado"))
        if ids.count > 1 { eleccion.vaciar() }
    }

    /// El texto de unos mensajes para el portapapeles: el de cada uno sin
    /// espacios a los lados, sin las mini-apps (su texto es un JSON) y
    /// separados por una linea en blanco (`copiar_marcados` de Windows).
    nonisolated static func textoParaCopiar(_ mensajes: [MensajeChat]) -> String {
        mensajes
            .filter { $0.clase != "MINIAPP" }
            .map { textoVisible(texto: $0.texto).trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
            .joined(separator: "\n\n")
    }

    /// Si «Copiar» sale para este mensaje.
    nonisolated static func sePuedeCopiar(_ m: MensajeChat) -> Bool {
        if m.clase == "IMAGEN" { return true }
        return m.clase != "MINIAPP" && !m.texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    /// Una lista de tareas: no tiene fichero, pero se pinea viva.
    nonisolated static func esListaDeTareas(_ m: MensajeChat) -> Bool {
        m.clase == "MINIAPP" && m.miniapp == "tareas"
    }

    /// Si «Pinear» sale (hace falta quien sepa pinear).
    func sePuedePinear(_ m: MensajeChat) -> Bool {
        if ChatAbierto.esListaDeTareas(m) { return GanchosChat.pinearTareas != nil }
        return m.ruta?.isEmpty == false && GanchosChat.pinearFichero != nil
    }

    /// Sacarlo a la capa de pines: el fichero en un pin; una lista de
    /// tareas, la lista viva.
    func pinear(_ m: MensajeChat) {
        if ChatAbierto.esListaDeTareas(m), let pinear = GanchosChat.pinearTareas {
            pinear(chat, m.id, m.texto)
            avisar(Lengua.t("chat-pineado"))
            return
        }
        guard let url = fichero(m) else {
            avisar("Este mensaje no tiene un archivo en este \(esteAparato)")
            return
        }
        GanchosChat.pinearFichero?(url, m.nombre.isEmpty ? url.lastPathComponent : m.nombre)
        avisar(Lengua.t("chat-pineado"))
    }

    // MARK: Lo que cambia el mensaje

    func cambiar(_ ids: [String], _ cambio: CambioMensaje, aviso: String? = nil) {
        let almacen = self.almacen
        let chat = self.chat
        Task {
            var bien = true
            for id in ids where await almacen.cambiar(mensaje: id, en: chat, cambio) == nil {
                bien = false
            }
            if let aviso, bien { avisar(aviso) }
        }
    }

    /// Una etiqueta de la fila: la que ya estaba puesta, otra vez, se quita.
    func etiquetar(_ m: MensajeChat, _ emoji: String) {
        cambiar([m.id], .etiqueta(emoji: m.emoji == emoji ? nil : emoji))
    }

    /// Fija lo elegido; si ya estaba todo fijado, lo suelta (`fijar_marcados`).
    func fijar(_ ids: [String]) {
        let mensajes = cargados.filter { ids.contains($0.id) }
        let fijar = mensajes.contains { !$0.fijado }
        let cambiar = mensajes.filter { $0.fijado != fijar }.map(\.id)
        self.cambiar(cambiar, .fijar(fijado: fijar))
        if ids.count > 1 { eleccion.vaciar() }
    }

    func recordar(_ m: MensajeChat, en cuando: Date) {
        let ms = Int64((cuando.timeIntervalSince1970 * 1000).rounded())
        let r = m.resumen.trimmingCharacters(in: .whitespacesAndNewlines)
        let texto = r.isEmpty ? (m.nombre.isEmpty ? "Recordatorio" : m.nombre) : r
        let almacen = self.almacen
        let chat = self.chat
        Task {
            guard await almacen.cambiar(mensaje: m.id, en: chat, .recordar(cuando: ms)) != nil else { return }
            QuienLlama.alPonerLaHora(m, nucleo: almacen.nucleo)
            ChatAbierto.programarAviso(chat: chat, id: m.id, texto: texto, cuando: cuando)
            avisar("Te aviso a las \(AtajosDeHora.legible(cuando, ahora: Date()))")
        }
    }

    func olvidar(_ m: MensajeChat) {
        let almacen = self.almacen
        let chat = self.chat
        Task {
            guard await almacen.cambiar(mensaje: m.id, en: chat, .recordar(cuando: nil)) != nil else { return }
            UNUserNotificationCenter.current().removePendingNotificationRequests(
                withIdentifiers: [AvisosRecordatorio.identificador(chat: chat, id: m.id)])
            avisar(Lengua.t("chat-recordatorio-quitado"))
        }
    }

    /// El aviso del sistema a su hora (el mismo id que usa el vigia de
    /// recordatorios, asi no se duplica).
    static func programarAviso(chat: String, id: String, texto: String, cuando: Date) {
        guard cuando > Date() else { return }
        let centro = UNUserNotificationCenter.current()
        centro.requestAuthorization(options: [.alert, .sound]) { _, _ in }
        let contenido = UNMutableNotificationContent()
        contenido.title = "Recordatorio"
        contenido.body = texto
        contenido.sound = TonoDeAviso.deNotificacion
        contenido.userInfo = [AvisosRecordatorio.claveChat: chat, AvisosRecordatorio.claveId: id]
        let partes = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute, .second], from: cuando)
        let peticion = UNNotificationRequest(identifier: AvisosRecordatorio.identificador(chat: chat, id: id),
                                             content: contenido,
                                             trigger: UNCalendarNotificationTrigger(dateMatching: partes, repeats: false))
        centro.add(peticion) { _ in }
    }

    /// Lo escrito en la hoja: descripcion o nombre.
    func guardar(_ e: EscrituraMensaje, _ texto: String) {
        switch e {
        case let .describir(m):
            cambiar([m.id], .descripcion(texto: texto))
        case let .renombrar(m):
            let limpio = texto.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !limpio.isEmpty else { return }
            // Un audio se escribe sin su «.m4a» y el nucleo se la vuelve a
            // poner (`con_su_extension`).
            cambiar([m.id], .nombre(nombre: limpio))
        case .hora:
            break
        }
    }

    /// Lo que la hoja de cambiar el nombre trae escrito: el nombre, sin el
    /// «.m4a» de un audio; un lienzo sin nombre, «Lienzo».
    nonisolated static func nombreParaEscribir(_ m: MensajeChat) -> String {
        let n = m.nombre.trimmingCharacters(in: .whitespaces)
        if m.clase != "DIBUJO", !n.isEmpty {
            return n.hasSuffix(".m4a") ? String(n.dropLast(4)) : n
        }
        return n.isEmpty ? (m.clase == "DIBUJO" ? "Lienzo" : m.resumen) : n
    }

    // MARK: Mandarlo a otro sitio

    /// Los demas proyectos: todos menos este («Mensajes guardados» tambien).
    var otrosChats: [FichaChat] { almacen.chats.filter { $0.id != chat && !$0.archivado } }

    func reenviar(_ ids: [String], a destino: String) {
        let almacen = self.almacen
        let chat = self.chat
        // Desde «Enviados» es «Guardar en un chat» (Windows 6fd05b0f): la
        // copia se sincroniza y de «Enviados» se quita.
        if chat == idDeEnviados() {
            let nucleo = almacen.nucleo
            let nombre = almacen.chats.first { $0.id == destino }?.nombre ?? ""
            Task {
                let n = (try? await Task.detached { try nucleo.guardarDeEnviados(ids: ids, destino: destino) }.value) ?? 0
                if n > 0 {
                    eleccion.vaciar()
                    await almacen.abrir(chat: chat)
                    avisar(Lengua.t("enviados-guardado", ["chat": nombre]))
                }
            }
            return
        }
        Task {
            let n = await almacen.reenviar(mensajes: ids, de: chat, a: destino)
            if n > 0 {
                eleccion.vaciar()
                avisar(Lengua.t("chat-reenviado"))
            }
        }
    }

    /// «Compartir…»: **la hoja de compartir con formatos** (HTML, PDF, PNG,
    /// JPG, SVG, el original, el `.pixpin` del proyecto...), la de Windows
    /// (`compartir_mensajes`), con lo que diga cada mensaje
    /// (`Compartir/HojaCompartirIPad.swift`).
    func compartir(_ ids: [String]) {
        let mensajes = cargados.filter { ids.contains($0.id) }
        guard !mensajes.isEmpty else { return }
        let titulo = almacen.chats.first { $0.id == chat }?.nombre ?? "PinDesk"
        HojaCompartir.abrir(.mensajes(chat: chat, titulo: titulo, mensajes), almacen: almacen)
        if ids.count > 1 { eleccion.vaciar() }
    }

    /// «Imprimir…»: las paginas del mensaje (un lienzo y sus marcos, la foto
    /// con lo anotado, las hojas de un PDF), cada una en su hoja.
    func imprimir(_ ids: [String]) {
        let mensajes = cargados.filter { ids.contains($0.id) }
        guard !mensajes.isEmpty else { return }
        let titulo = almacen.chats.first { $0.id == chat }?.nombre ?? "PinDesk"
        HojaCompartir.imprimir(.mensajes(chat: chat, titulo: titulo, mensajes), almacen: almacen)
    }

    // MARK: Escuchar

    /// Lo que se lee en voz alta de un mensaje: el texto de una nota (sin la
    /// sintaxis), lo dicho en una nota de voz o la descripcion de una foto o
    /// un archivo. `nil` si no hay nada que leer.
    nonisolated static func textoParaEscuchar(_ m: MensajeChat) -> String? {
        let crudo: String
        switch m.clase {
        case "MINIAPP", "TABLA", "PROYECTO", "CROQUIS":
            return nil
        case "VOZ":
            crudo = m.transcripcion ?? ""
        default:
            crudo = m.texto
        }
        let limpio = crudo.trimmingCharacters(in: .whitespacesAndNewlines)
        return limpio.isEmpty ? nil : limpio
    }

    /// El texto en parrafos: una linea, un parrafo (sin las vacias).
    nonisolated static func parrafosParaEscuchar(_ texto: String) -> [String] {
        texto.components(separatedBy: .newlines)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
    }

    /// La clave de un mensaje en la voz de la app (lo que suena).
    func claveDeEscuchar(_ m: MensajeChat) -> String { "chat:\(chat)#\(m.id)" }

    /// **«Escuchar»**: el mensaje en voz alta con la voz de la app
    /// (`leer_en_voz.rs` de Windows), con la barra de escuchar encima de la
    /// caja. Otra vez sobre el que suena, pausa o sigue.
    func escuchar(_ m: MensajeChat) {
        guard let crudo = ChatAbierto.textoParaEscuchar(m) else { return }
        let voz = LeerEnVoz.compartida
        let clave = claveDeEscuchar(m)
        if voz.suena(clave) {
            voz.alternar()
            return
        }
        let texto = m.clase == "NOTA" ? String(textoConFormato(crudo).characters) : crudo
        let parrafos = ChatAbierto.parrafosParaEscuchar(texto)
        guard !parrafos.isEmpty else { return }
        let idioma = VozAlta.idiomaParaLeer(muestra: texto, lang: "", delEquipo: VozAlta.idiomaDeLaApp)
        let titulo = m.nombre.isEmpty ? String(m.resumen.prefix(60)) : m.nombre
        let doc = LeerEnVoz.Documento(clave: clave, titulo: titulo.isEmpty ? "Mensaje" : titulo,
                                      parrafos: parrafos, idioma: idioma)
        guard voz.arrancar(doc, lector: nil) else {
            avisar("Este \(esteAparato) no tiene una voz para leerlo")
            return
        }
        voz.leer(desde: 0)
    }

    /// «Ver comentarios»: los que le responden.
    func respuestas(a m: MensajeChat) -> [MensajeChat] {
        cargados.filter { $0.respondeA == m.id }
    }

    /// Pide confirmacion para borrar (la pregunta sale en `VistaChat`).
    func pedirBorrar(_ ids: [String]) {
        guard !ids.isEmpty else { return }
        // Una clase o un cuaderno se van con todo lo que contienen: se
        // pregunta con cuantos son y, si hay fotos, si se conservan.
        if let plan = try? almacen.nucleo.planDeBorrar(chat: chat, ids: ids), plan.cuantos > 0 {
            planBorrar = plan
            return
        }
        aBorrar = ids
    }

    /// Ofrece «Deshacer» seis segundos (`DESHACER_MS` de Windows, Mac
    /// 426659a); si se va sin pulsar, el nucleo lo olvida.
    func ofrecerDeshacer(_ texto: String) {
        deshacer = texto
        turnoDeshacer += 1
        let turno = turnoDeshacer, nucleo = almacen.nucleo
        Task {
            try? await Task.sleep(nanoseconds: 6_000_000_000)
            if turno == turnoDeshacer {
                deshacer = nil
                nucleo.olvidarDeshacer()
            }
        }
    }

    /// Pulsado «Deshacer»: todo vuelve de la papelera de una vez.
    func pulsarDeshacer() {
        deshacer = nil
        turnoDeshacer += 1
        let almacen = self.almacen
        Task {
            let nucleo = almacen.nucleo
            let chat = await Task.detached(priority: .userInitiated) { try? nucleo.deshacerBorrado() }.value
            if let c = chat { await almacen.abrir(chat: c) }
        }
    }

    /// Al abrir el chat: los restos de clases ya borradas van a la papelera
    /// con su clase, y se dice con su «Deshacer».
    func recogerRestos() async {
        let nucleo = almacen.nucleo, chat = self.chat
        let n = await Task.detached(priority: .utility) { (try? nucleo.recogerRestosDeClases(chat: chat)) ?? 0 }.value
        guard n > 0 else { return }
        await almacen.abrir(chat: chat)
        ofrecerDeshacer(Lengua.t("borr-cont-recogidos", ["n": Int(n)]))
    }
}

// MARK: - Las entradas

/// Las entradas del menu de un mensaje. `propias` son las de la burbuja
/// (Abrir, Pasar a texto...): van con lo diario.
struct MenuDeMensaje<Propias: View>: View {
    let m: MensajeChat
    @ObservedObject var c: ChatAbierto
    let propias: Propias

    init(m: MensajeChat, c: ChatAbierto, @ViewBuilder propias: () -> Propias) {
        self.m = m
        self.c = c
        self.propias = propias()
    }

    private var marcado: Bool { c.eleccion.ids.contains(m.id) }

    var body: some View {
        // ── La fila de etiquetas ──
        // En una sola fila que se desliza (con `compactMenu` caben cuatro y
        // las demas caian debajo, una por fila).
        ControlGroup {
            ForEach(MenuMensaje.etiquetas(de: c.almacen.nucleo), id: \.self) { e in
                Button { c.etiquetar(m, e) } label: {
                    Label {
                        Text(m.emoji == e ? "Quitar \(e)" : e)
                    } icon: {
                        Image(uiImage: EmojiDeMenu.imagen(e, puesto: m.emoji == e))
                    }
                }
            }
        }
        .controlGroupStyle(.palette)

        // ── Lo diario ──
        Section {
            Button { c.responder(m) } label: { Label(Lengua.t("v2menus-responder"), systemImage: "arrowshape.turn.up.left") }
            if ChatAbierto.sePuedeCopiar(m) {
                Button { c.copiar([m.id]) } label: { Label(Lengua.t("chat-copiar"), systemImage: "doc.on.doc") }
            }
            if c.sePuedePinear(m) {
                Button { c.pinear(m) } label: { Label(Lengua.t("chat-pinear"), systemImage: "pin") }
            }
            if m.sePuedeDescribir {
                Button { c.escritura = .describir(m) } label: {
                    Label(m.texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                        ? "Añadir descripción" : "Editar descripción", systemImage: "captions.bubble")
                }
            }
            if m.clase == "NOTA" {
                Button {
                    Navegacion.compartida.abrir(.nota(chat: c.chat, mensaje: m))
                } label: { Label(Lengua.t("chat-editar-nota"), systemImage: "square.and.pencil") }
            }
            // «Fusionar en un lienzo» (Windows `fusionar_paginas.rs`, Mac
            // 6208314d): paginas de un PDF juntas en un lienzo nuevo.
            if c.sePuedeFusionar(m) {
                Button { c.fusionarPaginas(m) } label: { Label(Lengua.t("fusionar-paginas"), systemImage: "rectangle.split.3x1") }
            }
            // «Editar en Word…» (Windows, Android 0.223, Mac 6da35fb): el
            // archivo de verdad en otra app del iPad; lo guardado vuelve con
            // la chapa «Editado».
            if let r = m.ruta, !r.isEmpty, seEditaFuera(ruta: r) {
                Button { EditarFuera.editar(m, chat: c.chat, almacen: c.almacen) } label: {
                    Label(Lengua.t("chat-editar-fuera"), systemImage: "pencil.and.outline")
                }
            }
            if ChatAbierto.textoParaEscuchar(m) != nil {
                Button { c.escuchar(m) } label: {
                    Label(LeerEnVoz.compartida.suena(c.claveDeEscuchar(m)) ? "Pausar o seguir" : "Escuchar",
                          systemImage: "speaker.wave.2")
                }
            }
            propias
        }

        // ── Mandarlo a otro sitio y acordarse ──
        Section {
            Menu {
                ForEach(c.otrosChats, id: \.id) { f in
                    Button { c.reenviar(c.sobre(m), a: f.id) } label: {
                        Label(f.nombre, systemImage: f.esGuardados ? "bookmark" : "folder")
                    }
                }
            } label: {
                Label(Lengua.t("chat-reenviar"), systemImage: "arrowshape.turn.up.right")
            }
            .disabled(c.otrosChats.isEmpty)
            Button { c.compartir(c.sobre(m)) } label: { Label(Lengua.t("chat-compartir"), systemImage: "square.and.arrow.up") }
            // Una clase grabada (su nota, sus capturas o su video): estudiarla en
            // su ventana, con el texto y las capturas al lado (Windows ce6c058).
            if let clase = ClaseEnElChat.deUnaClase(m, chat: c.chat, nucleo: c.almacen.nucleo) {
                Button {
                    EstudiarClase.abrir(chat: c.chat, mensaje: clase.voz, ms: clase.ms, almacen: c.almacen)
                } label: {
                    Label(Lengua.t("chat-estudiar-clase"), systemImage: "book")
                }
            }
            if ["DIBUJO", "PAGINA", "IMAGEN"].contains(m.clase) {
                Button { c.imprimir(c.sobre(m)) } label: { Label(Lengua.t("imprimir-chat"), systemImage: "printer") }
            }
            // «Asignatura…» o «Enviar a asignatura…» (Windows d81934f8).
            MenuDeAsignatura(mensaje: m, c: c)
            if let pdf = c.fichero(m), pdf.pathExtension.lowercased() == "pdf" {
                Button {
                    ColaAligerar.compartida.aMano(pdf, nucleo: c.almacen.nucleo)
                    c.avisar("Aligerando el PDF…")
                } label: {
                    Label("Aligerar el PDF", systemImage: "arrow.down.right.and.arrow.up.left")
                }
            }
            // Recordarmelo, solo donde tiene sentido (Windows 12e107b,
            // `opciones_del_mensaje`): a la vista, en «Más» o nada. «Hacer
            // lección» ya no está en este menú (Windows e5ccd69c, Mac 8905282).
            if m.recuerdaEn != nil {
                Button { c.olvidar(m) } label: { Label(Lengua.t("chat-recordatorio-quitar"), systemImage: "alarm") }
            } else if m.sitioDeRecordar == .vista {
                recordar
            }
            // Mis figuras, carpetas de paginas y Anki (`MenuEstudio.swift`).
            EntradasDeEstudio(m: m, c: c)
            // «Enviados» (Windows 6fd05b0f): guardar en un chat y cuanto dura.
            if c.chat == idDeEnviados() {
                Menu {
                    ForEach(c.otrosChats, id: \.id) { f in
                        Button { c.reenviar([m.id], a: f.id) } label: {
                            Label(f.nombre, systemImage: f.esGuardados ? "bookmark" : "folder")
                        }
                    }
                } label: { Label(Lengua.t("enviados-guardar-en-chat"), systemImage: "tray.and.arrow.up") }
                Menu {
                    ForEach([(3, "enviados-borrar-3"), (7, "enviados-borrar-7"), (0, "enviados-mantener")], id: \.0) { d, clave in
                        Button {
                            let nucleo = c.almacen.nucleo
                            let n = (try? nucleo.ponerCaducidadDeEnviados(dias: d == 0 ? nil : UInt32(d))) ?? 0
                            if n > 0 {
                                c.avisar(Lengua.t("enviados-borrados", ["n": n]))
                                Task { await c.almacen.abrir(chat: c.chat) }
                            }
                        } label: {
                            if (c.almacen.nucleo.caducidadDeEnviados().map(Int.init) ?? 0) == d {
                                Label(Lengua.t(clave), systemImage: "checkmark")
                            } else {
                                Text(Lengua.t(clave))
                            }
                        }
                    }
                } label: { Label(Lengua.t("enviados-caducidad"), systemImage: "clock.arrow.circlepath") }
            }
        }

        // ── «Más»: lo que se usa poco ──
        Section {
            Menu {
                if m.sePuedeRenombrar {
                    Button { c.escritura = .renombrar(m) } label: { Label(Lengua.t("chat-renombrar"), systemImage: "pencil") }
                }
                Button { c.fijar([m.id]) } label: {
                    Label(m.fijado ? Lengua.t("chat-soltar") : Lengua.t("chat-fijar"), systemImage: m.fijado ? "flag.slash" : "flag")
                }
                EntradaDeColeccion(m: m, c: c)
                if m.recuerdaEn == nil, m.sitioDeRecordar == .mas {
                    recordar
                }
                if m.enBuzon {
                    Button { c.cambiar([m.id], .rescatar, aviso: "Guardado") } label: {
                        Label(Lengua.t("chat-rescatar"), systemImage: "bookmark")
                    }
                }
                EntradasDeEstudio(m: m, c: c, enMas: true)
                let respuestas = c.respuestas(a: m)
                if !respuestas.isEmpty {
                    Menu {
                        ForEach(respuestas, id: \.id) { r in
                            Button { c.irA(r.id) } label: {
                                Label(String(r.resumen.prefix(80)), systemImage: "arrowshape.turn.up.left")
                            }
                        }
                    } label: {
                        Label(Lengua.t("chat-ver-hilo"), systemImage: "bubble.left.and.bubble.right")
                    }
                }
                Divider()
                Button { c.eleccion.alternar(m.id) } label: {
                    Label(marcado ? "Quitar de los elegidos" : "Elegir varios", systemImage: "checkmark.circle")
                }
            } label: {
                Label(Lengua.t("v2menus-mas"), systemImage: "ellipsis.circle")
            }
        }

        // ── Borrar, en rojo y aparte ──
        Section {
            Button(role: .destructive) { c.pedirBorrar(c.sobre(m)) } label: { Label(Lengua.t("chat-borrar"), systemImage: "trash") }
        }
    }
}

extension MenuDeMensaje {
    /// «Recordármelo» con sus horas (en una nota de voz, quien llama).
    @ViewBuilder var recordar: some View {
        Menu {
            // Una nota de voz suena como una llamada: quien llama.
            EntradaQuienLlama(mensaje: m, nucleo: c.almacen.nucleo)
            ForEach(AtajosDeHora.atajos(ahora: Date()), id: \.titulo) { h in
                Button { c.recordar(m, en: h.cuando) } label: { Label(h.titulo, systemImage: "alarm") }
            }
            // La hoja propia de dia y hora (Windows fee52fc5).
            Button {
                let titulo = Lengua.t(m.clase == "VOZ" ? "fecha-titulo-llamada" : "fecha-titulo-recordar")
                let c = self.c, m = self.m
                HojaDeFecha.pedir(titulo: titulo) { c.recordar(m, en: $0) }
            } label: { Label(Lengua.t("fecha-elegir"), systemImage: "calendar") }
            Button { c.escritura = .hora(m) } label: { Label(Lengua.t("chat-recordar-hora"), systemImage: "pencil") }
        } label: {
            Label(Lengua.t("chat-recordar"), systemImage: "alarm")
        }
    }
}

extension MensajeChat {
    /// Donde va «Recordármelo» sin recordatorio puesto, o `nil` si en este
    /// tipo de mensaje no tiene sentido (un PDF, una cancion, una clase...).
    /// Sin el tipo (un mensaje hecho a mano en las pruebas), a la vista.
    var sitioDeRecordar: SitioEnElMenu? { tipo == nil ? .vista : menuRecordar }
}

// MARK: - La hoja de escribir una linea

/// Escribir la descripcion o el nombre (una linea, Intro guarda), o elegir
/// la hora de avisar (la barra de Windows).
struct HojaEscritura: View {
    let escritura: EscrituraMensaje
    let guardar: (String) -> Void
    let recordar: (MensajeChat, Date) -> Void
    @Environment(\.dismiss) private var cerrar
    @State private var texto = ""
    @State private var hora = Date().addingTimeInterval(3600)
    @FocusState private var enfocado: Bool

    private var titulo: String {
        switch escritura {
        case let .describir(m):
            m.texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "Añadir descripción" : "Editar descripción"
        case .renombrar: "Cambiar el nombre"
        case .hora: "Avisar a las"
        }
    }

    private var vale: Bool {
        switch escritura {
        case .renombrar: !texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        case .hora: hora > Date()
        case .describir: true
        }
    }

    var body: some View {
        NavigationStack {
            Form {
                switch escritura {
                case .hora:
                    DatePicker("Hora", selection: $hora, in: Date()..., displayedComponents: [.date, .hourAndMinute])
                        .datePickerStyle(.graphical)
                case .describir, .renombrar:
                    TextField(escritura.esRenombrar ? "Nombre" : "Descripción", text: $texto, axis: .vertical)
                        .focused($enfocado)
                        .onSubmit(hecho)
                        .submitLabel(.done)
                }
            }
            .navigationTitle(titulo)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Lengua.t("chat-cancelar-caja")) { cerrar() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("chat-letra-guardar"), action: hecho).disabled(!vale)
                }
            }
        }
        .presentationDetents(escritura.esHora ? [.large] : [.medium])
        .onAppear {
            switch escritura {
            case let .describir(m): texto = m.texto.trimmingCharacters(in: .whitespacesAndNewlines)
            case let .renombrar(m): texto = ChatAbierto.nombreParaEscribir(m)
            case .hora: texto = ""
            }
            enfocado = true
        }
    }

    private func hecho() {
        guard vale else { return }
        if case let .hora(m) = escritura {
            recordar(m, hora)
        } else {
            guardar(texto)
        }
        cerrar()
    }
}

private extension EscrituraMensaje {
    var esHora: Bool {
        if case .hora = self { return true }
        return false
    }

    var esRenombrar: Bool {
        if case .renombrar = self { return true }
        return false
    }
}

// MARK: - Las piezas de la burbuja y del chat

/// A quien responde un mensaje, encima de su burbuja (la cita de Windows):
/// una raya de color y su resumen. Un toque lleva a el.
struct CitaDeMensaje: View {
    let citado: MensajeChat?
    let irA: () -> Void
    /// Si el citado esta dentro de un cuaderno: su tarjeta (nombre, camino y
    /// el logo de su tipo), como Windows y el movil.
    var cuaderno: CitaDeCuaderno?

    var body: some View {
        if let c = cuaderno, citado != nil {
            HStack(spacing: 8) {
                if !c.archivo.isEmpty {
                    CuadroExtensionChat(ext: (c.archivo as NSString).pathExtension, lado: 26)
                } else {
                    Image(systemName: "book.closed").frame(width: 26, height: 26).foregroundStyle(.secondary)
                }
                VStack(alignment: .leading, spacing: 1) {
                    Text(c.titulo).font(.caption.weight(.semibold)).lineLimit(1)
                    Text(c.camino).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            .padding(6)
            .background(Color.secondary.opacity(0.1), in: RoundedRectangle(cornerRadius: 8))
            .frame(maxWidth: 320, alignment: .leading)
            .contentShape(Rectangle())
            .onTapGesture { irA() }
        } else {
            linea
        }
    }

    private var linea: some View {
        HStack(spacing: 6) {
            RoundedRectangle(cornerRadius: 1.5).fill(Paleta.chat.enviar).frame(width: 3)
            Text(citado.map { $0.resumen.isEmpty ? $0.nombre : $0.resumen } ?? Lengua.t("chat-referencia-ya-no-esta"))
                .font(.caption).foregroundStyle(.secondary).lineLimit(2)
        }
        .padding(.vertical, 2)
        .frame(maxWidth: 320, alignment: .leading)
        .contentShape(Rectangle())
        .onTapGesture { if citado != nil { irA() } }
        .accessibilityLabel("Ir al mensaje")
    }
}

/// Las marcas de la burbuja junto a la hora: fijado, recordatorio y su
/// etiqueta.
struct MarcasDeMensaje: View {
    let mensaje: MensajeChat

    var body: some View {
        HStack(spacing: 4) {
            if mensaje.fijado {
                Image(systemName: "flag.fill").accessibilityLabel("Fijado arriba")
            }
            if let ms = mensaje.recuerdaEn {
                let cuando = Date(timeIntervalSince1970: TimeInterval(ms) / 1000)
                Label(AtajosDeHora.legible(cuando, ahora: Date()), systemImage: "alarm")
                    .labelStyle(.titleAndIcon)
            }
            if let e = mensaje.emoji, !e.isEmpty {
                Text(e)
            }
            // Editado en otra aplicacion: «Editado · 10:32» (tambien la que
            // llega del movil).
            if let ed = mensaje.editado {
                let cuando = Date(timeIntervalSince1970: TimeInterval(ed.fecha) / 1000)
                Label(Lengua.t("chat-editado", ["cuando": cuando.formatted(date: .omitted, time: .shortened)]),
                      systemImage: "pencil.and.outline")
                    .help(ed.app)
            }
        }
        .font(.caption2)
    }
}

/// La barra de encima de la caja mientras se responde: a quien, y su aspa
/// (Esc tambien la quita).
struct BarraDeRespuesta: View {
    let citado: MensajeChat
    let cancelar: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "arrowshape.turn.up.left").foregroundStyle(Paleta.chat.enviar)
            RoundedRectangle(cornerRadius: 1.5).fill(Paleta.chat.enviar).frame(width: 3, height: 26)
            VStack(alignment: .leading, spacing: 1) {
                Text("Respondiendo").font(.caption.weight(.medium)).foregroundStyle(Paleta.chat.enviar)
                Text(citado.resumen.isEmpty ? citado.nombre : citado.resumen)
                    .font(.caption).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer()
            Button(action: cancelar) { Image(systemName: "xmark.circle.fill").font(.title3) }
                .buttonStyle(.borderless)
                .foregroundStyle(.secondary)
                .accessibilityLabel("Dejar de responder")
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background(Paleta.chat.isla, in: RoundedRectangle(cornerRadius: 16))
        .padding(.horizontal, MedidasIsla.margenX)
        .padding(.top, 6)
    }
}

/// Un emoji como imagen: la fila de iconos de un menu no pinta letras. El
/// puesto lleva su fondo.
@MainActor
enum EmojiDeMenu {
    private static var hechas: [String: UIImage] = [:]

    static func imagen(_ e: String, puesto: Bool) -> UIImage {
        let clave = e + (puesto ? "*" : "")
        if let h = hechas[clave] { return h }
        let lado: CGFloat = 30
        let img = UIGraphicsImageRenderer(size: CGSize(width: lado, height: lado)).image { c in
            if puesto {
                UIColor.tintColor.withAlphaComponent(0.35).setFill()
                c.cgContext.fillEllipse(in: CGRect(x: 0, y: 0, width: lado, height: lado))
            }
            let t = NSAttributedString(string: e, attributes: [.font: UIFont.systemFont(ofSize: puesto ? 18 : 22)])
            let m = t.size()
            t.draw(at: CGPoint(x: (lado - m.width) / 2, y: (lado - m.height) / 2))
        }.withRenderingMode(.alwaysOriginal)
        hechas[clave] = img
        return img
    }
}

/// «Mensaje fijado», arriba del chat: el ultimo fijado de lo cargado. Un
/// toque lleva a el.
struct BarraDeFijado: View {
    let fijado: MensajeChat
    let irA: () -> Void

    var body: some View {
        Button(action: irA) {
            HStack(spacing: 8) {
                RoundedRectangle(cornerRadius: 1.5).fill(Paleta.chat.enviar).frame(width: 3, height: 28)
                VStack(alignment: .leading, spacing: 1) {
                    Text(Lengua.t("chat-fijado")).font(.caption.weight(.medium)).foregroundStyle(Paleta.chat.enviar)
                    Text(fijado.resumen.isEmpty ? fijado.nombre : fijado.resumen)
                        .font(.caption).foregroundStyle(Paleta.proyectos.texto).lineLimit(1)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 7)
            // De cristal, como la cabecera: las burbujas pasan por detras.
            .cristal(RoundedRectangle(cornerRadius: 18), interactivo: true)
            .contentShape(RoundedRectangle(cornerRadius: 18))
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 10)
        .padding(.bottom, 6)
    }
}

/// El aviso de un momento abajo del chat.
/// El aviso con su boton «Deshacer» (el de Windows, `deshacer_borrado::pintar`).
struct AvisoDeDeshacer: View {
    let texto: String
    let deshacer: () -> Void

    var body: some View {
        HStack(spacing: 14) {
            Text(texto).font(.callout).lineLimit(2)
            Button(Lengua.t("borr-cont-deshacer"), action: deshacer)
                .buttonStyle(.borderless).font(.callout.bold())
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 7)
        .background(.regularMaterial, in: Capsule())
        .shadow(radius: 2)
        .padding(.bottom, 8)
        .transition(.opacity)
    }
}

struct AvisoDelChat: View {
    let texto: String

    var body: some View {
        Text(texto)
            .font(.callout)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .cristal(Capsule())
            .padding(.bottom, 8)
            .transition(.opacity)
            .allowsHitTesting(false)
    }
}

/// **Con mensajes elegidos, la barra del nombre es la de que hacer con
/// ellos** (el usuario, 25-dic-2026): la misma altura y el mismo cristal que
/// la cabecera y la de buscar, asi nada se mueve debajo del dedo. La ✕ los
/// suelta y vuelve el nombre.
struct BarraDeElegidos: View {
    @ObservedObject var c: ChatAbierto
    @Environment(\.horizontalSizeClass) private var clase

    private var todos: [String] { (c.almacen.mensajes[c.chat] ?? []).map(\.id) }

    var body: some View {
        let ids = c.elegidos()
        HStack(spacing: 10) {
            BotonDeCristal("xmark", ayuda: Lengua.t("chat-cancelar-caja"), tamano: 44) { soltar() }
                .keyboardShortcut(.cancelAction)
            HStack(spacing: 0) {
                Text(clase == .compact ? "\(ids.count)" : ids.count == 1 ? "1 elegido" : "\(ids.count) elegidos")
                    .font(.system(size: 17, weight: .semibold).monospacedDigit())
                    .contentTransition(.numericText())
                    .lineLimit(1)
                    .accessibilityLabel(ids.count == 1 ? "1 elegido" : "\(ids.count) elegidos")
                Spacer(minLength: 4)
                reenviar(ids)
                accion("square.and.arrow.up", Lengua.t("compartir-titulo")) { hecho { c.compartir(ids) } }
                accion("doc.on.doc", Lengua.t("chat-copiar")) { hecho { c.copiar(ids) } }
                accion("trash", Lengua.t("chat-borrar")) { c.pedirBorrar(ids) }
                    .foregroundStyle(.red)
                mas(ids)
            }
            .foregroundStyle(Color.primary)
            .padding(.leading, 16)
            .padding(.trailing, 4)
            .frame(height: 44)
            .cristal()
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
    }

    /// A otro chat.
    private func reenviar(_ ids: [String]) -> some View {
        Menu {
            Section(Lengua.t("chat-reenviar")) {
                ForEach(c.otrosChats, id: \.id) { f in
                    Button(f.nombre) { c.reenviar(ids, a: f.id) }
                }
            }
        } label: {
            icono("arrowshape.turn.up.right")
        }
        .accessibilityLabel(Lengua.t("chat-reenviar"))
    }

    private func mas(_ ids: [String]) -> some View {
        Menu {
            if ids.count == 1, let m = c.almacen.mensajes[c.chat]?.first(where: { $0.id == ids[0] }) {
                Button {
                    soltar()
                    c.responder(m)
                } label: { Label(Lengua.t("v2menus-responder"), systemImage: "arrowshape.turn.up.left") }
            }
            Button { hecho { c.fijar(ids) } } label: { Label("Fijar", systemImage: "pin") }
            Button {
                withAnimation(.easeOut(duration: 0.15)) { c.eleccion.poner(Set(todos), ultimo: todos.last ?? "") }
            } label: { Label("Elegir todos", systemImage: "checkmark.circle") }
        } label: {
            icono("ellipsis")
        }
        .accessibilityLabel(Lengua.t("v2menus-mas"))
    }

    /// Lo hace y sale de elegir (con uno solo, las de su menu no lo sueltan).
    private func hecho(_ hacer: () -> Void) {
        hacer()
        soltar()
    }

    private func soltar() { withAnimation(.easeOut(duration: 0.18)) { c.eleccion.vaciar() } }

    private func accion(_ simbolo: String, _ nombre: String, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) { icono(simbolo) }
            .buttonStyle(.plain)
            .accessibilityLabel(nombre)
    }

    private func icono(_ simbolo: String) -> some View {
        Image(systemName: simbolo)
            .font(.system(size: 17, weight: .medium))
            .frame(width: 42, height: 44)
            .contentShape(Rectangle())
    }
}

// MARK: - En el almacen

extension Almacen {
    /// Escribe una nota que contesta a `respondeA` (Responder) y la anade al
    /// final de lo cargado, como `escribir(nota:en:)`.
    @discardableResult
    func escribir(nota: String, en chat: String, respondeA: String?) async -> MensajeChat? {
        guard let respondeA, !respondeA.isEmpty else { return await escribir(nota: nota, en: chat) }
        let texto = nota.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !texto.isEmpty else { return nil }
        let nucleo = self.nucleo
        do {
            let m = try await Task.detached(priority: .userInitiated) {
                try nucleo.escribirNota(chat: chat, texto: texto, respondeA: respondeA)
            }.value
            anadir([m], en: chat)
            return m
        } catch {
            ponerError("\(error)")
            return nil
        }
    }

    /// Cambia un mensaje desde su menu (`Nucleo.cambiarMensaje`) y lo pone
    /// al dia en lo cargado. `nil` si no salio o ya no esta.
    @discardableResult
    func cambiar(mensaje id: String, en chat: String, _ cambio: CambioMensaje) async -> MensajeChat? {
        let nucleo = self.nucleo
        let hecho = await Task.detached(priority: .userInitiated) { () -> Result<MensajeChat?, Error> in
            Result { try nucleo.cambiarMensaje(chat: chat, id: id, cambio: cambio) }
        }.value
        switch hecho {
        case let .success(m?):
            sustituir(m, en: chat)
            return m
        case .success(nil):
            return nil
        case let .failure(e):
            ponerError("No se pudo: \(e)")
            return nil
        }
    }

    /// Reenvia mensajes a otro chat (`Nucleo.reenviarMensajes`): cuantos.
    func reenviar(mensajes ids: [String], de chat: String, a destino: String) async -> UInt32 {
        let nucleo = self.nucleo
        let hecho = await Task.detached(priority: .userInitiated) { () -> Result<UInt32, Error> in
            Result { try nucleo.reenviarMensajes(chat: chat, ids: ids, destino: destino) }
        }.value
        switch hecho {
        case let .success(n):
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            await cargarChats()
            return n
        case let .failure(e):
            ponerError("No se pudo reenviar: \(e)")
            return 0
        }
    }

    /// Un mensaje recien creado, al final de lo cargado (o, si se veia una
    /// pagina del medio, el chat otra vez desde el final).
    func alFinal(_ m: MensajeChat, en chat: String) async {
        anadir([m], en: chat)
    }
}


/// **Lo que esta dentro de los cuadernos de cada chat** (Windows 6c345dd4),
/// para la tarjeta de la cita: se pide al nucleo una vez por chat y se
/// renueva cada poco (lo movido de un cuaderno a otro cambia su camino).
@MainActor
final class CitasDeCuadernos: ObservableObject {
    static let compartidas = CitasDeCuadernos()
    @Published private var porChat: [String: [String: CitaDeCuaderno]] = [:]
    private var leido: [String: Date] = [:]

    func cita(_ id: String, en chat: String, nucleo: Nucleo) -> CitaDeCuaderno? {
        if Date().timeIntervalSince(leido[chat] ?? .distantPast) > 20 {
            leido[chat] = Date()
            Task {
                let v = await Task.detached(priority: .utility) { nucleo.citasDeCuaderno(chat: chat) }.value
                porChat[chat] = Dictionary(v.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
            }
        }
        return porChat[chat]?[id]
    }
}

/// **Comentar en el chat algo de un cuaderno** (Windows 6c345dd4, Mac
/// 7df4c37): el mensaje al que responder al abrir el chat (`chat`, `id`).
@MainActor
enum ResponderEnChat {
    static var pendiente: (chat: String, id: String)?

    /// Abre `chat` respondiendo a `id` (recien abierto o ya abierto).
    static func abrir(chat: String, id: String) {
        pendiente = (chat, id)
        NotificationCenter.default.post(name: .pixpinResponderEnChat, object: [chat, id])
        Navegacion.compartida.irAlChat(chat)
    }
}

extension Notification.Name {
    /// Responder en un chat ya abierto (`object`: `[chat, id]`).
    static let pixpinResponderEnChat = Notification.Name("pixpinResponderEnChat")
}
