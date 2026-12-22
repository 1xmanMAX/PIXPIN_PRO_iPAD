// **El calendario de la Mesa** (Windows fd07781e y 8966a6d5, Mac b2c476fe):
// el Mes o la Semana (`VistaSemanaIPad`), con la misma barra: atras,
// adelante, «Hoy» si no se ve, y un menu con el modo y la fecha que manda.
//
// **El Mes**: las semanas con sus dias y las filas en barras (las de varios
// dias, seguidas; las que no caben, «+n»). Tocar una barra corrige su titulo,
// arrastrarla la cambia de dia (conserva hora y duracion) y tocar un dia
// anade una fila con esa fecha. El reparto es del nucleo (`MesaMac.mes`).

import PixPinCore
import SwiftUI

struct VistaCalendarioIPad: View {
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    let corregir: (_ fila: String) -> Void

    var body: some View {
        if m.mes(nil, carriles: 1)?.modo == "semana" {
            VistaSemanaIPad(t: t, m: m, corregir: corregir)
        } else {
            VistaMesIPad(t: t, m: m, corregir: corregir)
        }
    }
}

/// La barra del calendario, la misma en el Mes y en la Semana.
struct BarraDeCalendario: View {
    let titulo: String
    let modo: String
    let fecha: String?
    let fechas: [OpcionMac]
    let sinFecha: UInt32
    /// Se esta viendo el dia de hoy: «Hoy» sobra.
    let enHoy: Bool
    let soloLectura: Bool
    @ObservedObject var m: ModeloMesa
    /// −1 atras, 1 adelante, 0 a hoy.
    let ir: (Int) -> Void

    var body: some View {
        HStack(spacing: 0) {
            flecha("chevron.left", -1, "Anterior")
            Text(titulo)
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(Paleta.v2.texto)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
            flecha("chevron.right", 1, "Siguiente")
            Spacer(minLength: 4)
            if !enHoy {
                Button(Lengua.t("col-cal-hoy")) { ir(0) }
                    .font(.system(size: 14, weight: .medium))
                    .frame(minHeight: 40)
                    .padding(.horizontal, 6)
            }
            if !soloLectura { menu }
        }
        .padding(.horizontal, 8)
    }

    private var menu: some View {
        Menu {
            Section {
                opcion(Lengua.t("col-cal-mes"), modo != "semana") { m.ponerCalendario(modo: "mes") }
                opcion(Lengua.t("col-cal-semana"), modo == "semana") { m.ponerCalendario(modo: "semana") }
            }
            if !fechas.isEmpty {
                Section(sinFecha > 0 ? Lengua.t("col-cal-n-sin-fecha", ["d1": Int(sinFecha)]) : "") {
                    ForEach(fechas, id: \.id) { p in
                        opcion(p.nombre, p.id == fecha) { m.ponerCalendario(fecha: p.id) }
                    }
                }
            }
        } label: {
            HStack(spacing: 4) {
                Text(Lengua.t(modo == "semana" ? "col-cal-semana" : "col-cal-mes"))
                Image(systemName: "chevron.up.chevron.down").font(.system(size: 10))
            }
            .font(.system(size: 14, weight: .medium))
            .foregroundStyle(Paleta.v2.texto)
            .padding(.horizontal, 10)
            .frame(height: 32)
            .background(Paleta.v2.caja, in: Capsule())
            .frame(minHeight: 40)
            .contentShape(Rectangle())
        }
        .fixedSize()
    }

    @ViewBuilder
    private func opcion(_ rotulo: String, _ puesta: Bool, _ hacer: @escaping () -> Void) -> some View {
        Button(action: hacer) {
            if puesta { Label(rotulo, systemImage: "checkmark") } else { Text(rotulo) }
        }
    }

