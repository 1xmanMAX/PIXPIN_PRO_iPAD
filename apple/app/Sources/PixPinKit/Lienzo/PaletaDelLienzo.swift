// **Los colores del lienzo** (el usuario, 27-dic-2026): una paleta ya puesta, a
// la vista y de un toque; cada color se cambia por otro (con el lapiz o
// manteniendolo pulsado), los favoritos aparte, y para elegir uno nuevo, la rueda:
// un solo gesto da el tono y lo vivo que es.

import PixPinCore
import SwiftUI
import UIKit

/// Lo que recuerda este aparato: la paleta de la tinta, la de los fondos y los
/// favoritos.
@MainActor
final class PaletaDelLienzo: ObservableObject {
    static let compartida = PaletaDelLienzo(UserDefaults.standard)

    /// La de fabrica: tintas que se leen en papel claro y en papel oscuro, del
    /// mismo peso entre si.
    nonisolated static let deTrazo: [(String, UInt32)] = [
        ("Tinta", 0x1E1E1E), ("Rojo", 0xE5484D), ("Naranja", 0xF76B15), ("Ámbar", 0xFFB224), ("Verde", 0x30A46C), ("Turquesa", 0x12A594),
        ("Gris", 0x6B7280), ("Celeste", 0x0EA5E9), ("Azul", 0x3E63DD), ("Violeta", 0x8E4EC6), ("Rosa", 0xE93D82), ("Marrón", 0x9A6B4F),
    ]
    /// Los mismos, claros, para rellenar.
    nonisolated static let deFondo: [(String, UInt32)] = [
        ("Blanco", 0xFFFFFF), ("Rojo claro", 0xFFD1D3), ("Naranja claro", 0xFFDCC3), ("Ámbar claro", 0xFFECB8), ("Verde claro", 0xC4EDD6),
        ("Turquesa claro", 0xBFEDE6), ("Gris claro", 0xE5E7EB), ("Celeste claro", 0xC4E9FB), ("Azul claro", 0xD0DBFB), ("Violeta claro", 0xE7D3F5),
        ("Rosa claro", 0xFBD0E1), ("Arena", 0xEBDDD2),
    ]
    nonisolated static let maximoDeFavoritos = 12

    @Published private(set) var trazos: [ColorEstilo]
    @Published private(set) var fondos: [ColorEstilo]
    @Published private(set) var favoritos: [ColorEstilo]
    private let guardado: UserDefaults

    init(_ guardado: UserDefaults) {
        self.guardado = guardado
        func leer(_ k: String) -> [ColorEstilo]? {
            guardado.stringArray(forKey: "pindesk.lienzo.\(k)")?.compactMap { leerCodigoDeColor(escrito: $0)?.color }
        }
        let t = leer("trazos"), f = leer("fondos")
        trazos = t?.count == Self.deTrazo.count ? t! : Self.deTrazo.map { OpcionesEstiloLienzo.hex($0.1) }
        fondos = f?.count == Self.deFondo.count ? f! : Self.deFondo.map { OpcionesEstiloLienzo.hex($0.1) }
        favoritos = leer("favoritos") ?? []
    }

    private func guardar(_ k: String, _ v: [ColorEstilo]) {
        guardado.set(v.map { escribirCodigoDeColor(color: $0, opacidad: 1) }, forKey: "pindesk.lienzo.\(k)")
    }

    /// Cambia el color `i` de la paleta.
    func poner(_ c: ColorEstilo, en i: Int, fondo: Bool) {
        if fondo {
            guard fondos.indices.contains(i) else { return }
            fondos[i] = c
            guardar("fondos", fondos)
        } else {
            guard trazos.indices.contains(i) else { return }
            trazos[i] = c
            guardar("trazos", trazos)
        }
    }

    func esFavorito(_ c: ColorEstilo) -> Bool { favoritos.contains { OpcionesEstiloLienzo.igual($0, c) } }

    /// Lo pone delante, o lo quita si ya estaba.
    func alternarFavorito(_ c: ColorEstilo) {
        if esFavorito(c) {
            favoritos.removeAll { OpcionesEstiloLienzo.igual($0, c) }
        } else {
            favoritos = Array(([c] + favoritos).prefix(Self.maximoDeFavoritos))
        }
        guardar("favoritos", favoritos)
    }

