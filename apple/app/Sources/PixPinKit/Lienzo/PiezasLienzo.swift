// **Las piezas de anotar** (Windows 8543a811 y 9738b5e7, Android
// 0.246-0.251): el panel del botón «Piezas» del lienzo y del anotador de los
// visores. Las categorías del núcleo (notas, marcas, plano, plantillas,
// revisión), el color de las seis de la paleta, y un clic pone la pieza
// centrada en lo que se ve, elegida para moverla. Lo hace el núcleo
// (`piezas.rs`, `pindesk_motor2d::piezas`). En el iPad (Mac eaf09c0 y
// 24f056e) sale en un globo del boton, o en una hoja en el iPhone.

import PixPinCore
import SwiftUI

struct PanelDePiezas: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    private let categorias = panelDePiezas(textos: Lengua.catalogo)
    private let colores = coloresDePiezas()
    @State private var favoritos: [FavoritoDePieza] = []
    @State private var aviso: String?
    /// «Mías» (Windows cb9ffa39): las figuras propias y la foto.
    @State private var mias = false

    var body: some View {
        VStack(spacing: 12) {
            HStack {
                Text(Lengua.t("herramientas-piezas")).font(.title3.bold())
                Spacer()
                Button { modelo.panelDePiezas = false } label: {
                    Image(systemName: "xmark").font(.system(size: 14, weight: .semibold)).foregroundStyle(.secondary)
                        .frame(width: 34, height: 34).background(Color.secondary.opacity(0.14), in: Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Cerrar")
            }
            Picker("", selection: $mias) {
                Text("Para poner").tag(false)
                Text(Lengua.t("piezas-hoja-mias")).tag(true)
            }
            .pickerStyle(.segmented)
            .disabled(modelo.nucleo == nil)
            if !mias { losColores }
            ScrollView {
                if mias { SeccionMias(modelo: modelo) } else { piezas }
            }
            .scrollIndicators(.hidden)
        }
        .padding([.horizontal, .top], 16)
        .ignoresSafeArea(edges: .bottom)
        .foregroundStyle(Color.primary)
        .frame(minWidth: 320, idealWidth: 400, minHeight: 420, idealHeight: 560)
        .background(Color(uiColor: .systemBackground).ignoresSafeArea())
        .onAppear { leerFavoritos() }
    }

    private var losColores: some View {
        HStack(spacing: 0) {
            ForEach(colores, id: \.palabra) { c in
                let si = modelo.colorDePieza == c.palabra
                Button { modelo.colorDePieza = c.palabra } label: {
                    Circle().fill(Color(hexadecimal: c.pastel))
                        .overlay(Circle().strokeBorder(Color(hexadecimal: c.fuerte), lineWidth: si ? 4 : 1.5))
                        .frame(width: 32, height: 32)
                        .frame(maxWidth: .infinity, minHeight: 40)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(c.palabra)
                .accessibilityAddTraits(si ? .isSelected : [])
            }
        }
    }

    /// Las piezas, dibujadas como van a salir, por categorias.
    private var piezas: some View {
        LazyVStack(alignment: .leading, spacing: 14) {
            if let nucleo = modelo.nucleo, modelo.hayElegidos {
                Button { guardarFavorito(nucleo) } label: {
                    Label("Guardar lo elegido en favoritos", systemImage: "star").frame(maxWidth: .infinity, minHeight: 30)
                }
                .buttonStyle(.bordered)
            }
            if let aviso { Text(aviso).font(.footnote).foregroundStyle(.secondary) }
            if !favoritos.isEmpty {
                titulo("Favoritos")
                ForEach(favoritos, id: \.id) { f in
                    Button { ponerFavorito(f) } label: {
                        Label(f.nombre, systemImage: "star.fill").lineLimit(1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 12).frame(minHeight: 44)
                            .background(Color.secondary.opacity(0.1), in: RoundedRectangle(cornerRadius: 12))
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .contextMenu {
                        Button(Lengua.t("chat-borrar"), role: .destructive) {
                            _ = modelo.nucleo?.borrarPiezaFavorita(id: f.id)
                            leerFavoritos()
                        }
                    }
                }
            }
            ForEach(categorias, id: \.nombre) { cat in
                titulo(cat.nombre)
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 100), spacing: 10)], spacing: 10) {
                    ForEach(cat.piezas, id: \.palabra) { p in
                        Button { poner(p) } label: {
                            VStack(spacing: 6) {
                                DibujoDePieza(palabra: p.palabra, color: modelo.colorDePieza)
                                Text(p.nombre).font(.caption).lineLimit(2, reservesSpace: true).multilineTextAlignment(.center)
                            }
                            .padding(8)
                            .frame(maxWidth: .infinity)
                            .background(Color.secondary.opacity(0.1), in: RoundedRectangle(cornerRadius: 14))
                            .contentShape(RoundedRectangle(cornerRadius: 14))
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(p.nombre)
                    }
                }
            }
        }
        .padding(.bottom, 40)
    }

    private func titulo(_ t: String) -> some View {
        Text(t).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
    }

    private func leerFavoritos() {
        favoritos = modelo.nucleo?.piezasFavoritas() ?? []
    }

    private func guardarFavorito(_ nucleo: Nucleo) {
        CuadrosIPad.pedirTexto(Lengua.t("piezas-favorito"), pista: Lengua.t("piezas-favorito-nombre"), boton: "OK") { nombre in
            guard let nombre else { return }
            if nucleo.guardarPiezaFavorita(editor: modelo.editor, nombre: nombre) {
                aviso = Lengua.t("piezas-favorito-guardado")
                leerFavoritos()
            }
        }
    }

    private func ponerFavorito(_ f: FavoritoDePieza) {
        let r = modelo.zonaVisible()
        guard modelo.nucleo?.ponerPiezaFavorita(editor: modelo.editor, id: f.id, x0: Float(r.minX), y0: Float(r.minY),
                                                x1: Float(r.maxX), y1: Float(r.maxY)) == true else { return }
        modelo.vista?.trasCambio()
        modelo.panelDePiezas = false
    }

    private func poner(_ p: PiezaDelPanel) {
        let r = modelo.zonaVisible()
        _ = modelo.editor.ponerPieza(palabra: p.palabra, color: modelo.colorDePieza,
                                     x0: Float(r.minX), y0: Float(r.minY), x1: Float(r.maxX), y1: Float(r.maxY),
                                     textos: Lengua.catalogo)
        modelo.vista?.trasCambio()
        modelo.panelDePiezas = false
    }
}

