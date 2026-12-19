import type { ManualSection } from '../helpContent';

export const schemaExportSection: ManualSection = {
	id: 'schema-export',
	heading: 'Exportación de esquema (XSD)',
	body: `
<p>¿Necesitas un XSD que describa un mensaje HL7 v2 para un pipeline
basado en XML, una integración contract-first o simplemente para
cargarlo en una herramienta de terceros? Abre <strong>Herramientas →
Exportar esquema del mensaje como XSD…</strong> — elige una versión de
HL7 y un tipo de mensaje, previsualiza el esquema generado y guárdalo
con un clic.</p>

<h3>Qué obtienes</h3>
<p>Un XSD autocontenido que sigue la estructura de elementos de HL7
v2.xml (segmentos, campos y componentes con los nombres de v2.xml), en la
forma sin espacio de nombres que usan Astraia y herramientas similares:
el esquema no declara <code>targetNamespace</code>, así que una instancia
no debe llevar el espacio de nombres de v2.xml
(<code>urn:hl7-org:v2xml</code>) para validar.</p>
<ul>
	<li>Un elemento raíz por mensaje (p. ej. <code>ADT_A01</code>) con un
		complex type inline que lista los segmentos y grupos de segmentos
		en orden.</li>
	<li>Cada segmento declarado como <code>xsd:complexType</code> de
		nivel superior (<code>MSH</code>, <code>PID</code>,
		<code>OBX</code>, …) con cada campo tipado según la referencia de
		tipos de dato HL7 (<code>XPN</code>, <code>CX</code>,
		<code>HD</code>, …).</li>
	<li>Tipos de dato compuestos expandidos en sus componentes; tipos de
		dato primitivos (<code>ST</code>, <code>ID</code>, <code>NM</code>, …)
		como restricciones <code>xsd:simpleType</code> sobre
		<code>xsd:string</code>.</li>
	<li>Cardinalidad preservada: <code>minOccurs="0"</code> para los
		campos opcionales, <code>maxOccurs="unbounded"</code> para los
		repetibles.</li>
	<li>Grupos como <code>ORM_O01.ORDER_DETAIL</code> representados con
		la convención de nombres <code>MESSAGE.GROUP</code>; los bloques
		de tipo choice definidos por HL7
		(<code>OBR | RQD | RQ1 | RXO | ODS | ODT</code>) se emiten como
		<code>xsd:choice</code>.</li>
	<li>Compilación garantizada bajo procesadores de esquema estrictos —
		las pocas estructuras HL7 cuya definición viola la regla Unique
		Particle Attribution de XSD se emiten como un choice relajado y
		anotado.</li>
</ul>

<h3>Acciones</h3>
<ul>
	<li><strong>Copiar</strong> — copia el XSD al portapapeles, práctico
		cuando quieres pegarlo en un editor o en un chat.</li>
	<li><strong>Guardar como…</strong> — abre el diálogo de archivos del
		sistema con <code>{MESSAGE}.xsd</code> como nombre por
		defecto.</li>
</ul>

<h3>Cobertura y niveles</h3>
<p>Se incluyen completas diez versiones de HL7: <strong>2.1, 2.2, 2.3,
2.3.1, 2.4, 2.5, 2.5.1, 2.6, 2.7 y 2.7.1</strong> — 2.320 estructuras
de mensaje seleccionables desde el desplegable de versiones.</p>
<p>HL7 v2.7.1 es una versión de corrección técnica de la 2.7 y usa las
mismas definiciones de mensaje, por lo que aparece marcada
<strong>(= v2.7)</strong> en el desplegable y exporta desde el catálogo
2.7.</p>
<p>El nivel gratuito exporta cuatro tipos de mensaje de alto uso en HL7
v2.5, de modo que el flujo típico de depuración MLLP queda totalmente
cubierto:</p>
<ul>
	<li><strong>ADT^A01</strong> — Admit / Visit Notification</li>
	<li><strong>ADT^A40</strong> — Merge Patient (Patient Identifier
		List)</li>
	<li><strong>ORM^O01</strong> — Order Message</li>
	<li><strong>ORU^R01</strong> — Unsolicited Observation Result</li>
</ul>
<p>Cualquier otro tipo de mensaje, o cualquier otra versión de HL7,
aparece marcado como <strong>(PRO)</strong> en el desplegable y requiere
una licencia Professional (o una prueba activa). Si intentas exportar
una entrada restringida, BridgeLab muestra un aviso de actualización que
apunta a <strong>Ayuda → Comprar una licencia</strong> (la página de precios) o
<strong>Ayuda → Activar Licencia</strong>.</p>

<h3>Nota sobre licencias</h3>
<p>BridgeLab no redistribuye ningún archivo XSD con copyright de HL7.
Los metadatos de esquema se reconstruyen a partir de las
especificaciones públicas de HL7 v2. HL7® es el estándar de origen y la
salida es una obra derivada con fines de interoperabilidad. Los
archivos generados no llevan cabecera de comentario; añade tu propio
aviso si tu política lo pide.</p>

<div class="info">Destino ideal: Astraia y aplicaciones de integración
similares que aceptan definiciones XSD escritas a mano para tipos de
mensaje que el motor no conoce de forma nativa. Exporta una vez, cárgalo
en el motor y sigue adelante.</div>
`,
};

