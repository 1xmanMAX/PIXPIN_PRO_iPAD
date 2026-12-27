// **Permiso antes de mandar algo a otros** (App Store 5.1.2(i): decir a quien
// va lo de la persona, «including with third-party AI», y pedir permiso
// antes). La primera vez que algo va a salir hacia uno de estos servicios se
// pregunta, con su nombre y con lo que se le manda; la respuesta se guarda y
// se cambia en Ajustes › Privacidad.
//
// - La nube del asistente y Jev: se pregunta en `TransporteHttps`, por donde
//   pasa todo lo que el nucleo manda. Rust espera en un hilo suyo.
// - Las voces de Microsoft: `EdgeVoz`. Mientras se contesta se lee con la voz
//   del aparato.

import Foundation
import UIKit

enum PermisoDeTerceros: String, CaseIterable, Identifiable {
    case claude, deepseek, typesafe, microsoft

    var id: String { rawValue }

    /// Los que puede llegar a usar esta version.
    static var deEstaVersion: [PermisoDeTerceros] {
        allCases.filter { $0 != .microsoft || VersionDeLaApp.conVocesDeMicrosoft() }
    }

    var nombre: String {
        switch self {
        case .claude: "Claude, de Anthropic"
        case .deepseek: "DeepSeek"
        case .typesafe: "TypeSafe (Jev)"
        case .microsoft: "Las voces de Microsoft"
        }
    }

    /// Lo que se le manda, y cuando.
    var que: String {
        switch self {
        case .claude, .deepseek:
            "Lo que preguntas al asistente, lo reciente de la conversación y lo que le adjuntas o le pides leer (texto y fotos)."
        case .typesafe:
            "Los textos de cada función de Jev que enciendas: frases de una reunión, renglones de una clase o tareas. Nunca el audio."
        case .microsoft:
            "El texto que se lee en voz alta, cuando tu \(esteAparato) no tiene una voz natural de ese idioma."
        }
    }

    /// De quien es una direccion (`nil`: no es una nube que reciba lo tuyo
    /// sin que tu la hayas conectado).
    init?(servidor: String?) {
        switch servidor?.lowercased() {
        case "api.anthropic.com": self = .claude
        case "api.deepseek.com": self = .deepseek
        case "api.typesafe.ai": self = .typesafe
        default: return nil
        }
    }

    private var clave: String {
        // La de siempre: quien ya las habia encendido o apagado, sigue igual.
        self == .microsoft ? "PixPinVocesMicrosoft" : "PinDeskPermiso.\(rawValue)"
    }

    /// `nil`: todavia no se ha preguntado.
    var respuesta: Bool? {
        get { UserDefaults.standard.object(forKey: clave) as? Bool }
        nonmutating set {
            if let newValue {
                UserDefaults.standard.set(newValue, forKey: clave)
            } else {
                UserDefaults.standard.removeObject(forKey: clave)
            }
        }
    }

    // MARK: Preguntar

    @MainActor private static var preguntando: Set<PermisoDeTerceros> = []

    /// La pregunta en la pantalla. `false` sin apuntarlo si no se puede
    /// ensenar (la app detras).
    @MainActor
    func preguntar(_ hecho: @escaping (Bool) -> Void = { _ in }) {
        if let respuesta { return hecho(respuesta) }
        guard !Self.preguntando.contains(self), UIApplication.shared.applicationState == .active,
              let arriba = ArribaUIKit.controladorDeArriba(), !(arriba is UIAlertController) else { return hecho(false) }
        Self.preguntando.insert(self)
        let a = UIAlertController(title: "¿Usar \(nombre)?",
                                  message: que + "\n\nSe envía por internet a ese servicio. Puedes cambiarlo en Ajustes › Privacidad.",
                                  preferredStyle: .alert)
        func contestar(_ si: Bool) {
            Self.preguntando.remove(self)
            respuesta = si
            hecho(si)
        }
        a.addAction(UIAlertAction(title: "No", style: .cancel) { _ in contestar(false) })
        a.addAction(UIAlertAction(title: "Permitir", style: .default) { _ in contestar(true) })
        arriba.present(a, animated: true)
    }

    private static let cerrojo = NSLock()

    /// **Desde un hilo de Rust**: espera la respuesta. Devuelve por que no se
    /// manda, o `nil` si se puede. En las pruebas la red es de mentira.
    static func porQueNo(a url: URL) -> String? {
        guard VersionDeLaApp.puedeBuscar(en: url.host) else {
            return "para buscar en internet hace falta tu clave de Brave Search (Ajustes › Asistente)"
        }
        guard !Lengua.enPruebas, let quien = PermisoDeTerceros(servidor: url.host) else { return nil }
        // De una en una: dos peticiones a la vez no preguntan dos veces.
        cerrojo.lock()
        defer { cerrojo.unlock() }
        if quien.respuesta == nil, !Thread.isMainThread {
            let espera = DispatchSemaphore(value: 0)
            DispatchQueue.main.async {
                MainActor.assumeIsolated { quien.preguntar { _ in espera.signal() } }
            }
            espera.wait()
        }
        if quien.respuesta == true { return nil }
        return "no has permitido enviar nada a \(quien.nombre): se cambia en Ajustes › Privacidad"
    }
}
