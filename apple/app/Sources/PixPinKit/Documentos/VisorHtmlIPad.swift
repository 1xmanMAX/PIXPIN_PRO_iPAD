// **Un HTML** en su visor (el `VisorHtml.swift` del Mac): `WKWebView` con el
// fichero y lo que tenga a su lado (imagenes, estilos), el buscador del
// sistema y el modo noche comun de los visores (la luz invertida con el
// tono conservado, el `invert(1) hue-rotate(180deg)` del movil).
//
// **La tinta encima de la pagina** (Windows `visor_html.rs`, Mac
// `TintaWeb.swift`): el lapiz del riel (o apoyar el Apple Pencil) anota con
// las herramientas del lector. Va en `Nucleo.rutaDeTintaDePagina` (la de un
// adjunto viaja, `anot-<uid>`), en pixeles CSS del documento: quieta, va
// DENTRO de la pagina como un SVG (se desplaza y se acerca con ella sin
// retraso); mientras se arrastra un trazo la pinta una capa encima.
// **Exportar**: la pagina en PDF con lo anotado (`createPDF`), para
// compartir o imprimir.

import PDFKit
import PixPinCore
import SwiftUI
import UIKit
import WebKit

@MainActor
final class ControladorHtmlIPad: NSObject, ObservableObject {
    let web: PaginaHtml
    /// La pagina ocupa la pantalla y no se desplaza (un lienzo compartido, un
    /// juego): va de borde a borde, y sus barras saben lo que tapa la nuestra.
    @Published private(set) var aPantalla = false
    private let dedos = DedosQueMueven()
    let modelo = ModeloLectorIPad()
    /// El fichero y el nucleo (sin nucleo, no hay tinta).
    private(set) var url: URL?
    var nucleo: Nucleo?
    @Published var aviso: String?
    /// **Los marcos numerados** (Windows, 19-oct, Mac `VisorHtml.swift`): en
    /// pixeles CSS del documento, como la tinta.
    @Published private(set) var marcos = MarcosDoc(documento: nil)
    private var marcoEnCurso: (CGPoint, CGPoint)?

    private var editor: EditorLienzo?
    private var leido: (version: UInt64, lienzo: LienzoLeido)?
    /// A que aumento se leyo con sus tiradores (`nil`, sin ellos).
    private var leidoCon: CGFloat?
    /// La barra de herramientas del lienzo y su panel.
    private(set) lazy var tinta = HerramientasDeTinta(nucleo: nucleo, ademas: ["vinculo"])
    /// Si la pagina se esta moviendo (entonces, a pantalla completa).
    let quietud = QuietudDelVisor()
    /// Buscar, en la barra del nombre.
    let buscador = BuscarEnElVisor()
    private var enviado: String?
    private var ultimaHerramienta = "lapiz"
    private let alDia = AlDiaLector()
    private var guardado: DispatchWorkItem?
    /// Mientras se arrastra un trazo (entonces lo pinta `capa`).
    private(set) var pulsando = false
    let capa = CapaTintaWebIPad()
    /// **Marcar el texto leyendo** (Windows 34adbfad y f8090d03, Mac
    /// b349d42): el guion de Windows en la pagina habla por `pixpinMarcas`
    /// y Rust guarda en `anot-<uid>.marcas-texto.json` (`nil` sin nucleo).
    private var marcasTexto: MarcasDePagina?
    private let colaMarcas = DispatchQueue(label: "pinDesk.html.marcas", qos: .userInitiated)
    private var mirarMarcas: Timer?
    private(set) lazy var gesto: GestoDeTinta = {
        let g = GestoDeTinta()
        g.aceptar = { [weak self] t in self?.aceptar(t) ?? false }
        g.trazo = { [weak self] fase, toques in self?.trazo(fase, toques) }
        g.cancelsTouchesInView = true
        return g
    }()

    override init() {
        let config = WKWebViewConfiguration()
        config.dataDetectorTypes = [.link]
        // En cada pagina antes que los suyos. Primero el del estilo: el de
        // marcar pone el suyo en cuanto la pagina
        // esta leida, y con el dentro ninguna parece «sin estilo».
        config.userContentController.addUserScript(WKUserScript(source: ControladorHtmlIPad.guionPaginaSinEstilo,
                                                                injectionTime: .atDocumentStart,
                                                                forMainFrameOnly: true))
        config.userContentController.addUserScript(WKUserScript(source: guionDeMarcarPaginas(),
                                                                injectionTime: .atDocumentStart,
                                                                forMainFrameOnly: true))
        let mensajero = MensajeroMarcasHtml()
        config.userContentController.add(mensajero, name: "pixpinMarcas")
        config.userContentController.add(mensajero, name: "pindeskGuardar")
        web = PaginaHtml(frame: .zero, configuration: config)
        web.allowsBackForwardNavigationGestures = true
        web.isOpaque = false
        super.init()
        BuscarEnLaWeb.enganchar(web, buscador)
        dedos.seMueveSolo = { [weak self] in self?.aPantalla == true }
        dedos.poner(en: web, quietud)
        buscador.invitacion = "Buscar en la página"
        ponerTono(noche: ModoNoche.compartido.activo)
        mensajero.controlador = self
        capa.controlador = self
        web.scrollView.addGestureRecognizer(gesto)
        quietud.vigilar(web.scrollView)
        toqueBarras.alTocar = { [weak self] in self?.quietud.tocado() }
        toqueBarras.poner(en: web)
        actualizarGestos()
    }

    private let toqueBarras = ToqueQueEnsena()

    /// Lo que la barra de herramientas hace con la tinta de la pagina.
    private func montarTinta() {
        tinta.editores = { [weak self] in (self?.editor).map { [$0] } ?? [] }
        tinta.anotando = { [weak self] in self?.modelo.anotando ?? false }
        tinta.elegir = { [weak self] h in self?.elegir(h) }
        tinta.deshacer = { [weak self] in self?.deshacer() }
        tinta.rehacer = { [weak self] in self?.rehacer() }
        tinta.repintar = { [weak self] in self?.enviarALaPagina() }
        tinta.alCambiar = { [weak self] in self?.programarGuardado() }
        tinta.desplazador = { [weak self] in self?.web.scrollView }
    }

