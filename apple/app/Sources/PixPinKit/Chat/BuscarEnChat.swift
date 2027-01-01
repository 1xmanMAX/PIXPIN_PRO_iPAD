// **Buscar dentro del chat** (la lupa de la cabecera de Windows, ⌘F como
// su Ctrl+F; `busqueda` de `Abierto` en `ventana_chat.rs`):
//
// - la lupa (o ⌘F) **convierte la barra del nombre en la de buscar** (el
//   usuario, 25-dic-2026) y la ✕ la devuelve; con la caja abierta y vacia se
//   ve la conversacion entera;
// - al escribir, la conversacion va al mas nuevo que casa (el texto o lo
//   dicho en una voz —su resumen— y el nombre del fichero; sin mayusculas ni
//   tildes), con lo buscado resaltado en las notas; «Ver como lista» deja
//   solo las burbujas que casan, y tocar una la ensena en su sitio;
// - bajo la caja, las etiquetas que de verdad hay puestas, con cuantas, filtran
//   por su emoji (pulsada otra vez, se quita);
// - abajo, en vez de la caja de escribir (como Telegram; el usuario,
//   26-dic-2026): ir a un dia, «3 de 12», ↑ y ↓ de un resultado a otro, y la
//   lista;
// - Esc apaga la lupa, antes que nada mas.
//
// El Mac carga el chat por paginas (§4bis.2 del plan): para buscar en todo
// el chat se lee entero una vez, fuera del hilo principal, al abrir la lupa,
// y se filtra en memoria al escribir. Al cerrarla se suelta.

import PixPinCore
import SwiftUI

/// Si un mensaje casa con lo buscado (`casa_la_busqueda` de Windows): en su
/// texto (el resumen, que en una voz es lo dicho) o en el nombre del
/// fichero, sin mirar mayusculas ni tildes. En blanco casa con todo: con la
/// caja abierta y vacia se ven todas.
func casaLaBusqueda(texto: String, nombre: String, aguja: String) -> Bool {
    let a = aguja.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !a.isEmpty else { return true }
    let opciones: String.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
    return texto.range(of: a, options: opciones) != nil || nombre.range(of: a, options: opciones) != nil
}

/// Las etiquetas puestas (`emojis_usados`): las conocidas en su orden y,
/// detras, las que lleguen de otro sitio, en el orden en que salen.
func etiquetasUsadas(_ puestas: [String?]) -> [String] {
    var vistas: [String] = []
    for e in puestas {
        let e = (e ?? "").trimmingCharacters(in: .whitespaces)
        if !e.isEmpty, !vistas.contains(e) { vistas.append(e) }
    }
    var v = MenuMensaje.etiquetas.filter { vistas.contains($0) }
    for e in vistas where !v.contains(e) { v.append(e) }
    return v
}

/// Un mensaje encontrado y su posicion en el chat (0 el mas antiguo).
struct HalladoEnChat: Identifiable {
    let mensaje: MensajeChat
    let posicion: UInt64
    var id: String { mensaje.id }
}

@MainActor
final class BuscadorDelChat: ObservableObject {
    let chat: String
    private let nucleo: Nucleo
    /// Lo que se ve de este lado del chat (`VistaChat`): solo se busca en eso.
    var cabe: (MensajeChat) -> Bool = { _ in true }
    @Published private(set) var abierto = false
    @Published var texto = "" {
        didSet { if texto != oldValue { filtrar() } }
    }
    /// El chip puesto, si hay uno.
    @Published var etiqueta: String? {
        didSet { if etiqueta != oldValue { filtrar() } }
    }
    @Published private(set) var hallados: [HalladoEnChat] = []
    /// El resultado elegido con ↑ ↓ (indice en `hallados`).
    @Published var elegido: Int?
    @Published private(set) var cargando = false
    @Published private(set) var chips: [String] = []
    /// Cuantos llevan cada una, y cuantos mensajes tiene el chat.
    @Published private(set) var cuantos: [String: Int] = [:]
    @Published private(set) var total: Int?
    /// Solo los que casan, en vez de la conversacion entera.
    @Published var comoLista = false
    /// Sube para devolver el foco a la caja (⌘F con la lupa ya abierta).
    @Published private(set) var focoPedido = 0
    /// El chat entero, mientras la lupa esta abierta (posicion = indice).
    private var todos: [MensajeChat] = []
    private var turno = 0
    /// La lectura del chat en curso (las pruebas la esperan).
    private(set) var carga: Task<Void, Never>?

