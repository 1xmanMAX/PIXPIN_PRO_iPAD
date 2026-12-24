// **En el iPhone no hay Apple Pencil**: el dedo tiene que pintar en el
// lienzo y anotar en los documentos sin tener que encender antes «Dibujar
// con el dedo» (como `drawingPolicy = .anyInput` de PencilKit cuando no hay
// lapiz). Se mira el modelo del aparato (`hw.machine`, o el que imita el
// simulador) y no `UIDevice`, que es del hilo principal: asi sirve tambien
// como valor inicial de una propiedad.

import Foundation
import UIKit

enum DedoSinLapiz {
    /// Si el aparato es un iPhone (o un iPod): alli el dedo pinta siempre.
    static let esTelefono: Bool = esTelefono(modelo: modeloDelAparato())

    private static let clave = "pixpin.lapizVisto"

    /// **Si el dedo pinta de entrada** al anotar un documento: en el iPhone,
    /// siempre; en un iPad, mientras no se haya apoyado nunca un Pencil (ni
    /// el sistema pida dibujar solo con el).
    @MainActor static var pintaDeEntrada: Bool {
        esTelefono || !(UserDefaults.standard.bool(forKey: clave) || UIPencilInteraction.prefersPencilOnlyDrawing)
    }

    /// Se apoyo un Pencil. `true` la primera vez en este aparato.
    static func llegoUnLapiz() -> Bool {
        guard !UserDefaults.standard.bool(forKey: clave) else { return false }
        UserDefaults.standard.set(true, forKey: clave)
        return true
    }

    /// Si `modelo` («iPhone15,2», «iPad13,4», «arm64»...) es de un telefono.
    static func esTelefono(modelo: String) -> Bool {
        modelo.hasPrefix("iPhone") || modelo.hasPrefix("iPod")
    }

    /// El modelo: en el simulador, el que imita; en el aparato, `hw.machine`.
    private static func modeloDelAparato() -> String {
        if let simulado = ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] {
            return simulado
        }
        var largo = 0
        guard sysctlbyname("hw.machine", nil, &largo, nil, 0) == 0, largo > 0 else { return "" }
        var bytes = [CChar](repeating: 0, count: largo)
        guard sysctlbyname("hw.machine", &bytes, &largo, nil, 0) == 0 else { return "" }
        return bytes.withUnsafeBufferPointer { b in
            b.baseAddress.map { String(cString: $0) } ?? ""
        }
    }
}

/// El nombre de este aparato en los textos («este iPhone», «el del iPad»):
/// se mira el modelo, no `UIDevice`, para poder usarlo desde cualquier hilo
/// y en constantes.
let esteAparato: String = DedoSinLapiz.esTelefono ? "iPhone" : "iPad"
