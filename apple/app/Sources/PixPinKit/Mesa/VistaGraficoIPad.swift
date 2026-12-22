// **La vista Gráfico de la Mesa** (Windows 12be1010, Mac 8932462c): barras,
// columnas o anillo, y «Ver como tabla». Las categorias y sus valores los da
// el nucleo (`MesaMac.grafico`); aqui Swift Charts solo dibuja. El eje, la
// funcion y sobre que propiedad van en una tira que se desliza (en el
// iPhone no cabrian de otra forma), y la forma, en un segmentado de iconos.

import Charts
import PixPinCore
import SwiftUI

struct VistaGraficoIPad: View {
    let id: String
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    @State private var comoTabla = false

    var body: some View {
        if let g = m.mesa.grafico(id: id, locale: Lengua.catalogo.etiqueta()) {
            VStack(spacing: 0) {
                mandos(g)
                if g.eje == nil {
                    ContentUnavailableView(Lengua.t("col-graf-sin-eje"), systemImage: "chart.bar")
                } else if comoTabla {
                    tabla(g)
                } else {
                    dibujo(g)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            ContentUnavailableView(Lengua.t("col-mesa-vacia"), systemImage: "chart.bar")
        }
    }

    private func nombre(_ prop: String?, en lista: [OpcionMac]) -> String {
        lista.first { $0.id == prop }?.nombre ?? "—"
    }

    private func funcion(_ f: String) -> String { Lengua.t(claveDeCalculo(funcion: f)) }

    private static let formas = [("barras", "col-graf-barras", "chart.bar.xaxis"),
                                 ("columnas", "col-graf-columnas", "chart.bar"),
                                 ("anillo", "col-graf-anillo", "chart.pie")]

    // MARK: Los mandos

    private func mandos(_ g: GraficoMac) -> some View {
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                Picker(Lengua.t("col-graf-forma"), selection: Binding(get: { g.forma }, set: { m.ponerFormaGrafico($0) })) {
                    ForEach(Self.formas, id: \.0) { f in
                        Image(systemName: f.2).accessibilityLabel(Lengua.t(f.1)).tag(f.0)
                    }
                }
                .pickerStyle(.segmented)
                .frame(width: 132)
                eleccion(Lengua.t("col-graf-categoria") + ": " + nombre(g.eje, en: g.ejes), g.ejes, puesta: g.eje) {
                    m.ponerDatosGrafico(eje: $0, funcion: g.funcion, de: g.de)
                }
                Menu {
                    ForEach(g.funciones, id: \.self) { f in
                        Button {
                            let de = f == "contar" ? nil : (g.de ?? g.numericas.first?.id)
                            m.ponerDatosGrafico(eje: g.eje ?? g.ejes.first?.id ?? "", funcion: f, de: de)
                        } label: {
                            if g.funcion == f { Label(funcion(f), systemImage: "checkmark") } else { Text(funcion(f)) }
                        }
                        .disabled(f != "contar" && g.numericas.isEmpty)
                    }
                } label: { rotulo(Lengua.t("col-graf-valor-de", ["d1": funcion(g.funcion)])) }
                    .disabled(g.eje == nil)
                if g.funcion != "contar" {
                    eleccion(Lengua.t("col-graf-de-prop", ["d1": nombre(g.de, en: g.numericas)]), g.numericas, puesta: g.de) {
                        m.ponerDatosGrafico(eje: g.eje ?? "", funcion: g.funcion, de: $0)
                    }
                }
                Button { comoTabla.toggle() } label: {
                    Label(Lengua.t(comoTabla ? "col-graf-como-grafico" : "col-graf-como-tabla"),
                          systemImage: comoTabla ? "chart.bar" : "tablecells")
                        .modifier(PastillaDeGrafico())
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
        }
        .scrollIndicators(.hidden)
        .disabled(t.soloLectura)
    }

    private func eleccion(_ texto: String, _ opciones: [OpcionMac], puesta: String?,
                          _ poner: @escaping (String) -> Void) -> some View {
        Menu {
            ForEach(opciones, id: \.id) { p in
                Button { poner(p.id) } label: {
                    if puesta == p.id { Label(p.nombre, systemImage: "checkmark") } else { Text(p.nombre) }
                }
            }
        } label: { rotulo(texto) }
    }

    private func rotulo(_ texto: String) -> some View {
        HStack(spacing: 4) {
            Text(texto).lineLimit(1)
            Image(systemName: "chevron.down").font(.system(size: 10, weight: .semibold))
        }
        .modifier(PastillaDeGrafico())
    }

    // MARK: El dibujo

    private func dibujo(_ g: GraficoMac) -> some View {
        let barras = g.barras.filter { $0.valor != nil }
        let categoria = Lengua.t("col-graf-categoria"), valor = funcion(g.funcion)
        return Chart(barras, id: \.clave) { b in
            switch g.forma {
            case "anillo":
                SectorMark(angle: .value(valor, b.valor ?? 0), innerRadius: .ratio(0.55), angularInset: 1)
                    .foregroundStyle(by: .value(categoria, b.etiqueta))
                    .annotation(position: .overlay) {
                        Text(b.porcentaje.map { "\($0) %" } ?? b.texto).font(.caption2).foregroundStyle(.white)
                    }
            case "columnas":
                BarMark(x: .value(categoria, b.etiqueta), y: .value(valor, b.valor ?? 0))
                    .foregroundStyle(ModeloMesa.color(b.color))
                    .annotation(position: .top) { Text(b.texto).font(.caption2) }
            default:
                BarMark(x: .value(valor, b.valor ?? 0), y: .value(categoria, b.etiqueta))
                    .foregroundStyle(ModeloMesa.color(b.color))
                    .annotation(position: .trailing) { Text(b.texto).font(.caption2) }
            }
        }
        .chartLegend(g.forma == "anillo" ? .visible : .hidden)
        .chartForegroundStyleScale(domain: barras.map(\.etiqueta), range: barras.map { ModeloMesa.color($0.color) })
        .frame(maxWidth: 760, maxHeight: .infinity)
        .padding(16)
    }

    /// «Ver como tabla»: cada categoria con su valor y su parte.
    private func tabla(_ g: GraficoMac) -> some View {
        List(g.barras, id: \.clave) { b in
            HStack(spacing: 10) {
                Circle().fill(ModeloMesa.color(b.color)).frame(width: 10, height: 10)
                Text(b.etiqueta).lineLimit(1)
                Spacer(minLength: 8)
                if let p = b.porcentaje { Text("\(p) %").foregroundStyle(.secondary) }
                Text(b.texto).fontWeight(.medium)
            }
            .monospacedDigit()
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
    }
}

private struct PastillaDeGrafico: ViewModifier {
    func body(content: Content) -> some View {
        content
            .font(.system(size: 14))
            .foregroundStyle(Paleta.v2.texto)
            .padding(.horizontal, 12)
            .frame(height: 32)
            .background(Paleta.v2.caja, in: Capsule())
            .fixedSize()
    }
}

extension ModeloMesa {
    /// Las familias de color de las opciones (`Color` de pindesk-bases).
    nonisolated static func color(_ nombre: String) -> Color {
        switch nombre {
        case "azul": .blue
        case "verde": .green
        case "ambar": .orange
        case "rojo": .red
        case "violeta": .purple
        case "cian": .cyan
        case "rosa": .pink
        default: .gray
        }
    }

    func ponerFormaGrafico(_ forma: String) { cambiar { mesa.ponerFormaGrafico(id: $0, forma: forma) } }

    func ponerDatosGrafico(eje: String, funcion: String, de: String?) {
        guard !eje.isEmpty else { return }
        cambiar { mesa.ponerDatosGrafico(id: $0, eje: eje, funcion: funcion, de: de) }
    }
}
