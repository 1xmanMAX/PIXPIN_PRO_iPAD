// **El modo paseo del visor 3D** (Windows `ventana3d/paseo.rs`, Android
// v0.203, Mac e31bbbe): recorrer el modelo en primera persona, como en un
// juego de bloques en creativo. Las cuentas (el cuerpo, los choques, la
// camara) son del nucleo (`Paseo3d`); aqui, los mandos del iPad y el iPhone
// y el reloj que pinta.
//
// - **Con los dedos**, como el Minecraft del movil (el usuario, 24-dic): la
//   palanca de la izquierda anda; arrastrar en el resto mira (hacia donde va
//   el dedo); a la derecha, saltar (dos veces: volar, y otras dos, bajar a
//   andar), agacharse y correr. Dos empujones seguidos hacia adelante
//   tambien corren, hasta soltar la palanca. Volando, saltar sube y
//   agacharse baja mientras se mantienen.
// - **Con teclado** (como el Mac): W A S D o las flechas, Espacio, Ctrl o
//   C, Mayus (o W dos veces) para correr, Tab para el modo, + y − la altura de los ojos.
// - Salir: ✕, V o Esc, a la orbita de antes.
//
// Los ajustes (sensibilidad, campo de vision y balanceo) se recuerdan en
// este aparato.

