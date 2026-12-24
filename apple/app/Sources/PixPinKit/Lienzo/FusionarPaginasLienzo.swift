// **Fusionar páginas del PDF del proyecto en un lienzo nuevo**
// (`fusionar_paginas.rs` de Windows, `FusionarPaginas.kt` del movil): «la
// 4, la 5 y la 6 en un mismo lienzo, separadas a una distancia razonable»,
// como dos planos juntos en la mesa para dibujar encima.
//
// Las cuentas y lo que se escribe son del nucleo (`anchosParaFusionar`,
// `Nucleo.fusionarPaginas`: un marco por pagina con su rotulo, la pagina de
// imagen con candado, el mensaje `DIBUJO` y su hoja en el proyecto). Aqui se
// pintan las paginas (Core Graphics, fuera del hilo principal) y se eligen.
//
// Se pide desde las figuras del lienzo de un chat cuyo proyecto tiene PDF
// («Fusionar páginas del PDF…») y desde el menu de un PDF del chat
// («Fusionar en un lienzo», Mac 6208314d): la misma hoja, con miniaturas.

import PDFKit
import PixPinCore
import SwiftUI
import UIKit

public enum FusionarPaginasIPad {
    /// La calidad del JPEG de cada pagina (la del movil).
    static let calidad: CGFloat = 0.88

    /// Lo que mide cada pagina (en puntos, ya girada).
    static func medidas(_ doc: CGPDFDocument, _ paginas: [Int]) -> [MedidaDePagina] {
        paginas.map { i in
            guard let p = doc.page(at: i + 1) else { return MedidaDePagina(ancho: 595, alto: 842) }
            let r = p.getBoxRect(.cropBox)
            let girada = p.rotationAngle % 180 != 0
            return MedidaDePagina(ancho: Double(girada ? r.height : r.width), alto: Double(girada ? r.width : r.height))
        }
    }

    /// **Pinta las paginas** (desde 0) a los anchos del nucleo, en JPEG.
    /// Bloqueante: fuera del hilo principal.
    public static func pintar(pdf: URL, paginas: [Int]) -> [PaginaParaFusionar] {
        guard let doc = CGPDFDocument(pdf as CFURL) else { return [] }
        let validas = paginas.filter { $0 >= 0 && $0 < doc.numberOfPages }
        let tamanos = medidas(doc, validas)
        let anchos = anchosParaFusionar(medidas: tamanos)
        var hechas: [PaginaParaFusionar] = []
        for (k, i) in validas.enumerated() {
            guard let p = doc.page(at: i + 1), k < anchos.count else { continue }
            let m = tamanos[k]
            let ancho = Int(anchos[k])
            let alto = max(1, Int((Double(ancho) * m.alto / max(m.ancho, 1)).rounded()))
            guard let ctx = CGContext(data: nil, width: ancho, height: alto, bitsPerComponent: 8, bytesPerRow: 0,
                                      space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
                                      bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { continue }
            let caja = CGRect(x: 0, y: 0, width: ancho, height: alto)
            ctx.setFillColor(CGColor(gray: 1, alpha: 1))
            ctx.fill(caja)
            ctx.interpolationQuality = .high
            // La pagina (con su giro) a su tamano en puntos, y luego a los
            // pixeles pedidos (`getDrawingTransform` no agranda).
            ctx.saveGState()
            let escala = CGFloat(ancho) / CGFloat(max(m.ancho, 1))
            ctx.scaleBy(x: escala, y: escala)
            let papel = CGRect(x: 0, y: 0, width: CGFloat(m.ancho), height: CGFloat(m.alto))
            ctx.concatenate(p.getDrawingTransform(.cropBox, rect: papel, rotate: 0, preserveAspectRatio: true))
            ctx.drawPDFPage(p)
            ctx.restoreGState()
            guard let img = ctx.makeImage(),
                  let jpg = UIImage(cgImage: img).jpegData(compressionQuality: calidad) else { continue }
            hechas.append(PaginaParaFusionar(pagina: UInt32(i), jpg: jpg, ancho: UInt32(ancho), alto: UInt32(alto)))
        }
        return hechas
    }

    /// **Junta `paginas` (desde 0) del PDF del proyecto `chat`** en un lienzo
    /// nuevo y devuelve su mensaje, para abrirlo. `nil` si no salio.
    public static func fusionar(nucleo: Nucleo, chat: String, pdf: URL? = nil, paginas: [Int]) async -> MensajeChat? {
        await Task.detached(priority: .userInitiated) { () -> MensajeChat? in
            guard let url = pdf ?? nucleo.pdfDelProyecto(chat: chat).map({ URL(fileURLWithPath: $0) }) else { return nil }
            let hechas = pintar(pdf: url, paginas: paginas)
            guard !hechas.isEmpty else { return nil }
            return try? nucleo.fusionarPaginas(chat: chat, paginas: hechas)
        }.value
    }
}

/// **Elegir las paginas que se fusionan** (de 2 a 12) y fusionarlas.
public struct HojaFusionarPaginas: View {
    let nucleo: Nucleo
    let chat: String
    /// El lienzo nuevo, para abrirlo.
    let hecho: (MensajeChat) -> Void

