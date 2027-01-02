// **El agente en todas las pantallas** (Windows a5204aeb, Android f0629e03 y
// a27c0c5a; Mac ed3ec1d): una barra siempre encima, abajo a la izquierda,
// que maneja PinDesk escribiendole o hablandole. En el iPad y el iPhone va
// en una ventana propia encima de todo (tambien de los visores) que deja
// pasar los toques fuera de la barra; se abre con ✨ en la cabecera de la
// pantalla principal o con ⌘⇧Espacio. Se escribe e Intro, o se pulsa el
// microfono para hablar; ✕ (o Esc) la calla y la cierra.
//
// Lo que se pide lo hace el asistente de siempre: va al chat «Asistente» como
// un mensaje mas (`AsistenteEnElChat`), con el motor de Ajustes y sus
// herramientas, que ya abren ventanas y chats, crean tareas y notas y dibujan;
// lo que borra pregunta en su burbuja. Su respuesta sale en la barra y, con
// «Contestar en voz alta», se dice con la voz del sistema; hablarle (pulsar
// el microfono) la calla.

import AVFoundation
import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class AgenteGlobal: ObservableObject {
    static let compartido = AgenteGlobal()

    @Published var texto = ""
    @Published private(set) var estado: String = ""
    @Published private(set) var respuesta = ""
    @Published private(set) var trabajando = false
    /// **La zona marcada** («Marcar zona», Windows a6992fea): va con el
    /// pedido siguiente y ya no queda marcada.
    @Published private(set) var zona: ZonaMarcada?
    let dictado = DictadoAsistente()
    private let voz = VozQueHabla()
    private var ventana: UIWindow?
    @Published var abierta = false

    /// Contestar en voz alta (Ajustes › Asistente › Agente en todas las
    /// pantallas; aqui, lo recordado en este aparato).
    var enVozAlta: Bool {
        get { UserDefaults.standard.object(forKey: "agenteEnVozAlta") as? Bool ?? true }
        set { UserDefaults.standard.set(newValue, forKey: "agenteEnVozAlta") }
    }

    /// **Abre la barra** (o la trae delante), en una ventana propia encima
    /// de todo que solo se queda los toques de la barra.
    func abrir() {
        guard Disponible.puede(Disponible.asistente) else {
            return Disponible.ofrecerPro(Disponible.asistente)
        }
        if ventana == nil {
            guard let escena = ArribaUIKit.escena() else { return }
            let v = VentanaQueDejaPasar(windowScene: escena)
            v.windowLevel = UIWindow.Level(rawValue: UIWindow.Level.alert.rawValue + 1)
            v.poner(VistaAgenteGlobal(a: self))
            ventana = v
        }
        estado = Lengua.t("agente-invitacion")
        ponerTono()
        ventana?.isHidden = false
        ventana?.makeKeyAndVisible()
        abierta = true
    }

    /// Lo pidio parar (Esc): el agente lo mira entre paso y paso.
    nonisolated(unsafe) var pararPedido = false

    /// **Esc** (Windows 210756c8, Mac 9132708): primero para la respuesta
    /// (calla y cancela lo que estuviera haciendo); si no hacia nada, cierra.
    func escape() {
        if voz.isSpeaking || trabajando {
            voz.stopSpeaking(at: .immediate)
            if trabajando { pararPedido = true }
            estado = Lengua.t("agente-invitacion")
            return
        }
        cerrar()
    }

    /// ✕: calla, corta lo que hacia y se va.
    func cerrar() {
        if trabajando { pararPedido = true }
        voz.stopSpeaking(at: .immediate)
        dictado.parar()
        ventana?.isHidden = true
        abierta = false
        // El teclado vuelve a la ventana de la app.
        ArribaUIKit.escena()?.windows.first { !($0 is VentanaQueDejaPasar) && !$0.isHidden }?.makeKey()
    }

    /// El microfono: empezar o acabar de hablar. Hablarle la calla.
    func microfono() {
        voz.stopSpeaking(at: .immediate)
        if dictado.escuchando {
            dictado.parar()
            return
        }
        estado = Lengua.t("agente-escucho")
        Task {
            // Lo hablado va detras de lo escrito, sin borrarlo (agente
            // paciente, Windows 73924578).
            await dictado.empezar(caja: texto, alTexto: { [weak self] t in self?.texto = t },
                                  alAcabar: { [weak self] t in
                                      guard let self else { return }
                                      self.texto = t
                                      if t.isEmpty {
                                          self.estado = Lengua.t("agente-no-entendi")
                                      } else {
                                          self.enviar()
                                      }
                                  })
            if let a = dictado.aviso { estado = a }
        }
    }

    /// **Lo pedido, al agente** (Windows 0.23.1, `pindesk_agente`): lo comun
    /// al instante y sin modelo («abre el PDF Presupuesto», «crea una tarea
    /// mañana a las 9»), los nombres sin erratas y lo demas con el modelo de
    /// Ajustes, pocas acciones por vuelta. Lo que borra pregunta aqui. La
    /// respuesta sale en la barra y, con «Contestar en voz alta», se dice.
    func enviar() {
        let pedido = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !pedido.isEmpty, !trabajando else { return }
        // «Marca una zona», como el boton.
        if agentePideMarcarZona(pedido: pedido) {
            texto = ""
            return marcarZona()
        }
        guard let almacen = HacerPedidos.compartidos.almacenDeLaApp else {
            estado = Lengua.t("agente-sin-asistente")
            return
        }
        trabajando = true
        pararPedido = false
        frases = FrasesParaDecir()
        if enVozAlta { HablaDePokka.compartida.precargar() }
        estado = Lengua.t("agente-pensando")
        respuesta = ""
        texto = ""
        let nucleo = almacen.nucleo
        let agente = elAgente(nucleo)
        let (ajustes, desfase) = Self.ajustesDelTurno(nucleo)
        let barra = BarraDelAgente(agente: self)
        let laZona = zona
        zona = nil
        Task {
            let f = await Task.detached(priority: .userInitiated) {
                if let laZona {
                    return agente.pedirConZona(pedido: pedido, ajustes: ajustes, desfaseMs: desfase,
                                               pildora: barra, zona: laZona)
                }
                return agente.pedir(pedido: pedido, ajustes: ajustes, desfaseMs: desfase, pildora: barra)
            }.value
            trabajando = false
            let parado = pararPedido
            pararPedido = false
            respuesta = f.texto
            estado = Lengua.t("agente-invitacion")
            if enVozAlta, !f.texto.isEmpty, !parado {
                // Lo que se dijo mientras escribia ya va dicho.
                let ultima = frases.acabar()
                decir(frases.hubo ? ultima : f.texto)
            }
        }
    }

    /// El agente, el mismo escribiendole que hablandole: recuerda lo anterior.
    private func elAgente(_ nucleo: Nucleo) -> AgenteMac {
        if let agente { return agente }
        let manos = ManosDelAsistente(nucleo: nucleo, corte: CorteIa.nuevo()) { pregunta, responder in
            AgenteGlobal.preguntar(pregunta, responder: responder)
        }
        let a = nucleo.agenteMac(app: manos, textos: Lengua.catalogo)
        agente = a
        return a
    }

    private static func ajustesDelTurno(_ nucleo: Nucleo) -> (AjustesIa, Int64) {
        let a = try? nucleo.ajustes()
        return (AjustesIa(motor: a?.asistenteMotor ?? "", pensar: a?.asistentePensar,
                          documentosALaNube: a?.asistenteDocumentosALaNube ?? ""),
                Int64(TimeZone.current.secondsFromGMT()) * 1000)
    }

    // MARK: Conversar

    /// **Conversar de viva voz** por encima de cualquier pantalla
    /// (`ConversacionEnVivo`), con su barra abajo (`BarraDeCharla`). Lo hablado
    /// queda en `chat` (sin el, en el del Asistente).
    func conversar(chat: String? = nil, deMuestra: Bool = false, plegada: Bool = false) {
        // El teclado, fuera.
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        abrir()
        guard abierta else { return }
        voz.stopSpeaking(at: .immediate)
        dictado.parar()
        if deMuestra { ConversacionEnVivo.compartida.ensenar(plegada: plegada) } else { ConversacionEnVivo.compartida.empezar(chat: chat) }
    }

    func acabarDeConversar() {
        ConversacionEnVivo.compartida.terminar()
        cerrar()
    }

    /// Lo dicho en la charla; `alPaso`, lo que va contestando.
    func pedirHablando(_ pedido: String, corte: CorteDeCharla, alPaso: @escaping @MainActor (String) -> Void,
                       alMirar: @escaping @MainActor () -> Void,
                       alSenalar: @escaping @MainActor (UInt32, SenalDelAgente) -> Void) async -> FinalDelAgente? {
        guard let almacen = HacerPedidos.compartidos.almacenDeLaApp else { return nil }
        let (ajustes, desfase) = Self.ajustesDelTurno(almacen.nucleo)
        let barra = BarraDelAgente(agente: self, corte: corte, alPaso: alPaso, alMirar: alMirar, alSenalar: alSenalar)
        // Lo marcado en la pantalla va con esta pregunta.
        let laZona = zona
        zona = nil
        // Un turno cortado acaba antes de empezar el siguiente: el agente es
        // uno. Pero si se quedo esperando a la red, no se le espera: otro.
        if let anterior = ultimoTurno, !(await Self.acaba(anterior, en: 2.5)) {
            self.agente = nil
            ultimoTurno = nil
        }
        let agente = elAgente(almacen.nucleo)
        guard !corte.parado else { return nil }
        let t = Task.detached(priority: .userInitiated) { () -> FinalDelAgente in
            return agente.pedirHablando(pedido: pedido, ajustes: ajustes, desfaseMs: desfase, pildora: barra, zona: laZona)
        }
        ultimoTurno = t
        return await t.value
    }

    /// **Como empieza**: lo saluda por su nombre y recuerda por donde iban.
    func saludar() async -> String {
        guard let almacen = HacerPedidos.compartidos.almacenDeLaApp else { return "" }
        let agente = elAgente(almacen.nucleo)
        let (ajustes, desfase) = Self.ajustesDelTurno(almacen.nucleo)
        let barra = BarraDelAgente(agente: self)
        return await Task.detached(priority: .userInitiated) { agente.saludar(ajustes: ajustes, desfaseMs: desfase, pildora: barra) }.value
    }

    /// Al acabar la charla, lo que importa a su memoria.
    func despedirse() {
        guard let almacen = HacerPedidos.compartidos.almacenDeLaApp, let agente else { return }
        let (ajustes, desfase) = Self.ajustesDelTurno(almacen.nucleo)
        Task.detached(priority: .utility) { agente.despedirse(ajustes: ajustes, desfaseMs: desfase) }
    }

    /// Como se llama el agente, para su puntero.
    func ponerNombre() {
        if let n = HacerPedidos.compartidos.almacenDeLaApp?.nucleo { PunteroDelAgente.compartido.ponerNombre(n.nombreDelAgente()) }
    }

    private var ultimoTurno: Task<FinalDelAgente, Never>?

    /// Si `t` acaba en `s` segundos.
    private static func acaba(_ t: Task<FinalDelAgente, Never>, en s: Double) async -> Bool {
        let hecho = CorteDeCharla()
        Task { _ = await t.value; hecho.parado = true }
        let hasta = Date().addingTimeInterval(s)
        while !hecho.parado, Date() < hasta { try? await Task.sleep(for: .milliseconds(20)) }
        return hecho.parado
    }

    /// **El tono de la barra, el de lo que hay debajo**: el de la app, o de
    /// noche si el visor abierto va de noche.
    func ponerTono() {
        let oscuro = Navegacion.compartida.visor.flatMap { VistaDelVisor.tono($0, noche: ModoNoche.compartido.activo) } == .dark
        ventana?.overrideUserInterfaceStyle = oscuro ? .dark : Tema.guardado().estilo
    }

    /// Deja la conexion abierta y las instrucciones leidas, para que la primera
    /// respuesta de la charla no tarde mas que las demas.
    func calentar() {
        guard let almacen = HacerPedidos.compartidos.almacenDeLaApp else { return }
        let agente = elAgente(almacen.nucleo)
        let (ajustes, _) = Self.ajustesDelTurno(almacen.nucleo)
        let barra = BarraDelAgente(agente: self)
        Task.detached(priority: .userInitiated) { agente.calentar(ajustes: ajustes, pildora: barra) }
    }

    /// **El boton «Marcar zona»**: sin zona, la pide; con ella, la quita.
    func tocarZona() {
        if zona != nil {
            zona = nil
            estado = Lengua.t("agente-invitacion")
        } else {
            marcarZona()
        }
    }

    /// **Pide la zona**: la app tal como se ve, quieta, y se marca encima
    /// (iOS no deja mirar fuera de ella); elegida, vuelve la barra con «Zona
    /// marcada: pregunta por ella».
    func marcarZona() {
        ventana?.isHidden = true
        abierta = false
        ArribaUIKit.escena()?.windows.first { !($0 is VentanaQueDejaPasar) && !$0.isHidden }?.makeKey()
        let hojas = ManejarLaApp.hojasALaVista()
        PunteroDelAgente.compartido.quitar()
        PunteroDelAgente.compartido.alMirar()
        guard let foto = CapturadorIPad.compartido.fotoDeLaApp() else {
            abrir()
            estado = "⚠ " + Lengua.t("agente-zona-no-se-pudo")
            return
        }
        MarcarZonaIPad.pedir(sobre: foto) { [weak self] recorte in
            guard let self else { return }
            self.abrir()
            guard let (recorte, sitio) = recorte else { return }
            let trozo = ManejarLaApp.trozo(sitio, de: foto.size)
            Task {
                let leido = await Task.detached(priority: .userInitiated) { ManosDelAsistente.ocr(recorte) }.value
                guard let jpeg = MarcarZonaIPad.jpeg(recorte) else {
                    self.estado = "⚠ " + Lengua.t("agente-zona-no-se-pudo")
                    return
                }
                self.zona = ZonaMarcada(jpeg: jpeg.datos, ancho: jpeg.ancho, alto: jpeg.alto, leido: leido, trozo: trozo, hojas: hojas)
                self.estado = Lengua.t("agente-zona-marcada")
            }
        }
    }

    /// El agente (recuerda lo encontrado y lo hablado entre pedidos).
    private var agente: AgenteMac?

    /// «¿Borro el chat Prueba?» con «Sí» y «No», encima de la barra (en el
    /// Mac un `NSAlert` que espera; aqui nada espera en el principal:
    /// contesta llamando a `responder`).
    static func preguntar(_ pregunta: String, responder: @escaping @MainActor (Bool) -> Void) {
        CuadrosIPad.confirmar(pregunta, peligro: true, responder: responder)
    }

    /// Lo que va escribiendo el modelo, en la barra.
    func paso(_ t: String) {
        let t = MarcasDelAgente.sin(t)
        respuesta += t
        if enVozAlta, !pararPedido { frases.dar(t).forEach(decir) }
    }

    /// Lo que va escribiendo, a frases que decir.
    private var frases = FrasesParaDecir()

    private func decir(_ t: String) {
        let limpia = FrasesParaDecir.limpia(t)
        guard !limpia.isEmpty else { return }
        estado = Lengua.t("agente-hablando")
        let u = AVSpeechUtterance(string: limpia)
        u.voice = VozAlta.voz(para: Lengua.locale.identifier, preferida: nil)
        voz.speak(u)
    }
}

