// **El boton de sincronizar gira mientras se sincroniza** (Windows 0470294,
// 25-oct-2026, el usuario: «mientras se sincroniza, que el boton gire»).
// Portado del Mac (`Sincro/GiroDeSincronizar.swift`).
//
// - `EstadoDeLaVuelta`: cuantas vueltas hay en marcha y como acabo la
//   ultima, venga de donde venga (`EnCurso`, `ultima_fallo` y
//   `olvidar_fallo` de `sincronizar.rs` de Windows): la pulsada en
//   Sincronizar, la automatica, las tareas al instante, los chats
//   compartidos con otras personas y la que pide el otro aparato al llamar a
//   este (`AvisoDeLaPuerta`). Las sondas no cuentan.
// - `BotonSincronizar`: el boton redondo de cristal de la cabecera de la
//   pantalla principal (junto a la lupa y Ajustes, como Android). Gira una
//   vuelta por segundo, en el sentido de las agujas del reloj, mientras haya
//   alguna vuelta (`pixpin_ui::giro`: el angulo sale del tiempo desde que
//   empezo; quieto, no hay temporizador); al acabar vuelve a su sitio. Si la
//   ultima fallo, lleva la marca roja con «!» arriba a la derecha (`#E53935`
//   con aro del color de la lista) hasta que se pulsa o empieza otra.

import PixPinCore
import SwiftUI

@MainActor
public final class EstadoDeLaVuelta: ObservableObject {
    public static let compartido = EstadoDeLaVuelta()

    /// Cuantas vueltas hay en marcha ahora.
    @Published public private(set) var enMarcha = 0
    /// Desde cuando gira (para el angulo); `nil`, quieto.
    @Published public private(set) var desde: Date?
    /// La ultima vuelta que dijo como acababa fallo, y nadie lo ha visto.
    @Published public private(set) var fallo = false

    public init() {}

    /// Empieza una vuelta. La primera tapa el fallo de la anterior: si
    /// vuelve a fallar, se dira otra vez al acabar.
    public func empieza() {
        if enMarcha == 0 {
            fallo = false
            desde = Date()
        }
        enMarcha += 1
    }

    /// Acaba una vuelta: `bien` si lo sabe quien la lleva (`nil`, cancelada
    /// o sin saberlo: no cambia la marca).
    public func acaba(bien: Bool?) {
        if let bien { fallo = !bien }
        enMarcha = max(0, enMarcha - 1)
        if enMarcha == 0 { desde = nil }
    }

    /// Ya se vio el fallo (se pulso el boton): vuelve a ser el de siempre.
    public func olvidarFallo() {
        fallo = false
    }
}

/// El `AvisoDeVuelta` del nucleo para la puerta: lo que llama de fuera
/// (que no sea una sonda) cuenta como vuelta en marcha.
final class AvisoDeLaPuerta: AvisoDeVuelta, @unchecked Sendable {
    func empieza() {
        DispatchQueue.main.async {
            MainActor.assumeIsolated { EstadoDeLaVuelta.compartido.empieza() }
        }
    }

    func acaba(bien: Bool) {
        DispatchQueue.main.async {
            MainActor.assumeIsolated { EstadoDeLaVuelta.compartido.acaba(bien: bien) }
        }
    }
}

/// El giro del icono de Sincronizar (`BarraInferiorIPad`): una vuelta por
/// segundo desde que empezo (`Giro::angulo`); quieto, nada.
enum GiroDeSincronizar {
    static func angulo(desde: Date?, _ ahora: Date) -> Double {
        guard let desde else { return 0 }
        return max(0, ahora.timeIntervalSince(desde)).truncatingRemainder(dividingBy: 1) * 360
    }
}
