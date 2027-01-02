// **Las filas de Ajustes del iPad**, las de `ventana_ajustes.rs` de Windows
// (`filas_de_seccion`) y `FilasAjustes.swift` del Mac: cada seccion con sus
// grupos y cada opcion con su explicacion debajo y su control, con los
// mismos textos y rangos, para que los tres digan lo mismo del mismo
// `pindesk.toml`.
//
// Son datos y no vistas: asi el buscador busca en todas, «Restablecer
// <seccion>» recorre las suyas y las pruebas las comprueban sin pintar nada.
// Cada fila sabe si esta como de fabrica (`cambiada`, el punto azul) y
// volver a ella (`restablecer`).
//
// Lo que Windows tiene y aqui no sale:
// - Captura, Atajos y Apps predeterminadas: iOS no deja capturar otras apps,
//   ni atajos globales, ni ser la app de las fotos (⛔). Los dias que
//   aguanta una captura si (la galeria), en General.
//
// Tareas (palabras de urgencia), Pinear (palabras magicas) y Lienzo (iman,
// suavizado y que herramientas salen y donde) van en `FilasOrganizar.swift`,
// con su registro aparte del nucleo (`AjustesOrganizar`).

import AppIntents
import AVFoundation
import PixPinCore
import SwiftUI

/// Las secciones, en el orden de Windows (las que el iPad tiene).
public enum SeccionAjustes: String, CaseIterable, Identifiable, Sendable {
    case general, pinear, tareas, lienzo, voz, asistente, sincro, apariencia, avanzado

    public var id: String { rawValue }

    public var titulo: String {
        switch self {
        case .general: Lengua.t("ajustes2-sec-general")
        case .pinear: Lengua.t("ajustes2-sec-pinear")
        case .tareas: Lengua.t("ajustes2-sec-tareas")
        case .lienzo: Lengua.t("ajustes2-sec-lienzo")
        case .voz: Lengua.t("ajustes2-sec-voz")
        case .asistente: Lengua.t("ajustes2-sec-asistente")
        case .sincro: Lengua.t("ajustes2-sec-sincro")
        case .apariencia: Lengua.t("ajustes2-sec-apariencia")
        case .avanzado: Lengua.t("ajustes2-sec-avanzado")
        }
    }

    public var subtitulo: String {
        switch self {
        case .general: "El idioma, qué hace PinDesk con los PDF del chat y cuánto aguantan las capturas."
        case .pinear: Lengua.t("ajustes2-sec-pinear-sub")
        case .tareas: Lengua.t("ajustes2-sec-tareas-sub")
        case .lienzo: Lengua.t("ajustes2-sec-lienzo-sub")
        case .voz: "Con qué voz se leen los documentos en voz alta."
        case .asistente: Lengua.t("ajustes2-sec-asistente-sub")
        case .sincro: "Cómo se encuentra este \(esteAparato) con el PC, el Mac y el móvil."
        case .apariencia: "El aspecto de PinDesk."
        case .avanzado: "El archivo de ajustes y la carpeta de datos."
        }
    }

    public var icono: String {
        switch self {
        case .general: "gearshape"
        case .pinear: "pin"
        case .tareas: "checkmark.square"
        case .lienzo: "scribble.variable"
        case .voz: "mic"
        case .asistente: "sparkles"
        case .sincro: "arrow.triangle.2.circlepath"
        case .apariencia: "paintpalette"
        case .avanzado: "slider.horizontal.3"
        }
    }
}

/// El control de una fila.
public enum ControlAjuste {
    case interruptor(get: @MainActor (ModeloAjustes) -> Bool, set: @MainActor (ModeloAjustes, Bool) -> Void)
    /// Botones de opcion (el segmentado de Windows) o, si son largas, un menu.
    case opcion([String], get: @MainActor (ModeloAjustes) -> Int, set: @MainActor (ModeloAjustes, Int) -> Void)
    /// − valor +, con su texto.
    case numero(ClosedRange<Int>, paso: Int, texto: (Int) -> String,
                get: @MainActor (ModeloAjustes) -> Int, set: @MainActor (ModeloAjustes, Int) -> Void)
    /// Algo propio (las conexiones, la voz de cada idioma, un texto).
    case vista(@MainActor (ModeloAjustes) -> AnyView)
    case nada
}

/// Una fila: titulo, explicacion y control.
public struct FilaAjuste: Identifiable {
    public let id: String
    public let seccion: SeccionAjustes
    public let grupo: String
    public let titulo: String
    public let ayuda: String
    public let control: ControlAjuste
    /// Si no esta como de fabrica (el punto azul).
    public var cambiada: @MainActor (ModeloAjustes) -> Bool = { _ in false }
    /// La vuelve a fabrica dentro de un cambio del TOML (`nil`: no se puede).
    public var restablecer: ((inout AjustesMac, AjustesMac) -> Void)?
    /// Lo mismo para lo que no es del TOML de `valores` (tema, PDF, voz).
    public var restablecerOtro: (@MainActor (ModeloAjustes) -> Void)?
    /// La vuelve a fabrica dentro de un cambio de Tareas, Lienzo o Pinear
    /// (`AjustesOrganizar`).
    public var restablecerOrganizar: ((inout AjustesOrganizar, AjustesOrganizar) -> Void)?

    public var restablecible: Bool { restablecer != nil || restablecerOtro != nil || restablecerOrganizar != nil }
}

@MainActor
public enum FilasAjustes {
    /// Una fila de un valor del TOML: lee, escribe, sabe si cambio y vuelve.
    static func toml<V: Equatable>(_ s: SeccionAjustes, _ grupo: String, _ id: String,
                                   _ titulo: String, _ ayuda: String,
                                   _ kp: WritableKeyPath<AjustesMac, V>,
                                   control: (_ get: @escaping @MainActor (ModeloAjustes) -> V,
                                             _ set: @escaping @MainActor (ModeloAjustes, V) -> Void) -> ControlAjuste)
        -> FilaAjuste {
        let get: @MainActor (ModeloAjustes) -> V = { $0.valores[keyPath: kp] }
        let set: @MainActor (ModeloAjustes, V) -> Void = { m, v in m.cambiar { $0[keyPath: kp] = v } }
        var f = FilaAjuste(id: id, seccion: s, grupo: grupo, titulo: titulo, ayuda: ayuda, control: control(get, set))
        f.cambiada = { $0.valores[keyPath: kp] != $0.fabrica[keyPath: kp] }
        f.restablecer = { a, fabrica in a[keyPath: kp] = fabrica[keyPath: kp] }
        return f
    }

