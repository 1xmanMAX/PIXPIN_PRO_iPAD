// **Los tres del riel en lo que se ve en 3D** (modelos y nubes de puntos): los
// marcadores con su vista, anotar encima y los marcos numerados para imprimir,
// en los ficheros de Windows (`.vistas.json`, `.marcos.json`). Lo mismo en los
// dos visores: cada uno solo dice como es su vista (`estado3d`) y como se
// vuelve a ella.

import Combine
import PixPinCore
import SwiftUI
import UIKit

/// La vista que se mira: su camara, su tinta y su foto.
@MainActor
protocol VistaConMarcas3D: UIView {
    var camara: Camara3d { get }
    var tinta: CapaTintaMarcador3DIPad { get }
    /// Anotando o poniendo marcos, los dedos no mueven lo que se ve.
    func alCambiarAnotar()
    func foto(_ listo: @escaping @MainActor (CGImage?) -> Void)
}

@MainActor
protocol VisorConMarcas3D: ObservableObject where ObjectWillChangePublisher == ObservableObjectPublisher {
    var ruta: String { get }
    var titulo: String { get }
    var nucleo: Nucleo? { get }
    var marcadores: MarcadoresDeVista { get }
    var marcos3d: Marcos3D { get }
    var modeloAnotar: ModeloEditorLienzo? { get set }
    var eligiendoMarcador: Bool { get set }
    var preparando: Bool { get set }
    var hayModelo: Bool { get }
    var vistaDeMarcas: (any VistaConMarcas3D)? { get }
    /// Sobre un fondo siempre oscuro, con que color se empieza a anotar; `nil`,
    /// el de siempre.
    var colorDeAnotar: ColorEstilo? { get }
    func estado3d() -> [String: Any]?
    func aplicar(estado e: [String: Any])
    /// Antes de anotar o de poner marcos: fuera lo que hubiera a medias.
    func dejarLoDemas()
}

extension VisorConMarcas3D {
    var colorDeAnotar: ColorEstilo? { nil }
    func dejarLoDemas() { eligiendoMarcador = false }

    // MARK: Marcadores (`Ctrl M` de Windows)

    /// Un marcador con la vista de ahora (todo su estado).
    @discardableResult
    func ponerMarcador(_ emoji: String = "") -> String? {
        guard let e = estado3d() else { return nil }
        let id = marcadores.poner3d(estado: e, nombre: emoji)
        alMoverLaCamara()
        return id
    }

    func irAMarcador(_ i: Int) {
        let l = marcadores.del3d
        guard i < l.count else { return }
        aplicar(estado: l[i].estado)
    }

    func quitarMarcador(_ id: String) {
        if vistaDeMarcas?.tinta.marcador == id, modeloAnotar != nil { terminarAnotar() }
        marcadores.quitar3d(id)
        alMoverLaCamara()
    }

    /// Quita el `i` de la lista; lo que da, lo devuelve.
    func quitarMarcador(en i: Int) -> (() -> Void)? {
        let l = marcadores.del3d
        guard l.indices.contains(i) else { return nil }
        let m = l[i]
        quitarMarcador(m.id)
        return { [weak self] in
            self?.marcadores.devolver3d(id: m.id, nombre: m.nombre, estado: m.estado, en: i)
            self?.alMoverLaCamara()
        }
    }

    /// El marcador que es la vista de ahora, si lo hay.
    func marcadorDeAhora() -> String? {
        guard let c = vistaDeMarcas?.camara else { return nil }
        return marcadores.del3d.first { m in camaraDeEstado3d(m.estado).map { mismaCamara3d(c, $0) } ?? false }?.id
    }

    /// Tras mover la camara: la tinta del marcador de ahora (o ninguna);
    /// saliendo de su vista se deja de anotar.
    func alMoverLaCamara() {
        guard let v = vistaDeMarcas else { return }
        let m = marcadorDeAhora()
        guard m != v.tinta.marcador else { return }
        if modeloAnotar != nil { terminarAnotar() }
        v.tinta.marcador = m
        v.tinta.leido = nil
        guard let m, let nucleo else { return }
        let r = nucleo.rutaDeTintaDeMarcador3d(modelo: ruta, id: m)
        let hay = FileManager.default.fileExists(atPath: r) || FileManager.default.fileExists(atPath: r + ".gz")
        guard hay else { return }
        Task {
            let leido = await Task.detached(priority: .utility) { () -> LienzoLeido? in
                guard let l = try? Lienzo.deFichero(ruta: r) else { return nil }
                return try? leerLienzo(l.plano())
            }.value
            guard v.tinta.marcador == m, self.modeloAnotar == nil else { return }
            v.tinta.leido = leido
        }
    }

    // MARK: Anotar sobre un marcador

