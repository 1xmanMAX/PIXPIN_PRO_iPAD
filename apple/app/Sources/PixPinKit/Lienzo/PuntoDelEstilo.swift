// **El punto del estilo** (Android `ui/PuntoDeEstilo.kt` y su panel lateral,
// Windows fc686a43, Mac c60f45b), el mismo en el lienzo y en todos los
// visores, en el iPhone y en el iPad (el usuario, 24-dic):
//
// - un punto en el canto izquierdo con el color de ahora, del tamaño de su
//   grosor; **un toque** despliega las propiedades y otro las recoge;
// - **mantener y arrastrar** desde el abre un abanico de colores: soltar
//   sobre uno lo elige; soltar cerca del punto no cambia nada; «…», el
//   selector entero;
// - desplegado, un boton por propiedad que ensena lo que hay puesto. Sus
//   opciones salen en fila hacia el lienzo: se toca una, o se arrastra desde
//   el boton hasta ella en un solo gesto.

import PixPinCore
import SwiftUI
import UIKit

/// Cada propiedad del estilo.
enum MandoDeEstilo: Int, CaseIterable, Identifiable {
    case trazo, formaSerie, letra, tamano, cara, alineacion, grosor, opacidad, flecha, linea, pulso, fondo, relleno, esquinas

    init(_ m: MandoDelEstilo) {
        self = switch m {
        case .trazo: .trazo
        case .grosor: .grosor
        case .opacidad: .opacidad
        case .linea: .linea
        case .rugosidad: .pulso
        case .fondo: .fondo
        case .relleno: .relleno
        case .esquinas: .esquinas
        case .tipoFlecha: .flecha
        case .letra: .letra
        case .tamano: .tamano
        case .cara: .cara
        case .alineacion: .alineacion
        case .formaSerie: .formaSerie
        }
    }

    /// Los que abren la paleta.
    var esColor: Bool { self == .trazo || self == .fondo }

    /// Los que van con una barra que se arrastra.
    var esBarra: Bool { self == .opacidad || self == .grosor || self == .tamano }

    var id: Int { rawValue }

    var nombre: String {
        switch self {
        case .trazo: "Color"
        case .grosor: "Grosor"
        case .opacidad: "Opacidad"
        case .linea: "Estilo de línea"
        case .pulso: "Trazo a mano"
        case .fondo: "Color de fondo"
        case .relleno: "Relleno"
        case .esquinas: "Esquinas"
        case .flecha: "Tipo de flecha"
        case .letra: "Tipo de letra"
        case .tamano: "Tamaño de letra"
        case .cara: "Negrita, cursiva y tachado"
        case .alineacion: "Alineación"
        case .formaSerie: "Forma del número"
        }
    }
}

/// Las cuentas del punto: lo que mide y donde cae cada cosa.
enum MedidasDelPunto {
    static let punto: CGFloat = 46
    /// El lado de cada propiedad con sitio de sobra, y lo minimo.
    static let mando: CGFloat = 44
    static let mandoMinimo: CGFloat = 26
    /// Cada opcion de la fila.
    static let opcion: CGFloat = 38
    static let margen: CGFloat = 10
    /// De la columna a la fila de opciones.
    static let hueco: CGFloat = 10

    // El abanico.
    static let radio: CGFloat = 94
    static let bola: CGFloat = 36
    static let colores = 5
    private static let desde: Double = -62, hasta: Double = 82

    /// Donde cae cada uno de los `n`, desde el centro del punto.
    static func sitios(_ n: Int) -> [CGPoint] {
        (0 ..< n).map { i in
            let g = n == 1 ? 0 : desde + (hasta - desde) * Double(i) / Double(n - 1)
            let a = g * .pi / 180
            return CGPoint(x: cos(a) * radio, y: sin(a) * radio)
        }
    }

