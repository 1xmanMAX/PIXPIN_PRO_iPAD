// **Como se reparten los ajustes** (el usuario, 23-dic: «se ve muy mal y es
// muy poco intuitiva»): una portada corta por temas y pantallas pequenas, con
// lo de diario arriba y lo raro en su propia pantalla. Las filas son las de
// siempre (`FilasAjustes`, con las secciones de Windows por debajo): aqui solo
// se dice donde sale cada una, y una prueba mira que no falte ni se repita
// ninguna.

import SwiftUI

/// Un tema de la portada.
enum PantallaAjustes: String, CaseIterable, Identifiable, Hashable {
    case aparato, apariencia, funciones, recordatorios, siri, voz, asistente, documentos, lienzo, palabras, sincro, privacidad, avanzado

    var id: String { rawValue }

    /// Los de la portada, por bloques (el aparato va arriba, aparte).
    static let portada: [[PantallaAjustes]] = [
        [.apariencia, .funciones], [.recordatorios, .siri, .voz, .asistente],
        [.documentos, .lienzo, .palabras], [.sincro, .privacidad, .avanzado],
    ]

    var titulo: String {
        switch self {
        case .aparato: "Este \(esteAparato)"
        case .apariencia: "Apariencia"
        case .funciones: "Funciones que uso"
        case .recordatorios: "Recordatorios y llamadas"
        case .siri: "Siri"
        case .voz: "Voz y dictado"
        case .asistente: "Asistente"
        case .documentos: "Documentos y planos"
        case .lienzo: "Lienzo"
        case .palabras: "Palabras mágicas"
        case .sincro: "Sincronización"
        case .privacidad: "Privacidad"
        case .avanzado: "Avanzado"
        }
    }

    /// Lo que se encuentra dentro, en pocas palabras.
    var resumen: String {
        switch self {
        case .aparato: "Nombre y cuenta"
        case .apariencia: "Claro u oscuro, color, tamaño e idioma"
        case .funciones: "Qué se ve y qué se abre al entrar"
        case .recordatorios: "Cómo te avisa y cuánto antes"
        case .siri: "Qué puedes pedirle"
        case .voz: "Leer en voz alta, dictar y llamadas con IA"
        case .asistente: "Quién contesta, claves y conexiones"
        case .documentos: "Medidas, PDF y capturas"
        case .lienzo: "Imán, trazo y herramientas"
        case .palabras: "Copia una y se abre su herramienta"
        case .sincro: "Con el PC, el Mac y el móvil"
        case .privacidad: "Qué sale de aquí, permisos y licencias"
        case .avanzado: "Datos, versión y volver a fábrica"
        }
    }

    var icono: String {
        switch self {
        case .aparato: esteAparato == "iPhone" ? "iphone" : "ipad"
        case .apariencia: "paintpalette.fill"
        case .funciones: "square.grid.2x2.fill"
        case .recordatorios: "phone.fill"
        case .siri: "waveform"
        case .voz: "speaker.wave.2.fill"
        case .asistente: "sparkles"
        case .documentos: "doc.text.fill"
        case .lienzo: "scribble.variable"
        case .palabras: "wand.and.stars"
        case .sincro: "arrow.triangle.2.circlepath"
        case .privacidad: "hand.raised.fill"
        case .avanzado: "gearshape.fill"
        }
    }

    var color: Color {
        switch self {
        case .aparato: .blue
        case .apariencia: .purple
        case .funciones: .orange
        case .recordatorios: .green
        case .siri: .indigo
        case .voz: .pink
        case .asistente: .blue
        case .documentos: .red
        case .lienzo: .teal
        case .palabras: .yellow
        case .sincro: .cyan
        case .privacidad: .blue
        case .avanzado: .gray
        }
    }

    /// Las secciones de Windows de donde salen sus filas.
    private var secciones: [SeccionAjustes] {
        switch self {
        case .aparato, .funciones, .siri, .documentos, .privacidad: [.general]
        case .apariencia: [.apariencia, .general]
        case .recordatorios: [.general, .tareas]
        case .voz: [.voz]
        case .asistente: [.asistente]
        case .lienzo: [.lienzo]
        case .palabras: [.pinear]
        case .sincro: [.sincro]
        case .avanzado: [.avanzado]
        }
    }

    /// Las que pinta su propia pantalla, con secciones hechas a mano.
    var propias: [String] {
        switch self {
        case .funciones: ["funciones-que-uso"]
        case .recordatorios: ["avisos-tareas"]
        default: []
        }
    }

