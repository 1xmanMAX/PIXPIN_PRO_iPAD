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
        WidgetDeTarjeta()
        WidgetDeListaDeTareas()
        WidgetDeAvisos()
        WidgetCapturas()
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
    /// La tarjeta y la hoja elegidas con los botones, mientras valgan.
    var tarjeta: Int?
    var hoja: Int?
}

struct ProveedorPixPin: TimelineProvider {
    func placeholder(in context: Context) -> EntradaPixPin {
        let ahora = Int64(Date().timeIntervalSince1970 * 1000)
        return EntradaPixPin(date: Date(), datos: DatosDeWidgets(escrita: 0, capturas: [], tareasDeHoy: [
            .init(titulo: "Revisar el plano", proyecto: "Tesis", hecha: false),
        ], avisos: [
            .init(titulo: "Llamar al cliente", donde: "Casa Rosales", cuando: ahora + 3_600_000, clase: .tarea, id: "1", llamada: true),
            .init(titulo: "Topografía", donde: "Aula 204", cuando: ahora + 7_200_000, clase: .clase),
        ], textos: .init(titulo: "Avisos", nada: "Nada para hoy", vencidas: "Vencidas"), lista: [
            .init(titulo: "Llamar al cliente", proyecto: "Casa Rosales", hecha: false, id: "1", cuando: ahora + 3_600_000, llamada: true),
            .init(titulo: "Revisar el plano", proyecto: "Tesis", hecha: false, id: "2"),
            .init(titulo: "Comprar papel", proyecto: "Tesis", hecha: true, id: "3"),
        ], pendientes: 2), hayBuzon: true)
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
        // Lo elegido con los botones vale un rato; luego, lo que toca.
        let tarjeta = PaginaDeWidget.leer(VistaDeTarjeta.widget, ahora: ahora.date)
        let hoja = PaginaDeWidget.leer(VistaDeListaDeTareas.widget, ahora: ahora.date)
        let caducan = [tarjeta?.hasta, hoja?.hasta].compactMap { $0 }
        // Y de «ahora» a «se paso», al minuto y a la media hora.
        let luego = horas.flatMap { [$0.addingTimeInterval(60), $0.addingTimeInterval(1800)] }.filter { $0 < manana }
        let cambios: Set<Date> = Set(horas + luego + caducan + [manana])
        let momentos: [Date] = [ahora.date] + Array(cambios.sorted().prefix(60))
        let entradas = momentos.map { (d: Date) -> EntradaPixPin in
            var e = EntradaPixPin(date: d, datos: ahora.datos, hayBuzon: ahora.hayBuzon)
            if let t = tarjeta, d < t.hasta { e.tarjeta = t.pagina }
            if let h = hoja, d < h.hasta { e.hoja = h.pagina }
            return e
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

private let acento = acentoDeWidget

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

// MARK: - Recordatorio en grande

/// **Una tarjeta por recordatorio**, a todo el widget (los pines de Android):
/// se marca y se pasa a la siguiente sin abrir la app.
struct WidgetDeTarjeta: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "io.github.1xmanmax.pixpin.tarjeta", provider: ProveedorPixPin()) { e in
            Tarjeta(entrada: e).widgetURL(URL(string: "pindesk://tareas"))
        }
        .configurationDisplayName("Recordatorio en grande")
        .description("Tu próximo recordatorio o llamada, con su día y su hora. Márcalo hecho o pasa al siguiente sin abrir PinDesk.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge, .systemExtraLarge])
    }

    private struct Tarjeta: View {
        let entrada: EntradaPixPin
        @Environment(\.widgetFamily) private var familia

        var body: some View {
            let v = VistaDeTarjeta(datos: entrada.datos, ahora: entrada.date, pagina: entrada.tarjeta, familia: familia)
            v.containerBackground(for: .widget) { v.fondo }
        }
    }
}

// MARK: - Lista de tareas

/// **Lo pendiente de todas las listas**, con su casilla.
struct WidgetDeListaDeTareas: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "io.github.1xmanmax.pixpin.lista-de-tareas", provider: ProveedorPixPin()) { e in
            Lista(entrada: e)
                .containerBackground(.background, for: .widget)
                .widgetURL(URL(string: "pindesk://tareas"))
        }
        .configurationDisplayName("Lista de tareas")
        .description("Todo lo que tienes pendiente. Marca las tareas sin abrir PinDesk.")
        .supportedFamilies([.systemSmall, .systemMedium, .systemLarge, .systemExtraLarge])
    }

    private struct Lista: View {
        let entrada: EntradaPixPin
        @Environment(\.widgetFamily) private var familia

        var body: some View {
            VistaDeListaDeTareas(datos: entrada.datos, ahora: entrada.date, pagina: entrada.hoja, familia: familia)
        }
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
        /// La tarea o el mensaje, si se puede marcar desde aqui.
        var tarea: String?
        var llamada = false
    }

    private var textos: DatosDeWidgets.Textos {
        entrada.datos?.textos ?? .init(titulo: "PinDesk", nada: "", vencidas: "")
    }

    private var vencidas: [DatosDeWidgets.Aviso] {
        (entrada.datos?.avisos ?? []).filter { $0.fecha < entrada.date && $0.clase != .clase && $0.hecho != true }
    }

    private var proximos: [DatosDeWidgets.Aviso] {
        (entrada.datos?.avisos ?? []).filter { $0.fecha >= entrada.date && $0.hecho != true }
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
        case .llamada: "phone.fill"
        case .clase: "graduationcap"
        }
        let llama = a.llamada == true && a.clase != .clase
        return Fila(titulo: a.titulo, donde: llama ? (vencida ? "Llamada" : "Te llamará") : a.donde, icono: llama ? "phone.fill" : icono,
                    hora: hora(a.fecha), vencida: vencida, tarea: a.id, llamada: llama)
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
                Label([f.hora, f.titulo].compactMap { $0 }.joined(separator: " "), systemImage: f.llamada ? "phone.fill" : "bell")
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
                Button(intent: MarcarDesdeFuera(t, hecho: true)) {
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
                    HStack(spacing: 3) {
                        if f.llamada { Image(systemName: "phone.fill") }
                        Text(f.donde)
                    }
                    .font(.caption2).foregroundStyle(f.llamada ? Color.green : Color.secondary).lineLimit(1)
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