export const fhirSection: ManualSection = {
	id: 'fhir',
	heading: 'Soporte FHIR',
	body: `
<p>BridgeLab detecta automáticamente los recursos FHIR cuando pegas o
abres un archivo cuyo primer carácter no blanco es <code>{</code> y que
contiene <code>"resourceType"</code>. El árbol cambia a una vista
específica de FHIR que muestra la jerarquía del recurso como rutas
JSON.</p>

<p>Otro JSON (un array, o un objeto sin <code>"resourceType"</code>) se
señala como que no es un recurso FHIR; un JSON que no se puede leer se
señala con la línea y la columna donde se interrumpe. Un texto que empieza por
<code>{</code> o <code>[</code> se lee como HL7 v2 solo cuando contiene una
cabecera de mensaje fuera de las cadenas entre comillas: el registro de un
motor de integración cuyas líneas empiezan con una marca de tiempo entre
corchetes o llaves (<code>[2026/03/02 08:00:07] …</code>) se lee como el
registro de cualquier otro motor, mientras que un recurso que contiene un
mensaje pegado en una cadena sigue siendo JSON, aunque la barra invertida o
los saltos de línea del mensaje no estén escapados.</p>

<h3>Formatos soportados</h3>
<ul>
	<li><strong>JSON</strong> - Patient, Observation, Bundle, DiagnosticReport,
		MedicationRequest y cualquier otro recurso FHIR R4/R5. La validación
		sigue FHIR R4: un recurso R5 se abre, se recorre y admite FHIRPath,
		pero los elementos que cambiaron en R5 se señalan según R4.</li>
	<li><strong>XML</strong> - los mismos recursos en codificación XML
		(<code>&lt;Patient xmlns="http://hl7.org/fhir"&gt;</code>).</li>
</ul>

<h3>Visualizador de Bundle (Pro)</h3>
<p><strong>Herramientas → Visualizador de Bundle FHIR</strong> abre una
vista de dos paneles cuando el mensaje activo es un Bundle:</p>
<ul>
	<li><strong>Panel izquierdo:</strong> lista de entradas con tipo de
		recurso, nombre visible (p. ej. nombre del Patient, código de la
		Observation), método de la solicitud y número de referencias que
		hace la entrada.</li>
	<li><strong>Panel derecho:</strong> la entrada seleccionada — sus
		detalles, las referencias que hace (cada una un enlace que navega
		hasta la entrada de destino), las entradas que la referencian y su
		JSON en bruto.</li>
</ul>
<p>Las <strong>referencias colgantes</strong> (que apuntan a entradas no
presentes en el Bundle) llevan una insignia <em>huérfana</em> y se cuentan
en la cabecera. Una referencia <code>#id</code> a un recurso contenido en
la entrada no lo es.</p>
<p>El conmutador <strong>Lista / Grafo</strong> cambia a un grafo de
referencias: cada entrada es un nodo (coloreado por tipo de recurso) y
cada <code>reference</code> una flecha dirigida. Haz clic en un nodo
para seleccionarlo — el panel de detalle lo sigue. Disponible hasta 150
entradas; los bundles más grandes usan la lista.</p>

<h3>Evaluador FHIRPath (Pro)</h3>
<p><kbd>Ctrl</kbd>+<kbd>P</kbd> o <strong>Herramientas → Evaluador FHIRPath</strong>
abre una consola interactiva donde escribes expresiones FHIRPath contra
el recurso actual.</p>
<p>El evaluador implementa el lenguaje FHIRPath 2.0: el conjunto
completo de operadores con la precedencia y la lógica de tres valores de
la especificación, y unas setenta funciones.</p>
<ul>
	<li><strong>Navegación:</strong> <code>Patient.name.family</code>,
		<code>Bundle.entry.resource</code>; los elementos choice se
		alcanzan por su nombre base — <code>Observation.value</code>
		encuentra <code>valueQuantity</code>. <code>ofType()</code>,
		<code>is</code> y <code>as</code> sobre un elemento de elección siguen
		el tipo escrito en su nombre:
		<code>Observation.effective.ofType(dateTime)</code> encuentra
		<code>effectiveDateTime</code> aunque solo contenga un día. En los
		demás casos el tipo se deduce del valor JSON</li>
	<li><strong>Indexación:</strong> <code>Patient.name[0].given</code></li>
	<li><strong>Filtros y proyección:</strong> <code>where()</code>,
		<code>select()</code>, <code>repeat()</code>,
		<code>ofType()</code>, con <code>$this</code> e
		<code>$index</code> disponibles dentro</li>
	<li><strong>Colecciones:</strong> <code>count()</code>,
		<code>first()</code>, <code>last()</code>, <code>tail()</code>,
		<code>skip()</code>, <code>take()</code>, <code>distinct()</code>,
		<code>sort()</code>, <code>union()</code>, <code>combine()</code>,
		<code>intersect()</code>, <code>exclude()</code>,
		<code>aggregate()</code></li>
	<li><strong>Lógica:</strong> <code>and</code>, <code>or</code>,
		<code>xor</code>, <code>implies</code>, <code>not()</code>,
		<code>exists()</code>, <code>all()</code>, <code>iif()</code> —
		con la colección vacía como valor «desconocido»</li>
	<li><strong>Cadenas:</strong> <code>substring()</code>,
		<code>matches()</code>, <code>replace()</code>,
		<code>split()</code>, <code>join()</code>, <code>encode()</code>,
		<code>escape()</code> y afines</li>
	<li><strong>Fechas y cantidades:</strong> literales de precisión
		parcial (<code>@2015</code>,
		<code>@2015-02-04T14:34:28+10:00</code>), aritmética con
		duraciones (<code>Patient.birthDate + 18 years</code>) y
		conversión de unidades dentro de una dimensión
		(<code>4 'g' = 4000 'mg'</code>); <code>lowBoundary()</code>,
		<code>highBoundary()</code> y <code>precision()</code> dan el
		intervalo que representa una fecha o un decimal y la precisión con
		que está escrito. Los decimales conservan las cifras con que se
		escriben, también en la aritmética, con <code>round()</code> y con
		<code>toDecimal()</code>
		(<code>6.30 + 1.00</code> da <code>7.30</code>), y los resultados
		las muestran así. Un cociente conserva todas sus cifras cuando
		termina (<code>0.3 / 0.1</code> da <code>3.0</code>,
		<code>6.30 / 2</code> da <code>3.15</code>), y también una cantidad
		convertida a otra unidad (<code>500 'g'</code> son
		<code>0.500 'kg'</code>). Uno que no termina nunca, como
		<code>1 / 3</code> o minutos en horas, se redondea como redondea la
		coma flotante, a unas 16 cifras, y queda vacío cuando un valor tiene
		más cifras que eso. Para un decimal que un recurso escribe con
		exponente, un caso que la especificación deja abierto,
		<code>toString()</code> escribe el valor sin exponente y
		<code>precision()</code> cuenta los decimales de esa forma:
		<code>9.5e2</code> da <code>950</code> y 0, <code>1.5E-3</code> da
		<code>0.0015</code> y 4. Sus límites, en cambio, siguen las cifras
		escritas: los de <code>9.5e2</code> son 945 y 955</li>
	<li><strong>Extras FHIR:</strong> <code>extension(url)</code>,
		<code>hasValue()</code> y <code>resolve()</code>, que sigue una
		Reference hacia un recurso contained o del Bundle</li>
	<li><strong>Depuración:</strong> <code>trace('etiqueta')</code> deja
		pasar su entrada y muestra los valores bajo el resultado, para ver
		qué produce una ruta larga a mitad de camino</li>
</ul>
<p>Comparar valores de distinta precisión devuelve la colección vacía en
lugar de adivinar: <code>@2015-02-04 = @2015-02</code> no es ni
verdadero ni falso, porque el segundo valor podría ser ese día u otro
del mismo mes.</p>
<p>Las últimas expresiones evaluadas aparecen como botones <em>Recientes</em>
junto a los ejemplos (hasta cuatro, mientras la aplicación siga abierta).
Cuando el texto del editor deja de analizarse, el panel y la barra de estado
lo indican: los resultados proceden entonces de la última versión válida del
recurso.</p>
<p><strong>Límites.</strong> Para que una expresión mal escrita no pueda
bloquear BridgeLab ni agotar su memoria, cada evaluación tiene límites: la
expresión se anida como máximo 64 niveles, una cadena que construye ocupa
como máximo 16 MB, todo lo que construye suma como máximo unos 512 MB, y
hace como máximo 50 millones de pasos de trabajo en como máximo 60
segundos. Al superar un límite, el panel muestra un error que lo nombra.
Las expresiones reales quedan muy por debajo; la forma habitual de
alcanzarlos son criterios anidados en criterios, como
<code>where(… .where(…).exists())</code>, donde cada nivel multiplica el
trabajo por la longitud de la lista.</p>

<h3>Validación FHIR</h3>
<p>F6 también funciona con los recursos FHIR. Los errores resaltan
elementos obligatorios ausentes (p. ej. <code>Observation.status</code>),
tipos de dato no válidos (gender distinto de male, female, other,
unknown) y problemas estructurales. Los perfiles declarados en
<code>meta.profile</code> se aplican cuando sus definiciones están
disponibles (véase <em>Validación de perfiles</em> más abajo); las
entradas malformadas se señalan como advertencias.</p>

<h3>Validación de perfiles (Pro)</h3>
<p>Por defecto un recurso FHIR se comprueba estructuralmente: si hay
<code>resourceType</code> y si se cumplen las reglas propias del recurso.
Contrastarlo con una <strong>StructureDefinition</strong> — la definición
real de lo que puede contener un Patient — requiere esas definiciones, que
se distribuyen como paquetes FHIR NPM.</p>
<p>El núcleo FHIR R4 (<code>hl7.fhir.r4.core</code> 4.0.1) está
<strong>integrado</strong>: las definiciones base están siempre — sin
conexión, en todas las ediciones, nada que descargar. <strong>Herramientas
→ Paquetes de perfiles FHIR…</strong> instala encima, desde un
<code>.tgz</code>, las guías de implementación nacionales o propias de tu
centro; un paquete instalado con las mismas definiciones sustituye a las
integradas, una versión más reciente las supera.</p>
<p>Un archivo de paquete puede ocupar como máximo 256 MB y descomprimirse
en como máximo 1 GB, sin ningún archivo interno de más de 64 MB. Una
carpeta, una tubería o un dispositivo elegidos como paquete se rechazan
enseguida, igual que un archivo que supere estos límites, con un mensaje
que dice cuál.</p>
<p>Lo que BridgeLab conserva de un paquete, su índice destilado, se lee en
cada arranque y permanece en memoria, así que tiene límites propios: como
máximo 32 MB, 50.000 definiciones y 500.000 entradas (elementos, sus tipos
y destinos de referencia, las partes de valores fijos y patrones), ninguna
URL, nombre, ruta o código de más de 4 KB y ningún valor fijo ni patrón de
más de 64 KB. Una descripción breve o un título de paquete de más de 4 KB
se recorta en su lugar, al instalar y al cargar un archivo destilado. Los
paquetes publicados quedan muy por debajo: los mayores, como el núcleo R5
y las extensiones entre versiones, conservan menos de 6 MB y 75.000
entradas. Un paquete que supere un límite no se instala, con un mensaje
que dice cuál. Un archivo destilado de la carpeta de paquetes que supere
uno (puesto ahí a mano o instalado por una versión anterior) no se carga,
ni se lee más allá del límite que supera, y el diálogo lo indica.</p>
<p>Cada validación FHIR comprueba, contra el núcleo integrado y lo que esté
instalado encima:</p>
<ul>
	<li><strong>Cardinalidad</strong> — un elemento obligatorio ausente, o un
		elemento <code>0..1</code> que se repite. En JSON también cuenta la
		forma: un elemento que puede repetirse es un array incluso con un solo
		valor (<code>"name": [{…}]</code>), y uno que no puede no lo es nunca
		(<code>"gender": "male"</code>). Los servidores rechazan la otra
		forma.</li>
	<li><strong>Tipos de elementos</strong> — un booleano escrito como
		cadena, un número donde corresponde un objeto.</li>
	<li><strong>Elementos choice</strong> — <code>value[x]</code> debe
		aparecer exactamente como una de <code>valueQuantity</code>,
		<code>valueString</code>, etc. Un <code>value</code> pelado, o dos
		formas a la vez, se informan.</li>
	<li><strong>Valores fijos y patrones</strong> — lo que el perfil
		fija.</li>
	<li><strong>Elementos desconocidos</strong> — un nombre que el perfil no
		define. Es la comprobación que caza una errata como
		<code>genderr</code> o un elemento que pertenece a otro tipo de
		recurso.</li>
</ul>
<p>Los perfiles declarados en <code>meta.profile</code> se aplican
automáticamente si el paquete que los define está instalado. Si no lo está,
el validador lo dice en lugar de informar en silencio un resultado limpio —
y cuando los perfiles sí se aplicaron, también lo dice, porque «sin
hallazgos» significa cosas muy distintas en cada caso.</p>
<p><strong>La terminología queda fuera del alcance.</strong> Un binding
<code>required</code> solo puede comprobarse expandiendo el ValueSet, lo que
implica los paquetes de terminología o un servidor. BridgeLab deja los
bindings sin comprobar en lugar de comprobarlos a medias.</p>
<p>Instalar un paquete requiere una licencia Professional. Los paquetes ya
instalados siguen validando en todos los niveles: una prueba caducada nunca
pone en rojo recursos que antes estaban limpios.</p>

<h3>Reglas FHIR personalizadas (Pro)</h3>
<p><strong>Herramientas → Reglas de validación FHIR…</strong> abre un editor
para tus propias comprobaciones. Se ejecutan junto a las integradas en cada
validación y se guardan como un plugin pack normal
(<code>plugins/fhir/user-rules.json</code>) que puedes copiar entre equipos o
versionar.</p>
<p>Una regla tiene una de dos formas:</p>
<ul>
	<li><strong>La expresión debe ser verdadera</strong> — un invariante
		FHIRPath, como FHIR escribe sus propias restricciones:
		<code>identifier.exists()</code>, o
		<code>value.exists() xor dataAbsentReason.exists()</code>.</li>
	<li><strong>Ruta + comprobación</strong> — un selector FHIRPath y algo
		que afirmar sobre los valores obtenidos: debe estar presente,
		cuántos, coincide con un patrón, uno de una lista, contiene un texto
		o un límite de longitud.</li>
</ul>
<p>Indica <strong>Tipo de recurso</strong> para limitar la regla a Patient,
Observation, etc., o déjalo vacío para aplicarla a todo. Una regla limitada
a un tipo también se dispara para los recursos correspondientes dentro de un
Bundle, informando el hallazgo en <code>entry[n].resource.…</code>.</p>
<p>Cada regla tiene los límites del Evaluador FHIRPath, y todas las
reglas de una validación comparten el doble: 100 millones de pasos y 120
segundos para el recurso y, en un Bundle, para cada entrada. Agotado ese
presupuesto, las reglas restantes no se ejecutan y un error indica cuántas
comprobaciones quedaron fuera, de modo que un resultado nunca parece
completo cuando no lo es.</p>
<p><strong>Probar en el recurso abierto</strong> ejecuta la regla que estás
editando sobre el recurso de la pestaña activa antes de guardarla, y muestra
qué valores seleccionó realmente — la forma más rápida de distinguir una
regla que pasa de una que nunca se ejecutó. Si el recurso abierto es de otro
tipo, el editor lo dice en lugar de informar un éxito. Si el presupuesto se
agota antes de listar todos los valores seleccionados, la prueba lo indica y
no se da por superada.</p>
<p>Las reglas ya escritas funcionan en todos los niveles; el editor requiere
una licencia Professional. Los packs escritos a mano están documentados en
<code>docs/PLUGINS.md</code>.</p>
<p>Guardar reescribe solo las reglas: todo lo demás que hayas escrito en el
archivo (un <code>$schema</code>, un responsable, un comentario en una
regla) se conserva. Si el archivo cambió en disco mientras el editor estaba
abierto — la regla de un compañero, un <code>git pull</code> — Guardar se
niega en lugar de sobrescribirlo; cierra y vuelve a abrir el editor para
ver las reglas actuales. También se rechazan dos reglas con el mismo id o
un patrón que no compila. Cuando el pack está desactivado en
<strong>Configuración → Plugins</strong>, o queda fuera por el límite
Community de packs activos, el editor lo indica: <em>Probar</em> sigue
mostrando lo que haría una regla, pero F6 no la ejecuta.</p>

<h3>Plantillas FHIR</h3>
<p><strong>Archivo → Nuevo Mensaje desde Plantilla...</strong> incluye una
categoría FHIR: un Patient mínimo, una Observation de presión arterial
con componentes y un Bundle de tipo transaction cuyas entradas se
referencian entre sí mediante <code>urn:uuid</code> — ábrelo y prueba la
vista de grafo del visualizador de Bundle.</p>
`,
};

