// **Como se ven los widgets de recordatorios y tareas**. Aqui, y no en la
// extension, para que la app pueda ensenarlos en una pantalla y revisarlos
// en las capturas (`GaleriaDeWidgets`, `-PixPinSeccion widgets`).
//
// - **Recordatorio en grande**: una tarjeta por recordatorio, a todo el
//   widget, con lo que hay que hacer, el dia y la hora; se marca hecho (o se
//   vuelve atras) y se pasa a la siguiente sin abrir la app. Hace de los
//   pines de Android, que iOS no deja poner encima de la pantalla.
// - **Lista de tareas**: lo pendiente, con su casilla.
// - **Avisos**: la lista corta de lo que viene.
//
// En un widget no se puede deslizar: se pasa con botones.

import AppIntents
import SwiftUI
import WidgetKit
#if PINDESK_APP
import PixPinKit
#endif

/// El azul de PinDesk (`Paleta.v2.acento` de la app).
let acentoDeWidget = Color(red: 0x0A / 255, green: 0x84 / 255, blue: 0xFF / 255)

// MARK: - Marcar hecho

/// La casilla: cambia al tocarla, sin esperar a que la app conteste.
struct CasillaDeWidget: ToggleStyle {
    var color: Color
    var tamano: CGFloat = 22

    func makeBody(configuration: Configuration) -> some View {
        HStack(alignment: .center, spacing: 10) {
            Image(systemName: configuration.isOn ? "checkmark.circle.fill" : "circle")
                .font(.system(size: tamano))
                .foregroundStyle(configuration.isOn ? Color.green : color)
            configuration.label
                .strikethrough(configuration.isOn)
                .opacity(configuration.isOn ? 0.5 : 1)
        }
        .contentShape(Rectangle())
    }
}

/// El boton ancho de una tarjeta: «Hecho» o «Deshacer».
private struct BotonHecho: ToggleStyle {
    var tinta: Color
    var corto = false

    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 6) {
            Image(systemName: configuration.isOn ? "arrow.uturn.backward" : "checkmark")
            if !corto { Text(configuration.isOn ? "Deshacer" : "Hecho") }
        }
        .font(.system(size: 16, weight: .bold, design: .rounded))
        .foregroundStyle(configuration.isOn ? Color.white : tinta)
        .frame(maxWidth: .infinity)
        .frame(height: 40)
        .background(configuration.isOn ? AnyShapeStyle(.white.opacity(0.22)) : AnyShapeStyle(.white), in: Capsule())
        .contentShape(Capsule())
    }
}

/// Pasar de tarjeta o de hoja. En la app (la galeria) solo se ve.
struct BotonDePasar<Dibujo: View>: View {
    let widget: String
    let a: Int
    @ViewBuilder let dibujo: () -> Dibujo

    var body: some View {
        #if PINDESK_APP
        dibujo()
        #else
        Button(intent: PasarDeTarjeta(widget: widget, a: a)) { dibujo() }.buttonStyle(.plain)
        #endif
    }
}

// MARK: - Recordatorio en grande

/// Lo que cabe en una tarjeta.
struct TarjetaDeWidget: Hashable {
    var titulo: String
    var donde: String
    var fecha: Date?
    var clase: DatosDeWidgets.Aviso.Clase
    var llamada: Bool
    var hecho: Bool
    var id: String?

    /// Todas, por su hora; al final, las tareas de hoy sin ella.
    static func todas(_ d: DatosDeWidgets?, ahora: Date) -> [TarjetaDeWidget] {
        guard let d else { return [] }
        let conHora = d.avisos.filter { a in
            // Una clase que ya empezo no se queda; lo demas, hasta que se marque.
            a.clase != .clase || a.fecha > ahora.addingTimeInterval(-600)
        }.map {
            TarjetaDeWidget(titulo: $0.titulo, donde: $0.donde, fecha: $0.fecha, clase: $0.clase,
                            llamada: $0.llamada ?? false, hecho: $0.hecho ?? false, id: $0.id)
        }
        return conHora + d.tareasDeHoy.map {
            TarjetaDeWidget(titulo: $0.titulo, donde: $0.proyecto, fecha: nil, clase: .tarea, llamada: false,
                            hecho: $0.hecha, id: $0.id)
        }
    }

