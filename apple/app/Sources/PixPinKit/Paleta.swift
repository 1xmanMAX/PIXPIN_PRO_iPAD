// **Los colores de Windows**, en un sitio (15-oct-2026, el usuario: que el
// Mac (y el iPad) se vea como el PixPin de Windows, plano y limpio).
//
// Dos familias, como alla:
//
// - `Paleta.v2`: las ventanas de la barra comun (`cabecera.rs`): Galeria,
//   Tareas, Lecciones y Timeline. En Windows van siempre en oscuro, con los
//   colores de `v2/mod.rs` (el negro apagado de iOS, #1C1C1E). Aqui (1-nov,
//   el usuario: «bien hecha en modo oscuro», como Android) **siguen al modo
//   del sistema**: de noche, esos mismos colores de Windows; de dia, sus
//   pares claros de iOS (el gris agrupado #F2F2F7, tarjetas blancas y los
//   colores de sistema de dia: #007AFF en vez de #0A84FF, etc.).
// - `Paleta.proyectos`: la ventana de Proyectos (`ventana_chat.rs`), que
//   **sigue el tema del sistema**: el claro y el oscuro de Telegram
//   (`CLARO` y `OSCURO`). Aqui cada color tiene su par y SwiftUI elige.

import PixPinCore
import SwiftUI
import UIKit

extension Color {
    /// Un color de `0xRRGGBB`, como `hex()` de Windows.
    init(hex: UInt32, alfa: Double = 1) {
        self.init(.sRGB,
                  red: Double((hex >> 16) & 0xFF) / 255,
                  green: Double((hex >> 8) & 0xFF) / 255,
                  blue: Double(hex & 0xFF) / 255,
                  opacity: alfa)
    }

    /// Uno de dia y otro de noche: cambia solo con el tema del sistema.
    init(claro: UInt32, oscuro: UInt32) {
        self.init(claro: claro, oscuro: oscuro, alfaClaro: 1, alfaOscuro: 1)
    }

    /// Lo mismo con transparencia distinta de dia y de noche (lineas, velos).
    init(claro: UInt32, oscuro: UInt32, alfaClaro: Double, alfaOscuro: Double) {
        self.init(uiColor: UIColor { rasgos in
            let noche = rasgos.userInterfaceStyle == .dark
            let h = noche ? NegroPuro.deNoche(oscuro) : claro
            return UIColor(red: CGFloat((h >> 16) & 0xFF) / 255,
                           green: CGFloat((h >> 8) & 0xFF) / 255,
                           blue: CGFloat(h & 0xFF) / 255,
                           alpha: CGFloat(noche ? alfaOscuro : alfaClaro))
        })
    }
}

/// **El estilo de color «Aurora»** (Windows 1dd16971, Android 0.220):
/// `estilo_color = "aurora"` en `pindesk.toml` (Ajustes › Apariencia). Los
/// colores que lo siguen lo miran al pintarse, asi que cambiarlo no pide
/// volver a abrir nada.
public enum EstiloAurora {
    nonisolated(unsafe) public static var activo = false
    nonisolated(unsafe) static var dia = paletaAurora(noche: false)
    nonisolated(unsafe) static var noche = paletaAurora(noche: true)
    /// La semilla del color del tema puesta (Windows e4601bde), si hay.
    nonisolated(unsafe) public static var semilla: UInt32?

    /// Lo lee de los ajustes (al arrancar y al cambiarlo en Ajustes).
    public static func leer(_ nucleo: Nucleo?) {
        guard let a = try? nucleo?.ajustes() else { return }
        poner(estilo: a.estiloColor, color: a.colorTema, ultimo: a.colorTemaUltimo)
    }

    /// **Pone el estilo y el color del tema**: con un color, Aurora de ese
    /// color (aunque el estilo sea el clasico); «Negro puro», de noche los
    /// fondos a #000000; «El del sistema», el color de enfasis del Mac.
    public static func poner(estilo: String, color: String, ultimo: String?) {
        semilla = semillaDelTema(color: color, ultimo: ultimo, delSistema: enfasisDelMac())
        let negro = color == "negro"
        if let s = semilla {
            dia = paletaDeSemilla(semilla: s, noche: false, negro: false)
            noche = paletaDeSemilla(semilla: s, noche: true, negro: negro)
        } else {
            dia = paletaAurora(noche: false)
            noche = paletaAurora(noche: true)
        }
        activo = estilo == "aurora" || semilla != nil
    }