    func cargar(_ url: URL) {
        self.url = url
        montarTinta()
        if let nucleo, marcasTexto == nil {
            marcasTexto = nucleo.marcasDePagina(documento: url.path, idioma: Lengua.catalogo.etiqueta())
            // Las marcas que lleguen con la sincronizacion, cada 2 s.
            mirarMarcas?.invalidate()
            mirarMarcas = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
                MainActor.assumeIsolated {
                    self?.mirarMarcasTexto()
                    self?.mirarSiCambio()
                }
            }
            mirarMarcas?.tolerance = 0.7
        }
        marcos = MarcosDoc(documento: url, nucleo: nucleo)
        leerMarcadores()
        fechaVista = Self.fecha(url)
        web.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
        abrirTinta(crear: false)
        actualizarGestos()
    }

    func buscar() {
        buscador.alternar()
    }

    /// El modo noche: un filtro sobre la pagina entera (las imagenes vuelven
    /// a su color con el mismo filtro otra vez; la tinta tambien).
    /// **Una pagina que no trae ningun estilo** se lee como un Word: su
    /// letra, sus margenes y al ancho de la pantalla. La que trae el suyo
    /// (o su `viewport`) no se toca.
    static let guionPaginaSinEstilo = """
      document.addEventListener('DOMContentLoaded',function(){
      if(document.querySelector('style:not([id^="pixpin"]),link[rel~="stylesheet"],meta[name="viewport"],frameset,[style],[bgcolor],table[width]'))return;
      var d=document.head||document.documentElement;
      var m=document.createElement('meta');m.name='viewport';m.content='width=device-width,initial-scale=1';d.appendChild(m);
      var s=document.createElement('style');s.id='pixpin-lectura';
      s.textContent='html{-webkit-text-size-adjust:100%}body{font:17px/1.55 "Noto Serif",ui-serif,Georgia,serif;color:#1e1e22;max-width:46em;margin:0 auto;padding:28px 24px 48px;overflow-wrap:break-word}img,video,svg{max-width:100%;height:auto}h1,h2,h3{line-height:1.25}pre{white-space:pre-wrap}';
      d.appendChild(s);},{once:true});
      """

    /// Detras de la pagina (tambien al estirarla), el papel de todos.
    private func ponerTono(noche: Bool) { ponerTono(noche ? TonoDelVisor.oscuro : .white) }

    private func ponerTono(_ c: UIColor) {
        web.backgroundColor = c
        web.scrollView.backgroundColor = c
        web.underPageBackgroundColor = c
    }

    func ponerNoche(_ si: Bool) {
        ponerTono(noche: si)
        // **La que trae su dia y su noche** (los cronogramas): se le dice cual
        // y no se le da la vuelta a la luz. Con el iPhone de noche salia clara
        // a medias, porque ya venia oscura. La tinta si: negra no se veria.
        let propia = """
          (function(){if(!document.querySelector('meta[name="pixpin-tema"]'))return '';
          var h=document.documentElement;h.classList.toggle('noche',\(si));h.classList.toggle('dia',\(!si));
          var s=document.getElementById('pixpin-noche');if(!s){s=document.createElement('style');s.id='pixpin-noche';h.appendChild(s);}
          s.textContent=\(si)?'#pixpin-tinta{filter:invert(1) hue-rotate(180deg)}':'';
          return getComputedStyle(document.body||h).backgroundColor;})();
          """
        web.evaluateJavaScript(propia) { [weak self] r, _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                guard let fondo = r as? String, !fondo.isEmpty else { return self.darLaVuelta(si) }
                if let c = Self.color(css: fondo) { self.ponerTono(c) }
            }
        }
    }

    /// «rgb(17, 24, 32)» a color; `nil` si es transparente u otra cosa.
    static func color(css: String) -> UIColor? {
        let n = css.split(whereSeparator: { !"0123456789.".contains($0) }).compactMap { Double($0) }
        guard css.hasPrefix("rgb"), n.count == 3 || (n.count == 4 && n[3] > 0.99) else { return nil }
        return UIColor(red: n[0] / 255, green: n[1] / 255, blue: n[2] / 255, alpha: 1)
    }

    private func darLaVuelta(_ si: Bool) {
        let js = si
            ? """
              (function(){var s=document.getElementById('pixpin-noche');if(!s){s=document.createElement('style');s.id='pixpin-noche';document.documentElement.appendChild(s);}
              s.textContent='html{filter:invert(1) hue-rotate(180deg);background:\(NegroPuro.activo ? "#fff" : "#dfdfdf")}img,video,picture,canvas,svg image,#pixpin-tinta,#pixpin-marcos,#pixpin-marcas{filter:invert(1) hue-rotate(180deg)}';
              if(document.body&&getComputedStyle(document.body).backgroundColor==='rgb(255, 255, 255)')s.textContent+='body{background:transparent!important}';})();
              """
            : "(function(){var s=document.getElementById('pixpin-noche');if(s){s.remove();}})();"
        web.evaluateJavaScript(js, completionHandler: nil)
    }

    /// Si la pagina es de las que ocupan la pantalla. A las compartidas desde
    /// PinDesk se les dice ademas donde empezar lo que va arriba.
    private static let mirarLaPantalla = """
    (function(){var e=document.documentElement,b=document.body;if(!b)return false;
    var m=document.querySelector('meta[name=viewport]'),cubre=!!m&&/viewport-fit\\s*=\\s*cover/.test(m.content);
    var fija=getComputedStyle(e).overflowY==='hidden'||getComputedStyle(b).overflowY==='hidden';
    if(Math.max(e.scrollHeight,b.scrollHeight)>innerHeight+4||!(fija||cubre))return false;
    if(!m){m=document.createElement('meta');m.name='viewport';m.content='width=device-width,initial-scale=1';document.head.appendChild(m);}
    if(!cubre)m.content+=',viewport-fit=cover';
    if(document.getElementById('lienzo')&&document.getElementById('pizarra')&&!document.getElementById('pindesk-huecos')){
      var s=document.createElement('style');s.id='pindesk-huecos';var h='env(safe-area-inset-top)';
      s.textContent='@media screen{.hoja[data-tipo=nota]{padding-top:'+h+';box-sizing:border-box}.hoja[data-tipo=nota]>.tinta{top:'+h+'}'
        +'.hoja[data-tipo=tabla]{top:'+h+'}#aviso{top:calc(18px + '+h+')}#indice-fijo{top:calc(12px + '+h+')}'
        +'@media (min-width:601px){#cajon{top:calc(12px + '+h+')}}}';
      document.head.appendChild(s);dispatchEvent(new Event('resize'));}
    return true;})()
    """

    /// La pagina termino de cargar: la tinta otra vez dentro.
    func alCargar() {
        if !generada { web.evaluateJavaScript(Self.guionDeGuardar, completionHandler: nil) }
        web.evaluateJavaScript(Self.mirarLaPantalla) { [weak self] r, _ in
            MainActor.assumeIsolated {
                let si = (r as? Bool) == true
                if self?.aPantalla != si { self?.aPantalla = si }
            }
        }
        enviado = nil
        enviarALaPagina()
        enviarMarcos()
        mirarCronograma()
    }

    // MARK: Lo anotado con las herramientas de la propia pagina

    /// La hizo la app para ensenar otro fichero (un cronograma): no se escribe.
    var generada = false
    private var fechaVista: Date?
    private let colaPagina = DispatchQueue(label: "pinDesk.html.guardar", qos: .userInitiated)

    /// Las paginas que comparte PinDesk saben volver a escribirse con lo anotado
    /// (`paginaAnotada`). Aqui su «Guardar» no descarga una copia: actualiza este
    /// archivo, el del chat. Y sin pulsarlo tambien, al rato de cada cambio.
    private static let guionDeGuardar = """
    (function(){if(typeof window.paginaAnotada!=='function'||window.__pindeskGuardar)return;
    var base=window.paginaAnotada(),t=0;
    function sacar(){clearTimeout(t);var h=window.paginaAnotada();if(h===base)return null;base=h;return h;}
    function mirar(pedido){var h=sacar();if(h||pedido)window.webkit.messageHandlers.pindeskGuardar.postMessage({html:h||'',pedido:!!pedido});}
    window.__pindeskGuardar={sacar:sacar,otraVez:function(){base='';}};
    function luego(){clearTimeout(t);t=setTimeout(function(){mirar(false)},1200);}
    ['pointerup','keyup','input','click'].forEach(function(e){addEventListener(e,luego,true)});
    document.addEventListener('visibilitychange',function(){if(document.hidden)mirar(false)});
    addEventListener('click',function(e){if(e.target.closest&&e.target.closest('#guardar')){e.preventDefault();e.stopImmediatePropagation();mirar(true);}},true);
    addEventListener('keydown',function(e){if((e.metaKey||e.ctrlKey)&&(e.key||'').toLowerCase()==='s'){e.preventDefault();e.stopImmediatePropagation();mirar(true);}},true);
    })()
    """

    private static func fecha(_ url: URL) -> Date? {
        (try? FileManager.default.attributesOfItem(atPath: url.path))?[.modificationDate] as? Date
    }

    /// La pagina manda como ha quedado (vacia: no habia nada nuevo).
    func atenderGuardar(_ html: String, pedido: Bool) {
        guard !html.isEmpty else {
            if pedido { decir("Ya estaba guardado") }
            return
        }
        guard !generada, let url, html.hasPrefix("<!DOCTYPE html>"), html.contains("id=\"lienzo\"") else { return }
        colaPagina.async { [weak self] in
            var fallo: String?
            do { try Data(html.utf8).write(to: url, options: .atomic) } catch { fallo = error.localizedDescription }
            let como = fallo
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    if como == nil {
                        NotificationCenter.default.post(name: .pixpinDocumentoAnotado, object: url.path)
                        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                    }
                    guard let self else { return }
                    if let como {
                        self.aviso = "No se pudo guardar: \(como)"
                        self.web.evaluateJavaScript("window.__pindeskGuardar&&__pindeskGuardar.otraVez()", completionHandler: nil)
                    } else {
                        self.fechaVista = Self.fecha(url)
                        if pedido { self.decir("Guardado en el chat") }
                    }
                }
            }
        }
    }

    private func decir(_ texto: String) {
        aviso = texto
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.8) { [weak self] in
            if self?.aviso == texto { self?.aviso = nil }
        }
    }

    /// Lo que quede sin guardar, al salir. Se queda con el controlador hasta que
    /// la pagina conteste.
    private func guardarPagina() {
        guard !generada else { return }
        web.evaluateJavaScript("window.__pindeskGuardar?__pindeskGuardar.sacar():null") { r, _ in
            MainActor.assumeIsolated {
                if let html = r as? String { self.atenderGuardar(html, pedido: false) }
            }
        }
    }

    /// Lo anotado en otro aparato llego con la sincronizacion: se vuelve a leer,
    /// si aqui no hay nada a medias.
    private func mirarSiCambio() {
        guard aPantalla, let url, let ahora = Self.fecha(url), let antes = fechaVista, ahora != antes else { return }
        web.evaluateJavaScript("window.__pindeskGuardar?__pindeskGuardar.sacar():null") { [weak self] r, _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                if let html = r as? String { return self.atenderGuardar(html, pedido: false) }
                self.fechaVista = ahora
                self.web.reload()
            }
        }
    }

    // MARK: Cronograma (Windows 0.25.24, el Mac 81d09be7)

    /// Si la pagina es un cronograma: el zoom es del plan (`cronoZoom` de la
    /// pagina), asi la columna de actividades y las fechas siguen pegadas.
    @Published private(set) var esCronograma = false

    /// Las partes del cronograma que el usuario ha escondido.
    @Published var escondido = CronogramaEnPantalla.guardado {
        didSet {
            CronogramaEnPantalla.guardado = escondido
            ponerEscondido()
            if !escondido.isEmpty, hayAnotado { decir("Con anotaciones encima se ve entero") }
        }
    }

    /// Lo anotado va en su sitio de la pagina: sin las partes, no casaria.
    private var hayAnotado: Bool {
        modelo.anotando || marcos.activo || !marcos.lista.isEmpty
            || (enviado != nil && enviado != SvgDeTintaIPad.svg(nil))
    }

    private func ponerEscondido() {
        guard esCronograma else { return }
        web.evaluateJavaScript(CronogramaEnPantalla.esconder(hayAnotado ? [] : escondido), completionHandler: nil)
    }

    private func mirarCronograma() {
        web.evaluateJavaScript("typeof window.cronoZoom==='function'") { [weak self] r, _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                let si = (r as? Bool) == true
                if self.esCronograma != si { self.esCronograma = si }
                guard si else { return }
                let sv = self.web.scrollView
                sv.setZoomScale(1, animated: false)
                sv.minimumZoomScale = 1
                sv.maximumZoomScale = 1
                self.web.evaluateJavaScript(CronogramaEnPantalla.guion, completionHandler: nil)
                self.ponerEscondido()
            }
        }
    }

    // MARK: La tinta

    var conLapiz: Bool { url != nil && nucleo != nil }

    private func abrirTinta(crear: Bool) {
        guard editor == nil, let url, let nucleo else { return }
        let ruta = nucleo.rutaDeTintaDePagina(documento: url.path)
        guard crear || FileManager.default.fileExists(atPath: ruta),
              let ed = try? EditorLienzo.deFichero(ruta: ruta, crear: true) else { return }
        editor = ed
        aplicarHerramienta(ed)
        enviarALaPagina()
    }

    private var zoom: CGFloat { max(web.scrollView.zoomScale, 0.01) }

    private func lienzo() -> LienzoLeido? {
        guard let ed = editor else { return nil }
        let v = ed.version()
        // Con los tiradores, tambien lo de encima, a la medida de la pantalla.
        let z: CGFloat? = HerramientasDeTinta.conTiradores(modelo.herramienta) ? zoom : nil
        if leido?.version != v || leidoCon != z {
            let s = web.scrollView.contentSize
            let caja = CGRect(x: -200, y: -200, width: s.width / zoom + 400, height: s.height / zoom + 400)
            if let l = HerramientasDeTinta.leer(ed, tiradores: z != nil, zoom: z ?? 1, caja: caja) {
                leido = (v, l)
                leidoCon = z
            }
        }
        return leido?.lienzo
    }

    /// Manda a la pagina lo anotado (un SVG en px CSS), si cambio.
    func enviarALaPagina(vacia: Bool = false) {
        let svg = SvgDeTintaIPad.svg(vacia ? nil : lienzo())
        guard svg != enviado else { return }
        enviado = svg
        let js = "(function(s){var d=document.getElementById('pixpin-tinta');if(!d){d=document.createElement('div');d.id='pixpin-tinta';"
            + "d.style.cssText='position:absolute;left:0;top:0;width:0;height:0;overflow:visible;pointer-events:none;z-index:2147483647';"
            + "document.documentElement.appendChild(d);}d.innerHTML=s;})(" + SvgDeTintaIPad.cadenaJS(svg) + ")"
        web.evaluateJavaScript(js, completionHandler: nil)
    }

    /// La capa de encima, mientras se arrastra: lo mismo que la pagina.
    func pintar(en ctx: CGContext, vista: UIView, sucio: CGRect) {
        if let (a, b) = marcoEnCurso {
            let o = web.scrollView.convert(CGPoint.zero, to: vista), k = zoom
            ctx.setStrokeColor(PintarMarcos.azul.cgColor)
            ctx.setLineWidth(1.2)
            ctx.setLineDash(phase: 0, lengths: [5, 3])
            ctx.stroke(RecorteCaptura.rectEntre(CGPoint(x: o.x + a.x * k, y: o.y + a.y * k),
                                                CGPoint(x: o.x + b.x * k, y: o.y + b.y * k)))
            return
        }
        guard pulsando, let l = lienzo(), !l.figuras.isEmpty else { return }
        let o = web.scrollView.convert(CGPoint.zero, to: vista)
        let k = zoom
        ctx.saveGState()
        ctx.translateBy(x: o.x, y: o.y)
        ctx.scaleBy(x: k, y: k)
        let visible = CGRect(x: (sucio.minX - o.x) / k, y: (sucio.minY - o.y) / k,
                             width: sucio.width / k, height: sucio.height / k)
        PintorTintaHoja(lienzo: l).pintar(en: ctx, limites: visible)
        ctx.restoreGState()
    }

    private func aplicarHerramienta(_ ed: EditorLienzo) {
        let h = modelo.anotando ? modelo.herramienta : "lapiz"
        tinta.aplicar(a: ed, herramienta: h, color: HerramientasDeTinta.color(de: h))
    }

    private func actualizarGestos() {
        var tipos: [UITouch.TouchType] = conLapiz ? [.pencil] : []
        if modelo.anotando {
            tipos.append(.indirectPointer)
            if modelo.conDedo { tipos.append(.direct) }
        }
        // Poniendo marcos, tambien el dedo: se arrastra uno, y dos desplazan.
        if marcos.activo { tipos = [.pencil, .indirectPointer, .direct] }
        gesto.allowedTouchTypes = tipos.map { NSNumber(value: $0.rawValue) }
        gesto.isEnabled = conLapiz || marcos.activo
        web.scrollView.panGestureRecognizer.minimumNumberOfTouches =
            marcos.activo || (modelo.anotando && modelo.conDedo) ? 2 : 1
    }

    func aceptar(_ t: UITouch) -> Bool {
        if marcos.activo { return true }
        guard conLapiz else { return false }
        switch t.type {
        case .pencil:
            verLapiz()
            if !modelo.anotando { elegir(ultimaHerramienta) }
            return true
        case .direct: return modelo.anotando && modelo.conDedo
        default: return modelo.anotando
        }
    }

    func trazo(_ fase: FasePuntero, _ toques: [UITouch]) {
        if marcos.activo || marcoEnCurso != nil {
            if let t = toques.last {
                let p = t.preciseLocation(in: web.scrollView)
                arrastrarMarco(fase, CGPoint(x: p.x / zoom, y: p.y / zoom))
            }
            return
        }
        if editor == nil { abrirTinta(crear: true) }
        guard let ed = editor else { return }
        if fase == .pulsar {
            pulsando = true
            tinta.alApoyar(en: ed, herramienta: modelo.herramienta)
            // Lo que se mueve o se borra lo ensena la capa: sin su copia
            // quieta debajo.
            if !HerramientaLienzo.aMano.contains(modelo.herramienta) { enviarALaPagina(vacia: true) }
        }
        let k = zoom
        for t in toques {
            let p = t.preciseLocation(in: web.scrollView)
            let presion: Float? = t.type == .pencil && t.maximumPossibleForce > 0
                ? Float(min(max(t.force / t.maximumPossibleForce, 0), 1)) : nil
            _ = ed.puntero(fase: fase, x: Float(p.x / k), y: Float(p.y / k), presion: presion, modificadores: 0,
                           zoom: Float(k))
        }
        capa.setNeedsDisplay()
        if fase == .soltar || fase == .cancelar {
            modelo.puedeDeshacer = ed.puedeDeshacer()
            // Una forma recien hecha vuelve a la flecha: la barra, con ella.
            let h = tinta.alLevantar(de: ed, en: toques.last?.location(in: web), vista: web)
            if modelo.anotando, !h.isEmpty, h != modelo.herramienta { modelo.herramienta = h }
            // Primero la pagina y luego se vacia la capa: sin parpadeo.
            enviarALaPagina()
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.06) { [weak self] in
                MainActor.assumeIsolated {
                    self?.pulsando = false
                    self?.capa.setNeedsDisplay()
                }
            }
            programarGuardado()
        }
    }

    private func programarGuardado() {
        guardado?.cancel()
        guard let ed = editor else { return }
        let alDia = self.alDia, ruta = url?.path ?? ""
        let tarea = DispatchWorkItem {
            guard ed.sinGuardar() else { return }
            do {
                if try alDia.guardar(0, ed).escrito {
                    DispatchQueue.main.async {
                        NotificationCenter.default.post(name: .pixpinDocumentoAnotado, object: ruta)
                        NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                    }
                }
            } catch {
                NSLog("PixPin: no se pudo guardar la tinta de la página: %@", "\(error)")
            }
        }
        guardado = tarea
        DispatchQueue.global(qos: .utility).asyncAfter(deadline: .now() + 0.8, execute: tarea)
    }

    /// Un mensaje del guion de marcar: Rust lo guarda (en su cola, en orden)
    /// y lo que conteste va a la pagina.
    fileprivate func atenderMarcas(_ texto: String) {
        guard let marcas = marcasTexto else { return }
        colaMarcas.async { [weak self] in
            guard let js = marcas.atender(mensaje: texto) else { return }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.web.evaluateJavaScript(js, completionHandler: nil) }
            }
        }
    }

    private func mirarMarcasTexto() {
        guard let marcas = marcasTexto else { return }
        colaMarcas.async { [weak self] in
            guard let js = marcas.mirar() else { return }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.web.evaluateJavaScript(js, completionHandler: nil) }
            }
        }
    }

    func guardarYa() {
        guardarPagina()
        mirarMarcas?.invalidate()
        mirarMarcas = nil
        guard guardado != nil else { return }
        guardado?.perform()
        guardado = nil
    }

    // MARK: Exportar

    /// **La pagina en PDF con lo anotado** (la tinta ya va dentro), para
    /// compartirla con el original o imprimirla.
    func exportar(imprimir: Bool) {
        guard let url else { return }
        // Sin los tiradores de lo elegido.
        if modelo.anotando { elegir("leer") }
        let titulo = url.deletingPathExtension().lastPathComponent
        paginaEnPdf { [weak self] datos in
            guard let self else { return }
            if imprimir {
                SalidaDocumentoIPad.imprimir(datos, titulo: titulo, desde: self.web)
                return
            }
            // La pagina tal cual, y sus hojas (con lo anotado) en PDF e imagen.
            let p = PrepararCompartir.deVisor(titulo: titulo, original: url, pdf: datos)
            p.extras = [ExtraCompartir(formato: FormatoCompartir(id: IdFormato.web, nombre: "HTML", cuantas: .ninguna,
                                                                simbolo: "globe"), que: .ficheros([url]))]
            p.formatoInicial = IdFormato.web
            HojaCompartir.abrir(p)
        }
    }

    /// La pagina entera en PDF, con lo anotado y sin los recuadros de los
    /// marcos (que son solo para la pantalla).
    private func paginaEnPdf(_ listo: @escaping @MainActor @Sendable (Data) -> Void) {
        enviarALaPagina()
        web.evaluateJavaScript("(function(){var d=document.getElementById('pixpin-marcos');if(d)d.innerHTML='';})()") {
            [weak self] _, _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.web.createPDF(configuration: WKPDFConfiguration()) { [weak self] r in
                    MainActor.assumeIsolated {
                        guard let self else { return }
                        self.enviarMarcos()
                        guard case let .success(datos) = r else {
                            self.aviso = "No se pudo hacer el PDF de la página."
                            return
                        }
                        listo(datos)
                    }
                }
            }
        }
    }

    // MARK: Marcos

    /// Los recuadros, DENTRO de la pagina: se mueven y se acercan con ella.
    private func enviarMarcos() {
        let svg = SvgDeTintaIPad.marcos(marcos.lista)
        let js = "(function(s){var d=document.getElementById('pixpin-marcos');if(!d){d=document.createElement('div');d.id='pixpin-marcos';"
            + "d.style.cssText='position:absolute;left:0;top:0;width:0;height:0;overflow:visible;pointer-events:none;z-index:2147483647';"
            + "document.documentElement.appendChild(d);}d.innerHTML=s;})(" + SvgDeTintaIPad.cadenaJS(svg) + ")"
        web.evaluateJavaScript(js, completionHandler: nil)
    }

    private func arrastrarMarco(_ fase: FasePuntero, _ p: CGPoint) {
        switch fase {
        case .pulsar: marcoEnCurso = (p, p)
        case .mover: marcoEnCurso?.1 = p
        case .soltar:
            if let (a, _) = marcoEnCurso {
                let r = RecorteCaptura.rectEntre(a, p)
                if r.width * zoom > 8, r.height * zoom > 8 { marcos.poner(r, parte: 0) }
            }
            marcoEnCurso = nil
        default: marcoEnCurso = nil
        }
        capa.setNeedsDisplay()
    }

    /// **Los marcos en grupo**: la pagina en PDF, recortada a cada uno.
    func imprimirMarcos() {
        guard let url, !marcos.lista.isEmpty else { return }
        let cajas = marcos.lista.map(\.rect)
        let ancho = web.scrollView.contentSize.width / zoom
        let titulo = url.deletingPathExtension().lastPathComponent
        paginaEnPdf { [weak self] datos in
            guard let self, let doc = PDFDocument(data: datos),
                  let pdf = RecortarPaginaWeb.pdf(cajas, de: doc, anchoCss: ancho) else {
                self?.aviso = "No se pudo hacer el PDF de la página."
                return
            }
            SalidaDocumentoIPad.imprimir(pdf, titulo: titulo, desde: self.web)
        }
    }

    // MARK: Marcadores

    /// Van por la fraccion de la pagina, en la lectura del reflujo (Mac).
    private func leerMarcadores() {
        guard let url, let nucleo else { return }
        modelo.marcas = nucleo.lecturaDeReflujo(documento: url.path).marcadores.map {
            MarcaDocumento(id: Int64(bitPattern: $0.id), x: 0.5, y: Double($0.fraccion), emoji: $0.emoji)
        }.sorted { $0.y < $1.y }
    }

    private func guardarMarcadores() {
        guard let url, let nucleo else { return }
        var l = nucleo.lecturaDeReflujo(documento: url.path)
        l.marcadores = modelo.marcas.map {
            MarcadorReflujo(id: UInt64(bitPattern: $0.id), fraccion: Float($0.y), emoji: $0.emoji)
        }
        try? nucleo.guardarLecturaDeReflujo(documento: url.path, lectura: l)
    }

    /// Lo que se puede bajar en la pagina.
    private var recorrido: CGFloat {
        let s = web.scrollView
        let hueco = s.adjustedContentInset
        return max(s.contentSize.height + hueco.top + hueco.bottom - s.bounds.height, 1)
    }

    /// Lo que se ha bajado (el contenido empieza bajo la barra).
    private var bajado: CGFloat { web.scrollView.contentOffset.y + web.scrollView.adjustedContentInset.top }
}