    /// La que sale sola: lo proximo sin hacer; si no queda, lo que se paso.
    static func primera(_ t: [TarjetaDeWidget], ahora: Date) -> Int {
        let desde = ahora.addingTimeInterval(-1800)
        let proxima = t.firstIndex { (c: TarjetaDeWidget) -> Bool in
            guard !c.hecho, let f = c.fecha else { return false }
            return f > desde
        }
        if let proxima { return proxima }
        return t.firstIndex { !$0.hecho } ?? 0
    }

    func seHaPasado(_ ahora: Date) -> Bool {
        guard !hecho, let fecha else { return false }
        return fecha < ahora.addingTimeInterval(-60)
    }

    var rotulo: String {
        if clase == .clase { return "Clase" }
        if llamada { return "Llamada" }
        return clase == .tarea ? "Tarea" : "Recordatorio"
    }

    var icono: String {
        if hecho { return "checkmark" }
        if clase == .clase { return "graduationcap.fill" }
        if llamada { return "phone.fill" }
        return clase == .tarea ? "checklist" : "bell.fill"
    }

    /// El color dice que es: verde llama, azul tarea, naranja recordatorio,
    /// morado clase, rojo se paso y gris hecho.
    func colores(_ ahora: Date) -> [Color] {
        func color(_ v: UInt32) -> Color {
            let rojo = Double((v >> 16) & 0xFF), verde = Double((v >> 8) & 0xFF), azul = Double(v & 0xFF)
            return Color(red: rojo / 255, green: verde / 255, blue: azul / 255)
        }
        func c(_ a: UInt32, _ b: UInt32) -> [Color] { [color(a), color(b)] }
        if hecho { return c(0x6B7280, 0x3F4650) }
        if seHaPasado(ahora) { return c(0xE5484D, 0xA81C2B) }
        if clase == .clase { return c(0x8B5CF6, 0x5B2FC4) }
        if llamada { return c(0x22A855, 0x0C6B37) }
        return clase == .tarea ? c(0x2F8CFF, 0x0A4FC0) : c(0xF08A24, 0xB9540A)
    }
}

struct VistaDeTarjeta: View {
    static let widget = "tarjeta"

    let datos: DatosDeWidgets?
    let ahora: Date
    /// La que se eligio con los botones, si fue hace poco.
    let pagina: Int?
    let familia: WidgetFamily

    private var tarjetas: [TarjetaDeWidget] { TarjetaDeWidget.todas(datos, ahora: ahora) }

    private var cual: Int {
        let t = tarjetas
        guard !t.isEmpty else { return 0 }
        guard let p = pagina else { return TarjetaDeWidget.primera(t, ahora: ahora) }
        return ((p % t.count) + t.count) % t.count
    }

    /// El fondo, de borde a borde.
    var fondo: LinearGradient {
        let t = tarjetas
        let colores = t.isEmpty ? [Color(red: 0.18, green: 0.55, blue: 1), Color(red: 0.04, green: 0.31, blue: 0.75)]
            : t[cual].colores(ahora)
        return LinearGradient(colors: colores, startPoint: .topLeading, endPoint: .bottomTrailing)
    }

    var body: some View {
        let t = tarjetas
        Group {
            if t.isEmpty {
                nada
            } else {
                let esta = t[cual]
                Group {
                    switch familia {
                    case .systemSmall: chica(esta, de: t.count)
                    case .systemMedium: mediana(esta, de: t.count)
                    default: grande(esta, de: t.count)
                    }
                }
                .id("\(cual)-\(esta.id ?? esta.titulo)")
                .transition(.push(from: .trailing))
            }
        }
        .foregroundStyle(.white)
    }

