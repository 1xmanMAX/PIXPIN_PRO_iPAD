// Los widgets de PixPin (pantalla de inicio y bloqueo del iPad): las
// ultimas capturas y los avisos (recordatorios, tareas y clases). La alternativa del iPad al centro
// de la bandeja de Windows (`centro_bandeja/`), que iOS no deja tener.
//
// No leen la carpeta de datos ni llevan el nucleo: la app les deja
// `widgets.json` y las miniaturas en el buzon del App Group
// (`BuzonCompartido`, el mismo fichero que compila la app; lo escribe
// `Sistema/DatosDeWidgetsIPad.swift`). Tocar un widget abre PixPin en la
// Galeria o en Tareas (`pindesk://capturas`, `pindesk://tareas`).

import AppIntents
import SwiftUI
import UIKit
import WidgetKit

@main
struct WidgetsPixPin: WidgetBundle {
    var body: some Widget {
        WidgetCapturas()
        WidgetDeAvisos()
        WidgetDeAccesos()
        // La isla y la pantalla de bloqueo (`ActividadEnVivo.swift`).
        ActividadEnVivo()
        // Los controles del Centro de control y de la pantalla de bloqueo
        // (iPadOS 18, `ControlesPixPin.swift`).
        ControlCapturar()
        ControlNuevaNota()
        ControlGrabarNota()
        ControlTareas()
    }
}

// MARK: - Lo comun

struct EntradaPixPin: TimelineEntry {
    let date: Date
    let datos: DatosDeWidgets?
    /// Si hay buzon (sin App Group no hay nada que ensenar).
    let hayBuzon: Bool
}

struct ProveedorPixPin: TimelineProvider {
    func placeholder(in context: Context) -> EntradaPixPin {
        let ahora = Int64(Date().timeIntervalSince1970 * 1000)
        return EntradaPixPin(date: Date(), datos: DatosDeWidgets(escrita: 0, capturas: [], tareasDeHoy: [
            .init(titulo: "Revisar el plano", proyecto: "Tesis", hecha: false),
        ], avisos: [
            .init(titulo: "Llamar al cliente", donde: "Casa Rosales", cuando: ahora + 3_600_000, clase: .tarea),
            .init(titulo: "Topografía", donde: "Aula 204", cuando: ahora + 7_200_000, clase: .clase),
        ], textos: .init(titulo: "Avisos", nada: "Nada para hoy", vencidas: "Vencidas")), hayBuzon: true)
    }

    func getSnapshot(in context: Context, completion: @escaping (EntradaPixPin) -> Void) {
        completion(context.isPreview ? placeholder(in: context) : leer())
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<EntradaPixPin>) -> Void) {
        // La app pide releer al cambiar; ademas, cambia sola a la hora de
        // cada aviso (lo que paso, a vencidas) y al empezar el dia.
        let ahora = leer()
        let manana = Calendar.current.startOfDay(for: ahora.date.addingTimeInterval(86_400))
        let horas = (ahora.datos?.avisos ?? []).map { $0.fecha.addingTimeInterval(1) }
            .filter { $0 > ahora.date && $0 < manana }
        let entradas = [ahora] + Set(horas + [manana]).sorted().map {
            EntradaPixPin(date: $0, datos: ahora.datos, hayBuzon: ahora.hayBuzon)
        }
        completion(Timeline(entries: entradas, policy: .after(min(ahora.date.addingTimeInterval(3600), manana))))
    }

    private func leer() -> EntradaPixPin {
        guard let raiz = BuzonCompartido.raiz() else {
            return EntradaPixPin(date: Date(), datos: BuzonCompartido.widgetsDelLlavero(), hayBuzon: false)
        }
        return EntradaPixPin(date: Date(), datos: BuzonCompartido.leerWidgets(en: raiz), hayBuzon: true)
    }
}

/// El azul de PixPin (`Paleta.v2.acento` de la app, 0x0A84FF).
private let acento = Color(red: 0x0A / 255, green: 0x84 / 255, blue: 0xFF / 255)

private struct Vacio: View {
    let icono: String
    let texto: String

    var body: some View {
        VStack(spacing: 6) {
            Image(systemName: icono).font(.title2).foregroundStyle(acento)
            Text(texto).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// MARK: - Ultimas capturas

struct WidgetCapturas: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "io.github.1xmanmax.pixpin.capturas", provider: ProveedorPixPin()) { e in
            VistaCapturas(entrada: e)
                .containerBackground(.fill.tertiary, for: .widget)
                .widgetURL(URL(string: "pindesk://capturas"))
        }
        .configurationDisplayName("Últimas capturas")
        .description("Las capturas más recientes de tu galería de PinDesk.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
    }
}

struct VistaCapturas: View {
    let entrada: EntradaPixPin
    @Environment(\.widgetFamily) private var familia

    private var cuantas: Int {
        switch familia {
        case .systemSmall: 1
        case .systemMedium: 3
        default: 6
        }
    }