extension ControladorHtmlIPad: RielDeTinta {
    var conMarcadores: Bool { url != nil && nucleo != nil }

    func alternarAnotar() {
        elegir(modelo.anotando ? "leer" : ultimaHerramienta)
    }

    func elegir(_ h: String) {
        guard conLapiz else { return }
        if h != "leer" {
            modelo.poniendoMarca = false
            marcos.activo = false
        }
        if HerramientasDeTinta.dibuja(h) { ultimaHerramienta = h }
        if h == "leer" { tinta.terminar() }
        modelo.herramienta = h
        tinta.ensenar(h)
        if h == "leer" {
            guardarYa()
        } else if let ed = editor {
            aplicarHerramienta(ed)
        } else {
            abrirTinta(crear: true)
        }
        enviarALaPagina()
        actualizarGestos()
        ponerEscondido()
    }

    func deshacer() {
        guard let ed = editor, ed.deshacer() else { return }
        modelo.puedeDeshacer = ed.puedeDeshacer()
        tinta.modelo?.refrescarBarra()
        enviarALaPagina()
        programarGuardado()
    }

    func rehacer() {
        guard let ed = editor, ed.rehacer() else { return }
        modelo.puedeDeshacer = true
        tinta.modelo?.refrescarBarra()
        enviarALaPagina()
        programarGuardado()
    }

