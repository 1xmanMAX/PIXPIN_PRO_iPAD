// **El editor de notas de Windows en el iPhone/iPad** (Mac b349d42,
// `notas_md/lector_web.rs` de Windows): la misma pagina que en Windows y el
// Mac (CodeMirror con el Markdown vivo, el menu `/`, tablas, formulas,
// casillas, fotos bajo su renglon, comentarios al margen y **las marcas de
// texto leyendo**) dentro de un `WKWebView`. La pagina y lo que hay que hacer
// con cada mensaje suyo son de Rust (`SesionNota`); aqui solo lo del iPad:
// la barra del visor, elegir fotos, guardar como, compartir y el esquema
// `pixpin-nota://` de las fotos.
//
// Guardar: la pagina pide guardar a los 0,8 s de dejar de escribir; Rust
// escribe en el cuaderno en una cola aparte, en orden. Lo que llega de otro
// aparato se mira cada 2 s. Al cerrar, la pagina guarda lo ultimo antes.
// Si la nota no se puede abrir aqui, o se pide «el editor anterior», va el
// editor nativo (`EditorNotaIPad`).

import Combine
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers
import WebKit

/// Las fotos, audios y videos que pide la pagina (`pixpin-nota://nota/
/// archivo?r=…`), leidos fuera del hilo principal.
final class EsquemaNotaIPad: NSObject, WKURLSchemeHandler {
    let sesion: SesionNota
    private var parados = Set<ObjectIdentifier>()
    private let cola = DispatchQueue(label: "pinDesk.nota.fotos", qos: .userInitiated, attributes: .concurrent)

    init(sesion: SesionNota) {
        self.sesion = sesion
    }

    func webView(_ webView: WKWebView, start tarea: WKURLSchemeTask) {
        let id = ObjectIdentifier(tarea)
        let url = tarea.request.url
        let sesion = self.sesion
        cola.async { [weak self] in
            let r = url.flatMap { sesion.servir(peticion: $0.absoluteString) }
            DispatchQueue.main.async {
                guard let self, !self.parados.contains(id) else { return }
                guard let r, let url else {
                    tarea.didFailWithError(URLError(.fileDoesNotExist))
                    return
                }
                let resp = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: [
                    "Content-Type": r.tipo,
                    "Content-Length": "\(r.datos.count)",
                    "Cache-Control": "no-store",
                ])
                tarea.didReceive(resp ?? URLResponse(url: url, mimeType: r.tipo,
                                                     expectedContentLength: r.datos.count, textEncodingName: nil))
                tarea.didReceive(r.datos)
                tarea.didFinish()
            }
        }
    }

    func webView(_ webView: WKWebView, stop tarea: WKURLSchemeTask) {
        parados.insert(ObjectIdentifier(tarea))
    }
}

/// Los mensajes de la pagina, sin que la vista retenga al controlador.
private final class PuenteNotaIPad: NSObject, WKScriptMessageHandler {
    weak var destino: ControladorNotaWebIPad?

    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        guard let texto = m.body as? String else { return }
        MainActor.assumeIsolated { destino?.recibir(texto) }
    }
}

/// **Una nota abierta en el editor web.**
@MainActor
final class ControladorNotaWebIPad: NSObject, ObservableObject, WKNavigationDelegate, WKUIDelegate {
    let sesion: SesionNota
    let chat: String?
    let mensaje: MensajeChat?
    let almacen: Almacen?
    let web: WKWebView
    private let puente = PuenteNotaIPad()
    private let esquema: EsquemaNotaIPad
    private let cola = DispatchQueue(label: "pinDesk.nota.web", qos: .userInitiated)
    private var mirar: Timer?
    @Published var titulo: String
    /// Viendo la nota sin escribir (el «ojo»), y los comentarios abiertos.
    @Published var leyendo = false
    @Published var comentarios = false
    /// Pidio el editor de antes (o la pagina pidio cerrar).
    @Published var anterior = false
    @Published var cerrar = false
    /// Elegir fotos o ficheros para la nota.
    @Published var eligiendo: Bool?
    private var cerrando = false
    /// Si la nota se esta moviendo (entonces, a pantalla completa).
    let quietud = QuietudDelVisor()
    private let dedos = DedosQueMueven()
    private var hueco: CGFloat = 0
    var empezarEscribiendo = false
    /// «En línea / Sin conexión» (Windows 4fdfb7e1) si la nota es de un chat
    /// de la nube: lo suyo (`anot-<codigo>…`: comentarios, marcas de texto)
    /// se retiene.
    let enLinea: EnLineaDelVisor

