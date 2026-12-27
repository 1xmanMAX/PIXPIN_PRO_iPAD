// Las vistas de las notas de voz (del Mac, `Voz/VistasVoz.swift`): la
// burbuja `VOZ` (reproducir, la onda con su avance, la duracion y lo que se
// dijo) y la barra de lo que suena (D3), que es la del movil
// (`BarraDelReproductor.kt`) y la de Windows: atras 10, play o pausa,
// adelante 10, la velocidad en ciclo, el titulo con el tiempo, el aspa y la
// linea de avance, que se toca o se arrastra para ir a un punto.

import PixPinCore
import SwiftUI

struct BurbujaVoz: View {
    let mensaje: MensajeChat
    let chat: String
    let almacen: Almacen
    @ObservedObject private var reproductor = ReproductorVoz.compartido
    @State private var url: URL?
    @State private var transcribiendo = false
    @Environment(\.escalaChat) private var escala

    private var esLaActual: Bool { reproductor.actual == mensaje.id }
    private var anchoOnda: CGFloat { 180 * escala }

    /// El titulo con el que suena (el nombre sin su «.m4a»).
    static func titulo(de m: MensajeChat) -> String {
        let n = m.nombre.trimmingCharacters(in: .whitespaces)
        if n.isEmpty { return "Nota de voz" }
        return n.lowercased().hasSuffix(".m4a") ? String(n.dropLast(4)) : n
    }

    var body: some View {
        if MusicaChat.esMusica(mensaje, chat: chat, nucleo: almacen.nucleo) {
            // Una cancion es una tarjeta con su portada y su karaoke
            // (`musica.rs` de Windows), no la onda con la letra entera.
            TarjetaCancion(mensaje: mensaje, chat: chat, almacen: almacen, url: url)
                .task(id: mensaje.id) { await buscarFichero() }
        } else {
            nota
        }
    }

    private func buscarFichero() async {
        guard url == nil, let ruta = mensaje.ruta else { return }
        if let u = await almacen.url(deRuta: ruta, en: chat), FileManager.default.fileExists(atPath: u.path) {
            url = u
        }
    }

    private var nota: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                Button(action: alternar) {
                    Image(systemName: esLaActual && reproductor.sonando ? "pause.circle.fill" : "play.circle.fill")
                        .font(.system(size: 34 * escala))
                        .foregroundStyle(Paleta.chat.enviar)
                }
                .buttonStyle(.plain)
                .disabled(url == nil)
                .accessibilityLabel(esLaActual && reproductor.sonando ? "Pausa" : "Escuchar")

                Group {
                    if esLaActual && reproductor.sonando {
                        // Solo la que suena se repinta mientras suena.
                        TimelineView(.animation(minimumInterval: 0.1, paused: false)) { _ in
                            onda(avance: reproductor.fraccion)
                        }
                    } else {
                        onda(avance: esLaActual ? reproductor.fraccion : 0)
                    }
                }
                .frame(width: anchoOnda, height: 28 * escala)

