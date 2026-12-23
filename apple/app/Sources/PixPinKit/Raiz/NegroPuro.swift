// **Negro puro de noche** (el usuario, 23-dic): los fondos a #000000 en toda
// la app, documentos, planos y lienzos incluidos. En una pantalla OLED son
// pixeles apagados, y gastan menos. Se pone en Ajustes › Apariencia o, con
// el modo noche puesto, en el «⋯» de cualquier visor.

import SwiftUI
import UIKit

public enum NegroPuro {
    static let clave = "pindesk.negroPuro"
    /// Se mira al pintar, desde cualquier hilo.
    nonisolated(unsafe) static var activo = UserDefaults.standard.bool(forKey: clave)

    /// Los fondos de noche de la app que se apagan del todo.
    static let apagados: Set<UInt32> = [0x1C1C1E, 0x17212B, 0x151E27, 0x10161D]
    /// Lo que va encima (tarjetas, barras, cajas), casi negro: si no, no se
    /// distinguiria del fondo.
    static let encima: [UInt32: UInt32] = [
        0x2A2A2D: 0x121214, 0x313134: 0x1C1C1F, 0x2C2C2E: 0x161618, 0x3A3A3C: 0x2A2A2C,
        0x242F3D: 0x121416, 0x202B36: 0x121416, 0x2C3847: 0x1C1F23, 0x101921: 0x1E2226,
    ]

    /// El color de noche `h`, ya apagado si toca.
    static func deNoche(_ h: UInt32) -> UInt32 {
        guard activo else { return h }
        return apagados.contains(h) ? 0 : (encima[h] ?? h)
    }
}