    /// El primer Pencil que se apoya en este iPad: desde ahi el dedo mueve.
    private func verLapiz() {
        guard DedoSinLapiz.llegoUnLapiz() else { return }
        modelo.conDedo = false
        actualizarGestos()
    }

    func alternarDedo() {
        modelo.conDedo.toggle()
        actualizarGestos()
    }

    func ponerMarca(_ emoji: String) {
        modelo.poniendoMarca = false
        let f = min(max(bajado / recorrido, 0), 1)
        let ahora = Int64(Date().timeIntervalSince1970 * 1000)
        modelo.marcas = (modelo.marcas + [MarcaDocumento(id: ahora, x: 0.5, y: Double(f), emoji: emoji)])
            .sorted { $0.y < $1.y }
        guardarMarcadores()
    }

    func ir(a m: MarcaDocumento) {
        let s = web.scrollView
        s.setContentOffset(CGPoint(x: s.contentOffset.x, y: CGFloat(m.y) * recorrido - s.adjustedContentInset.top), animated: true)
    }

    func nombrarMarca(_ m: MarcaDocumento, _ nombre: String) {
        guard let i = modelo.marcas.firstIndex(where: { $0.id == m.id }) else { return }
        modelo.marcas[i].emoji = NombreDeMarca.poner(nombre, a: m.emoji)
        guardarMarcadores()
    }