export const v2FhirSection: ManualSection = {
	id: 'v2-fhir',
	heading: 'Conversión HL7 v2 → FHIR R4',
	body: `
<p><strong>Herramientas → Convertir a FHIR R4…</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd>) convierte el mensaje HL7 v2
del editor en un <code>Bundle</code> FHIR R4, en una pestaña nueva con el
nombre del mensaje (<em>ORU^R01 → FHIR</em>). El mensaje en sí queda como
está. La pestaña nueva es una pestaña FHIR normal: se valida enseguida, como
hace F6 (el núcleo R4 integrado, los paquetes instalados, tus reglas FHIR), y
junto al panel Validación se abre el panel <strong>Conversión</strong>.</p>

<h3>De dónde vienen los mapas</h3>
<p>BridgeLab sigue los mapas de la guía de implementación HL7 <em>Version 2
to FHIR</em>, versión 1.0.0 (paquete <code>hl7.fhir.uv.v2mappings</code>, HL7
International). Sus tablas están integradas en BridgeLab, compiladas de
antemano y corregidas donde no se pueden usar tal como se publicaron.
<code>THIRD-PARTY-NOTICES.md</code> indica la fuente, sus licencias (CC0-1.0
para el contenido, Apache-2.0 para el repositorio) y qué se ha cambiado. El
resultado es FHIR R4 (4.0.1) base.</p>

<h3>Mensajes admitidos</h3>
<ul>
	<li><strong>ADT</strong>: las estructuras ADT_A01, ADT_A02, ADT_A05,
		ADT_A06, ADT_A09, ADT_A11 y ADT_A17, y los eventos que las usan (A04,
		A08, A13, A14, A28, A31, A07, A10…). La guía no tiene mapa para
		ADT^A03: se convierte con el mapa de A01, y el informe lo dice.</li>
	<li><strong>ORU^R01</strong>: resultados de laboratorio (no la variante
		de microbiología).</li>
</ul>
<p>Cualquier otro mensaje se rechaza, con la lista de los mensajes que se
pueden convertir. Los campos se leen por posición: la guía mapea la v2.9 y
conserva los campos más antiguos, así que se convierten los mensajes desde
la v2.3; una versión más antigua o más reciente también se convierte, con una
nota.</p>

<h3>Qué mensaje</h3>
<p>En un texto con varios mensajes, aquel en el que está el cursor: el que
indica la barra de estado (<em>Mensaje 3 de 12</em>). Con el cursor antes
del primer mensaje (en las líneas de cabecera de un lote) es el primero;
después del último (en la línea vacía que deja un pegado), el último. Con
el cursor en una
línea entre dos mensajes no se convierte nada, y BridgeLab lo dice. En un
texto que se lee mensaje a mensaje (un log, un archivo de más de 16 MB) es el
mensaje actual. Los sobres de lote, las líneas de log y los bytes MLLP nunca
forman parte de él. El panel Conversión dice entonces <em>convertido el
mensaje 3 de 12</em>.</p>

<h3>El panel Conversión</h3>
<p>La cabecera muestra el mapa y la versión de la guía (<em>ORU_R01 · IG
v2-to-FHIR 1.0.0</em>), un mapa de reserva como A03 con el mapa de A01, los
recursos creados, y los errores y avisos de la validación; un clic abre el
panel Validación. Las notas informativas no se cuentan ahí: cada Bundle
convertido tiene una, por su <code>meta</code> ausente. Los botones abren el
visualizador de Bundle, copian el informe como texto y lo exportan en
JSON.</p>
<p>La lista dice qué no contiene el Bundle, y por qué: <em>PID-18 · Patient
Account Number · la guía no lo mapea</em>, con el valor tal como está en el
mensaje, y las notas de la conversión. Se agrupa por segmento o por motivo,
y se pueden mostrar u ocultar los valores no convertidos, los avisos y las
notas. Los valores técnicos que nadie espera en FHIR (los Set ID, MSH-1,
MSH-2) quedan ocultos hasta que marcas <em>Mostrar los valores
técnicos</em>. Un informe largo se dibuja página a página.</p>
<p>Un clic en una fila selecciona su campo en el mensaje, en el editor y en
el árbol, como un clic en el árbol. En un texto leído entero, el árbol lee
con las reglas del primer mensaje la línea de cabecera de un mensaje que
empieza con texto de log, y cada línea de uno que declara delimitadores
propios: el campo se
selecciona entonces en el editor, y su segmento en el árbol. Si la pestaña del mensaje se ha cerrado,
o su texto ha cambiado desde la conversión, las filas lo dicen: vuelve a
convertir el mensaje para seguirlas. <strong>Ver → Conversión</strong>
vuelve a mostrar el panel después de cerrarlo.</p>
<p>El panel pertenece a la pestaña convertida mientras la aplicación está
abierta: tras un reinicio la pestaña es una pestaña FHIR normal, sin
informe.</p>

<h3>Opciones</h3>
<p><strong>Configuración → Conversión FHIR</strong>:</p>
<ul>
	<li><strong>Tipo de Bundle</strong>: <em>message</em> (como la guía mapea
		MSH; MessageHeader primero), <em>collection</em> o
		<em>transaction</em> (cada entrada un POST).</li>
	<li><strong>Horas sin zona horaria</strong>: una hora v2 sin zona horaria
		toma la de MSH-7; si MSH-7 tampoco la indica, la zona horaria de este
		ordenador (que se muestra con su desfase actual) o un desfase fijo a tu
		elección. El informe dice cuándo se ha usado.</li>
	<li><strong>Los mismos id para el mismo mensaje</strong> (activado): id
		derivados del mensaje, así que volver a convertirlo da los mismos id
		(con la Provenance, la hora en que se registra la conversión cambia
		de todos modos); desactivado, id aleatorios nuevos cada vez.</li>
	<li><strong>Incluir los recursos Provenance</strong> (activado) que la
		guía crea a partir de MSH y EVN, y el que registra la conversión.</li>
	<li><strong>Crear una ServiceRequest para los resultados</strong>
		(desactivado): la guía solo crea una para un ORU "if a ServiceRequest
		needs to be created for the receiver". Lleva el médico solicitante
		(ORC-12, OBR-16), que no va a ningún otro sitio.</li>
	<li><strong>Diagnósticos (DG1)</strong>: problemas del paciente
		(Condition, por defecto), diagnósticos del encuentro (Encounter) o de un
		episodio de atención (EpisodeOfCare).</li>
	<li><strong>Incluir el mensaje original en la Provenance</strong>
		(desactivado), en base64, como un documento al que la Provenance
		remite: solo con los recursos Provenance. Ver
		<em>Privacidad</em>.</li>
</ul>

<h3>Qué decide BridgeLab</h3>
<p>Donde la guía deja una elección al implementador, o sus datos no se
pueden seguir al pie de la letra, decide BridgeLab, y el informe lo
dice:</p>
<ul>
	<li>Los id se derivan del mensaje (ver <em>Opciones</em>). Cada referencia
		a una entrada es su full URL <code>urn:uuid:</code>, y ninguna
		apunta a una entrada que no está; los recursos Provenance nombran el
		Bundle mismo por su identificador (MSH-10).</li>
	<li>Las filas que la guía aplica solo en un caso descrito con palabras
		las decide BridgeLab: algunas siguen las opciones de arriba (dónde va
		un DG1, la ServiceRequest de un ORU…), algunas se aplican siempre
		(AL1-4 como gravedad de la reacción, PID-19 como número
		de la seguridad social de EE. UU.…), algunas cuando se cumple una
		condición (OBR-2 y OBR-3 identifican el informe cuando ORC-2 y ORC-3
		están vacíos; una autoridad asignadora nombrada por un OID, un UUID
		o una URI es un sistema, si no una organización), y las demás se
		dejan fuera. Los valores que habría tomado una fila dejada fuera se
		listan con el motivo.</li>
	<li>Un elemento que R4 exige y el mensaje no da recibe un valor, con un
		aviso, cuando hay uno adecuado: un estado que el mensaje no indica es
		<code>unknown</code>, o <code>active</code> para una Coverage o un
		EpisodeOfCare (un registro enviado en un mensaje está vigente), y un
		Encounter sin clase recibe la clase "unknown". Los códigos de OBX-11
		para los que la guía no da un estado reciben el más cercano: R y S son
		<code>preliminary</code>, I es <code>registered</code>. Un recurso que
		no se puede completar no se crea, y el informe nombra el elemento que
		le faltaba.</li>
	<li>ADT^A03 se convierte con el mapa de A01.</li>
	<li>Las líneas de texto de un OBX (ST, TX, FT repetidos) forman un solo
		valor, unido con saltos de línea.</li>
	<li>Las entidades idénticas (una Organization, un Practitioner, una
		Location nombrados dos veces) se convierten en una sola entrada.</li>
</ul>

<h3>Límites</h3>
<ul>
	<li>El resultado es FHIR R4 base tal como lo mapea la guía: no se aplica
		ningún perfil nacional o local (US Core, los perfiles españoles…).</li>
	<li>La validación comprueba la estructura con R4; los códigos no se
		comprueban con sus value sets. Pasa también los Bundles importantes por
		el validador oficial de HL7.</li>
	<li>Un mensaje cada vez, solo de HL7 v2 a FHIR.</li>
</ul>

<h3>Privacidad</h3>
<p>Todo ocurre en este ordenador. El informe muestra los valores del
mensaje, datos del paciente incluidos: Copiar informe y Exportar informe
JSON los ponen en el portapapeles y en el archivo que elijas. Con los
recursos Provenance activados, <em>Incluir el mensaje original</em> pone el
mensaje entero en el Bundle, con todos los
datos del paciente que contiene, también los que el Bundle omite de otro
modo. Con las estadísticas de uso activadas, BridgeLab cuenta las
conversiones y no envía nada del mensaje.</p>

<h3>Edición</h3>
<p>La conversión en la aplicación forma parte de BridgeLab Pro, y de la
prueba; Community indica cómo pasar a Pro. <code>bridgelab-cli
convert</code> en la línea de comandos es gratuito.</p>
`,
};

