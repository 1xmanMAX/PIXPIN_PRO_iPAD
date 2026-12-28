import SwiftUI

/// **Un cronograma en el visor de paginas**: lo que se esconde (los nombres,
/// el resumen, las fechas) y el acercar con los dedos. La pagina la hace el
/// nucleo (`pagina.rs`) y es la misma en todos los aparatos; esto es lo que
/// pone encima el iPhone y el iPad.
enum CronogramaEnPantalla {
    /// Las partes que se esconden, con la clase que las quita.
    enum Parte: String, CaseIterable {
        case actividades = "sin-actividades"
        /// La informacion general de la obra: el plazo, el avance, las fases.
        case resumen = "sin-resumen"
        case fechas = "sin-fechas"

        var nombre: LocalizedStringKey {
            switch self {
            case .actividades: "Actividades"
            case .resumen: "Información general"
            case .fechas: "Fechas"
            }
        }

        var icono: String {
            switch self {
            case .actividades: "list.bullet"
            case .resumen: "rectangle.topthird.inset.filled"
            case .fechas: "calendar"
            }
        }
    }

    private static let clave = "pinDesk.cronograma.escondido"

    /// Lo escondido, de una vez para otra.
    static var guardado: Set<Parte> {
        get { Set((UserDefaults.standard.stringArray(forKey: clave) ?? []).compactMap(Parte.init(rawValue:))) }
        set { UserDefaults.standard.set(newValue.map(\.rawValue).sorted(), forKey: clave) }
    }

    /// Lo que se le dice a la pagina para dejar escondido justo esto.
    static func esconder(_ partes: Set<Parte>) -> String {
        "window.pindeskEsconder&&pindeskEsconder('\(partes.map(\.rawValue).sorted().joined(separator: " "))')"
    }