    func quitarMarca(_ m: MarcaDocumento) {
        modelo.marcas.removeAll { $0.id == m.id }
        guardarMarcadores()
    }

    func quitarMarcas() {
        modelo.marcas = []
        guardarMarcadores()
    }

    func rotulo(de m: MarcaDocumento) -> String { "\(Int((m.y * 100).rounded())) %" }

    func alternarMarcos() {
        if modelo.anotando { elegir("leer") }
        modelo.poniendoMarca = false
        marcos.activo.toggle()
        cambioDeMarcos()
        ponerEscondido()
    }

    func cambioDeMarcos() {
        marcoEnCurso = nil
        actualizarGestos()
        capa.setNeedsDisplay()
        enviarMarcos()
    }

    func irAMarco(_ i: Int) {
        guard marcos.lista.indices.contains(i) else { return }
        let r = marcos.lista[i].rect, s = web.scrollView
        let maxX = max(s.contentSize.width - s.bounds.width, 0)
        s.setContentOffset(CGPoint(x: min(max((r.minX - 20) * zoom, 0), maxX),
                                   y: min(max((r.minY - 20) * zoom, 0), recorrido) - s.adjustedContentInset.top), animated: true)
    }
}

/// La capa del trazo que se arrastra, encima de la pagina (no recibe toques).
final class CapaTintaWebIPad: UIView {
    weak var controlador: ControladorHtmlIPad?

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        isOpaque = false
        backgroundColor = .clear
        contentMode = .redraw
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        controlador?.pintar(en: ctx, vista: self, sucio: rect)
    }
}

