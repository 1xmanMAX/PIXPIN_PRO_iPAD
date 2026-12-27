// **Buscar en un visor** (el usuario, 27-dic-2026: «como en el chat»): la
// barra del nombre se convierte en la de buscar —lo escrito, «3 de 12», ↑ y ↓— y
// la ✕ la devuelve. La misma en todos; cada visor pone como busca.

import PDFKit
import SwiftUI
import UIKit
import WebKit

@MainActor
final class BuscarEnElVisor: ObservableObject {
    @Published private(set) var abierto = false
    @Published var texto = "" {
        didSet { if texto != oldValue, abierto { programar() } }
    }
    /// Cuantos hay (`nil`: aun nada) y cual se ensena, desde 1.
    @Published private(set) var cuantos: Int?
    @Published private(set) var cual = 0
    @Published var trabajando = false
    @Published private(set) var foco = 0

    var invitacion = "Buscar en el documento"
    var alAbrir: () -> Void = {}
    var alBuscar: (String) -> Void = { _ in }
    var alMover: (Int) -> Void = { _ in }
    var alCerrar: () -> Void = {}
    private var espera: Task<Void, Never>?

    func abrir(_ con: String? = nil) {
        if !abierto {
            abierto = true
            alAbrir()
        }
        foco += 1
        if let con { texto = con }
    }

    func alternar() { if abierto { cerrar() } else { abrir() } }

    func cerrar() {
        guard abierto else { return }
        espera?.cancel()
        abierto = false
        texto = ""
        decir(nil, 0)
        trabajando = false
        alCerrar()
    }

    func mover(_ paso: Int) {
        guard (cuantos ?? 0) > 0 else { return ya() }
        alMover(paso)
    }

    /// Lo que encontro el visor.
    func decir(_ n: Int?, _ i: Int) {
        if cuantos != n { cuantos = n }
        if cual != i { cual = i }
    }

    private func programar() {
        espera?.cancel()
        espera = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled else { return }
            self?.ya()
        }
    }

    private func ya() {
        espera?.cancel()
        let q = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        if q.isEmpty { decir(nil, 0) }
        alBuscar(q)
    }

    /// El siguiente de `n` tras `i` (desde 0), dando la vuelta.
    nonisolated static func otro(_ i: Int?, _ paso: Int, de n: Int) -> Int? {
        guard n > 0 else { return nil }
        guard let i else { return paso > 0 ? 0 : n - 1 }
        return ((i + paso) % n + n) % n
    }
}

/// La barra normal o, buscando, la de buscar en su sitio.
struct BarraONombre<Barra: View>: View {
    @ObservedObject var buscador: BuscarEnElVisor
    @ViewBuilder let barra: Barra

    var body: some View {
        ZStack {
            if buscador.abierto {
                BarraDeBuscar(b: buscador).transition(.opacity)
            } else {
                barra.transition(.opacity)
            }
        }
        .animation(.easeOut(duration: 0.18), value: buscador.abierto)
    }
}

extension View {
    /// Esta barra, con su nombre que se convierte en el buscador.
    func conBuscador(_ b: BuscarEnElVisor) -> some View { BarraONombre(buscador: b) { self } }
}

extension View {
    /// Buscando: las flechas de pasar de uno a otro, abajo, al alcance del pulgar
    /// (y encima del teclado). Con `quieto`, el teclado no mueve nada del visor.
    func alBuscar(_ b: BuscarEnElVisor, quieto: Bool = false) -> some View { modifier(AlBuscar(b: b, quieto: quieto)) }
}

private struct AlBuscar: ViewModifier {
    @ObservedObject var b: BuscarEnElVisor
    let quieto: Bool
    /// La mano del boton de pantalla completa.
    @AppStorage("pindesk.limpio.izquierda") private var izquierda = false