    private var nada: some View {
        VStack(spacing: 8) {
            Image(systemName: "checkmark.circle.fill").font(.system(size: familia == .systemLarge ? 56 : 34))
            Text(datos == nil ? "Abre PinDesk una vez" : "Todo al día")
                .font(.system(size: familia == .systemLarge ? 26 : 17, weight: .bold, design: .rounded))
            if familia != .systemSmall {
                Text(datos == nil ? "Así verás aquí tus recordatorios." : "No tienes recordatorios pendientes.")
                    .font(.subheadline).opacity(0.85)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    // MARK: Los tres tamanos

    private func grande(_ t: TarjetaDeWidget, de n: Int) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                redondo(t, 38)
                Text(t.rotulo).font(.system(size: 17, weight: .bold, design: .rounded))
                Spacer(minLength: 0)
                if n > 1 { Text("\(cual + 1) de \(n)").font(.subheadline.monospacedDigit()).opacity(0.85) }
            }
            Spacer(minLength: 10)
            titulo(t, 38, lineas: 4)
            if !t.donde.isEmpty {
                Text(t.donde).font(.system(size: 17)).opacity(0.85).lineLimit(1).padding(.top, 6)
            }
            Spacer(minLength: 10)
            if let f = t.fecha {
                Text(antesDeLaHora(t)).font(.system(size: 15, weight: .medium)).opacity(0.85)
                HStack(alignment: .lastTextBaseline, spacing: 10) {
                    Text(hora(f)).font(.system(size: 54, weight: .heavy, design: .rounded)).monospacedDigit()
                        .lineLimit(1).minimumScaleFactor(0.6).layoutPriority(1)
                    Spacer(minLength: 0)
                    VStack(alignment: .trailing, spacing: 2) {
                        Text(dia(f)).font(.system(size: 17, weight: .semibold))
                        cuenta(t, f).font(.system(size: 14))
                    }
                    .lineLimit(1).minimumScaleFactor(0.7)
                }
            } else {
                Text("Hoy, sin hora").font(.system(size: 22, weight: .bold, design: .rounded))
            }
            mandos(t, de: n).padding(.top, 14)
        }
    }

    private func mediana(_ t: TarjetaDeWidget, de n: Int) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 12) {
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 6) {
                        Image(systemName: t.icono).font(.system(size: 13, weight: .bold))
                        Text(n > 1 ? "\(t.rotulo) · \(cual + 1) de \(n)" : t.rotulo)
                            .font(.system(size: 13, weight: .semibold)).lineLimit(1)
                    }
                    .opacity(0.9)
                    titulo(t, 22, lineas: 2)
                }
                Spacer(minLength: 0)
                VStack(alignment: .trailing, spacing: 1) {
                    if let f = t.fecha {
                        Text(hora(f)).font(.system(size: 30, weight: .heavy, design: .rounded)).monospacedDigit()
                        Text(dia(f)).font(.system(size: 13, weight: .semibold))
                        cuenta(t, f).font(.system(size: 12))
                    } else {
                        Text("Hoy").font(.system(size: 26, weight: .heavy, design: .rounded))
                    }
                }
                .lineLimit(1).minimumScaleFactor(0.7).frame(maxWidth: 122, alignment: .trailing)
            }
            Spacer(minLength: 6)
            mandos(t, de: n)
        }
    }

    private func chica(_ t: TarjetaDeWidget, de n: Int) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 5) {
                Image(systemName: t.icono).font(.system(size: 13, weight: .bold))
                Spacer(minLength: 0)
                Text(t.fecha.map(hora) ?? "Hoy").font(.system(size: 22, weight: .heavy, design: .rounded)).monospacedDigit()
                    .lineLimit(1).minimumScaleFactor(0.6)
            }
            if let f = t.fecha {
                Text(dia(f)).font(.system(size: 12, weight: .semibold)).opacity(0.85).lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .trailing)
            }
            Spacer(minLength: 2)
            titulo(t, 17, lineas: 3)
            Spacer(minLength: 4)
            HStack(spacing: 8) {
                if let id = t.id { hecho(t, id, corto: true) }
                if n > 1 { pasar("chevron.right", cual + 1, lado: 40) }
            }
        }
    }

    // MARK: Las piezas

    private func redondo(_ t: TarjetaDeWidget, _ lado: CGFloat) -> some View {
        Image(systemName: t.icono).font(.system(size: lado * 0.45, weight: .bold))
            .frame(width: lado, height: lado)
            .background(.white.opacity(0.22), in: Circle())
    }

    private func titulo(_ t: TarjetaDeWidget, _ tamano: CGFloat, lineas: Int) -> some View {
        Text(t.titulo)
            .font(.system(size: tamano, weight: .bold, design: .rounded))
            .strikethrough(t.hecho)
            .lineLimit(lineas).minimumScaleFactor(0.6)
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func antesDeLaHora(_ t: TarjetaDeWidget) -> String {
        if t.hecho { return "Hecho" }
        if t.seHaPasado(ahora) { return t.llamada ? "Te llamó" : "Se pasó la hora" }
        return t.llamada ? "Te llamará" : "Te avisará"
    }

    private func mandos(_ t: TarjetaDeWidget, de n: Int) -> some View {
        HStack(spacing: 10) {
            if n > 1 { pasar("chevron.left", cual - 1) }
            if let id = t.id {
                hecho(t, id)
            } else {
                Spacer(minLength: 0)
            }
            if n > 1 { pasar("chevron.right", cual + 1) }
        }
    }

    private func hecho(_ t: TarjetaDeWidget, _ id: String, corto: Bool = false) -> some View {
        Toggle(isOn: t.hecho, intent: MarcarDesdeFuera(id, hecho: !t.hecho)) { Text(t.titulo) }
            .toggleStyle(BotonHecho(tinta: t.colores(ahora).last ?? .blue, corto: corto))
            .accessibilityLabel(t.hecho ? "Deshacer: \(t.titulo)" : "Hecho: \(t.titulo)")
    }

    private func pasar(_ icono: String, _ a: Int, lado: CGFloat = 48) -> some View {
        BotonDePasar(widget: Self.widget, a: a) {
            Image(systemName: icono).font(.system(size: 16, weight: .bold))
                .frame(width: lado, height: 40)
                .background(.white.opacity(0.22), in: Capsule())
                .contentShape(Capsule())
        }
        .accessibilityLabel(icono.hasSuffix("left") ? "Anterior" : "Siguiente")
    }

    private func hora(_ f: Date) -> String { f.formatted(date: .omitted, time: .shortened) }

    private func dia(_ f: Date) -> String {
        let c = Calendar.current
        let corta = f.formatted(.dateTime.day().month(.abbreviated))
        if c.isDate(f, inSameDayAs: ahora) { return "Hoy, \(corta)" }
        if let m = c.date(byAdding: .day, value: 1, to: ahora), c.isDate(f, inSameDayAs: m) { return "Mañana, \(corta)" }
        return f.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated))
    }

    /// Lo que falta, que baja solo; lejos, sin contar.
    @ViewBuilder private func cuenta(_ t: TarjetaDeWidget, _ f: Date) -> some View {
        let faltan = f.timeIntervalSince(ahora)
        if !t.hecho, faltan > 0, faltan < 86_400 {
            HStack(spacing: 3) {
                Text("en")
                Text(f, style: .relative).multilineTextAlignment(.trailing)
            }
            .opacity(0.85)
        }
    }
}