    /// **El acercar, seguido.** Cambiar `--z` en cada paso rehace la pagina
    /// entera y va a saltos. Aqui, mientras duran los dedos, lo ya pintado se
    /// estira (una transformacion, sin rehacer nada) y al soltar se pinta una
    /// vez a su tamano, en el mismo sitio. Lo pegado (los nombres, las fechas)
    /// se corrige en el mismo paso, asi que no se despega. Los gestos de la
    /// propia pagina no llegan: se sumaban a estos.
    ///
    /// Los sitios, por `.zona` (que no lleva zoom). De dentro del plan solo
    /// valen los tamanos, y con su cuenta (`mide`): WebKit los da sin el zoom,
    /// y los sitios ademas mezclados con lo desplazado.
    static let guion = """
    (function(){if(window.pindeskEsconder)return;var d=document.documentElement;
    var Z=document.querySelector('.zona'),P=document.querySelector('.plan');if(!Z||!P)return;
    var N=P.querySelector('.nom'),T=[].slice.call(P.querySelectorAll('.th,.regla')),C=document.querySelector('.cabeza'),B=document.querySelector('.pie');
    var m=document.querySelector('meta[name=viewport]');if(!m){m=document.createElement('meta');m.name='viewport';document.head.appendChild(m)}
    m.content='width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no';
    var s=document.createElement('style');s.textContent='html:not(.anotada).sin-actividades .nom,html:not(.anotada).sin-actividades .dat,html:not(.anotada).sin-resumen .cabeza,html:not(.anotada).sin-fechas .th,html:not(.anotada).sin-fechas .regla{display:none}'
    +'html.sin-actividades .regla{border-radius:9px 9px 0 0}html.pellizcando .zona{will-change:transform;transform-origin:0 0}#pindesk-cero{position:fixed;left:0;top:0;width:0;height:0}@media print{html .zona,html .zona *{transform:none!important}}';
    document.head.appendChild(s);var cero=document.createElement('div');cero.id='pindesk-cero';document.body.appendChild(cero);
    var partes=['sin-actividades','sin-resumen','sin-fechas'];
    function mide(e,q){return e&&e.getClientRects().length?e.getBoundingClientRect()[q]*Z.getBoundingClientRect().height/(P.getBoundingClientRect().height||1):0}
    function barras(){var r=Z.getBoundingClientRect(),A=P.querySelector('.dat');
    return [r.left+mide(N,'width')+(A&&getComputedStyle(A).order=='0'?mide(A,'width'):0),r.top+mide(P.querySelector('.regla'),'height')]}
    window.pindeskEsconder=function(l){acabar();l=l?l.split(' '):[];var a=barras(),sale=d.classList.contains('sin-resumen')&&l.indexOf('sin-resumen')<0;
    partes.forEach(function(p){d.classList.toggle(p,l.indexOf(p)>=0)});
    var b=barras();scrollTo(scrollX+b[0]-a[0],sale?-9999:scrollY+b[1]-a[1])};
    var g=null;
    function empezar(x,y){acabar();if(d.classList.contains('anotada'))return;var r=Z.getBoundingClientRect(),z=cronoZoom(),k=r.height/(P.offsetHeight||1);
    g={l:r.left+scrollX,t:r.top+scrollY,z:z,n:z,W:P.offsetWidth*k,H:r.height,D:d.scrollHeight,y0:Math.min(0,scrollY),u:(x-r.left)/z,w:(y-r.top)/z,
    F:cero.getBoundingClientRect().top,min:Math.max(.1,Math.min(1,(innerWidth-32)/(+P.getAttribute('data-ancho')||1)))};
    d.classList.add('pellizcando')}
    function entre(v,a,b){return Math.max(a,Math.min(Math.max(a,b),v))}
    function mover(n,x,y){if(!g)return;n=Math.min(4,Math.max(g.min,n));if(!(n>0))return;var k=n/g.z,sx=scrollX,sy=scrollY,lx=g.l-sx,ty=g.t-sy;
    g.n=n;g.x=entre(g.l-x+g.u*n,0,g.l+g.W*k-innerWidth);g.y=entre(g.t-y+g.w*n,g.y0,g.D+g.H*(k-1)-innerHeight);
    var X=g.l-g.x,Y=g.t-g.y;Z.style.transform='translate('+(X-lx)+'px,'+(Y-ty)+'px) scale('+k+')';
    var dx=((Math.max(X+k,17)-X)/k-1-Math.max(0,16-lx))/g.z;
    var oy=Math.min(Math.max(0,g.F-ty-1),Math.max(0,g.H-48*g.z-2)),qy=Math.min(Math.max(Y+k,g.F),Y+Math.max(k,g.H*k-48*n-k)),dy=((qy-Y)/k-1-oy)/g.z;
    if(N)N.style.transform='translateX('+dx+'px)';T.forEach(function(e){e.style.transform='translateY('+dy+'px)'});
    if(C)C.style.transform='translateY('+(sy-g.y)+'px)';if(B)B.style.transform='translate('+(sx-g.x)+'px,'+(sy-g.y+g.H*(k-1))+'px)'}
    function acabar(){if(!g)return;var f=g;g=null;[Z,N,C,B].concat(T).forEach(function(e){if(e)e.style.transform=''});
    d.classList.remove('pellizcando');if(f.x==null)return;cronoZoom(f.n);scrollTo(f.x,f.y)}
    var a=null;
    function dos(t){var p=t[0],q=t[1];return[(p.clientX+q.clientX)/2,(p.clientY+q.clientY)/2,Math.max(1,Math.hypot(q.clientX-p.clientX,q.clientY-p.clientY))]}
    function toca(e){var t=e.touches;if(t.length<2){if(a){a=null;acabar()}return}
    e.stopImmediatePropagation();if(e.cancelable)e.preventDefault();var c=dos(t);
    if(e.type=='touchmove'&&a){mover(a.z*c[2]/a.d,c[0],c[1]);return}
    empezar(c[0],c[1]);a=g?{z:g.z,d:c[2]}:null}
    ['touchstart','touchmove','touchend','touchcancel'].forEach(function(n){addEventListener(n,toca,{passive:false,capture:true})});
    var conPanel=false;
    addEventListener('gesturestart',function(e){e.preventDefault();conPanel=!a;if(conPanel)empezar(e.clientX,e.clientY)},{passive:false});
    addEventListener('gesturechange',function(e){e.preventDefault();if(conPanel&&!a&&g)mover(g.z*e.scale,e.clientX,e.clientY)},{passive:false});
    addEventListener('gestureend',function(e){e.preventDefault();if(conPanel&&!a)acabar();conPanel=false},{passive:false})})()
    """
}

/// **Que se ve del cronograma**: un solo boton en la barra, con las tres
/// partes marcadas y, arriba, dejarlo en las barras o sacarlo todo.
struct MenuDelCronograma: View {
    @ObservedObject var c: ControladorHtmlIPad

    var body: some View {
        Menu {
            Button {
                c.escondido = c.escondido.isEmpty ? Set(CronogramaEnPantalla.Parte.allCases) : []
            } label: {
                if c.escondido.isEmpty {
                    Label("Solo las barras", systemImage: "chart.bar.xaxis")
                } else {
                    Label("Mostrar todo", systemImage: "rectangle.expand.vertical")
                }
            }
            Section {
                ForEach(CronogramaEnPantalla.Parte.allCases, id: \.self) { p in
                    Toggle(isOn: Binding(get: { !c.escondido.contains(p) },
                                         set: { ve in
                                             if ve { c.escondido.remove(p) } else { c.escondido.insert(p) }
                                         })) { Label(p.nombre, systemImage: p.icono) }
                }
            }
        } label: { IconoDeBarra("rectangle.split.2x1") }
            // Cada parte va por su cuenta: el menu sigue abierto al tocarlas.
            .menuActionDismissBehavior(.disabled)
            .help("Qué se ve")
            .accessibilityLabel("Qué se ve")
    }
}