extension ModeloEditorLienzo {
    /// **Lo que se ve del lienzo**, en sus unidades (la ventana entera con la
    /// cámara de la vista; sin vista, una hoja de 800 × 600).
    func zonaVisible() -> CGRect {
        guard let v = vista else { return CGRect(x: 0, y: 0, width: 800, height: 600) }
        let z = max(v.zoom, 0.01)
        return CGRect(x: v.origen.x, y: v.origen.y, width: v.bounds.width / z, height: v.bounds.height / z)
    }
}

extension Color {
    /// Un color de `#RRGGBB`.
    init(hexadecimal t: String) {
        let limpio = t.trimmingCharacters(in: CharacterSet(charactersIn: "# "))
        self.init(hex: UInt32(limpio, radix: 16) ?? 0x888888)
    }
}

/// **Una pieza en pequeño, dibujada de verdad**: se pone en un lienzo suelto
/// y se pinta con el pintor de siempre, en papel blanco.
private struct DibujoDePieza: View {
    let palabra: String
    let color: String
    @State private var foto: CGImage?

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 10).fill(Color.white)
            if let foto { Image(decorative: foto, scale: 1).resizable().scaledToFit().padding(4) }
        }
        .frame(height: 64)
        .task(id: "\(palabra)|\(color)") { foto = await DibujosDePiezas.compartidos.foto(palabra, color) }
    }
}

private actor DibujosDePiezas {
    static let compartidos = DibujosDePiezas()
    private var hechas: [String: CGImage] = [:]

    func foto(_ palabra: String, _ color: String) -> CGImage? {
        let clave = "\(palabra)|\(color)"
        if let f = hechas[clave] { return f }
        let ruta = FileManager.default.temporaryDirectory.appendingPathComponent("pieza-\(UUID().uuidString).excalidraw")
        defer { try? FileManager.default.removeItem(at: ruta) }
        guard let ed = try? EditorLienzo.deFichero(ruta: ruta.path, crear: true),
              ed.ponerPieza(palabra: palabra, color: color, x0: 0, y0: 0, x1: 900, y1: 700, textos: Lengua.catalogo) else { return nil }
        // Sin elegir: sin su marco.
        try? ed.herramienta(nombre: "lapiz")
        guard let l = try? leerLienzo(ed.plano()), let f = MapaLienzo.imagen(l, ancho: 264, alto: 168, margen: 6, fotos: { _ in nil }) else { return nil }
        hechas[clave] = f
        return f
    }
}