    @Environment(\.dismiss) private var cerrar
    @StateObject private var pintor: PintorDeMiniaturas
    private let pdf: URL?
    private let total: Int
    @State private var elegidas: Set<Int> = []
    @State private var trabajando = false
    @State private var fallo: String?

    /// `pdf`: el de un mensaje; sin el, el del proyecto.
    public init(nucleo: Nucleo, chat: String, pdf: URL? = nil, hecho: @escaping (MensajeChat) -> Void) {
        let url = pdf ?? nucleo.pdfDelProyecto(chat: chat).map { URL(fileURLWithPath: $0) }
        let doc = url.flatMap { PDFDocument(url: $0) } ?? PDFDocument()
        self.pdf = pdf
        total = doc.pageCount
        _pintor = StateObject(wrappedValue: PintorDeMiniaturas(doc, tinta: { _ in nil }))
        self.nucleo = nucleo
        self.chat = chat
        self.hecho = hecho
    }

    private var tope: Int { Int(topeDePaginasParaFusionar()) }

    public var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 14) {
                    if let fallo {
                        Label(fallo, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
                    }
                    Text("Juntas en un lienzo nuevo, separadas, cada una en su marco. De 2 a \(tope) páginas.")
                        .font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 100), spacing: 12)], spacing: 14) {
                        ForEach(0 ..< total, id: \.self) { i in pagina(i) }
                    }
                }
                .padding(16)
            }
            .navigationTitle(elegidas.count >= 2
                ? nombreDePaginasFusionadas(paginas: elegidas.sorted().map { UInt32($0) })
                : "Fusionar páginas")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancelar") { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    if trabajando {
                        ProgressView()
                    } else {
                        Button("Fusionar en un lienzo", action: fusionar).disabled(elegidas.count < 2)
                    }
                }
            }
        }
    }

    private func pagina(_ i: Int) -> some View {
        let si = elegidas.contains(i)
        return Button {
            if si { elegidas.remove(i) } else if elegidas.count < tope { elegidas.insert(i) }
        } label: {
            VStack(spacing: 5) {
                ZStack {
                    if let foto = pintor.hechas[i] {
                        Image(uiImage: foto).resizable().scaledToFit()
                    } else {
                        Color.secondary.opacity(0.12)
                    }
                }
                .frame(height: 130)
                .overlay {
                    RoundedRectangle(cornerRadius: 4)
                        .strokeBorder(si ? Color.accentColor : Color.secondary.opacity(0.3), lineWidth: si ? 3 : 1)
                }
                Text("\(i + 1)").font(.caption).foregroundStyle(si ? Color.accentColor : Color.secondary)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onAppear { pintor.pedir(i) }
        .accessibilityLabel("Página \(i + 1)")
        .accessibilityAddTraits(si ? .isSelected : [])
    }

    private func fusionar() {
        trabajando = true
        fallo = nil
        let paginas = elegidas.sorted()
        _ = Task<Void, Never> {
            let m = await FusionarPaginasIPad.fusionar(nucleo: nucleo, chat: chat, pdf: pdf, paginas: paginas)
            trabajando = false
            guard let m else {
                fallo = "No se pudieron fusionar las páginas."
                return
            }
            NotificationCenter.default.post(name: .pixpinTrajoCambios, object: nil)
            NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
            cerrar()
            hecho(m)
        }
    }
}

extension ChatAbierto {
    /// Un PDF de mas de una pagina que esta en este aparato.
    func sePuedeFusionar(_ m: MensajeChat) -> Bool { fichero(m)?.pathExtension.lowercased() == "pdf" }

    /// **«Fusionar en un lienzo»**: elegir las paginas y abrir el lienzo.
    func fusionarPaginas(_ m: MensajeChat) {
        guard let url = fichero(m) else { return avisar(Lengua.t("fusionar-paginas-no")) }
        let (chat, nucleo) = (self.chat, almacen.nucleo)
        _ = ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 560, height: 640)) { _ in
            HojaFusionarPaginas(nucleo: nucleo, chat: chat, pdf: url) { nuevo in
                Navegacion.compartida.abrir(.lienzo(chat: chat, mensaje: nuevo, foto: nil))
            }
        }
    }
}

extension ModeloEditorLienzo {
    /// Si el proyecto de este lienzo tiene PDF (para ofrecer fusionar).
    var proyectoConPdf: Bool {
        guard let chat, let nucleo else { return false }
        return nucleo.pdfDelProyecto(chat: chat) != nil
    }

    /// **«Fusionar páginas del PDF…»**: elegirlas y abrir el lienzo nuevo
    /// (se guarda antes lo de ahora).
    func pedirFusionarPaginas() {
        guard let chat, let nucleo, let vista else { return }
        let abrir = alSeguirEnlace
        let hoja = UIHostingController(rootView: HojaFusionarPaginas(nucleo: nucleo, chat: chat) { [weak self] m in
            self?.guardarAhora(terminarTexto: true)
            abrir?(m)
        })
        hoja.modalPresentationStyle = .formSheet
        CajetinesLienzo.presentar(hoja, desde: vista)
    }
}