    /// Si se cambio algun color, para ofrecer volver.
    func cambiada(fondo: Bool) -> Bool {
        let (ahora, fabrica) = fondo ? (fondos, Self.deFondo) : (trazos, Self.deTrazo)
        return zip(ahora, fabrica).contains { !OpcionesEstiloLienzo.igual($0, OpcionesEstiloLienzo.hex($1.1)) }
    }

    func volver(fondo: Bool) {
        if fondo {
            fondos = Self.deFondo.map { OpcionesEstiloLienzo.hex($0.1) }
            guardado.removeObject(forKey: "pindesk.lienzo.fondos")
        } else {
            trazos = Self.deTrazo.map { OpcionesEstiloLienzo.hex($0.1) }
            guardado.removeObject(forKey: "pindesk.lienzo.trazos")
        }
    }

    /// Como se llama (para quien no lo ve): el de fabrica o su codigo.
    func nombre(_ c: ColorEstilo?, fondo: Bool) -> String {
        guard let c else { return "Transparente" }
        return (fondo ? Self.deFondo : Self.deTrazo).first { OpcionesEstiloLienzo.igual(OpcionesEstiloLienzo.hex($0.1), c) }?.0
            ?? escribirCodigoDeColor(color: c, opacidad: 1)
    }
}

/// La paleta a la vista: seis por fila, los favoritos debajo, y al final la
/// rueda y el lapiz de cambiar colores.
struct TableroDeColores: View {
    @ObservedObject var paleta: PaletaDelLienzo
    let fondo: Bool
    let actual: ColorEstilo?
    let tema: TemaBarraLienzo
    /// `nil`: sin fondo.
    let elegir: (ColorEstilo?) -> Void
    /// La rueda: para un color suelto (`nil`) o para cambiar el de la paleta.
    let editar: (Int?) -> Void
    @State private var cambiando = false