    var body: some View {
        let capturas = Array((entrada.datos?.capturas ?? []).prefix(cuantas))
        VStack(alignment: .leading, spacing: 6) {
            Label("Capturas", systemImage: "photo.on.rectangle")
                .font(.caption.weight(.semibold))
                .foregroundStyle(acento)
            if capturas.isEmpty {
                Vacio(icono: "camera", texto: entrada.hayBuzon ? "Aún no hay capturas." : "Abre PinDesk para ver tus capturas.")
            } else {
                let columnas = Array(repeating: GridItem(.flexible(), spacing: 6), count: familia == .systemSmall ? 1 : 3)
                LazyVGrid(columns: columnas, spacing: 6) {
                    ForEach(capturas, id: \.miniatura) { c in
                        Miniatura(nombre: c.miniatura)
                    }
                }
                Spacer(minLength: 0)
            }
        }
    }
}

private struct Miniatura: View {
    let nombre: String

    var body: some View {
        Group {
            if let raiz = BuzonCompartido.raiz(),
               let foto = UIImage(contentsOfFile: DatosDeWidgets.carpetaMiniaturas(en: raiz).appendingPathComponent(nombre).path) {
                Image(uiImage: foto).resizable().scaledToFill()
            } else {
                Color.gray.opacity(0.2)
            }
        }
        .frame(minHeight: 50, maxHeight: 110)
        .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
    }
}

// MARK: - Avisos y recordatorios

/// **Lo que avisa, en un solo sitio**: lo vencido en rojo, lo que viene con su
/// hora (tareas, mensajes, llamadas y clases) y las tareas de hoy sin hora. En
/// la pantalla de inicio y en la de bloqueo.
struct WidgetDeAvisos: Widget {
    var body: some WidgetConfiguration {
        // El nombre de antes («Tareas de hoy»), para que el ya puesto siga.
        StaticConfiguration(kind: "io.github.1xmanmax.pixpin.tareas-de-hoy", provider: ProveedorPixPin()) { e in
            VistaDeAvisos(entrada: e)
                .containerBackground(.fill.tertiary, for: .widget)
                .widgetURL(URL(string: "pindesk://tareas"))
        }
        .configurationDisplayName("Avisos y recordatorios")
        .description("Tus recordatorios, tareas y clases, por su hora.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge,
                            .accessoryInline, .accessoryCircular, .accessoryRectangular])
    }
}

struct VistaDeAvisos: View {
    let entrada: EntradaPixPin
    @Environment(\.widgetFamily) private var familia

    private struct Fila {
        var titulo: String
        var donde: String
        var icono: String
        var hora: String?
        var vencida = false
        /// La tarea, si se puede completar desde aqui.
        var tarea: String?
    }

    private var textos: DatosDeWidgets.Textos {
        entrada.datos?.textos ?? .init(titulo: "PinDesk", nada: "", vencidas: "")
    }

    private var vencidas: [DatosDeWidgets.Aviso] {
        (entrada.datos?.avisos ?? []).filter { $0.fecha < entrada.date && $0.clase == .tarea }
    }

    private var proximos: [DatosDeWidgets.Aviso] {
        (entrada.datos?.avisos ?? []).filter { $0.fecha >= entrada.date }
    }

    /// Lo de hoy: vencido, con hora y sin ella.
    private var deHoy: Int {
        vencidas.count + proximos.filter { Calendar.current.isDate($0.fecha, inSameDayAs: entrada.date) }.count
            + (entrada.datos?.tareasDeHoy.count ?? 0)
    }

    private func hora(_ d: Date) -> String {
        let c = Calendar.current
        if c.isDate(d, inSameDayAs: entrada.date) { return d.formatted(date: .omitted, time: .shortened) }
        if d > entrada.date, d < entrada.date.addingTimeInterval(6 * 86_400) {
            return d.formatted(.dateTime.weekday(.abbreviated).hour().minute())
        }
        return d.formatted(.dateTime.day().month(.abbreviated))
    }

    private func fila(_ a: DatosDeWidgets.Aviso, vencida: Bool) -> Fila {
        let icono = switch a.clase {
        case .tarea: "circle"
        case .mensaje: "bell"
        case .llamada: "phone"
        case .clase: "graduationcap"
        }
        return Fila(titulo: a.titulo, donde: a.donde, icono: icono, hora: hora(a.fecha), vencida: vencida, tarea: a.id)
    }

    /// Las que caben: lo vencido no se lleva mas de un tercio si hay mas cosas.
    private func filas(_ n: Int) -> [Fila] {
        let siguen = proximos.map { fila($0, vencida: false) }
            + (entrada.datos?.tareasDeHoy ?? []).map { Fila(titulo: $0.titulo, donde: $0.proyecto, icono: "circle", tarea: $0.id) }
        let atras = max(n / 3, 1, n - siguen.count)
        return Array((vencidas.suffix(atras).map { fila($0, vencida: true) } + siguen).prefix(n))
    }