export const pluginsSection: ManualSection = {
	id: 'plugins',
	heading: 'Packs de plugins',
	body: `
<p>Los packs de plugins te permiten ampliar el validador y el
anonimizador de BridgeLab <strong>sin escribir código</strong> y sin
permitir ninguna ejecución de código. Cada pack es un archivo JSON que
se coloca en una carpeta de usuario.</p>

<h3>Dónde viven los plugins</h3>
<p>Haz clic en <strong>Configuración → Plugins → Abrir carpeta de
plugins</strong> para mostrar el directorio en tu gestor de archivos. La
estructura es:</p>
<pre><code>&lt;config&gt;/BridgeLab/plugins/
├── validation/
│   ├── hospital-adt-rules.json
│   └── z-segment-checks.json
├── fhir/
│   └── user-rules.json
└── anonymization/
    └── eu-national-id.json</code></pre>

<p>En Windows la raíz es <code>%APPDATA%\\BridgeLab\\plugins</code>, en
macOS <code>~/Library/Application Support/BridgeLab/plugins</code>, en
Linux <code>~/.config/BridgeLab/plugins</code>.</p>

<p>Allí viven tres tipos de pack: reglas de validación HL7 v2
(<code>validation/</code>, abajo), reglas de validación FHIR
(<code>fhir/</code> — un invariante FHIRPath, o un selector más una
comprobación; véase <em>Soporte FHIR → Reglas FHIR
personalizadas</em>) y campos PHI adicionales para el anonimizador
(<code>anonymization/</code>, abajo).</p>

<p><strong>Todos los niveles tienen el mecanismo completo</strong> — los
tres tipos, cada comprobación, recarga y activación por pack. La única
diferencia es cuántos packs pueden estar activos a la vez: hasta
<strong>3</strong> en Community, ilimitados en Pro y Enterprise. El editor
integrado que escribe packs FHIR es Pro; un pack FHIR escrito a mano se
ejecuta en Community como cualquier otro.</p>

<h3>Pack de reglas de validación</h3>
<pre><code>{
  "id": "acme-adt-01",
  "name": "ACME ADT specific rules",
  "description": "Hospital-specific required fields",
  "version": "1.0",
  "enabled": true,
  "validation_rules": [
    {
      "rule_id": "ACME-PID-001",
      "severity": "error",
      "segment": "PID",
      "field": 3,
      "check": { "type": "not_empty" },
      "message": "PID-3 (Patient ID) is required"
    }
  ]
}</code></pre>

<h3>Tipos de comprobación soportados</h3>
<table>
	<tr><th>Comprobación</th><th>Parámetros</th><th>Ejemplo de uso</th></tr>
	<tr><td><code>not_empty</code></td><td>—</td>
		<td>El campo debe estar relleno.</td></tr>
	<tr><td><code>regex</code></td><td><code>pattern</code></td>
		<td>El apellido debe empezar por mayúscula.</td></tr>
	<tr><td><code>one_of</code></td><td><code>values[]</code></td>
		<td>La clase de paciente debe ser I, O, E.</td></tr>
	<tr><td><code>max_length</code></td><td><code>max</code></td>
		<td>MRN ≤ 16 caracteres.</td></tr>
	<tr><td><code>min_length</code></td><td><code>min</code></td>
		<td>SSN ≥ 9 dígitos.</td></tr>
	<tr><td><code>contains</code></td><td><code>value</code></td>
		<td>El número de visita debe contener un guion.</td></tr>
</table>
<p>Añade <code>"component": 1</code> para restringir una regla a un
componente concreto (p. ej. el apellido dentro de PID-5.1).</p>

<h3>Pack de reglas de anonimización</h3>
<pre><code>{
  "id": "eu-extra-phi",
  "name": "EU extra PHI fields",
  "enabled": true,
  "phi_rules": [
    { "segment": "ZPI", "field": 2,  "sensitivity": "high",
      "name": "National ID" }
  ]
}</code></pre>

<h3>Gestión de los packs</h3>
<p><strong>Configuración → Plugins</strong> lista cada pack con su
autor, versión, número de reglas y ruta. Activa o desactiva packs
individuales (la elección se conserva), haz clic en <em>Recargar</em>
tras editar un archivo, o en <em>Abrir carpeta de plugins</em> para
editarlos en tu IDE favorito.</p>

<div class="note">Los archivos que no se pueden analizar aparecen con un
banner de error rojo, pero no rompen el registro - el resto de tus packs
sigue funcionando.</div>

<p class="note">En el nivel Community puede haber hasta <strong>3
packs</strong> activos a la vez: los packs habilitados de más muestran
una insignia de "inactivo" y no aportan reglas hasta que se libera un
hueco (desactiva otro pack o actualiza tu licencia).</p>
`,
};

