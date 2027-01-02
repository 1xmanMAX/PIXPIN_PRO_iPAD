// **Donde esta el usuario y moverse por ello** (el usuario, 1-ene-2027: «que
// pueda acceder a la información de donde estoy o manejar la app»). Lo usa el
// agente: al hablarle o escribirle sabe la pantalla, el documento, su pagina y
// lo que pone en ella; y puede pasar pagina, subir, acercar, volver, cerrar o
// cambiar de documento, y poner la app de noche o de dia.
//
// Mira las vistas que hay en la pantalla, asi que vale para cualquier visor sin
// que el visor sepa nada de esto.

import PDFKit
import PixPinCore
import UIKit

@MainActor
enum ManejarLaApp {
    // MARK: Donde esta

    /// Lo que se manda de una pagina como mucho (el nucleo lo vuelve a recortar).
    private static let letras = 6_000

    static func donde(_ almacen: Almacen?) -> SitioDelUsuario {
        let nav = Navegacion.compartida
        var partes: [String] = []
        var texto = "", elegido = ""
        func chat(_ id: String?) -> String? {
            guard let id, let f = almacen?.chats.first(where: { $0.id == id }) else { return nil }
            return f.esGuardados ? "«Mensajes guardados»" : "«\(f.nombre)»"
        }
        if let v = nav.visor {
            let titulo = VigiaDeVentanas.titulo(v)
            var deQue: String?
            switch v {
            case let .documento(url, _, c, _):
                partes.append("el documento «\(titulo)» (\(url.pathExtension.lowercased()))")
                deQue = c
            case let .nota(c, m):
                partes.append("la nota «\(titulo)»")
                texto = m.texto
                deQue = c
            case let .lienzo(c, _, _): partes.append("un lienzo"); deQue = c
            case let .hoja(c, _): partes.append("una hoja de cálculo"); deQue = c
            case .plano: partes.append("el plano «\(titulo)»")
            case .modelo3d: partes.append("el modelo 3D «\(titulo)»")
            case .puntos: partes.append("el levantamiento de puntos «\(titulo)»")
            case .medio: partes.append("el audio o vídeo «\(titulo)»")
            case .vistaRapida: partes.append("el archivo «\(titulo)»")
            }
            if let pdf = elPdf(), let d = pdf.document, let p = pdf.currentPage {
                partes.append("página \(d.index(for: p) + 1) de \(d.pageCount)")
                texto = p.string ?? ""
                elegido = pdf.currentSelection?.string ?? ""
            }
            if let c = chat(deQue ?? nav.chatAbierto) { partes.append("del chat \(c)") }
            let otros = nav.abiertos.filter { $0.id != v.id }.map { "«\(VigiaDeVentanas.titulo($0.visor))»" }
            if !otros.isEmpty { partes.append("con otros abiertos detrás: \(otros.joined(separator: ", "))") }
        } else if let s = nav.seccion, s != .proyectos {
            partes.append("la pantalla \(s.titulo)")
        } else if let id = nav.chatAbierto, let c = chat(id) {
            partes.append("el chat \(c)")
            texto = (almacen?.mensajes[id] ?? []).suffix(12).map { m in
                let t = m.texto.isEmpty ? m.nombre : m.texto
                return "- " + String(t.prefix(400))
            }.joined(separator: "\n")
        } else {
            partes.append(nav.enFunciones ? "la pantalla Funciones" : "la lista de chats")
        }
        return SitioDelUsuario(sitio: partes.joined(separator: ", "), texto: String(texto.prefix(letras)), elegido: String(elegido.prefix(letras)),
                               hojas: hojasALaVista())
    }

    /// La ruta del documento de delante.
    static func documento() -> String? {
        guard case let .documento(url, _, _, _)? = Navegacion.compartida.visor else { return nil }
        return url.path
    }

