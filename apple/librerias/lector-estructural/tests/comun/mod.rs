//! Los modelos sintéticos de las pruebas, escritos a mano para ellas (ninguno sale de un archivo real).
#![allow(dead_code)]

/// SAP2000 en kgf y cm: un pórtico de dos columnas y una viga, una losa, apoyos, cargas y una tabla de resultados.
pub const S2K: &str = r#"File C:\prueba\portico.s2k was saved on 1/1/26 at 10:00:00

TABLE:  "PROGRAM CONTROL"
   ProgramName=SAP2000   Version=24.0.0   CurrUnits="Kgf, cm, C"   SteelCode="AISC 360-16"

TABLE:  "PROJECT INFORMATION"
   Item="Project Name"   Data="Pórtico de prueba"

TABLE:  "COORDINATE SYSTEMS"
   Name=GLOBAL   Type=Cartesian   X=0   Y=0   Z=0   AboutZ=0   AboutY=0   AboutX=0
   Name=GIRADO   Type=Cartesian   X=1000   Y=0   Z=0   AboutZ=90   AboutY=0   AboutX=0

TABLE:  "JOINT COORDINATES"
   Joint=1   CoordSys=GLOBAL   CoordType=Cartesian   XorR=0   Y=0   Z=0
   Joint=2   CoordSys=GLOBAL   CoordType=Cartesian   XorR=0   Y=0   Z=300
   Joint=3   CoordSys=GLOBAL   CoordType=Cartesian   XorR=600   Y=0   Z=0
   Joint=4   CoordSys=GLOBAL   CoordType=Cartesian   XorR=600   Y=0   Z=300
   Joint=5   CoordSys=GLOBAL   CoordType=Cartesian   XorR=600   Y=500   Z=300
   Joint=6   CoordSys=GLOBAL   CoordType=Cartesian   XorR=0   Y=500   Z=300
   Joint=7   CoordSys=GIRADO   CoordType=Cartesian   XorR=100   Y=0   Z=0
   Joint=8   CoordSys=GLOBAL   CoordType=Cylindrical   XorR=200   T=90   Z=50

TABLE:  "CONNECTIVITY - FRAME"
   Frame=C1   JointI=1   JointJ=2   IsCurved=No
   Frame=C2   JointI=3   JointJ=4   IsCurved=No
   Frame=V1   JointI=2   JointJ=4 _
        IsCurved=No
   Frame=R1   JointI=1   JointJ=4   IsCurved=No
   Frame=MALA   JointI=1   JointJ=99   IsCurved=No

TABLE:  "CONNECTIVITY - AREA"
   Area=L1   NumJoints=4   Joint1=2   Joint2=4   Joint3=5   Joint4=6

TABLE:  "FRAME SECTION ASSIGNMENTS"
   Frame=C1   AutoSelect=N.A.   AnalSect=COL30X40   MatProp=Default
   Frame=C2   AutoSelect=N.A.   AnalSect=TUBO   MatProp=Default
   Frame=V1   AutoSelect=N.A.   AnalSect=W14X22   MatProp=Default
   Frame=R1   AutoSelect=N.A.   AnalSect=CAJA   MatProp=Default

TABLE:  "FRAME LOCAL AXES ASSIGNMENTS 1 - TYPICAL"
   Frame=C1   Angle=90

TABLE:  "FRAME INSERTION POINT ASSIGNMENTS"
   Frame=V1   CardinalPt="8 (Top Center)"

TABLE:  "FRAME SECTION PROPERTIES 01 - GENERAL"
   SectionName=COL30X40   Material=CONC280   Shape=Rectangular   t3=40   t2=30   Area=1200
   SectionName=TUBO   Material=A36   Shape=Pipe   t3=30   tw=1
   SectionName=CAJA   Material=A36   Shape=Box/Tube   t3=20   t2=15   tf=1   tw=1
   SectionName=W14X22   Material=A36   Shape="I/Wide Flange"   t3=34.9   t2=12.7   tf=0.84   tw=0.58   t2b=12.7   tfb=0.84

TABLE:  "AREA SECTION PROPERTIES"
   Section=LOSA15   Material=CONC280   AreaType=Shell   Type=Shell-Thin   Thickness=15   BendThick=15

TABLE:  "AREA SECTION ASSIGNMENTS"
   Area=L1   Section=LOSA15   MatProp=Default

TABLE:  "MATERIAL PROPERTIES 01 - GENERAL"
   Material=CONC280   Type=Concrete   SymType=Isotropic
   Material=A36   Type=Steel   SymType=Isotropic

TABLE:  "JOINT RESTRAINT ASSIGNMENTS"
   Joint=1   U1=Yes   U2=Yes   U3=Yes   R1=Yes   R2=Yes   R3=Yes
   Joint=3   U1=Yes   U2=Yes   U3=Yes   R1=No   R2=No   R3=No