    private static let lado: CGFloat = 40
    private var colores: [ColorEstilo] { fondo ? paleta.fondos : paleta.trazos }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            rejilla(Array(colores.enumerated())) { i, c in
                bola(c, marcada: !cambiando && OpcionesEstiloLienzo.igual(c, actual))
                    .overlay {
                        if cambiando {
                            Image(systemName: "pencil").font(.system(size: 13, weight: .bold))
                                .foregroundStyle(marcaClaraSobre(fondo: c) ? Color.white : Color.black)
                        }
                    }
                    .onTapGesture { if cambiando { editar(i) } else { elegir(c) } }
                    .onLongPressGesture(minimumDuration: 0.35) { editar(i) }
                    .accessibilityHint(cambiando ? "Cambiar este color" : "Mantén pulsado para cambiarlo")
            }
            if !paleta.favoritos.isEmpty {
                Rectangle().fill(tema.icono.opacity(0.15)).frame(height: 1).padding(.horizontal, 6)
                rejilla(Array(paleta.favoritos.enumerated())) { _, c in
                    bola(c, marcada: !cambiando && OpcionesEstiloLienzo.igual(c, actual))
                        .overlay(alignment: .topTrailing) {
                            if cambiando {
                                Image(systemName: "minus.circle.fill").font(.system(size: 15))
                                    .symbolRenderingMode(.palette).foregroundStyle(.white, .red)
                            }
                        }
                        .onTapGesture { if cambiando { paleta.alternarFavorito(c) } else { elegir(c) } }
                        .accessibilityHint(cambiando ? "Quitar de favoritos" : "Favorito")
                }
            }
            HStack(spacing: 4) {
                if fondo {
                    Button { elegir(nil) } label: { BolaDeColor(color: nil, lado: 28, marcada: actual == nil, tema: tema).frame(width: Self.lado, height: Self.lado) }
                        .accessibilityLabel("Transparente")
                }
                Button { editar(nil) } label: {
                    Circle().fill(AngularGradient(colors: RuedaDeColor.tonos, center: .center)).frame(width: 28, height: 28)
                        .overlay(Circle().fill(.white).frame(width: 9, height: 9))
                        .frame(width: Self.lado, height: Self.lado)
                }
                .accessibilityLabel("Otro color")
                if let actual {
                    let si = paleta.esFavorito(actual)
                    boton(si ? "heart.fill" : "heart", si ? "Quitar de favoritos" : "Guardar en favoritos", puesto: si) { paleta.alternarFavorito(actual) }
                }
                Spacer(minLength: 0)
                if cambiando, paleta.cambiada(fondo: fondo) {
                    boton("arrow.counterclockwise", "Volver a los colores de fábrica") { paleta.volver(fondo: fondo) }
                }
                boton(cambiando ? "checkmark" : "pencil", cambiando ? "Listo" : "Cambiar los colores", puesto: cambiando) {
                    withAnimation(.easeOut(duration: 0.15)) { cambiando.toggle() }
                }
            }
            .buttonStyle(.plain)
        }
        .padding(8)
        .frame(width: Self.lado * 6 + 16)
    }

    private func rejilla<V: View>(_ v: [(offset: Int, element: ColorEstilo)], @ViewBuilder _ una: @escaping (Int, ColorEstilo) -> V) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.fixed(Self.lado), spacing: 0), count: 6), alignment: .leading, spacing: 0) {
            ForEach(v, id: \.offset) { i, c in una(i, c) }
        }
    }

    private func bola(_ c: ColorEstilo, marcada: Bool) -> some View {
        BolaDeColor(color: c, lado: 28, marcada: marcada, tema: tema)
            .frame(width: Self.lado, height: Self.lado)
            .contentShape(Rectangle())
            .accessibilityElement()
            .accessibilityLabel(paleta.nombre(c, fondo: fondo))
            .accessibilityAddTraits(marcada ? [.isButton, .isSelected] : .isButton)
    }

    private func boton(_ s: String, _ nombre: String, puesto: Bool = false, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            Image(systemName: s).font(.system(size: 17, weight: .medium))
                .foregroundStyle(puesto ? tema.activoIcono : tema.icono)
                .frame(width: 34, height: 34)
                .background(puesto ? tema.activoFondo : Color.clear, in: RoundedRectangle(cornerRadius: 10))
                .frame(width: Self.lado, height: Self.lado)
                .contentShape(Rectangle())
        }
        .accessibilityLabel(nombre)
    }
}

/// **La rueda**: alrededor, el tono; del centro (blanco) al borde, lo vivo.
struct RuedaDeColor: View {
    let hsv: ColorHsv
    let lado: CGFloat
    let mover: (_ tono: Float, _ viveza: Float) -> Void
    let soltar: () -> Void

    static let tonos: [Color] = (0 ... 12).map { Color(hue: Double($0) / 12, saturation: 1, brightness: 1) }

    /// El tono (0 a 360) y la viveza (0 a 1) de un punto respecto del centro.
    nonisolated static func color(en p: CGPoint, radio: CGFloat) -> (tono: Float, viveza: Float) {
        let g = atan2(p.y, p.x) * 180 / .pi
        return (Float(g < 0 ? g + 360 : g), Float(min(hypot(p.x, p.y) / max(radio, 1), 1)))
    }

    nonisolated static func punto(tono: Float, viveza: Float, radio: CGFloat) -> CGPoint {
        let a = CGFloat(tono) * .pi / 180
        return CGPoint(x: cos(a) * radio * CGFloat(viveza), y: sin(a) * radio * CGFloat(viveza))
    }

