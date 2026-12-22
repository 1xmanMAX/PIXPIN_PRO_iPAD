// **La vista Semana del calendario** de la Mesa (Windows 8966a6d5, Mac
// fecccd50): los siete dias; arriba lo de todo el dia y lo de varios dias, en
// barras (tres carriles y «+n»), y debajo las 24 horas con sus bloques (los
// que se solapan, en columnas). Se abre en la primera hora con algo o a las
// 8:00. Un toque corrige el titulo. El reparto es del nucleo
// (`MesaMac.semana`).

import PixPinCore
import SwiftUI

struct VistaSemanaIPad: View {
    let t: TablaMac
    @ObservedObject var m: ModeloMesa
    let corregir: (_ fila: String) -> Void
    /// Un dia de la semana que se ve; nada, la de hoy.
    @State private var ancla: Int64?
    @Environment(\.horizontalSizeClass) private var clase

    private let altoHora: CGFloat = 52
    private let altoCarril: CGFloat = 22
    private var margen: CGFloat { clase == .compact ? 38 : 52 }
    private var letra: CGFloat { clase == .compact ? 10 : 12 }

    var body: some View {
        if let s = m.semana(ancla) {
            VStack(spacing: 6) {
                barra(s)
                if s.fecha == nil {
                    Text(Lengua.t("col-cal-sin-propiedad"))
                        .foregroundStyle(Paleta.v2.gris)
                        .multilineTextAlignment(.center)
                        .padding(32)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    dias(s)
                    if !s.barras.isEmpty { arriba(s) }
                    horas(s)
                }
            }
        }
    }

