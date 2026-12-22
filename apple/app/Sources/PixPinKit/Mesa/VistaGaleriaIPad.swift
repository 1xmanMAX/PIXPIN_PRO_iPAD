// **La vista Galeria de la Mesa** (Windows fd07781e, 923c56d2, b67a6532, Mac
// 1fb9d874): tarjetas en rejilla con su portada (la imagen o la primera
// pagina del PDF del chat de la coleccion), el codigo, el titulo y hasta
// cuatro propiedades. Agrupada, cada grupo con su cabecera plegable. El
// tamano, la portada y el ajuste van en el menu «Ver» (`OpcionesDeGaleria`),
// con lo demas de la vista. Las tarjetas las da `MesaMac.galeria`.

import ImageIO
import PDFKit
import PixPinCore
import SwiftUI

struct VistaGaleriaIPad: View {
    let g: GaleriaMac
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    let corregir: (_ fila: String) -> Void
    @Environment(\.horizontalSizeClass) private var clase

    /// En el iPhone: tres, dos o una por fila.
    private var ancho: CGFloat {
        switch g.tamano {
        case "p": clase == .compact ? 104 : 150
        case "g": 280
        default: clase == .compact ? 155 : 210
        }
    }

    /// Sin ninguna portada que ensenar, las tarjetas van sin su hueco.
    private var conPortadas: Bool {
        g.portada != "ninguna" && g.grupos.contains { $0.tarjetas.contains { $0.portada != nil || $0.enlace != nil } }
    }

    var body: some View {
        let conPortadas = conPortadas
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 8) {
                ForEach(g.grupos, id: \.clave) { grupo in
                    if g.agrupada {
                        CabeceraDeGrupo(etiqueta: grupo.etiqueta, total: grupo.tarjetas.count, color: grupo.color,
                                        plegado: grupo.plegado,
                                        anadir: t.soloLectura ? nil : { m.nuevaFilaEn(grupo: grupo.clave, subgrupo: "", titulo: $0) }) {
                            m.plegarGrupo(nivel: 0, clave: grupo.clave)
                        }
                    }
                    if !grupo.plegado {
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: ancho), spacing: 10, alignment: .top)],
                                  alignment: .leading, spacing: 10) {
                            ForEach(grupo.tarjetas, id: \.id) { c in tarjeta(c, conPortada: conPortadas) }
                        }
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 6)
        }
        .scrollDismissesKeyboard(.interactively)
        .frame(maxHeight: .infinity)
    }

    private func tarjeta(_ c: TarjetaMac, conPortada: Bool) -> some View {
        Button { corregir(c.id) } label: {
            VStack(alignment: .leading, spacing: 0) {
                if conPortada {
                    PortadaDeTarjeta(ruta: c.portada, enlace: c.enlace, encajar: g.ajuste == "encajar")
                        .frame(maxWidth: .infinity)
                        .frame(height: ancho * 0.62)
                        .clipped()
                }
                VStack(alignment: .leading, spacing: 3) {
                    if let k = c.codigo {
                        Text(k).font(.system(size: 11, design: .monospaced)).foregroundStyle(Paleta.v2.gris).lineLimit(1)
                    }
                    Text(c.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : c.titulo)
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(c.titulo.isEmpty ? Paleta.v2.gris : Paleta.v2.texto)
                        .lineLimit(2)
                    ForEach(Array(c.valores.enumerated()), id: \.offset) { _, v in
                        Text(v.texto)
                            .font(.system(size: 12))
                            .foregroundStyle(Paleta.v2.gris)
                            .lineLimit(1)
                            .accessibilityLabel("\(v.nombre): \(v.texto)")
                    }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(9)
            }
            .background(Paleta.v2.tarjeta)
            .clipShape(RoundedRectangle(cornerRadius: 12))
            .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(Paleta.v2.linea, lineWidth: 1) }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(t.soloLectura)
        .contextMenu {
            if !t.soloLectura {
                BotonHistorial(fila: c.id, titulo: c.titulo, m: m)
                Button(role: .destructive) { m.borrar(c.id) } label: { Label(Lengua.t("col-win-borrar"), systemImage: "trash") }
            }
        }
    }
}

/// El tamano, la portada y el ajuste, dentro del menu «Ver».
struct OpcionesDeGaleria: View {
    let g: GaleriaMac
    @ObservedObject var m: ModeloMesa