TABLE:  "LOAD PATTERN DEFINITIONS"
   LoadPat=MUERTA   DesignType=Dead   SelfWtMult=1
   LoadPat=VIVA   DesignType=Live   SelfWtMult=0

TABLE:  "JOINT LOADS - FORCE"
   Joint=2   LoadPat=VIVA   CoordSys=GLOBAL   F1=500   F2=0   F3=0   M1=0   M2=0   M3=0

TABLE:  "FRAME LOADS - DISTRIBUTED"
   Frame=V1   LoadPat=MUERTA   CoordSys=GLOBAL   Type=Force   Dir=Gravity   DistType=RelDist   RelDistA=0   RelDistB=1   FOverLA=12   FOverLB=12

TABLE:  "AREA LOADS - UNIFORM"
   Area=L1   LoadPat=VIVA   CoordSys=GLOBAL   Dir=Gravity   UnifLoad=0.02

TABLE:  "COMBINATION DEFINITIONS"
   ComboName=U1   ComboType="Linear Add"   CaseName=MUERTA   ScaleFactor=1.4

TABLE:  "JOINT DISPLACEMENTS"
   Joint=2   OutputCase=MUERTA   CaseType=LinStatic   U1=0.012   U2=0   U3=-0.003

END TABLE DATA
"#;

/// ETABS en kN y m: dos pisos, columnas, vigas, un arriostre de dos pisos, un muro, una losa, un punto rebajado.
pub const E2K: &str = r#"$ File C:\prueba\edificio.e2k saved 1/1/2026 10:00:00

$ PROGRAM INFORMATION
  PROGRAM  "ETABS"  VERSION "21.0.0"

$ CONTROLS
  UNITS  "KN"  "M"  "C"
  TITLE2  "Edificio de prueba"

$ STORIES - IN SEQUENCE FROM TOP
  STORY "Piso2"  HEIGHT 3.5 MASTERSTORY "Yes"
  STORY "Piso1"  HEIGHT 4 SIMILARTO "Piso2"
  STORY "Base"  ELEV 1

$ GRIDS
  GRID "G1"  LABEL "A"  DIR "X"  COORD 0 VISIBLE "Yes"
  GRID "G1"  LABEL "B"  DIR "X"  COORD 6 VISIBLE "Yes"
  GRID "G1"  LABEL "1"  DIR "Y"  COORD 0 VISIBLE "Yes"

$ MATERIAL PROPERTIES
  MATERIAL  "H25"    TYPE "Concrete"    WEIGHTPERVOLUME 24
  MATERIAL  "A36"    TYPE "Steel"    WEIGHTPERVOLUME 77

$ FRAME SECTIONS
  FRAMESECTION  "C40"  MATERIAL "H25"  SHAPE "Concrete Rectangular"  D 0.4 B 0.4
  FRAMESECTION  "V30X50"  MATERIAL "H25"  SHAPE "Concrete Rectangular"  D 0.5 B 0.3
  FRAMESECTION  "CIRC"  MATERIAL "H25"  SHAPE "Concrete Circle"  D 0.5
  FRAMESECTION  "IPE300"  MATERIAL "A36"  SHAPE "IPE300"  FILE "EURO"

$ SLAB PROPERTIES
  SHELLPROP  "Losa20"  PROPTYPE  "Slab"  MATERIAL "H25"  MODELINGTYPE "ShellThin"  SLABTHICKNESS 0.2

$ WALL PROPERTIES
  SHELLPROP  "Muro25"  PROPTYPE  "Wall"  MATERIAL "H25"  MODELINGTYPE "ShellThin"  WALLTHICKNESS 0.25

$ POINT COORDINATES
  POINT "1"  0 0
  POINT "2"  6 0
  POINT "3"  6 5
  POINT "4"  0 5
  POINT "5"  3 0 0.5

$ LINE CONNECTIVITIES
  LINE  "C1"  COLUMN  "1"  "1"  1
  LINE  "C2"  COLUMN  "2"  "2"  1
  LINE  "B1"  BEAM  "1"  "2"  0
  LINE  "D1"  BRACE  "1"  "3"  2
  LINE  "SOLA"  BEAM  "3"  "4"  0

$ AREA CONNECTIVITIES
  AREA "F1"  FLOOR  4  "1"  "2"  "3"  "4"  0  0  0  0
  AREA "W1"  PANEL  4  "3"  "4"  "4"  "3"  1  1  0  0

$ POINT ASSIGNS
  POINTASSIGN  "1"  "Base"  RESTRAINT "UX UY UZ RX RY RZ"
  POINTASSIGN  "2"  "Base"  RESTRAINT "UX UY UZ"
  POINTASSIGN  "5"  "Piso1"  SPRINGPROP "PSpr1"