    /// La semana (atras, adelante, hoy) y, en su menu, que fecha manda.
    private func barra(_ s: SemanaMac) -> some View {
        HStack(spacing: 0) {
            flecha("chevron.left", dias: -7, s)
            if let a = s.dias.first, let b = s.dias.last {
                Text(Lengua.t("col-cal-del-al", ["d1": Self.fecha(a), "d2": Self.fecha(b)]))
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(Paleta.v2.texto)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
            }
            flecha("chevron.right", dias: 7, s)
            Spacer(minLength: 8)
            if !s.dias.contains(where: \.hoy) {
                Button(Lengua.t("col-cal-hoy")) { ancla = nil }
                    .font(.system(size: 14, weight: .medium))
                    .frame(minHeight: 40)
                    .padding(.horizontal, 8)
            }
            if !t.soloLectura, !s.fechas.isEmpty {
                Menu {
                    Section(s.sinFecha > 0 ? Lengua.t("col-cal-n-sin-fecha", ["d1": Int(s.sinFecha)]) : "") {
                        ForEach(s.fechas, id: \.id) { p in
                            Button { m.ponerCalendario(fecha: p.id) } label: {
                                if p.id == s.fecha { Label(p.nombre, systemImage: "checkmark") } else { Text(p.nombre) }
                            }
                        }
                    }
                } label: {
                    Image(systemName: "calendar")
                        .foregroundStyle(Paleta.v2.gris)
                        .frame(width: 40, height: 40)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel(s.fechas.first { $0.id == s.fecha }?.nombre ?? Lengua.t("col-cal-sin-propiedad"))
            }
        }
        .padding(.horizontal, 8)
    }

    private func flecha(_ simbolo: String, dias: Int64, _ s: SemanaMac) -> some View {
        Button { ancla = (s.dias.first?.ordinal ?? 0) + dias } label: {
            Image(systemName: simbolo)
                .foregroundStyle(Paleta.v2.gris)
                .frame(width: 40, height: 40)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(dias < 0 ? "Semana anterior" : "Semana siguiente")
    }

    private static func fecha(_ d: DiaMac) -> String {
        let c = DateComponents(year: Int(d.anio), month: Int(d.mes), day: Int(d.numero))
        guard let f = Calendar(identifier: .gregorian).date(from: c) else { return "\(d.numero)" }
        return f.formatted(.dateTime.day().month(.abbreviated))
    }

    private func dias(_ s: SemanaMac) -> some View {
        HStack(spacing: 0) {
            Color.clear.frame(width: margen, height: 1)
            ForEach(s.dias, id: \.ordinal) { d in
                VStack(spacing: 2) {
                    // 1 lunes … 7 domingo; los de Calendar empiezan en domingo.
                    Text(Calendar.current.shortWeekdaySymbols[Int(d.diaSemana % 7)])
                        .font(.system(size: 11))
                        .foregroundStyle(Paleta.v2.gris)
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                    Text("\(d.numero)")
                        .font(.system(size: 16, weight: d.hoy ? .bold : .regular))
                        .foregroundStyle(d.hoy ? Color.white : Paleta.v2.texto)
                        .frame(width: 30, height: 30)
                        .background(d.hoy ? Paleta.v2.azulLleno : Color.clear, in: Circle())
                }
                .frame(maxWidth: .infinity)
                .accessibilityElement(children: .combine)
            }
        }
        .padding(.trailing, 8)
    }

    /// Lo de todo el dia y lo de varios dias, en carriles.
    private func arriba(_ s: SemanaMac) -> some View {
        let carriles = CGFloat((s.barras.map(\.carril).max() ?? 0) + 1)
        return GeometryReader { g in
            let ancho = (g.size.width - margen) / 7
            ZStack(alignment: .topLeading) {
                if s.ocultas > 0 {
                    Text("+\(s.ocultas)")
                        .font(.system(size: 11))
                        .foregroundStyle(Paleta.v2.gris)
                        .frame(width: margen - 6, height: altoCarril, alignment: .trailing)
                }
                ForEach(Array(s.barras.enumerated()), id: \.offset) { _, b in
                    Button { corregir(b.fila) } label: {
                        Text(Self.titulo(b.titulo))
                            .font(.system(size: letra, weight: .medium))
                            .foregroundStyle(Paleta.v2.texto)
                            .lineLimit(1)
                            .padding(.horizontal, 4)
                            .frame(width: max(ancho * CGFloat(b.col1 - b.col0 + 1) - 2, 1), height: altoCarril - 3, alignment: .leading)
                            .background(Paleta.v2.acento.opacity(0.25), in: RoundedRectangle(cornerRadius: 4))
                    }
                    .buttonStyle(.plain)
                    .disabled(t.soloLectura)
                    .offset(x: margen + ancho * CGFloat(b.col0) + 1, y: CGFloat(b.carril) * altoCarril)
                }
            }
        }
        .frame(height: carriles * altoCarril)
        .padding(.trailing, 8)
    }

    /// Las 24 horas con sus bloques.
    private func horas(_ s: SemanaMac) -> some View {
        ScrollViewReader { lector in
            ScrollView {
                // Las filas de las horas dan el alto y son las anclas.
                VStack(spacing: 0) {
                    ForEach(0..<24, id: \.self) { h in
                        HStack(alignment: .top, spacing: 4) {
                            Text(String(format: "%02d:00", h))
                                .font(.system(size: 10).monospacedDigit())
                                .foregroundStyle(Paleta.v2.gris)
                                .frame(width: margen - 6, alignment: .trailing)
                            Paleta.v2.linea.frame(height: 1)
                        }
                        .frame(height: altoHora, alignment: .top)
                        .id(h)
                    }
                }
                .overlay {
                    GeometryReader { g in
                        let ancho = (g.size.width - margen) / 7
                        ZStack(alignment: .topLeading) {
                            ForEach(Array(s.bloques.enumerated()), id: \.offset) { _, b in bloque(b, ancho: ancho) }
                        }
                    }
                }
                .padding(.trailing, 8)
                .padding(.vertical, 6)
            }
            .onAppear { abrir(s, lector) }
            .onChange(of: s.dias.first?.ordinal) { _, _ in abrir(s, lector) }
        }
    }

    /// Con una hora de aire por encima de lo primero que hay.
    private func abrir(_ s: SemanaMac, _ lector: ScrollViewProxy) {
        lector.scrollTo(max(Int(s.primerMinuto / 60) - 1, 0), anchor: .top)
    }

    private func bloque(_ b: BloqueSemanaMac, ancho: CGFloat) -> some View {
        let w = ancho / CGFloat(max(b.columnas, 1))
        let alto = max(CGFloat(b.minutoHasta) - CGFloat(b.minutoDesde), 0) / 60 * altoHora
        let hora = String(format: "%02d:%02d", Int(b.minutoDesde / 60), Int(b.minutoDesde % 60))
        return Button { corregir(b.fila) } label: {
            VStack(alignment: .leading, spacing: 1) {
                Text(Self.titulo(b.titulo))
                    .font(.system(size: letra, weight: .medium))
                    .foregroundStyle(Paleta.v2.texto)
                    .lineLimit(3)
                if alto > 36 {
                    Text(hora).font(.system(size: letra - 1)).foregroundStyle(Paleta.v2.gris).lineLimit(1)
                }
            }
            .padding(.leading, 5).padding(.trailing, 1).padding(.vertical, 2)
            .frame(width: max(w - 2, 1), height: max(alto - 2, 20), alignment: .topLeading)
            .background(Paleta.v2.acento.opacity(0.22))
            .overlay(alignment: .leading) { Paleta.v2.acento.frame(width: 3) }
            .clipShape(RoundedRectangle(cornerRadius: 4))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(t.soloLectura)
        .accessibilityLabel("\(hora), \(Self.titulo(b.titulo))")
        .offset(x: margen + ancho * CGFloat(b.dia) + w * CGFloat(b.columna) + 1,
                y: CGFloat(b.minutoDesde) / 60 * altoHora + 1)
    }

    private static func titulo(_ s: String) -> String { s.isEmpty ? Lengua.t("col-fmt-sin-titulo") : s }
}

extension ModeloMesa {
    /// La semana de ese dia (nada: la de hoy) en la vista de calendario.
    func semana(_ ordinal: Int64?) -> SemanaMac? {
        elegida.flatMap {
            mesa.semana(id: $0, ordinal: ordinal, locale: Lengua.catalogo.etiqueta(),
                        desfaseMin: Int32(TimeZone.current.secondsFromGMT() / 60))
        }
    }

    func ponerCalendario(fecha: String) {
        cambiar { mesa.ponerCalendario(id: $0, fecha: fecha, modo: nil) }
    }
}