    /// **Repinta las ventanas abiertas** con los colores nuevos: los
    /// colores de dia y de noche se resuelven al cambiar el aspecto, asi que
    /// se le da la vuelta al de cada ventana y se devuelve.
    /// Se repinta todo con el color nuevo (iOS vuelve a pedir los colores
    /// dinamicos al cambiar el estilo de la interfaz).
    @MainActor public static func repintar() {
        for escena in UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }) {
            for w in escena.windows {
                let antes = w.overrideUserInterfaceStyle
                let noche = w.traitCollection.userInterfaceStyle == .dark
                w.overrideUserInterfaceStyle = noche ? .light : .dark
                w.overrideUserInterfaceStyle = antes
                w.rootViewController?.view.setNeedsDisplay()
            }
        }
        NotificationCenter.default.post(name: .pindeskColorDelTema, object: nil)
    }

    /// **Los colores de ahora**: los de la apariencia puesta (con el color del
    /// tema, si se eligio uno, en lo que lleva color) o los de Aurora. Nada:
    /// los de siempre.
    static func deAhora(noche: Bool) -> PaletaAurora? {
        let suya = noche ? Self.noche : dia
        guard var p = Apariencia.puesta.paleta(noche: noche) else { return activo ? suya : nil }
        guard semilla != nil else { return p }
        p.acento = suya.acento
        p.sobreAcento = suya.sobreAcento
        p.acentoSuave = suya.acentoSuave
        p.enlace = suya.enlace
        if Apariencia.puesta == .limpia {
            p.burbujaMia = suya.burbujaMia
            p.tintaMia = suya.tintaMia
        }
        return p
    }

    /// El color de enfasis del sistema («El de Windows» de alla). iOS no
    /// deja elegirlo: el de la app (`tintColor`) si lo hay.
    static func enfasisDelMac() -> UInt32? {
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        guard UIColor.tintColor.getRed(&r, green: &g, blue: &b, alpha: &a) else { return nil }
        let v = { (x: CGFloat) in UInt32((max(0, min(1, x)) * 255).rounded()) & 0xFF }
        return v(r) << 16 | v(g) << 8 | v(b)
    }
}

extension Color {
    /// Los fondos de Aurora que el negro puro apaga.
    private static let fondosDeAurora: Set<KeyPath<PaletaAurora, UInt32>> = [\.superficie, \.papelA, \.papelB]

    /// Uno de dia y otro de noche, o el de Aurora si esta puesto.
    init(claro: UInt32, oscuro: UInt32, aurora: KeyPath<PaletaAurora, UInt32>) {
        self.init(uiColor: UIColor { rasgos in
            let noche = rasgos.userInterfaceStyle == .dark
            let puesta = EstiloAurora.deAhora(noche: noche)
            let h = puesta.map { $0[keyPath: aurora] } ?? (noche ? NegroPuro.deNoche(oscuro) : claro)
            if noche, NegroPuro.activo, puesta != nil, Color.fondosDeAurora.contains(aurora) { return .black }
            return UIColor(red: CGFloat((h >> 16) & 0xFF) / 255,
                           green: CGFloat((h >> 8) & 0xFF) / 255,
                           blue: CGFloat(h & 0xFF) / 255, alpha: 1)
        })
    }

    /// Uno de dia y otro de noche que Aurora no cambia, y una apariencia nueva
    /// (`Raiz/Apariencia.swift`) si.
    init(claro: UInt32, oscuro: UInt32, apariencia: KeyPath<PaletaAurora, UInt32>) {
        self.init(uiColor: UIColor { rasgos in
            let noche = rasgos.userInterfaceStyle == .dark
            let puesta = Apariencia.puesta.paleta(noche: noche)
            let h = puesta.map { $0[keyPath: apariencia] } ?? (noche ? NegroPuro.deNoche(oscuro) : claro)
            if noche, NegroPuro.activo, puesta != nil, apariencia == \.fondo { return .black }
            return UIColor(red: CGFloat((h >> 16) & 0xFF) / 255,
                           green: CGFloat((h >> 8) & 0xFF) / 255,
                           blue: CGFloat(h & 0xFF) / 255, alpha: 1)
        })
    }
}