import Metal
import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class PaseoDelVisor: ObservableObject {
    weak var vista: VistaModeloMetal?
    private(set) var paseo: Paseo3d?
    @Published private(set) var preparando = false
    @Published private(set) var andando = false
    /// Lo ultimo que dio el nucleo: lo que se pinta.
    private(set) var ultima: VistaPaseo?
    /// Lo que hay en la mira (al pararse, como Windows; Mac 506ccde).
    private var mirado: String?
    /// Lo que dicen los letreros (arriba y abajo).
    @Published private(set) var letrero = ""
    @Published private(set) var pista = ""

    /// El mando de la izquierda: adelante (+) y a la derecha (+), de -1 a 1.
    private var palanca = CGVector.zero
    /// Las teclas apretadas (las del teclado del iPad).
    private var teclas: Set<UIKeyboardHIDUsage> = []
    private var subirDedo = false
    /// Agachado (se queda) o bajando al volar (mientras se mantiene).
    @Published private(set) var bajarDedo = false
    private var bajandoAlVolar = false
    @Published private(set) var volando = false
    private var doble = DobleAdelante()
    @Published private(set) var correr = false
    private var control = false
    private var reloj: Timer?
    private var mirando: CGPoint?

    var activo: Bool { andando || preparando }

    // MARK: Entrar y salir

    func alternar() {
        if activo { salir() } else { entrar() }
    }

    func entrar() {
        guard let v = vista, let d = v.visor.datos, !activo else { return }
        preparando = true
        if v.visor.modeloAnotar != nil { v.visor.terminarAnotar() }
        v.visor.verPanel = false
        v.visor.paseando = true
        pista = Lengua.t("cad-paseo-preparando")
        let modelo = d.modelo
        let c = v.camara
        let corte = v.visor.cajaDeCorte
        Task {
            let p = await Task.detached(priority: .userInitiated) {
                modelo.paseo(objetivo: c.objetivo, rumbo: c.rumbo, corte: corte)
            }.value
            guard self.preparando else { return }
            self.preparando = false
            p.ponerAjustes(ajustes: Self.ajustes)
            self.paseo = p
            self.andando = true
            self.teclas = []
            self.vista?.becomeFirstResponder()
            self.vuelta()
            // Lo que no se ve en los botones, dicho una vez.
            self.pista = "Dos veces adelante: correr\nDos saltos: volar"
            try? await Task.sleep(for: .seconds(6))
            if self.andando { self.pista = "" }
        }
    }

    func salir() {
        preparando = false
        vista?.visor.paseando = false
        andando = false
        paseo = nil
        ultima = nil
        mirado = nil
        teclas = []
        palanca = .zero
        subirDedo = false
        bajarDedo = false
        bajandoAlVolar = false
        volando = false
        correr = false
        reloj?.invalidate()
        reloj = nil
        letrero = ""
        pista = ""
        vista?.repintar()
    }

    // MARK: El reloj

    private var mandos: MandosPaseo {
        func eje(_ mas: Bool, _ menos: Bool) -> Double { (mas ? 1 : 0) - (menos ? 1 : 0) }
        let t = teclas
        let avance = eje(t.contains(.keyboardW) || t.contains(.keyboardUpArrow),
                         t.contains(.keyboardS) || t.contains(.keyboardDownArrow)) + Double(palanca.dy)
        let lado = eje(t.contains(.keyboardD) || t.contains(.keyboardRightArrow),
                       t.contains(.keyboardA) || t.contains(.keyboardQ) || t.contains(.keyboardLeftArrow)) + Double(palanca.dx)
        return MandosPaseo(
            avance: max(-1, min(1, avance)),
            lado: max(-1, min(1, lado)),
            subir: subirDedo || t.contains(.keyboardSpacebar),
            bajar: bajarDedo || control || t.contains(.keyboardC),
            correr: correr)
    }

    /// Un fotograma: un paso, y seguir mientras algo se mueva.
    private func vuelta() {
        guard let p = paseo, let v = vista else { return }
        let m = mandos
        let r = p.paso(mandos: m, ancho: v.ancho, alto: v.alto, radio: v.radio)
        ultima = r
        if r.volando != volando {
            volando = r.volando
            // Lo de agacharse no se arrastra al volar, ni al reves.
            if volando { bajarDedo = false }
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        }
        let seguir = r.enMarcha || m.avance != 0 || m.lado != 0 || m.subir || m.bajar
        if seguir { mirado = nil } else if mirado == nil { mirar(r) }
        rotular(r)
        v.repintar()
        if seguir, reloj == nil {
            let t = Timer(timeInterval: 1.0 / 60, repeats: true) { [weak self] _ in
                MainActor.assumeIsolated { self?.vuelta() }
            }
            RunLoop.main.add(t, forMode: .common)
            reloj = t
        } else if !seguir {
            reloj?.invalidate()
            reloj = nil
        }
    }

    /// **Que hay en la mira**: el rayo del centro contra lo que se ve.
    private func mirar(_ r: VistaPaseo) {
        guard let v = vista, let d = v.visor.datos else { return }
        let e = d.modelo.elegir(origen: r.ojo, direccion: r.adelante, filtro: v.visor.filtro, corte: v.visor.cajaDeCorte)
        mirado = e.flatMap { d.modelo.elemento(id: $0.elemento) }.map { $0.nombre.isEmpty ? $0.categoria : $0.nombre } ?? ""
    }

    private func rotular(_ r: VistaPaseo) {
        let rumbos = Lengua.t("cad-paseo-rumbos").split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
        let rumbo = Int(r.rumbo) < rumbos.count ? rumbos[Int(r.rumbo)] : ""
        var partes = [Lengua.t("cad-paseo-brujula", ["rumbo": rumbo])]
        if let n = r.nivel { partes.append(n) }
        if let x = mirado, !x.isEmpty { partes.append("⌖ \(x)") }
        if r.sinChoques { partes.append(Lengua.t("cad-paseo-sin-choques")) }
        let nuevo = partes.joined(separator: " · ")
        if nuevo != letrero { letrero = nuevo }
    }

    // MARK: Los mandos de los dedos

    func moverPalanca(_ v: CGVector) {
        palanca = v
        if doble.empuje(adelante: v.dy > 0.5, ahora: Date().timeIntervalSinceReferenceDate), !correr { alternarCorrer() }
        // Al soltar la palanca se deja de correr.
        if v == .zero, correr { correr = false }
        vuelta()
    }

    func espacio(abajo: Bool) {
        paseo?.espacio(abajo: abajo)
        subirDedo = abajo
        vuelta()
    }

    /// Andando, cada toque se agacha o se levanta; volando, baja mientras se
    /// mantiene.
    func agacharse(_ abajo: Bool) {
        if abajo {
            guard !bajandoAlVolar else { return }
            bajandoAlVolar = volando
            bajarDedo = volando ? true : !bajarDedo
            if bajarDedo { correr = false }
        } else if bajandoAlVolar {
            bajandoAlVolar = false
            bajarDedo = false
        }
        vuelta()
    }

    func alternarCorrer() {
        correr.toggle()
        if correr {
            if !volando { bajarDedo = false }
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
        }
        vuelta()
    }

    /// Si se atraviesan las paredes (el fantasma de Windows).
    var fantasma: Bool { ultima?.modo == "fantasma" }

    func otroModo() {
        paseo?.otroModo()
        vuelta()
    }

    func ojos(mas: Bool) {
        paseo?.ojos(mas: mas)
        vuelta()
    }

    /// Mirar arrastrando (con el dedo o el raton).
    func bajar(_ p: CGPoint) { mirando = p }

    func arrastrar(_ p: CGPoint) {
        guard let paseo, let v = vista else { return }
        let m = mirando ?? p
        // Como en Minecraft: el dedo abajo mira abajo (la vertical de iOS ya va
        // hacia abajo; la del Mac, al reves).
        let dx = Double(p.x - m.x) * v.escala, dy = Double(p.y - m.y) * v.escala
        paseo.mirar(dx: dx, dy: dy, ancho: v.ancho, alto: v.alto)
        mirando = p
        mirado = nil
        vuelta()
    }

    func subir() { mirando = nil }

    // MARK: El teclado del iPad

    /// Una tecla paseando. Devuelve si era del paseo.
    func teclaAbajo(_ k: UIKey) -> Bool {
        guard activo else { return false }
        // Esc o V: salir.
        if k.keyCode == .keyboardEscape || k.keyCode == .keyboardV { salir(); return true }
        guard let p = paseo else { return true }
        switch k.keyCode {
        case .keyboardSpacebar: p.espacio(abajo: true)
        case .keyboardTab: p.otroModo()
        case .keyboardO: cambiar { $0.curvo.toggle() }
        case .keyboardEqualSign, .keypadPlus: p.ojos(mas: true)
        case .keyboardHyphen, .keypadHyphen: p.ojos(mas: false)
        default: break
        }
        if k.modifierFlags.contains(.shift) { correr = true }
        if k.keyCode == .keyboardW || k.keyCode == .keyboardUpArrow,
           doble.empuje(adelante: true, ahora: Date().timeIntervalSinceReferenceDate) { correr = true }
        control = k.modifierFlags.contains(.control)
        teclas.insert(k.keyCode)
        vuelta()
        return true
    }

    func teclaArriba(_ k: UIKey) -> Bool {
        guard activo else { return false }
        if k.keyCode == .keyboardSpacebar { paseo?.espacio(abajo: false) }
        if k.keyCode == .keyboardLeftShift || k.keyCode == .keyboardRightShift { correr = false }
        if k.keyCode == .keyboardLeftControl || k.keyCode == .keyboardRightControl { control = false }
        if k.keyCode == .keyboardW || k.keyCode == .keyboardUpArrow {
            _ = doble.empuje(adelante: false, ahora: Date().timeIntervalSinceReferenceDate)
            correr = k.modifierFlags.contains(.shift)
        }
        teclas.remove(k.keyCode)
        vuelta()
        return true
    }

    // MARK: Los ajustes (en este aparato)

    static let sensibilidades: [Double] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0]
    static let campos: [Int32] = [60, 70, 80, 90, 100, 110]

    static var ajustes: AjustesPaseo {
        get {
            let d = UserDefaults.standard
            return AjustesPaseo(sensibilidad: d.object(forKey: "paseoSensibilidad") as? Double ?? 1,
                                campo: Int32(d.object(forKey: "paseoCampo") as? Int ?? 60),
                                balanceo: d.object(forKey: "paseoBalanceo") as? Bool ?? true,
                                curvo: d.object(forKey: "paseoCurvo") as? Bool ?? false)
        }
        set {
            let d = UserDefaults.standard
            d.set(newValue.sensibilidad, forKey: "paseoSensibilidad")
            d.set(Int(newValue.campo), forKey: "paseoCampo")
            d.set(newValue.balanceo, forKey: "paseoBalanceo")
            d.set(newValue.curvo, forKey: "paseoCurvo")
        }
    }

    func cambiar(_ f: (inout AjustesPaseo) -> Void) {
        var a = Self.ajustes
        f(&a)
        Self.ajustes = a
        paseo?.ponerAjustes(ajustes: a)
        objectWillChange.send()
        vuelta()
    }
}

