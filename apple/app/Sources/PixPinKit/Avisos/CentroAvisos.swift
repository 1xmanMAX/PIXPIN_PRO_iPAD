// **El centro de avisos comun** (tanda C4): lo que en Windows es
// `notificaciones.rs` + `pixpin_shell::notificacion` (el toast con botones)
// + `aviso::Aviso` (el globo de siempre, si el toast no sale).
//
// - **Categorias y botones**: cada clase de aviso es una
//   `UNNotificationCategory` con sus `UNNotificationAction`, las de
//   Windows: un recordatorio, «+10 min» y «Abrir» (y «Hecha» si es de una
//   tarea); una captura que se va, «Conservar» y «Abrir»; varias, «Ver la
//   galeria». Lo que hace cada boton lo pone quien avisa
//   (`alResponder`): el centro solo lo entrega.
// - **Un solo delegado** de `UNUserNotificationCenter` para toda la app
//   (antes cada uno ponia el suyo y el ultimo pisaba a los demas).
// - **El permiso, sin bloquear**: se pide una vez, sin esperar a la
//   respuesta. Mientras no lo den (o si lo niegan, o fuera de una `.app`,
//   como en `swift run`), lo que habia que avisar **ya** sale en una
//   ventanita de la app con los mismos botones (`VentanaAvisos`): el
//   globo de Windows cuando el toast no sale.
// - **Lo que llega antes de tiempo**: si la app se abre pulsando una
//   notificacion, la respuesta puede llegar antes de que nadie se haya
//   apuntado a su categoria; se guarda y se entrega al apuntarse.
//
// Rendimiento: nada sondea. Las notificaciones las programa el sistema.
//
// En el iPad (del Mac casi tal cual): la «ventanita» es una capa encima de
// la app (una `UIWindow` que deja pasar los toques fuera de las tarjetas),
// arriba a la derecha, como el globo de Windows.

import AudioToolbox
import PixPinCore
import SwiftUI
import UIKit
import UserNotifications

/// Un boton de un aviso (o pulsar el aviso entero).
public enum AccionAviso: String, CaseIterable, Sendable {
    case hecha = "pixpin.hecha"
    case posponer = "pixpin.posponer"
    case abrir = "pixpin.abrir"
    case conservar = "pixpin.conservar"
    case galeria = "pixpin.galeria"
    /// Cerrar el aviso sin hacer nada (solo en la ventanita de la app).
    case cerrar = "pixpin.cerrar"

    /// Lo que pone el boton (`notif-*` del catalogo de Windows).
    public var rotulo: String {
        switch self {
        case .hecha: "Hecha"
        case .posponer: "+\(CentroAvisos.posponerMinutos) min"
        case .abrir: "Abrir"
        case .conservar: "Conservar"
        case .galeria: "Ver la galería"
        case .cerrar: "Cerrar"
        }
    }
}

/// La clase de un aviso: que botones lleva y que hace pulsarlo entero.
public enum CategoriaAviso: String, CaseIterable, Sendable {
    /// Un recordatorio de un mensaje (`recuerdaEn`).
    case recordatorio = "pixpin.recordatorio"
    /// Un recordatorio de una tarea (`⏰`).
    case recordatorioTarea = "pixpin.recordatorio-tarea"
    /// Una captura que se va en las proximas 24 h.
    case captura = "pixpin.captura"
    /// Varias capturas que se van.
    case capturas = "pixpin.capturas"
    /// Un temporizador o una alarma de una mini-app (`AvisosMini`): sin
    /// botones, suena en su ventana.
    case mini = "pixpin.mini"
    /// Una llamada (una clase del horario, una nota de voz con hora): con
    /// sonido de llamada; tocarla la abre ya contestada (`LlamadaIPad`).
    case llamada = "pixpin.llamada"

    /// Los botones, en el orden de Windows (`notificaciones::de_recordatorio`,
    /// `de_capturas`).
    public var acciones: [AccionAviso] {
        switch self {
        case .recordatorio: [.posponer, .abrir]
        case .recordatorioTarea: [.hecha, .posponer, .abrir]
        case .captura: [.conservar, .abrir]
        case .capturas: [.galeria]
        case .mini: []
        case .llamada: [.posponer]
        }
    }

    /// Lo que hace pulsar el aviso (el `al_pulsar` del toast de Windows).
    public var alPulsar: AccionAviso? {
        switch self {
        case .recordatorio, .recordatorioTarea, .llamada: .abrir
        case .captura, .capturas: .galeria
        case .mini: nil
        }
    }