    var body: some View {
        let radio = lado / 2
        let p = Self.punto(tono: hsv.h, viveza: hsv.s, radio: radio)
        ZStack {
            Circle().fill(AngularGradient(colors: Self.tonos, center: .center))
            Circle().fill(RadialGradient(colors: [.white, .white.opacity(0)], center: .center, startRadius: 0, endRadius: radio))
            // Lo oscuro que esta puesto, tambien en la rueda, pero que siempre se
            // distingan los colores (y con negro, enteros: al elegir se aclara).
            Circle().fill(.black.opacity(hsv.v < 0.15 ? 0 : min(1 - Double(hsv.v), 0.55)))
            Circle().fill(OpcionesEstiloLienzo.color(colorDeHsv(valor: hsv)))
                .overlay(Circle().strokeBorder(.white, lineWidth: 3))
                .shadow(color: .black.opacity(0.35), radius: 3, y: 1)
                .frame(width: 32, height: 32)
                .offset(x: p.x, y: p.y)
        }
        .frame(width: lado, height: lado)
        .contentShape(Circle())
        .gesture(DragGesture(minimumDistance: 0)
            .onChanged { g in
                let c = Self.color(en: CGPoint(x: g.location.x - radio, y: g.location.y - radio), radio: radio)
                mover(c.tono, c.viveza)
            }
            .onEnded { _ in soltar() })
        .accessibilityElement()
        .accessibilityLabel("Rueda de color")
        .accessibilityValue(escribirCodigoDeColor(color: colorDeHsv(valor: hsv), opacidad: 1))
    }
}