$ LINE ASSIGNS
  LINEASSIGN  "C1"  "Piso1"  SECTION "C40"  ANG 0
  LINEASSIGN  "C1"  "Piso2"  SECTION "CIRC"
  LINEASSIGN  "C2"  "Piso1"  SECTION "C40"
  LINEASSIGN  "B1"  "Piso1"  SECTION "V30X50"  CARDINALPT 8
  LINEASSIGN  "B1"  "Piso2"  SECTION "IPE300"  CARDINALPT 8
  LINEASSIGN  "D1"  "Piso2"  SECTION "IPE300"
  LINEASSIGN  "FANTASMA"  "Piso1"  SECTION "C40"

$ AREA ASSIGNS
  AREAASSIGN  "F1"  "Piso1"  SECTION "Losa20"
  AREAASSIGN  "F1"  "Piso2"  SECTION "Losa20"
  AREAASSIGN  "W1"  "Piso1"  SECTION "Muro25"

$ LOAD PATTERNS
  LOADPATTERN "Dead"  TYPE  "Dead"  SELFWEIGHT  1
  LOADPATTERN "Live"  TYPE  "Live"  SELFWEIGHT  0

$ FRAME OBJECT LOADS
  LINELOAD  "B1"  "Piso1"  TYPE "UNIFF"  DIR "GRAV"  LC "Dead"  FVAL 10

$ AREA OBJECT LOADS
  AREALOAD  "F1"  "Piso2"  TYPE "UNIFF"  DIR "GRAV"  LC "Live"  FVAL 2

$ LOAD COMBINATIONS
  COMBO "1.2D+1.6L"  TYPE "Linear Add"
  COMBO "1.2D+1.6L"  LOADCASE "Dead"  SF 1.2

  END
$ END OF MODEL FILE
"#;

/// SAFE como tablas de objetos (nombres «UniqueName», «Area» es la superficie).
pub const F2K: &str = r#"File "prueba.f2k"

TABLE:  "PROGRAM CONTROL"
   ProgramName=SAFE   Version=20.0.0   CurrUnits="tonf, m, C"

TABLE:  "POINT OBJECT CONNECTIVITY"
   UniqueName=1   "Is Auto Point"=No   X=0   Y=0   Z=0
   UniqueName=2   "Is Auto Point"=No   X=2   Y=0   Z=0
   UniqueName=3   "Is Auto Point"=No   X=2   Y=2   Z=0
   UniqueName=4   "Is Auto Point"=No   X=0   Y=2   Z=0

TABLE:  "FLOOR OBJECT CONNECTIVITY"
   "Unique Name"=Z1   UniquePt1=1   UniquePt2=2   UniquePt3=3   UniquePt4=4   Perimeter=8   Area=4

TABLE:  "SLAB PROPERTY DEFINITIONS"
   Name=Zapata   "Property Type"=Footing   Material=H210   "Slab Thickness"=0.5

TABLE:  "AREA ASSIGNMENTS - SECTION PROPERTIES"
   UniqueName=Z1   "Section Property"=Zapata   "Property Type"=Slab

TABLE:  "JOINT RESTRAINT ASSIGNMENTS"
   Joint=1   UX=Yes   UY=Yes   UZ=Yes   RX=No   RY=No   RZ=No
"#;

/// STAAD con Y arriba, en pies y kips, listas con TO/BY, generación de barras, placas y apoyos.
pub const STD: &str = r#"STAAD SPACE PORTICO DE PRUEBA
* un comentario
UNIT FEET KIP
JOINT COORDINATES
1 0 0 0; 2 0 10 0; 3 20 10 0; 4 20 0 0
5 0 10 15; 6 20 10 -
15
MEMBER INCIDENCES
1 1 2; 2 2 3; 3 4 3
4 2 5; 5 3 6
ELEMENT INCIDENCES SHELL
10 2 3 6 5
ELEMENT PROPERTY
10 THICKNESS 0.5
MEMBER PROPERTY AMERICAN
1 3 TABLE ST W12X26
2 PRIS YD 2 ZD 1
4 TO 5 PRIS YD 1.5
DEFINE MATERIAL START
ISOTROPIC CONCRETE
E 3150
TYPE CONCRETE
END DEFINE MATERIAL
CONSTANTS
BETA 90 MEMB 1
MATERIAL CONCRETE ALL
SUPPORTS
1 FIXED
4 PINNED
LOAD 1 LOADTYPE Dead TITLE PESO PROPIO
SELFWEIGHT Y -1
MEMBER LOAD
2 UNI GY -1.5
JOINT LOAD
5 FX 3
LOAD COMBINATION 10 ULTIMA
1 1.4
PERFORM ANALYSIS
FINISH
"#;

