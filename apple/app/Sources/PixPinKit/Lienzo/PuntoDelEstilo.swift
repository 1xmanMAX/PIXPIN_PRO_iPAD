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
    case trazo, grosor, opacidad, linea, pulso, fondo, relleno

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
    @State private var moviendoOpacidad = false
    /// El selector entero: del trazo o del fondo.
    @State private var entero: MandoDeEstilo?

    private typealias M = MedidasDelPunto
    private typealias O = OpcionesEstiloLienzo
    private var estilo: EstiloLienzo { modelo.estilo }
    private var plegado: Bool { modelo.panelEscondido }

    private var mandos: [MandoDeEstilo] {
        // Sin fondo no hay nada que rayar.
        MandoDeEstilo.allCases.filter { $0 != .relleno || estilo.fondo != nil }
    }

    var body: some View {
        let tema = TemaBarraLienzo.de(modelo)
        let sitio = alto - arriba - abajo
        // Siempre con la cuenta de todas: el punto no se mueve al desplegar.
        let lado = M.mando(sitio: sitio, cuantos: MandoDeEstilo.allCases.count)
        let todo = M.punto + 14 + lado * CGFloat(MandoDeEstilo.allCases.count)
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
            guard UserDefaults.standard.string(forKey: "PixPinModo") == "estilo" else { return }
            modelo.panelEscondido = false
            DispatchQueue.main.async { abierto = .trazo }
        }
    }

    // MARK: El punto

    private func punto(_ tema: TemaBarraLienzo) -> some View {
        let dentro = max(16, min(M.punto - 12, CGFloat(ladoDelPuntoDeEstilo(grosor: estilo.grosor)) * 1.2))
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
            SelectorColorAvanzado(modelo: modelo, actual: entero == .fondo ? estilo.fondo : estilo.trazo, tema: tema,
                                  mando: { [entero] c in entero == .fondo ? .fondo(color: c) : .trazo(color: c) })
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
                    let todos = abanicoDeEstilo(recientes: modelo.nucleo?.lienzoColoresRecientes() ?? [])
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
                    // Centrada con su boton.
                    .frame(height: lado)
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
                guard moviendoOpacidad || bajoElDedo != nil || hypot(v.translation.width, v.translation.height) > 8 else { return }
                abierto = m
                // Desde el borde de la fila (el boton empieza 3 mas adentro).
                let x = v.location.x + 3 - M.punto - M.hueco
                if m == .opacidad {
                    guard x > 0 else { return }
                    moverOpacidad(Double((x - 12) / Self.anchoOpacidad))
                } else {
                    bajoElDedo = M.opcion(x - 4, de: cuantas(m))
                }
            }
            .onEnded { v in
                let arrastrado = hypot(v.translation.width, v.translation.height) > 8
                let i = bajoElDedo
                bajoElDedo = nil
                soltarOpacidad()
                guard arrastrado else {
                    abierto = abierto == m ? nil : m
                    return
                }
                if let i { elegir(m, i) }
                abierto = nil
            }
    }

    // MARK: Las opciones

    private static let anchoOpacidad: CGFloat = 170

    @ViewBuilder private func fila(_ m: MandoDeEstilo, tema: TemaBarraLienzo) -> some View {
        Group {
            if m == .opacidad {
                HStack(spacing: 10) {
                    Slider(value: Binding(get: { Double(estilo.opacidad) }, set: { moverOpacidad($0) }), in: 0 ... 1) { si in
                        if !si { soltarOpacidad() }
                    }
                    .frame(width: Self.anchoOpacidad)
                    .tint(tema.menuIconoElegido)
                    Text(valor(.opacidad)).font(.system(size: 14, weight: .medium).monospacedDigit())
                        .foregroundStyle(tema.icono).frame(width: 48, alignment: .trailing)
                }
                .padding(.horizontal, 12)
            } else {
                HStack(spacing: 0) {
                    ForEach(0 ..< cuantas(m), id: \.self) { i in
                        Button {
                            elegir(m, i)
                            abierto = nil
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
        .frame(height: 46)
        .modifier(IslaLienzo(tema: tema))
    }

    private func cuantas(_ m: MandoDeEstilo) -> Int {
        switch m {
        case .trazo: OpcionesEstiloLienzo.trazos.count + 1
        case .fondo: OpcionesEstiloLienzo.fondos.count + 1
        case .grosor: OpcionesEstiloLienzo.grosores.count
        case .linea: OpcionesEstiloLienzo.lineas.count
        case .pulso: OpcionesEstiloLienzo.rugosidades.count
        case .relleno: OpcionesEstiloLienzo.rellenos.count
        case .opacidad: 0
        }
    }

    private func nombre(_ m: MandoDeEstilo, _ i: Int) -> String {
        switch m {
        case .trazo: OpcionesEstiloLienzo.trazos[safe: i]?.nombre ?? "Otro color"
        case .fondo: OpcionesEstiloLienzo.fondos[safe: i]?.nombre ?? "Otro color"
        case .grosor: OpcionesEstiloLienzo.grosores[i].nombre
        case .linea: OpcionesEstiloLienzo.lineas[i].nombre
        case .pulso: OpcionesEstiloLienzo.rugosidades[i].nombre
        case .relleno: OpcionesEstiloLienzo.rellenos[i].nombre
        case .opacidad: ""
        }
    }

    private func elegida(_ m: MandoDeEstilo, _ i: Int) -> Bool {
        switch m {
        case .trazo: return O.trazos[safe: i].map { O.igual($0.valor, estilo.trazo) } ?? false
        case .fondo: return O.fondos[safe: i].map { O.igual($0.valor, estilo.fondo) } ?? false
        case .grosor: return O.mismo(O.grosores[i].valor, estilo.grosor)
        case .linea: return O.mismo(O.lineas[i].valor, estilo.linea)
        case .pulso: return abs(O.rugosidades[i].valor - estilo.rugosidad) < 0.5
        case .relleno: return O.mismo(O.rellenos[i].valor, estilo.relleno)
        case .opacidad: return false
        }
    }

    private func elegir(_ m: MandoDeEstilo, _ i: Int) {
        switch m {
        case .trazo:
            guard let o = O.trazos[safe: i] else { return entero = .trazo }
            modelo.cambiarEstilo(.trazo(color: o.valor))
        case .fondo:
            guard let o = O.fondos[safe: i] else { return entero = .fondo }
            modelo.cambiarEstilo(.fondo(color: o.valor))
        case .grosor: modelo.cambiarEstilo(.grosor(grosor: O.grosores[i].valor))
        case .linea: modelo.cambiarEstilo(.linea(linea: O.lineas[i].valor))
        case .pulso: modelo.cambiarEstilo(.rugosidad(valor: O.rugosidades[i].valor))
        case .relleno: modelo.cambiarEstilo(.relleno(relleno: O.rellenos[i].valor))
        case .opacidad: break
        }
    }

    /// Todo el arrastre es un solo paso de deshacer.
    private func moverOpacidad(_ v: Double) {
        if !moviendoOpacidad {
            moviendoOpacidad = true
            modelo.empezarArrastreDeEstilo()
        }
        let pasos = (min(1, max(0, v)) * 20).rounded() / 20
        guard abs(pasos - Double(estilo.opacidad)) > 0.001 else { return }
        modelo.arrastrarEstilo(.opacidad(valor: Float(pasos)))
    }

    private func soltarOpacidad() {
        guard moviendoOpacidad else { return }
        moviendoOpacidad = false
        modelo.terminarArrastreDeEstilo()
    }

    private func valor(_ m: MandoDeEstilo) -> String {
        if m == .opacidad { return "\(Int((estilo.opacidad * 100).rounded())) %" }
        return (0 ..< cuantas(m)).first { elegida(m, $0) }.map { nombre(m, $0) } ?? "Otro color"
    }

    // MARK: Las muestras

    @ViewBuilder private func opcion(_ m: MandoDeEstilo, _ i: Int, tema: TemaBarraLienzo, marcada: Bool) -> some View {
        switch m {
        case .trazo, .fondo:
            let colores: [ColorEstilo?] = m == .trazo ? O.trazos.map { Optional($0.valor) } : O.fondos.map { $0.valor }
            if i < colores.count {
                BolaDeColor(color: colores[i], lado: 28, marcada: marcada, tema: tema)
            } else {
                Image(systemName: "ellipsis.circle").font(.system(size: 22)).foregroundStyle(tema.icono)
            }
        case .grosor: icono(O.icono(O.grosores[i].valor), marcada, tema)
        case .linea: icono(O.icono(O.lineas[i].valor), marcada, tema)
        case .pulso: icono(O.icono(rugosidad: O.rugosidades[i].valor), marcada, tema)
        case .relleno: icono(O.icono(O.rellenos[i].valor), marcada, tema)
        case .opacidad: EmptyView()
        }
    }

    private func icono(_ i: IconoLienzo, _ marcada: Bool, _ tema: TemaBarraLienzo) -> some View {
        IconoLienzoVista(icono: i, lado: 21, color: marcada ? tema.activoIcono : tema.icono)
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
        case .grosor: IconoLienzoVista(icono: O.icono(estilo.grosor), lado: 20, color: tema.icono)
        case .linea: IconoLienzoVista(icono: O.icono(estilo.linea), lado: 20, color: tema.icono)
        case .pulso: IconoLienzoVista(icono: O.icono(rugosidad: estilo.rugosidad), lado: 20, color: tema.icono)
        case .relleno: IconoLienzoVista(icono: O.icono(estilo.relleno), lado: 20, color: tema.icono)
        case .opacidad:
            ZStack {
                Damero().clipShape(Circle())
                Circle().fill(O.color(estilo.trazo).opacity(Double(estilo.opacidad)))
            }
            .overlay(Circle().strokeBorder(tema.icono.opacity(0.35), lineWidth: 1))
            .frame(width: 22, height: 22)
        }
    }
}

/// Un color (o el damero de «transparente»), con su aro si es el puesto.
private struct BolaDeColor: View {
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
