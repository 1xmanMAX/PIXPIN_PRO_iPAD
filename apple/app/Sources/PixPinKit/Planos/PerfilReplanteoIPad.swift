// **El perfil en elevacion del replanteo** (Windows 0.24.5,
// `replanteo/perfil.rs`; Android 0.239, `PerfilDelReplanteo.kt` y
// `DibujoDelPerfil.kt`): de una linea, de lo unido o de unos puntos tocados
// en orden. Debajo del plano: el dibujo (la progresiva a lo ancho y la cota
// a lo alto, con la exageracion vertical), cada tramo del color de su
// pendiente (suave, moderada, fuerte; sin Z, gris) y la lista de tramos con
// su distancia, azimut, desnivel y pendiente. Se invierte el sentido, se
// cambia la exageracion y los umbrales, y se exporta en CSV y PNG. Las
// cuentas son del nucleo (`pindesk_replanteo::perfil`).

import PixPinCore
import SwiftUI
import UIKit

struct PanelDelPerfilIPad: View {
    @ObservedObject var m: ModeloReplanteo
    @Binding var umbrales: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let p = m.perfil {
                cabecera(p)
                DibujoDelPerfilIPad(p: p).frame(maxWidth: .infinity, minHeight: 120, maxHeight: .infinity)
                resumen(p)
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(Array(p.tramos.enumerated()), id: \.offset) { _, t in
                            Text(t.texto).font(.caption.monospacedDigit())
                                .padding(.horizontal, 8).padding(.vertical, 4)
                                .background(DibujoDelPerfilIPad.color(t.clase).opacity(0.15), in: Capsule())
                        }
                    }
                }
            } else {
                HStack {
                    Text(Lengua.t("perfil-sin-puntos")).foregroundStyle(.secondary)
                    Spacer()
                    Button { m.hacer { $0.cerrarPerfil() } } label: { Image(systemName: "xmark") }
                }
            }
        }
        .padding(10)
        .background(Color(uiColor: .systemBackground))
        .overlay(alignment: .top) { Divider() }
    }

    private func cabecera(_ p: PerfilReplanteo) -> some View {
        HStack(spacing: 10) {
            Text(Lengua.t("perfil-titulo") + " · " + p.titulo).font(.headline).lineLimit(1)
            Spacer()
            Button { m.hacer { $0.invertirPerfil() } } label: { Image(systemName: "arrow.left.arrow.right") }
                .accessibilityLabel(Lengua.t("perfil-invertir"))
            Menu {
                Button(Lengua.t("perfil-auto")) { m.hacer { $0.ponerExageracion(v: 0) } }
                ForEach([1.0, 2, 5, 10, 20, 50], id: \.self) { v in
                    Button("V \(Int(v))×") { m.hacer { $0.ponerExageracion(v: v) } }
                }
            } label: {
                Text(p.exageracion == 0 ? Lengua.t("perfil-auto") : "V \(Int(p.exageracion))×").font(.callout)
            }
            Menu {
                Button(Lengua.t("perfil-umbrales")) { umbrales = true }
                Button(Lengua.t("perfil-exportar-csv")) {
                    if let t = m.r.perfilCsv(textos: Lengua.catalogo) { m.exportar(t, nombre: "\(nombreDelArchivo(p)).csv") }
                }
                Button(Lengua.t("perfil-exportar-png")) { exportarPng(p) }
            } label: { Image(systemName: "ellipsis.circle") }
                .accessibilityLabel(Lengua.t("perfil-mas"))
            Button { m.hacer { $0.cerrarPerfil() } } label: { Image(systemName: "xmark") }
                .accessibilityLabel(Lengua.t("replanteo-cerrar"))
        }
    }

    private func resumen(_ p: PerfilReplanteo) -> some View {
        let d = Int(p.decimales)
        func n(_ v: Double) -> String { String(format: "%.\(min(d, 3))f", v) }
        var partes = [Lengua.t("perfil-planta", ["largo": n(p.planta)]), Lengua.t("perfil-real", ["largo": n(p.real)])]
        if let z = p.desnivel { partes.append(Lengua.t("perfil-desnivel", ["desnivel": n(z)])) }
        partes.append(Lengua.t("perfil-subida", ["sube": n(p.subida), "baja": n(p.bajada)]))
        partes.append(Lengua.t("perfil-leyenda", ["suave": Self.umbral(p.suave), "fuerte": Self.umbral(p.fuerte)]))
        return Text(partes.joined(separator: " · ")).font(.caption).foregroundStyle(.secondary).lineLimit(2)
    }

    static func umbral(_ v: Double) -> String {
        v == v.rounded() ? "\(Int(v))" : String(format: "%.2f", v)
    }

    private func nombreDelArchivo(_ p: PerfilReplanteo) -> String {
        "\(m.base)-perfil-\(p.titulo)".replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: " ", with: "")
    }

    /// El dibujo del perfil en PNG (a 2x), a compartir.
    private func exportarPng(_ p: PerfilReplanteo) {
        let r = ImageRenderer(content: DibujoDelPerfilIPad(p: p).frame(width: 1400, height: 600).background(Color.white)
            .environment(\.colorScheme, .light))
        r.scale = 2
        guard let img = r.uiImage, let datos = img.pngData() else { return }
        let u = FileManager.default.temporaryDirectory.appendingPathComponent("\(nombreDelArchivo(p)).png")
        guard (try? datos.write(to: u, options: .atomic)) != nil else { return }
        let a = UIActivityViewController(activityItems: [u], applicationActivities: nil)
        a.popoverPresentationController?.sourceView = ArribaUIKit.controladorDeArriba()?.view
        a.popoverPresentationController?.sourceRect = CGRect(x: 40, y: 40, width: 1, height: 1)
        ArribaUIKit.presentar(a)
    }
}