private struct CapaTintaWebVista: UIViewRepresentable {
    let controlador: ControladorHtmlIPad
    func makeUIView(context: Context) -> CapaTintaWebIPad { controlador.capa }
    func updateUIView(_ v: CapaTintaWebIPad, context: Context) {}
}

/// **La tinta como SVG** en px CSS del documento (`SvgDeTinta` del Mac, sin
/// las fotos), para ponerla dentro de la pagina. Pura: se prueba sola.
enum SvgDeTintaIPad {
    /// Los marcos numerados (las cajas en px CSS del documento).
    static func marcos(_ l: [MarcoDoc]) -> String {
        var o = "<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1' style='position:absolute;left:0;top:0;overflow:visible'>"
        for (i, m) in l.enumerated() where m.caja.count == 4 {
            let r = m.rect, n = "\(i + 1)", ancho = 8 + 7 * n.count
            o += "<rect x='\(r.minX)' y='\(r.minY)' width='\(r.width)' height='\(r.height)' fill='none' stroke='#0078D4' stroke-width='1.4'/>"
                + "<rect x='\(r.minX)' y='\(r.minY)' width='\(ancho)' height='16' fill='#0078D4'/>"
                + "<text x='\(r.minX + 4)' y='\(r.minY + 12)' font-size='11' font-family='sans-serif' font-weight='600' fill='#FFFFFF'>\(n)</text>"
        }
        return o + "</svg>"
    }

    static func svg(_ l: LienzoLeido?) -> String {
        var o = "<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1' style='position:absolute;left:0;top:0;overflow:visible'>"
        for f in l?.figuras ?? [] {
            switch f {
            case let .relleno(p, c):
                o += "<path d='\(d(p))' fill='\(color(c))' fill-opacity='\(c.a)' fill-rule='evenodd'/>"
            case let .tinta(p, c):
                o += "<path d='\(d(p))' fill='\(color(c))' fill-opacity='\(c.a)'/>"
            case let .linea(p, c, grosor, estilo):
                let g = Double(grosor)
                let raya = estilo == 1 ? " stroke-dasharray='\(g * 4) \(g * 3)'"
                    : estilo == 2 ? " stroke-dasharray='0.01 \(g * 2.5)'"
                    : estilo == 3 ? " stroke-dasharray='\(g * 6) \(g * 2.5) 0.01 \(g * 2.5)'" : ""
                o += "<path d='\(d(p))' fill='none' stroke='\(color(c))' stroke-opacity='\(c.a)' stroke-width='\(g)'"
                    + " stroke-linecap='round' stroke-linejoin='round'\(raya)/>"
            case let .texto(t, origen, tam, _, familia, negrita, cursiva, c, angulo, _):
                o += "<text x='\(origen.x)' y='\(origen.y + tam)' font-size='\(tam)' font-family='\(xml(familia))' fill='\(color(c))'"
                    + (negrita ? " font-weight='bold'" : "") + (cursiva ? " font-style='italic'" : "")
                    + (angulo == 0 ? "" : " transform='rotate(\(angulo * 180 / .pi) \(origen.x) \(origen.y))'") + ">\(xml(t))</text>"
            case let .rotulo(t, origen, tam, familia, c, _, _, centro, angulo):
                o += "<text x='\(origen.x)' y='\(origen.y + tam)' font-size='\(tam)' font-family='\(xml(familia))' fill='\(color(c))'"
                    + " transform='rotate(\(angulo * 180 / .pi) \(centro.x) \(centro.y))'>\(xml(t))</text>"
            case let .imagen(id, caja, opacidad, angulo, _, _):
                // El grafito es un mapa de casillas: va como imagen.
                guard let img = GrafitosPintados.imagen(id), let png = UIImage(cgImage: img).pngData() else { continue }
                o += "<image x='\(caja.minX)' y='\(caja.minY)' width='\(caja.width)' height='\(caja.height)' opacity='\(opacidad)'"
                    + " preserveAspectRatio='none' transform='rotate(\(angulo * 180 / .pi) \(caja.midX) \(caja.midY))'"
                    + " href='data:image/png;base64,\(png.base64EncodedString())'/>"
            case .velo:
                continue
            }
        }
        return o + "</svg>"
    }