    static func interruptor(_ s: SeccionAjustes, _ grupo: String, _ id: String, _ titulo: String,
                            _ ayuda: String, _ kp: WritableKeyPath<AjustesMac, Bool>) -> FilaAjuste {
        toml(s, grupo, id, titulo, ayuda, kp) { get, set in .interruptor(get: get, set: set) }
    }

    /// Opciones con su valor en el TOML; lo que no este en la lista cae en la
    /// primera (como `unwrap_or(0)` de Windows).
    static func opcion<V: Equatable>(_ s: SeccionAjustes, _ grupo: String, _ id: String, _ titulo: String,
                                     _ ayuda: String, _ kp: WritableKeyPath<AjustesMac, V>,
                                     _ opciones: [(String, V)]) -> FilaAjuste {
        toml(s, grupo, id, titulo, ayuda, kp) { get, set in
            .opcion(opciones.map(\.0),
                    get: { m in opciones.firstIndex { $0.1 == get(m) } ?? 0 },
                    set: { m, i in set(m, opciones[i].1) })
        }
    }

    static func numero(_ s: SeccionAjustes, _ grupo: String, _ id: String, _ titulo: String, _ ayuda: String,
                       _ kp: WritableKeyPath<AjustesMac, UInt32>, _ rango: ClosedRange<Int>, paso: Int,
                       texto: @escaping (Int) -> String) -> FilaAjuste {
        toml(s, grupo, id, titulo, ayuda, kp) { get, set in
            .numero(rango, paso: paso, texto: texto,
                    get: { Int(get($0)) },
                    set: { m, n in set(m, UInt32(min(max(n, rango.lowerBound), rango.upperBound))) })
        }
    }

    nonisolated static func dias(_ n: Int) -> String {
        n == 0 ? Lengua.t("ajustes2-nunca") : Lengua.t("ajustes2-u-dias", ["n": n])
    }

    /// Todas las filas de una seccion.
    public static func de(_ s: SeccionAjustes) -> [FilaAjuste] {
        switch s {
        case .general: return general
        case .pinear: return pinear
        case .tareas: return tareas
        case .lienzo: return lienzo
        case .voz: return voz
        case .asistente: return asistente
        case .sincro: return sincro
        case .apariencia: return apariencia
        case .avanzado: return avanzado
        }
    }

    public static var todas: [FilaAjuste] { SeccionAjustes.allCases.flatMap(de) }

    // MARK: General

    static var general: [FilaAjuste] {
        // La cuenta de PinDesk (Windows 7-nov-2026, Mac b69f72b): entrar, el
        // plan y salir. (Abrir al iniciar sesion es solo del Mac.)
        let cuenta = FilaAjuste(id: "cuenta", seccion: .general, grupo: Lengua.t("ajustes2-g-cuenta"),
                                titulo: Lengua.t("ajustes2-g-cuenta"), ayuda: Lengua.t("ajustes2-ayuda-cuenta-salir"),
                                control: .vista { _ in AnyView(SeccionCuenta()) })
        // Los avisos de las tareas (Windows ad70080e, `[avisos]`).
        let avisos = FilaAjuste(id: "avisos-tareas", seccion: .general, grupo: Lengua.t("aviso-ajustes-grupo"),
                                titulo: "", ayuda: Lengua.t("aviso-ajustes-nivel-ayuda"),
                                control: .vista { m in AnyView(SeccionAvisosDeTareas(nucleo: m.nucleo)) })
        // Las funciones que uso (Windows 0.25.9, `[funciones_que_uso]`).
        let funciones = FilaAjuste(id: "funciones-que-uso", seccion: .general, grupo: Lengua.t("fqu-titulo"),
                                   titulo: "", ayuda: Lengua.t("fqu-desc"),
                                   control: .vista { m in AnyView(SeccionFuncionesQueUso(nucleo: m.nucleo)) })
        let privacidad = FilaAjuste(id: "privacidad", seccion: .general, grupo: "Privacidad", titulo: "",
                                    ayuda: "Qué sale de este \(esteAparato), a quién y cuándo.",
                                    control: .vista { _ in AnyView(SeccionPrivacidad()) })
        // Gratis o completa: solo en la de la App Store.
        let compra = FilaAjuste(id: "compra", seccion: .general, grupo: "PinDesk completa", titulo: "",
                                ayuda: "Un solo pago quita el límite de proyectos y archivos.",
                                control: .vista { _ in AnyView(SeccionCompra()) })
        return (Compra.activa ? [compra] : []) + [
            cuenta,
            privacidad,
            filaIdioma(Lengua.t("ajustes-idioma")),
            funciones,
            avisos,
            filaPdfAligerar(), filaPdfNivel(), filaEscala(), filaMedidas(), filaSiri(),
            numero(.general, "Galería", "caducidad", "Días hasta borrar",
                   "Pasado el plazo, las capturas de la galería se van a la Papelera, salvo las conservadas.",
                   \.diasCaducidad, 0 ... 90, paso: 1, texto: dias),
        ]
    }

    /// **El idioma** (Windows: «−» y «+» recorren los catorce; aqui, un
    /// menu): el del aparato y los catorce, cada uno con su nombre en su
    /// lengua, y el mismo codigo en `idioma` de `pindesk.toml` (`sistema`,
    /// `es`, `zh-CN`…), para que sincronice con Windows y el Mac.
    static func filaIdioma(_ g: String) -> FilaAjuste {
        toml(.general, g, "idioma", Lengua.t("ajustes-idioma"), Lengua.t("ajustes2-ayuda-idioma"), \.idioma) { get, set in
            .vista { m in AnyView(SelectorDeIdioma(modelo: m, get: get, set: set)) }
        }
    }

    /// **La escala de la interfaz** (Windows c687285: sale del menu ⋮ del
    /// chat a Ajustes → General → Ventanas). La del chat de ⌘+ / ⌘− / ⌘0
    /// (`EscalaChat`): es de esta pantalla, no va en el archivo de ajustes,
    /// y se pone al momento en el chat abierto. Los grupos de ventanas, que
    /// van al lado en Windows, aun no estan en el Mac.
    static func filaEscala() -> FilaAjuste {
        var f = FilaAjuste(
            id: "escala", seccion: .general, grupo: Lengua.t("ajustes2-g-ventanas"), titulo: Lengua.t("ajustes2-escala"),
            ayuda: "El tamaño de todo en el chat. Se aplica al momento.",
            control: .vista { _ in AnyView(ControlEscalaInterfaz()) })
        f.cambiada = { _ in
            EscalaChat.valida(UserDefaults.standard.object(forKey: EscalaChat.clave) as? Int ?? EscalaChat.porDefecto)
                != EscalaChat.porDefecto
        }
        f.restablecerOtro = { _ in UserDefaults.standard.set(EscalaChat.porDefecto, forKey: EscalaChat.clave) }
        return f
    }

