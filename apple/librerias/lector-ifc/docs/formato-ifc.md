# El formato IFC, como lo lee lector-ifc

Notas propias, escritas a partir de la documentación pública de buildingSMART (los esquemas EXPRESS de IFC2x3 TC1,
IFC4 ADD2 TC1 e IFC 4.3, y la documentación HTML de cada entidad) y de la norma ISO 10303-21. No se ha mirado el
código de ningún otro lector.

## 1. El archivo: STEP (ISO 10303-21)

Un `.ifc` es texto (normalmente ASCII; muchos programas meten UTF-8 aunque la norma no lo prevé):

```
ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('ViewDefinition [ReferenceView]'),'2;1');
FILE_NAME('obra.ifc','2026-11-09T10:00:00',('autor'),('empresa'),'preprocesador','programa','');
FILE_SCHEMA(('IFC4'));
ENDSEC;
DATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'Obra',$,$,$,$,(#7),#2);
#2=IFCUNITASSIGNMENT((#3));
...
ENDSEC;
END-ISO-10303-21;
```

- **Cabecera**: tres sentencias. `FILE_SCHEMA` dice la versión: `IFC2X3`, `IFC4`, `IFC4X3_ADD2`… `FILE_NAME` trae el
  nombre, la fecha, autores, organizaciones y el programa que lo escribió.
- **DATA**: una *instancia* por sentencia: `#n=TIPO(atributos);`. El número es solo una etiqueta (no tiene por qué
  ir seguido ni ordenado; puede haber referencias hacia delante). El tipo va en mayúsculas.
- Una sentencia termina en `;`, pero un `;` dentro de un texto no cuenta. Hay comentarios `/* … */`. Los saltos de
  línea dan igual: una entidad puede ocupar varias líneas o ir varias en una.
- Una *instancia compleja* (`#5=(IFCA(...)IFCB(...));`, el «mapeo externo») existe en STEP pero IFC no la usa.

### Los valores

| Escrito | Qué es |
|---|---|
| `$` | sin valor (atributo opcional vacío) |
| `*` | lo calcula el supertipo (atributo redeclarado como derivado) |
| `12`, `-3` | entero |
| `1.`, `0.5`, `-2.5E-3` | real (siempre con punto; el exponente con `E`) |
| `'texto'` | texto; `''` es una comilla |
| `.T.`, `.F.`, `.U.`, `.AREA.` | enumeración (los lógicos son enumeraciones) |
| `#12` | referencia a otra instancia |
| `"0A1F"` | binario en hexadecimal (el primer dígito dice cuántos bits sobran) |
| `(a,b,c)` | lista (agregado); puede anidarse |
| `IFCLABEL('x')` | valor «tipado»: un SELECT entre tipos simples dice cuál es |

### Los textos