    init(sesion: SesionNota, chat: String?, mensaje: MensajeChat?, almacen: Almacen?, nucleo: Nucleo?) {
        self.sesion = sesion
        self.chat = chat
        self.mensaje = mensaje
        self.almacen = almacen
        titulo = sesion.titulo()
        let s = sesion
        enLinea = EnLineaDelVisor(nucleo: nucleo ?? almacen?.nucleo, sitio: { s.sitioNube() })
        esquema = EsquemaNotaIPad(sesion: sesion)
        let config = WKWebViewConfiguration()
        config.setURLSchemeHandler(esquema, forURLScheme: "pixpin-nota")
        config.userContentController.add(puente, name: "pixpin")
        config.userContentController.addUserScript(WKUserScript(source: Self.aPantallaCompleta,
                                                                injectionTime: .atDocumentEnd, forMainFrameOnly: true))
        config.userContentController.addUserScript(WKUserScript(source: Self.negroPuro(NegroPuro.activo),
                                                                injectionTime: .atDocumentEnd, forMainFrameOnly: true))
        web = WKWebView(frame: .zero, configuration: config)
        web.isOpaque = false
        web.backgroundColor = TonoDelVisor.papel
        web.scrollView.keyboardDismissMode = .onDrag
        web.scrollView.contentInsetAdjustmentBehavior = .never
        super.init()
        prepararElBuscador()
        dedos.poner(en: web, quietud)
        quietud.alCambiar = { [weak self] m in
            self?.web.evaluateJavaScript("document.body.classList.toggle('moviendo',\(m))", completionHandler: nil)
        }
        vigiaDelNegro = ModoNoche.compartido.$negro.dropFirst().sink { [weak self] negro in
            self?.web.evaluateJavaScript(Self.negroPuro(negro), completionHandler: nil)
        }
        puente.destino = self
        web.navigationDelegate = self
        web.uiDelegate = self
        web.loadHTMLString(notaPagina(), baseURL: URL(string: "pixpin-nota://nota/"))
        mirar = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.mirarFuera() }
        }
    }

    // MARK: La pagina

    private var vigiaDelNegro: AnyCancellable?

    /// El papel de noche de la nota, apagado del todo (`NegroPuro`).
    private static func negroPuro(_ si: Bool) -> String {
        """
        (()=>{let s=document.getElementById('pixpin-negro');if(!s){s=document.createElement('style');s.id='pixpin-negro';document.head.appendChild(s)}
        s.textContent=\(si)?'@media (prefers-color-scheme:dark){:root{--papel:#000!important;--cabecera:#000!important}}':'';})();
        """
    }

    /// Un mensaje de la pagina: Rust decide (en su cola, en orden: guardar es
    /// bloqueante) y aqui se hace lo que diga.
    func recibir(_ texto: String) {
        let sesion = self.sesion
        cola.async { [weak self] in
            let ordenes = sesion.recibir(mensaje: texto)
            guard !ordenes.isEmpty else { return }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.hacer(ordenes) }
            }
        }
    }

    /// **La nota, al ancho de la pantalla y de borde a borde**: el papel empieza debajo de la barra
    /// del visor y de las herramientas, que se van al moverla. Con las
    /// flechas, el cursor no se queda detras de ellas.
    private static let aPantallaCompleta = #"""
    (()=>{const m=document.createElement('meta');m.name='viewport';m.content='width=device-width,initial-scale=1,maximum-scale=1';document.head.appendChild(m);
    const e=document.createElement('style');e.textContent=`
    @media (max-width:700px){body.con-comentarios .papel .cm-content{margin:0 auto}.pp-panel-com{width:min(300px,84vw);right:8px}.caja-enlace{max-width:92vw}}
    body.en-pin .herramientas{top:var(--hueco,0px);transition:opacity .2s}
    body.en-pin.moviendo .herramientas{opacity:0;pointer-events:none}
    body.en-pin .papel,body.en-pin.leyendo .papel{top:0}
    body.en-pin .papel .cm-content{padding-top:calc(var(--hueco,0px) + 56px)}
    body.en-pin.leyendo .papel .cm-content{padding-top:calc(var(--hueco,0px) + 18px)}
    body.en-pin .papel .cm-panels-top{padding-top:calc(var(--hueco,0px) + 38px)}
    body.en-pin.leyendo .papel .cm-panels-top{padding-top:var(--hueco,0px)}
    body.en-pin .pp-com-arriba{top:calc(var(--hueco,0px) + 44px)}
    body.en-pin .pp-com-nada{top:calc(var(--hueco,0px) + 68px)}
    body.en-pin.titulo-a-la-vista .cabecera{top:var(--hueco,0px)}`;
    document.head.appendChild(e);
    document.addEventListener('keyup',()=>{const c=document.querySelector('.papel .cm-cursor-primary'),s=document.querySelector('.papel .cm-scroller');
    if(!c||!s||document.body.classList.contains('leyendo'))return;
    const h=(parseFloat(document.documentElement.style.getPropertyValue('--hueco'))||0)+46,y=c.getBoundingClientRect().top;
    if(y<h)s.scrollTop-=h-y})})()
    """#

    /// Lo que tapa arriba la barra del visor (con el reloj).
    func ponerHueco(_ h: CGFloat) {
        guard h != hueco else { return }
        hueco = h
        decirElHueco()
    }

    private func decirElHueco() {
        web.evaluateJavaScript("document.documentElement.style.setProperty('--hueco','\(Int(hueco))px')",
                               completionHandler: nil)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        decirElHueco()
    }

    /// Manda un JSON a la pagina (`window.__pixpin`).
    func mandar(_ json: String) {
        web.evaluateJavaScript("window.__pixpin(\(json))", completionHandler: nil)
    }

    /// Una orden de la barra para la pagina (`leer`, `editar`, `deshacer`,
    /// `rehacer`, `buscar`, `comentarios`, `compartir`, `mas`, `titulo`).
    func orden(_ que: String) {
        mandar(#"{"tipo":"orden","que":"\#(que)"}"#)
    }

    /// **Buscar en la barra del nombre.** Busca el de la nota (su editor solo
    /// tiene a mano lo que se ve), con su barra escondida.
    let buscador = BuscarEnElVisor()

    func prepararElBuscador() {
        buscador.invitacion = "Buscar en la nota"
        buscador.alAbrir = { [weak self] in
            self?.quietud.buscando = true
            self?.enElBuscador("")
            self?.orden("buscar")
        }
        buscador.alBuscar = { [weak self] q in
            self?.enElBuscador("if(i){i.value=q;i.dispatchEvent(new Event('input'));}", ["q": q])
        }
        buscador.alMover = { [weak self] p in
            self?.enElBuscador("if(i)i.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',shiftKey:p<0,bubbles:true,cancelable:true}));", ["p": p])
        }
        buscador.alCerrar = { [weak self] in
            self?.quietud.buscando = false
            self?.enElBuscador("var x=document.querySelector('.pp-buscador-cerrar');if(x)x.click();if(document.activeElement)document.activeElement.blur();")
        }
    }

    private func enElBuscador(_ que: String, _ args: [String: Any] = [:]) {
        let guion = """
        if(!document.getElementById('pindesk-sin-barra')){var s=document.createElement('style');s.id='pindesk-sin-barra';
          s.textContent='.cm-panels:has(.pp-buscador){position:fixed!important;top:-300px!important;opacity:0!important}';document.head.appendChild(s);}
        var i=document.querySelector('.pp-buscador-texto');
        \(que)
        var c=document.querySelector('.pp-buscador-cuenta');return c?c.textContent:'';
        """
        web.callAsyncJavaScript(guion, arguments: args, in: nil, in: .page) { [weak self] r in
            guard let self, !self.buscador.texto.isEmpty, case let .success(v) = r,
                  let partes = (v as? String)?.split(separator: "/"), partes.count == 2, let n = Int(partes[1]) else { return }
            self.buscador.decir(n, Int(partes[0]) ?? 0)
        }
    }

    private func hacer(_ ordenes: [OrdenNota]) {
        for o in ordenes {
            switch o {
            case let .mandar(json):
                mandar(json)
            case let .guardada(m):
                if let m, let chat { almacen?.sustituir(m, en: chat) }
            case let .elegir(imagenes):
                eligiendo = imagenes
            case let .guardarComo(nombre, ext, datos):
                prepararGuardarComo(nombre: nombre, extension: ext, datos: datos)
            case .ventana:
                // Arrastrar, minimizar o pantalla completa: cosas de ventana
                // que el iPhone/iPad no tiene.
                break
            case let .titulo(texto):
                let t = texto.trimmingCharacters(in: .whitespacesAndNewlines)
                titulo = t.isEmpty ? sesion.titulo() : t
            case let .estadoBarra(leyendo, comentarios):
                self.leyendo = leyendo
                self.comentarios = comentarios
                // Viene de «Escribir» en el lector: a escribir directamente.
                if empezarEscribiendo {
                    empezarEscribiendo = false
                    if leyendo { orden("editar") }
                }
            case let .abrirEnlace(url):
                if let u = URL(string: url) { UIApplication.shared.open(u) }
            case let .abrirFichero(ruta):
                abrir(fichero: URL(fileURLWithPath: ruta))
            case let .abrirMensaje(chat, codigo):
                Navegacion.compartida.cerrarVisor()
                Navegacion.compartida.irAlChat(chat, mensaje: codigo)
            case let .compartir(titulo, texto):
                compartir(titulo: titulo, texto: texto)
            case .cerrar:
                terminar()
                cerrar = true
            case .editorAnterior:
                terminar()
                anterior = true
            }
        }
    }

    /// **Leer la nota en voz alta** (la voz de la app); otra vez, pausa o
    /// sigue.
    func escuchar() {
        let voz = LeerEnVoz.compartida
        guard let ruta = sesion.fichero() else { return }
        if voz.suena(ruta) { return voz.alternar() }
        guard let texto = try? String(contentsOfFile: ruta, encoding: .utf8) else { return }
        _ = VozDeLaNotaIPad.escuchar(texto: texto, desde: 0, clave: ruta, titulo: sesion.titulo(), vista: nil)
    }

    private func mirarFuera() {
        let sesion = self.sesion
        cola.async { [weak self] in
            guard let json = sesion.mirarFuera() else { return }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.mandar(json) }
            }
        }
    }

    // MARK: Lo del iPad

    /// Lo elegido (fotos o ficheros) entra en la nota.
    func adjuntar(_ urls: [URL]) {
        // Copias propias: lo que da el sistema caduca al volver.
        let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-nota", isDirectory: true)
        try? FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
        var rutas: [String] = []
        for u in urls {
            let dentro = u.startAccessingSecurityScopedResource()
            defer { if dentro { u.stopAccessingSecurityScopedResource() } }
            let destino = carpeta.appendingPathComponent(UUID().uuidString + "-" + u.lastPathComponent)
            if (try? FileManager.default.copyItem(at: u, to: destino)) != nil { rutas.append(destino.path) }
        }
        guard !rutas.isEmpty else { return }
        let sesion = self.sesion
        cola.async { [weak self] in
            guard let json = sesion.adjuntarFicheros(rutas: rutas) else { return }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.mandar(json) }
            }
        }
    }

    private func prepararGuardarComo(nombre: String, extension ext: String, datos: Data) {
        let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-nota-salida", isDirectory: true)
        try? FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
        let url = carpeta.appendingPathComponent(nombre + "." + ext)
        guard (try? datos.write(to: url, options: .atomic)) != nil else { return }
        // «Guardar en Archivos» y lo demas: la hoja del sistema.
        let hoja = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        hoja.popoverPresentationController?.sourceView = web
        hoja.popoverPresentationController?.sourceRect = CGRect(x: web.bounds.midX, y: 60, width: 1, height: 1)
        CuadrosIPad.arriba()?.present(hoja, animated: true)
    }

    /// Una foto de la nota se ve como pin (como en Windows); lo demas, en su
    /// visor.
    private func abrir(fichero url: URL) {
        let foto = UTType(filenameExtension: url.pathExtension)?.conforms(to: .image) ?? false
        if foto, GestorPinesIPad.compartido.pinear(url: url) { return }
        Navegacion.compartida.abrir(.vistaRapida(url: url))
    }

    /// Compartir la nota: la hoja comun con sus paginas y el `.md`.
    private func compartir(titulo: String, texto: String) {
        let limpio = titulo.components(separatedBy: CharacterSet(charactersIn: "/:\\?%*|\"<>")).joined(separator: "_")
        let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-notas", isDirectory: true)
        try? FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
        let nombre = limpio.isEmpty ? "Nota" : limpio
        let url = carpeta.appendingPathComponent(nombre + ".md")
        guard (try? texto.write(to: url, atomically: true, encoding: .utf8)) != nil else { return }
        web.createPDF { r in
            let p = PrepararCompartir.deVisor(titulo: nombre, original: url, pdf: try? r.get())
            // Y como Word, como una nota del chat (`word::es_nota` de Windows).
            if !texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                p.extras.append(PrepararCompartir.word(titulo: nombre, markdown: texto, nombre: p.base))
            }
            HojaCompartir.abrir(.preparado(p), almacen: nil)
        }
    }

    // MARK: Cerrar

    /// Al irse la vista: la pagina guarda lo ultimo («cerrando»); si no
    /// contesta en 3 s, se suelta igual (lo ultimo se guardo hace como mucho
    /// 0,8 s). Despues, si estaba sin conexion, se pregunta.
    func alDesaparecer() {
        guard !cerrando else { return }
        cerrando = true
        mandar(#"{"tipo":"cerrando"}"#)
        let enLinea = self.enLinea
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [self] in
            MainActor.assumeIsolated {
                terminar()
                cola.async {
                    DispatchQueue.main.async { MainActor.assumeIsolated { enLinea.alCerrar() } }
                }
            }
        }
    }

    private func terminar() {
        mirar?.invalidate()
        mirar = nil
        web.configuration.userContentController.removeScriptMessageHandler(forName: "pixpin")
    }

    // MARK: Delegados

    func webView(_ webView: WKWebView, decidePolicyFor accion: WKNavigationAction,
                 decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy) -> Void) {
        // Solo la propia pagina; un enlace que se escape va al navegador.
        if accion.navigationType == .linkActivated, let url = accion.request.url {
            let s = url.scheme?.lowercased() ?? ""
            if ["http", "https", "mailto"].contains(s) { UIApplication.shared.open(url) }
            decisionHandler(.cancel)
            return
        }
        decisionHandler(.allow)
    }

    func webView(_ webView: WKWebView, createWebViewWith c: WKWebViewConfiguration,
                 for accion: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        if let url = accion.request.url, ["http", "https", "mailto"].contains(url.scheme?.lowercased() ?? "") {
            UIApplication.shared.open(url, options: [:], completionHandler: nil)
        }
        return nil
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        // Se cayo la pagina: se vuelve a cargar con lo guardado.
        webView.loadHTMLString(notaPagina(), baseURL: URL(string: "pixpin-nota://nota/"))
    }
}

private struct WebNotaIPad: UIViewRepresentable {
    let web: WKWebView
    func makeUIView(context: Context) -> WKWebView { web }
    func updateUIView(_ uiView: WKWebView, context: Context) {}
}

/// **La nota en el editor de Windows**, con la barra de los visores del
/// iPhone/iPad: leyendo, el lapiz; escribiendo, el ojo; escuchar,
/// comentarios, compartir y «⋯» (los de `notas_md::lector_web::botones`).
struct EditorNotaWebIPad: View {
    @StateObject private var c: ControladorNotaWebIPad
    @ObservedObject private var voz = LeerEnVoz.compartida
    @EnvironmentObject private var nav: Navegacion
    @Environment(\.horizontalSizeClass) private var clase

    /// El boton de la nube lo pone aqui la nota del chat; un `.md` suelto
    /// ya lo lleva por su visor de documentos.
    var conNube = true
    /// Volver a leer (un `.md` suelto: al lector de todos los documentos).
    var alLeer: (() -> Void)?

    init(controlador: ControladorNotaWebIPad, conNube: Bool = true, alLeer: (() -> Void)? = nil) {
        _c = StateObject(wrappedValue: controlador)
        self.conNube = conNube
        self.alLeer = alLeer
    }

    var body: some View {
        ZStack(alignment: .top) {
            GeometryReader { geo in
                let arriba = AltoPastillaLector.bajo(clase)
                    + MargenDelReloj.arriba(geo.safeAreaInsets.top, ancho: geo.size.width)
                WebNotaIPad(web: c.web)
                    .ignoresSafeArea(.container, edges: [.top, .bottom])
                    .onChange(of: arriba, initial: true) { _, h in c.ponerHueco(h) }
            }
            BarraVisorIPad(tipo: "Nota", icono: "doc.richtext", titulo: c.titulo, archivo: "nota.md",
                           alRenombrar: { c.orden("titulo") }) {
                Button {
                    if let alLeer, !c.leyendo { alLeer() } else { c.orden(c.leyendo ? "editar" : "leer") }
                } label: {
                    IconoDeBarra(c.leyendo ? "pencil" : "book")
                }
                .accessibilityLabel(c.leyendo ? "Escribir" : "Leer")
                Button { c.escuchar() } label: { IconoDeBarra("speaker.wave.2", puesto: voz.vivo) }
                    .accessibilityLabel("Leer en voz alta")
                Button { c.orden("comentarios") } label: { IconoDeBarra("text.bubble", puesto: c.comentarios) }
                    .accessibilityLabel("Comentarios")
                Button { c.orden("compartir") } label: { IconoDeBarra("square.and.arrow.up") }
                    .accessibilityLabel("Compartir")
            } mas: {
                Button { c.buscador.abrir() } label: { Label("Buscar", systemImage: "magnifyingglass") }
                Button { c.orden("deshacer") } label: { Label("Deshacer", systemImage: "arrow.uturn.backward") }
                Button { c.orden("rehacer") } label: { Label("Rehacer", systemImage: "arrow.uturn.forward") }
                Button { c.orden("mas") } label: { Label("Más de la nota", systemImage: "ellipsis.circle") }
            }
            .conBuscador(c.buscador)
            .modifier(SeVaCon(quietud: c.quietud, conElReloj: true))
        }
        .frame(minHeight: 0, maxHeight: .infinity, alignment: .top)
        .background(Color(uiColor: TonoDelVisor.papel).ignoresSafeArea())
        .alBuscar(c.buscador)
        .overlay(alignment: .topLeading) {
            if conNube { BotonDeLaNube(modelo: c.enLinea).modifier(SeVaCon(quietud: c.quietud)) }
        }
        .onDisappear { c.alDesaparecer() }
        .onChange(of: c.cerrar) { _, si in if si { nav.cerrarVisor() } }
        .fileImporter(isPresented: Binding(get: { c.eligiendo != nil }, set: { if !$0 { c.eligiendo = nil } }),
                      allowedContentTypes: c.eligiendo == true ? [.image] : [.item],
                      allowsMultipleSelection: true) { r in
            if case let .success(urls) = r { c.adjuntar(urls) }
        }
    }
}

/// **La nota del chat**: en el editor de Windows; si no se puede abrir aqui,
/// o se pide «el editor anterior», el nativo (`EditorNotaIPad`).
struct NotaDelChatIPad: View {
    let almacen: Almacen
    let chat: String
    let mensaje: MensajeChat
    @State private var controlador: ControladorNotaWebIPad?
    @State private var nativo = false

    var body: some View {
        Group {
            if nativo {
                EditorNotaIPad(almacen: almacen, chat: chat, mensaje: mensaje)
            } else if let controlador {
                EditorNotaWebIPad(controlador: controlador)
                    .onReceive(controlador.$anterior) { if $0 { nativo = true } }
            } else {
                Color(uiColor: TonoDelVisor.papel).onAppear(perform: abrir)
            }
        }
    }

    private func abrir() {
        let destino = DestinoNota.mensaje(chat: chat, mensaje: mensaje.id)
        guard let sesion = try? almacen.nucleo.abrirNota(destino: destino, ingles: Lengua.catalogo.etiqueta().hasPrefix("en")) else {
            nativo = true
            return
        }
        controlador = ControladorNotaWebIPad(sesion: sesion, chat: chat, mensaje: mensaje,
                                             almacen: almacen, nucleo: almacen.nucleo)
    }
}

/// **Un `.md` o un `.txt` suelto**: se lee como un Word, en el lector de
/// todos los documentos (con su riel: marcador, lapiz y marco), y «Escribir»
/// lo abre en el editor de Windows (`DestinoNota.fichero`) o, si es un
/// `.txt` o no se puede, en el de texto. Vacio o enorme, directo a escribir.
struct MarkdownSueltoIPad: View {
    let url: URL
    let titulo: String
    let nucleo: Nucleo
    @State private var controlador: ControladorNotaWebIPad?
    @State private var nativo = false
    @State private var escribiendo: Bool?

    /// Mas que esto se coloca despacio en el lector.
    static let topeDeLectura = 600_000

    private var seEscribe: Bool {
        if let escribiendo { return escribiendo }
        let largo = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int) ?? 0
        return largo == 0 || largo > Self.topeDeLectura
    }

    private func leer() {
        controlador = nil
        nativo = false
        escribiendo = false
    }

    var body: some View {
        Group {
            if !seEscribe {
                VisorReflujoIPad(url: url, titulo: titulo, nucleo: nucleo, alEscribir: { escribiendo = true })
            } else if nativo {
                TextoSueltoIPad(url: url, titulo: titulo, nucleo: nucleo, alLeer: leer)
            } else if let controlador {
                EditorNotaWebIPad(controlador: controlador, conNube: false, alLeer: leer)
                    .onReceive(controlador.$anterior) { if $0 { nativo = true } }
            } else {
                Color(uiColor: TonoDelVisor.papel).onAppear(perform: abrir)
            }
        }
    }

    private func abrir() {
        let ext = url.pathExtension.lowercased()
        guard ext == "md" || ext == "markdown",
              let sesion = try? nucleo.abrirNota(destino: .fichero(ruta: url.path),
                                                 ingles: Lengua.catalogo.etiqueta().hasPrefix("en")) else {
            nativo = true
            return
        }
        let c = ControladorNotaWebIPad(sesion: sesion, chat: nil, mensaje: nil, almacen: nil, nucleo: nucleo)
        c.empezarEscribiendo = true
        controlador = c
    }
}