    /// **En que unidad se leen las medidas** de los planos y del 3D (la misma
    /// que el menu de la pastilla de medir).
    static func filaMedidas() -> FilaAjuste {
        let unidades = UnidadDeMedida.allCases
        var f = FilaAjuste(
            id: "unidad-medidas", seccion: .general, grupo: "Planos", titulo: "Medidas en",
            ayuda: "La unidad en que se leen las medidas de los planos y del 3D.",
            control: .opcion(unidades.map(\.nombre),
                             get: { _ in unidades.firstIndex(of: MedidasDePlanos.compartidas.unidad) ?? 0 },
                             set: { m, i in
                                 MedidasDePlanos.compartidas.unidad = unidades[i]
                                 m.objectWillChange.send()
                             }))
        f.cambiada = { _ in MedidasDePlanos.compartidas.unidad != .metros }
        f.restablecerOtro = { m in
            MedidasDePlanos.compartidas.unidad = .metros
            m.objectWillChange.send()
        }
        return f
    }

    /// **Siri**: que se le puede decir, con el boton de Apple que lleva a los
    /// atajos de PinDesk.
    static func filaSiri() -> FilaAjuste {
        FilaAjuste(id: "siri", seccion: .general, grupo: "Siri y Atajos", titulo: "Pídeselo a Siri",
                   ayuda: "«Nueva tarea en PinDesk», «Nuevo recordatorio en PinDesk», «Recordatorio con llamada en PinDesk», «Qué tengo hoy en PinDesk», «Qué hice ayer en PinDesk», «Anota lo que hago en PinDesk», «Busca un archivo en PinDesk»… Entiende la fecha: «llamar a Ana mañana a las 5».",
                   control: .vista { _ in AnyView(ShortcutsLink().shortcutsLinkStyle(.automatic)) })
    }

    static func filaPdfAligerar() -> FilaAjuste {
        var f = FilaAjuste(
            id: "pdf-aligerar", seccion: .general, grupo: Lengua.t("ajustes2-g-pdf"),
            titulo: "Aligerar los PDF al meterlos en un chat",
            ayuda: Lengua.t("ajustes2-ayuda-pdf-aligerar"),
            control: .interruptor(get: { ($0.pdf ?? ModeloAjustes.pdfDeFabrica).aligerarAlEntrar },
                                  set: { m, v in m.cambiarPdf { $0.aligerarAlEntrar = v } }))
        f.cambiada = { ($0.pdf ?? ModeloAjustes.pdfDeFabrica).aligerarAlEntrar != ModeloAjustes.pdfDeFabrica.aligerarAlEntrar }
        f.restablecerOtro = { m in m.cambiarPdf { $0.aligerarAlEntrar = ModeloAjustes.pdfDeFabrica.aligerarAlEntrar } }
        return f
    }

    static func filaPdfNivel() -> FilaAjuste {
        let niveles: [(String, NivelAligerar)] = [(Lengua.t("ajustes-pdf-nivel-sin-perdida"), .sinPerdida), (Lengua.t("ajustes-pdf-nivel-equilibrado"), .equilibrado),
                                                   (Lengua.t("ajustes-pdf-nivel-pequeno"), .pequeno), (Lengua.t("ajustes-pdf-nivel-extremo"), .extremo)]
        var f = FilaAjuste(
            id: "pdf-nivel", seccion: .general, grupo: Lengua.t("ajustes2-g-pdf"), titulo: Lengua.t("ajustes2-pdf-nivel"),
            ayuda: Lengua.t("ajustes2-ayuda-pdf-nivel"),
            control: .opcion(niveles.map(\.0),
                             get: { m in niveles.firstIndex { $0.1 == (m.pdf ?? ModeloAjustes.pdfDeFabrica).nivel } ?? 1 },
                             set: { m, i in m.cambiarPdf { $0.nivel = niveles[i].1 } }))
        f.cambiada = { ($0.pdf ?? ModeloAjustes.pdfDeFabrica).nivel != ModeloAjustes.pdfDeFabrica.nivel }
        f.restablecerOtro = { m in m.cambiarPdf { $0.nivel = ModeloAjustes.pdfDeFabrica.nivel } }
        return f
    }

    // MARK: Voz

    /// La clave de las voces de Microsoft (la que lee `EdgeVoz.activas`).
    static let claveVocesMicrosoft = "PixPinVocesMicrosoft"
    /// Los idiomas con voz elegible aqui: los de la app y los del lector.
    static let idiomasDeVoz: [(String, String)] = [("es", "español"), ("en", "inglés"), ("pt", "portugués"),
                                                   ("fr", "francés"), ("de", "alemán"), ("it", "italiano")]

    static var voz: [FilaAjuste] {
        let g = "Leer en voz alta"
        var microsoft = FilaAjuste(
            id: "voces-microsoft", seccion: .voz, grupo: g, titulo: "Voces naturales de Microsoft",
            ayuda: "Se usan cuando el \(esteAparato) no tiene una voz premium de ese idioma. Son gratis, pero el texto va a Microsoft. Sin internet se lee con la del \(esteAparato).",
            control: .interruptor(get: { _ in vocesMicrosoft },
                                  set: { m, v in
                                      UserDefaults.standard.set(v, forKey: claveVocesMicrosoft)
                                      m.objectWillChange.send()
                                  }))
        microsoft.cambiada = { _ in vocesMicrosoft }
        microsoft.restablecerOtro = { m in
            UserDefaults.standard.removeObject(forKey: claveVocesMicrosoft)
            m.objectWillChange.send()
        }
        let conMicrosoft = VersionDeLaApp.conVocesDeMicrosoft()
        // En la de la App Store, en su sitio, las de Apple.
        let apple = FilaAjuste(id: "voces-apple", seccion: .voz, grupo: g, titulo: "",
                               ayuda: "La voz con que se lee, sin que el texto salga del \(esteAparato).",
                               control: .vista { m in AnyView(SeccionVocesDeApple(modelo: m)) })
        var filas = [FilaAjuste(id: "voz-habla", seccion: .voz, grupo: g, titulo: "",
                                ayuda: "La voz que habla y lee, copiar una voz, Pokka, Apple",
                                control: .vista { _ in AnyView(VozEnAjustes()) }),
                     conMicrosoft ? microsoft : apple]
        for (lengua, nombre) in idiomasDeVoz {
            var f = FilaAjuste(
                id: "voz-\(lengua)", seccion: .voz, grupo: "Voz del \(esteAparato)", titulo: "Voz para leer en \(nombre)",
                ayuda: lengua == "es" ? "En automático: la premium del \(esteAparato) si la hay\(conMicrosoft ? " y, si no, la de Microsoft" : ""). Si eliges una, se lee siempre con ella. Las premium se bajan en Ajustes del \(esteAparato) › Accesibilidad › Contenido leído › Voces." : "",
                control: .vista { m in AnyView(EleccionVozIPad(lengua: lengua, modelo: m)) })
            f.cambiada = { _ in VozAlta.preferida(lengua: lengua) != nil }
            f.restablecerOtro = { m in
                VozAlta.ponerPreferida(nil, lengua: lengua)
                m.objectWillChange.send()
            }
            filas.append(f)
        }
        filas.append(FilaAjuste(id: "voz-motor", seccion: .voz, grupo: Lengua.t("ajustes2-g-voz"), titulo: "",
                                ayuda: "Pasar la voz a texto, dictado, transcribir, idiomas, Apple, TinyASR",
                                control: .vista { _ in AnyView(MotorDeVozEnAjustes()) }))
        return filas + llamada
    }