    /// **Anotar sobre la vista de ahora** con el lienzo (su barra, sus
    /// colores, texto...). Si no es la de un marcador, se pone uno: lo
    /// anotado va siempre con su vista.
    func alternarAnotar() {
        if modeloAnotar != nil { return terminarAnotar() }
        guard let nucleo, let v = vistaDeMarcas, hayModelo else { return }
        dejarLoDemas()
        if marcadorDeAhora() == nil { ponerMarcador() }
        alMoverLaCamara()
        guard let m = marcadorDeAhora() else { return }
        let r = nucleo.rutaDeTintaDeMarcador3d(modelo: ruta, id: m)
        guard let ed = try? EditorLienzo.deFichero(ruta: r, crear: true) else { return }
        let modelo = ModeloEditorLienzo(editor: ed, referencia: "modelo3d|" + r, nucleo: nucleo, titulo: titulo, nocheDeLaApp: true)
        modelo.noSirven = ["vinculo"]
        modelo.elegir("lapiz")
        // Trazo limpio: sobre un modelo se senala, no se boceta.
        modelo.cambiarEstilo(.rugosidad(valor: 0))
        if let color = colorDeAnotar {
            modelo.cambiarEstilo(.trazo(color: color))
            modelo.sobreOscuro = true
        }
        modelo.alCerrar = { [weak self] in self?.terminarAnotar() }
        modelo.alDeshacer = { [weak v, weak ed] in
            _ = ed?.deshacer()
            v?.tinta.setNeedsDisplay()
        }
        modelo.alRehacer = { [weak v, weak ed] in
            _ = ed?.rehacer()
            v?.tinta.setNeedsDisplay()
        }
        modeloAnotar = modelo
        v.tinta.modelo = modelo
        v.alCambiarAnotar()
    }

    /// Deja de anotar: lo escrito se guarda y se ve como la tinta de siempre.
    func terminarAnotar() {
        guard let modelo = modeloAnotar, let v = vistaDeMarcas else { return }
        _ = modelo.editor.terminarTexto()
        let leido = try? leerLienzo(modelo.editor.plano())
        modelo.guardarAhora()
        modeloAnotar = nil
        v.tinta.modelo = nil
        v.tinta.leido = leido
        v.alCambiarAnotar()
    }

    // MARK: Marcos numerados

    func alternarMarcos3D() {
        if modeloAnotar != nil { terminarAnotar() }
        dejarLoDemas()
        objectWillChange.send()
        marcos3d.activo.toggle()
        vistaDeMarcas?.alCambiarAnotar()
    }

    /// **Imprimir los marcos**: cada uno con su vista, fotografiado y
    /// recortado a su recuadro; una hoja por marco. Sin marcos, lo que se ve.
    func imprimirMarcos3D() {
        guard let v = vistaDeMarcas, hayModelo, !preparando else { return }
        let lista = marcos3d.lista
        let antes = estado3d()
        var hojas: [UIImage] = []
        preparando = true
        func listo() {
            if let antes { aplicar(estado: antes) }
            preparando = false
            guard !hojas.isEmpty else { return }
            let impresora = UIPrintInteractionController.shared
            let info = UIPrintInfo.printInfo()
            info.jobName = titulo
            info.outputType = .photo
            if let h = hojas.first { info.orientation = h.size.width >= h.size.height ? .landscape : .portrait }
            impresora.printInfo = info
            impresora.printPageRenderer = nil
            impresora.printingItem = nil
            impresora.printingItems = hojas
            _ = impresora.present(from: CGRect(x: v.bounds.maxX - 60, y: 60, width: 1, height: 1), in: v,
                                  animated: true, completionHandler: nil)
        }
        guard !lista.isEmpty else {
            v.foto { img in
                if let img = img.map({ v.tinta.conTinta($0) }) { hojas.append(UIImage(cgImage: img)) }
                listo()
            }
            return
        }
        func siguiente(_ i: Int) {
            guard i < lista.count else { return listo() }
            let m = lista[i]
            aplicar(estado: m.estado)
            // Que lleguen los indices del filtro antes de la foto.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
                v.foto { img in
                    if let img = img.map({ v.tinta.conTinta($0) }) {
                        let r = Marcos3D.rect(m.caja, en: CGSize(width: img.width, height: img.height)).integral
                        if let c = img.cropping(to: r) { hojas.append(UIImage(cgImage: c)) }
                    }
                    siguiente(i + 1)
                }
            }
        }
        siguiente(0)
    }
}

/// El riel de la derecha: los tres de siempre.
struct RielDeMarcas3D<V: VisorConMarcas3D>: View {
    @ObservedObject var visor: V
    let visible: Bool

    /// **El riel de la derecha** (Android: `RielDelVisor`): los tres de
    /// siempre.
    var body: some View {
        RielCompacto(visible: visible) {
            TresDelRiel(
                marcando: visor.eligiendoMarcador, anotando: visor.modeloAnotar != nil, enmarcando: visor.marcos3d.activo,
                marcar: { visor.eligiendoMarcador.toggle() },
                anotar: { visor.alternarAnotar() },
                enmarcar: { visor.alternarMarcos3D() },
                menuMarcador: {},
                // Mantener: imprimir.
                menuMarco: {
                    Button { visor.imprimirMarcos3D() } label: {
                        Label(visor.marcos3d.lista.isEmpty ? "Imprimir lo que se ve" : "Imprimir los marcos",
                              systemImage: "printer")
                    }
                    if !visor.marcos3d.lista.isEmpty {
                        Button(role: .destructive) { visor.marcos3d.borrar() } label: {
                            Label("Borrar los marcos", systemImage: "trash")
                        }
                    }
                })
        }
        .background { atajosDelRiel }
    }

    /// La tecla del marcador (⌘M).
    private var atajosDelRiel: some View {
        Button("") { visor.eligiendoMarcador.toggle() }
            .keyboardShortcut("m", modifiers: .command)
            .opacity(0)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}