    /// Lo que se lee de cada vez al cargar el chat entero.
    nonisolated static let tamPagina: UInt32 = 1000

    init(chat: String, nucleo: Nucleo) {
        self.chat = chat
        self.nucleo = nucleo
    }

    /// Hay algo que filtra: lo escrito o un chip.
    var filtrando: Bool {
        abierto && (!texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || etiqueta != nil)
    }

    /// Se ven solo los que casan.
    var enLista: Bool { filtrando && comoLista }

    /// «6.380 mensajes» o, buscando, «3 de 12» (el 1, el mas nuevo).
    var cuenta: String? {
        guard !cargando else { return nil }
        guard filtrando else { return total.map { $0 == 1 ? "1 mensaje" : "\($0.formatted()) mensajes" } }
        guard !hallados.isEmpty else { return "Nada con eso" }
        return "\(hallados.count - (elegido ?? hallados.count - 1)) de \(hallados.count)"
    }

    /// Los dias que abarca el chat, para ir a uno.
    var dias: ClosedRange<Date>? {
        guard let a = todos.first?.cuando, let b = todos.last?.cuando else { return nil }
        let (x, y) = (min(a, b), max(a, b))
        return Date(timeIntervalSince1970: TimeInterval(x) / 1000) ... Date(timeIntervalSince1970: TimeInterval(y) / 1000)
    }

    /// El primer mensaje de ese dia o, si no hubo, el siguiente.
    func delDia(_ d: Date) -> HalladoEnChat? {
        let desde = Int64(Calendar.current.startOfDay(for: d).timeIntervalSince1970 * 1000)
        guard let i = todos.firstIndex(where: { $0.cuando >= desde }) ?? todos.indices.last else { return nil }
        return HalladoEnChat(mensaje: todos[i], posicion: UInt64(i))
    }

    /// Abre la lupa (o, abierta, le devuelve el foco) y lee el chat.
    func abrir() {
        focoPedido += 1
        guard !abierto else { return }
        abierto = true
        carga = Task { await cargar() }
    }

    /// Apaga la lupa: se va lo escrito, el chip y lo leido.
    func cerrar() {
        turno += 1
        abierto = false
        texto = ""
        etiqueta = nil
        hallados = []
        elegido = nil
        todos = []
        chips = []
        cuantos = [:]
        total = nil
        comoLista = false
        cargando = false
    }

    /// Lee el chat entero, por paginas y fuera del hilo principal.
    private func cargar() async {
        turno += 1
        let mio = turno
        cargando = true
        let nucleo = self.nucleo
        let chat = self.chat
        let leidos = await Task.detached(priority: .userInitiated) { () -> [MensajeChat] in
            var todos: [MensajeChat] = []
            var desde: UInt64 = 0
            while true {
                guard let p = try? nucleo.mensajes(chat: chat, desde: desde, cuantos: BuscadorDelChat.tamPagina)
                else { break }
                todos.append(contentsOf: p.mensajes)
                desde = p.desde + UInt64(p.mensajes.count)
                if p.mensajes.isEmpty || desde >= p.total { break }
            }
            return todos
        }.value
        guard mio == turno, abierto else { return }
        todos = leidos
        chips = etiquetasUsadas(leidos.map(\.emoji))
        cuantos = leidos.reduce(into: [:]) { n, m in if let e = m.emoji { n[e, default: 0] += 1 } }
        total = leidos.count(where: cabe)
        cargando = false
        filtrar()
    }

    private func filtrar() {
        guard filtrando, !cargando else {
            hallados = []
            elegido = nil
            return
        }
        hallados = BuscadorDelChat.filtrar(todos, aguja: texto, etiqueta: etiqueta).filter { cabe($0.mensaje) }
        // El mas nuevo, que es lo que queda abajo, a la vista.
        elegido = hallados.isEmpty ? nil : hallados.count - 1
    }