/// **Los mandos del paseo encima del modelo**: el letrero arriba, la mira en
/// el centro, el mando de andar abajo a la izquierda y los botones a la
/// derecha (como Android).
struct MandosPaseoIPad: View {
    @ObservedObject var paseo: PaseoDelVisor

    var body: some View {
        ZStack {
            // La mira.
            Text("+").font(.system(size: 26, weight: .light)).foregroundStyle(.white)
                .shadow(radius: 2).allowsHitTesting(false)
            VStack {
                HStack(alignment: .top) {
                    Button { paseo.salir() } label: {
                        Image(systemName: "xmark").font(.headline).foregroundStyle(.white)
                            .frame(width: 40, height: 40).background(Color.black.opacity(0.45), in: Circle())
                    }
                    .accessibilityLabel(Lengua.t("cad-paseo"))
                    Spacer()
                    if !paseo.letrero.isEmpty { etiqueta(paseo.letrero) }
                    Spacer()
                    ajustes
                }
                Spacer()
                if !paseo.pista.isEmpty { etiqueta(paseo.pista).padding(.bottom, 10).transition(.opacity) }
                if paseo.andando {
                    HStack(alignment: .bottom) {
                        PalancaPaseo { paseo.moverPalanca($0) }
                        Spacer()
                        botones
                    }
                }
            }
            .padding(16)
        }
    }