    static var vocesMicrosoft: Bool {
        PermisoDeTerceros.microsoft.respuesta == true
    }

    /// **La llamada con IA** (Windows 488649b4, Android `OidoDeLaLlamadaCard`):
    /// en el iPad y el iPhone (como el Mac) se oye con el reconocimiento del sistema, asi que no hay
    /// modelos que bajar; quedan probar el microfono, la voz, interrumpir y
    /// su sensibilidad, y las muletillas. En la seccion `[llamada]`, la de
    /// Windows.
    static var llamada: [FilaAjuste] {
        let g = Lengua.t("ajustes2-g-llamada")
        let micro = FilaAjuste(id: "llamada-micro", seccion: .voz, grupo: g, titulo: Lengua.t("ajustes2-llamada-micro"),
                               ayuda: "Habla y mira la barra: si no se mueve, el \(esteAparato) no le da el micrófono a PinDesk (Ajustes › PinDesk › Micrófono).",
                               control: .vista { _ in AnyView(PruebaDelMicro()) })
        let voces = [(Lengua.t("ajustes2-llamada-voz-auto"), "")] + VocesDelMac.delIdioma().map { ($0.nombre, $0.id) }
        return [
            micro,
            opcion(.voz, g, "llamada-voz", Lengua.t("ajustes2-llamada-voz"),
                   "Las voces del \(esteAparato) van sin red; las «mejoradas» y «premium» suenan más naturales (se bajan en Ajustes › Accesibilidad › Contenido leído › Voces).",
                   \.llamadaVoz, voces),
            interruptor(.voz, g, "llamada-interrumpir", Lengua.t("ajustes2-llamada-interrumpir"),
                        Lengua.t("ajustes2-ayuda-llamada-interrumpir"), \.llamadaInterrumpir),
            opcion(.voz, g, "llamada-sensibilidad", Lengua.t("ajustes2-llamada-sensibilidad"),
                   Lengua.t("ajustes2-ayuda-llamada-sensibilidad"), \.llamadaSensibilidad,
                   [(Lengua.t("ajustes2-llamada-sens-baja"), UInt8(0)), (Lengua.t("ajustes2-llamada-sens-normal"), UInt8(1)),
                    (Lengua.t("ajustes2-llamada-sens-alta"), UInt8(2))]),
            interruptor(.voz, g, "llamada-muletillas", Lengua.t("ajustes2-llamada-muletillas"),
                        Lengua.t("ajustes2-ayuda-llamada-muletillas"), \.llamadaMuletillas),
        ]
    }

    // MARK: Asistente

