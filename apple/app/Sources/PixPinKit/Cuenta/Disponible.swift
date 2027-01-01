// **Que funciones se ven y cuales se pueden usar** (8-nov-2026), como
// `cuenta/Disponible.kt` de Android y `pindesk-licencia` de Windows: las
// cuentas son del nucleo (`edicion.rs` y `cuenta.rs` del Mac, con el
// catalogo y la licencia firmados que trae la cuenta).
//
// - En la **edicion completa** (`apple/edicion.txt` = `completa`, la rama
//   `claude/vibrant-gates-0lx4dc`) todo se ve y se usa.
// - En la **restringida** (la rama `restringida`) manda el catalogo firmado
//   del servidor; sin servidor, o hasta que llega, el de fabrica: visores,
//   asistente, tareas, cuenta y pines. Lo oculto no sale; lo de Pro sale,
//   pero sin Pro se ofrece Pro.
//
// Nunca se borra nada del usuario: lo que deja de verse sigue en su sitio.

import Foundation
import PixPinCore
import SwiftUI

@MainActor
public final class Disponible: ObservableObject {
    public static let compartido = Disponible()

    // Los ids del catalogo (los de Android, Windows y el servidor).
    public static let visores = "visores"
    public static let asistente = "asistente"
    public static let tareas = "tareas"
    public static let cuenta = "cuenta"
    public static let pines = "pines"
    public static let rielMarcador = "riel.marcador"
    public static let rielLapiz = "riel.lapiz"
    public static let rielMarco = "riel.marco"
    public static let marcasTexto = "marcas.texto"
    public static let comentarios = "comentarios"
    public static let exportar = "exportar"
    public static let chats = "chats"
    public static let capturas = "capturas"
    public static let grabar = "grabar"
    public static let lienzo = "lienzo"
    public static let horario = "horario"
    public static let lecciones = "lecciones"
    public static let sincronizar = "sincronizar"
    public static let escaner = "escaner"
    public static let musica = "musica"
    public static let anki = "anki"
    public static let planosMedir = "planos.medir"
    public static let widgets = "widgets"
    public static let jev = "jev"
    public static let comunidad = "comunidad"
    public static let flow = "flow"
    public static let asistenteDocumentos = "asistente.documentos"
    public static let memoriaClases = "memoria.clases"

    /// Sube cuando cambia lo que se ve (la pantalla se repinta).
    @Published public private(set) var version = 0

    /// La edicion de esta app: todo abierto.
    public nonisolated static let completa: Bool = edicionCompleta()

    /// **En las pruebas unitarias, todo abierto** (`Disponible.enPruebas`
    /// de Android): las de cada pantalla prueban la pantalla, no el
    /// catalogo (`DisponibleTests` lo cierra para probarlo).
    public nonisolated(unsafe) static var abiertoEnPruebas: Bool = NSClassFromString("XCTestCase") != nil

    /// **Si `id` se ve.** Oculta: no sale en absoluto.
    public nonisolated static func ve(_ id: String) -> Bool {
        completa || abiertoEnPruebas || funcionSeVe(id: id)
    }

    /// **Si `id` se puede usar ya** (una de Pro sin Pro se ve, pero no).
    public nonisolated static func puede(_ id: String) -> Bool {
        completa || abiertoEnPruebas || funcionSePuede(id: id)
    }

    /// Si es de Pro y aun no se tiene: al tocarla se ofrece Pro.
    public nonisolated static func esDePro(_ id: String) -> Bool {
        !completa && ve(id) && !puede(id)
    }

    private var arrancado = false

    /// **Al arrancar**: la cuenta (lo guardado, cifrado en el Llavero) y,
    /// si esta compilacion trae servidor, lo nuevo (`/v1/estado` o
    /// `/v1/catalogo`) al abrir y cada 6 horas, como Android (Mac b69f72b).
    public func arrancar(datos: URL) {
        guard !arrancado else { return }
        arrancado = true
        CuentaDePinDesk.arrancarUnaVez()
        CuentaDePinDesk.compartida.vigilar()
        // Con servidor y sin haber entrado en este aparato: entrar primero
        // (Mac a0e3c6a, como Windows y Android).
        EntrarAlAbrir.siHaceFalta()
        // Lo que se ve cambia con lo que llega de la cuenta.
        Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { _ in
            MainActor.assumeIsolated {
                let n = cuentaNovedades()
                if n != Disponible.compartido.novedades {
                    Disponible.compartido.novedades = n
                    Disponible.compartido.version += 1
                }
            }
        }.tolerance = 3
    }

    private var novedades: UInt64 = 0

    /// **«Función Pro»**: lo que se dice al tocar una de Pro sin tenerla.
    public static func ofrecerPro(_ id: String) {
        let aviso = avisoDeFuncion(id: id)
        CuadrosIPad.avisar(aviso ?? "Esta función es de PinDesk Pro.", titulo: "Función Pro")
    }

    /// Hace `accion` si `id` se puede usar; si es de Pro, ofrece Pro.
    public static func siSePuede(_ id: String, _ accion: () -> Void) {
        if puede(id) { accion() } else if ve(id) { ofrecerPro(id) }
    }
}