    /// Si con la app delante el aviso ya sale en una ventana suya (el pin
    /// del recordatorio, la ventana que suena de la mini-app) y la
    /// notificacion del sistema sobraria.
    public var suenaEnLaApp: Bool {
        switch self {
        case .recordatorio, .recordatorioTarea, .mini, .llamada: true
        case .captura, .capturas: false
        }
    }
}

/// Un aviso: lo que dice, cuando y lo que necesita quien atiende sus
/// botones (`datos`, que viajan en el `userInfo` de la notificacion).
public struct Aviso: Equatable, Sendable, Identifiable {
    /// El identificador de la notificacion: ponerla otra vez con el mismo
    /// la cambia en vez de duplicarla.
    public var id: String
    public var categoria: CategoriaAviso
    public var titulo: String
    public var texto: String
    /// Una imagen para ensenar con el aviso (la captura que se va).
    public var imagen: URL?
    /// Cuando sale; `nil`, ya.
    public var cuando: Date?
    public var datos: [String: String]
    /// El sonido de la notificacion del sistema (un fichero de
    /// `Library/Sounds`, como el de la llamada); `nil`, el de siempre.
    public var sonido: String?

    public init(id: String, categoria: CategoriaAviso, titulo: String, texto: String,
                imagen: URL? = nil, cuando: Date? = nil, datos: [String: String] = [:]) {
        self.id = id
        self.categoria = categoria
        self.titulo = titulo
        self.texto = texto
        self.imagen = imagen
        self.cuando = cuando
        self.datos = datos
    }
}

@MainActor
public final class CentroAvisos: NSObject, ObservableObject {
    public static let compartido = CentroAvisos()

    /// Lo que se pospone con «+10 min» (`notificaciones::POSPONER_MIN`).
    public nonisolated static let posponerMinutos = 10

    /// Si el sistema deja ensenar notificaciones.
    public enum Permiso: Equatable, Sendable {
        /// Fuera de una `.app` (`swift run`, las pruebas): no hay centro.
        case sinPaquete
        /// Aun no se ha preguntado, o se pregunto y no han contestado.
        case sinRespuesta
        case concedido
        case denegado
    }

    public typealias Respuesta = @MainActor (AccionAviso, [String: String]) -> Void

    @Published public private(set) var permiso: Permiso = .sinRespuesta
    private var preparado = false
    private var manejadores: [CategoriaAviso: Respuesta] = [:]
    /// Respuestas que llegaron antes de que nadie atendiera su categoria.
    private var guardadas: [(CategoriaAviso, AccionAviso, [String: String])] = []
    private lazy var ventana = VentanaAvisos()

    /// El centro de notificaciones, solo dentro de una `.app` (sin paquete,
    /// como en las pruebas, `UNUserNotificationCenter` se cae).
    nonisolated static var centro: UNUserNotificationCenter? {
        Bundle.main.bundleURL.pathExtension == "app" && Bundle.main.bundleIdentifier != nil
            ? UNUserNotificationCenter.current() : nil
    }

    /// **Al arrancar** (y antes de cualquier aviso; repetirlo no hace nada):
    /// el delegado, las categorias con sus botones y el permiso. El permiso
    /// se pide sin esperar: si el usuario no contesta, lo urgente sale en la
    /// app.
    public func preparar() {
        guard !preparado else { return }
        preparado = true
        guard let centro = Self.centro else {
            permiso = .sinPaquete
            return
        }
        centro.delegate = self
        centro.setNotificationCategories(Set(CategoriaAviso.allCases.map(Self.categoriaDelSistema)))
        centro.getNotificationSettings { ajustes in
            let estado = ajustes.authorizationStatus
            Task { @MainActor in
                let c = CentroAvisos.compartido
                switch estado {
                case .notDetermined:
                    c.permiso = .sinRespuesta
                    c.pedirPermiso()
                case .denied:
                    c.permiso = .denegado
                default:
                    c.permiso = .concedido
                }
            }
        }
    }

    private func pedirPermiso() {
        // Al arrancar para las capturas de la CI (`-PixPinSeccion`, `-PixPinAbrir`), sin
        // preguntar: el dialogo taparia la pantalla.
        if UserDefaults.standard.string(forKey: "PixPinSeccion") != nil
            || UserDefaults.standard.string(forKey: "PixPinAbrir") != nil { return }
        Self.centro?.requestAuthorization(options: [.alert, .sound]) { concedido, _ in
            Task { @MainActor in
                CentroAvisos.compartido.permiso = concedido ? .concedido : .denegado
            }
        }
    }