    /// El que se senala con el dedo en `d` (desde el centro): basta con ir
    /// hacia el. Cerca del punto, ninguno.
    static func cual(_ d: CGPoint, de n: Int) -> Int? {
        guard n > 0, hypot(d.x, d.y) > radio * 0.45 else { return nil }
        let g = atan2(d.y, d.x) * 180 / .pi
        let paso = n == 1 ? 40 : (hasta - desde) / Double(n - 1)
        let i = n == 1 ? 0 : Int(((g - desde) / paso).rounded())
        guard (0 ..< n).contains(i), abs(g - (desde + paso * Double(i))) <= max(paso / 2, 20) else { return nil }
        return i
    }

    /// **Las barras van por razones y no por cifras**: de 1 a 2 se nota tanto
    /// como de 20 a 40. De 0 a 1, y al reves.
    static func deBarra(_ x: Double, _ r: ClosedRange<Double>) -> Double {
        r.lowerBound * pow(r.upperBound / r.lowerBound, min(1, max(0, x)))
    }

    static func aBarra(_ v: Double, _ r: ClosedRange<Double>) -> Double {
        log(min(r.upperBound, max(r.lowerBound, v)) / r.lowerBound) / log(r.upperBound / r.lowerBound)
    }

    /// El grosor, en la medida de las figuras; a la vista, por `aLaVista`.
    static let grosores: ClosedRange<Double> = 0.2 ... 40
    static let aLaVista = 4.25 / 2
    static let letras: ClosedRange<Double> = 6 ... 240

    /// Lo alto de cada propiedad si solo hay `sitio` para `n` y el punto.
    static func mando(sitio: CGFloat, cuantos n: Int) -> CGFloat {
        min(mando, max(mandoMinimo, ((sitio - punto - 14) / CGFloat(max(1, n))).rounded(.down)))
    }

    /// La opcion bajo el dedo en `x` (desde el borde izquierdo de la fila).
    static func opcion(_ x: CGFloat, de n: Int) -> Int? {
        guard x >= -hueco / 2 else { return nil }
        return min(n - 1, max(0, Int(x / opcion)))
    }
}