    private func etiqueta(_ t: String) -> some View {
        Text(t).font(.system(size: 13, weight: .semibold)).foregroundStyle(.white)
            .multilineTextAlignment(.center)
            .padding(.horizontal, 10).padding(.vertical, 6)
            .background(Color.black.opacity(0.45), in: RoundedRectangle(cornerRadius: 8))
            .allowsHitTesting(false)
    }

    /// Saltar en la esquina, al pulgar; correr a su lado y agacharse encima.
    private var botones: some View {
        VStack(alignment: .trailing, spacing: 14) {
            mando(paseo.volando ? "chevron.down" : "arrow.down.right.and.arrow.up.left", paseo.volando ? "Bajar" : "Agacharse",
                  lado: 62, puesto: paseo.bajarDedo) { paseo.agacharse($0) }
            HStack(alignment: .bottom, spacing: 14) {
                mando("figure.run", "Correr", lado: 62, puesto: paseo.correr) { if $0 { paseo.alternarCorrer() } }
                mando(paseo.volando ? "chevron.up" : "arrow.up", paseo.volando ? "Subir" : "Saltar", lado: 78, puesto: false) {
                    paseo.espacio(abajo: $0)
                }
            }
        }
    }

    private func mando(_ simbolo: String, _ rotulo: String, lado: CGFloat, puesto: Bool,
                       _ accion: @escaping (Bool) -> Void) -> some View {
        MandoDePaseo(simbolo: simbolo, rotulo: rotulo, lado: lado, puesto: puesto, accion: accion)
    }

    private var ajustes: some View {
        Menu {
            Menu(Lengua.t("cad-paseo-sensibilidad")) {
                ForEach(PaseoDelVisor.sensibilidades, id: \.self) { s in
                    Button { paseo.cambiar { $0.sensibilidad = s } } label: {
                        marcado("\(s)×", abs(PaseoDelVisor.ajustes.sensibilidad - s) < 1e-9)
                    }
                }
            }
            Menu(Lengua.t("cad-paseo-campo")) {
                ForEach(PaseoDelVisor.campos, id: \.self) { g in
                    Button { paseo.cambiar { $0.campo = g } } label: {
                        marcado("\(g)°", PaseoDelVisor.ajustes.campo == g)
                    }
                }
            }
            Button { paseo.cambiar { $0.balanceo.toggle() } } label: {
                marcado(Lengua.t("cad-paseo-balanceo"), PaseoDelVisor.ajustes.balanceo)
            }
            // El ojo de pez curvo (Windows `gpu3d.rs`, Mac 506ccde; O en el teclado).
            Button { paseo.cambiar { $0.curvo.toggle() } } label: {
                marcado(Lengua.t("cad-paseo-curvo"), PaseoDelVisor.ajustes.curvo)
            }
            Button { paseo.otroModo() } label: { marcado("Atravesar paredes", paseo.fantasma) }
            Divider()
            Button { paseo.ojos(mas: true) } label: { Label("+", systemImage: "eye") }
            Button { paseo.ojos(mas: false) } label: { Label("−", systemImage: "eye") }
        } label: {
            Image(systemName: "slider.horizontal.3").font(.headline).foregroundStyle(.white)
                .frame(width: 40, height: 40).background(Color.black.opacity(0.45), in: Circle())
        }
        .accessibilityLabel(Lengua.t("cad-paseo-ajustes"))
    }

    @ViewBuilder private func marcado(_ t: String, _ si: Bool) -> some View {
        if si { Label(t, systemImage: "checkmark") } else { Text(t) }
    }
}

/// Un boton del paseo: avisa al bajar el dedo y al soltarlo, una vez cada.
private struct MandoDePaseo: View {
    let simbolo: String
    let rotulo: String
    let lado: CGFloat
    let puesto: Bool
    let accion: (Bool) -> Void
    @State private var apretado = false