    var grupos: [GrupoDeAjustes] {
        switch self {
        case .aparato: [.init(nil, ["compra", "cuenta"])]
        case .apariencia: [
                .init(nil, ["apariencia"]),
                .init("Tema", ["tema", "negro-puro"]),
                .init("Color", ["color-tema", "estilo-color"]),
                .init("Texto", ["escala", "idioma"]),
            ]
        case .funciones: []
        case .recordatorios: [
                .init("Palabras que marcan una tarea", ["tareas-urgente", "tareas-muy-urgente"],
                      pie: "Si una tarea lleva alguna de estas palabras, sale como urgente.", aparte: "exclamationmark.circle"),
            ]
        case .siri: [.init(nil, ["siri"])]
        case .privacidad: [.init(nil, ["privacidad"])]
        case .voz: [
                // Una u otra, segun la version (`VersionDeLaApp`).
                .init("Leer en voz alta", ["voz-habla", "voces-microsoft", "voces-apple"]),
                .init("Voz de cada idioma", ["voz-es", "voz-en", "voz-pt", "voz-fr", "voz-de", "voz-it"],
                      aparte: "person.wave.2"),
                .init("Pasar la voz a texto", ["voz-motor"]),
                .init("Llamada con IA", ["llamada-*"], aparte: "phone.bubble"),
            ]
        case .asistente: [
                .init("Quién contesta", ["asistente-motor", "asistente-claves", "estado-ia"]),
                .init("Tu compañero", ["asistente-companero"], aparte: "cursorarrow.rays"),
                .init("Cómo trabaja", ["asistente-pensar", "asistente-docs", "asistente-revisar", "asistente-borrar-locales"],
                      aparte: "brain"),
                .init("Conexiones y conectores", ["conexion-*", "conectores"], aparte: "link"),
                .init("Jev", ["clave-typesafe", "jev-*"], aparte: "person.2.wave.2"),
            ]
        case .documentos: [
                .init("Planos y 3D", ["unidad-medidas"]),
                .init("PDF", ["pdf-aligerar", "pdf-nivel"]),
                .init("Capturas", ["caducidad"]),
            ]
        case .lienzo: [
                .init("Trazo", ["suavizado"]),
                .init("Imán", ["iman", "iman-*"]),
                .init("Herramientas de la barra", ["herramientas-donde", "herramienta-*"], aparte: "paintbrush.pointed", porGrupos: true),
            ]
        case .palabras: [.init(nil, ["magia-*"])]
        case .sincro: [.init(nil, ["presencia", "automatica", "lo-mio"])]
        case .avanzado: [
                .init("PinDesk", ["version", "base-rapida"]),
                .init("Dónde está todo", ["datos", "fichero"]),
            ]
        }
    }

    /// Todas sus filas, tambien las de sus pantallas de dentro.
    @MainActor var filas: [FilaAjuste] {
        let hay = secciones.flatMap(FilasAjustes.de)
        return hay.filter { f in propias.contains(f.id) || grupos.contains { $0.lleva(f.id) } }
    }

    /// Las de un grupo, en su orden.
    @MainActor func filas(de g: GrupoDeAjustes) -> [FilaAjuste] {
        let hay = secciones.flatMap(FilasAjustes.de)
        var v: [FilaAjuste] = []
        for id in g.ids {
            for f in hay where GrupoDeAjustes.casa(f.id, id) && !v.contains(where: { $0.id == f.id }) { v.append(f) }
        }
        return v
    }

    /// Donde sale la fila `id`: su pantalla y, si va en una de dentro, cual.
    @MainActor static func donde(_ id: String) -> RutaDeAjustes? {
        for p in allCases {
            if p.propias.contains(id) { return RutaDeAjustes(pantalla: p, dentro: nil, fila: id) }
            if let g = p.grupos.first(where: { $0.lleva(id) }) {
                return RutaDeAjustes(pantalla: p, dentro: g.aparte == nil ? nil : g.titulo, fila: id)
            }
        }
        return nil
    }
}

/// Un trozo de una pantalla: sus filas juntas o, con `aparte`, una linea que
/// lleva a su propia pantalla.
struct GrupoDeAjustes {
    let titulo: String?
    /// Los ids de las filas; «algo-*», todas las que empiezan asi.
    let ids: [String]
    let pie: String?
    /// El icono de la linea que lleva a su pantalla; nada, va a la vista.
    let aparte: String?
    /// Con los titulos de sus propios grupos (las herramientas de la barra).
    let porGrupos: Bool

    init(_ titulo: String?, _ ids: [String], pie: String? = nil, aparte: String? = nil, porGrupos: Bool = false) {
        self.titulo = titulo
        self.ids = ids
        self.pie = pie
        self.aparte = aparte
        self.porGrupos = porGrupos
    }

    static func casa(_ id: String, _ patron: String) -> Bool {
        patron.hasSuffix("*") ? id.hasPrefix(patron.dropLast()) : id == patron
    }

    func lleva(_ id: String) -> Bool { ids.contains { Self.casa(id, $0) } }
}

/// Adonde se va: una pantalla, quiza la de dentro, y la fila que se busca.
struct RutaDeAjustes: Hashable {
    let pantalla: PantallaAjustes
    var dentro: String?
    var fila: String?
}