    /// La categoria del sistema de una de las nuestras: sus botones, en
    /// su orden.
    nonisolated static func categoriaDelSistema(_ c: CategoriaAviso) -> UNNotificationCategory {
        let acciones = c.acciones.map { a in
            UNNotificationAction(identifier: a.rawValue, title: a.rotulo,
                                 options: a == .abrir || a == .galeria ? [.foreground] : [])
        }
        return UNNotificationCategory(identifier: c.rawValue, actions: acciones, intentIdentifiers: [])
    }

    /// **Pone una notificacion del sistema** (a su hora o ya). Con el mismo
    /// `id`, la cambia. Devuelve si el sistema la va a ensenar: si no
    /// (sin permiso, sin paquete), quien avisa lo dice en la app.
    @discardableResult
    public func poner(_ a: Aviso) -> Bool {
        preparar()
        guard let centro = Self.centro, permiso != .denegado else { return false }
        let contenido = UNMutableNotificationContent()
        contenido.title = a.titulo
        contenido.body = a.texto
        contenido.sound = a.sonido.map { UNNotificationSound(named: UNNotificationSoundName($0)) } ?? TonoDeAviso.deNotificacion
        if a.categoria == .llamada {
            // Que se oiga aunque haya un modo de concentracion (si el
            // usuario lo deja en los ajustes de la app).
            contenido.interruptionLevel = .timeSensitive
        }
        contenido.categoryIdentifier = a.categoria.rawValue
        contenido.userInfo = a.datos
        if let imagen = a.imagen,
           let adjunto = try? UNNotificationAttachment(identifier: "imagen", url: Self.copiaParaAdjuntar(imagen))
        {
            contenido.attachments = [adjunto]
        }
        let disparador: UNNotificationTrigger? = a.cuando.flatMap { cuando in
            guard cuando > Date() else { return nil }
            let partes = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute, .second], from: cuando)
            return UNCalendarNotificationTrigger(dateMatching: partes, repeats: false)
        }
        centro.add(UNNotificationRequest(identifier: a.id, content: contenido, trigger: disparador)) { _ in }
        return permiso == .concedido
    }

    /// El sistema **se lleva** el fichero adjunto a su almacen: se le da una
    /// copia, nunca la captura del usuario.
    nonisolated static func copiaParaAdjuntar(_ url: URL) -> URL {
        let copia = FileManager.default.temporaryDirectory
            .appendingPathComponent("pixpin-aviso-\(UUID().uuidString)")
            .appendingPathExtension(url.pathExtension)
        return (try? FileManager.default.copyItem(at: url, to: copia)) != nil ? copia : url
    }

    /// Quita las notificaciones pendientes con esos ids.
    public func quitar(_ ids: [String]) {
        guard !ids.isEmpty else { return }
        Self.centro?.removePendingNotificationRequests(withIdentifiers: ids)
    }

    /// **Avisa ya**: con una notificacion del sistema si hay permiso, y si
    /// no, en la ventanita de la app (el globo de Windows).
    public func avisar(_ a: Aviso) {
        var ya = a
        ya.cuando = nil
        if !poner(ya) {
            mostrarEnLaApp(ya, sonar: false)
        }
    }

    /// **En la ventanita de la app**, con los mismos botones: lo que sale
    /// siempre al sonar un recordatorio (el pin de Windows) y, sin permiso,
    /// cualquier aviso.
    public func mostrarEnLaApp(_ a: Aviso, sonar: Bool) {
        ventana.mostrar(a, sonar: sonar) { accion in
            CentroAvisos.compartido.responder(a.categoria, accion, a.datos)
        }
    }

    /// Quita un aviso de la ventanita (lo atendio otro camino).
    public func quitarDeLaApp(_ id: String) {
        ventana.quitar(id)
    }

    /// Lo que hace cada boton de una categoria. Lo que llego antes de
    /// apuntarse se entrega ahora.
    public func alResponder(_ categorias: [CategoriaAviso], _ f: @escaping Respuesta) {
        for c in categorias {
            manejadores[c] = f
        }
        let ahora = guardadas.filter { categorias.contains($0.0) }
        guardadas.removeAll { categorias.contains($0.0) }
        for (c, a, d) in ahora {
            responder(c, a, d)
        }
    }

    func responder(_ categoria: CategoriaAviso, _ accion: AccionAviso, _ datos: [String: String]) {
        guard accion != .cerrar else { return }
        if let f = manejadores[categoria] {
            f(accion, datos)
        } else {
            guardadas.append((categoria, accion, datos))
        }
    }

    /// Lo que viaja en el `userInfo`: solo cadenas (lo demas se descarta).
    nonisolated static func datos(de userInfo: [AnyHashable: Any]) -> [String: String] {
        var d: [String: String] = [:]
        for (k, v) in userInfo {
            if let k = k as? String, let v = v as? String { d[k] = v }
        }
        return d
    }

    /// Que boton se pulso: el suyo, o pulsar el aviso entero.
    nonisolated static func accion(_ identificador: String, categoria: CategoriaAviso) -> AccionAviso? {
        if identificador == UNNotificationDefaultActionIdentifier { return categoria.alPulsar }
        return AccionAviso(rawValue: identificador)
    }
}

