import UIKit
import PixPinCore
import SwiftUI

/// **El visor de puntos v2** (Windows `replanteo/visor.rs`, Android
/// 0.255–0.256): la vista 3D, el perfil por una seccion, medir y la
/// revision de veredas. Las cuentas son del nucleo (`pindesk_replanteo`);
/// aqui se pintan. En el iPad (Mac 04f4b98): arrastrar gira la 3D; con
/// «Mover» encendido, la mueve; pellizcar acerca.
enum VistaDePuntos: Hashable {
    case plano, tres, perfil
}

private func colorDe(_ p: PuntoDeReplanteo) -> Color {
    p.tomado ? .blue : (p.hecho ? .green : .orange)
}

private func metros(_ v: Double) -> String { String(format: "%.3f", v) }

/// **La vista 3D**: arrastrar gira; con ⌥, mueve; los botones acercan.
struct Vista3DDePuntos: View {
    @ObservedObject var m: ModeloReplanteo
    @State private var ultimo: CGSize = .zero
    @State private var pellizco: CGFloat = 1
    @Environment(\.colorScheme) private var esquema

    var body: some View {
        GeometryReader { g in
            let v = m.r.vista3d(c: m.camara3D, ancho: Float(g.size.width), alto: Float(g.size.height),
                                exageracion: m.exageracion, porCota: m.colorPorCota)
            let porNombre = Dictionary(m.puntos.map { ($0.nombre, $0) }, uniquingKeysWith: { a, _ in a })
            Canvas { ctx, _ in
                let texto = esquema == .dark ? Color.white : Color.black
                var suelo = Path()
                for r in v.suelo {
                    suelo.move(to: CGPoint(x: CGFloat(r.x0), y: CGFloat(r.y0)))
                    suelo.addLine(to: CGPoint(x: CGFloat(r.x1), y: CGFloat(r.y1)))
                }
                ctx.stroke(suelo, with: .color(texto.opacity(0.12)), lineWidth: 1)
                let rotulos = v.puntos.count <= 300
                for p in v.puntos {
                    let c = CGPoint(x: CGFloat(p.x), y: CGFloat(p.y))
                    if p.conCota {
                        var palo = Path()
                        palo.move(to: CGPoint(x: CGFloat(p.sueloX), y: CGFloat(p.sueloY)))
                        palo.addLine(to: c)
                        ctx.stroke(palo, with: .color(texto.opacity(0.25)), lineWidth: 0.8)
                    }
                    let color = p.colorPorCota.map { Color(hex: $0) } ?? porNombre[p.nombre].map(colorDe) ?? .gray
                    let r = max(2, min(8, 4 * CGFloat(p.escala)))
                    let caja = CGRect(x: c.x - r, y: c.y - r, width: r * 2, height: r * 2)
                    ctx.fill(Path(ellipseIn: caja), with: .color(color))
                    if p.nombre == m.elegido {
                        ctx.stroke(Path(ellipseIn: caja.insetBy(dx: -4, dy: -4)), with: .color(.accentColor), lineWidth: 2)
                    }
                    if rotulos {
                        ctx.draw(Text(p.nombre).font(.system(size: 10)).foregroundColor(texto.opacity(0.75)),
                                 at: CGPoint(x: c.x + 7, y: c.y - 7), anchor: .leading)
                    }
                }
                if v.puntos.allSatisfy({ !$0.conCota }), !v.puntos.isEmpty {
                    ctx.draw(Text(Lengua.t("puntos-sin-cotas")).font(.caption).foregroundColor(.secondary),
                             at: CGPoint(x: g.size.width / 2, y: 18))
                }
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 2)
                    .onChanged { d in
                        let dx = Float(d.translation.width - ultimo.width), dy = Float(d.translation.height - ultimo.height)
                        ultimo = d.translation
                        m.camara3D = m.mover3D
                            ? camaraDePuntosMovida(c: m.camara3D, dx: dx, dy: dy)
                            : camaraDePuntosGirada(c: m.camara3D, dx: dx, dy: dy)
                    }
                    .onEnded { _ in ultimo = .zero }
            )
            .simultaneousGesture(
                SpatialTapGesture().onEnded { t in
                    let cerca = v.puntos.min { a, b in
                        hypot(CGFloat(a.x) - t.location.x, CGFloat(a.y) - t.location.y)
                            < hypot(CGFloat(b.x) - t.location.x, CGFloat(b.y) - t.location.y)
                    }
                    if let c = cerca, hypot(CGFloat(c.x) - t.location.x, CGFloat(c.y) - t.location.y) < 14 {
                        m.tocarEnVista(c.nombre)
                    }
                }
            )
            .simultaneousGesture(
                MagnificationGesture()
                    .onChanged { v in
                        let f = Double(v / pellizco)
                        pellizco = v
                        m.camara3D = camaraDePuntosAcercada(c: m.camara3D, factor: f)
                    }
                    .onEnded { _ in pellizco = 1 }
            )
            .overlay(alignment: .bottomTrailing) {
                HStack(spacing: 8) {
                    Toggle(isOn: $m.mover3D) { Image(systemName: "arrow.up.and.down.and.arrow.left.and.right") }
                        .toggleStyle(.button)
                        .accessibilityLabel("Mover")
                    Button { m.camara3D = camaraDePuntosAcercada(c: m.camara3D, factor: 1 / 1.3) } label: {
                        Image(systemName: "minus.magnifyingglass")
                    }
                    Button { m.camara3D = camaraDePuntosInicial() } label: {
                        Image(systemName: "arrow.up.left.and.down.right.magnifyingglass")
                    }
                    .help(Lengua.t("replanteo-encuadrar"))
                    Button { m.camara3D = camaraDePuntosAcercada(c: m.camara3D, factor: 1.3) } label: {
                        Image(systemName: "plus.magnifyingglass")
                    }
                }
                .buttonStyle(.bordered).padding(8)
            }
            .overlay(alignment: .bottomLeading) {
                if v.zMax > v.zMin {
                    Text("\(metros(v.zMin)) – \(metros(v.zMax)) m").font(.caption2.monospacedDigit())
                        .foregroundStyle(.secondary).padding(6)
                }
            }
        }
        .background(Color(uiColor: .systemBackground))
        .clipped()
    }
}