/// **Elegir un color**: la rueda, claro u oscuro, la opacidad, el codigo, el
/// cuentagotas, los favoritos y los recientes. Cada arrastre es un solo paso de
/// deshacer (`empezar/arrastrar/terminarArrastreDeEstilo`).
struct SelectorColorAvanzado: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    let actual: ColorEstilo?
    let tema: TemaBarraLienzo
    /// El mando que cambia: el trazo o el fondo.
    let mando: (ColorEstilo) -> CambioDeEstilo
    /// Cambiando un color de la paleta: donde se guarda.
    var hueco: ((ColorEstilo) -> Void)?

    @ObservedObject private var paleta = PaletaDelLienzo.compartida
    @State private var hsv = ColorHsv(h: 0, s: 0, v: 1)
    @State private var codigo = ""
    @State private var recientes: [ColorEstilo] = []
    @State private var arrastrando = false

    private let ancho: CGFloat = 252
    private var ahora: ColorEstilo { colorDeHsv(valor: hsv) }

    var body: some View {
        VStack(spacing: 14) {
            RuedaDeColor(hsv: hsv, lado: 224) { h, s in
                empezar()
                // Desde el negro no se veria nada: se aclara al elegir tono.
                hsv = ColorHsv(h: h, s: s, v: hsv.v < 0.15 ? 1 : hsv.v)
                aplicar(ahora)
            } soltar: { terminar() }
            tira {
                LinearGradient(colors: [.black, OpcionesEstiloLienzo.color(colorDeHsv(valor: ColorHsv(h: hsv.h, s: hsv.s, v: 1)))],
                               startPoint: .leading, endPoint: .trailing)
            } marca: { CGFloat(hsv.v) } mover: { x in
                hsv = ColorHsv(h: hsv.h, s: hsv.s, v: x)
                aplicar(ahora)
            }
            .accessibilityLabel("Claro u oscuro")
            tira {
                ZStack {
                    Damero()
                    LinearGradient(colors: [OpcionesEstiloLienzo.color(ahora).opacity(0), OpcionesEstiloLienzo.color(ahora)],
                                   startPoint: .leading, endPoint: .trailing)
                }
            } marca: { CGFloat(modelo.estilo.opacidad) } mover: { x in
                modelo.arrastrarEstilo(.opacidad(valor: opacidadEnPasos(x: x)))
            }
            .accessibilityLabel("Opacidad")
            HStack(spacing: 8) {
                RoundedRectangle(cornerRadius: 9, style: .continuous).fill(OpcionesEstiloLienzo.color(ahora))
                    .frame(width: 34, height: 34)
                    .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(Color.primary.opacity(0.2)))
                TextField("#RRGGBB", text: $codigo)
                    .textFieldStyle(.roundedBorder)
                    .font(.system(size: 14, design: .monospaced))
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.characters)
                    .submitLabel(.done)
                    .onSubmit(aplicarCodigo)
                // El cuentagotas: en iOS lo trae el selector del sistema (no hay
                // otro para tomar un color de la pantalla).
                ColorPicker(Lengua.t("comando-cuentagotas"), selection: Binding(
                    get: { OpcionesEstiloLienzo.color(ahora) },
                    set: { nuevo in
                        guard var c = OpcionesEstiloLienzo.estilo(de: nuevo) else { return }
                        c.a = 1
                        elegir(c)
                    }), supportsOpacity: false)
                    .labelsHidden()
                    .frame(width: 30, height: 30)
                Button { paleta.alternarFavorito(ahora) } label: {
                    Image(systemName: paleta.esFavorito(ahora) ? "heart.fill" : "heart").font(.system(size: 20))
                        .foregroundStyle(paleta.esFavorito(ahora) ? Color.red : Color.primary)
                        .frame(width: 34, height: 34).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(paleta.esFavorito(ahora) ? "Quitar de favoritos" : "Guardar en favoritos")
            }
            if hueco == nil {
                fila("Favoritos", paleta.favoritos)
                fila(Lengua.t("lienzo-panel-recientes"), recientes)
            }
        }
        .padding(16)
        .frame(width: ancho + 32)
        .onAppear {
            hsv = hsvDeColor(color: actual, tonoRecordado: nil)
            codigo = actual.map { escribirCodigoDeColor(color: $0, opacidad: 1) } ?? ""
            recientes = modelo.nucleo?.lienzoColoresRecientes() ?? []
        }
    }

    @ViewBuilder private func fila(_ titulo: String, _ colores: [ColorEstilo]) -> some View {
        if !colores.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
                Text(titulo).font(.system(size: 12, weight: .medium)).foregroundStyle(.secondary)
                ScrollView(.horizontal) {
                    HStack(spacing: 10) {
                        ForEach(Array(colores.enumerated()), id: \.offset) { _, c in
                            Button { elegir(c) } label: {
                                BolaDeColor(color: c, lado: 28, marcada: OpcionesEstiloLienzo.igual(c, ahora), tema: tema)
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel(paleta.nombre(c, fondo: false))
                        }
                    }
                    .padding(5)
                }
                .scrollIndicators(.hidden)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    /// Una tira con su bola, que se arrastra.
    private func tira(@ViewBuilder fondo: () -> some View, marca: @escaping () -> CGFloat, mover: @escaping (Float) -> Void) -> some View {
        let alto: CGFloat = 28
        return ZStack(alignment: .leading) {
            fondo().frame(width: ancho, height: alto).clipShape(Capsule())
                .overlay(Capsule().strokeBorder(Color.primary.opacity(0.12)))
            Circle().strokeBorder(.white, lineWidth: 4).shadow(color: .black.opacity(0.35), radius: 2, y: 1)
                .frame(width: alto, height: alto)
                .offset(x: min(max(marca(), 0), 1) * (ancho - alto))
        }
        .frame(width: ancho, height: alto)
        .contentShape(Rectangle())
        .gesture(DragGesture(minimumDistance: 0)
            .onChanged { g in
                empezar()
                mover(Float(min(max((g.location.x - alto / 2) / (ancho - alto), 0), 1)))
            }
            .onEnded { _ in terminar() })
        .accessibilityElement()
    }

    private func empezar() {
        guard !arrastrando else { return }
        arrastrando = true
        modelo.empezarArrastreDeEstilo()
    }

    private func terminar() {
        guard arrastrando else { return }
        arrastrando = false
        modelo.terminarArrastreDeEstilo()
        apuntar(ahora)
    }

    private func aplicar(_ c: ColorEstilo) {
        codigo = escribirCodigoDeColor(color: c, opacidad: 1)
        modelo.arrastrarEstilo(mando(c))
    }

    /// Un color de una vez (un reciente, el codigo, el cuentagotas): su paso.
    private func elegir(_ c: ColorEstilo) {
        hsv = hsvDeColor(color: c, tonoRecordado: hsv.h)
        codigo = escribirCodigoDeColor(color: c, opacidad: 1)
        modelo.cambiarEstilo(mando(c))
        apuntar(c)
    }

    private func apuntar(_ c: ColorEstilo) {
        hueco?(c)
        if let r = modelo.nucleo?.apuntarColorReciente(color: c) { recientes = r }
    }

    private func aplicarCodigo() {
        guard let leido = leerCodigoDeColor(escrito: codigo) else {
            codigo = limpiarCodigoDeColor(escrito: codigo)
            return
        }
        elegir(leido.color)
        if let o = leido.opacidad { modelo.cambiarEstilo(.opacidad(valor: o)) }
    }
}