    var body: some View {
        Menu {
            ForEach(["p", "m", "g"], id: \.self) { x in
                opcion(Lengua.t("col-gal-tamano-" + x), g.tamano == x) { m.ponerGaleria(tamano: x) }
            }
        } label: { Label(Lengua.t("col-gal-tamano"), systemImage: "square.grid.2x2") }
        Menu {
            opcion(Lengua.t("col-gal-portada-ninguna"), g.portada == "ninguna") { m.ponerGaleria(portada: "ninguna") }
            opcion(Lengua.t("col-gal-portada-imagen"), g.portada == "imagen") { m.ponerGaleria(portada: "imagen") }
            ForEach(g.portadas, id: \.id) { p in
                opcion(p.nombre, g.portada == p.id) { m.ponerGaleria(portada: p.id) }
            }
            if g.portada != "ninguna" {
                Section(Lengua.t("col-gal-ajuste")) {
                    ForEach(["recortar", "encajar"], id: \.self) { x in
                        opcion(Lengua.t("col-gal-" + x), g.ajuste == x) { m.ponerGaleria(ajuste: x) }
                    }
                }
            }
        } label: { Label(Lengua.t("col-gal-portada"), systemImage: "photo") }
    }

    @ViewBuilder
    private func opcion(_ rotulo: String, _ puesta: Bool, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            if puesta { Label(rotulo, systemImage: "checkmark") } else { Text(rotulo) }
        }
    }
}

/// **La cabecera de un grupo** (la Lista y la Galeria): plegarlo, su
/// recuento y un «+» que anade la fila con lo que fija el grupo.
struct CabeceraDeGrupo: View {
    let etiqueta: String
    let total: Int
    let color: String?
    let plegado: Bool
    /// Nil: sin «+» (solo lectura, o va en los subgrupos).
    let anadir: ((_ titulo: String) -> Void)?
    let plegar: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            Button(action: plegar) {
                HStack(spacing: 8) {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(Paleta.v2.gris)
                        .rotationEffect(.degrees(plegado ? 0 : 90))
                    if let color { Circle().fill(ModeloMesa.color(color)).frame(width: 9, height: 9) }
                    Text(etiqueta).font(.system(size: 15, weight: .semibold)).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                    Text("\(total)").font(.system(size: 13)).foregroundStyle(Paleta.v2.gris).monospacedDigit()
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 40)
                .contentShape(Rectangle())
            }
            if let anadir {
                Button {
                    CuadrosIPad.pedirTexto(etiqueta, pista: Lengua.t("col-nueva-fila")) { titulo in
                        if let titulo { anadir(titulo) }
                    }
                } label: {
                    Image(systemName: "plus").foregroundStyle(Paleta.v2.gris)
                        .frame(width: 40, height: 40)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel(Lengua.t("col-nueva-fila"))
            }
        }
        .buttonStyle(.plain)
        .textCase(nil)
    }
}

/// La portada: una imagen, la primera pagina de un PDF o el icono de un
/// enlace; sin nada, un hueco. Se reduce fuera del hilo principal.
struct PortadaDeTarjeta: View {
    let ruta: String?
    let enlace: String?
    let encajar: Bool
    @State private var imagen: UIImage?

    var body: some View {
        ZStack {
            Paleta.v2.caja
            if let imagen {
                Color.clear.overlay {
                    Image(uiImage: imagen).resizable().aspectRatio(contentMode: encajar ? .fit : .fill)
                }
            } else {
                Image(systemName: enlace != nil ? "link" : "photo").foregroundStyle(Paleta.v2.gris.opacity(0.6))
            }
        }
        .accessibilityHidden(true)
        .task(id: ruta) {
            guard let ruta else { imagen = nil; return }
            if let i = Self.vistas.object(forKey: ruta as NSString) { imagen = i; return }
            let i = await Task.detached(priority: .utility) { Self.reducir(ruta) }.value
            guard !Task.isCancelled else { return }
            if let i { Self.vistas.setObject(i, forKey: ruta as NSString) }
            imagen = i
        }
    }

    @MainActor private static let vistas: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 150
        return c
    }()

    nonisolated private static func reducir(_ ruta: String) -> UIImage? {
        let url = URL(fileURLWithPath: ruta)
        if url.pathExtension.lowercased() == "pdf" {
            return PDFDocument(url: url)?.page(at: 0)?.thumbnail(of: CGSize(width: 700, height: 700), for: .cropBox)
        }
        guard let f = CGImageSourceCreateWithURL(url as CFURL, nil),
              let c = CGImageSourceCreateThumbnailAtIndex(f, 0, [
                  kCGImageSourceCreateThumbnailFromImageAlways: true,
                  kCGImageSourceCreateThumbnailWithTransform: true,
                  kCGImageSourceThumbnailMaxPixelSize: 700,
              ] as CFDictionary) else { return nil }
        return UIImage(cgImage: c)
    }
}

extension ModeloMesa {
    /// La Galeria de la coleccion abierta (con lo buscado).
    var galeria: GaleriaMac? { elegida.flatMap { mesa.galeria(id: $0, locale: Lengua.catalogo.etiqueta()) } }

    func ponerGaleria(tamano: String? = nil, ajuste: String? = nil, portada: String? = nil) {
        cambiar { mesa.ponerGaleria(id: $0, tamano: tamano, ajuste: ajuste, portada: portada) }
    }
}