    /// El trazado de un `CGPath` como `d` de SVG.
    static func d(_ p: CGPath) -> String {
        var s = ""
        func n(_ v: CGFloat) -> String { String(format: "%.2f", Double(v)) }
        p.applyWithBlock { e in
            let q = e.pointee.points
            switch e.pointee.type {
            case .moveToPoint: s += "M\(n(q[0].x)) \(n(q[0].y))"
            case .addLineToPoint: s += "L\(n(q[0].x)) \(n(q[0].y))"
            case .addQuadCurveToPoint: s += "Q\(n(q[0].x)) \(n(q[0].y)) \(n(q[1].x)) \(n(q[1].y))"
            case .addCurveToPoint:
                s += "C\(n(q[0].x)) \(n(q[0].y)) \(n(q[1].x)) \(n(q[1].y)) \(n(q[2].x)) \(n(q[2].y))"
            case .closeSubpath: s += "Z"
            @unknown default: break
            }
        }
        return s
    }

    static func color(_ c: ColorLienzo) -> String {
        func h(_ v: CGFloat) -> String { String(format: "%02X", Int((min(max(v, 0), 1) * 255).rounded())) }
        return "#" + h(c.r) + h(c.g) + h(c.b)
    }

    static func xml(_ t: String) -> String {
        t.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "'", with: "&apos;")
    }

    /// Una cadena de JavaScript con el texto dentro, sin romperse.
    static func cadenaJS(_ t: String) -> String {
        let datos = (try? JSONSerialization.data(withJSONObject: [t])) ?? Data("[\"\"]".utf8)
        let s = String(decoding: datos, as: UTF8.self)
        return String(s.dropFirst().dropLast())
    }
}

/// **La pagina web recortada a sus marcos**: `createPDF` la da entera, en
/// una hoja muy larga (o en varias de 14 400 puntos, el tope de un PDF).
enum RecortarPaginaWeb {
    static func pdf(_ cajas: [CGRect], de doc: PDFDocument, anchoCss: CGFloat) -> Data? {
        guard let primera = doc.page(at: 0), anchoCss > 0 else { return nil }
        let k = primera.bounds(for: .mediaBox).width / anchoCss
        let datos = NSMutableData()
        guard let consumidor = CGDataConsumer(data: datos as CFMutableData),
              let ctx = CGContext(consumer: consumidor, mediaBox: nil, nil) else { return nil }
        var hechas = 0
        for c in cajas where c.width > 1 && c.height > 1 {
            let r = CGRect(x: c.minX * k, y: c.minY * k, width: c.width * k, height: c.height * k)
            var papel = CGRect(origin: .zero, size: r.size)
            ctx.beginPage(mediaBox: &papel)
            var arriba: CGFloat = 0
            for i in 0..<doc.pageCount {
                guard let p = doc.page(at: i) else { continue }
                let b = p.bounds(for: .mediaBox)
                if r.maxY > arriba, r.minY < arriba + b.height {
                    ctx.saveGState()
                    ctx.clip(to: papel)
                    // Del papel (Y arriba) a la hoja: su borde de abajo cae
                    // en `r.maxY - arriba` contado desde lo alto de la hoja.
                    ctx.translateBy(x: -r.minX, y: r.maxY - arriba - b.height)
                    p.draw(with: .mediaBox, to: ctx)
                    ctx.restoreGState()
                }
                arriba += b.height
            }
            ctx.endPage()
            hechas += 1
        }
        ctx.closePDF()
        return hechas > 0 ? datos as Data : nil
    }
}

private struct WebHtmlIPad: UIViewRepresentable {
    let controlador: ControladorHtmlIPad
    let noche: Bool
    let negro: Bool
    /// Lo que tapan la barra y el reloj, y la barra de casa.
    let arriba: CGFloat
    let abajo: CGFloat
    /// De borde a borde, y lo que tapa nuestra barra encima del reloj.
    let aPantalla: Bool
    let barra: CGFloat

    func makeCoordinator() -> Delegado { Delegado(controlador: controlador, noche: noche, negro: negro) }

    func makeUIView(context: Context) -> WKWebView {
        controlador.web.navigationDelegate = context.coordinator
        return controlador.web
    }

    func updateUIView(_ v: WKWebView, context: Context) {
        v.scrollView.ponerHueco(arriba: aPantalla ? 0 : arriba, abajo: aPantalla ? 0 : abajo)
        controlador.web.barra = aPantalla ? barra : 0
        if context.coordinator.noche != noche || context.coordinator.negro != negro {
            context.coordinator.negro = negro
            context.coordinator.noche = noche
            controlador.ponerNoche(noche)
        }
    }

    @MainActor
    final class Delegado: NSObject, WKNavigationDelegate {
        weak var controlador: ControladorHtmlIPad?
        var noche: Bool
        var negro: Bool

        init(controlador: ControladorHtmlIPad, noche: Bool, negro: Bool) {
            self.negro = negro
            self.controlador = controlador
            self.noche = noche
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            controlador?.ponerNoche(noche)
            controlador?.alCargar()
        }

        /// Los enlaces de fuera se abren en Safari; los del propio fichero, aqui.
        func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
                     decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy) -> Void) {
            if let u = navigationAction.request.url, !u.isFileURL, navigationAction.navigationType == .linkActivated {
                UIApplication.shared.open(u, options: [:], completionHandler: nil)
                decisionHandler(.cancel)
                return
            }
            decisionHandler(.allow)
        }
    }
}

/// La pagina, que cuenta nuestra barra como parte de lo que tapa el telefono:
/// las que ocupan la pantalla ponen lo suyo dentro de ese borde.
final class PaginaHtml: WKWebView {
    var barra: CGFloat = 0 {
        didSet {
            guard barra != oldValue else { return }
            safeAreaInsetsDidChange()
            setNeedsLayout()
        }
    }