extension CentroAvisos: UNUserNotificationCenterDelegate {
    /// Con la app delante, lo que ya suena en una ventana suya no sale
    /// otra vez como notificacion (los de las mini-apps tambien por su
    /// prefijo, por si vienen sin categoria).
    public nonisolated func userNotificationCenter(
        _: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        let peticion = notification.request
        let categoria = CategoriaAviso(rawValue: peticion.content.categoryIdentifier)
        let enLaApp = categoria?.suenaEnLaApp == true
            || peticion.identifier.hasPrefix("mini:") || peticion.identifier.hasPrefix("local:")
        completionHandler(enLaApp ? [] : [.banner, .list, .sound])
    }

    public nonisolated func userNotificationCenter(
        _: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        let contenido = response.notification.request.content
        let datos = CentroAvisos.datos(de: contenido.userInfo)
        let accionId = response.actionIdentifier
        if let categoria = CategoriaAviso(rawValue: contenido.categoryIdentifier),
           let accion = CentroAvisos.accion(accionId, categoria: categoria)
        {
            Task { @MainActor in
                CentroAvisos.compartido.responder(categoria, accion, datos)
            }
        }
        completionHandler()
    }
}

// MARK: - La ventanita de la app

/// Un aviso en la ventanita, con lo que hacen sus botones.
struct AvisoEnLaApp: Identifiable {
    let aviso: Aviso
    let responder: (AccionAviso) -> Void
    var id: String { aviso.id }
}

@MainActor
final class ModeloVentanaAvisos: ObservableObject {
    @Published var avisos: [AvisoEnLaApp] = []
    /// Desde cual se ensenan (pasar con «+N», Windows e9a2a654).
    @Published var desde = 0

    /// Cuantas tarjetas caben a la vez; las demas, en «+N».
    static let caben = 4

    /// Las que se ven: las mas nuevas arriba, a partir de `desde`.
    var visibles: [AvisoEnLaApp] {
        let nuevas = Array(avisos.reversed())
        guard desde < nuevas.count else { return Array(nuevas.prefix(Self.caben)) }
        return Array(nuevas[desde...].prefix(Self.caben))
    }

    /// Las que no se ven.
    var escondidas: Int { max(0, avisos.count - visibles.count) }

    /// «+N»: pasa a las que no se ven; tras las ultimas, vuelve a las nuevas.
    func verMas() {
        desde += Self.caben
        if desde >= avisos.count { desde = 0 }
    }
}

/// **Como late el borde** de una tarjeta que pide atencion
/// (`pindesk_frase::avisos::atencion`): `pulsos` latidos por vuelta, mas
/// largos y con menos pausa cuanto mas fuerza, hasta un tope.
struct AtencionDeTarjeta: Equatable {
    let pulsos: Int
    let pulsoMs: Int
    let huecoMs: Int
    let pausaMs: Int
    let topeMs: Int

    init(intensidad: Int) {
        let k = min(max(intensidad, 1), 4)
        pulsos = k
        pulsoMs = 160 + 90 * k
        huecoMs = 140
        pausaMs = 1600 - 200 * k
        topeMs = 15_000 * k
    }

    /// Lo encendido del borde (0 a 1) a los `t` ms de salir.
    func brillo(_ t: Int) -> Double {
        guard t >= 0, t < topeMs else { return 0 }
        let vuelta = max(1, pulsos * (pulsoMs + huecoMs) + pausaMs)
        let en = t % vuelta
        let paso = pulsoMs + huecoMs
        let i = en / max(1, paso)
        guard i < pulsos else { return 0 }
        let dentro = en - i * paso
        guard dentro < pulsoMs else { return 0 }
        return sin(Double.pi * Double(dentro) / Double(pulsoMs))
    }
}