    /// Los que pasan los dos filtros: lo escrito y el chip (`se_ve`).
    nonisolated static func filtrar(_ todos: [MensajeChat], aguja: String, etiqueta: String?) -> [HalladoEnChat] {
        todos.enumerated().compactMap { i, m in
            let texto = m.resumen.isEmpty ? m.texto : m.resumen
            guard casaLaBusqueda(texto: texto, nombre: m.nombre, aguja: aguja) else { return nil }
            if let etiqueta, m.emoji != etiqueta { return nil }
            return HalladoEnChat(mensaje: m, posicion: UInt64(i))
        }
    }

    /// Pasa al resultado de al lado (+1 el siguiente, mas nuevo); da la
    /// vuelta en los extremos, como ⌘G.
    func mover(_ paso: Int) {
        guard !hallados.isEmpty else { return }
        let n = hallados.count
        elegido = (((elegido ?? n - 1) + paso) % n + n) % n
    }

    /// El salto al elegido en su sitio, y la lupa apagada («Ver en
    /// contexto»): quien buscaba no se queda sin saber donde estaba.
    func enContexto() -> SaltoAMensaje? {
        guard let h = hallados[safe: elegido ?? 0] else { return nil }
        let salto = SaltoAMensaje(chat: chat, mensaje: h.mensaje.id, posicion: h.posicion)
        cerrar()
        return salto
    }

    /// El chip pulsado: lo pone, o lo quita si ya estaba.
    func alternar(_ e: String) {
        etiqueta = etiqueta == e ? nil : e
    }
}

// MARK: - Las vistas

/// **La barra de buscar, en el sitio de la del nombre**: la misma altura y el
/// mismo cristal; fuera, la ✕ que devuelve la de siempre. Sin nada escrito,
/// debajo, las etiquetas puestas en el chat, si las hay. Por cual va y ↑ ↓,
/// abajo (`PieDeBuscarEnChat`).
struct BarraBuscarEnChat: View {
    @ObservedObject var buscador: BuscadorDelChat
    let verEnContexto: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                caja
                BotonDeCristal("xmark", ayuda: "Cerrar la búsqueda", tamano: 44) { buscador.cerrar() }
            }
            if !buscador.chips.isEmpty, buscador.texto.isEmpty { etiquetas }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
    }

    private var caja: some View {
        HStack(spacing: 8) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 16, weight: .medium))
                .foregroundStyle(.secondary)
            CampoDeUnaLinea(texto: $buscador.texto,
                            invitacion: buscador.chips.isEmpty ? Lengua.t("chat-buscar-aqui") : "Buscar mensajes o etiquetas",
                            tamano: 17, pedirFoco: buscador.focoPedido) { t in tecla(t) }
            if buscador.cargando { ProgressView().controlSize(.small) }
        }
        .padding(.horizontal, 14)
        .frame(height: 44)
        .cristal()
    }

    private var etiquetas: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(buscador.chips, id: \.self) { e in
                    let puesta = buscador.etiqueta == e
                    Button { buscador.alternar(e) } label: {
                        HStack(spacing: 6) {
                            Text(e).font(.system(size: 16))
                            Text("\(buscador.cuantos[e] ?? 0)")
                                .font(.system(size: 13).monospacedDigit())
                                .foregroundStyle(puesta ? Color.white : Color.secondary)
                        }
                        .padding(.leading, 10)
                        .padding(.trailing, 16)
                        .frame(height: 28)
                        .background(puesta ? Paleta.chat.enviar : Color(uiColor: .systemFill), in: FormaDeEtiqueta())
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(puesta ? "Quitar el filtro \(e)" : "Solo los que llevan \(e)")
                }
            }
            .padding(.horizontal, 8)
        }
        .frame(height: 40)
        .clipShape(Capsule())
        .cristal()
    }

    private func tecla(_ t: TeclaDeCampo) -> Bool {
        switch t {
        case .flecha(.arriba): buscador.mover(-1)
        case .flecha(.abajo): buscador.mover(1)
        // En la lista, a su sitio; en la conversacion, al anterior.
        case .intro: if buscador.enLista { verEnContexto() } else { buscador.mover(-1) }
        case .introConMayusculas: buscador.mover(1)
        case .escape: buscador.cerrar()
        case .flecha: return false
        }
        return true
    }
}