/// **La barra, vista por el agente** (`PildoraMac`): pregunta en el
/// principal y espera; lo que escribe el modelo va a la barra.
final class BarraDelAgente: PildoraMac, @unchecked Sendable {
    private weak var agente: AgenteGlobal?
    /// Hablando: su corte y a donde va lo que contesta.
    private let corte: CorteDeCharla?
    private let alPaso: (@MainActor (String) -> Void)?
    private let alMirar: (@MainActor () -> Void)?
    private let alSenalar: (@MainActor (UInt32, SenalDelAgente) -> Void)?
    init(agente: AgenteGlobal, corte: CorteDeCharla? = nil, alPaso: (@MainActor (String) -> Void)? = nil,
         alMirar: (@MainActor () -> Void)? = nil, alSenalar: (@MainActor (UInt32, SenalDelAgente) -> Void)? = nil) {
        self.agente = agente
        self.corte = corte
        self.alPaso = alPaso
        self.alMirar = alMirar
        self.alSenalar = alSenalar
    }

    func senalar(marca: UInt32, senal: SenalDelAgente) {
        guard let alSenalar else { return }
        DispatchQueue.main.async { MainActor.assumeIsolated { alSenalar(marca, senal) } }
    }

    /// La pantalla, el documento y su pagina.
    func donde() -> SitioDelUsuario {
        func mirar() -> SitioDelUsuario {
            MainActor.assumeIsolated { ManejarLaApp.donde(HacerPedidos.compartidos.almacenDeLaApp) }
        }
        return Thread.isMainThread ? mirar() : DispatchQueue.main.sync(execute: mirar)
    }

