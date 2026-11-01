// **Lo que sabe este aparato de la grabacion de un PC del grupo** (el
// `CamaraDelPc` de Android, `sincro/CamaraDelPc.kt`, 28/29-oct-2026):
// mientras un PC del grupo graba una clase o una reunion, en la pantalla
// principal sale el boton de la camara a la izquierda del «+» (para mandarle
// fotos a la reunion), y al acabar se va.
//
// En Android lo llena la sincronizacion (pregunta `camara_remota` al PC y
// atiende su aviso). En el iPad aun no hay quien pregunte: el nucleo no
// tiene `camara_remota`. Este es el sitio donde lo dira quien lo sepa
// (`grabando(pc:titulo:)` y `acabo()`), y lo que hace el boton lo pone
// quien tenga la pantalla de la camara (`alAbrir`).

import Foundation
import SwiftUI

@MainActor
public final class CamaraDelPc: ObservableObject {
    public static let compartida = CamaraDelPc()

    /// Un PC del grupo esta grabando ahora.
    @Published public private(set) var grabando = false
    /// El nombre del PC que graba y el titulo de la grabacion (si los dijo).
    @Published public private(set) var pc: String?
    @Published public private(set) var titulo: String?

    /// Lo que hace el boton de la camara (la pantalla de mandar fotos al
    /// PC). Sin nadie que lo ponga, se avisa.
    public var alAbrir: (() -> Void)?

    public init() {}

    /// Un PC empezo (o sigue) grabando.
    public func grabando(pc: String?, titulo: String?) {
        self.pc = pc
        self.titulo = titulo
        grabando = true
    }

    /// La grabacion acabo (o el PC dejo de contestar).
    public func acabo() {
        grabando = false
        pc = nil
        titulo = nil
    }

    /// El boton de la camara.
    public func abrir() {
        if let alAbrir {
            alAbrir()
        } else {
            AvisoFlotante.compartido.mostrar("Aún no se pueden mandar fotos al PC desde aquí.",
                                             titulo: "Cámara para el PC", acabado: true)
        }
    }
}