public enum Paleta {
    /// `v2/mod.rs` de Windows: las ventanas oscuras de la barra comun.
    public enum v2 {
        public static let fondo = Color(claro: 0xF2F2F7, oscuro: 0x1C1C1E, apariencia: \.fondo)
        public static let tarjeta = Color(claro: 0xFFFFFF, oscuro: 0x2A2A2D, apariencia: \.superficieBaja)
        public static let tarjetaEncima = Color(claro: 0xE9E9EE, oscuro: 0x313134, apariencia: \.superficieAlta)
        /// Los botones y las cajas de la barra.
        public static let caja = Color(claro: 0xE5E5EA, oscuro: 0x2C2C2E, apariencia: \.superficieAlta)
        /// El elegido de un conmutador de iconos.
        public static let cajaElegida = Color(claro: 0xD1D1D6, oscuro: 0x3A3A3C, apariencia: \.cromoElegido)
        /// La linea de debajo de la barra: negro al 8 % de dia, blanco al 7 % de noche.
        public static let linea = Color(claro: 0x000000, oscuro: 0xFFFFFF, alfaClaro: 0.08, alfaOscuro: 0.07)
        public static let texto = Color(claro: 0x1C1C1E, oscuro: 0xF5F5F7, apariencia: \.texto)
        public static let cuerpo = Color(claro: 0x3A3A3C, oscuro: 0xD1D1D6, apariencia: \.texto)
        public static let gris = Color(claro: 0x6E6E73, oscuro: 0x98989D, apariencia: \.apagado)
        public static let acento = Color(claro: 0x007AFF, oscuro: 0x0A84FF)
        /// Fondo de boton lleno: lleva texto blanco en los dos modos.
        public static let azulLleno = Color(claro: 0x0071E3, oscuro: 0x0060DF)
        public static let rojo = Color(claro: 0xFF3B30, oscuro: 0xFF453A)
        public static let verde = Color(claro: 0x34C759, oscuro: 0x30D158)
        public static let naranja = Color(claro: 0xFF9500, oscuro: 0xFF9F0A)
        public static let amarillo = Color(claro: 0xFFCC00, oscuro: 0xFFD60A)
        /// Lo que va encima de un color lleno (acento, rojo, verde...): blanco siempre.
        public static let sobreLleno = Color.white
    }

    /// `CLARO` y `OSCURO` de `ventana_chat.rs` (los de Telegram): la ventana
    /// de Proyectos.
    public enum proyectos {
        /// La franja de arriba (`titleBg`).
        public static let barra = Color(claro: 0xF1F1F1, oscuro: 0x242F3D, aurora: \.superficieAlta)
        /// Un boton de la franja con el raton encima, y la ✕ (roja).
        public static let botonEncima = Color(claro: 0xE5E5E5, oscuro: 0x2C3847, aurora: \.superficieBaja)
        public static let cerrarEncima = Color(claro: 0xE81123, oscuro: 0xE92539)
        /// El fondo de la lista de proyectos.
        public static let lista = Color(claro: 0xFFFFFF, oscuro: 0x17212B, aurora: \.superficie)
        /// El papel del chat, arriba y abajo (el «mar» de `FONDOS`).
        public static let papelArriba = Color(claro: 0x86BFB2, oscuro: 0x151E27, aurora: \.papelA)
        public static let papelAbajo = Color(claro: 0x8AB8D2, oscuro: 0x10161D, aurora: \.papelB)
        public static let separador = Color(claro: 0xE0E0E0, oscuro: 0x101921, aurora: \.separador)
        public static let texto = Color(claro: 0x222222, oscuro: 0xF5F5F5, aurora: \.texto)
        public static let apagado = Color(claro: 0x999999, oscuro: 0x7F91A4, aurora: \.apagado)
        public static let filaEncima = Color(claro: 0xF1F1F1, oscuro: 0x202B36, aurora: \.superficieAlta)
        public static let filaElegida = Color(claro: 0x419FD9, oscuro: 0x2B5278, aurora: \.acentoSuave)
        /// La pildora de pendientes y el boton redondo de proyecto nuevo.
        public static let contador = Color(claro: 0x40A7E3, oscuro: 0x4082BC, aurora: \.acento)
        public static let buscador = Color(claro: 0xF1F1F1, oscuro: 0x242F3D, aurora: \.superficieAlta)
    }

    /// Las burbujas de Aurora (solo se usan con Aurora puesto).
    public enum aurora {
        public static let burbujaMia = Color(claro: 0, oscuro: 0, aurora: \.burbujaMia)
        public static let burbujaAjena = Color(claro: 0, oscuro: 0, aurora: \.burbujaAjena)
        public static let burbujaAsistente = Color(claro: 0, oscuro: 0, aurora: \.burbujaAsistente)
    }

    /// Los siete colores de los avatares de Telegram; cual toca sale del
    /// codigo del proyecto (`color_avatar` de Windows), asi que no cambia.
    public static func avatar(_ codigo: String) -> Color {
        let colores: [UInt32] = [0xE17076, 0xFAA774, 0xA695E7, 0x7BC862, 0x6EC9CB, 0x65AADD, 0xEE7AAE]
        let suma = codigo.utf8.reduce(0) { $0 + Int($1) }
        return Color(hex: colores[suma % colores.count])
    }

    /// La inicial de las dos primeras palabras (`iniciales` de Windows).
    /// En blanco da «·» (Windows 0.25.22, `iniciales_del_chat`): el circulo
    /// nunca queda vacio.
    public static func iniciales(_ nombre: String) -> String {
        let letras = nombre.split(whereSeparator: \.isWhitespace).prefix(2)
            .compactMap(\.first).map { String($0).uppercased() }.joined()
        return letras.isEmpty ? "·" : letras
    }
}