export const licensingSection: ManualSection = {
	id: 'licensing',
	heading: 'Licencias',
	body: `
<p>BridgeLab se distribuye con tres niveles. El reparto de
funcionalidades está pensado para que los usuarios Community puedan
hacer trabajo HL7 real del día a día para siempre, mientras que Pro y
Enterprise desbloquean las funciones que necesitan los equipos de
integración y los hospitales.</p>

<table>
	<tr><th>Funcionalidad</th><th>Community</th><th>Pro</th><th>Enterprise</th></tr>
	<tr><td>Editor HL7 v2.x, analizador, validación</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Análisis FHIR + vista de árbol</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Envío MLLP, HTTP GET sin cabecera de autenticación</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Conformidad con el núcleo FHIR R4 (integrado)</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Exportación XSD</td>
		<td>4 mensajes v2.5</td><td>Catálogo completo</td><td>Catálogo completo</td></tr>
	<tr><td>Detección de PHI (solo visualización)</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Packs de plugins (todos los tipos, todas las comprobaciones)</td>
		<td>3 activos a la vez</td><td>Ilimitados</td><td>Ilimitados</td></tr>
	<tr><td>Listener MLLP</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>HTTP POST/PUT/DELETE/PATCH, y autenticación en cualquier método</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Enmascaramiento de anonimización</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Exportación JSON/CSV</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Validación por lotes</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Paquetes de perfiles FHIR y editor de reglas</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Evaluador FHIRPath + Visualizador de Bundle</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Conversión HL7 v2 → FHIR R4</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Casos de prueba guardados</td>
		<td>10</td><td>Ilimitados</td><td>Ilimitados</td></tr>
	<tr><td>SOAP + soporte prioritario</td>
		<td>—</td><td>—</td><td>✓</td></tr>
</table>

<p class="note">Esta tabla se refiere a la aplicación de escritorio.
La <code>bridgelab-cli</code> gratuita no lee ninguna licencia: sus
comandos <code>anonymize</code>, <code>batch</code>, <code>convert</code>, <code>to-json</code>,
<code>fhirpath</code> y las comprobaciones con paquetes FHIR funcionan en
todas las ediciones; solo su exportación XSD se limita al conjunto
Community, y aplica el límite de 3 packs de plugins.</p>

<p class="note">Community conserva hasta <strong>3 packs de plugins
activos</strong> y <strong>10 casos de prueba guardados</strong>. Nada
se bloquea ni se elimina nunca: los casos de prueba guardados por
encima del límite (p. ej. durante una prueba) siguen visibles, editables
y ejecutables; los packs de plugins por encima del límite de 3 siguen
instalados y visibles, pero aparecen inactivos y no aplican reglas
hasta que se libere un hueco o se actualice la licencia. Solo los
guardados y activaciones nuevos por encima del límite piden una
actualización.</p>

<h3>Prueba</h3>
<p>El primer arranque inicia una <strong>prueba Pro de 14 días</strong>
con todas las funciones Pro habilitadas. El banner de prueba (amarillo)
se puede descartar; cuando quedan 3 días se vuelve rojo y permanece
visible como recordatorio.</p>

<p>Cuando la prueba expira, BridgeLab <strong>no deja de
funcionar</strong> - vuelve al nivel Community y el banner te invita a
actualizar. Tus mensajes, tu configuración, tus plugins y tus casos de
prueba permanecen intactos.</p>

<h3>Actualizaciones</h3>
<p>No se consulta nada hasta que decidas. La primera vez que se inicia,
BridgeLab pregunta, con un banner en la parte superior de la ventana, si
puede buscar nuevas versiones (el programa de instalación de Windows, el <code>.exe</code>, lo pregunta
durante la instalación, y entonces la aplicación no vuelve a hacerlo).
<em>Sí, comprobar</em> y <em>No</em> se guardan en Configuración →
Privacidad; cerrar el banner sin responder vuelve a preguntar en el
siguiente inicio.</p>
<p>Una vez al día, unos segundos después de iniciar, BridgeLab consulta a
GitHub (<code>api.github.com</code>) la última versión. Si hay una más
reciente aparece un banner con <em>Descargar</em> (abre la página de la
versión), <em>Omitir esta versión</em> y un botón de cierre; no se instala
nada automáticamente. La consulta no contiene nada sobre ti, el equipo o
tus archivos, y sin acceso a internet se omite en silencio. Se desactiva
en <strong>Configuración → Privacidad → Buscar nuevas versiones al
iniciar</strong>; <strong>Ayuda → Buscar actualizaciones</strong> funciona
siempre bajo demanda.</p>
<p>El instalador de Windows hace la misma pregunta en la primera
instalación (<em>Sí</em> por defecto; una instalación silenciosa no
pregunta, ni tampoco el paquete <code>.msi</code>: entonces pregunta la
aplicación en su banner). En equipos gestionados el administrador puede desactivar la
comprobación para todos los usuarios, y la casilla de Configuración
aparece bloqueada: un archivo
<code>policy.json</code> con <code>{"disable_update_check": true}</code> en
<code>%ProgramData%\\BridgeLab\\</code> (Windows),
<code>/Library/Application Support/BridgeLab/</code> (macOS) o
<code>/etc/bridgelab/</code> (Linux). En Windows el archivo y su carpeta
deben pertenecer a Administrators o a SYSTEM, como ocurre cuando los crea
un administrador o una herramienta de despliegue, y solo Administrators,
SYSTEM y TrustedInstaller deben poder modificar el archivo (escribirlo, o
borrarlo o sustituirlo en la carpeta; el permiso predeterminado de la
carpeta que deja a los usuarios crear archivos no es un problema). Si no,
se ignora, y <strong>Configuración → Privacidad</strong> indica por qué.
Un archivo que no es JSON válido también se
ignora, y <strong>Configuración → Privacidad</strong> lo indica, con el
archivo y el motivo.</p>
<p>La variable de entorno <code>BRIDGELAB_DISABLE_UPDATE_CHECK=1</code>
hace lo mismo, pero solo para un BridgeLab iniciado con ella en su
entorno, así que para todo el equipo solo donde se define a nivel de
sistema: en Windows como variable del sistema (llega a cada usuario en su
siguiente inicio de sesión); en Linux en <code>/etc/environment</code>,
que se lee al iniciar sesión (un perfil de la shell como
<code>~/.bashrc</code> no llega a una aplicación abierta desde el menú).
En macOS una aplicación abierta desde el Finder, el Dock o Spotlight no
ve las variables definidas en los perfiles de la shell: usa allí
<code>policy.json</code>.</p>
<p><strong>Ayuda → Acerca de BridgeLab</strong> muestra la versión y su
código de compilación (por ejemplo <em>Compilación 20261120.1ea84f3</em>,
la fecha y la revisión del código fuente). Indica ambos cuando contactes
con el soporte, para que sepamos exactamente qué compilación usas;
<code>bridgelab-cli --version</code> muestra el mismo código.</p>

<h3>Comprar una licencia</h3>
<p><strong>Ayuda → Comprar una licencia…</strong> abre en el navegador
la sección de precios del sitio de BridgeLab, donde Professional y
Enterprise se compran en línea con tarjeta; el código de activación
llega por correo. La misma página está a un clic de los botones
<em>Precios y compra</em> del diálogo de activación, del botón
<em>Comparar planes</em> del banner de prueba. ¿Necesitas factura, orden de compra o presupuesto? Escribe a
<a href="mailto:info@techemv.it">info@techemv.it</a>.</p>

<h3>Activación</h3>
<p>Abre el diálogo de activación desde:</p>
<ul>
	<li><strong>Configuración → Activación de Licencia</strong></li>
	<li><strong>Ayuda → Activar Licencia</strong></li>
	<li>El botón <em>Activar</em> del banner de prueba</li>
</ul>

<p><strong>Activación en línea (predeterminada):</strong> tras la
compra recibes por correo un código de activación del tipo
<code>BL-PRO-XXXX-XXXX-XXXX</code>. Pégalo en el campo de la clave: la
aplicación lo intercambia con una sola llamada HTTPS por una licencia
firmada vinculada a este equipo. Usa <em>Desactivar</em> para liberar
el puesto antes de cambiar de ordenador.</p>

<p>&iquest;Has renovado la suscripci&oacute;n? Pulsa <em>Actualizar
licencia</em> en el di&aacute;logo para recuperar al instante la nueva
fecha — o no hagas nada: en los 14 d&iacute;as previos al vencimiento
la aplicaci&oacute;n la recupera sola al arrancar, en silencio (nunca
errores en equipos sin conexi&oacute;n).</p>

<p><strong>Clave sin conexión (entornos aislados / air-gapped):</strong>
escribe a <a href="mailto:info@techemv.it">info@techemv.it</a> con tu
<strong>ID de Hardware</strong> (se muestra bajo "¿Necesitas una clave
sin conexión?" en el diálogo de activación y también en
Configuración → Activación de Licencia). TECHEMV SRL te devuelve una licencia firmada
vinculada a tu máquina — nunca se necesita acceso a internet. El
diálogo muestra el nombre del titular y las funciones incluidas antes
de la activación.</p>

<h3>Verificación offline</h3>
<p>Sea cual sea el flujo utilizado, la verificación ordinaria de la
licencia es puramente local - la aplicación nunca necesita contactar
con el servidor de licencias para seguir funcionando. El servidor
solo se contacta para: la activación con código; la comprobación
automática al arrancar para las licencias activadas en línea - una vez
por semana, y una vez al día en los 14 días previos al vencimiento y
después de este - que recoge una renovación y, si el código ha sido
revocado (por ejemplo tras un reembolso), devuelve la aplicación a
Community; la liberación del puesto con <em>Desactivar</em>; y las
estadísticas de uso opt-in. Si el servidor no es accesible, la
comprobación no cambia nada. La clave lleva una firma Ed25519 que la
aplicación verifica contra una clave pública integrada.</p>

<h3>Privacidad y estadísticas de uso</h3>
<p>BridgeLab puede enviar <strong>estadísticas de uso</strong> a
TECHEMV — desactivadas por defecto, activables en
<strong>Configuración → Privacidad</strong>. Si están activas, el
envío automático ocurre como máximo una vez al día; el botón
<em>Enviar ahora</em> transmite de inmediato. Cada informe contiene
el nombre del producto, la versión de la aplicación, el sistema
operativo y la arquitectura del procesador, el idioma de la interfaz,
el tipo de licencia, los días desde la instalación, el número de packs
de plugins activos, contadores de uso, la fecha y hora del envío, un
<strong>ID de instalación aleatorio</strong> y — solo
para licencias activadas en línea — el <strong>código de
activación</strong> (usado para señalar una licencia revocada). Los
datos son por tanto <strong>seudónimos</strong>, no totalmente
anónimos: nunca se envían contenidos de mensajes, nombres de archivo,
nombres de host, nombres de usuario ni datos de pacientes, y el JSON
exacto puede inspeccionarse con <em>Mostrar lo que se envía</em>. Con
el interruptor apagado (el valor por defecto) no se transmite nada, y
los problemas de red nunca producen errores: una instalación
totalmente sin conexión es un escenario normal y soportado.</p>
<p>En equipos gestionados, el administrador puede forzar la
desactivación de las estadísticas de uso para todos los usuarios: añade
<code>"disable_telemetry": true</code> al mismo <code>policy.json</code>
que se usa para la comprobación de versiones, o define
<code>BRIDGELAB_DISABLE_TELEMETRY=1</code> donde BridgeLab la vea (con las
mismas reglas que la variable de la comprobación de versiones, arriba).
Entonces no se envía nada,
elija lo que elija el usuario, y la casilla de Ajustes aparece
bloqueada.</p>
`,
};