                Text(FormatoVoz.marca(ms: mensaje.duracionMs))
                    .font(.caption.monospacedDigit()).opacity(0.7)
                // Pasar a texto, a la vista (como Windows y el movil).
                if url != nil {
                    Button(action: transcribir) {
                        if transcribiendo {
                            ProgressView().controlSize(.small)
                        } else {
                            Image(systemName: "captions.bubble").font(.system(size: 17))
                        }
                    }
                    .buttonStyle(.plain)
                    .opacity(0.7)
                    .disabled(transcribiendo)
                    .accessibilityLabel(mensaje.transcripcion?.isEmpty == false ? "Volver a pasar a texto" : "Pasar a texto")
                }
                // Una clase lleva al lado la pastilla de estudiarla (Windows
                // ce6c058): el video o la captura del minuto, el texto y las
                // capturas, que se siguen.
                if let clase = ClaseEnElChat.deUnaClase(mensaje, chat: chat, nucleo: almacen.nucleo) {
                    Button {
                        EstudiarClase.abrir(chat: chat, mensaje: clase.voz, ms: clase.ms, almacen: almacen)
                    } label: {
                        Image(systemName: "book").font(.system(size: 15))
                    }
                    .buttonStyle(.plain)
                    .foregroundStyle(.secondary)
                    .accessibilityLabel(Lengua.t("chat-estudiar-clase"))
                }
            }
            texto
        }
        .frame(maxWidth: 380, alignment: .leading)
        .task(id: mensaje.id) {
            guard let ruta = mensaje.ruta, let u = await almacen.url(deRuta: ruta, en: chat) else { return }
            let camino = u.path
            if await Task.detached(priority: .utility, operation: { FileManager.default.fileExists(atPath: camino) }).value {
                url = u
            }
        }
    }

    /// Lo que se dijo, en parrafos y sin los `[m:ss]` dentro del texto.
    @ViewBuilder private var texto: some View {
        let trozos = FormatoVoz.trozos(mensaje.transcripcion ?? "")
        if !trozos.isEmpty {
            if esLaActual, let url {
                TextoAlSonar(audio: url, transcripcion: mensaje.transcripcion ?? "", id: mensaje.id)
            } else {
                Text(trozos.map { $0.texto }.joined(separator: "\n\n"))
                    .fixedSize(horizontal: false, vertical: true)
            }
        } else if transcribiendo {
            Text("Pasando a texto…").font(.caption).opacity(0.7)
        } else if !mensaje.texto.isEmpty {
            Text(textoVisible(texto: mensaje.texto))
        }
    }

    /// La onda de los picos (normalizada contra el maximo de la nota, como
    /// `barras_de_onda` de Windows) con lo ya escuchado en color.
    private func onda(avance: Double) -> some View {
        let picos = mensaje.picos
        let ancho = anchoOnda
        return Canvas { ctx, tam in
            let barras = max(min(picos.count, Int(tam.width / 3)), 1)
            let maximo = max(Double(picos.max() ?? 0), 1)
            let paso = tam.width / CGFloat(barras)
            for i in 0..<barras {
                let valor: Double
                if picos.isEmpty {
                    valor = 0.15
                } else {
                    // Cada barra, el maximo de su tramo de picos.
                    let a = i * picos.count / barras
                    let b = max((i + 1) * picos.count / barras, a + 1)
                    valor = Double(picos[a..<min(b, picos.count)].max() ?? 0) / maximo
                }
                let alto = max(CGFloat(valor) * tam.height, 2)
                let rect = CGRect(x: CGFloat(i) * paso, y: (tam.height - alto) / 2,
                                  width: max(paso - 1, 1), height: alto)
                let hecho = (Double(i) + 0.5) / Double(barras) <= avance
                ctx.fill(Path(roundedRect: rect, cornerRadius: 1),
                         with: .color(hecho ? Paleta.chat.enviar : Color.secondary.opacity(0.5)))
            }
        }
        .contentShape(Rectangle())
        .gesture(SpatialTapGesture().onEnded { toque in
            guard esLaActual else { return }
            reproductor.saltar(mensaje.id, a: Double(toque.location.x / max(ancho, 1)))
        })
    }

    private func alternar() {
        guard let url else { return }
        reproductor.alternar(mensaje.id, url: url, titulo: BurbujaVoz.titulo(de: mensaje))
    }

    private func transcribir() {
        guard !transcribiendo else { return }
        transcribiendo = true
        Task {
            await almacen.transcribir(mensaje, en: chat)
            transcribiendo = false
        }
    }
}

/// **Lo dicho, palabra a palabra mientras suena** (`PalabrasAlSonar` del
/// movil): la que se oye va resaltada; tocar una lleva a ella. Sin los
/// tiempos de las palabras (notas de antes), el texto como siempre: vuelve a
/// pasarla a texto y los tendra.
struct TextoAlSonar: View {
    let audio: URL
    let transcripcion: String
    let id: String
    @ObservedObject private var r = ReproductorVoz.compartido
    @State private var parrafos: [ParrafoDeVoz] = []

