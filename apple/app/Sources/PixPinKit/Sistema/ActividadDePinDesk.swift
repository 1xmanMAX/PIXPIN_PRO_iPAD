// **Lo que se ensena en vivo** en la isla del iPhone y en la pantalla de
// bloqueo (Live Activities): lo que se esta grabando y un temporizador en
// marcha, los recordatorios y las llamadas que vienen, y la letra de lo que
// suena. Este fichero lo compilan la app (dentro de PixPinKit) y la
// extension de los widgets, que es quien lo pinta (`xcode/project.yml`): el
// sistema los empareja por el nombre del tipo.
//
// Solo se ponen al dia desde este aparato, sin avisos por internet: vale
// igual instalada con un Apple ID gratis.

import ActivityKit
import Foundation

public struct ActividadDePinDesk: ActivityAttributes, Hashable {
    public enum Clase: String, Codable, Hashable, Sendable { case clase, nota, temporizador, aviso, letra }

    /// Un recordatorio o una llamada de la lista.
    public struct Proximo: Codable, Hashable, Sendable {
        public var titulo: String
        public var cuando: Date
        public var llamada: Bool
        /// Como marcarlo hecho.
        public var marcar: String?

        public init(titulo: String, cuando: Date, llamada: Bool, marcar: String?) {
            self.titulo = titulo
            self.cuando = cuando
            self.llamada = llamada
            self.marcar = marcar
        }
    }

    /// Por donde va una cancion con letra.
    public struct Letra: Codable, Hashable, Sendable {
        public var cancion, antes, ahora, luego: String
        /// Entre que momentos se canta `ahora`.
        public var desde, hasta: Date
        public var sonando: Bool

        public init(cancion: String, antes: String, ahora: String, luego: String, desde: Date, hasta: Date, sonando: Bool) {
            self.cancion = cancion
            self.antes = antes
            self.ahora = ahora
            self.luego = luego
            self.desde = desde
            self.hasta = hasta
            self.sonando = sonando
        }
    }

    public struct ContentState: Codable, Hashable, Sendable {
        /// Desde cuando cuenta (corrido con las pausas) o hasta cuando.
        public var cuando: Date
        /// En pausa, lo llevado en segundos.
        public var pausa: Double?
        /// Lo que viene, el primero el mas proximo.
        public var lista: [Proximo]?
        public var letra: Letra?

        public init(cuando: Date, pausa: Double? = nil, lista: [Proximo]? = nil, letra: Letra? = nil) {
            self.cuando = cuando
            self.pausa = pausa
            self.lista = lista
            self.letra = letra
        }
    }

    public var id: String
    public var clase: Clase
    public var titulo: String

    public init(id: String, clase: Clase, titulo: String) {
        self.id = id
        self.clase = clase
        self.titulo = titulo
    }
}