    /// **Las hojas que se ven** y donde cae cada una, entera: para que el agente
    /// señale, marque y dibuje en ellas este o no el documento en edicion.
    static func hojasALaVista() -> [HojaEnPantalla] {
        guard let w = ventana(), w.bounds.width > 0, w.bounds.height > 0 else { return [] }
        func hoja(_ doc: String, _ i: Int, _ r: CGRect) -> HojaEnPantalla? {
            guard r.width > 1, r.height > 1 else { return nil }
            return HojaEnPantalla(documento: doc, pagina: UInt32(i), sitio: trozo(r, de: w.bounds.size), proporcion: Double(r.height / r.width))
        }
        if let pdf = elPdf(), let doc = pdf.document, let ruta = documento() {
            return pdf.visiblePages.compactMap { p in hoja(ruta, doc.index(for: p), pdf.convert(pdf.convert(p.bounds(for: pdf.displayBox), from: p), to: nil)) }
        }
        if case .lienzo? = Navegacion.compartida.visor, let v = vistas(VistaEditorLienzoIPad.self).max(by: { area($0) < area($1) }) {
            return [hoja("pindesk:lienzo", 0, v.convert(v.bounds, to: nil))].compactMap { $0 }
        }
        if case let .plano(url, _)? = Navegacion.compartida.visor, let v = vistas(VistaPlanoMetal.self).max(by: { area($0) < area($1) }),
           let c = v.visor.datos?.resumen.caja {
            let a = v.aVista(PuntoPlano(x: c.x0, y: c.y1)), b = v.aVista(PuntoPlano(x: c.x1, y: c.y0))
            return [hoja(url.path, 0, v.convert(CGRect(x: a.x, y: a.y, width: b.x - a.x, height: b.y - a.y), to: nil))].compactMap { $0 }
        }
        return []
    }

    /// La vista con camara que hay delante (un plano, un lienzo, un modelo).
    static func sujeto() -> (any SujetaMarcas)? {
        vistas(UIView.self).compactMap { $0 as? any SujetaMarcas }.max { area($0) < area($1) }
    }

    /// Lo que se desplaza, de mayor a menor.
    static func listas() -> [UIScrollView] { vistas(UIScrollView.self).sorted { area($0) > area($1) } }

    /// `r`, en fracciones de la pantalla.
    static func trozo(_ r: CGRect, de t: CGSize) -> TrozoDePantalla {
        TrozoDePantalla(x: Double(r.minX / t.width), y: Double(r.minY / t.height), ancho: Double(r.width / t.width), alto: Double(r.height / t.height))
    }

    /// Lo que desplaza las hojas de un PDF.
    static func desplazador(de pdf: PDFView) -> UIScrollView? {
        pdf.subviews.lazy.compactMap { $0 as? UIScrollView }.first
    }

    // MARK: Moverse

    /// Si `json` es de aqui, lo hace y devuelve `.some(motivo)` (`nil`: hecho).
    static func atender(_ json: String) -> String?? {
        guard let p = (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any],
              p["accion"] as? String == "manejar_app" else { return nil }
        // Escribio en un documento: que se vea ya, aunque solo se este leyendo.
        if p["que"] as? String == "anotado" {
            if let ruta = p["ruta"] as? String { NotificationCenter.default.post(name: .pixpinDocumentoAnotado, object: ruta) }
            return .some(nil)
        }
        return .some(hacer(p["que"] as? String ?? "", ventana: p["ventana"] as? Int))
    }

    private static func hacer(_ que: String, ventana: Int?) -> String? {
        let nav = Navegacion.compartida
        switch que {
        case "pagina_siguiente", "pagina_anterior":
            let adelante = que == "pagina_siguiente"
            if let pdf = elPdf() {
                if adelante {
                    guard pdf.canGoToNextPage else { return "Esta es la última página." }
                    pdf.goToNextPage(nil)
                } else {
                    guard pdf.canGoToPreviousPage else { return "Esta es la primera página." }
                    pdf.goToPreviousPage(nil)
                }
                return nil
            }
            return correr(adelante ? 0.9 : -0.9)
        case "primera_pagina":
            if let pdf = elPdf() { pdf.goToFirstPage(nil); return nil }
            return correr(-.infinity)
        case "ultima_pagina":
            if let pdf = elPdf() { pdf.goToLastPage(nil); return nil }
            return correr(.infinity)
        case "bajar": return correr(0.6)
        case "subir": return correr(-0.6)
        case "acercar": return acercar(1.5)
        case "alejar": return acercar(1 / 1.5)
        case "atras": return atras()
        case "cerrar", "traer":
            guard let i = ventana, let id = VigiaDeVentanas.contadas[safe: i - 1] else { return "Eso ya no está abierto." }
            if que == "traer" {
                nav.cambiar(a: id)
            } else if nav.visor?.id == id {
                nav.cerrarVisor()
            } else {
                nav.cerrar(escondido: id)
            }
            return nil
        case "modo_oscuro", "modo_claro":
            let tema: Tema = que == "modo_oscuro" ? .oscuro : .claro
            tema.guardar()
            tema.aplicar()
            if nav.visor != nil { ModoNoche.compartido.activo = que == "modo_oscuro" }
            return nil
        default: return "Eso no sé hacerlo."
        }
    }