/// **El dibujo**: la progresiva a lo ancho y la cota a lo alto (con la
/// exageracion), la rejilla con sus cifras, cada tramo de su color y el
/// nombre de cada vertice.
struct DibujoDelPerfilIPad: View {
    let p: PerfilReplanteo

    static func color(_ clase: String) -> Color {
        switch clase {
        case "suave": Color(hex: 0x2F9E44)
        case "moderada": Color(hex: 0xF08C00)
        case "fuerte": Color(hex: 0xE03131)
        default: .gray
        }
    }

    var body: some View {
        Canvas { c, t in pintar(&c, t) }
    }

    private func pintar(_ c: inout GraphicsContext, _ t: CGSize) {
        let izq: CGFloat = 54, der: CGFloat = 14, arr: CGFloat = 18, aba: CGFloat = 26
        let ancho = t.width - izq - der, alto = t.height - arr - aba
        guard ancho > 20, alto > 20, let x1 = p.vertices.map(\.progresiva).max() else { return }
        let x0 = p.vertices.map(\.progresiva).min() ?? 0
        let zs = p.vertices.compactMap(\.cota)
        let z0 = zs.min() ?? 0, z1 = zs.max() ?? 1
        let largo = max(x1 - x0, 1e-6)
        let rangoZ = max(z1 - z0, 1e-6)
        // La exageracion: la guardada, o la que llena el alto (de 1 a 100).
        let ex = p.exageracion > 0 ? p.exageracion : min(max((alto / rangoZ) / (ancho / largo) * 0.8, 1), 100)
        let sx = ancho / largo
        let sz = sx * ex
        let zMedio = (z0 + z1) / 2
        func q(_ x: Double, _ z: Double) -> CGPoint {
            CGPoint(x: izq + (x - x0) * sx, y: arr + alto / 2 - (z - zMedio) * sz)
        }
        // La rejilla, con las cotas y las progresivas.
        let pasoX = PlanoReplanteoIPad.pasoBonito(largo / 6)
        let pasoZ = PlanoReplanteoIPad.pasoBonito((alto / sz) / 4)
        var rej = Path()
        var x = (x0 / pasoX).rounded(.up) * pasoX
        while x <= x1 + 1e-9 {
            let a = q(x, zMedio).x
            rej.move(to: CGPoint(x: a, y: arr))
            rej.addLine(to: CGPoint(x: a, y: arr + alto))
            c.draw(Text(String(format: "%g", x)).font(.system(size: 9)).foregroundColor(.secondary),
                   at: CGPoint(x: a, y: arr + alto + 10))
            x += pasoX
        }
        let zArriba = zMedio + Double(alto / 2) / sz, zAbajo = zMedio - Double(alto / 2) / sz
        var z = (zAbajo / pasoZ).rounded(.up) * pasoZ
        while z <= zArriba {
            let b = q(x0, z).y
            rej.move(to: CGPoint(x: izq, y: b))
            rej.addLine(to: CGPoint(x: izq + ancho, y: b))
            c.draw(Text(String(format: "%g", z)).font(.system(size: 9)).foregroundColor(.secondary),
                   at: CGPoint(x: izq - 6, y: b), anchor: .trailing)
            z += pasoZ
        }
        c.stroke(rej, with: .color(.secondary.opacity(0.2)), lineWidth: 0.5)
        // Los tramos, cada uno de su color.
        for tr in p.tramos {
            guard Int(tr.desde) < p.vertices.count, Int(tr.hasta) < p.vertices.count else { continue }
            let a = p.vertices[Int(tr.desde)], b = p.vertices[Int(tr.hasta)]
            guard let za = a.cota, let zb = b.cota else { continue }
            var l = Path()
            l.move(to: q(a.progresiva, za))
            l.addLine(to: q(b.progresiva, zb))
            c.stroke(l, with: .color(Self.color(tr.clase)), lineWidth: 3)
            if let pe = tr.pendiente {
                let m = CGPoint(x: (q(a.progresiva, za).x + q(b.progresiva, zb).x) / 2,
                                y: (q(a.progresiva, za).y + q(b.progresiva, zb).y) / 2 - 10)
                c.draw(Text(String(format: "%.1f %%", pe)).font(.system(size: 9, weight: .semibold))
                    .foregroundColor(Self.color(tr.clase)), at: m)
            }
        }
        // Los vertices con su nombre.
        for v in p.vertices {
            guard let zv = v.cota else { continue }
            let o = q(v.progresiva, zv)
            c.fill(Path(ellipseIn: CGRect(x: o.x - 3, y: o.y - 3, width: 6, height: 6)), with: .color(.primary))
            c.draw(Text(v.nombre).font(.system(size: 9)), at: CGPoint(x: o.x, y: o.y - 9))
        }
        c.draw(Text("V \(Int(ex.rounded()))×").font(.system(size: 9)).foregroundColor(.secondary),
               at: CGPoint(x: t.width - der, y: arr - 8), anchor: .trailing)
    }
}

/// **Los colores por pendiente**: hasta donde es suave y desde donde fuerte.
struct UmbralesIPad: View {
    @ObservedObject var m: ModeloReplanteo
    @Environment(\.dismiss) private var cerrar
    @State private var suave = ""
    @State private var fuerte = ""

    init(m: ModeloReplanteo) {
        self.m = m
    }

    var body: some View {
        NavigationStack {
            Form {
                TextField("Suave hasta (%)", text: $suave).keyboardType(.decimalPad)
                TextField("Fuerte desde (%)", text: $fuerte).keyboardType(.decimalPad)
            }
            .navigationTitle(Lengua.t("perfil-umbrales"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("levantamiento-cancelar")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("agente-aceptar")) {
                        if m.r.ponerUmbrales(suave: suave, fuerte: fuerte) {
                            m.cambio()
                            cerrar()
                        } else {
                            m.avisar(Lengua.t("perfil-umbrales"))
                        }
                    }
                }
            }
            .onAppear {
                if let p = m.perfil {
                    suave = PanelDelPerfilIPad.umbral(p.suave)
                    fuerte = PanelDelPerfilIPad.umbral(p.fuerte)
                }
            }
        }
        .presentationDetents([.medium])
    }
}