    var body: some View {
        TimelineView(.animation(minimumInterval: 0.08, paused: !r.sonando)) { _ in
            Text(Self.texto(parrafos, ms: r.posicionMs))
                .fixedSize(horizontal: false, vertical: true)
        }
        .tint(Color.primary)
        .environment(\.openURL, OpenURLAction { u in
            guard u.scheme == "pindesk-voz", let ms = Int64(u.host() ?? "") else { return .systemAction }
            r.saltar(ms: ms - r.posicionMs)
            return .handled
        })
        .task(id: transcripcion) {
            let (a, t) = (audio.path, transcripcion)
            parrafos = await Task.detached(priority: .userInitiated) { parrafosDeLaVoz(audio: a, transcripcion: t) }.value
        }
        .onAppear { if parrafos.isEmpty { parrafos = parrafosDeLaVoz(audio: audio.path, transcripcion: transcripcion) } }
    }

    static func texto(_ parrafos: [ParrafoDeVoz], ms: Int64) -> AttributedString {
        var todo = AttributedString()
        for (i, p) in parrafos.enumerated() {
            if i > 0 { todo += AttributedString("\n\n") }
            var a = AttributedString(p.texto)
            let suena = palabraQueSuena(palabras: p.palabras, ms: ms).map(Int.init)
            for (k, w) in p.palabras.enumerated() {
                let ns = NSRange(location: Int(w.inicio), length: Int(w.fin) - Int(w.inicio))
                guard ns.length > 0, let r = Range(ns, in: p.texto), let x = AttributedString.Index(r.lowerBound, within: a),
                      let y = AttributedString.Index(r.upperBound, within: a) else { continue }
                a[x..<y].link = URL(string: "pindesk-voz://\(w.desdeMs)")
                if k == suena { a[x..<y].backgroundColor = Paleta.chat.enviar.opacity(0.45) }
            }
            todo += a
        }
        return todo
    }
}

/// **La barra de lo que suena, compacta** (Windows 713a0634, Android
/// 0.248, Mac bfea943, como TikTok): play o pausa, el titulo con el tiempo
/// debajo, la velocidad de un toque, el «⋯» y el aspa; debajo la raya fina.
///
/// **Con los gestos de Android** (`BarraCompactaDelReproductor.kt`): se
/// arrastra a lo ancho desde cualquier punto y avanza o retrocede lo que se
/// mueve el dedo —la raya se ensancha y una burbuja dice a donde ira—, y se va
/// al soltar; un toque en el titulo suena o para; mantenerlo abre el «⋯».
struct BarraReproductor: View {
    @ObservedObject private var r = ReproductorVoz.compartido
    @ObservedObject private var letra = LetraEnVivo.compartida
    /// Sin el aspa (quien la use tiene la suya).
    var conCerrar = true
    /// Lo que se arrastra fuera de la barra (a pantalla completa).
    var destinoDeFuera: Int64?
    /// La flotante: a lo alto se mueve de sitio (lo movido, y si se solto).
    var alMover: ((CGFloat, Bool) -> Void)?
    /// El gesto en marcha: de donde salio, si va a lo ancho y por donde iba.
    @State private var inicio: (punto: CGPoint, aLoAncho: Bool, ms: Int64)?
    /// Se pone a nil solo si el sistema corta el gesto.
    @GestureState private var arrastrando: CGPoint? = nil
    @State private var movido: Int64 = 0
    @State private var ancho: CGFloat = 1

    init(conCerrar: Bool = true, destinoDeFuera: Int64? = nil, alMover: ((CGFloat, Bool) -> Void)? = nil) {
        self.conCerrar = conCerrar
        self.destinoDeFuera = destinoDeFuera
        self.alMover = alMover
    }

    private var destino: Int64? {
        if arrastrando != nil, let i = inicio, i.aLoAncho { return movido }
        return destinoDeFuera
    }