/// **El perfil por la seccion**: la cota contra la distancia a lo largo de
/// ella, con la exageracion vertical, el azimut y la banda.
struct PerfilDeSeccion: View {
    @ObservedObject var m: ModeloReplanteo
    @Environment(\.colorScheme) private var esquema

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Button { m.empezarSeccion() } label: { Label(Lengua.t("puntos-trazar-seccion"), systemImage: "line.diagonal") }
                Text(Lengua.t("puntos-azimut-seccion")).font(.caption)
                Slider(value: Binding(get: { m.seccion?.azimut ?? 90 }, set: { m.girarSeccion($0) }), in: 0...360)
                    .frame(maxWidth: 200)
                Text(String(format: "%.1f°", m.seccion?.azimut ?? 90)).font(.caption.monospacedDigit())
                Picker("", selection: Binding(get: { m.seccion?.banda ?? 0 }, set: { m.ponerBanda($0) })) {
                    Text(Lengua.t("puntos-banda-todos")).tag(0.0)
                    ForEach([0.5, 1.0, 2.0, 5.0, 10.0], id: \.self) { b in
                        Text(Lengua.t("puntos-banda-valor", ["banda": "\(b) m"])).tag(b)
                    }
                }
                .labelsHidden().fixedSize()
                Picker(Lengua.t("puntos-exageracion"), selection: $m.exageracion) {
                    ForEach([1.0, 2.0, 5.0, 10.0, 20.0], id: \.self) { e in Text("×\(Int(e))").tag(e) }
                }
                .fixedSize()
                Spacer()
            }
            .padding(6)
            Divider()
            GeometryReader { g in
                let ps = m.perfilDeSeccion
                Canvas { ctx, tam in
                    let texto = esquema == .dark ? Color.white : Color.black
                    guard let d0 = ps.map(\.distancia).min(), let d1 = ps.map(\.distancia).max(),
                          let z0 = ps.map(\.cota).min(), let z1 = ps.map(\.cota).max() else {
                        ctx.draw(Text(Lengua.t("puntos-perfil-vacio")).foregroundColor(.secondary),
                                 at: CGPoint(x: tam.width / 2, y: tam.height / 2))
                        return
                    }
                    // La misma escala en los dos ejes, por la exageracion.
                    let ancho = max(d1 - d0, 1e-3), alto = max(z1 - z0, 1e-3) * m.exageracion
                    let k = min(Double(tam.width - 60) / ancho, Double(tam.height - 50) / alto)
                    let ox = (Double(tam.width) - ancho * k) / 2, oy = (Double(tam.height) + alto * k) / 2
                    func a(_ d: Double, _ z: Double) -> CGPoint {
                        CGPoint(x: ox + (d - d0) * k, y: oy - (z - z0) * m.exageracion * k)
                    }
                    var linea = Path()
                    linea.addLines(ps.map { a($0.distancia, $0.cota) })
                    ctx.stroke(linea, with: .color(.teal), lineWidth: 1.5)
                    let porNombre = Dictionary(m.puntos.map { ($0.nombre, $0) }, uniquingKeysWith: { x, _ in x })
                    for p in ps {
                        let c = a(p.distancia, p.cota)
                        let color = porNombre[p.nombre].map(colorDe) ?? .gray
                        ctx.fill(Path(ellipseIn: CGRect(x: c.x - 3.5, y: c.y - 3.5, width: 7, height: 7)), with: .color(color))
                        if ps.count <= 120 {
                            ctx.draw(Text("\(p.nombre) · \(metros(p.cota))").font(.system(size: 9))
                                        .foregroundColor(texto.opacity(0.7)),
                                     at: CGPoint(x: c.x, y: c.y - 10))
                        }
                    }
                    ctx.draw(Text("\(metros(z0)) – \(metros(z1)) m · \(metros(d1 - d0)) m").font(.caption2.monospacedDigit())
                                .foregroundColor(.secondary),
                             at: CGPoint(x: 8, y: tam.height - 10), anchor: .leading)
                }
                .frame(width: g.size.width, height: g.size.height)
            }
        }
        .background(Color(uiColor: .systemBackground))
    }
}