export const shortcutsSection: ManualSection = {
	id: 'shortcuts',
	heading: 'Atajos de teclado',
	body: `
<p>Los atajos de BridgeLab son configurables por el usuario en
<strong>Configuración → Atajos de Teclado</strong>. Haz clic en
cualquier asignación, pulsa una combinación de teclas nueva y confirma
con OK.</p>

<h3>Valores predeterminados</h3>
<table>
	<tr><td><kbd>Ctrl</kbd>+<kbd>O</kbd></td><td>Abrir archivo</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>N</kbd></td><td>Nuevo desde plantilla</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>L</kbd></td><td>Biblioteca de casos de prueba</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>S</kbd></td><td>Guardar</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></td><td>Guardar como</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>W</kbd></td><td>Cerrar pestaña</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>B</kbd></td><td>Mostrar/ocultar árbol</td></tr>
	<tr><td><kbd>F6</kbd></td><td>Validar</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>K</kbd></td><td>Panel de comunicación</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>P</kbd></td><td>Panel FHIRPath</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>J</kbd></td><td>Panel de validación</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd></td><td>Cuadrícula de segmentos</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd></td><td>Panel de interpretación</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd></td><td>Lista de mensajes</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>AvPág</kbd></td><td>Mensaje siguiente</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>RePág</kbd></td><td>Mensaje anterior</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd></td><td>Convertir a FHIR R4</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>,</kbd></td><td>Configuración</td></tr>
	<tr><td><kbd>F1</kbd></td><td>Este manual de usuario, en su propia ventana: pulsar F1 otra vez la trae al frente, y cerrar la ventana principal también la cierra</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd></td><td>Paleta de comandos del editor (todos los comandos de Monaco: ir a la línea, plegar, mayúsculas/minúsculas, ordenar líneas…; también en el menú contextual del editor)</td></tr>
	<tr><td><kbd>Alt</kbd>+<kbd>T</kbd></td><td>Mostrar segmento en el árbol (menú contextual del editor)</td></tr>
	<tr><td><kbd>Alt</kbd>+<kbd>C</kbd></td><td>Copiar segmento (menú contextual del editor)</td></tr>
</table>

<p>En macOS, <kbd>Ctrl</kbd> en estos atajos es <kbd>⌘</kbd> (Comando) y <kbd>Alt</kbd> es <kbd>⌥</kbd> (Opción), y la lista de Configuración los muestra así. Allí el editor usa <kbd>⌘⌥F</kbd> para Reemplazar, <kbd>⌘⇧Z</kbd> para Rehacer y <kbd>⌃G</kbd> (Control) para Ir a la línea, y Mostrar segmento en el árbol y Copiar segmento son <kbd>⌘⌥T</kbd> y <kbd>⌘⌥C</kbd>: <kbd>⌥T</kbd> y <kbd>⌥C</kbd> escriben † y ç. La tecla Control no es Comando: <kbd>⌃K</kbd> sigue siendo una tecla del editor. En Windows y Linux la tecla Windows (Super) tampoco cuenta como Ctrl.</p>

<h3>Detección de conflictos</h3>
<p>Si eliges una combinación de teclas ya asignada a otra acción, el
editor te avisa - confirma para transferir la asignación o elige una
tecla diferente. Los atajos de BridgeLab funcionan también en el editor:
si asignas uno a una tecla que el editor también usa (por ejemplo
<kbd>Ctrl</kbd>+<kbd>G</kbd>), el aviso te lo indica y, dentro del
editor, gana la acción de BridgeLab. Las teclas propias del editor
(<kbd>Ctrl</kbd>+<kbd>F</kbd>, <kbd>Ctrl</kbd>+<kbd>D</kbd>, ...) se
muestran como referencia y no se pueden reasignar. Un atajo necesita
<kbd>Ctrl</kbd> o <kbd>Alt</kbd>, o es una de <kbd>F2</kbd>-<kbd>F12</kbd>:
una letra sola se activaría mientras escribes (en macOS <kbd>⌘</kbd> o
<kbd>⌃</kbd>, porque <kbd>⌥</kbd> con una letra escribe un carácter).
Mientras hay un cuadro de diálogo abierto, los atajos esperan a que se
cierre; <kbd>F1</kbd> funciona igualmente. Un cuadro de diálogo toma el
teclado al abrirse, también si se abre desde el editor: lo que escribes,
<kbd>Tab</kbd> e <kbd>Intro</kbd> van al cuadro, nunca al mensaje de
detrás, y <kbd>Esc</kbd> lo cierra; después el editor recupera el
teclado, con el cursor donde estaba. <kbd>F1</kbd> abre
siempre este manual, o lo trae al frente. <em>Re-analizar mensaje</em> no
tiene tecla predeterminada; asígnale una si la necesitas.</p>

<h3>Restablecer</h3>
<p>Haz clic en <em>Restablecer todo</em> para devolver cada atajo a su
valor predeterminado, o en el pequeño botón ↺ junto a cada entrada para
restablecer solo esa. Si entretanto la tecla predeterminada de esa entrada
ha pasado a otra acción, aparece el mismo aviso que al elegir una tecla:
<em>Reasignar</em> la devuelve, <em>Cancelar</em> lo deja todo como
está.</p>
`,
};
