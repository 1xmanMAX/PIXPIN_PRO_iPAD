// Grabar una nota de voz con el microfono (la grabadora de Apple) y mandarla al
// chat abierto: un toque empieza, otro para (el `GrabadoraActivity` del
// movil y el microfono flotante de Windows).
//
// Al parar: se cierra el `.m4a` (en una carpeta temporal, nunca a medias
// dentro del proyecto), se guarda en el chat como `VOZ` y se pasa a texto en
// el aparato. Una a la vez en toda la app.
//
// Graba `AVAudioRecorder` (`MicrofonoNativo.swift`): escribe el sistema, sin
// nada en medio. Los picos son 256 enteros como mucho. Lo que se ensena del tiempo lo pinta un
// `TimelineView` solo mientras se graba.

import AVFoundation
import Foundation
import PixPinCore

@MainActor
public final class GrabadoraVoz: ObservableObject {
    public static let compartida = GrabadoraVoz()

    public enum Estado: Equatable {
        case quieta
        case grabando(chat: String, desde: Date)
        case guardando
        case transcribiendo
    }

    @Published public private(set) var estado: Estado = .quieta {
        didSet {
            guard estado != oldValue else { return }
            // En la isla y en la pantalla de bloqueo, mientras graba.
            if case let .grabando(_, desde) = estado {
                ActividadesEnVivo.poner(ActividadDePinDesk(id: ActividadesEnVivo.idDeGrabar, clase: .nota,
                                                           titulo: "Nota de voz"), .init(cuando: desde))
            } else if case .grabando = oldValue {
                ActividadesEnVivo.quitar(ActividadesEnVivo.idDeGrabar)
            }
        }
    }
    /// Una vez: la nota recien guardada (`nil` si no se guardo), antes de
    /// pasarla a texto. El microfono flotante ofrece con ella la llamada.
    public var alGuardar: (@MainActor (MensajeChat?) -> Void)?

    /// Al parar, la nota espera en la caja de su chat en vez de enviarse.
    private var espera = false
    private var microfono: MicrofonoNativo?
    private weak var almacenDeEsta: Almacen?
    private var vigia: NSObjectProtocol?

    public init() {}

    /// «Terminar» de la isla: como el boton.
    func pararDesdeFuera() async {
        guard let almacenDeEsta else { return }
        await parar(almacen: almacenDeEsta)
    }

    /// Si esta grabando en `chat`.
    public func grabando(en chat: String) -> Bool {
        if case let .grabando(c, _) = estado { return c == chat }
        return false
    }

    /// Empieza o para, segun como este.
    public func alternar(en chat: String, almacen: Almacen, espera: Bool = false) {
        switch estado {
        case .quieta:
            Task { await empezar(en: chat, almacen: almacen, espera: espera) }
        case .grabando:
            Task { await parar(almacen: almacen) }
        case .guardando, .transcribiendo:
            break
        }
    }

    /// Pide el microfono (la primera vez sale el aviso del sistema) y
    /// empieza a grabar.
    public func empezar(en chat: String, almacen: Almacen, espera: Bool = false) async {
        guard estado == .quieta else { return }
        self.espera = espera
        guard await GrabadoraVoz.permisoMicrofono() else {
            almacen.ponerError("PinDesk no tiene permiso para el micrófono (Ajustes > Privacidad y seguridad > Micrófono).")
            return
        }
        ReproductorVoz.compartido.parar()
        // iOS: la sesion de sonido para grabar (si no, el motor no tiene
        // entrada). Al acabar se vuelve a la de escuchar.
        do {
            try SesionDeGrabar.abrir()
        } catch {
            almacen.ponerError("No se pudo abrir el micrófono: \(error.localizedDescription)")
            return
        }
        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent("pixpin-voz-\(UUID().uuidString).\(FormatoVoz.extensionFichero)")
        let m: MicrofonoNativo
        do {
            m = try MicrofonoNativo(url: url)
        } catch ErrorVoz.sinMicrofono {
            GrabadoraVoz.soltarMicrofono()
            almacen.ponerError("No hay ningún micrófono.")
            return
        } catch {
            GrabadoraVoz.soltarMicrofono()
            try? FileManager.default.removeItem(at: url)
            almacen.ponerError("No se pudo grabar: \(error.localizedDescription)")
            return
        }
        do {
            try m.empezar()
            microfono = m
            almacenDeEsta = almacen
            vigilarInterrupciones()
            estado = .grabando(chat: chat, desde: Date())
        } catch {
            _ = m.terminar()
            GrabadoraVoz.soltarMicrofono()
            try? FileManager.default.removeItem(at: url)
            almacen.ponerError("No se pudo grabar: \(error.localizedDescription)")
        }
    }