/// OpenSees en 2D (Y arriba) con un bucle, variables y una función.
pub const TCL: &str = r#"# units: kN, m
wipe
model BasicBuilder -ndm 2 -ndf 3
set H 3.0
set L 5.0
set pisos 2
proc columna {tag i j} {
    element elasticBeamColumn $tag $i $j 0.16 2.5e7 0.002133 1
}
node 1 0 0
node 2 $L 0
fix 1 1 1 1
fix 2 1 1 1
for {set k 1} {$k <= $pisos} {incr k} {
    set a [expr 2*$k + 1]
    set b [expr $a + 1]
    node $a 0 [expr $k*$H]
    node $b $L [expr $k*$H]
    columna [expr 10+$k] [expr $a-2] $a
    columna [expr 20+$k] [expr $b-2] $b
    element elasticBeamColumn [expr 30+$k] $a $b 0.15 2.5e7 0.003125 1
}
pattern Plain 1 Linear {
    load 5 10.0 0.0 0.0
}
recorder Node -file out.txt -node 5 -dof 1 disp
analyze 1
"#;

/// Robot en texto (ROBOT97).
pub const STR: &str = r#";+-----------------------------+
;! File Name: prueba ! ROBOT 97 v.30.0 !
;+-----------------------------+
ROBOT97

FRAme SPAce

NODes 4  ELEments 3

UNIts
LENgth=m	Force=kN

NODes
    1   0   0   0
    2   0   0   3
    3   4   0   3
    4   4   0   0

ELEments
    1   1   2
    2   2   3
    3   4   3

PROperties
"STEEL"
 1 3 RECT 300x400
 2 CHS 300x10

SUPports
 1 4  UX UY UZ RX RY RZ

LOAds
CASe # 1 PP
ELEments
	1to3 PZ=-1.0

END
"#;

/// La cabecera de un binario de CSI con miniatura y su gzip (sin modelo dentro).
pub fn binario(programa: &str, version: &str) -> Vec<u8> {
    let mut b = Vec::new();
    for t in [programa, version, version] {
        let mut x = t.as_bytes().to_vec();
        x.resize(16, b' ');
        b.extend(x);
    }
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    b.extend((png.len() as u32).to_le_bytes());
    b.extend(png);
    b.extend([0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 4, 0]);
    b
}

/// SAFE 2016 en tablas («.$sf», la copia que deja al lado del `.fdb`): puntos, una línea (columna), una losa con su
/// propiedad, un apoyo, una combinación y una carga de superficie.
pub const SF: &str = r#"File C:\prueba\losa.$sf was saved on 1/1/26 at 10:00:00

TABLE:  "PROGRAM CONTROL"
   ProgramName="SAFE 2016"   Version=16.0.2   CurrUnits="kN, m, C"

TABLE:  "OBJECT GEOMETRY - POINT COORDINATES"
   Point=1   GlobalX=0   GlobalY=0   GlobalZ=0   SpecialPt=No
   Point=2   GlobalX=6   GlobalY=0   GlobalZ=0   SpecialPt=No
   Point=3   GlobalX=6   GlobalY=5   GlobalZ=0   SpecialPt=No
   Point=4   GlobalX=0   GlobalY=5   GlobalZ=0   SpecialPt=No
   Point=5   GlobalX=3   GlobalY=2.5   GlobalZ=-3   SpecialPt=Yes

TABLE:  "OBJECT GEOMETRY - LINES 01 - GENERAL"
   Line=C1   PointI=5   PointJ=1

TABLE:  "OBJECT GEOMETRY - AREAS 01 - GENERAL"
   Area=L1   Point1=1   Point2=2   Point3=3   Point4=4   Auto=No

TABLE:  "SLAB PROPERTIES 01 - GENERAL"
   Slab=LOSA25   Type=Slab   ThickPlate=No

TABLE:  "SLAB PROPERTIES 02 - SOLID SLABS"
   Slab=LOSA25   Type=Slab   MatProp=C25   Thickness=0.25   Ortho=No

TABLE:  "COLUMN PROPERTIES 02 - RECTANGULAR"
   Column=C40   MatProp=C25   SecDim2=0.4   SecDim3=0.4

TABLE:  "SLAB PROPERTY ASSIGNMENTS"
   Area=L1   SlabProp=LOSA25

TABLE:  "COLUMN PROPERTY ASSIGNMENTS"
   Line=C1   ColProp=C40

TABLE:  "POINT RESTRAINT ASSIGNMENTS"
   Point=5   Ux=Yes   Uy=Yes   Uz=Yes   Rx=Yes   Ry=Yes   Rz=Yes

TABLE:  "LOAD COMBINATIONS"
   Combo=U1   Load=Dead   SF=1.4   Type="Linear Add"

TABLE:  "LOAD ASSIGNMENTS - SURFACE LOADS"
   Area=L1   LoadPat=Live   Dir=Gravity   UnifLoad=2
"#;
