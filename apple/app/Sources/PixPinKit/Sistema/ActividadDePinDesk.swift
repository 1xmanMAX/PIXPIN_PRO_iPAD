// **Lo que se ensena en vivo** en la isla del iPhone y en la pantalla de
// bloqueo (Live Activities): lo que se esta grabando y un temporizador en
// marcha, y el recordatorio o la llamada que esta al caer. Este fichero lo compilan la app (dentro de PixPinKit) y la
// extension de los widgets, que es quien lo pinta (`xcode/project.yml`): el
// sistema los empareja por el nombre del tipo.
//
// Solo se ponen al dia desde este aparato, sin avisos por internet: vale
// igual instalada con un Apple ID gratis.

import ActivityKit
import Foundation

public struct ActividadDePinDesk: ActivityAttributes, Hashable {
    public enum Clase: String, Codable, Hashable, Sendable { case clase, nota, temporizador, aviso }

    public struct ContentState: Codable, Hashable, Sendable {
        /// Desde cuando cuenta (corrido con las pausas) o hasta cuando.
        public var cuando: Date
        /// En pausa, lo llevado en segundos.
        public var pausa: Double?

        public init(cuando: Date, pausa: Double? = nil) {
            self.cuando = cuando
            self.pausa = pausa
        }
    }

    public var id: String
    public var clase: Clase
    public var titulo: String
    /// De un aviso: si suena como una llamada y como marcarlo hecho.
    public var llamada: Bool?
    public var marcar: String?

    public init(id: String, clase: Clase, titulo: String, llamada: Bool? = nil, marcar: String? = nil) {
        self.llamada = llamada
        self.marcar = marcar
        self.id = id
        self.clase = clase
        self.titulo = titulo
    }
}