    private static func atras() -> String? {
        let nav = Navegacion.compartida
        if nav.visor != nil {
            nav.cerrarVisor()
        } else if let s = nav.seccion, s != .proyectos {
            nav.seccion = .proyectos
        } else if let hoja = ventana()?.rootViewController?.presentedViewController, !hoja.isBeingDismissed {
            hoja.dismiss(animated: true)
        } else if nav.chatAbierto != nil {
            nav.chatAbierto = nil
        } else {
            return "No hay más atrás."
        }
        return nil
    }

    /// Corre lo de delante `cuanto` pantallas.
    private static func correr(_ cuanto: CGFloat) -> String? {
        guard let s = laLista() else { return "Aquí no hay nada que mover." }
        let arriba = -s.adjustedContentInset.top
        let abajo = max(arriba, s.contentSize.height - s.bounds.height + s.adjustedContentInset.bottom)
        let y = cuanto.isInfinite ? (cuanto > 0 ? abajo : arriba) : s.contentOffset.y + s.bounds.height * cuanto
        s.setContentOffset(CGPoint(x: s.contentOffset.x, y: min(abajo, max(arriba, y))), animated: true)
        return nil
    }

    private static func acercar(_ k: CGFloat) -> String? {
        if let pdf = elPdf() {
            let nueva = min(pdf.maxScaleFactor, max(pdf.minScaleFactor, pdf.scaleFactor * k))
            UIView.animate(withDuration: 0.25) { pdf.scaleFactor = nueva }
            return nil
        }
        guard let s = vistas(UIScrollView.self).filter({ $0.maximumZoomScale > $0.minimumZoomScale }).max(by: { area($0) < area($1) }) else {
            return "Aquí no puedo acercar por ti: hazlo con dos dedos."
        }
        s.setZoomScale(min(s.maximumZoomScale, max(s.minimumZoomScale, s.zoomScale * k)), animated: true)
        return nil
    }

    // MARK: Lo que hay en la pantalla

    /// La de la app, no la de la barra del agente.
    static func ventana() -> UIWindow? {
        let v = ArribaUIKit.escena()?.windows.filter { !($0 is VentanaQueDejaPasar) && !$0.isHidden } ?? []
        return v.first(where: \.isKeyWindow) ?? v.first { $0.windowLevel == .normal } ?? v.first
    }

    static func elPdf() -> PDFView? {
        guard Navegacion.compartida.visor != nil else { return nil }
        return vistas(PDFView.self).filter { $0.document != nil }.max { area($0) < area($1) }
    }

    /// Lo mas grande que se desplaza a lo alto.
    private static func laLista() -> UIScrollView? {
        vistas(UIScrollView.self)
            .filter { $0.isScrollEnabled && $0.contentSize.height + $0.adjustedContentInset.top + $0.adjustedContentInset.bottom > $0.bounds.height + 1 }
            .max { area($0) < area($1) }
    }

    private static func area(_ v: UIView) -> CGFloat {
        guard let w = v.window else { return 0 }
        let r = v.convert(v.bounds, to: w).intersection(w.bounds)
        return r.isNull ? 0 : r.width * r.height
    }

    /// Las de ese tipo que se ven (lo tapado por una hoja, no).
    private static func vistas<V: UIView>(_ tipo: V.Type) -> [V] {
        guard let w = ventana() else { return [] }
        var arriba = w.rootViewController
        while let p = arriba?.presentedViewController, !p.isBeingDismissed { arriba = p }
        var v: [V] = []
        func mirar(_ x: UIView) {
            guard !x.isHidden, x.alpha > 0.01 else { return }
            if let y = x as? V, area(y) > 0 { v.append(y) }
            x.subviews.forEach(mirar)
        }
        if let raiz = arriba?.view { mirar(raiz) }
        return v
    }
}