    static var asistente: [FilaAjuste] {
        let g = Lengua.t("ajustes2-g-asistente"), v = Lengua.t("ajustes2-g-asistente-voz")
        var filas = [
            // Sin modelo local desde el 27-oct-2026 (Windows `f86732c`): lo
            // vacio o el `local` de antes salen como Claude. Sin ninguna clave
            // contesta Apple Intelligence, si este aparato la tiene.
            // «Quién contesta» en dos tarjetas grandes (Windows 0751610e,
            // Android 597ac3c5): Claude en naranja y DeepSeek en azul.
            toml(.asistente, Lengua.t("ajustes2-g-quien-contesta"), "asistente-motor", Lengua.t("ajustes2-asistente-motor"),
                 "La de Apple es gratis (si este \(esteAparato) la tiene). Claude y DeepSeek contestan por internet con tu clave.",
                 \.asistenteMotor) { get, set in
                .vista { m in AnyView(TarjetasDeQuienContesta(elegido: QuienContesta.elegido(get(m))) { set(m, $0) }) }
            },
            FilaAjuste(id: "asistente-companero", seccion: .asistente, grupo: "Tu compañero", titulo: "",
                       ayuda: "El nombre del agente, su memoria, lo que recuerda de ti, olvidar",
                       control: .vista { _ in AnyView(CompaneroEnAjustes()) }),
            FilaAjuste(id: "asistente-claves", seccion: .asistente, grupo: Lengua.t("ajustes2-g-claves"), titulo: "Claves de la nube",
                       ayuda: "Se guardan en el Llavero de este \(esteAparato), nunca en claro. Sácalas en console.anthropic.com o platform.deepseek.com.",
                       control: .vista { m in AnyView(BotonClavesAsistente(modelo: m)) }),
            opcion(.asistente, g, "asistente-pensar", Lengua.t("ajustes-asistente-pensar"),
                   "Antes de actuar, el asistente piensa y escribe lo que entendió. Pensar tarda: en automático solo piensa en las tareas complejas o si se lo pides («piénsalo», «paso a paso»).",
                   \.asistentePensar, [(Lengua.t("ajustes-nivel-auto"), nil), (Lengua.t("ajustes2-siempre"), true), (Lengua.t("ajustes2-nunca"), false)]),
            opcion(.asistente, g, "asistente-docs", Lengua.t("ajustes2-asistente-docs-nube"),
                   Lengua.t("ajustes2-ayuda-asistente-docs-nube"),
                   \.asistenteDocumentosALaNube, [(Lengua.t("ajustes2-docs-nube-preguntar"), ""), (Lengua.t("ajustes2-docs-nube-si"), "si"), (Lengua.t("ajustes2-docs-nube-no"), "no")]),
            interruptor(.asistente, v, "asistente-revisar", Lengua.t("ajustes2-asistente-revisar-voz"),
                        Lengua.t("ajustes2-ayuda-asistente-revisar-voz"),
                        \.asistenteRevisarLoDicho),
        ]
        // Jev de TypeSafe (Windows 24fdfa9, Mac 809e255): su clave y un
        // interruptor por cada funcion (`[jev]`, que no viaja).
        let tj = JevTextos.actuales
        // Los puntitos del estado de las IA (Windows 851979e): en Windows y
        // el Mac van junto a sincronizar; aqui la barra de arriba es la de
        // Android (sin ellos), asi que viven en Ajustes → Asistente.
        filas.append(FilaAjuste(
            id: "estado-ia", seccion: .asistente, grupo: Lengua.t("ajustes2-g-claves"), titulo: "Estado de Claude, DeepSeek y Jev",
            ayuda: "Verde, funciona; rojo, falla; aro rojo, sin clave; gris, con clave y sin comprobar.",
            control: .vista { _ in AnyView(PuntitosIa()) }))
        filas.append(FilaAjuste(
            id: "clave-typesafe", seccion: .asistente, grupo: tj.grupo, titulo: tj.clave,
            ayuda: "Se guarda en el Llavero de este \(esteAparato), nunca en claro. Sácala en console.typesafe.ai. Sin clave, todo sigue como siempre.",
            control: .vista { _ in AnyView(ClaveJev()) }))
        filas.append(filaJev("reunion", tj.reunion, \.reunion))
        filas.append(filaJev("anki", tj.anki, \.anki))
        filas.append(filaJev("urgencia", tj.urgencia, \.urgencia))
        filas.append(filaJev("modelo", tj.modelo, \.modelo))
        // La reunion en vivo (Windows 29-oct-2026, `JevEnLaReunion.swift`).
        let kpsEnVivo: [WritableKeyPath<AjustesJev, Bool>] = [\.tareasDichas, \.decisiones, \.preguntasPendientes, \.fechasAlHorario, \.tiempoPorTema, \.temaOlvidado, \.dictado, \.repaso]
        let idsEnVivo = ["tareas-dichas", "decisiones", "preguntas-pendientes", "fechas-al-horario", "tiempo-por-tema", "tema-olvidado", "dictado", "repaso"]
        for (i, t) in tj.enVivo.enumerated() where i < kpsEnVivo.count {
            filas.append(filaJev(idsEnVivo[i], t, kpsEnVivo[i]))
        }
        // Las conexiones (Windows, 17-oct): Google Drive y Calendar para el
        // asistente de la nube, con el ID de cliente del usuario y OAuth.
        for c in iaConexiones() {
            filas.append(FilaAjuste(
                id: "conexion-\(c.id)", seccion: .asistente, grupo: "Conexiones", titulo: "Conectar \(c.nombre)",
                ayuda: "El asistente de la nube podrá buscar, leer y bajar tus archivos (y subir, preguntando). Crea el ID de cliente en \(c.consola).",
                control: .vista { _ in AnyView(FilaConexion(id: c.id)) }))
        }
        // Los conectores MCP del agente (Windows 8e7bdec3).
        filas.append(FilaAjuste(
            id: "conectores", seccion: .asistente, grupo: Lengua.t("conectores-titulo"), titulo: Lengua.t("conectores-titulo"),
            ayuda: Lengua.t("conectores-desc"),
            control: .vista { _ in AnyView(SeccionConectores()) }))
        return filas
    }

    /// Un interruptor de `[jev]`, con su punto azul y su «Restablecer».
    static func filaJev(_ id: String, _ t: TextoInterruptorJev,
                        _ kp: WritableKeyPath<AjustesJev, Bool>) -> FilaAjuste {
        let fabrica = ModeloAjustes.jevDeFabrica
        var f = FilaAjuste(
            id: "jev-\(id)", seccion: .asistente, grupo: JevTextos.actuales.grupo, titulo: t.titulo, ayuda: t.ayuda,
            control: .interruptor(get: { ($0.jev ?? fabrica)[keyPath: kp] },
                                  set: { m, v in m.cambiarJev { $0[keyPath: kp] = v } }))
        f.cambiada = { ($0.jev ?? fabrica)[keyPath: kp] != fabrica[keyPath: kp] }
        f.restablecerOtro = { m in m.cambiarJev { $0[keyPath: kp] = fabrica[keyPath: kp] } }
        return f
    }

    // MARK: Sincro, Apariencia, Avanzado

    static var sincro: [FilaAjuste] {
        let g = Lengua.t("ajustes2-g-sincro")
        return [
            interruptor(.sincro, g, "presencia", Lengua.t("ajustes2-presencia"),
                        "Tus otros aparatos ven este \(esteAparato) en cuanto abren Sincronizar. Apagado no se abre ninguna puerta en la red.",
                        \.sincroPresencia),
            interruptor(.sincro, g, "automatica", "Sincronizar sola con los aparatos del grupo",
                        "Al aparecer un aparato del grupo en la Wi‑Fi, 30 s después de un cambio y cada 10 min, mientras PinDesk está abierto; también con las personas de los chats compartidos. Se pausa en modo de bajo consumo.",
                        \.sincroAutomatica),
            interruptor(.sincro, g, "lo-mio", Lengua.t("ajustes2-lo-mio"),
                        "Al sincronizar, lo de este \(esteAparato) se impone: del otro lado solo llega lo que aquí no existe. Es como empieza el interruptor de «¿Qué sincronizar?».",
                        \.sincroLoMioManda),
        ]
    }

