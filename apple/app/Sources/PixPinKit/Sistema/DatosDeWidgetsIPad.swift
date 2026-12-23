// Lo que ensenan los widgets de PixPin (`xcode/Widgets/`): las ultimas
// capturas de la galeria y los avisos (recordatorios, tareas y clases). Es la alternativa del iPad al
// centro de la bandeja de Windows (`centro_bandeja/`: ultimas capturas,
// favoritos).
//
// Los widgets no ven la carpeta de datos (ni llevan el nucleo): la app les
// deja `widgets.json` y unas miniaturas en el buzon del App Group
// (`BuzonCompartido`) al abrirse, al volver a primer plano, al irse al
// fondo y con calma tras cada cambio, y le dice a WidgetKit que relea.

import Foundation
import ImageIO
import PixPinCore
import UIKit
import UniformTypeIdentifiers
import WidgetKit

@MainActor
public final class DatosDeWidgetsIPad {
    public static let compartido = DatosDeWidgetsIPad()

    /// Cuantas capturas y tareas se dejan (las que caben en el grande).
    nonisolated static let capturas = 6
    nonisolated static let tareas = 8
    nonisolated static let deLaLista = 30
    /// El lado de las miniaturas (px).
    nonisolated static let ladoMiniatura = 360

    private weak var almacen: Almacen?
    private var observadores: [NSObjectProtocol] = []
    private var tarea: Task<Void, Never>?

    init() {}

    func empezar(_ almacen: Almacen) {
        guard self.almacen == nil else { return }
        self.almacen = almacen
        let nombres: [Notification.Name] = [
            .pixpinCambioLocal, .pixpinTrajoCambios, .pixpinTareasCambiadas,
            UIApplication.didBecomeActiveNotification, UIApplication.didEnterBackgroundNotification,
        ]
        for n in nombres {
            observadores.append(NotificationCenter.default.addObserver(forName: n, object: nil, queue: .main) { [weak self] aviso in
                let ya = aviso.name == UIApplication.didEnterBackgroundNotification
                MainActor.assumeIsolated { self?.escribir(conCalma: !ya) }
            })
        }
        escribir(conCalma: true)
    }

    /// Escribe lo de los widgets (con calma: tres segundos despues del
    /// ultimo cambio).
    func escribir(conCalma: Bool) {
        guard let almacen else { return }
        let raiz = BuzonCompartido.raiz()
        let textos = DatosDeWidgets.Textos(titulo: Lengua.t("rec-titulo"), nada: Lengua.t("widget-hoy-nada"),
                                           vencidas: Lengua.t("prog-vencidas"))
        let nucleo = almacen.nucleo
        tarea?.cancel()
        tarea = Task {
            if conCalma {
                try? await Task.sleep(for: .seconds(3))
                guard !Task.isCancelled else { return }
            }
            let (cambio, avisos) = await Task.detached(priority: .utility) {
                DatosDeWidgetsIPad.escribir(nucleo: nucleo, textos: textos, en: raiz)
            }.value
            if cambio { WidgetCenter.shared.reloadAllTimelines() }
            ActividadesEnVivo.ponerProximo(avisos)
        }
    }

    /// Los pone al dia ya, sin esperar a la app (Siri y los propios
    /// widgets cambian tareas sin abrirla).
    static func alDia(nucleo: Nucleo) async {
        let textos = DatosDeWidgets.Textos(titulo: Lengua.t("rec-titulo"), nada: Lengua.t("widget-hoy-nada"),
                                           vencidas: Lengua.t("prog-vencidas"))
        let raiz = BuzonCompartido.raiz()
        let (cambio, avisos) = await Task.detached(priority: .userInitiated) {
            DatosDeWidgetsIPad.escribir(nucleo: nucleo, textos: textos, en: raiz)
        }.value
        if cambio { WidgetCenter.shared.reloadAllTimelines() }
        ActividadesEnVivo.ponerProximo(avisos)
        await ActividadesEnVivo.alDia()
    }