/// **Lo medido**: cada tramo de la cadena y el total.
struct PanelDeMedidas: View {
    @ObservedObject var m: ModeloReplanteo

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack {
                Text(Lengua.t("puntos-medir")).font(.caption.bold())
                if m.medidas.isEmpty {
                    Text(Lengua.t("puntos-medir-toca-a")).font(.caption).foregroundStyle(.secondary)
                } else {
                    Text(Lengua.t("puntos-medir-cadena", ["n": m.medidas.count,
                                                         "total": metros(m.medidas.map(\.horizontal).reduce(0, +))]))
                        .font(.caption)
                }
                Spacer()
                Button(Lengua.t("puntos-medir-borrar")) { m.borrarMedidas() }
                    .buttonStyle(.borderless).font(.caption).disabled(m.medidas.isEmpty)
            }
            ForEach(Array(m.medidas.enumerated()), id: \.offset) { _, d in
                let partes = ["\(Lengua.t("puntos-medir-horizontal")) \(metros(d.horizontal))",
                              d.inclinada.map { "\(Lengua.t("puntos-medir-inclinada")) \(metros($0))" },
                              d.desnivel.map { "\(Lengua.t("puntos-medir-desnivel")) \(metros($0))" },
                              d.pendiente.map { "\(Lengua.t("puntos-medir-pendiente")) \(String(format: "%.2f", $0)) %" }]
                    .compactMap { $0 }
                Text("\(d.desde) → \(d.hasta): " + partes.joined(separator: " · "))
                    .font(.caption.monospacedDigit()).textSelection(.enabled)
            }
        }
        .padding(.horizontal, 10).padding(.vertical, 6)
    }
}

/// **La revision de veredas**: los hallazgos (los errores primero); un clic
/// elige su punto.
struct HojaDeRevision: View {
    @ObservedObject var m: ModeloReplanteo
    let alCerrar: () -> Void

    var body: some View {
        let hs = m.r.revisionDeVeredas(textos: Lengua.catalogo)
        VStack(alignment: .leading, spacing: 8) {
            Text(Lengua.t("rev-titulo")).font(.headline)
            if hs.isEmpty {
                Text(Lengua.t("rev-vacia")).foregroundStyle(.secondary)
            }
            List(Array(hs.enumerated()), id: \.offset) { _, h in
                HStack(alignment: .top, spacing: 8) {
                    Image(systemName: h.severidad == "error" ? "xmark.octagon.fill"
                          : (h.severidad == "aviso" ? "exclamationmark.triangle.fill" : "info.circle"))
                        .foregroundStyle(h.severidad == "error" ? .red : (h.severidad == "aviso" ? .orange : .secondary))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(h.texto).textSelection(.enabled)
                        if let s = h.supone { Text(s).font(.caption).foregroundStyle(.secondary) }
                    }
                }
                .contentShape(Rectangle())
                .onTapGesture {
                    if let p = h.puntos.first { m.elegido = p }
                }
            }
            .frame(minHeight: 260)
            HStack {
                Spacer()
                Button(Lengua.t("replanteo-cerrar")) { alCerrar() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