    static var apariencia: [FilaAjuste] {
        var tema = FilaAjuste(
            id: "tema", seccion: .apariencia, grupo: Lengua.t("ajustes2-g-tema"), titulo: Lengua.t("modo-noche-titulo"),
            ayuda: "Claro, oscuro, como el \(esteAparato) o Automático (de noche de ocho de la tarde a siete de la mañana). Es de este \(esteAparato): no va en el archivo de ajustes.",
            control: .opcion(Tema.allCases.map(\.nombre),
                             get: { Tema.allCases.firstIndex(of: $0.tema) ?? 0 },
                             set: { m, i in m.tema = Tema.allCases[i] }))
        tema.cambiada = { $0.tema != .sistema }
        tema.restablecerOtro = { $0.tema = .sistema }
        var negro = FilaAjuste(
            id: "negro-puro", seccion: .apariencia, grupo: Lengua.t("ajustes2-g-tema"), titulo: "Negro puro de noche",
            ayuda: "De noche, los fondos a negro del todo: la app, los PDF y los demás documentos, los planos y los lienzos. En una pantalla OLED son píxeles apagados y gastan menos batería. También en el «⋯» de cualquier visor con el modo noche puesto. Es de este \(esteAparato).",
            control: .interruptor(get: { _ in ModoNoche.compartido.negro }, set: { m, v in
                ModoNoche.compartido.negro = v
                m.objectWillChange.send()
            }))
        negro.cambiada = { _ in ModoNoche.compartido.negro }
        negro.restablecerOtro = { m in
            ModoNoche.compartido.negro = false
            m.objectWillChange.send()
        }
        // El estilo de color (Windows 1dd16971, Android 0.220): en
        // pindesk.toml, el mismo que Windows; vale al momento.
        let opciones = [(Lengua.t("ajustes2-estilo-clasico"), "clasico"), (Lengua.t("ajustes2-estilo-aurora"), "aurora")]
        let estilo = toml(.apariencia, Lengua.t("ajustes2-g-tema"), "estilo-color", Lengua.t("ajustes2-estilo-color"),
                          Lengua.t("ajustes2-ayuda-estilo-color"), \.estiloColor) { get, set in
            .opcion(opciones.map(\.0),
                    get: { m in opciones.firstIndex { $0.1 == get(m) } ?? 0 },
                    set: { m, i in
                        set(m, opciones[i].1)
                        // Elegir un estilo devuelve el color al de siempre
                        // (Windows e4601bde: el color manda sobre el estilo).
                        m.cambiar { $0.colorTema = "de-siempre" }
                        EstiloAurora.poner(estilo: opciones[i].1, color: "de-siempre", ultimo: m.valores.colorTemaUltimo)
                        EstiloAurora.repintar()
                    })
        }
        // «¿Qué color de tema quieres?» (Windows e4601bde, Android 0.242):
        // muestras redondas con su nombre; se aplica al momento.
        var color = toml(.apariencia, Lengua.t("ajustes2-g-tema"), "color-tema", Lengua.t("color-tema-titulo"),
                         Lengua.t("color-tema-desc"), \.colorTema) { get, set in
            .vista { m in AnyView(MuestrasDeColorDelTema(modelo: m, get: get, set: set)) }
        }
        color.cambiada = { $0.valores.colorTema != "de-siempre" }
        let apariencia = FilaAjuste(id: "apariencia", seccion: .apariencia, grupo: Lengua.t("ajustes2-g-tema"), titulo: "",
                                    ayuda: "Clásica, Limpia o Sencilla",
                                    control: .vista { _ in AnyView(ElegirApariencia()) })
        return [apariencia, tema, negro, estilo, color]
    }

    static var avanzado: [FilaAjuste] {
        let g = Lengua.t("ajustes2-g-fichero")
        return [
            FilaAjuste(id: "fichero", seccion: .avanzado, grupo: g, titulo: Lengua.t("ajustes2-fichero"),
                       ayuda: "pindesk.toml, el mismo que en tu ordenador. Lo que no está aquí sigue ahí, con sus comentarios. Lo cambiado a mano vale al reiniciar.",
                       control: .vista { m in AnyView(TextoAjuste((m.ficheroAjustes as NSString).lastPathComponent)) }),
            FilaAjuste(id: "datos", seccion: .avanzado, grupo: g, titulo: "Carpeta de datos",
                       ayuda: "Proyectos, capturas, sincronización y el archivo de ajustes viven dentro de PinDesk en este \(esteAparato) (en Archivos › En mi \(esteAparato) › PinDesk).",
                       control: .vista { m in AnyView(TextoAjuste(m.carpetaDatos.path)) }),
            FilaAjuste(id: "version", seccion: .avanzado, grupo: "PinDesk", titulo: "Versión",
                       ayuda: "", control: .vista { _ in AnyView(TextoAjuste(ModeloAjustes.version)) }),
            // La base de datos rapida (Windows 0.25.28, Ajustes › Rendimiento):
            // su estado y «Volver al almacén anterior» / «Activar».
            FilaAjuste(id: "base-rapida", seccion: .avanzado, grupo: Lengua.t("almacen-rapida-titulo"), titulo: "",
                       ayuda: Lengua.t("almacen-rapida-desc"),
                       control: .vista { m in AnyView(FilaBaseRapida(nucleo: m.nucleo)) }),
        ]
    }

    // MARK: Buscar y restablecer

    /// Sin tildes ni mayusculas, para buscar.
    nonisolated static func plano(_ s: String) -> String {
        s.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "es"))
    }

    /// **Los puntos de la fila** para `busqueda` (el buscador de Windows y
    /// Android, `puntuar_ajuste`: sin tildes, en plural, con erratas y
    /// sinonimos en los catorce idiomas). `nil`: no habla de eso.
    public static func puntos(_ f: FilaAjuste, _ busqueda: String) -> UInt32? {
        puntuarAjuste(consulta: busqueda, titulo: f.titulo,
                      resto: "\(f.grupo) \(f.seccion.titulo)", ayuda: f.ayuda)
    }

    /// Si la fila habla de `busqueda`.
    public static func coincide(_ f: FilaAjuste, _ busqueda: String) -> Bool {
        puntos(f, busqueda) != nil
    }

    /// **Las que coinciden de TODAS las secciones, lo mejor primero** (Windows
    /// 1d1106a6): las erratas solo si no hay nada mejor.
    public static func buscar(_ busqueda: String) -> [FilaAjuste] {
        let con = todas.enumerated().compactMap { i, f in puntos(f, busqueda).map { (p: $0, i: i, f: f) } }
        let n = max(1, palabrasBuscadas(consulta: busqueda))
        let mejor = con.map { $0.p / n }.max() ?? 0
        let buenas = mejor >= 150 ? con.filter { $0.p / n >= 75 } : con
        return buenas.sorted { $0.p != $1.p ? $0.p > $1.p : $0.i < $1.i }.map(\.f)
    }

    /// Si algo de la seccion no esta como de fabrica.
    public static func hayCambios(en s: SeccionAjustes, _ m: ModeloAjustes) -> Bool { hayCambios(de(s), m) }

    static func hayCambios(_ filas: [FilaAjuste], _ m: ModeloAjustes) -> Bool {
        filas.contains { $0.restablecible && $0.cambiada(m) }
    }

    /// «Restablecer <seccion>»: lo del TOML en un solo paso de «Deshacer».
    public static func restablecer(_ s: SeccionAjustes, _ m: ModeloAjustes) { restablecer(de(s), m) }

    static func restablecer(_ filas: [FilaAjuste], _ m: ModeloAjustes) {
        let fabrica = m.fabrica
        m.cambiar { a in
            for f in filas { f.restablecer?(&a, fabrica) }
        }
        let deOrganizar = filas.filter { $0.restablecerOrganizar != nil && $0.cambiada(m) }
        if !deOrganizar.isEmpty {
            let fabricaOrganizar = m.fabricaOrganizar
            m.cambiarOrganizar { a in
                for f in deOrganizar { f.restablecerOrganizar?(&a, fabricaOrganizar) }
            }
        }
        for f in filas where f.cambiada(m) { f.restablecerOtro?(m) }
    }

    /// Vuelve una fila a fabrica.
    public static func restablecer(_ f: FilaAjuste, _ m: ModeloAjustes) {
        if let r = f.restablecer {
            let fabrica = m.fabrica
            m.cambiar { r(&$0, fabrica) }
        }
        if let r = f.restablecerOrganizar {
            let fabrica = m.fabricaOrganizar
            m.cambiarOrganizar { r(&$0, fabrica) }
        }
        f.restablecerOtro?(m)
    }

    /// El `Almacen` de la app, para lo que lo necesita (las claves de la
    /// nube). Lo pone la vista de Ajustes.
    static weak var almacen: Almacen?
}

