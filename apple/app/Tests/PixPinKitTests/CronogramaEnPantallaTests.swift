@testable import PixPinKit
import PixPinCore
import WebKit
import XCTest

/// El cronograma en el WebKit de verdad: lo que se ve con los dedos puestos
/// es lo que queda al soltar, y esconder partes no mueve las barras.
@MainActor
final class CronogramaEnPantallaTests: XCTestCase {
    private var web: WKWebView!
    private var ventana: UIWindow!

    /// Un `.xer` de 60 tareas, a la pagina que hace el nucleo.
    private func abrir() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var xer = """
        ERMHDR\t19.12\t2026-11-07\tProject\tadmin\tAdmin\tdbxDatabaseNoName\tProject Management\tUSD
        %T\tPROJECT
        %F\tproj_id\tproj_short_name\tday_hr_cnt
        %R\t1\tObra\t8
        %T\tPROJWBS
        %F\twbs_id\tproj_id\tparent_wbs_id\twbs_short_name\twbs_name\tseq_num\tproj_node_flag
        %R\t10\t1\t\tO\tObra\t0\tY
        %T\tTASK
        %F\ttask_id\tproj_id\twbs_id\ttask_code\ttask_name\ttask_type\ttarget_drtn_hr_cnt\ttarget_start_date\ttarget_end_date\tphys_complete_pct\ttotal_float_hr_cnt\tdriving_path_flag

        """
        for i in 0..<60 {
            let (m, d) = (i / 20 + 1, i % 20 + 1)
            xer += String(format: "%%R\t%d\t1\t10\tA%d\tActividad %d\tTT_Task\t40\t2026-%02d-%02d 08:00\t2026-%02d-%02d 17:00\t10\t0\tN\n",
                          100 + i, i, i, m, d, m, d + 6)
        }
        let fichero = dir.appendingPathComponent("obra.xer")
        try Data((xer + "%E\n").utf8).write(to: fichero)
        let nucleo = try Nucleo.abrir(raiz: dir.path, nombreDelAparato: "iPhone de prueba")
        let hecha = nucleo.paginaDeObra(ruta: fichero.path, textos: Lengua.catalogo)
        XCTAssertFalse(hecha.pagina.isEmpty, hecha.aviso)
        let html = URL(fileURLWithPath: hecha.pagina)
        web = WKWebView(frame: CGRect(x: 0, y: 0, width: 375, height: 700))
        ventana = UIWindow(frame: web.frame)
        ventana.addSubview(web)
        ventana.isHidden = false
        web.loadFileURL(html, allowingReadAccessTo: html.deletingLastPathComponent())
        for _ in 0..<100 {
            if (try? await web.evaluateJavaScript("typeof window.cronoZoom==='function'&&document.readyState==='complete'")) as? Bool == true { break }
            try await Task.sleep(for: .milliseconds(100))
        }
        _ = try await web.evaluateJavaScript(CronogramaEnPantalla.guion + ";0")
        _ = try await web.evaluateJavaScript("""
        window.mide=function(){var P=document.querySelector('.plan'),e=document.querySelector('.zona').getBoundingClientRect().height/P.getBoundingClientRect().height;
        return ['.gantt','.nom','.regla'].map(function(q){var x=document.querySelector(q);if(!x.getClientRects().length)return [0,0];
        var r=x.getBoundingClientRect();return [(r.left+scrollX)*e-scrollX,(r.top+scrollY)*e-scrollY]}).flat()};
        window.gesto=function(t,s){var v=new Event(t,{bubbles:true,cancelable:true});v.scale=s;v.clientX=187;v.clientY=350;document.body.dispatchEvent(v)};0
        """)
    }

    private func numeros(_ js: String) async throws -> [Double] {
        let r = try await web.evaluateJavaScript(js) as? [Double]
        return try XCTUnwrap(r)
    }

    func testAlSoltarQuedaDondeSeVeia() async throws {
        try await abrir()
        for escondido in ["", "sin-actividades sin-fechas sin-resumen"] {
            for hasta in [0.6, 1.7, 3.0] {
                let v = try await numeros("""
                (function(){pindeskEsconder('\(escondido)');cronoZoom(1);scrollTo(300,900);gesto('gesturestart',1);
                for(var i=1;i<=5;i++)gesto('gesturechange',Math.pow(\(hasta),i/5));var a=mide();gesto('gestureend',1);return a.concat(mide(),[cronoZoom()])})()
                """)
                XCTAssertEqual(v.count, 13)
                XCTAssertEqual(v[12], hasta, accuracy: 0.01)
                for i in 0..<6 {
                    XCTAssertEqual(v[i], v[i + 6], accuracy: 5, "«\(escondido)» a \(hasta): medida \(i) de \(v)")
                }
            }
        }
    }

    func testEsconderNoMueveLasBarras() async throws {
        try await abrir()
        for zoom in [1.0, 2.0, 0.7] {
            let v = try await numeros("""
            (function(){pindeskEsconder('');cronoZoom(\(zoom));scrollTo(500,900);var a=mide();pindeskEsconder('sin-actividades sin-fechas sin-resumen');var b=mide();
            return [a[0],a[1],b[0],b[1],document.querySelector('.nom').getClientRects().length,document.querySelector('.cabeza').getClientRects().length]})()
            """)
            XCTAssertEqual(v[0], v[2], accuracy: 1.5, "a \(zoom): \(v)")
            XCTAssertEqual(v[1], v[3], accuracy: 1.5, "a \(zoom): \(v)")
            XCTAssertEqual(v[4], 0)
            XCTAssertEqual(v[5], 0)
        }
    }

    /// Las actividades se ven y se quitan sin sacar la informacion general.
    func testCadaParteVaPorSuCuenta() async throws {
        try await abrir()
        let v = try await numeros("""
        (function(){var o=[];['sin-resumen','sin-actividades sin-resumen','sin-resumen','sin-actividades'].forEach(function(l){pindeskEsconder(l);
        ['.nom','.cabeza','.regla'].forEach(function(q){o.push(document.querySelector(q).getClientRects().length?1:0)})});return o})()
        """)
        XCTAssertEqual(v, [1, 0, 1, 0, 0, 1, 1, 0, 1, 0, 1, 1])
    }

    func testLoEscondidoSeRecuerda() {
        let antes = CronogramaEnPantalla.guardado
        defer { CronogramaEnPantalla.guardado = antes }
        CronogramaEnPantalla.guardado = [.fechas, .actividades]
        XCTAssertEqual(CronogramaEnPantalla.guardado, [.fechas, .actividades])
        XCTAssertTrue(CronogramaEnPantalla.esconder([.fechas, .actividades]).contains("'sin-actividades sin-fechas'"))
    }
}