/// La etiqueta de papel: con la punta a la derecha.
private struct FormaDeEtiqueta: Shape {
    func path(in r: CGRect) -> Path {
        let punta = min(9, r.width / 3), radio: CGFloat = 7
        var p = Path()
        p.move(to: CGPoint(x: r.minX + radio, y: r.minY))
        p.addLine(to: CGPoint(x: r.maxX - punta - 2, y: r.minY))
        p.addQuadCurve(to: CGPoint(x: r.maxX - punta + 3, y: r.minY + 4), control: CGPoint(x: r.maxX - punta + 1, y: r.minY))
        p.addLine(to: CGPoint(x: r.maxX - 1, y: r.midY - 2))
        p.addQuadCurve(to: CGPoint(x: r.maxX - 1, y: r.midY + 2), control: CGPoint(x: r.maxX, y: r.midY))
        p.addLine(to: CGPoint(x: r.maxX - punta + 3, y: r.maxY - 4))
        p.addQuadCurve(to: CGPoint(x: r.maxX - punta - 2, y: r.maxY), control: CGPoint(x: r.maxX - punta + 1, y: r.maxY))
        p.addLine(to: CGPoint(x: r.minX + radio, y: r.maxY))
        p.addQuadCurve(to: CGPoint(x: r.minX, y: r.maxY - radio), control: CGPoint(x: r.minX, y: r.maxY))
        p.addLine(to: CGPoint(x: r.minX, y: r.minY + radio))
        p.addQuadCurve(to: CGPoint(x: r.minX + radio, y: r.minY), control: CGPoint(x: r.minX, y: r.minY))
        p.closeSubpath()
        return p
    }
}

/// **Lo de abajo mientras se busca**, en el sitio de la caja de escribir: ir a
/// un dia con cuantos hay; ↑ ↓ de un resultado a otro; y verlos en lista o en
/// la conversacion.
struct PieDeBuscarEnChat: View {
    @ObservedObject var buscador: BuscadorDelChat
    let irAlDia: (HalladoEnChat) -> Void
    @State private var eligiendoDia = false
    @State private var dia = Date()