    func mirando() {
        guard let alMirar else { return }
        DispatchQueue.main.async { MainActor.assumeIsolated { alMirar() } }
    }

    /// La app como se ve ahora, sin la barra.
    func mirar() -> FotoDeLaApp? {
        if Thread.isMainThread { return nil }
        return DispatchQueue.main.sync {
            MainActor.assumeIsolated { CapturadorIPad.compartido.loQueSeVe() }
        }
    }

    /// El agente trabaja fuera del principal (`Task.detached`): aqui se
    /// espera la respuesta del cuadro. En el principal no se puede esperar,
    /// asi que alli es «No».
    func confirmar(pregunta: String) -> Bool {
        if Thread.isMainThread { return false }
        let listo = DispatchSemaphore(value: 0)
        let caja = CajaDeRespuesta()
        DispatchQueue.main.async {
            MainActor.assumeIsolated {
                AgenteGlobal.preguntar(pregunta) { si in
                    caja.si = si
                    listo.signal()
                }
            }
        }
        // Si se corta el turno, no se queda esperando la respuesta para siempre.
        while listo.wait(timeout: .now() + 0.2) == .timedOut {
            guard parado() else { continue }
            DispatchQueue.main.async { MainActor.assumeIsolated { CuadrosIPad.quitarPregunta() } }
            return false
        }
        return caja.si
    }