    /// Lee del nucleo, escribe `widgets.json` y las miniaturas. `true` si
    /// cambio algo, y los avisos (bloqueante). Sin buzon, por el llavero y sin
    /// capturas.
    nonisolated static func escribir(nucleo: Nucleo, textos: DatosDeWidgets.Textos,
                                     en raiz: URL?) -> (Bool, [DatosDeWidgets.Aviso]) {
        let ahora = Date()
        let desfase = desfaseLocalMs(ahora)
        let ahoraMs = Int64(ahora.timeIntervalSince1970 * 1000)
        let listas = (try? nucleo.tareas(desfaseMs: desfase)) ?? []
        let atendidos = AtendidosDelWidget.leer()
        let puestos = (try? nucleo.recordatorios(desfaseLocalMs: desfase)) ?? []
        // Una nota de voz con hora suena como una llamada.
        let deVoz = Set(puestos.filter { $0.tarea == nil }.filter {
            ((try? nucleo.llamadaSecreta(chat: $0.chat, mensaje: $0.id)) ?? nil) != nil
        }.map { "\($0.chat)/\($0.id)" })
        let vivos = avisos(puestos, clases: nucleo.avisosDelHorario(desfaseMs: desfase), ahoraMs: ahoraMs,
                           listas: listas, deVoz: deVoz)
        let conLoAtendido = atendidos.juntar(vivos, listas: listas, ahoraMs: ahoraMs)
        let datos = DatosDeWidgets(
            escrita: ahoraMs,
            capturas: raiz.map { ultimasCapturas(nucleo: nucleo, desfase: desfase, en: $0) } ?? [],
            tareasDeHoy: tareasDeHoy(listas),
            avisos: conLoAtendido, textos: textos,
            lista: lista(listas, avisos: conLoAtendido, hechas: Set(atendidos.hechas.keys)),
            pendientes: listas.reduce(0) { $0 + Int($1.pendientes) })
        guard let raiz else {
            if BuzonCompartido.widgetsDelLlavero().map(datos.dicenLoMismo(que:)) == true { return (false, conLoAtendido) }
            return (BuzonCompartido.widgetsAlLlavero(datos), conLoAtendido)
        }
        if BuzonCompartido.leerWidgets(en: raiz).map(datos.dicenLoMismo(que:)) == true { return (false, conLoAtendido) }
        return ((try? BuzonCompartido.escribirWidgets(datos, en: raiz)) != nil, conLoAtendido)
    }

    /// Las ultimas capturas, con sus miniaturas ya en el buzon.
    nonisolated static func ultimasCapturas(nucleo: Nucleo, desfase: Int64, en raiz: URL) -> [DatosDeWidgets.Captura] {
        let fotos = ((try? nucleo.galeria(desde: 0, cuantos: 24, dias: 0, desfaseMs: desfase))?.capturas ?? [])
            .filter { !$0.esVideo }
            .prefix(capturas)
        let carpeta = DatosDeWidgets.carpetaMiniaturas(en: raiz)
        try? FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
        var hechas: [DatosDeWidgets.Captura] = []
        for c in fotos {
            let nombre = nombreDeMiniatura(c)
            let destino = carpeta.appendingPathComponent(nombre)
            if !FileManager.default.fileExists(atPath: destino.path) {
                guard miniatura(de: URL(fileURLWithPath: c.ruta), a: destino) else { continue }
            }
            hechas.append(.init(miniatura: nombre, nombre: c.nombre, cuando: c.cuando))
        }
        // Las miniaturas que ya no se ensenan, fuera.
        let quedan = Set(hechas.map(\.miniatura))
        for n in (try? FileManager.default.contentsOfDirectory(atPath: carpeta.path)) ?? [] where !quedan.contains(n) {
            try? FileManager.default.removeItem(at: carpeta.appendingPathComponent(n))
        }
        return hechas
    }

    /// El nombre de la miniatura de una captura: cambia si cambia la foto.
    nonisolated static func nombreDeMiniatura(_ c: CapturaGaleria) -> String {
        var h: UInt64 = 1469598103934665603
        for b in "\(c.nombre)|\(c.cuando)|\(c.bytes)".utf8 {
            h = (h ^ UInt64(b)) &* 1099511628211
        }
        return String(h, radix: 16) + ".jpg"
    }