    func body(content: Content) -> some View {
        content
            .ignoresSafeArea(quieto && b.abierto ? .keyboard : [], edges: .bottom)
            .overlay(alignment: izquierda ? .bottomLeading : .bottomTrailing) {
                if b.abierto, let n = b.cuantos, n > 0, b.cual > 0 {
                    // Al lado del riel, que con el teclado quedaban encima.
                    FlechasDeBuscar(b: b, n: n).padding(izquierda ? .leading : .trailing, izquierda ? 12 : 76).padding(.bottom, 10)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .animation(.easeOut(duration: 0.18), value: b.abierto && b.cual > 0)
    }
}

/// La barrita de abajo: la anterior, por cual va y la siguiente.
private struct FlechasDeBuscar: View {
    @ObservedObject var b: BuscarEnElVisor
    let n: Int
    @ObservedObject private var noche = ModoNoche.compartido

    var body: some View {
        HStack(spacing: 0) {
            flecha("chevron.up", "Anterior", -1)
            Text("\(b.cual) de \(n)")
                .font(.system(size: 15, weight: .medium).monospacedDigit()).foregroundStyle(.secondary)
                .lineLimit(1).fixedSize()
                .frame(minWidth: 64)
            flecha("chevron.down", "Siguiente", 1)
        }
        .frame(height: 52)
        .cristal(Capsule(), interactivo: true)
        .modifier(NocheDelVisor(activo: noche.activo))
    }

    private func flecha(_ s: String, _ nombre: String, _ paso: Int) -> some View {
        Button {
            UISelectionFeedbackGenerator().selectionChanged()
            b.mover(paso)
        } label: {
            Image(systemName: s).font(.system(size: 19, weight: .semibold)).frame(width: 58, height: 52).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(n < 2)
        .opacity(n < 2 ? 0.35 : 1)
        .accessibilityLabel(nombre)
    }
}

private struct BarraDeBuscar: View {
    @ObservedObject var b: BuscarEnElVisor
    @ObservedObject private var noche = ModoNoche.compartido
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        HStack(spacing: 8) {
            caja
            BotonDeCristal("xmark", ayuda: "Cerrar la búsqueda", tamano: 44) { b.cerrar() }
        }
        .frame(maxWidth: clase == .compact ? .infinity : 640)
        .frame(maxWidth: .infinity)
        .padding(.horizontal, clase == .compact ? 10 : 12)
        .padding(.top, clase == .compact ? 4 : 6)
        .modifier(NocheDelVisor(activo: noche.activo))
    }

    private var caja: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").font(.system(size: 16, weight: .medium)).foregroundStyle(.secondary)
            CampoDeUnaLinea(texto: $b.texto, invitacion: b.invitacion, tamano: 17, pedirFoco: b.foco) { t in tecla(t) }
            if b.trabajando { ProgressView().controlSize(.small) }
            // Por cual va y las flechas, abajo (`FlechasDeBuscar`).
            if let n = b.cuantos, b.cual == 0 {
                Text(n == 0 ? "No está" : "\(n)")
                    .font(.system(size: 14).monospacedDigit()).foregroundStyle(.secondary)
                    .lineLimit(1).fixedSize()
            }
        }
        .padding(.horizontal, 14)
        .frame(height: 44)
        .cristal()
    }

    private func tecla(_ t: TeclaDeCampo) -> Bool {
        switch t {
        case .flecha(.arriba), .introConMayusculas: b.mover(-1)
        case .flecha(.abajo), .intro: b.mover(1)
        case .escape: b.cerrar()
        case .flecha: return false
        }
        return true
    }
}

// MARK: - Como busca cada uno

/// En un PDF: todo lo que casa, en amarillo, y lo que se mira, en naranja.
@MainActor
final class BuscarEnPDF: NSObject {
    private weak var vista: PDFView?
    private weak var b: BuscarEnElVisor?
    private var hallados: [PDFSelection] = []
    private var actual: Int?
    private var documento: PDFDocument?
    private var turno = 0

    init(_ vista: PDFView, _ b: BuscarEnElVisor) {
        self.vista = vista
        self.b = b
        super.init()
        b.alBuscar = { [weak self] q in self?.buscar(q) }
        b.alMover = { [weak self] p in self?.mover(p) }
    }

    func parar() {
        turno += 1
        documento?.cancelFindString()
        NotificationCenter.default.removeObserver(self)
        documento = nil
        hallados = []
        actual = nil
        vista?.highlightedSelections = nil
    }