    var body: some View {
        if r.hayAlgo {
            VStack(spacing: 3) {
                HStack(spacing: 4) {
                    boton(r.sonando ? "pause.fill" : "play.fill", r.sonando ? "Pausa" : "Escuchar", tam: 17) {
                        if r.sonando { r.pausar() } else { r.seguir() }
                    }
                    if !r.cola.isEmpty || !r.sonadas.isEmpty {
                        boton("backward.end.fill", "Anterior", tam: 12) { r.anterior() }
                        boton("forward.end.fill", "Siguiente", tam: 12) { r.siguiente() }
                            .disabled(r.cola.isEmpty)
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        Text(r.titulo).font(.system(size: 13, weight: .medium)).lineLimit(1).truncationMode(.middle)
                        TiempoReproductor(destino: destino)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                    .onTapGesture { if r.sonando { r.pausar() } else { r.seguir() } }
                    .contextMenu { opciones }
                    if letra.hay {
                        // Una cancion con su letra: en el sitio de la velocidad,
                        // que sigue en «⋯».
                        Button { VentanitaDeLetra.compartida.alternar() } label: {
                            Image(systemName: "music.note.list").font(.system(size: 18, weight: .medium)).foregroundStyle(Color.accentColor)
                                .frame(width: 44, height: 34).contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Letra")
                    } else {
                    // La velocidad se escribe: «1,5×» dice mas que un icono.
                    Button { r.poner(velocidad: abs(r.velocidad - 1) < 0.01 ? 1.5 : (abs(r.velocidad - 1.5) < 0.01 ? 2 : 1)) } label: {
                        Text(VozAlta.rotulo(r.velocidad))
                            .font(.system(size: 13, weight: .semibold).monospacedDigit())
                            .foregroundStyle(abs(r.velocidad - 1) > 0.01 ? Color.accentColor : Color.primary)
                            .frame(minWidth: 44, minHeight: 34)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Velocidad")
                    }
                    Menu { opciones } label: {
                        Image(systemName: "ellipsis").frame(width: 38, height: 34).contentShape(Rectangle())
                    }
                    .accessibilityLabel("Más")
                    if conCerrar { boton("xmark", "Cerrar", tam: 11) { r.parar() } }
                }
                PistaAvance(destino: destino)
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 5)
            .cristal(RoundedRectangle(cornerRadius: 16))
            .contentShape(RoundedRectangle(cornerRadius: 16))
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { ancho = max($0, 1) }
            .overlay(alignment: .topLeading) { burbuja }
            // Antes que los botones, pero solo si se arrastra: tocarlos sigue
            // siendo tocarlos.
            .highPriorityGesture(arrastre)
        }
    }

    private var arrastre: some Gesture {
        DragGesture(minimumDistance: 8)
            .updating($arrastrando) { v, estado, _ in estado = v.location }
            .onChanged { v in
                if inicio?.punto != v.startLocation {
                    let aLoAncho = abs(v.translation.width) >= abs(v.translation.height)
                    inicio = (v.startLocation, aLoAncho, r.posicionMs)
                    if aLoAncho { UISelectionFeedbackGenerator().selectionChanged() }
                }
                poner(v.translation, fin: false)
            }
            .onEnded { v in
                poner(v.translation, fin: true)
                inicio = nil
            }
    }

    private func poner(_ t: CGSize, fin: Bool) {
        guard let i = inicio else { return }
        if i.aLoAncho {
            movido = CuentasDeGestos.destino(inicioMs: i.ms, parte: Double(t.width / ancho), duracionMs: r.duracionMs)
            if fin { r.irA(ms: movido) }
        } else {
            alMover?(t.height, fin)
        }
    }

    /// A donde se ira, encima de la raya y por donde iria.
    @ViewBuilder private var burbuja: some View {
        if arrastrando != nil, let d = destino {
            let f = r.duracionMs > 0 ? CGFloat(d) / CGFloat(r.duracionMs) : 0
            Text(FormatoVoz.marca(ms: d))
                .font(.system(size: 15, weight: .semibold).monospacedDigit())
                .frame(width: 84, height: 32)
                .cristal()
                .offset(x: min(max(ancho * f - 42, 0), max(ancho - 84, 0)), y: -40)
                .allowsHitTesting(false)
        }
    }

    /// Lo del «⋯», y lo de mantener el titulo.
    @ViewBuilder private var opciones: some View {
        Button(Lengua.t("reproductor-atrasar-10")) { r.atras() }
        Button(Lengua.t("reproductor-adelantar-10")) { r.adelante() }
        Divider()
        ForEach(ReproductorVoz.velocidades.sorted(), id: \.self) { v in
            Button((abs(v - r.velocidad) < 0.01 ? "✓ " : "") + VozAlta.rotulo(v)) { r.poner(velocidad: v) }
        }
        // ↗ «Abrir con…» (Windows 0.25.20, Mac 77c068e3): con el
        // audio en disco, la hoja del sistema.
        if let url = r.url, url.isFileURL, FileManager.default.fileExists(atPath: url.path) {
            Divider()
            ShareLink(item: url) { Label(Lengua.t("abrir-con"), systemImage: "arrow.up.forward.app") }
        }
        Divider()
        Toggle(Lengua.t("reproductor-repetir"), isOn: $r.repetir)
        if !r.cola.isEmpty {
            Toggle(Lengua.t("reproductor-aleatorio"), isOn: $r.aleatorio)
            // La cola: lo que espera, para quitarlo.
            Section("En la cola (\(r.cola.count))") {
                ForEach(r.cola, id: \.id) { p in
                    Button(role: .destructive) { r.quitarDeLaCola(p.id) } label: {
                        Label(p.titulo.isEmpty ? p.url.lastPathComponent : p.titulo,
                              systemImage: "minus.circle")
                    }
                }
            }
        }
    }

    private func boton(_ simbolo: String, _ ayuda: String, tam: CGFloat, _ accion: @escaping () -> Void) -> some View {
        Button(action: accion) {
            Image(systemName: simbolo).font(.system(size: tam + 2)).frame(width: 38, height: 34)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(ayuda)
    }
}

/// «0:07 / 1:24», al dia mientras suena.
struct TiempoReproductor: View {
    @ObservedObject private var r = ReproductorVoz.compartido
    /// Arrastrando: el momento al que se ira.
    var destino: Int64?

    init(destino: Int64? = nil) { self.destino = destino }

    var body: some View {
        Group {
            if r.sonando {
                TimelineView(.periodic(from: .now, by: 0.25)) { _ in Text(texto) }
            } else {
                Text(texto)
            }
        }
        .font(.caption.monospacedDigit())
        .foregroundStyle(.secondary)
    }

    private var texto: String { "\(FormatoVoz.marca(ms: destino ?? r.posicionMs)) / \(FormatoVoz.marca(ms: r.duracionMs))" }
}

/// La raya de avance: fina y, con el dedo arrastrando, gorda (el gesto es de
/// la barra entera).
struct PistaAvance: View {
    @ObservedObject private var r = ReproductorVoz.compartido
    var destino: Int64?

    init(destino: Int64? = nil) { self.destino = destino }

    var body: some View {
        GeometryReader { g in
            if r.sonando, destino == nil {
                TimelineView(.animation(minimumInterval: 0.1, paused: false)) { _ in linea(g.size.width) }
            } else {
                linea(g.size.width)
            }
        }
        .frame(height: 12)
        .animation(.easeOut(duration: 0.12), value: destino != nil)
        .accessibilityElement()
        .accessibilityLabel("Ir a un punto")
        .accessibilityValue(FormatoVoz.marca(ms: r.posicionMs))
        .accessibilityAdjustableAction { d in
            if d == .increment { r.adelante() } else { r.atras() }
        }
    }

    private var fraccion: CGFloat {
        guard let destino else { return CGFloat(r.fraccion) }
        return CGFloat(ReproductorVoz.fraccion(posicionMs: destino, duracionMs: r.duracionMs))
    }

    private func linea(_ ancho: CGFloat) -> some View {
        let alto: CGFloat = destino == nil ? 3 : 9
        return ZStack(alignment: .leading) {
            Capsule().fill(Color.secondary.opacity(0.3)).frame(height: alto)
            Capsule().fill(Paleta.chat.enviar).frame(width: max(ancho * fraccion, 0), height: alto)
        }
        .frame(height: 12)
    }
}