    /// Una miniatura JPEG de `origen` (sin cargar la foto entera).
    nonisolated static func miniatura(de origen: URL, a destino: URL) -> Bool {
        guard let fuente = CGImageSourceCreateWithURL(origen as CFURL, nil) else { return false }
        let opciones: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: ladoMiniatura,
        ]
        guard let foto = CGImageSourceCreateThumbnailAtIndex(fuente, 0, opciones as CFDictionary),
              let salida = CGImageDestinationCreateWithURL(destino as CFURL, UTType.jpeg.identifier as CFString, 1, nil) else {
            return false
        }
        CGImageDestinationAddImage(salida, foto, [kCGImageDestinationLossyCompressionQuality: 0.8] as CFDictionary)
        return CGImageDestinationFinalize(salida)
    }

    /// **Las tareas de hoy sin hora**: lo pendiente apuntado hoy.
    nonisolated static func tareasDeHoy(_ listas: [ListaTareas]) -> [DatosDeWidgets.Tarea] {
        let todas = listas.flatMap { l in
            l.tareas.filter { !$0.hecha && $0.recuerda == nil && $0.dias == 0 }.map {
                DatosDeWidgets.Tarea(titulo: $0.texto, proyecto: l.guardados ? "Mensajes guardados" : l.nombreChat,
                                     hecha: false, id: AccionesApp.idDeTarea(l, $0))
            }
        }
        return Array(todas.prefix(tareas))
    }

    /// **La lista de tareas del widget**: primero lo que tiene hora, por ella;
    /// luego lo demas, cada lista junta y la mas nueva antes. Lo que se acaba
    /// de marcar (`hechas`) se queda en su sitio, tachado.
    nonisolated static func lista(_ listas: [ListaTareas], avisos: [DatosDeWidgets.Aviso] = [],
                                  hechas: Set<String> = []) -> [DatosDeWidgets.Tarea] {
        let conAviso = Dictionary(avisos.compactMap { a in a.id.map { ($0, a) } }, uniquingKeysWith: { a, _ in a })
        let todas = listas.sorted { $0.cuando > $1.cuando }.flatMap { l in
            l.tareas.compactMap { t -> DatosDeWidgets.Tarea? in
                let id = AccionesApp.idDeTarea(l, t)
                guard !t.hecha || hechas.contains(id) else { return nil }
                let titulo = t.texto.trimmingCharacters(in: .whitespacesAndNewlines)
                return .init(titulo: titulo.isEmpty ? "🖼" : titulo, proyecto: l.guardados ? "Mensajes guardados" : l.nombreChat,
                             hecha: t.hecha, id: id, cuando: conAviso[id]?.cuando ?? t.recuerda.map { milisegundos(fechaDeLocales($0)) },
                             llamada: conAviso[id]?.llamada)
            }
        }
        let conHora = todas.filter { $0.cuando != nil }.sorted { $0.cuando! < $1.cuando! }
        return Array((conHora + todas.filter { $0.cuando == nil }).prefix(deLaLista))
    }

    /// El aviso de lo que esta sonando o se marca, para que su tarjeta siga.
    static func sono(chat: String, id: String, nombreChat: String, cuando: Date, texto: String,
                     tarea: TareaRecordada?, llamada: Bool) {
        var titulo = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        if titulo.hasPrefix("☑") { titulo = titulo.dropFirst().trimmingCharacters(in: .whitespaces) }
        let ms = milisegundos(cuando)
        // El de una tarea se busca luego por su lista y lo que dice.
        let suyo = tarea.map { "\(chat)/\($0.lista)/\($0.indice)/" } ?? AtendidosDelWidget.idDeMensaje(chat, id, ms)
        AtendidosDelWidget.cambiar {
            $0.poner(.init(titulo: titulo.isEmpty ? "⏰" : titulo, donde: nombreChat, cuando: ms,
                           clase: tarea == nil ? .mensaje : .tarea, id: suyo, llamada: llamada))
        }
    }

    /// El id de la tarea de un recordatorio, si es de una.
    private nonisolated static func idDeSuTarea(_ r: RecordatorioMac, _ listas: [ListaTareas]) -> String? {
        guard let suya = r.tarea,
              let l = listas.first(where: { $0.chat == r.chat && $0.mensaje == suya.lista }),
              let t = l.tareas.first(where: { $0.indice == suya.indice }) else { return nil }
        return AccionesApp.idDeTarea(l, t)
    }

    /// **Lo que avisa**, por su hora: las tareas vencidas (las tres ultimas) y
    /// lo que viene de tareas, mensajes, llamadas y clases. Los avisos previos
    /// de una tarea no salen: ya esta ella.
    nonisolated static func avisos(_ rs: [RecordatorioMac], clases: [AvisoHorario],
                                   ahoraMs: Int64, listas: [ListaTareas] = [],
                                   deVoz: Set<String> = []) -> [DatosDeWidgets.Aviso] {
        var todos = rs.filter { $0.intensidad == 0 }.map { r in
            var titulo = r.texto.trimmingCharacters(in: .whitespacesAndNewlines)
            if titulo.hasPrefix("☑") {
                titulo = titulo.dropFirst().trimmingCharacters(in: .whitespaces)
            }
            let id = r.tarea != nil ? idDeSuTarea(r, listas)
                : AtendidosDelWidget.idDeMensaje(r.chat, r.id, r.cuandoUtcMs)
            return DatosDeWidgets.Aviso(titulo: titulo.isEmpty ? "⏰" : titulo, donde: r.nombreChat, cuando: r.cuandoUtcMs,
                                        clase: r.tarea != nil ? .tarea : .mensaje, id: id,
                                        llamada: r.nivel >= 2 || deVoz.contains("\(r.chat)/\(r.id)"))
        }
        todos += clases.map { DatosDeWidgets.Aviso(titulo: $0.nombre, donde: $0.detalle, cuando: $0.cuandoUtcMs, clase: .clase, llamada: true) }
        todos.sort { $0.cuando < $1.cuando }
        let vencidas = todos.filter { $0.cuando < ahoraMs && $0.clase == .tarea }.suffix(3)
        return Array(vencidas) + todos.filter { $0.cuando >= ahoraMs }.prefix(12)
    }
}