// MARK: - Piezas de las filas

/// Un valor que solo se lee (la carpeta, la version), seleccionable.
struct TextoAjuste: View {
    let texto: String
    init(_ texto: String) { self.texto = texto }

    var body: some View {
        Text(texto)
            .font(.caption.monospaced())
            .foregroundStyle(.secondary)
            .textSelection(.enabled)
    }
}

/// **La voz del iPad para un idioma** (`Preferencias::voz_de` de Windows):
/// «Automática» o una de las del sistema, con «Escuchar».
struct EleccionVozIPad: View {
    let lengua: String
    @ObservedObject var modelo: ModeloAjustes

    private static let altavoz = AVSpeechSynthesizer()

    private var voces: [AVSpeechSynthesisVoice] {
        AVSpeechSynthesisVoice.speechVoices()
            .filter { VozAlta.partes($0.language).lengua == lengua }
            .sorted {
                if $0.quality.rawValue != $1.quality.rawValue { return $0.quality.rawValue > $1.quality.rawValue }
                return $0.name.localizedStandardCompare($1.name) == .orderedAscending
            }
    }

    var body: some View {
        let lista = voces
        HStack {
            if lista.isEmpty {
                Text("El \(esteAparato) no tiene voces de este idioma.").font(.caption).foregroundStyle(.secondary)
            } else {
                Picker("Voz", selection: Binding(
                    get: { VozAlta.preferida(lengua: lengua) ?? "" },
                    set: { nueva in
                        VozAlta.ponerPreferida(nueva.isEmpty ? nil : nueva, lengua: lengua)
                        modelo.objectWillChange.send()
                    })) {
                    Text("Automática (la más natural)").tag("")
                    ForEach(lista, id: \.identifier) { v in
                        Text("\(VozAlta.nombre(de: v)) · \(v.language)").tag(v.identifier)
                    }
                }
                .pickerStyle(.menu)
                .labelsHidden()
                Spacer()
                Button("Escuchar", action: escuchar)
                    .buttonStyle(.borderless)
            }
        }
    }

    private func escuchar() {
        let muestras = ["es": "Hola, así leo tus documentos.", "en": "Hello, this is how I read your documents.",
                        "pt": "Olá, é assim que leio os teus documentos.", "fr": "Bonjour, voici comment je lis vos documents.",
                        "de": "Hallo, so lese ich deine Dokumente.", "it": "Ciao, così leggo i tuoi documenti."]
        let frase = AVSpeechUtterance(string: muestras[lengua] ?? "PinDesk")
        frase.voice = VozAlta.voz(para: lengua, preferida: VozAlta.preferida(lengua: lengua), voces: voces)
        Self.altavoz.stopSpeaking(at: .immediate)
        Self.altavoz.speak(frase)
    }
}

/// «Claves de la nube…»: la hoja de las claves del asistente (la misma que
/// abre el chat «Asistente»). Al cerrarla se relee el TOML (el motor se
/// pudo cambiar alli).
struct BotonClavesAsistente: View {
    @ObservedObject var modelo: ModeloAjustes
    @State private var abierta = false

    var body: some View {
        Button("Poner o cambiar las claves…") { abierta = true }
            .buttonStyle(.borderless)
            .disabled(FilasAjustes.almacen == nil)
        .sheet(isPresented: $abierta, onDismiss: { Task { await modelo.cargar() } }) {
            if let almacen = FilasAjustes.almacen {
                HojaClaves(almacen: almacen)
            }
        }
    }
}

/// La escala de la interfaz en Ajustes → General → Ventanas (la del chat,
/// `EscalaChat`), como el Mac (`VistaAjustes.swift`).
struct ControlEscalaInterfaz: View {
    @AppStorage(EscalaChat.clave) private var escala = EscalaChat.porDefecto

    var body: some View {
        Picker("", selection: Binding(get: { EscalaChat.valida(escala) }, set: { escala = $0 })) {
            ForEach(EscalaChat.escalones, id: \.self) { n in
                Text(verbatim: "\(n) %").tag(n)
            }
        }
        .labelsHidden()
        .pickerStyle(.menu)
        .fixedSize()
    }
}

/// El menu del idioma: «el del aparato» y los catorce, con su nombre en su
/// lengua («日本語», «العربية»), para que lo encuentre quien no lee el actual.
struct SelectorDeIdioma: View {
    @ObservedObject var modelo: ModeloAjustes
    let get: @MainActor (ModeloAjustes) -> String
    let set: @MainActor (ModeloAjustes, String) -> Void

    var body: some View {
        Picker("", selection: Binding(get: { get(modelo) }, set: { set(modelo, $0) })) {
            ForEach(Lengua.opciones, id: \.valor) { o in
                Text(verbatim: o.nombre).tag(o.valor)
            }
        }
        .labelsHidden()
        .pickerStyle(.menu)
        .fixedSize()
    }
}


/// Quien contesta de verdad con lo que dicen los ajustes: sin elegir, la nube
/// que tenga clave y, sin ninguna, la de Apple.
enum QuienContesta {
    static let apple = "apple"

    static func elegido(_ ajuste: String) -> String {
        let v = iaQueMotor(ajustes: AjustesIa(motor: ajuste, pensar: nil, documentosALaNube: ""))
        return !v.conClave && EstadoDeLaIaDeApple.hay ? apple : v.proveedor
    }
}

/// **Quién contesta**: la de Apple (gratis), si el aparato la tiene, y debajo
/// Claude y DeepSeek en dos tarjetas del mismo ancho; la elegida con borde de su
/// color, fondo tenido y marca.
struct TarjetasDeQuienContesta: View {
    let elegido: String
    let elegir: (String) -> Void
    private let apple = EstadoDeLaIaDeApple.hay ? EstadoDeLaIaDeApple.ahora() : nil