    var body: some View {
        let vivo = puesto || apretado
        VStack(spacing: 3) {
            Image(systemName: simbolo).font(.system(size: lado * 0.32, weight: .semibold))
            Text(rotulo).font(.system(size: 10.5, weight: .medium)).lineLimit(1).minimumScaleFactor(0.7)
        }
        .foregroundStyle(vivo ? Color.black : Color.white)
        .frame(width: lado, height: lado)
        .background(vivo ? Color.white.opacity(0.85) : Color.black.opacity(0.42), in: RoundedRectangle(cornerRadius: 18, style: .continuous))
        .overlay { RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(.white.opacity(0.35), lineWidth: 1) }
        .contentShape(Rectangle())
        .gesture(DragGesture(minimumDistance: 0)
            .onChanged { _ in
                guard !apretado else { return }
                apretado = true
                accion(true)
            }
            .onEnded { _ in
                apretado = false
                accion(false)
            })
        .accessibilityElement()
        .accessibilityLabel(rotulo)
        .accessibilityAddTraits(puesto ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction {
            accion(true)
            accion(false)
        }
    }
}

/// **Dos empujones seguidos hacia adelante**: correr, como en Minecraft.
struct DobleAdelante {
    static let margen: TimeInterval = 0.4
    private var antes: TimeInterval?
    private var empujando = false

    init() {}

    /// Dice si este es el segundo.
    mutating func empuje(adelante: Bool, ahora: TimeInterval) -> Bool {
        defer { empujando = adelante }
        guard adelante, !empujando else { return false }
        let si = antes.map { ahora - $0 <= Self.margen } ?? false
        antes = si ? nil : ahora
        return si
    }
}

/// **La palanca de andar**: hacia donde este el dedo desde su centro, y con
/// esa fuerza (de -1 a 1); al soltar, quieto.
struct PalancaPaseo: View {
    let mover: (CGVector) -> Void
    @State private var desvio = CGSize.zero
    private static let radio: CGFloat = 62

    /// Lo que manda el dedo en `p`, con el centro en `c`: a menos de una
    /// decima, nada (el pulgar apoyado no anda solo).
    static func mando(_ p: CGPoint, centro c: CGPoint, radio: CGFloat) -> CGVector {
        let (x, y) = ((p.x - c.x) / radio, (p.y - c.y) / radio)
        let largo = hypot(x, y)
        guard largo > 0.12 else { return .zero }
        let k = largo > 1 ? 1 / largo : 1
        // Arriba en la pantalla es adelante.
        return CGVector(dx: x * k, dy: -y * k)
    }

    var body: some View {
        let r = Self.radio
        let zona = r * 2 + 28
        ZStack {
            Circle().fill(Color.black.opacity(0.32)).frame(width: r * 2, height: r * 2)
            Circle().strokeBorder(Color.white.opacity(0.45), lineWidth: 1.5).frame(width: r * 2, height: r * 2)
            Image(systemName: "chevron.up").font(.system(size: 15, weight: .bold)).foregroundStyle(.white.opacity(0.7))
                .offset(y: -r + 15)
            Circle().fill(Color.white.opacity(0.85)).frame(width: 52, height: 52).offset(desvio)
        }
        .frame(width: zona, height: zona)
        .contentShape(Rectangle())
        .gesture(DragGesture(minimumDistance: 0)
            .onChanged { g in
                let v = Self.mando(g.location, centro: CGPoint(x: zona / 2, y: zona / 2), radio: r)
                desvio = CGSize(width: v.dx * r, height: -v.dy * r)
                mover(v)
            }
            .onEnded { _ in
                withAnimation(.spring(duration: 0.2)) { desvio = .zero }
                mover(.zero)
            })
        .padding(-14)
        .accessibilityLabel("Andar")
    }
}

// MARK: - El ojo de pez

/// **El ojo de pez curvo del paseo** (Windows `gpu3d.rs`, `SOMBREADOR_PEZ`):
/// el modelo se pinta recto, con la vista mas abierta que pide la curva,
/// en un lienzo del tamano de la vista; un triangulo que cubre la pantalla
/// lo lee curvado (`Curva::fuente`, de `pindesk_geom`).
final class OjoDePez: @unchecked Sendable {
    static let compartido = OjoDePez()

    struct Lienzo {
        let pasada: MTLRenderPassDescriptor
        let textura: MTLTexture
    }