Dentro de las comillas hay escapes: `\\` es una barra; `\S\c` es el carácter `c` + 128 de la página de códigos
activa (ISO 8859-1 si no se cambió con `\P?\`); `\X\hh` es un byte en hexadecimal; `\X2\hhhh…\X0\` son caracteres de
16 bits (UTF-16, con pares sustitutos) y `\X4\hhhhhhhh…\X0\` de 32. Ejemplo: `'Planta \X2\00F1\X0\'` es «Planta ñ».

### Cómo se lee rápido

Lo caro de un IFC grande no es el texto sino convertir millones de entidades en objetos. lector-ifc hace una sola
pasada que apunta, por entidad, su número, su tipo y dónde empieza `(` (12 bytes), y no decodifica nada más. Los
atributos de una entidad se leen cuando se piden, sin copiar los textos. Con el número se llega a la entidad por
una tabla directa (si los números son casi seguidos, que es lo normal) o por un mapa. Para repartir la pasada entre
hilos se corta el archivo en trozos y cada trozo empieza en el primer `;` seguido de `#n=`; como eso podría estar
dentro de un texto, al final se comprueba que cada trozo terminó donde empezó el siguiente.

## 2. El modelo IFC

IFC es un esquema EXPRESS (ISO 10303-11): entidades con herencia simple, atributos en orden fijo (primero los del
supertipo más alto), y atributos *inversos* que no se escriben (se deducen de las relaciones). Los atributos se
identifican por su **posición**, así que hay que saber el orden de cada entidad en cada versión. Casi todo lo que
importa está en la misma posición en 2x3, 4 y 4.3; las diferencias que tocan al lector están anotadas abajo.

### Raíz y productos

- Toda entidad «con raíz» (`IfcRoot`) empieza con `GlobalId` (22 caracteres en base 64, la clave estable),
  `OwnerHistory`, `Name`, `Description`.
- Un **producto** (`IfcProduct`: muros, losas, plantas, espacios…) sigue con `ObjectType`, `ObjectPlacement` (5) y
  `Representation` (6). Qué entidades son productos, espaciales, tipos o huecos se sacó de los tres esquemas EXPRESS
  (`herramientas/generar_tablas.py`); IFC 4.3.2 añade unas cuantas que el RC4 del esquema no tenía (IfcRoadPart,
  IfcRailwayPart, IfcBridgePart, IfcVehicle…), que se suman a mano.

### La estructura espacial

- `IfcProject` (sin colocación) → `IfcSite` → `IfcBuilding` → `IfcBuildingStorey` → `IfcSpace`, encadenados con
  `IfcRelAggregates(…, RelatingObject 4, RelatedObjects 5)`. En 4.3 aparecen `IfcFacility` (puentes, carreteras,
  vías) y `IfcFacilityPart`.
- Los elementos se colocan en la estructura con `IfcRelContainedInSpatialStructure(…, RelatedElements 4,
  RelatingStructure 5)`. Un elemento puede estar en un espacio; su planta es la del espacio.
- Las piezas de algo (los tramos de una escalera, los paneles de un muro cortina) cuelgan de ese algo por
  `IfcRelAggregates` (o `IfcRelNests`) y no están contenidas directamente: su planta es la de su conjunto.
- `IfcBuildingStorey.Elevation` (atributo 9) es la cota, en unidades del proyecto.

### Propiedades y cantidades

- `IfcRelDefinesByProperties(…, RelatedObjects 4, RelatingPropertyDefinition 5)`: en IFC4 el 5 puede ser una lista.
- `IfcPropertySet(…, Name 2, …, HasProperties 4)` con `IfcPropertySingleValue(Name, Description, NominalValue,
  Unit)`, `IfcPropertyEnumeratedValue`, `IfcPropertyListValue`, `IfcPropertyBoundedValue` (superior, inferior),
  `IfcPropertyTableValue`, `IfcPropertyReferenceValue` y `IfcComplexProperty` (anidada, `HasProperties` en el 3).
  El valor es tipado: `IFCLABEL('…')`, `IFCLENGTHMEASURE(2.5)`, `IFCBOOLEAN(.T.)`.
- `IfcElementQuantity(…, MethodOfMeasurement 4, Quantities 5)` con `IfcQuantityLength/Area/Volume/Count/Weight/Time`
  (`Name, Description, Unit, Valor` — IFC4 añade `Formula` al final) y `IfcPhysicalComplexQuantity`.
- El **tipo** de un objeto (`IfcWallType`…) por `IfcRelDefinesByType(…, RelatedObjects 4, RelatingType 5)`; los psets
  del tipo están en `IfcTypeObject.HasPropertySets` (5) y valen para todos sus objetos.

### Materiales

`IfcRelAssociatesMaterial(…, RelatedObjects 4, RelatingMaterial 5)`, al objeto o a su tipo. El material puede ser:
`IfcMaterial(Name[, Description, Category])`; `IfcMaterialLayerSetUsage` → `IfcMaterialLayerSet(MaterialLayers,
LayerSetName)` → `IfcMaterialLayer(Material, LayerThickness, IsVentilated[, Name…])`; `IfcMaterialList(Materials)`;
y en IFC4 `IfcMaterialConstituentSet` (constituyentes con fracción) e `IfcMaterialProfileSet(Usage)`.

### Colores

- `IfcStyledItem(Item, Styles, Name)` da estilo a un item de la geometría. En IFC2x3 los estilos van dentro de un
  `IfcPresentationStyleAssignment`; en IFC4 directos. `IfcSurfaceStyle(Name, Side, Styles)` →
  `IfcSurfaceStyleShading(SurfaceColour[, Transparency])` o `IfcSurfaceStyleRendering(SurfaceColour, Transparency,
  …)` → `IfcColourRgb(Name, Red, Green, Blue)` entre 0 y 1. La opacidad es `1 - Transparency`.
- Un material puede llevar su color: `IfcMaterialDefinitionRepresentation(…, Representations 2,
  RepresentedMaterial 3)` → `IfcStyledRepresentation` → `IfcStyledItem` sin item.
- IFC4: `IfcIndexedColourMap(MappedTo, Opacity, Colours, ColourIndex)` da un color por cara a un conjunto teselado.
- Orden que sigue lector-ifc: el estilo del item (o del item que lo contiene), el del material, y si no hay, uno
  por tipo de elemento.

### Unidades

`IfcProject.UnitsInContext` (8) → `IfcUnitAssignment(Units)`. `IfcSIUnit(Dimensions, UnitType, Prefix, Name)`:
`.LENGTHUNIT.` con prefijo `.MILLI.` es el milímetro (Revit y Archicad lo usan mucho). `IfcConversionBasedUnit(…,
UnitType, Name, ConversionFactor)` → `IfcMeasureWithUnit(ValueComponent, UnitComponent)`: el pie es 0.3048 × metro y
el grado 0.01745… × radián. Ojo: el `IfcSIUnit` del metro aparece también como base del pie; la unidad del
proyecto es la que está en la asignación, no la primera que se encuentra. Los ángulos (parámetros de arcos,
revoluciones) usan la unidad de ángulo plano.

## 3. La geometría

### Dónde está cada cosa

- `ObjectPlacement` es un `IfcLocalPlacement(PlacementRelTo, RelativePlacement)`: una cadena de colocaciones
  relativas hasta una sin padre. La posición en el mundo es el producto de todas.
- `IfcAxis2Placement3D(Location, Axis, RefDirection)`: origen, eje Z y una X aproximada que se proyecta sobre el
  plano normal a Z (sin `Axis`, Z = (0,0,1); sin `RefDirection`, X = (1,0,0)). `IfcAxis2Placement2D(Location,
  RefDirection)` en el plano.
- IFC 4.3: `IfcLinearPlacement` (a lo largo de un alineamiento) trae su posición cartesiana calculada en el atributo
  2, que es la que se usa. `IfcGridPlacement` no se lee.
- Las coordenadas de un modelo georreferenciado pueden ser enormes (cientos de km): lector-ifc entrega matrices en
  f64 y mallas en f32 en coordenadas locales, y tiene la opción de dar todo relativo al sitio.

### Las representaciones

`Representation` es un `IfcProductDefinitionShape(…, Representations 2)` con varias `IfcShapeRepresentation(
ContextOfItems, RepresentationIdentifier, RepresentationType, Items)`. Se dibuja la de identificador `Body`
(o `Facetation`, `Body-FallBack`, `Mesh`); las demás son ejes, huellas en planta, cajas…

### Los items que se triangulan

| Item | Atributos | Cómo |
|---|---|---|
| `IfcExtrudedAreaSolid` | SweptArea, Position, ExtrudedDirection, Depth | el perfil (en XY de Position) se barre a lo largo de la dirección; tapas triangulando el perfil |
| `IfcRevolvedAreaSolid` | SweptArea, Position, Axis (IfcAxis1Placement), Angle | el perfil gira alrededor del eje |
| `IfcSweptDiskSolid` | Directrix, Radius, InnerRadius, StartParam, EndParam | un tubo; sobre un círculo los parámetros son ángulos |
| `IfcSurfaceCurveSweptAreaSolid`, `IfcFixedReferenceSweptAreaSolid`, `IfcDirectrixCurveSweptAreaSolid` | SweptArea, Position, Directrix, StartParam, EndParam, referencia | el perfil a lo largo de la curva |
| `IfcFacetedBrep(Outer)` | `IfcClosedShell(CfsFaces)` → `IfcFace(Bounds)` → `IfcFaceOuterBound/IfcFaceBound(Bound, Orientation)` → `IfcPolyLoop(Polygon)` | cada cara plana con huecos; `Orientation .F.` invierte el lazo |
| `IfcAdvancedBrep` | caras `IfcAdvancedFace(Bounds, FaceSurface, SameSense)`, lazos de aristas con curva | caras planas exactas, cilíndricas desenrolladas, B-spline en rejilla |
| `IfcShellBasedSurfaceModel`, `IfcFaceBasedSurfaceModel` | caparazones o conjuntos de caras | como los b-reps, sin cerrar |
| `IfcTriangulatedFaceSet` | Coordinates, (Normals, Closed), CoordIndex (3), PnIndex | índices desde 1; `PnIndex` (si está) reindexa |
| `IfcPolygonalFaceSet` | Coordinates, Closed, Faces, PnIndex | `IfcIndexedPolygonalFace(CoordIndex)` y `…WithVoids(…, InnerCoordIndices)` |
| `IfcMappedItem` | MappingSource (`IfcRepresentationMap(MappingOrigin, MappedRepresentation)`), MappingTarget (operador) | una forma compartida: se triangula una vez y se entrega como instancias |
| `IfcBooleanResult`, `IfcBooleanClippingResult` | Operator, FirstOperand, SecondOperand | resta, unión, intersección |
| `IfcHalfSpaceSolid` | BaseSurface (`IfcPlane`), AgreementFlag | el semiespacio: con `.T.` la normal sale del material |
| `IfcPolygonalBoundedHalfSpace` | … + Position, PolygonalBoundary | el semiespacio cortado por el prisma del contorno |
| `IfcCsgSolid` y primitivas | `IfcBlock`, `IfcRightCircularCylinder`, `IfcRightCircularCone`, `IfcSphere`, `IfcRectangularPyramid` | directas |

En IFC 4.3 `Closed` y `Normals` de `IfcTriangulatedFaceSet` cambiaron de orden respecto de IFC4, pero `CoordIndex`
sigue en la posición 3.

### Los perfiles

`IfcProfileDef(ProfileType, ProfileName, …)`. Los paramétricos tienen `Position` (IfcAxis2Placement2D, opcional en
IFC4) en el 2 y están centrados en su caja (o en el alma):

- rectángulo (`XDim, YDim`), redondeado (+ `RoundingRadius`), hueco (+ `WallThickness, InnerFilletRadius,
  OuterFilletRadius`);
- círculo (`Radius`), círculo hueco (+ `WallThickness`), elipse (`SemiAxis1` en X, `SemiAxis2` en Y);
- I (`OverallWidth, OverallDepth, WebThickness, FlangeThickness, FilletRadius`), I asimétrica (ala inferior y
  superior distintas), L (`Depth, Width, Thickness, FilletRadius…`), U, C (`Depth, Width, WallThickness, Girth`), T,
  Z, trapecio (`BottomXDim, TopXDim, YDim, TopXOffset`). IFC2x3 añade al final atributos de centro de gravedad que
  no hacen falta para dibujar.
- `IfcArbitraryClosedProfileDef(…, OuterCurve)` y con huecos (`InnerCurves`), `IfcDerivedProfileDef(…, ParentProfile,
  Operator)` (un perfil transformado por un operador 2D), `IfcMirroredProfileDef` (el padre reflejado en su eje Y),
  `IfcCompositeProfileDef(…, Profiles)` y `IfcCenterLineProfileDef(…, Curve, Thickness)`.

### Las curvas

`IfcPolyline(Points)`; `IfcIndexedPolyCurve(Points, Segments, SelfIntersect)` con `IfcLineIndex` y `IfcArcIndex`
(arco por tres puntos); `IfcCompositeCurve(Segments)` con `IfcCompositeCurveSegment(Transition, SameSense,
ParentCurve)`; `IfcTrimmedCurve(BasisCurve, Trim1, Trim2, SenseAgreement, MasterRepresentation)` sobre círculos,
elipses y rectas (los recortes son puntos o `IFCPARAMETERVALUE`, en unidades de ángulo para las cónicas);
`IfcCircle(Position, Radius)`, `IfcEllipse`, `IfcLine(Pnt, Dir)` con `IfcVector(Orientation, Magnitude)`;
`IfcBSplineCurveWithKnots(Degree, ControlPointsList, CurveForm, ClosedCurve, SelfIntersect, KnotMultiplicities,
Knots, KnotSpec)` y la racional (`WeightsData`).

### Los operadores de las formas compartidas

`IfcCartesianTransformationOperator3D(Axis1, Axis2, LocalOrigin, Scale, Axis3)` (y `…NonUniform` con `Scale2,
Scale3`): ejes como en un placement (Z = Axis3, X = Axis1 proyectada), escala, y un espejo si Axis2 va al revés. La
forma mapeada se coloca con `MappingTarget × MappingOrigin` y después con la colocación del producto.

### Los huecos

`IfcRelVoidsElement(…, RelatingBuildingElement 4, RelatedOpeningElement 5)`: el `IfcOpeningElement` tiene su
propia colocación y forma, y se resta del elemento. La ventana que lo llena está en `IfcRelFillsElement`. Los huecos
no se dibujan. Un hueco puede tener varios sólidos que se tocan: se restan de uno en uno (juntos no forman un sólido
cerrado).

## 4. Versiones

| | IFC2x3 | IFC4 | IFC 4.3 |
|---|---|---|---|
| Teselados (`IfcTriangulatedFaceSet`…) | no | sí | sí |
| Estilos | dentro de `IfcPresentationStyleAssignment` | directos | directos |
| `Position` de los perfiles | obligatoria | opcional | opcional |
| Materiales por constituyentes y perfiles | no | sí | sí |
| Infraestructura (alineamientos, `IfcFacility`) | no | no | sí |
| `IfcWallStandardCase` y demás `*StandardCase` | sí | sí (obsoletos) | obsoletos |

## 5. `.ifczip`

Un zip normal (APPNOTE de PKWARE) con un `.ifc` dentro, comprimido con DEFLATE (RFC 1951) o guardado. Se busca el
final del directorio central en los últimos 64 KB, se recorre el directorio, se toma el primer `.ifc` y se
descomprime. Hay `.ifczip` con un `.ifcxml` dentro: ese no se lee (el XML de IFC queda para más adelante).