    /// Una llamada o Siri paran la grabadora; al acabar se sigue.
    private func vigilarInterrupciones() {
        dejarDeVigilar()
        vigia = NotificationCenter.default.addObserver(
            forName: AVAudioSession.interruptionNotification, object: AVAudioSession.sharedInstance(), queue: .main
        ) { [weak self] aviso in
            let tipo = (aviso.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt)
                .flatMap(AVAudioSession.InterruptionType.init(rawValue:))
            guard tipo == .ended else { return }
            MainActor.assumeIsolated {
                try? AVAudioSession.sharedInstance().setActive(true)
                _ = self?.microfono?.volverAArrancar()
            }
        }
    }

    private func dejarDeVigilar() {
        if let vigia { NotificationCenter.default.removeObserver(vigia) }
        vigia = nil
    }

    /// Para, guarda la nota en su chat y la pasa a texto.
    public func parar(almacen: Almacen) async {
        guard case let .grabando(chat, _) = estado, let microfono else { return }
        self.microfono = nil
        dejarDeVigilar()
        estado = .guardando
        defer { estado = .quieta }

        // Cerrar el fichero escribe el indice del MPEG-4: fuera del principal.
        let nota = await Task.detached(priority: .userInitiated) { microfono.terminar() }.value
        GrabadoraVoz.soltarMicrofono()
        defer { try? FileManager.default.removeItem(at: nota.url) }
        let avisar = alGuardar
        alGuardar = nil
        guard nota.duracionMs >= FormatoVoz.minimoMs else {
            // Un resbalon en el boton, no una nota (`Voz.MINIMO_MS`).
            avisar?(nil)
            return
        }
        if espera, avisar == nil {
            let hora = Date().formatted(.verbatim("\(year: .defaultDigits)\(month: .twoDigits)\(day: .twoDigits)_\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased))\(minute: .twoDigits)\(second: .twoDigits)", timeZone: .current, calendar: .current))
            if PendientesDelChat.compartido.poner(nota.url, como: "voz_\(hora).\(FormatoVoz.extensionFichero)", .voz,
                                                  duracionMs: nota.duracionMs, picos: nota.picos, en: chat) { return }
        }
        let mensaje = await almacen.adjuntarVoz(nota, en: chat)
        avisar?(mensaje)
        guard let mensaje else { return }
        estado = .transcribiendo
        await almacen.transcribir(mensaje, en: chat)
    }

    /// Para sin guardar nada (al cerrar la ventana del chat, por ejemplo).
    public func cancelar() {
        guard case .grabando = estado, let microfono else { return }
        self.microfono = nil
        dejarDeVigilar()
        estado = .quieta
        let url = microfono.terminar().url
        GrabadoraVoz.soltarMicrofono()
        try? FileManager.default.removeItem(at: url)
    }

    /// Suelta el microfono: la sesion vuelve a la de escuchar (iOS).
    static func soltarMicrofono() {
        let sesion = AVAudioSession.sharedInstance()
        try? sesion.setActive(false, options: .notifyOthersOnDeactivation)
        try? sesion.setCategory(.playback, mode: .spokenAudio)
    }

    /// El permiso del microfono (el aviso del sistema solo la primera vez).
    nonisolated static func permisoMicrofono() async -> Bool {
        switch AVAudioApplication.shared.recordPermission {
        case .granted: return true
        case .undetermined: return await AVAudioApplication.requestRecordPermission()
        default: return false
        }
    }
}