// MARK: - Lista de tareas

struct VistaDeListaDeTareas: View {
    static let widget = "lista"

    let datos: DatosDeWidgets?
    let ahora: Date
    let pagina: Int?
    let familia: WidgetFamily

    private var lista: [DatosDeWidgets.Tarea] { datos?.lista ?? [] }
    private var caben: Int {
        switch familia {
        case .systemSmall: 3
        case .systemMedium: 3
        case .systemExtraLarge: 14
        default: 7
        }
    }
    private var hojas: Int { max(1, (lista.count + caben - 1) / caben) }
    private var hoja: Int { (((pagina ?? 0) % hojas) + hojas) % hojas }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            cabecera
            if lista.isEmpty {
                VStack(spacing: 6) {
                    Image(systemName: "checkmark.circle.fill").font(.largeTitle).foregroundStyle(.green)
                    Text(datos == nil ? "Abre PinDesk una vez para ver tus tareas." : "No queda nada por hacer.")
                        .font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.center)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                let suyas = Array(lista.dropFirst(hoja * caben).prefix(caben))
                if familia == .systemExtraLarge {
                    HStack(alignment: .top, spacing: 24) {
                        filas(Array(suyas.prefix(caben / 2)))
                        filas(Array(suyas.dropFirst(caben / 2)))
                    }
                } else {
                    filas(suyas)
                }
                Spacer(minLength: 0)
            }
        }
    }

    private var cabecera: some View {
        HStack(spacing: 8) {
            Link(destination: URL(string: "pindesk://tareas")!) {
                HStack(spacing: 6) {
                    Image(systemName: "checklist").foregroundStyle(acentoDeWidget)
                    // En el pequeno no cabe con la cuenta y el boton.
                    if familia != .systemSmall { Text("Tareas").foregroundStyle(.primary) }
                }
                .font(.system(size: familia == .systemSmall ? 15 : 17, weight: .bold, design: .rounded))
            }
            .accessibilityLabel("Tareas")
            if let p = datos?.pendientes, p > 0 {
                Text("\(p)").font(.system(size: 13, weight: .bold)).monospacedDigit().foregroundStyle(.white)
                    .padding(.horizontal, 7).padding(.vertical, 2).background(acentoDeWidget, in: Capsule())
                    .contentTransition(.numericText())
            }
            Spacer(minLength: 0)
            if hojas > 1 {
                if familia != .systemSmall {
                    Text("\(hoja + 1)/\(hojas)").font(.caption.monospacedDigit()).foregroundStyle(.secondary)
                    pasar("chevron.left", hoja - 1)
                }
                pasar("chevron.right", hoja + 1)
            }
        }
        .lineLimit(1)
    }

    private func pasar(_ icono: String, _ a: Int) -> some View {
        BotonDePasar(widget: Self.widget, a: a) {
            Image(systemName: icono).font(.system(size: 12, weight: .bold)).foregroundStyle(acentoDeWidget)
                .frame(width: 34, height: 26)
                .background(acentoDeWidget.opacity(0.14), in: Capsule())
                .contentShape(Capsule())
        }
        .accessibilityLabel(icono.hasSuffix("left") ? "Anteriores" : "Siguientes")
    }

    private func filas(_ t: [DatosDeWidgets.Tarea]) -> some View {
        VStack(alignment: .leading, spacing: familia == .systemSmall ? 6 : familia == .systemMedium ? 7 : 10) {
            ForEach(Array(t.enumerated()), id: \.offset) { _, t in fila(t) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .id(hoja)
        .transition(.push(from: .trailing))
    }

    @ViewBuilder private func fila(_ t: DatosDeWidgets.Tarea) -> some View {
        let f = t.cuando.map { Date(timeIntervalSince1970: Double($0) / 1000) }
        let tarde = !t.hecha && (f.map { $0 < ahora } ?? false)
        if let id = t.id {
            Toggle(isOn: t.hecha, intent: MarcarDesdeFuera(id, hecho: !t.hecha)) { texto(t, f, tarde) }
                .toggleStyle(CasillaDeWidget(color: tarde ? .red : acentoDeWidget, tamano: familia == .systemSmall ? 19 : 22))
        }
    }

    private func texto(_ t: DatosDeWidgets.Tarea, _ f: Date?, _ tarde: Bool) -> some View {
        let amplia = familia != .systemSmall && familia != .systemMedium
        return HStack(spacing: 6) {
            VStack(alignment: .leading, spacing: 1) {
                Text(t.titulo).font(.system(size: familia == .systemSmall ? 13 : 15, weight: .medium))
                    .lineLimit(familia == .systemSmall ? 2 : 1).minimumScaleFactor(0.85)
                if amplia, !t.proyecto.isEmpty {
                    Text(t.proyecto).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            if familia != .systemSmall {
                Spacer(minLength: 4)
                if let f {
                    HStack(spacing: 3) {
                        if t.llamada == true { Image(systemName: "phone.fill").font(.system(size: 10)) }
                        Text(cuando(f)).monospacedDigit()
                    }
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(tarde ? Color.red : t.llamada == true ? Color.green : Color.secondary)
                    .lineLimit(1).fixedSize()
                }
            }
        }
    }

    private func cuando(_ f: Date) -> String {
        if Calendar.current.isDate(f, inSameDayAs: ahora) { return f.formatted(date: .omitted, time: .shortened) }
        if f > ahora, f < ahora.addingTimeInterval(6 * 86_400) { return f.formatted(.dateTime.weekday(.abbreviated).hour().minute()) }
        return f.formatted(.dateTime.day().month(.abbreviated))
    }
}

// MARK: - La galeria (solo la app)

#if PINDESK_APP
/// Los widgets a su tamano de verdad, para verlos en las capturas.
struct GaleriaDeWidgets: View {
    private static let ahora = Date()

    private static var datos: DatosDeWidgets {
        func ms(_ s: Double) -> Int64 { Int64(ahora.addingTimeInterval(s).timeIntervalSince1970 * 1000) }
        let avisos: [DatosDeWidgets.Aviso] = [
            .init(titulo: "Comprar el cemento", donde: "Casa Rosales", cuando: ms(-7200), clase: .tarea, id: "a", hecho: true),
            .init(titulo: "Llamar a Ana por los planos de la segunda planta", donde: "Casa Rosales", cuando: ms(8040),
                  clase: .tarea, id: "b", llamada: true),
            .init(titulo: "Enviar el presupuesto", donde: "Mensajes guardados", cuando: ms(90_000), clase: .mensaje, id: "c"),
            .init(titulo: "Topografía", donde: "Aula 204", cuando: ms(100_000), clase: .clase, llamada: true),
        ]
        let tareas: [DatosDeWidgets.Tarea] = [
            .init(titulo: "Revisar el acero de la zapata", proyecto: "Casa Rosales", hecha: false, id: "0", cuando: ms(-90_000)),
            .init(titulo: "Llamar a Ana por los planos", proyecto: "Casa Rosales", hecha: false, id: "1", cuando: ms(8040), llamada: true),
            .init(titulo: "Comprar el cemento", proyecto: "Casa Rosales", hecha: true, id: "2"),
            .init(titulo: "Imprimir la memoria", proyecto: "Tesis", hecha: false, id: "3"),
            .init(titulo: "Corregir el capítulo 3", proyecto: "Tesis", hecha: false, id: "4", cuando: ms(200_000)),
            .init(titulo: "Pedir cita en el municipio", proyecto: "Mensajes guardados", hecha: false, id: "5"),
            .init(titulo: "Subir las fotos de la obra", proyecto: "Casa Rosales", hecha: false, id: "6"),
            .init(titulo: "Pagar la luz", proyecto: "Mensajes guardados", hecha: false, id: "7"),
        ]
        return DatosDeWidgets(escrita: 0, capturas: [], tareasDeHoy: [], avisos: avisos,
                              textos: .init(titulo: "Avisos", nada: "Nada para hoy", vencidas: "Vencidas"),
                              lista: tareas, pendientes: 12)
    }

    private func marco<V: View, F: ShapeStyle>(_ ancho: CGFloat, _ alto: CGFloat, _ fondo: F, @ViewBuilder _ v: () -> V) -> some View {
        v().padding(16).frame(width: ancho, height: alto)
            .background(fondo)
            .clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
    }

    private func tarjeta(_ familia: WidgetFamily, _ ancho: CGFloat, _ alto: CGFloat, _ pagina: Int?) -> some View {
        let v = VistaDeTarjeta(datos: Self.datos, ahora: Self.ahora, pagina: pagina, familia: familia)
        return marco(ancho, alto, v.fondo) { v }
    }

    private func lista(_ familia: WidgetFamily, _ ancho: CGFloat, _ alto: CGFloat) -> some View {
        marco(ancho, alto, Color(uiColor: .secondarySystemGroupedBackground)) {
            VistaDeListaDeTareas(datos: Self.datos, ahora: Self.ahora, pagina: nil, familia: familia)
        }
    }

    var body: some View {
        ScrollView {
            VStack(spacing: 14) {
                switch UserDefaults.standard.string(forKey: "PixPinModo") {
                case "lista":
                    lista(.systemLarge, 345, 361)
                    lista(.systemMedium, 345, 162)
                    HStack(spacing: 21) { lista(.systemSmall, 162, 162); tarjeta(.systemSmall, 162, 162, 0) }
                case "tarjetas":
                    tarjeta(.systemLarge, 345, 361, 2)
                    tarjeta(.systemMedium, 345, 162, 3)
                    tarjeta(.systemMedium, 345, 162, 0)
                default:
                    tarjeta(.systemLarge, 345, 361, nil)
                    tarjeta(.systemMedium, 345, 162, nil)
                    HStack(spacing: 21) { tarjeta(.systemSmall, 162, 162, nil); tarjeta(.systemSmall, 162, 162, 2) }
                }
            }
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity)
        }
        .background(Color(uiColor: .systemGroupedBackground))
    }
}
#endif
