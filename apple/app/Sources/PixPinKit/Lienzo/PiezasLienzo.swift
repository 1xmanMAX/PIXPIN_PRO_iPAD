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
        VStack(alignment: .leading, spacing: 10) {
            Picker("", selection: $mias) {
                Text(Lengua.t("herramientas-piezas")).tag(false)
                Text(Lengua.t("piezas-hoja-mias")).tag(true)
            }
            .pickerStyle(.segmented)
            .disabled(modelo.nucleo == nil)
            if mias {
                ScrollView { SeccionMias(modelo: modelo) }.frame(maxHeight: 460)
            } else {
                piezas
            }
        }
        .padding(12)
        .frame(width: 290)
        .onAppear { leerFavoritos() }
    }

    private var piezas: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 6) {
                ForEach(colores, id: \.palabra) { c in
                    Button { modelo.colorDePieza = c.palabra } label: {
                        Circle().fill(Color(hexadecimal: c.pastel))
                            .overlay(Circle().strokeBorder(Color(hexadecimal: c.fuerte), lineWidth: modelo.colorDePieza == c.palabra ? 3 : 1))
                            .frame(width: 22, height: 22)
                    }
                    .buttonStyle(.plain)
                    .help(c.palabra)
                }
            }
            // ★: la pieza elegida, con lo que se le puso, a la galeria que
            // viaja (Windows 9738b5e7).
            if let nucleo = modelo.nucleo {
                HStack {
                    Button("★ " + Lengua.t("piezas-favorito")) { guardarFavorito(nucleo) }
                        .disabled(!modelo.hayElegidos)
                    if let aviso { Text(aviso).font(.caption).foregroundStyle(.secondary) }
                }
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    if modelo.nucleo != nil {
                        Text("★").font(.caption.bold()).foregroundStyle(.secondary)
                        if favoritos.isEmpty {
                            Text(Lengua.t("piezas-galeria-vacia")).font(.caption2).foregroundStyle(.secondary)
                        }
                        ForEach(favoritos, id: \.id) { f in
                            Button { ponerFavorito(f) } label: {
                                HStack { Text(f.signo); Text(f.nombre).lineLimit(1); Spacer() }
                                    .padding(.vertical, 3).padding(.horizontal, 6)
                                    .background(Color.secondary.opacity(0.1), in: RoundedRectangle(cornerRadius: 6))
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
                        Text(cat.nombre).font(.caption.bold()).foregroundStyle(.secondary)
                        LazyVGrid(columns: Array(repeating: GridItem(.fixed(84), spacing: 6), count: 3), spacing: 6) {
                            ForEach(cat.piezas, id: \.palabra) { p in
                                Button { poner(p) } label: {
                                    VStack(spacing: 2) {
                                        Text(p.signo).font(.title3)
                                        Text(p.nombre).font(.caption2).lineLimit(2).multilineTextAlignment(.center)
                                    }
                                    .frame(width: 84, height: 54)
                                    .background(Color.secondary.opacity(0.1), in: RoundedRectangle(cornerRadius: 8))
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .help(Lengua.t("piezas-poner") + ": " + p.nombre)
                            }
                        }
                    }
                }
            }
            .frame(maxHeight: 420)
        }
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