    private func flecha(_ simbolo: String, _ paso: Int, _ ayuda: String) -> some View {
        Button { ir(paso) } label: {
            Image(systemName: simbolo)
                .foregroundStyle(Paleta.v2.gris)
                .frame(width: 40, height: 40)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(ayuda)
    }
}

/// Lo que se ve cuando ninguna propiedad da la fecha.
struct SinFechaDeCalendario: View {
    var body: some View {
        Text(Lengua.t("col-cal-sin-propiedad"))
            .foregroundStyle(Paleta.v2.gris)
            .multilineTextAlignment(.center)
            .padding(32)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

extension DiaMac {
    var enCalendario: Date? {
        Calendar(identifier: .gregorian)
            .date(from: DateComponents(year: Int(anio), month: Int(mes), day: Int(numero)))
    }

    /// «lun»: 1 lunes … 7 domingo; los de Calendar empiezan en domingo.
    var abreviado: String { Calendar.current.shortWeekdaySymbols[Int(diaSemana % 7)] }
}

struct VistaMesIPad: View {
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    let corregir: (_ fila: String) -> Void
    /// El mes que se ve; nada, el de hoy.
    @State private var puesto: MesDeCalendario?
    /// El dia sobre el que se esta soltando una barra.
    @State private var encima: Int64?
    @Environment(\.horizontalSizeClass) private var clase

    private var altoBarra: CGFloat { clase == .compact ? 16 : 20 }
    private static let altoNumero: CGFloat = 26

    var body: some View {
        if let d = m.mes(puesto, carriles: 1) {
            VStack(spacing: 4) {
                BarraDeCalendario(titulo: titulo(d), modo: d.modo, fecha: d.fecha, fechas: d.fechas, sinFecha: d.sinFecha,
                                  enHoy: d.semanas.contains { $0.dias.contains { $0.hoy && $0.mes == d.mes } },
                                  soloLectura: t.soloLectura, m: m) { paso in
                    puesto = paso == 0 ? nil : MesDeCalendario(anio: d.anio, mes: d.mes).mas(paso)
                }
                if d.fecha == nil {
                    SinFechaDeCalendario()
                } else {
                    HStack(spacing: 0) {
                        ForEach(d.semanas.first?.dias ?? [], id: \.ordinal) { x in
                            Text(x.abreviado)
                                .font(.system(size: 11))
                                .foregroundStyle(Paleta.v2.gris)
                                .lineLimit(1)
                                .minimumScaleFactor(0.7)
                                .frame(maxWidth: .infinity)
                        }
                    }
                    rejilla
                }
            }
        }
    }

    /// Las semanas, repartidas en el alto que haya: caben las barras que
    /// quepan y las demas se cuentan.
    private var rejilla: some View {
        GeometryReader { g in
            let semanas = CGFloat(max(m.mes(puesto, carriles: 1)?.semanas.count ?? 6, 1))
            let alto = max(g.size.height / semanas, Self.altoNumero + altoBarra + 14)
            let caben = max(Int((alto - Self.altoNumero - 13) / (altoBarra + 2)), 1)
            if let d = m.mes(puesto, carriles: UInt32(caben)) {
                ScrollView {
                    VStack(spacing: 0) {
                        ForEach(Array(d.semanas.enumerated()), id: \.offset) { _, s in
                            semana(s, d, ancho: g.size.width / 7).frame(height: alto)
                        }
                    }
                }
                .scrollBounceBehavior(.basedOnSize)
            }
        }
    }

    private func titulo(_ d: MesMac) -> String {
        let c = DateComponents(year: Int(d.anio), month: Int(d.mes), day: 1)
        guard let f = Calendar(identifier: .gregorian).date(from: c) else { return "\(d.mes)/\(d.anio)" }
        return f.formatted(.dateTime.month(.wide).year())
    }

    private func semana(_ s: SemanaDelMesMac, _ d: MesMac, ancho: CGFloat) -> some View {
        ZStack(alignment: .topLeading) {
            HStack(spacing: 0) {
                ForEach(Array(zip(s.dias, s.ocultas)), id: \.0.ordinal) { x, ocultas in
                    celda(x, ocultas: ocultas, d)
                }
            }
            ForEach(Array(s.barras.enumerated()), id: \.offset) { _, b in
                barra(b, ancho: ancho, movible: d.movible)
            }
        }
    }

    @ViewBuilder
    private func barra(_ b: BarraSemanaMac, ancho: CGFloat, movible: Bool) -> some View {
        let antes: CGFloat = b.sigueAntes ? 0 : 2
        let despues: CGFloat = b.sigueDespues ? 0 : 2
        let titulo = b.titulo.isEmpty ? Lengua.t("col-fmt-sin-titulo") : b.titulo
        let pieza = Text(titulo)
            .font(.system(size: clase == .compact ? 10 : 12.5))
            .foregroundStyle(Paleta.v2.texto)
            .lineLimit(1)
            .padding(.horizontal, clase == .compact ? 3 : 6)
            .frame(width: max(ancho * CGFloat(b.col1 - b.col0 + 1) - antes - despues, 8), height: altoBarra, alignment: .leading)
            .background(Paleta.v2.acento.opacity(0.25), in: RoundedRectangle(cornerRadius: 4))
            .contentShape(Rectangle())
            .onTapGesture { if !t.soloLectura { corregir(b.fila) } }
            .accessibilityAddTraits(.isButton)
        Group {
            if movible { pieza.draggable(b.fila) } else { pieza }
        }
        .offset(x: ancho * CGFloat(b.col0) + antes, y: Self.altoNumero + CGFloat(b.carril) * (altoBarra + 2))
    }

    private func celda(_ x: DiaMac, ocultas: UInt32, _ d: MesMac) -> some View {
        let delMes = x.mes == d.mes
        return VStack(alignment: .leading, spacing: 0) {
            Text("\(x.numero)")
                .font(.system(size: 13, weight: x.hoy ? .bold : .regular))
                .foregroundStyle(x.hoy ? Color.white : (delMes ? Paleta.v2.texto : Paleta.v2.gris))
                .frame(width: 22, height: 22)
                .background(x.hoy ? Paleta.v2.azulLleno : Color.clear, in: Circle())
                .padding(.top, 2)
                .frame(maxWidth: .infinity)
            Spacer(minLength: 0)
            if ocultas > 0 {
                Text("+\(ocultas)")
                    .font(.system(size: 10))
                    .foregroundStyle(Paleta.v2.gris)
                    .padding(.leading, 4)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(encima == x.ordinal ? Paleta.v2.acento.opacity(0.15) : Color.clear)
        .overlay(alignment: .top) { Paleta.v2.linea.frame(height: 1) }
        .contentShape(Rectangle())
        .onTapGesture { if !t.soloLectura { nueva(x) } }
        .dropDestination(for: String.self) { filas, _ in
            guard d.movible, let f = filas.first else { return false }
            m.moverAlDia(f, x.ordinal)
            return true
        } isTargeted: { dentro in
            if dentro { encima = x.ordinal } else if encima == x.ordinal { encima = nil }
        }
    }

    private func nueva(_ x: DiaMac) {
        let dia = x.enCalendario?.formatted(date: .long, time: .omitted) ?? "\(x.numero)"
        CuadrosIPad.pedirTexto(Lengua.t("col-cal-nueva-el", ["d1": dia]), pista: Lengua.t("col-prop-nombre")) { titulo in
            if let titulo { m.nuevaFilaElDia(x.ordinal, titulo: titulo) }
        }
    }
}

/// Un mes del calendario, y el de `n` meses despues.
struct MesDeCalendario: Equatable {
    var anio: Int32
    var mes: UInt32

    func mas(_ n: Int) -> MesDeCalendario {
        let total = Int(anio) * 12 + Int(mes) - 1 + n
        return MesDeCalendario(anio: Int32(total / 12), mes: UInt32(total % 12 + 1))
    }
}

extension ModeloMesa {
    /// La hora de aqui menos la UTC, en minutos.
    private static var desfase: Int32 { Int32(TimeZone.current.secondsFromGMT() / 60) }

    /// Ese mes (nada: el de hoy) en la vista de calendario.
    func mes(_ q: MesDeCalendario?, carriles: UInt32) -> MesMac? {
        elegida.flatMap {
            mesa.mes(id: $0, anio: q?.anio, mes: q?.mes, locale: Lengua.catalogo.etiqueta(),
                     desfaseMin: Self.desfase, carriles: carriles)
        }
    }

    /// La semana de ese dia (nada: la de hoy) en la vista de calendario.
    func semana(_ ordinal: Int64?) -> SemanaMac? {
        elegida.flatMap {
            mesa.semana(id: $0, ordinal: ordinal, locale: Lengua.catalogo.etiqueta(), desfaseMin: Self.desfase)
        }
    }

    func ponerCalendario(fecha: String? = nil, modo: String? = nil) {
        cambiar { mesa.ponerCalendario(id: $0, fecha: fecha, modo: modo) }
    }

    func nuevaFilaElDia(_ ordinal: Int64, titulo: String) {
        cambiar { mesa.nuevaFilaElDia(id: $0, ordinal: ordinal, titulo: titulo) }
    }

    func moverAlDia(_ fila: String, _ ordinal: Int64) {
        cambiar { mesa.moverAlDia(id: $0, fila: fila, ordinal: ordinal, desfaseMin: Self.desfase) }
    }
}