    init(elegido: String, elegir: @escaping (String) -> Void) {
        self.elegido = elegido
        self.elegir = elegir
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let apple {
                tarjeta(QuienContesta.apple, "Apple", apple.texto, Color(hex: 0x34C759))
                if let ampliar = apple.ampliar { Button("Ver cómo tener más…", action: ampliar).buttonStyle(.borderless) }
            }
            lasDeClave
        }
    }

    private var lasDeClave: some View {
        HStack(spacing: 10) {
            tarjeta("claude", "Claude", Lengua.t("ajustes2-proveedor-claude-desc"), Color(hex: 0xD97757))
            tarjeta("deepseek", "DeepSeek", Lengua.t("ajustes2-proveedor-deepseek-desc"), Color(hex: 0x4D6BFE))
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: 440)
    }

    private func tarjeta(_ id: String, _ nombre: String, _ desc: String, _ color: Color) -> some View {
        let si = elegido == id
        return Button { elegir(id) } label: {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Circle().fill(color).frame(width: 22, height: 22)
                        .overlay(Text(String(nombre.prefix(1))).font(.caption.bold()).foregroundStyle(.white))
                    Text(nombre).font(.headline)
                    Spacer()
                    if si { Image(systemName: "checkmark.circle.fill").foregroundStyle(color) }
                }
                Text(desc).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(10)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(si ? color.opacity(0.12) : Color.secondary.opacity(0.06), in: RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(si ? color : Color.secondary.opacity(0.25), lineWidth: si ? 2 : 1))
            .contentShape(RoundedRectangle(cornerRadius: 12))
        }
        .buttonStyle(.plain)
    }
}

/// **Las muestras del color del tema**: el de siempre, negro puro, el del
/// sistema y los doce de la paleta, en dos filas, con su nombre debajo y la
/// marca en el elegido.
struct MuestrasDeColorDelTema: View {
    @ObservedObject var modelo: ModeloAjustes
    let get: @MainActor (ModeloAjustes) -> String
    let set: @MainActor (ModeloAjustes, String) -> Void
    private let colores = coloresDelTema()

    private func relleno(_ c: ColorDelTema) -> AnyShapeStyle {
        switch c.nombre {
        case "negro": return AnyShapeStyle(Color.black)
        case "de-windows": return AnyShapeStyle(Color.accentColor)
        case "de-siempre": return AnyShapeStyle(LinearGradient(colors: [Color(hex: 0x006561), Color(hex: 0x3CDBD5)],
                                                               startPoint: .topLeading, endPoint: .bottomTrailing))
        default: return AnyShapeStyle(Color(hex: c.semilla ?? 0x888888))
        }
    }

    private func nombre(_ c: ColorDelTema) -> String {
        c.nombre == "de-windows" ? "Del sistema" : Lengua.t(c.clave)
    }

    var body: some View {
        let elegido = get(modelo)
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 58, maximum: 72), spacing: 6)], spacing: 12) {
            ForEach(colores, id: \.nombre) { c in
                Button {
                    set(modelo, c.nombre)
                    if c.semilla != nil { modelo.cambiar { $0.colorTemaUltimo = c.nombre } }
                    EstiloAurora.poner(estilo: modelo.valores.estiloColor, color: c.nombre, ultimo: modelo.valores.colorTemaUltimo)
                    EstiloAurora.repintar()
                } label: {
                    VStack(spacing: 3) {
                        Circle().fill(relleno(c))
                            .frame(width: 34, height: 34)
                            .overlay(Circle().strokeBorder(Color.primary.opacity(0.15), lineWidth: 1))
                            .overlay {
                                if elegido == c.nombre {
                                    Image(systemName: "checkmark").font(.caption.bold()).foregroundStyle(.white)
                                }
                            }
                        Text(nombre(c)).font(.caption2).lineLimit(1).minimumScaleFactor(0.75).foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .help(elegido == c.nombre ? "\(nombre(c)) · \(Lengua.t("color-tema-elegido"))" : nombre(c))
            }
        }
    }
}

extension Notification.Name {
    /// Cambio el color del tema: las ventanas que siguen a Aurora se repintan.
    public static let pindeskColorDelTema = Notification.Name("PinDeskColorDelTema")
}

/// **La fila de la base de datos rápida** (Windows `fila_base_rapida`): la
/// línea de su estado, lo que es y cuánto ocupa, y el botón de volver (con
/// su pregunta) o de activar. El estado lo da `Nucleo.baseRapida()`.
struct FilaBaseRapida: View {
    let nucleo: Nucleo
    @State private var b: BaseRapidaMac?
    @State private var preguntar = false

    private var linea: String {
        guard let b else { return Lengua.t("almacen-rapida-titulo") }
        switch b.estado {
        case "activa": return Lengua.t("almacen-rapida-activa")
        case "migrando": return Lengua.t("almacen-rapida-migrando", ["porcentaje": Int(b.porcentaje)])
        default: return Lengua.t("almacen-rapida-espera", ["motivo": Lengua.t(b.motivo ?? "almacen-motivo-apagada")])
        }
    }

    private var ayuda: String {
        var a = Lengua.t("almacen-rapida-desc")
        if let b, b.megas > 0 { a += " · " + Lengua.t("almacen-rapida-ocupa", ["mb": String(b.megas)]) }
        return a
    }

    var body: some View {
        // El boton debajo: en el iPhone no cabe al lado del texto.
        VStack(alignment: .leading, spacing: 10) {
            VStack(alignment: .leading, spacing: 3) {
                Text(linea).foregroundStyle(Paleta.v2.texto)
                Text(ayuda).font(.caption).foregroundStyle(Paleta.v2.gris)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Button(Lengua.t(b?.encendida ?? true ? "almacen-rapida-volver" : "almacen-rapida-activar")) {
                if b?.encendida ?? true { preguntar = true } else { cambiar() }
            }
            .buttonStyle(.bordered)
        }
        .task {
            // Mientras migra, el porcentaje avanza: se relee cada poco.
            while !Task.isCancelled {
                b = nucleo.baseRapida()
                try? await Task.sleep(for: .seconds(b?.estado == "migrando" ? 1 : 10))
            }
        }
        .confirmationDialog(Lengua.t("almacen-rapida-confirmar-titulo"), isPresented: $preguntar, titleVisibility: .visible) {
            Button(Lengua.t("almacen-rapida-volver"), role: .destructive) { cambiar() }
        } message: {
            Text(Lengua.t("almacen-rapida-confirmar-texto"))
        }
    }

    private func cambiar() {
        b = (try? nucleo.baseRapidaCambiar()) ?? nucleo.baseRapida()
    }
}