/// La capa de los avisos: una `UIWindow` encima de la escena activa, que
/// solo recoge los toques de sus tarjetas. Cada aviso se queda hasta que se
/// pulsa uno de sus botones o la x.
@MainActor
final class VentanaAvisos {
    private let modelo = ModeloVentanaAvisos()
    private var ventana: UIWindow?

    func mostrar(_ a: Aviso, sonar: Bool, responder: @escaping (AccionAviso) -> Void) {
        modelo.avisos.removeAll { $0.id == a.id }
        modelo.desde = 0
        modelo.avisos.append(AvisoEnLaApp(aviso: a, responder: { [weak self] accion in
            self?.quitar(a.id)
            responder(accion)
        }))
        if ventana == nil { ventana = crearVentana() }
        ventana?.isHidden = false
        if sonar {
            TonoDeAviso.elegido.sonar()
        }
    }

    func quitar(_ id: String) {
        modelo.avisos.removeAll { $0.id == id }
        if modelo.avisos.isEmpty { ventana?.isHidden = true }
    }

    private func crearVentana() -> UIWindow? {
        let escenas = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        guard let escena = escenas.first(where: { $0.activationState == .foregroundActive }) ?? escenas.first else {
            return nil
        }
        let v = VentanaQueDejaPasar(windowScene: escena)
        v.windowLevel = UIWindow.Level(rawValue: UIWindow.Level.alert.rawValue + 1)
        v.poner(VistaAvisos(modelo: modelo))
        v.isHidden = false
        return v
    }
}

struct VistaAvisos: View {
    @ObservedObject var modelo: ModeloVentanaAvisos

    var body: some View {
        VStack(spacing: 8) {
            ForEach(modelo.visibles) { a in
                TarjetaAviso(a: a)
                    .seQuedaLosToques()
                    .transition(.move(edge: .top).combined(with: .opacity))
            }
            if modelo.escondidas > 0 {
                Button { modelo.verMas() } label: {
                    HStack {
                        Text("+\(modelo.escondidas)").font(.headline)
                        Text(Lengua.t("aviso-ver-mas")).font(.subheadline)
                        Spacer(minLength: 0)
                    }
                    .padding(10)
                    .cristal(RoundedRectangle(cornerRadius: 14))
                }
                .buttonStyle(.plain)
                .seQuedaLosToques()
            }
            Spacer(minLength: 0)
        }
        .frame(maxWidth: 360)
        .padding(.top, 12)
        .padding(.trailing, 16)
        // En el movil (375 de ancho) que no toque el borde izquierdo.
        .padding(.leading, 12)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
        .animation(.easeOut(duration: 0.2), value: modelo.avisos.map(\.id))
    }
}

struct TarjetaAviso: View {
    let a: AvisoEnLaApp
    /// Cuando salio (el latido del borde cuenta desde ahi).
    @State private var salio = Date()
    @Environment(\.colorScheme) private var esquema

    /// **El aspecto propio de la tarjeta de una tarea** (Windows
    /// `tarjeta_de_aviso.rs`): su degradado por el tema o rojo si urgente,
    /// para que no se funda con lo de debajo. `nil` en los demas avisos.
    private var estilo: EstiloDeAviso? {
        guard a.aviso.categoria == .recordatorioTarea else { return nil }
        return estiloDeAviso(crudo: a.aviso.texto, lista: a.aviso.datos[AvisosRecordatorio.claveLista] ?? "",
                             oscuro: esquema == .dark)
    }

    private var tinta: Color {
        guard let estilo else { return .primary }
        return Color(argb: estilo.tinta)
    }

    private var borde: Color {
        guard let estilo else { return Color(uiColor: .separator) }
        return Color(argb: estilo.borde)
    }

    /// La fuerza con que pide atencion; `nil`, quieta.
    private var atencion: AtencionDeTarjeta? {
        a.aviso.datos[AvisosRecordatorio.claveIntensidad].flatMap(Int.init).map { AtencionDeTarjeta(intensidad: $0) }
    }