    func paso(texto: String) {
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated {
                if let f = self?.alPaso { f(texto) } else { self?.agente?.paso(texto) }
            }
        }
    }

    /// Esc o cerrar la barra: el turno se corta en el siguiente paso.
    func parado() -> Bool { corte?.parado ?? agente?.pararPedido ?? false }
}

struct VistaAgenteGlobal: View {
    @ObservedObject var a: AgenteGlobal
    @ObservedObject private var dictado: DictadoAsistente
    @ObservedObject private var charla = ConversacionEnVivo.compartida
    @ObservedObject private var nav = Navegacion.compartida
    @ObservedObject private var noche = ModoNoche.compartido

    init(a: AgenteGlobal) {
        self.a = a
        _dictado = ObservedObject(wrappedValue: a.dictado)
    }

    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        ZStack {
            PunteroEnPantalla()
            if charla.enMarcha {
                VStack(alignment: .trailing, spacing: 0) {
                    Spacer(minLength: 0)
                    if charla.plegada {
                        PlegadaConMensaje(c: charla, a: a)
                            .transition(.opacity)
                    } else {
                        BarraDeCharla(c: charla, a: a, cerrar: a.acabarDeConversar)
                            .seQuedaLosToques()
                            .transition(.move(edge: .bottom).combined(with: .opacity))
                    }
                }
                .frame(maxWidth: .infinity, alignment: .trailing)
            } else {
                flotante
            }
        }
        .onChange(of: nav.visor?.id) { _, _ in a.ponerTono() }
        .onChange(of: noche.activo) { _, _ in a.ponerTono() }
        .onChange(of: charla.enMarcha) { _, si in if !si, a.abierta { a.cerrar() } }
    }

    private var flotante: some View {
        VStack {
            Spacer()
            HStack {
                barra
                    .frame(maxWidth: clase == .compact ? .infinity : 560)
                    .seQuedaLosToques()
                Spacer(minLength: 0)
            }
        }
        .padding(.horizontal, clase == .compact ? 10 : 24)
        .padding(.bottom, 24)
    }

    private var barra: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                Image(systemName: "sparkles").font(.title2).foregroundStyle(.tint)
                TextField(Lengua.t("agente-invitacion"), text: $a.texto)
                    .textFieldStyle(.plain).font(.system(size: 17))
                    .submitLabel(.send)
                    .onSubmit { a.enviar() }
                    .disabled(a.trabajando)
                // «Marcar zona»: marcada, en el color de la app (tocarla la quita).
                Button { a.tocarZona() } label: {
                    Image(systemName: "viewfinder")
                        .font(.title2).foregroundStyle(a.zona == nil ? Color.secondary : Color.accentColor)
                }
                .buttonStyle(.plain)
                .disabled(a.trabajando)
                .accessibilityLabel(a.zona == nil ? "Marcar zona" : Lengua.t("agente-zona-marcada"))
                Button { a.microfono() } label: {
                    Image(systemName: dictado.escuchando ? "mic.fill" : "mic")
                        .font(.title2).foregroundStyle(dictado.escuchando ? Color.red : Color.accentColor)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Lengua.t("agente-ayuda"))
                Button { a.conversar() } label: {
                    Image(systemName: "waveform").font(.title2).foregroundStyle(Color.accentColor)
                }
                .buttonStyle(.plain)
                .disabled(a.trabajando)
                .accessibilityLabel("Conversar")
                Button { a.cerrar() } label: {
                    Image(systemName: "xmark.circle.fill").font(.title2).foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
                // Esc con teclado: primero para la respuesta; si no hacia
                // nada, cierra (Windows 210756c8).
                Button { a.escape() } label: { EmptyView() }
                    .keyboardShortcut(.escape, modifiers: [])
                    .frame(width: 0, height: 0)
                    .opacity(0)
                    .accessibilityHidden(true)
            }
            Text(a.trabajando ? Lengua.t("agente-pensando") : a.estado)
                .font(.caption).foregroundStyle(.secondary)
            if !a.respuesta.isEmpty {
                ScrollView {
                    Text(a.respuesta).font(.callout).frame(maxWidth: .infinity, alignment: .leading)
                        .textSelection(.enabled)
                }
                .frame(maxHeight: 120)
            }
        }
        .padding(14)
        .cristal(RoundedRectangle(cornerRadius: 26))
        .overlay(RoundedRectangle(cornerRadius: 26).strokeBorder(Color.accentColor.opacity(0.35), lineWidth: 1))
    }
}

// `VentanaQueDejaPasar` (la ventana que solo se queda los toques de lo que
// pinta) esta en `Avisos/VentanaQueDejaPasar.swift`.

/// La respuesta del cuadro, de un hilo a otro (la guarda el semaforo).
private final class CajaDeRespuesta: @unchecked Sendable {
    var si = false
}