    private var hecho: (ancho: Int, alto: Int, muestras: Int, textura: MTLTexture, msaa: MTLTexture?, prof: MTLTexture?)?

    static let fuente = """
    #include <metal_stdlib>
    using namespace metal;
    struct S { float4 p [[position]]; float2 q; };
    vertex S vs_pez(uint i [[vertex_id]]) {
        S o;
        float2 c = float2((i << 1) & 2, i & 2);
        o.q = c * float2(2.0, -2.0) + float2(-1.0, 1.0);
        o.p = float4(o.q, 0.0, 1.0);
        return o;
    }
    fragment float4 ps_pez(S i [[stage_in]], constant float4 &curva [[buffer(0)]],
                           texture2d<float> lienzo [[texture(0)]]) {
        constexpr sampler m(filter::linear, address::clamp_to_edge);
        float2 q = i.q * curva.zw;
        float2 f = i.q * (curva.y / (1.0 - dot(q, q) * curva.x));
        float2 uv = float2(f.x * 0.5 + 0.5, 0.5 - f.y * 0.5);
        if (any(uv < 0.0) || any(uv > 1.0)) return float4(0.0, 0.0, 0.0, 1.0);
        return float4(lienzo.sample(m, uv).rgb, 1.0);
    }
    """

    /// El lienzo (rehecho si cambia el tamano) y su pasada, que limpia con
    /// `fondo`.
    func lienzo(motor: MotorMetal, ancho: Int, alto: Int, muestras: Int, color: MTLPixelFormat,
                profundidad: MTLPixelFormat, fondo: MTLClearColor) -> Lienzo? {
        if hecho == nil || hecho!.ancho != ancho || hecho!.alto != alto || hecho!.muestras != muestras {
            let dev = motor.dispositivo
            let dt = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: color, width: ancho, height: alto, mipmapped: false)
            dt.usage = [.renderTarget, .shaderRead]
            dt.storageMode = .private
            guard let t = dev.makeTexture(descriptor: dt) else { return nil }
            var msaa: MTLTexture?
            if muestras > 1 {
                let dm = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: color, width: ancho, height: alto, mipmapped: false)
                dm.textureType = .type2DMultisample
                dm.sampleCount = muestras
                dm.usage = .renderTarget
                dm.storageMode = .private
                msaa = dev.makeTexture(descriptor: dm)
            }
            var prof: MTLTexture?
            if profundidad != .invalid {
                let dp = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: profundidad, width: ancho, height: alto, mipmapped: false)
                if muestras > 1 {
                    dp.textureType = .type2DMultisample
                    dp.sampleCount = muestras
                }
                dp.usage = .renderTarget
                dp.storageMode = .private
                prof = dev.makeTexture(descriptor: dp)
            }
            hecho = (ancho, alto, muestras, t, msaa, prof)
        }
        guard let h = hecho else { return nil }
        let p = MTLRenderPassDescriptor()
        let c = p.colorAttachments[0]!
        if let m = h.msaa {
            c.texture = m
            c.resolveTexture = h.textura
            c.storeAction = .multisampleResolve
        } else {
            c.texture = h.textura
            c.storeAction = .store
        }
        c.loadAction = .clear
        c.clearColor = fondo
        if let d = h.prof {
            p.depthAttachment.texture = d
            p.depthAttachment.loadAction = .clear
            p.depthAttachment.clearDepth = 0
            p.depthAttachment.storeAction = .dontCare
        }
        return Lienzo(pasada: p, textura: h.textura)
    }

    /// La pasada que curva, en la pantalla.
    func curvar(_ enc: MTLRenderCommandEncoder, motor: MotorMetal, lienzo: MTLTexture, curva: [Float],
                color: MTLPixelFormat, profundidad: MTLPixelFormat, muestras: Int) throws {
        let t = try motor.tuberia(fuente: Self.fuente, claveFuente: "ojo-de-pez", vertice: "vs_pez", fragmento: "ps_pez",
                                  color: color, profundidad: profundidad, muestras: muestras, mezcla: false)
        enc.setRenderPipelineState(t)
        if let sin = motor.profundidad(escribe: false) { enc.setDepthStencilState(sin) }
        var u = SIMD4<Float>(curva[0], curva[1], curva[2], curva[3])
        enc.setFragmentBytes(&u, length: MemoryLayout<SIMD4<Float>>.size, index: 0)
        enc.setFragmentTexture(lienzo, index: 0)
        enc.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    }
}