    override var safeAreaInsets: UIEdgeInsets {
        var s = super.safeAreaInsets
        s.top += barra
        return s
    }
}

struct VisorHtmlIPad: View {
    let url: URL
    let titulo: String
    /// Sin nucleo no hay tinta (no se sabe donde guardarla).
    var nucleo: Nucleo?
    /// El fichero del que sale la pagina (un cronograma): su icono y su clase.
    var original: URL?
    @StateObject private var c = ControladorHtmlIPad()

    var body: some View {
        CuerpoHtmlIPad(url: url, titulo: titulo, nucleo: nucleo, original: original, c: c, quietud: c.quietud)
    }
}

private struct CuerpoHtmlIPad: View {
    let url: URL
    let titulo: String
    let nucleo: Nucleo?
    let original: URL?
    @ObservedObject var c: ControladorHtmlIPad
    @ObservedObject var quietud: QuietudDelVisor
    @ObservedObject private var noche = ModoNoche.compartido
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        ZStack(alignment: .top) {
            Color(uiColor: noche.activo ? TonoDelVisor.oscuro : .white).ignoresSafeArea()
            // De borde a borde: la barra y el reloj van encima.
            GeometryReader { geo in
                WebHtmlIPad(controlador: c, noche: noche.activo, negro: noche.negro,
                            // A pantalla completa, sin guardar sitio a la barra.
                            arriba: (quietud.limpio ? 0 : AltoPastillaLector.bajo(clase))
                                + MargenDelReloj.arriba(geo.safeAreaInsets.top, ancho: geo.size.width),
                            abajo: geo.safeAreaInsets.bottom,
                            aPantalla: c.aPantalla, barra: quietud.limpio ? 0 : AltoPastillaLector.bajo(clase))
                    .overlay { CapaTintaWebVista(controlador: c).allowsHitTesting(false) }
                    .ignoresSafeArea(edges: .vertical)
            }
            BarraVisorIPad(tipo: original == nil ? "HTML" : "Obra", icono: "globe", titulo: titulo,
                           archivo: (original ?? url).lastPathComponent) {
                if c.esCronograma { MenuDelCronograma(c: c) }
                Button { c.buscar() } label: { IconoDeBarra("magnifyingglass") }
                    .help("Buscar")
                    .accessibilityLabel("Buscar")
                Menu { exportar } label: { IconoDeBarra("square.and.arrow.up") }
                    .help("Exportar")
                    .accessibilityLabel("Compartir")
            } mas: {
                Button { quietud.limpiar() } label: {
                    Label("Pantalla completa", systemImage: "arrow.up.left.and.arrow.down.right")
                }
                Button { c.web.reload() } label: { Label("Volver a cargar", systemImage: "arrow.clockwise") }
            }
            .conBuscador(c.buscador)
            .onReceive(c.buscador.$abierto) { quietud.buscando = $0 }
            .background {
                Button("") { c.buscar() }.keyboardShortcut("f", modifiers: .command)
                    .opacity(0).accessibilityHidden(true)
            }
            .seVaAlMoverse(quietud.moviendo)
            VStack {
                Spacer()
                FichasDeMarcosHoja(c: c, marcos: c.marcos)
                TiraDeMarcaDeHoja(tinta: c, modelo: c.modelo)
            }
            .modifier(SobreLasTintas(modelo: c.modelo))
            .seVaAlMoverse(quietud.moviendo)
            // Las que ocupan la pantalla traen sus herramientas, y lo pintado
            // encima no seguiria a lo que ellas mueven.
            if !c.aPantalla {
                RielHojaIPad(c: c, modelo: c.modelo, marcos: c.marcos)
                    .rielCentrado(margen: AltoPastillaLector.bajo(clase) + 8)
                    .seVaAlMoverse(quietud.moviendo)
            }
            TintasDeHoja(c: c, modelo: c.modelo, arriba: AltoPastillaLector.bajo(clase))
                .seVaAlMoverse(quietud.moviendo)
            if let aviso = c.aviso {
                Text(aviso)
                    .font(.callout)
                    .padding(.horizontal, 14).padding(.vertical, 8)
                    .cristal(Capsule())
                    .padding(.top, AltoPastillaLector.bajo(clase) + 12)
                    .onTapGesture { c.aviso = nil }
            }
        }
        .onAppear {
            c.nucleo = nucleo
            c.generada = original != nil
            c.cargar(url)
        }
        .onDisappear { c.guardarYa() }
        .onReceive(NotificationCenter.default.publisher(for: .pindeskVisorSeEsconde)) { _ in c.guardarYa() }
        .overlay { ConLaTintaQuieta(modelo: c.modelo, marcos: c.marcos) { quieta in
            BotonDeLimpio(quietud: quietud, puede: quieta, opciones: [
                OpcionRapida(icono: "magnifyingglass", nombre: "Buscar") { c.buscar() },
                OpcionRapida(icono: "arrow.up.to.line", nombre: "Arriba") {
                    let s = c.web.scrollView
                    s.setContentOffset(CGPoint(x: s.contentOffset.x, y: -s.adjustedContentInset.top), animated: true)
                },
                .noche,
            ])
        } }
        .pantallaCompleta(quietud.moviendo)
        .alBuscar(c.buscador, quieto: true)
    }

    /// Exportar en PDF con lo anotado, imprimir y compartir el original.
    @ViewBuilder private var exportar: some View {
        Button { c.exportar(imprimir: false) } label: {
            Label("Exportar en PDF con lo anotado…", systemImage: "doc.richtext")
        }
        Button { c.exportar(imprimir: true) } label: { Label("Imprimir…", systemImage: "printer") }
        ShareLink(item: url) { Label("Compartir el original…", systemImage: "square.and.arrow.up") }
    }
}

/// Recibe los mensajes del guion de marcar sin retener al controlador (un
/// `WKUserContentController` retiene a quien atiende).
private final class MensajeroMarcasHtml: NSObject, WKScriptMessageHandler {
    weak var controlador: ControladorHtmlIPad?

    func userContentController(_ userContentController: WKUserContentController,
                               didReceive message: WKScriptMessage) {
        if message.name == "pindeskGuardar", let d = message.body as? [String: Any], let html = d["html"] as? String {
            let pedido = (d["pedido"] as? Bool) ?? false
            MainActor.assumeIsolated { controlador?.atenderGuardar(html, pedido: pedido) }
            return
        }
        guard message.name == "pixpinMarcas", let texto = message.body as? String else { return }
        MainActor.assumeIsolated { controlador?.atenderMarcas(texto) }
    }
}