struct EstiloEnSuPunto: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    /// Lo que hay de alto, y lo que ocupan las barras de arriba y de abajo.
    let alto: CGFloat
    let arriba: CGFloat
    let abajo: CGFloat

    /// El abanico abierto, y el que se senala.
    @State private var abanico: [ColorEstilo]?
    @State private var senalado: Int?
    /// La propiedad con sus opciones a la vista, y la que va bajo el dedo.
    @State private var abierto: MandoDeEstilo?
    @State private var bajoElDedo: Int?
    /// La barra que se esta arrastrando.
    @State private var moviendo = false
    /// El selector entero: del trazo o del fondo.
    @State private var entero: MandoDeEstilo? {
        didSet { if entero == nil { hueco = nil } }
    }
    /// El color de la paleta que se esta cambiando.
    @State private var hueco: Int?
    @ObservedObject private var paleta = PaletaDelLienzo.compartida

    private typealias M = MedidasDelPunto
    private typealias O = OpcionesEstiloLienzo
    private var estilo: EstiloLienzo { modelo.estilo }
    private var plegado: Bool { modelo.panelEscondido }

    private var mandos: [MandoDeEstilo] {
        // Solo lo que va con lo que se tiene en la mano; y sin fondo no hay
        // nada que rayar.
        modelo.mandos.map(MandoDeEstilo.init).filter { $0 != .relleno || estilo.fondo != nil || modelo.herramienta == "relleno" }
    }

    var body: some View {
        let tema = TemaBarraLienzo.de(modelo)
        let sitio = alto - arriba - abajo
        // Siempre con la misma cuenta: el punto no se mueve al desplegar.
        let cuantos = max(8, mandos.count)
        let lado = M.mando(sitio: sitio, cuantos: cuantos)
        let todo = M.punto + 14 + lado * CGFloat(cuantos)
        let y = arriba + max(4, (sitio - todo) / 2)
        VStack(alignment: .leading, spacing: 6) {
            punto(tema).zIndex(2)
            if !plegado {
                columna(tema, lado: lado)
                    .transition(.scale(scale: 0.2, anchor: .top).combined(with: .opacity))
            }
        }
        .padding(.leading, M.margen)
        .padding(.top, y)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .animation(.spring(duration: 0.28, bounce: 0.18), value: plegado)
        .animation(.easeOut(duration: 0.14), value: abierto)
        .sensoryFeedback(.selection, trigger: senalado) { _, n in n != nil }
        .sensoryFeedback(.selection, trigger: bajoElDedo) { _, n in n != nil }
        .onChange(of: plegado) { _, si in if si { abierto = nil } }
        .onChange(of: modelo.herramienta) { _, _ in abierto = nil }
        .onAppear {
            // Las capturas (`-PixPinModo estilo`).
            let modo = UserDefaults.standard.string(forKey: "PixPinModo")
            if let modo, modelo.nucleo != nil { MuestrasDelEstilo.poner(modo, en: modelo) { abierto = $0 } }
            if modo == "rueda" { DispatchQueue.main.asyncAfter(deadline: .now() + 1) { entero = .trazo } }
            guard modo == "estilo" else { return }
            modelo.panelEscondido = false
            DispatchQueue.main.async { abierto = .trazo }
        }
    }

    // MARK: El punto

    private func punto(_ tema: TemaBarraLienzo) -> some View {
        let dentro = min(M.punto - 12, max(12, CGFloat(Double(estilo.grosorLibre) * M.aLaVista) + 6))
        let c = OpcionesEstiloLienzo.color(estilo.trazo)
        return ZStack {
            Circle().fill(.regularMaterial)
            Circle().fill(c)
                .frame(width: plegado ? dentro : M.punto - 12, height: plegado ? dentro : M.punto - 12)
                .overlay(Circle().strokeBorder(Color.white.opacity(0.85), lineWidth: 2))
            if !plegado {
                Image(systemName: "xmark").font(.system(size: 14, weight: .bold))
                    .foregroundStyle(marcaClaraSobre(fondo: estilo.trazo) ? Color.white : Color.black)
            }
        }
        .frame(width: M.punto, height: M.punto)
        .shadow(color: .black.opacity(0.18), radius: 6, y: 2)
        .contentShape(Circle())
        .gesture(gestoDelPunto)
        .overlay { if let abanico { elAbanico(abanico) } }
        .popover(isPresented: Binding(get: { entero != nil }, set: { if !$0 { entero = nil } }), arrowEdge: .leading) {
            let de = entero == .fondo ? paleta.fondos : paleta.trazos
            SelectorColorAvanzado(modelo: modelo, actual: hueco.flatMap { de[safe: $0] } ?? (entero == .fondo ? estilo.fondo : estilo.trazo), tema: tema,
                                  mando: { [entero] c in entero == .fondo ? .fondo(color: c) : .trazo(color: c) },
                                  hueco: hueco.map { h in { [entero] c in PaletaDelLienzo.compartida.poner(c, en: h, fondo: entero == .fondo) } })
                .presentationCompactAdaptation(.popover)
        }
        .accessibilityElement()
        .accessibilityLabel(plegado ? "Color, grosor y más" : "Recoger el estilo")
        .accessibilityHint("Mantén pulsado y arrastra para cambiar de color")
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { modelo.panelEscondido.toggle() }
    }

    private var gestoDelPunto: some Gesture {
        DragGesture(minimumDistance: 0)
            .onChanged { v in
                if abanico == nil, hypot(v.translation.width, v.translation.height) > 8 {
                    // Los favoritos primero y, detras, los de la paleta.
                    let p = PaletaDelLienzo.compartida
                    let todos = p.favoritos + p.trazos.filter { c in !p.favoritos.contains { OpcionesEstiloLienzo.igual($0, c) } }
                    abanico = Array(todos.filter { !OpcionesEstiloLienzo.igual($0, estilo.trazo) }.prefix(M.colores))
                    abierto = nil
                }
                guard let abanico else { return }
                senalado = M.cual(CGPoint(x: v.location.x - M.punto / 2, y: v.location.y - M.punto / 2),
                                  de: abanico.count + 1)
            }
            .onEnded { _ in
                let (colores, i) = (abanico, senalado)
                abanico = nil
                senalado = nil
                guard let colores else {
                    modelo.panelEscondido.toggle()
                    return
                }
                guard let i else { return }
                if i < colores.count {
                    modelo.cambiarEstilo(.trazo(color: colores[i]))
                    _ = modelo.nucleo?.apuntarColorReciente(color: colores[i])
                } else {
                    entero = .trazo
                }
            }
    }

    /// Los colores alrededor del punto, y «…» al final.
    private func elAbanico(_ colores: [ColorEstilo]) -> some View {
        let sitios = M.sitios(colores.count + 1)
        return ZStack {
            ForEach(sitios.indices, id: \.self) { i in
                ZStack {
                    if i < colores.count {
                        Circle().fill(OpcionesEstiloLienzo.color(colores[i]))
                    } else {
                        Circle().fill(.regularMaterial)
                        Image(systemName: "ellipsis").font(.system(size: 15, weight: .bold))
                    }
                }
                .overlay(Circle().strokeBorder(Color.white, lineWidth: senalado == i ? 3.5 : 2))
                .frame(width: M.bola, height: M.bola)
                .shadow(color: .black.opacity(0.25), radius: 4, y: 1)
                .scaleEffect(senalado == i ? 1.4 : 1)
                .offset(x: sitios[i].x, y: sitios[i].y)
            }
        }
        .frame(width: M.punto, height: M.punto)
        .animation(.spring(duration: 0.18), value: senalado)
        .transition(.scale(scale: 0.3).combined(with: .opacity))
        .allowsHitTesting(false)
    }

    // MARK: Las propiedades

    private func columna(_ tema: TemaBarraLienzo, lado: CGFloat) -> some View {
        let lista = mandos
        return VStack(spacing: 0) {
            ForEach(lista) { m in boton(m, tema: tema, lado: lado) }
            // Lo elegido, a la biblioteca de figuras.
            if modelo.hayElegidos, modelo.nucleo != nil, modelo.editorFuera == nil {
                Button { modelo.guardarComoFigura() } label: {
                    Image(systemName: "rectangle.stack.badge.plus").font(.system(size: 16)).foregroundStyle(tema.icono)
                        .frame(width: M.punto - 6, height: lado).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Guardar en figuras")
            }
        }
        .padding(3)
        .modifier(IslaLienzo(tema: tema))
        .overlay(alignment: .topLeading) {
            if let m = abierto, let i = lista.firstIndex(of: m) {
                fila(m, tema: tema)
                    .fixedSize()
                    // Centrada con su boton (las letras, desde arriba).
                    .frame(height: lado, alignment: m == .letra || m.esColor ? .top : .center)
                    .offset(x: M.punto + M.hueco, y: 3 + lado * CGFloat(i))
                    .transition(.scale(scale: 0.5, anchor: .leading).combined(with: .opacity))
            }
        }
    }

    /// Un boton: dentro, lo que hay puesto.
    private func boton(_ m: MandoDeEstilo, tema: TemaBarraLienzo, lado: CGFloat) -> some View {
        muestra(m, tema: tema)
            .frame(width: M.punto - 6, height: lado)
            .background(abierto == m ? tema.activoFondo : Color.clear, in: RoundedRectangle(cornerRadius: 12))
            .contentShape(Rectangle())
            .gesture(gesto(de: m))
            .accessibilityElement()
            .accessibilityLabel(m.nombre)
            .accessibilityValue(valor(m))
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { abierto = abierto == m ? nil : m }
    }

    /// Tocar deja la fila a la vista; arrastrar elige de una vez.
    private func gesto(de m: MandoDeEstilo) -> some Gesture {
        DragGesture(minimumDistance: 0)
            .onChanged { v in
                guard moviendo || bajoElDedo != nil || hypot(v.translation.width, v.translation.height) > 8 else { return }
                abierto = m
                // Desde el borde de la fila (el boton empieza 3 mas adentro).
                let x = v.location.x + 3 - M.punto - M.hueco
                if m.esBarra {
                    guard x > 0 else { return }
                    mover(m, Double((x - 12) / Self.anchoDeBarra))
                } else if m != .letra, !m.esColor {
                    bajoElDedo = M.opcion(x - 4, de: cuantas(m))
                }
            }
            .onEnded { v in
                let arrastrado = hypot(v.translation.width, v.translation.height) > 8
                let i = bajoElDedo
                bajoElDedo = nil
                soltar()
                guard arrastrado else {
                    abierto = abierto == m ? nil : m
                    return
                }
                // Las letras y los colores son muchos: se quedan a la vista.
                if m == .letra || m.esColor { return }
                if let i { elegir(m, i) }
                abierto = nil
            }
    }

    // MARK: Las opciones

    private static let anchoDeBarra: CGFloat = 170

    @ViewBuilder private func fila(_ m: MandoDeEstilo, tema: TemaBarraLienzo) -> some View {
        Group {
            if m.esBarra {
                HStack(spacing: 10) {
                    Slider(value: Binding(get: { enBarra(m) }, set: { mover(m, $0) }), in: 0 ... 1) { si in
                        if !si { soltar() }
                    }
                    .frame(width: Self.anchoDeBarra)
                    .tint(tema.menuIconoElegido)
                    Text(valor(m)).font(.system(size: 14, weight: .medium).monospacedDigit())
                        .foregroundStyle(tema.icono).frame(width: 48, alignment: .trailing)
                    // Lo gordo que va a salir, a su tamano de verdad.
                    if m == .grosor {
                        let d = min(38, max(1, CGFloat(Double(estilo.grosorLibre) * M.aLaVista) * (modelo.vista?.zoom ?? 1)))
                        Circle().fill(O.color(estilo.trazo)).frame(width: d, height: d).frame(width: 38, height: 38)
                    }
                }
                .padding(.horizontal, 12)
            } else if m.esColor {
                TableroDeColores(paleta: paleta, fondo: m == .fondo, actual: m == .fondo ? estilo.fondo : estilo.trazo, tema: tema) { c in
                    if m == .fondo { modelo.cambiarEstilo(.fondo(color: c)) } else if let c { modelo.cambiarEstilo(.trazo(color: c)) }
                } editar: { i in
                    hueco = i
                    abierto = nil
                    entero = m
                }
            } else if m == .letra {
                VStack(alignment: .leading, spacing: 2) {
                    ForEach(letrasDelLienzo(), id: \.nombre) { l in
                        let si = l.nombre == modelo.forma.familia
                        Button { modelo.cambiarForma(.familia(nombre: l.nombre)) } label: {
                            HStack {
                                Text(l.etiqueta).font(Font(LetrasLienzo.cara(familia: l.nombre, tam: 17, negrita: false, cursiva: false).fuente))
                                Spacer(minLength: 12)
                                if si { Image(systemName: "checkmark").font(.system(size: 13, weight: .bold)) }
                            }
                            .foregroundStyle(si ? tema.activoIcono : tema.icono)
                            .padding(.horizontal, 12)
                            .frame(width: 190, height: 36)
                            .background(si ? tema.activoFondo : Color.clear, in: RoundedRectangle(cornerRadius: 10))
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(si ? .isSelected : [])
                    }
                }
                .padding(5)
            } else {
                HStack(spacing: 0) {
                    ForEach(0 ..< cuantas(m), id: \.self) { i in
                        Button {
                            elegir(m, i)
                            // Negrita y cursiva van juntas: no se cierra.
                            if m != .cara { abierto = nil }
                        } label: {
                            let marcada = bajoElDedo.map { $0 == i } ?? elegida(m, i)
                            opcion(m, i, tema: tema, marcada: marcada)
                                .frame(width: M.opcion, height: M.opcion)
                                .scaleEffect(bajoElDedo == i ? 1.18 : 1)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(nombre(m, i))
                        .accessibilityAddTraits(elegida(m, i) ? .isSelected : [])
                    }
                }
                .padding(.horizontal, 4)
            }
        }
        .frame(height: m == .letra || m.esColor ? nil : 46)
        .modifier(IslaLienzo(tema: tema))
    }

    private func cuantas(_ m: MandoDeEstilo) -> Int {
        switch m {
        case .trazo, .fondo: 0
        case .linea: OpcionesEstiloLienzo.lineas.count
        case .pulso: OpcionesEstiloLienzo.rugosidades.count
        case .relleno: OpcionesEstiloLienzo.rellenos.count
        case .opacidad, .grosor, .tamano, .letra: 0
        case .cara, .alineacion, .flecha: 3
        case .formaSerie: 4
        case .esquinas: 2
        }
    }

    private func nombre(_ m: MandoDeEstilo, _ i: Int) -> String {
        switch m {
        case .trazo, .fondo: ""
        case .linea: OpcionesEstiloLienzo.lineas[i].nombre
        case .pulso: OpcionesEstiloLienzo.rugosidades[i].nombre
        case .relleno: OpcionesEstiloLienzo.rellenos[i].nombre
        case .cara: ["Negrita", "Cursiva", "Tachado"][i]
        case .alineacion: ["A la izquierda", "Centrado", "A la derecha"][i]
        case .flecha: ["Recta", "Curva", "De codos"][i]
        case .formaSerie: ["Círculo", "Cuadrado", "Rombo", "Triángulo"][i]
        case .esquinas: ["En pico", "Redondas"][i]
        case .opacidad, .grosor, .tamano, .letra: ""
        }
    }

    private func elegida(_ m: MandoDeEstilo, _ i: Int) -> Bool {
        switch m {
        case .trazo, .fondo: return false
        case .linea: return O.mismo(O.lineas[i].valor, estilo.linea)
        case .pulso: return abs(O.rugosidades[i].valor - estilo.rugosidad) < 0.5
        case .relleno: return O.mismo(O.rellenos[i].valor, estilo.relleno)
        case .cara: return [modelo.forma.negrita, modelo.forma.cursiva, modelo.forma.tachado][i]
        case .alineacion: return Int(modelo.forma.alineacion) == i
        case .flecha: return Int(modelo.forma.tipoFlecha) == i
        case .formaSerie: return Int(modelo.forma.formaSerie) == i
        case .esquinas: return modelo.forma.redondo == (i == 1)
        case .opacidad, .grosor, .tamano, .letra: return false
        }
    }

    private func elegir(_ m: MandoDeEstilo, _ i: Int) {
        switch m {
        case .trazo, .fondo: break
        case .linea: modelo.cambiarEstilo(.linea(linea: O.lineas[i].valor))
        case .pulso: modelo.cambiarEstilo(.rugosidad(valor: O.rugosidades[i].valor))
        case .relleno: modelo.cambiarEstilo(.relleno(relleno: O.rellenos[i].valor))
        case .cara:
            let f = modelo.forma
            modelo.cambiarForma(i == 0 ? .negrita(si: !f.negrita) : i == 1 ? .cursiva(si: !f.cursiva) : .tachado(si: !f.tachado))
        case .alineacion: modelo.cambiarForma(.alineacion(cual: UInt8(i)))
        case .flecha: modelo.cambiarForma(.tipoFlecha(cual: UInt8(i)))
        case .formaSerie: modelo.cambiarForma(.formaSerie(cual: UInt8(i)))
        case .esquinas: modelo.cambiarForma(.redondo(si: i == 1))
        case .opacidad, .grosor, .tamano, .letra: break
        }
    }

    /// Donde va cada barra, de 0 a 1.
    private func enBarra(_ m: MandoDeEstilo) -> Double {
        switch m {
        case .grosor: M.aBarra(Double(estilo.grosorLibre), M.grosores)
        case .tamano: M.aBarra(Double(modelo.forma.tamano), M.letras)
        default: Double(estilo.opacidad)
        }
    }

    /// Todo el arrastre es un solo paso de deshacer.
    private func mover(_ m: MandoDeEstilo, _ x: Double) {
        if !moviendo {
            moviendo = true
            modelo.empezarArrastreDeEstilo()
        }
        switch m {
        case .grosor:
            let v = M.deBarra(x, M.grosores)
            guard abs(v - Double(estilo.grosorLibre)) > 0.005 else { return }
            modelo.arrastrarEstilo(.grosorLibre(valor: Float(v)))
        case .tamano:
            let v = M.deBarra(x, M.letras).rounded()
            guard abs(v - Double(modelo.forma.tamano)) > 0.4 else { return }
            modelo.cambiarForma(.tamano(valor: Float(v)))
        default:
            let v = (min(1, max(0, x)) * 20).rounded() / 20
            guard abs(v - Double(estilo.opacidad)) > 0.001 else { return }
            modelo.arrastrarEstilo(.opacidad(valor: Float(v)))
        }
    }

    private func soltar() {
        guard moviendo else { return }
        moviendo = false
        modelo.terminarArrastreDeEstilo()
    }

    private func valor(_ m: MandoDeEstilo) -> String {
        switch m {
        case .opacidad: return "\(Int((estilo.opacidad * 100).rounded())) %"
        case .grosor:
            return String(format: "%.1f", locale: Locale(identifier: "en_US_POSIX"), Double(estilo.grosorLibre) * M.aLaVista)
        case .tamano: return "\(Int(modelo.forma.tamano.rounded()))"
        case .letra: return modelo.forma.familia
        case .trazo: return paleta.nombre(estilo.trazo, fondo: false)
        case .fondo: return paleta.nombre(estilo.fondo, fondo: true)
        default: break
        }
        return (0 ..< cuantas(m)).first { elegida(m, $0) }.map { nombre(m, $0) } ?? "Otro color"
    }

    // MARK: Las muestras

    @ViewBuilder private func opcion(_ m: MandoDeEstilo, _ i: Int, tema: TemaBarraLienzo, marcada: Bool) -> some View {
        switch m {
        case .trazo, .fondo: EmptyView()
        case .linea: icono(O.icono(O.lineas[i].valor), marcada, tema)
        case .pulso: icono(O.icono(rugosidad: O.rugosidades[i].valor), marcada, tema)
        case .relleno: icono(O.icono(O.rellenos[i].valor), marcada, tema)
        case .cara: simbolo(["bold", "italic", "strikethrough"][i], marcada, tema)
        case .alineacion: simbolo(["text.alignleft", "text.aligncenter", "text.alignright"][i], marcada, tema)
        case .flecha: icono([IconoLienzo.arrow, .roundArrow, .elbowArrow][i], marcada, tema)
        case .formaSerie: simbolo(Self.simbolosDeSerie[i], marcada, tema)
        case .esquinas: simbolo(["square", "app"][i], marcada, tema)
        case .opacidad, .grosor, .tamano, .letra: EmptyView()
        }
    }

    private func icono(_ i: IconoLienzo, _ marcada: Bool, _ tema: TemaBarraLienzo) -> some View {
        IconoLienzoVista(icono: i, lado: 21, color: marcada ? tema.activoIcono : tema.icono)
            .frame(width: 34, height: 34)
            .background(marcada ? tema.activoFondo : Color.clear, in: RoundedRectangle(cornerRadius: 10))
    }

    private static let simbolosDeSerie = ["1.circle.fill", "1.square.fill", "diamond.fill", "triangle.fill"]

    private func simbolo(_ s: String, _ marcada: Bool, _ tema: TemaBarraLienzo) -> some View {
        Image(systemName: s).font(.system(size: 17, weight: .medium))
            .foregroundStyle(marcada ? tema.activoIcono : tema.icono)
            .frame(width: 34, height: 34)
            .background(marcada ? tema.activoFondo : Color.clear, in: RoundedRectangle(cornerRadius: 10))
    }

    /// Lo puesto, en su boton.
    @ViewBuilder private func muestra(_ m: MandoDeEstilo, tema: TemaBarraLienzo) -> some View {
        switch m {
        case .trazo: BolaDeColor(color: estilo.trazo, lado: 22, marcada: false, tema: tema)
        case .fondo:
            // El fondo, en cuadro: que no se confunda con el del trazo.
            BolaDeColor(color: estilo.fondo, lado: 22, marcada: false, tema: tema, cuadrada: true)
        case .grosor:
            // Una raya de lo gordo que es.
            Capsule().fill(tema.icono)
                .frame(width: 22, height: min(16, max(1.5, CGFloat(Double(estilo.grosorLibre) * M.aLaVista))))
        case .letra:
            Text("Ag").font(Font(LetrasLienzo.cara(familia: modelo.forma.familia, tam: 18, negrita: false, cursiva: false).fuente))
                .foregroundStyle(tema.icono)
        case .tamano: Image(systemName: "textformat.size").font(.system(size: 17)).foregroundStyle(tema.icono)
        case .cara:
            Text("B").font(.system(size: 18, weight: modelo.forma.negrita ? .black : .medium))
                .italic(modelo.forma.cursiva).strikethrough(modelo.forma.tachado).foregroundStyle(tema.icono)
        case .alineacion:
            Image(systemName: ["text.alignleft", "text.aligncenter", "text.alignright"][min(2, Int(modelo.forma.alineacion))])
                .font(.system(size: 16)).foregroundStyle(tema.icono)
        case .flecha:
            IconoLienzoVista(icono: [IconoLienzo.arrow, .roundArrow, .elbowArrow][min(2, Int(modelo.forma.tipoFlecha))], lado: 20, color: tema.icono)
        case .formaSerie:
            Image(systemName: Self.simbolosDeSerie[min(3, Int(modelo.forma.formaSerie))]).font(.system(size: 18)).foregroundStyle(tema.icono)
        case .esquinas:
            Image(systemName: modelo.forma.redondo ? "app" : "square").font(.system(size: 17)).foregroundStyle(tema.icono)
        case .linea: IconoLienzoVista(icono: O.icono(estilo.linea), lado: 20, color: tema.icono)
        case .pulso: IconoLienzoVista(icono: O.icono(rugosidad: estilo.rugosidad), lado: 20, color: tema.icono)
        case .relleno: IconoLienzoVista(icono: O.icono(estilo.relleno), lado: 20, color: tema.icono)
        case .opacidad:
            // Medio lleno: con todo el color no se distinguia del trazo.
            Image(systemName: "circle.lefthalf.filled").font(.system(size: 18)).foregroundStyle(tema.icono)
        }
    }
}

/// Un color (o el damero de «transparente»), con su aro si es el puesto.
struct BolaDeColor: View {
    let color: ColorEstilo?
    let lado: CGFloat
    let marcada: Bool
    let tema: TemaBarraLienzo
    var cuadrada = false

    var body: some View {
        let forma = RoundedRectangle(cornerRadius: cuadrada ? 6 : lado / 2)
        ZStack {
            if let color { forma.fill(OpcionesEstiloLienzo.color(color)) } else { Damero().clipShape(forma) }
            forma.strokeBorder(tema.icono.opacity(0.25), lineWidth: 1)
        }
        .frame(width: lado, height: lado)
        .overlay {
            if marcada {
                RoundedRectangle(cornerRadius: lado).strokeBorder(tema.menuIconoElegido, lineWidth: 2.5).padding(-4)
            }
        }
    }
}

/// Lo que ensenan las capturas del lienzo (`-PixPinModo letra`, `grosor`,
/// `numeros`): se hace con lo mismo que pulsa la persona.
@MainActor
enum MuestrasDelEstilo {
    static func poner(_ modo: String, en m: ModeloEditorLienzo, abrir: @escaping (MandoDeEstilo) -> Void) {
        guard m.editando, ["letra", "grosor", "numeros"].contains(modo) else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
            m.panelEscondido = false
            switch modo {
            case "letra":
                m.elegir("texto")
                DispatchQueue.main.async { abrir(.letra) }
            case "grosor":
                m.elegir("lapiz")
                m.cambiarEstilo(.grosorLibre(valor: 6))
                DispatchQueue.main.async { abrir(.grosor) }
            default:
                let caja = m.zonaVisible()
                for i in 0 ..< 4 {
                    m.elegir("serie")
                    m.cambiarForma(.formaSerie(cual: UInt8(i)))
                    let x = Float(caja.minX + caja.width * (0.32 + 0.17 * CGFloat(i))), y = Float(caja.midY)
                    _ = m.editor.puntero(fase: .pulsar, x: x, y: y, presion: nil, modificadores: 0, zoom: 1)
                    _ = m.editor.puntero(fase: .soltar, x: x, y: y, presion: nil, modificadores: 0, zoom: 1)
                }
                m.elegir("serie")
                DispatchQueue.main.async { abrir(.formaSerie) }
            }
        }
    }
}