    var body: some View {
        switch familia {
        case .accessoryInline:
            if let f = filas(1).first {
                Label([f.hora, f.titulo].compactMap { $0 }.joined(separator: " "), systemImage: "bell")
            } else {
                Label(textos.nada.isEmpty ? "PinDesk" : textos.nada, systemImage: "bell")
            }
        case .accessoryCircular:
            ZStack {
                AccessoryWidgetBackground()
                VStack(spacing: 0) {
                    Image(systemName: "bell.fill").font(.caption)
                    Text("\(deHoy)").font(.title3.bold())
                }
            }
        case .accessoryRectangular:
            VStack(alignment: .leading, spacing: 1) {
                Label(textos.titulo, systemImage: "bell.fill").font(.caption.bold())
                let dos = filas(2)
                if dos.isEmpty { Text(textos.nada).font(.caption) }
                ForEach(Array(dos.enumerated()), id: \.offset) { _, f in
                    Text([f.hora, f.titulo].compactMap { $0 }.joined(separator: " ")).font(.caption).lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        case .systemSmall: tarjeta(3)
        case .systemMedium: tarjeta(3)
        default: tarjeta(8)
        }
    }

    private func tarjeta(_ n: Int) -> some View {
        let suyas = filas(n)
        return VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 4) {
                Label(textos.titulo, systemImage: "bell.fill").foregroundStyle(acento)
                Spacer(minLength: 0)
                if deHoy > 0 { Text("\(deHoy)").foregroundStyle(.secondary) }
            }
            .font(.caption.weight(.semibold))
            .lineLimit(1)
            if suyas.isEmpty {
                Vacio(icono: "checkmark.circle", texto: entrada.datos == nil ? "Abre PinDesk una vez para ver tus avisos." : textos.nada)
            } else {
                ForEach(Array(suyas.enumerated()), id: \.offset) { _, f in renglon(f) }
                Spacer(minLength: 0)
            }
        }
    }

    private func renglon(_ f: Fila) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            if let t = f.tarea {
                // El circulo la completa sin abrir la app.
                Button(intent: CompletarDesdeElWidget(t)) {
                    Image(systemName: "circle").font(.footnote)
                        .foregroundStyle(f.vencida ? Color.red : acento)
                        .frame(width: 18)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Completar \(f.titulo)")
            } else {
                Image(systemName: f.vencida ? "exclamationmark.circle" : f.icono)
                    .font(.caption2)
                    .foregroundStyle(f.vencida ? Color.red : Color.secondary)
                    .frame(width: 18)
            }
            VStack(alignment: .leading, spacing: 0) {
                Text(f.titulo).font(.caption).lineLimit(1)
                if familia == .systemSmall {
                    if let h = f.hora { cuando(h, f) }
                } else if !f.donde.isEmpty {
                    Text(f.donde).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            if familia != .systemSmall {
                Spacer(minLength: 4)
                if let h = f.hora { cuando(h, f) }
            }
        }
        .accessibilityElement(children: f.tarea == nil ? .combine : .contain)
        .accessibilityHint(f.vencida ? textos.vencidas : "")
    }

    private func cuando(_ hora: String, _ f: Fila) -> some View {
        Text(hora).font(.caption2.monospacedDigit())
            .foregroundStyle(f.vencida ? Color.red : Color.secondary).lineLimit(1)
    }
}

// MARK: - Accesos

/// **Lo que mas se hace, a un toque**: capturar, nota, voz y tareas (los
/// mismos enlaces que el Centro de control).
struct WidgetDeAccesos: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "io.github.1xmanmax.pixpin.accesos", provider: ProveedorPixPin()) { _ in
            VistaDeAccesos().containerBackground(.fill.tertiary, for: .widget)
        }
        .configurationDisplayName("Accesos")
        .description("Capturar, escribir una nota, grabar la voz o ver las tareas, a un toque.")
        .supportedFamilies([.systemMedium])
    }
}

private struct VistaDeAccesos: View {
    var body: some View {
        HStack(spacing: 0) {
            acceso("Capturar", "camera.viewfinder", "pindesk://capturar")
            acceso("Nota", "square.and.pencil", "pindesk://nota")
            acceso("Voz", "mic", "pindesk://grabar")
            acceso("Tareas", "checklist", "pindesk://tareas")
        }
    }

    private func acceso(_ nombre: String, _ icono: String, _ enlace: String) -> some View {
        Link(destination: URL(string: enlace)!) {
            VStack(spacing: 8) {
                Image(systemName: icono).font(.title2).foregroundStyle(acento)
                    .frame(width: 52, height: 52)
                    .background(acento.opacity(0.15), in: Circle())
                Text(nombre).font(.caption).foregroundStyle(.primary).lineLimit(1)
            }
            .frame(maxWidth: .infinity)
        }
    }
}