    private var icono: String {
        switch a.aviso.categoria {
        case .recordatorio: "alarm.fill"
        case .recordatorioTarea: "checklist"
        case .captura, .capturas: "trash"
        case .mini: "bell.fill"
        case .llamada: "phone.fill"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top, spacing: 10) {
                if let imagen = a.aviso.imagen, let foto = UIImage(contentsOfFile: imagen.path) {
                    Image(uiImage: foto).resizable().scaledToFill()
                        .frame(width: 44, height: 44).clipShape(RoundedRectangle(cornerRadius: 6))
                } else {
                    Image(systemName: icono).font(.title2).foregroundStyle(estilo == nil ? Color.orange : Color.white)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(a.aviso.titulo).font(.headline)
                    if let estilo {
                        // El texto entero, con la letra por lo largo; si no
                        // cabe, se desplaza.
                        ScrollView {
                            Text(a.aviso.texto).font(.system(size: CGFloat(min(estilo.letra, 19)), weight: .semibold))
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .frame(maxHeight: 160).fixedSize(horizontal: false, vertical: true)
                    } else {
                        Text(a.aviso.texto).font(.subheadline).lineLimit(4)
                    }
                }
                Spacer(minLength: 0)
                Button { a.responder(.cerrar) } label: {
                    Image(systemName: "xmark").font(.caption.bold())
                        .frame(width: 28, height: 28)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .foregroundStyle(.secondary)
                .accessibilityLabel(Lengua.t("pin-cerrar"))
            }
            if !a.aviso.categoria.acciones.isEmpty {
                HStack {
                    Spacer()
                    ForEach(a.aviso.categoria.acciones, id: \.self) { accion in
                        Button(accion.rotulo) { a.responder(accion) }
                            .buttonStyle(.bordered)
                    }
                }
            }
        }
        .padding(12)
        .foregroundStyle(tinta)
        .shadow(color: estilo == nil ? .clear : .black.opacity(0.35), radius: 1, y: 1)
        .background {
            if let estilo {
                FondoDeTarjeta(estilo: estilo)
            } else {
                RoundedRectangle(cornerRadius: 14).fill(.regularMaterial)
            }
        }
        .overlay(RoundedRectangle(cornerRadius: 14)
            .strokeBorder(borde))
        .overlay {
            if let atencion {
                TimelineView(.animation(minimumInterval: 1.0 / 30, paused: false)) { ctx in
                    let t = Int(ctx.date.timeIntervalSince(salio) * 1000)
                    RoundedRectangle(cornerRadius: 14)
                        .strokeBorder(Color.orange.opacity(atencion.brillo(t)), lineWidth: 3)
                }
                .allowsHitTesting(false)
            }
        }
    }
}

/// El fondo de la tarjeta de una tarea: el degradado y, encima, los emojis
/// de su tema en rejilla y con poca opacidad.
private struct FondoDeTarjeta: View {
    let estilo: EstiloDeAviso
    private static let paso: CGFloat = 34

    private func emoji(fila f: Int, columna c: Int) -> some View {
        let par = f % 2 == 0
        let e: String = estilo.emojis.isEmpty ? "" : estilo.emojis[(f + c) % estilo.emojis.count]
        let x: CGFloat = CGFloat(c) * Self.paso + (par ? Self.paso / 2 : 0) + 6
        let y: CGFloat = CGFloat(f) * Self.paso + Self.paso / 2
        return Text(e).font(.system(size: 18)).rotationEffect(.degrees(par ? -12 : 10)).position(x: x, y: y)
    }

    var body: some View {
        RoundedRectangle(cornerRadius: 14)
            .fill(LinearGradient(colors: estilo.degradado.map { Color(argb: $0) },
                                 startPoint: .topLeading, endPoint: .bottomTrailing))
            .overlay {
                GeometryReader { g in
                    let columnas = max(1, Int(g.size.width / Self.paso) + 1)
                    let filas = max(1, Int(g.size.height / Self.paso) + 1)
                    ForEach(0 ..< filas * columnas, id: \.self) { i in emoji(fila: i / columnas, columna: i % columnas) }
                }
                .opacity(Double(estilo.opacidadDeEmojis))
                .clipShape(RoundedRectangle(cornerRadius: 14))
                .allowsHitTesting(false)
            }
    }
}

extension Color {
    /// Un color `0xAARRGGBB` del nucleo.
    init(argb c: UInt32) {
        self.init(.sRGB, red: Double((c >> 16) & 0xFF) / 255, green: Double((c >> 8) & 0xFF) / 255,
                  blue: Double(c & 0xFF) / 255, opacity: Double((c >> 24) & 0xFF) / 255)
    }
}