    var body: some View {
        HStack(spacing: 8) {
            Button {
                dia = buscador.dias?.upperBound ?? Date()
                eligiendoDia = true
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "calendar").font(.system(size: 18)).foregroundStyle(Color.primary)
                    if let c = buscador.cuenta {
                        Text(c).font(.system(size: 15).monospacedDigit()).foregroundStyle(.secondary).lineLimit(1)
                    } else {
                        ProgressView().controlSize(.small)
                    }
                }
                .padding(.horizontal, 14)
                .frame(height: 42)
                .contentShape(Capsule())
            }
            .buttonStyle(.plain)
            .cristal(interactivo: true)
            .disabled(buscador.dias == nil)
            .accessibilityHint("Ir a un día")
            .popover(isPresented: $eligiendoDia) { calendario }
            Spacer(minLength: 0)
            if buscador.hallados.count > 1 {
                HStack(spacing: 0) {
                    paso("chevron.up", "Anterior", -1)
                    paso("chevron.down", "Siguiente", 1)
                }
                .cristal()
            }
            if !buscador.hallados.isEmpty {
                Button { withAnimation(.easeOut(duration: 0.18)) { buscador.comoLista.toggle() } } label: {
                    Text(buscador.comoLista ? "Ver en el chat" : "Ver en lista")
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(Color.primary)
                        .lineLimit(1)
                        .fixedSize()
                        .padding(.horizontal, 14)
                        .frame(height: 42)
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .cristal(interactivo: true)
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
    }

    @ViewBuilder private var calendario: some View {
        if let dias = buscador.dias {
            DatePicker("Ir a un día", selection: $dia, in: dias, displayedComponents: .date)
                .datePickerStyle(.graphical)
                .labelsHidden()
                .frame(width: 320)
                .padding(12)
                .presentationCompactAdaptation(.popover)
                .onChange(of: dia) { _, d in
                    guard eligiendoDia, let h = buscador.delDia(d) else { return }
                    eligiendoDia = false
                    irAlDia(h)
                }
        }
    }

    private func paso(_ simbolo: String, _ ayuda: String, _ n: Int) -> some View {
        Button { buscador.mover(n) } label: {
            Image(systemName: simbolo)
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(Color.primary)
                .frame(width: 42, height: 42)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(ayuda)
    }
}

private struct ClaveAgujaDelChat: EnvironmentKey {
    static let defaultValue = ""
}

extension EnvironmentValues {
    /// Lo que se busca en el chat (para resaltarlo en las burbujas).
    var agujaDelChat: String {
        get { self[ClaveAgujaDelChat.self] }
        set { self[ClaveAgujaDelChat.self] = newValue }
    }
}

/// `texto` con cada aparicion de `aguja` resaltada (sin mayusculas ni
/// tildes), como `resaltado::coincidencias` de Windows.
func textoResaltado(_ crudo: String, aguja: String) -> AttributedString {
    var a = textoConFormato(crudo)
    let texto = String(a.characters)
    conEnlaces(&a)
    let q = aguja.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !q.isEmpty else { return a }
    var desde = texto.startIndex
    while desde < texto.endIndex,
          let r = texto.range(of: q, options: [.caseInsensitive, .diacriticInsensitive], range: desde..<texto.endIndex) {
        if let ar = Range(r, in: a) {
            a[ar].backgroundColor = Color.yellow.opacity(0.55)
            a[ar].foregroundColor = Color.black
        }
        desde = r.upperBound
    }
    return a
}

/// **Una nota con su formato** (como en Windows y el movil): sin los
/// caracteres de control que dejo el teclado (un DEL de ⌥⌫), los titulos en
/// negrita, las vinetas como «•» y lo de dentro de la linea en Markdown
/// (**negrita**, *cursiva*, `codigo`, [enlaces](…)).
func textoConFormato(_ crudo: String) -> AttributedString {
    let limpio = String(String.UnicodeScalarView(crudo.unicodeScalars.filter {
        !(CharacterSet.controlCharacters.contains($0) && $0 != "\n" && $0 != "\t")
    }))
    var lineas: [String] = []
    for l in limpio.components(separatedBy: "\n") {
        let t = l.trimmingCharacters(in: .whitespaces)
        if let r = t.range(of: #"^#{1,6}\s+"#, options: .regularExpression) {
            let titulo = String(t[r.upperBound...])
            lineas.append(titulo.isEmpty ? "" : "**\(titulo)**")
        } else if let r = t.range(of: #"^[-*+]\s+\[[ xX]\]\s*"#, options: .regularExpression) {
            let hecha = t[r].contains("x") || t[r].contains("X")
            lineas.append((hecha ? "☑︎ ~~" : "☐ ") + t[r.upperBound...] + (hecha ? "~~" : ""))
        } else if let r = t.range(of: #"^[-*+]\s+"#, options: .regularExpression) {
            let sangria = String(l.prefix { $0 == " " }.prefix(6))
            lineas.append(sangria + "• " + t[r.upperBound...])
        } else {
            lineas.append(l)
        }
    }
    let md = lineas.joined(separator: "\n")
    let op = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace,
                                                     failurePolicy: .returnPartiallyParsedIfPossible)
    return (try? AttributedString(markdown: md, options: op)) ?? AttributedString(limpio)
}

/// **Los enlaces pulsables** de una burbuja (Windows, 17-oct): `http`,
/// `https` y `www.` subrayados y en color de enlace; un clic los abre.
func conEnlaces(_ a: inout AttributedString) {
    let texto = String(a.characters)
    guard texto.contains("http") || texto.contains("www."),
          let detector = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
    else { return }
    let ns = texto as NSString
    for m in detector.matches(in: texto, range: NSRange(location: 0, length: ns.length)) {
        guard let url = m.url, ["http", "https"].contains(url.scheme?.lowercased() ?? ""),
              let r = Range(m.range, in: texto), let ar = Range(r, in: a) else { continue }
        // Solo lo escrito como enlace (no un correo ni «ejemplo.com» suelto).
        let escrito = ns.substring(with: m.range).lowercased()
        guard escrito.hasPrefix("http") || escrito.hasPrefix("www.") else { continue }
        a[ar].link = url
        a[ar].underlineStyle = .single
    }
}