    private func buscar(_ q: String) {
        parar()
        guard !q.isEmpty, let d = vista?.document else { return }
        documento = d
        b?.trabajando = true
        let c = NotificationCenter.default
        c.addObserver(self, selector: #selector(uno(_:)), name: .PDFDocumentDidFindMatch, object: d)
        c.addObserver(self, selector: #selector(fin), name: .PDFDocumentDidEndFind, object: d)
        d.beginFindString(q, withOptions: [.caseInsensitive, .diacriticInsensitive])
    }

    @objc private func uno(_ n: Notification) {
        guard hallados.count < 2000, let s = n.userInfo?[PDFDocumentFoundSelectionKey] as? PDFSelection else { return }
        hallados.append(s)
        if hallados.count % 50 == 0 { b?.decir(hallados.count, 0) }
    }

    @objc private func fin() {
        b?.trabajando = false
        // El primero desde la hoja que se ve.
        if let v = vista, let d = v.document, let p = v.currentPage {
            let aqui = d.index(for: p)
            actual = hallados.firstIndex { s in s.pages.first.map { d.index(for: $0) >= aqui } ?? false }
        }
        if actual == nil, !hallados.isEmpty { actual = 0 }
        ensenar()
    }

    private func mover(_ paso: Int) {
        actual = BuscarEnElVisor.otro(actual, paso, de: hallados.count)
        ensenar()
    }

    private func ensenar() {
        b?.decir(hallados.count, (actual ?? -1) + 1)
        guard let v = vista else { return }
        for (i, s) in hallados.enumerated() {
            s.color = i == actual ? UIColor.systemOrange.withAlphaComponent(0.65) : UIColor.systemYellow.withAlphaComponent(0.4)
        }
        v.highlightedSelections = hallados.isEmpty ? nil : hallados
        guard let i = actual, let p = hallados[i].pages.first else { return }
        let caja = v.convert(hallados[i].bounds(for: p), from: p)
        if !v.bounds.insetBy(dx: 0, dy: 110).contains(CGPoint(x: caja.midX, y: caja.midY)) {
            // Un poco por debajo de la barra.
            var donde = hallados[i].bounds(for: p)
            donde.origin.y += 140 / max(v.scaleFactor, 0.1)
            v.go(to: donde, on: p)
        }
    }
}

/// En una pagina web: se pintan los trozos sin tocar la pagina.
@MainActor
enum BuscarEnLaWeb {
    static let guion = """
    if(!window.__pindeskBuscar){window.__pindeskBuscar=(function(){
      var r=[],a=-1;
      var sin=function(t){var s='';for(var i=0;i<t.length;i++){var c=t[i].normalize('NFD').replace(/[\\u0300-\\u036f]/g,'').toLowerCase();s+=c.length===1?c:t[i];}return s;};
      var bloque=function(n){return n.parentElement?n.parentElement.closest('p,div,li,td,th,h1,h2,h3,h4,h5,h6,pre,blockquote,section,article,figure,dt,dd,text'):null;};
      var estilo=function(){if(document.getElementById('pindesk-buscar'))return;var s=document.createElement('style');s.id='pindesk-buscar';
        s.textContent='::highlight(pindesk-todos){background-color:rgba(255,214,10,.45);color:inherit}::highlight(pindesk-este){background-color:rgba(255,149,0,.85);color:#000}';
        (document.head||document.documentElement).appendChild(s);};
      var ver=function(){if(!window.CSS||!CSS.highlights)return;CSS.highlights.delete('pindesk-todos');CSS.highlights.delete('pindesk-este');
        if(!r.length)return;estilo();var h=new Highlight();for(var i=0;i<r.length;i++)h.add(r[i]);CSS.highlights.set('pindesk-todos',h);
        if(a>=0){var e=new Highlight(r[a]);e.priority=1;CSS.highlights.set('pindesk-este',e);
          var n=r[a].startContainer.parentElement;if(n){for(var d=n.closest('details:not([open])');d;d=d.parentElement?d.parentElement.closest('details:not([open])'):null)d.open=true;}
          var b=r[a].getBoundingClientRect(),v=window.innerHeight;
          if(b.top<120||b.bottom>v*0.55){var m=n,s=null;while(m&&m!==document.body&&m!==document.documentElement){var o=getComputedStyle(m).overflowY;if((o==='auto'||o==='scroll')&&m.scrollHeight>m.clientHeight+4){s=m;break;}m=m.parentElement;}
            var q=b.top-v*0.3;if(s)s.scrollBy(0,q);else window.scrollBy(0,q);}
          if(b.left<0||b.right>window.innerWidth)window.scrollBy(b.left-window.innerWidth*0.3,0);}};
      return {
        buscar:function(q){r=[];a=-1;q=sin(q);if(q&&document.body){var w=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT,{acceptNode:function(n){
            var p=n.parentElement;return !p||/^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA|TITLE)$/i.test(p.tagName)?NodeFilter.FILTER_REJECT:NodeFilter.FILTER_ACCEPT;}});
          var t='',d=[],n,antes=null;while(n=w.nextNode()){var k=bloque(n);if(k!==antes){t+='\\n';antes=k;}d.push([t.length,n]);t+=sin(n.data);}
          var en=function(i){var x=0,y=d.length-1;while(x<y){var m=(x+y+1)>>1;if(d[m][0]<=i)x=m;else y=m-1;}return d[x];};
          for(var i=t.indexOf(q);i>=0&&r.length<2000;i=t.indexOf(q,i+q.length)){var u=en(i),z=en(i+q.length-1);var g=document.createRange();
            try{g.setStart(u[1],i-u[0]);g.setEnd(z[1],i+q.length-z[0]);if(g.getClientRects().length)r.push(g);}catch(e){}}
          for(var j=0;j<r.length;j++){if(r[j].getBoundingClientRect().bottom>100){a=j;break;}}if(a<0&&r.length)a=0;}
          ver();return [r.length,a+1];},
        mover:function(p){if(r.length){a=((a+p)%r.length+r.length)%r.length;ver();}return [r.length,a+1];},
        quitar:function(){r=[];a=-1;ver();return [0,0];}};})();}
    """

    /// Engancha `b` a `web`.
    static func enganchar(_ web: WKWebView, _ b: BuscarEnElVisor) {
        let decir: (Any?) -> Void = { [weak b] r in
            guard let v = r as? [Int], v.count == 2, b?.texto.isEmpty == false else { return }
            b?.decir(v[0], v[1])
        }
        let hacer: (String, [String: Any], Bool) -> Void = { [weak web] que, args, cuenta in
            web?.callAsyncJavaScript(guion + "return window.__pindeskBuscar." + que, arguments: args, in: nil, in: .page) { r in
                if cuenta, case let .success(v) = r { decir(v) }
            }
        }
        b.alBuscar = { q in hacer("buscar(q)", ["q": q], true) }
        b.alMover = { p in hacer("mover(p)", ["p": p], true) }
        b.alCerrar = { hacer("quitar()", [:], false) }
    }
}

/// En la nota (`UITextView`): un recuadro sobre lo hallado, que se desplaza con
/// el texto.
@MainActor
final class BuscarEnElTexto {
    private weak var vista: UITextView?
    private weak var b: BuscarEnElVisor?
    private var hallados: [NSRange] = []
    private var actual: Int?
    private let marca = CAShapeLayer()

    func enganchar(_ vista: UITextView?, _ b: BuscarEnElVisor) {
        self.vista = vista
        self.b = b
        b.alBuscar = { [weak self] q in self?.buscar(q) }
        b.alMover = { [weak self] p in
            guard let self else { return }
            self.actual = BuscarEnElVisor.otro(self.actual, p, de: self.hallados.count)
            self.ensenar()
        }
        b.alCerrar = { [weak self] in self?.quitar() }
        marca.fillColor = UIColor.systemYellow.withAlphaComponent(0.4).cgColor
        marca.strokeColor = UIColor.systemOrange.cgColor
        marca.lineWidth = 1.5
    }

    /// Los sitios de `q` en `t`, sin mirar mayusculas ni tildes.
    nonisolated static func sitios(_ q: String, en t: String) -> [NSRange] {
        guard !q.isEmpty else { return [] }
        let n = t as NSString
        var v: [NSRange] = [], desde = 0
        while desde < n.length, v.count < 2000 {
            let r = n.range(of: q, options: [.caseInsensitive, .diacriticInsensitive], range: NSRange(location: desde, length: n.length - desde))
            guard r.location != NSNotFound, r.length > 0 else { break }
            v.append(r)
            desde = NSMaxRange(r)
        }
        return v
    }

    private func buscar(_ q: String) {
        hallados = Self.sitios(q, en: vista?.text ?? "")
        actual = hallados.isEmpty ? nil : 0
        if q.isEmpty { quitar() } else { ensenar() }
    }

    private func quitar() {
        hallados = []
        actual = nil
        marca.removeFromSuperlayer()
    }

    private func ensenar() {
        b?.decir(hallados.count, (actual ?? -1) + 1)
        guard let v = vista, let i = actual, let a = v.position(from: v.beginningOfDocument, offset: hallados[i].location),
              let z = v.position(from: a, offset: hallados[i].length), let r = v.textRange(from: a, to: z) else {
            marca.removeFromSuperlayer()
            return
        }
        v.scrollRangeToVisible(hallados[i])
        v.layoutIfNeeded()
        let p = UIBezierPath()
        for s in v.selectionRects(for: r) where s.rect.width > 0.5 {
            p.append(UIBezierPath(roundedRect: s.rect.insetBy(dx: -2, dy: 0), cornerRadius: 4))
        }
        marca.path = p.cgPath
        if marca.superlayer !== v.layer { v.layer.addSublayer(marca) }
    }
}
