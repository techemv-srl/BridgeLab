import type { ManualSection } from '../helpContent';
import { mockupAppShellEs as mockupAppShell, mockupContextMenuEs as mockupContextMenu } from './mockups';

export const getStarted: ManualSection = {
	id: 'getting-started',
	heading: 'Primeros pasos',
	body: `
<p>BridgeLab es un editor moderno de mensajes HL7 v2.x y FHIR, diseñado
para ingenieros de integración sanitaria. Está construido sobre un
backend en Rust para un análisis rápido (un mensaje de 10 MB con un adjunto base64
se abre en unos 2 segundos) y un frontend en Svelte 5 con el editor Monaco.</p>

<p>La ventana principal se divide en cuatro regiones:</p>
${mockupAppShell}

<ol>
	<li><strong>Barra de menús y banner de prueba</strong> en la parte
		superior - los menús Archivo, Editar, Ver, Herramientas y Ayuda,
		más un banner amarillo/rojo que recuerda el estado de la prueba
		Pro.</li>
	<li><strong>Panel de árbol</strong> a la izquierda - la estructura del
		mensaje analizado con flechas para expandir/contraer, y un
		Inspector de Campo en la parte inferior que muestra la información
		del esquema HL7 del nodo seleccionado.</li>
	<li><strong>Editor y pestañas</strong> en el centro - editor Monaco
		con resaltado de sintaxis HL7; barra de pestañas múltiples para
		mantener varios mensajes abiertos a la vez.</li>
	<li><strong>Barra de estado</strong> en la parte inferior - tipo de
		mensaje, versión, número de segmentos, posición del cursor.</li>
</ol>

<h3>Abrir un mensaje</h3>
<ul>
	<li><strong>Archivo → Abrir archivo</strong> (<kbd>Ctrl</kbd>+<kbd>O</kbd>) -
		selector de archivos nativo para <code>.hl7</code>, <code>.txt</code>,
		<code>.msg</code>, <code>.json</code>, <code>.xml</code>.</li>
	<li><strong>Arrastrar y soltar</strong> - suelta un archivo sobre el
		área del editor.</li>
	<li><strong>Pegar</strong> - haz clic en el editor y pega
		(<kbd>Ctrl</kbd>+<kbd>V</kbd>). El auto-análisis se ejecuta 500 ms
		después de la última pulsación de tecla (retraso, o desactivación,
		en <strong>Configuración → Analizador</strong>).</li>
	<li><strong>Qué se abre:</strong> líneas vacías, espacios, un BOM o el
		marco MLLP antes de <code>MSH</code>, los archivos UTF-16 (el
		«Unicode» del Bloc de notas) y los archivos por lotes FHS/BHS se
		leen tal cual. Un archivo que BridgeLab no puede analizar se abre
		igualmente, como texto para corregir, con una nota que explica por
		qué. Un archivo con dos mensajes o más se abre con la lista de
		mensajes (ver <em>La lista de mensajes</em>). El registro de un motor de integración cuya primera línea no es una cabecera se abre en su primer mensaje.</li>
	<li><strong>Tamaño:</strong> un archivo de hasta 16 MB se abre al
		momento. Entre 16 y 64 MB BridgeLab pregunta antes: la aplicación
		usa mucha más memoria que el archivo (un archivo de muchos mensajes
		cortos puede llevarla a varios GB). Un archivo de más de 64 MB, o
		un dispositivo o una tubería con nombre, no se abre, y un mensaje
		explica por qué. Una pestaña de la última sesión cuyo archivo ha
		superado un límite desde entonces vuelve vacía, con el motivo, en
		lugar de leerse en cada inicio. El texto pegado sigue los mismos
		límites: con más de 16 MB BridgeLab pregunta antes, con más de
		64 MB no lo pega. Un texto con varios mensajes de más de 16 MB se lee mensaje a mensaje (ver <em>La lista de mensajes</em>).</li>
	<li><strong>Archivo → Nuevo Mensaje desde Plantilla...</strong> (<kbd>Ctrl</kbd>+<kbd>N</kbd>) -
		plantillas ADT, ORM, ORU, SIU y más, ya rellenadas. Campos como
		MSH-7 y MSH-10 se completan con la fecha y hora actuales y un
		identificador de mensaje único.</li>
	<li><strong>Archivo → Mensajes de ejemplo</strong> (también desde la
		pantalla de inicio) - mensajes completos y realistas en lugar de
		esqueletos: ADT de ingreso, registro, actualización, alta y fusión,
		ORU con resultados (un hemograma de doce valores, un panel
		metabólico), ORM, SIU, MDM, DFT, VXU y un ACK, en las versiones 2.3,
		2.5 y 2.5.1. Filtra por versión, mira la vista previa y abre uno en
		una pestaña nueva. Cada ejemplo supera la validación; pacientes y
		datos son ficticios.</li>
</ul>
<p><strong>Guardar.</strong> <strong>Archivo → Guardar como</strong>, y el
primer guardado de una pestaña nueva, proponen el tipo que corresponde a
la pestaña — HL7 Messages (<code>*.hl7</code>), FHIR JSON
(<code>*.json</code>) o FHIR XML (<code>*.xml</code>) — además de
All Files, y a un nombre escrito sin extensión se le añade la de ese tipo
(BridgeLab pregunta antes si ya existe un archivo con ese nombre). Cada
guardado pasa por una copia temporal que solo tú puedes leer y conserva
los permisos, la ACL y los atributos extendidos del archivo. Un
dispositivo, una tubería con nombre o una carpeta nunca se sobrescriben
al guardar ni al exportar: un mensaje explica por qué.</p>

<div class="note">En el primer arranque obtienes una <strong>prueba Pro
de 14 días</strong> con todas las funcionalidades Pro habilitadas (SOAP y
el soporte prioritario son de Enterprise). Al
expirar, BridgeLab sigue funcionando con el conjunto de funciones
Community - nunca pierdes tus mensajes.</div>

<p>Las tarjetas <strong>Descubre BridgeLab</strong> de la pantalla de
bienvenida abren directamente las funciones que distinguen a BridgeLab —
generador de mensajes de prueba, anonimización PHI, listener MLLP y
exportación XSD — con insignias PRO para las funciones con licencia.</p>
`,
};

export const editorSection: ManualSection = {
	id: 'editor',
	heading: 'Editor',
	body: `
<p>El área del editor es una instancia de <strong>Monaco</strong> con
una gramática específica para HL7. Los códigos de segmento se colorean
en morado, los separadores de campo en gris, y las cargas ED/base64 y otros valores
largos se muestran plegados, para mantener el editor rápido con mensajes
grandes (ver más abajo).</p>

<h3>Autocompletado y hover</h3>
<p>Empieza a escribir <code>P</code> en una línea nueva - Monaco sugiere
<code>PID</code>, <code>PV1</code>, <code>PV2</code>, etc. Una vez
dentro de un segmento, el autocompletado tras cada pipe propone valores
de campo (códigos de sexo, códigos ACK, clase de paciente...). Al pasar
el cursor sobre cualquier campo se muestran su nombre, su tipo de dato y
su marca de obligatoriedad, extraídos del estándar HL7.</p>

<h3>Campos largos plegados</h3>
<p>Los campos más largos que el umbral de plegado (100 caracteres por
defecto, en <strong>Configuración → Analizador</strong>) se muestran
<em>plegados</em>: un adjunto base64 en OBX-5, una nota larga o una cadena
JSON <code>data</code> aparece como una etiqueta compacta, por ejemplo
<code>⟨Base64 · 5.1 KB⟩</code>, mientras los separadores y los demás
componentes siguen visibles. El plegado es solo una vista: el mensaje
siempre está completo, y guardar, la sesión, la validación, el árbol y
copiar usan el texto entero.</p>
<ul>
	<li><strong>Expandir:</strong> clic en la etiqueta, o cursor al lado y
		<kbd>Alt</kbd>+<kbd>Intro</kbd>. Al pasar el ratón se ven los
		primeros caracteres.</li>
	<li><strong>Volver a plegar:</strong> clic derecho → <em>Plegar este
		campo</em> sobre un valor largo, o <em>Plegar todos los campos
		largos</em>.</li>
	<li><strong>Todo a la vez:</strong> la insignia <em>N plegados</em> de
		la barra de estado lo expande todo; el menú contextual tiene ambos
		comandos.</li>
	<li>Una etiqueta se mueve como una unidad: las flechas la saltan y
		Retroceso/Supr la seleccionan primero, así nunca se borra a medias.
		Copiar una selección copia el contenido completo.</li>
	<li><strong>Buscar y Reemplazar</strong> (<kbd>Ctrl</kbd>+<kbd>F</kbd>,
		<kbd>Ctrl</kbd>+<kbd>H</kbd>) trabajan sobre el texto completo: un
		campo plegado que contiene una coincidencia se despliega, y esta se
		cuenta, se muestra y se reemplaza como las demás.</li>
</ul>

<h3>Configuración del editor</h3>
<p><strong>Editar → Configuración → Editor</strong> (Ctrl+,) cambia el aspecto y el
comportamiento del editor: fuente y tamaño, ancho de tabulación, ajuste de
línea, espacios visibles, minimapa, números de línea, desplazamiento suave,
colores de paréntesis, resaltado de las demás apariciones de la palabra bajo
el cursor, enlaces clicables, cabecera fija al desplazarse (sticky scroll) y
origen de las sugerencias de palabras (este mensaje, todos los mensajes
abiertos o ninguno; las sugerencias de campos y valores HL7 funcionan en
todos los modos). Los cambios se aplican al instante. Cada pestaña conserva
su propio historial de deshacer y rehacer (Ctrl+Z, Ctrl+Y) al pasar de una
pestaña a otra.
Con los enlaces clicables activados, <kbd>Ctrl</kbd>+clic sobre una
dirección http, https o mailto, o <em>Follow link</em> en su hover, la abre
en el navegador o en el cliente de correo; cualquier otro tipo de enlace no
hace nada, ni tampoco un enlace mailto que pide algo más que destinatarios,
asunto y texto (un archivo que adjuntar, por ejemplo). Los enlaces del resto de la aplicación, en Acerca de BridgeLab o
en este manual, se abren igual, con un clic o un clic con el botón
central.</p>

<h3>Menú contextual (clic derecho)</h3>
${mockupContextMenu}
<p>El menú agrupa las acciones en tres secciones:</p>
<ul>
	<li><strong>Navegación:</strong> Mostrar segmento en el árbol
		(<kbd>Alt</kbd>+<kbd>T</kbd>; macOS <kbd>⌘⌥T</kbd>) - abre el árbol y resalta el campo
		exacto bajo el cursor; Expandir / Plegar para valores
		largos.</li>
	<li><strong>Portapapeles:</strong> Copiar segmento
		(<kbd>Alt</kbd>+<kbd>C</kbd>; macOS <kbd>⌘⌥C</kbd>), Copiar mensaje completo (con los
		campos expandidos), Copiar mensaje truncado (campos largos
		acortados, para caber en un email; los datos del paciente se copian
		tal cual: anonimiza primero).</li>
</ul>
<p>El editor, la barra de pestañas y el árbol tienen su propio menú. En el
resto de la aplicación el clic derecho no hace nada: el menú del navegador
no se abre nunca, ni siquiera en los campos de texto, donde Cortar, Copiar
y Pegar son <kbd>Ctrl</kbd>+<kbd>X</kbd>, <kbd>Ctrl</kbd>+<kbd>C</kbd> y
<kbd>Ctrl</kbd>+<kbd>V</kbd>.</p>

<div class="note">Los atajos nativos de Monaco (<kbd>Ctrl</kbd>+<kbd>F</kbd>
buscar, <kbd>Ctrl</kbd>+<kbd>H</kbd> reemplazar, <kbd>Ctrl</kbd>+<kbd>Z</kbd>
deshacer, <kbd>Ctrl</kbd>+<kbd>D</kbd> multicursor) funcionan todos como
es de esperar dentro del editor.</div>
`,
};

export const treeSection: ManualSection = {
	id: 'tree-view',
	heading: 'Vista de árbol e Inspector de Campo',
	body: `
<p>El árbol de la izquierda refleja la jerarquía del mensaje HL7:
<strong>segmentos</strong> → <strong>campos</strong> →
<strong>componentes</strong>; un campo repetido lista cada repetición
(<code>PID-3(1)</code>, <code>PID-3(2)</code>) con sus componentes. Muéstralo u ocúltalo con
<kbd>Ctrl</kbd>+<kbd>B</kbd> o <strong>Ver → Estructura del
mensaje</strong>.</p>

<h3>Navegar entre árbol y editor</h3>
<ul>
	<li><strong>Editor → árbol:</strong> haz clic derecho sobre un campo
		en Monaco y elige <em>Mostrar segmento en el árbol</em>. El árbol
		expande el segmento, selecciona el campo exacto (hasta el nivel
		de componente) y lo desplaza hasta hacerlo visible.</li>
	<li><strong>Árbol → editor:</strong> haz clic derecho sobre un nodo
		del árbol y elige <em>Mostrar en el editor</em>. Monaco salta a
		la línea, coloca el cursor en la columna correcta y selecciona el
		rango del campo.</li>
</ul>

<p>Las líneas vacías entre segmentos no desvían los saltos. En el
árbol, <kbd>↑</kbd>/<kbd>↓</kbd> mueven la selección, <kbd>→</kbd>
expande un nodo y <kbd>←</kbd> lo contrae o sube al padre;
<kbd>Inicio</kbd>/<kbd>Fin</kbd> y <kbd>RePág</kbd>/<kbd>AvPág</kbd>
saltan. Mientras editas, el árbol conserva lo que has expandido y
seleccionado, y el Inspector de Campo muestra el valor actual.</p>

<h3>Panel Inspector de Campo</h3>
<p>Haz clic en el icono <strong>ⓘ</strong> de la cabecera del panel de
árbol (o <strong>Ver → Inspector de Campo</strong>) para mostrar los
metadatos derivados del esquema para el nodo seleccionado:</p>
<ul>
	<li>Posición HL7 (p. ej. <code>PID-5</code>) y nombre canónico
		(Patient Name)</li>
	<li>Tipo de dato (XPN, CX, ST, ...), longitud máxima, marcas de
		requerido/repetible, descripción</li>
	<li>Valor actual y longitud; un botón <em>Ver valor completo</em>
		para los campos largos que el editor muestra plegados (el botón
		rojo <code>{...}</code> en la fila del campo en el árbol hace lo
		mismo) y para un segmento largo, cuya fila muestra solo sus
		primeros 80 caracteres; la longitud indicada es la del valor
		entero</li>
</ul>
<p>El valor completo se abre en una ventana propia. Un valor muy grande
(un PDF incrustado, por ejemplo) muestra sus primeros 65.536 caracteres y
su longitud total; <em>Copiar al portapapeles</em> copia igualmente el
valor entero.</p>
<p>Los segmentos desconocidos (Z-segments o códigos personalizados fuera
del estándar) muestran <em>Fuera del estándar HL7</em> pero siguen
siendo totalmente editables.</p>

<h3>Buscar en el árbol</h3>
<p>La casilla de búsqueda en la parte superior del árbol busca por
<strong>tipo de segmento</strong> (<code>PID</code>), <strong>nombre de
campo del esquema</strong> (<code>Patient Name</code>) y <strong>valor
del campo</strong> — incluidos los campos de segmentos que aún no has
expandido. Pulsa <kbd>Enter</kbd>/<kbd>Shift</kbd>+<kbd>Enter</kbd> para
recorrer las coincidencias, <kbd>Esc</kbd> para limpiar, y
<kbd>Ctrl</kbd>+<kbd>F</kbd> con el foco en el árbol para saltar a la
casilla. Al hacer clic en un resultado, el segmento se expande, el campo
se selecciona y se desplaza hasta quedar visible.</p>
<p class="note">La búsqueda del árbol funciona con mensajes HL7 v2. Para
recursos FHIR usa el filtro propio del visualizador de Bundle o el
<kbd>Ctrl</kbd>+<kbd>F</kbd> del editor.</p>

<h3>Cuadrícula de segmentos</h3>
<p>Un mensaje de resultados puede traer decenas de OBX, y el árbol los
muestra de uno en uno. <strong>Ver → Cuadrícula de segmentos</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd>), o <em>Mostrar todos los
OBX en una tabla</em> desde el menú contextual de un segmento, abre un
panel inferior con todas las apariciones de un tipo de segmento en forma
de tabla: una fila por aparición y una columna por cada campo que tenga
valor en al menos una de ellas, con la posición y el nombre del campo en
la versión HL7 del mensaje. Los valores codificados muestran su
significado bajo el código, como en el árbol; los valores largos se
recortan con puntos suspensivos. Elige otro segmento de la lista (cada
uno indica cuántas veces aparece), escribe en <em>Filtrar filas</em> para
quedarte con las filas que contienen un texto y haz clic en una celda
para seleccionar ese campo en el editor. La cuadrícula es de solo lectura
y sigue al mensaje mientras lo editas.</p>

<h3>Leer un mensaje con palabras</h3>
<p><strong>Ver → Interpretación</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>) abre un panel inferior que
lee el mensaje HL7 v2 como frases, un bloque por segmento:
<em>Paciente DOE, JOHN Q, Male, fecha de nacimiento 1980-01-01,
identificadores 123456 (Medical record number).</em> — <em>Glucose (GLU):
98 mg/dL, Above high normal, estado Final results.</em> Nombres, fechas,
lugares, identificadores y valores codificados se escriben de forma
legible, los códigos con su significado según las tablas de valores. MSH,
EVN, PID, NK1, PV1, ORC, OBR, OBX, AL1, DG1 y NTE tienen su propia
redacción; cualquier otro segmento, Z-segments incluidos, se lee campo por
campo con los nombres de campo de la versión HL7 del mensaje. Cada valor
es un enlace: un clic selecciona ese campo (o esa repetición) en el
editor, y un clic en la etiqueta del segmento lleva al segmento. Las
frases siguen el idioma de la interfaz y al mensaje mientras lo editas;
los significados vienen de las tablas HL7 y quedan en inglés. Los valores
largos (un PDF incrustado en OBX-5) se recortan; el editor los conserva
completos.</p>

<h3>La lista de mensajes</h3>
<p>Los registros de los motores de integración, los archivos por lotes
FHS/BHS, las exportaciones y las capturas MLLP contienen muchos mensajes
en un solo texto. <strong>Ver → Mensajes</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>) abre un panel inferior con
una fila por mensaje: número, línea, fecha y hora (MSH-7 en forma legible,
tal como está escrito en la información emergente), tipo (MSH-9), ID de
control (MSH-10), remitente (MSH-3 / MSH-4), ID del paciente (PID-3) y
paciente (PID-5, <em>APELLIDO, Nombre</em>), la línea de registro que
acompaña al mensaje cuando el archivo las tiene, y un ⚠ para una cabecera
que no se puede leer o para un mensaje cuyo MSH-18 indica un juego de
caracteres distinto del que se usó para leer el archivo. Los sobres de
lote (FHS, BHS, BTS, FTS, con su fecha, el ID del lote o el número de
mensajes declarado) y el texto entre mensajes (<em>⋯ 3 líneas de
texto</em>) tienen filas propias, en su lugar del archivo. Solo se dibujan
las filas visibles: una lista de decenas de miles de mensajes se desplaza
como una corta.</p>
<p>El panel se abre solo al abrir un archivo con dos mensajes o más; se
puede desactivar en <strong>Configuración → Analizador</strong>. Pegar,
editar y restaurar la sesión nunca lo abren: la barra de estado muestra
entonces <em>3 mensajes</em>, o <em>Mensaje 2 de 3</em> cuando el cursor
está dentro de uno, y un clic abre o cierra el panel.</p>
<ul>
	<li><strong>Ir a un mensaje:</strong> un clic selecciona su línea MSH
		en el editor, en el centro de la vista, y su MSH en el árbol.
		<kbd>↑</kbd>/<kbd>↓</kbd>, <kbd>Inicio</kbd>/<kbd>Fin</kbd> y
		<kbd>RePág</kbd>/<kbd>AvPág</kbd> mueven la fila activa y el editor
		la sigue en cuanto te detienes; <kbd>Intro</kbd> va al mensaje y
		pasa el teclado al editor. Al mover el cursor en el editor se
		selecciona su mensaje en la lista. <strong>Ver → Mensaje
		siguiente</strong> (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>AvPág</kbd>)
		y <strong>Mensaje anterior</strong>
		(<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>RePág</kbd>) van al mensaje
		siguiente o anterior al del cursor, con el panel abierto o no.</li>
	<li><strong>Un mensaje solo:</strong> un doble clic,
		<kbd>Alt</kbd>+<kbd>Intro</kbd> o <em>Abrir en una pestaña nueva</em>
		en el menú contextual de la fila abre el mensaje en una pestaña
		propia, con el nombre del archivo y del mensaje (<code>log.hl7 · #12
		ORU^R01</code>), donde cada herramienta lo trata como a cualquier
		mensaje. La pestaña conserva el juego de caracteres del archivo, así
		que Guardar como lo escribe en él; sus cambios no vuelven al archivo.
		<em>Copiar mensaje</em> lo copia al portapapeles.</li>
	<li><strong>Buscar:</strong> escribe en <em>Buscar en los mensajes</em>
		para quedarte con los mensajes que contienen un texto, en el mensaje
		o en su línea de registro, sin distinguir mayúsculas. Durante la
		búsqueda se ocultan los sobres y las filas de texto.
		<kbd>Ctrl</kbd>+<kbd>F</kbd> en el panel lleva al cuadro de búsqueda;
		<kbd>Esc</kbd> lo vacía y, si ya está vacío, vuelve al editor.</li>
	<li><strong>Filtrar por campo:</strong> <em>+ Condición</em> añade una
		condición: un campo, una comparación y un valor, como
		<code>PID-8 = F</code> (ver <em>Condiciones</em> más abajo). Elige si
		un mensaje debe cumplir <em>Todas las condiciones</em> o <em>Alguna
		condición</em>; <em>Aa</em> hace que cuenten las mayúsculas en esa
		condición. Una condición todavía sin valor espera; un campo mal escrito
		se señala. Con el botón derecho sobre una celda, <em>Filtrar por este
		valor</em> añade una condición sobre su campo: sobre un ID de paciente,
		todos los mensajes de ese paciente. El filtro aparece escrito bajo las
		condiciones, como <code>PID-8 = F and MSH-9 ^= ORU</code>;
		<em>Copiar filtro</em> lo copia.</li>
	<li><strong>Columnas:</strong> el menú <em>Columnas</em> oculta y muestra
		columnas (también destinatario, versión y número de segmentos), las
		mueve y añade una columna para cualquier campo (<code>OBR-4</code>,
		<code>PV1-19</code>), cuyo encabezado da el nombre del campo en la
		versión HL7 del primer mensaje. <em>+2</em> tras un valor indica que el
		mensaje tiene dos valores más de ese campo (otras repeticiones o
		segmentos). Arrastra el borde de un encabezado para ensanchar o
		estrechar una columna. Las columnas, su orden y sus anchos se recuerdan
		para todos los archivos y tras reiniciar; la búsqueda, las condiciones
		y el orden de las filas son de cada pestaña.</li>
	<li><strong>Ordenar:</strong> haz clic en un encabezado para ordenar las
		filas por esa columna, otra vez para invertir; haz clic en <em>#</em>
		para volver al orden del archivo. Las filas con el mismo valor
		conservan su orden en el archivo y los valores vacíos van al final.
		MSH-7 y los campos de fecha se ordenan como fechas, los números como
		números. Mientras las filas están filtradas o en otro orden que el del
		archivo, los sobres y las filas de texto se ocultan.</li>
	<li><strong>Guardar y exportar:</strong> el menú <em>Exportar</em> sobre
		las filas, y el menú contextual de una fila, ofrecen dos cosas.
		<em>Guardar los mensajes mostrados en un archivo nuevo</em> escribe los
		mensajes que muestra la lista, en el orden mostrado, cada uno tal como
		está en el texto, desde su MSH hasta su último segmento, terminado con
		el fin de línea que usan los mensajes (CR, CR LF o LF). Las líneas y
		prefijos de log, el texto entre mensajes y los sobres de lote quedan
		fuera: un BTS contaría mensajes que el archivo nuevo no tiene. Sin
		búsqueda ni condiciones se guardan todos los mensajes: un log se
		convierte en un archivo solo de mensajes. Un mensaje con la cabecera
		ilegible se guarda tal como está escrito, porque la lista lo cuenta
		entre los mensajes; una condición sobre un campo lee sus campos como
		vacíos, así que <code>MSH-10 != ""</code> lo deja fuera. El archivo se
		escribe en el juego de caracteres en que se guardaría la pestaña, y
		después puedes abrirlo. <em>Exportar la lista a CSV</em> escribe las
		filas mostradas con las columnas mostradas, en su orden, con los
		encabezados del panel (una columna de campo con su ruta y su nombre).
		Cada celda tiene el valor entero, sin cortar como en el panel: una
		columna de campo su primer valor, MSH-7 tal como está escrito, ⚠ el
		motivo de la marca. En el orden del archivo también están las filas de
		sobre y de texto, tal como están escritas. Tras las filas, después de
		una vacía, la búsqueda y el filtro (<code>Filtro, PID-8 = F and MSH-9
		^= ORU</code>). El archivo es UTF-8 con la marca que las hojas de
		cálculo necesitan para leer las letras acentuadas, y un valor que una
		hoja de cálculo tomaría por una fórmula (que empieza por
		<code>=</code>, <code>+</code>, <code>-</code> o <code>@</code>) recibe
		un apóstrofo delante. Si el texto ha cambiado desde que se creó la
		lista, primero se analiza: se escribe el texto tal como está ahora.
		Las dos opciones no están disponibles mientras no se muestra ninguna
		fila.</li>
	<li><strong>Después de un cambio</strong> la lista avisa de que <em>el
		texto ha cambiado después de crear la lista</em> hasta que el texto
		se analiza de nuevo, cosa que el auto-análisis hace por sí solo. Si
		está desactivado, pulsa <em>Actualizar</em> o <kbd>F6</kbd>.</li>
</ul>
<p><strong>Condiciones.</strong> Un campo se escribe como en el árbol:
<code>PID-8</code>, <code>PID-3(2)</code> para su segunda repetición,
<code>MSH-9.1</code> para un componente, <code>PID-5.1.1</code> para un
subcomponente (en mayúsculas o no). Cómo lee un valor cada
comparación:</p>
<ul>
	<li><em>es igual a</em> (<code>=</code>) compara el valor entero:
		<code>MSH-9 = ORU^R01</code> no encuentra un mensaje cuyo MSH-9 es
		<code>ORU^R01^ORU_R01</code>. Usa <code>MSH-9 ^= ORU^R01</code>
		(<em>empieza por</em>) o <code>MSH-9.1 = ORU</code>.</li>
	<li><em>contiene</em> (<code>~</code>), <em>empieza por</em>
		(<code>^=</code>), <em>es uno de</em> (<code>in</code>, valores
		separados por comas: <code>MSH-9.1 in ADT,ORU</code>), <em>está
		vacío</em> (<code>= ""</code>).</li>
	<li><em>es distinto de</em>, <em>no contiene</em> y <em>no está
		vacío</em> son lo contrario de los positivos: <code>PID-8 != F</code>
		conserva todo mensaje en el que ningún PID-8 es <code>F</code>,
		incluidos los mensajes sin PID.</li>
	<li>Una condición se cumple cuando cualquier segmento de ese tipo, y
		cualquier repetición, coincide (salvo que se indique una repetición);
		un campo ausente está vacío. Los valores se comparan tal como se leen,
		con los escapes resueltos (<code>O\\T\\BRIEN</code> contiene
		<code>&amp;</code>), sin distinguir mayúsculas mientras <em>Aa</em>
		esté apagado. Escribe <code>^</code>, <code>~</code> y
		<code>&amp;</code> entre componentes, repeticiones y subcomponentes:
		en un mensaje que declara otros separadores, valen por los suyos.</li>
	<li><code>&gt;</code>, <code>&gt;=</code>, <code>&lt;</code> y
		<code>&lt;=</code> (<em>después</em>, <em>desde</em>, <em>antes</em>,
		<em>hasta</em>) comparan según el tipo del campo en la versión del
		mensaje. Una fecha u hora se corta a la longitud del valor buscado:
		<code>MSH-7 &lt;= 20260302</code> abarca todo el 2 de marzo;
		<code>2026-03-02</code> y <code>2026-03-02T10:15</code> se leen como
		fechas HL7, y la zona horaria se ignora. Un número se compara como
		número, sin cortarlo: <code>OBX-5 &lt; 20</code> no abarca
		<code>100</code>. Cualquier otro valor se compara como número si ambos
		lo son, si no como texto. Un valor vacío o ausente no está en ningún
		intervalo.</li>
</ul>
<p>En el filtro escrito, <code>[Aa]</code> tras el campo indica que las
mayúsculas cuentan (<code>PID-5.1 [Aa] = ROSSI</code>), y un valor con
espacios al principio o al final va entre comillas.</p>
<p><strong>Un mensaje cada vez.</strong> El registro de un motor de
integración cuya primera línea no es una cabecera (MSH, FHS o BHS), y
cualquier texto con varios mensajes de más de 16 MB, no se analiza de una
vez: el análisis se detendría en la primera línea, o llevaría la
aplicación a varios GB de memoria. El árbol, el Inspector de Campo, la
Cuadrícula de segmentos, la Interpretación, la validación
(<kbd>F6</kbd>), la barra de estado, el panel Comunicación y las
herramientas que trabajan con el mensaje (Copiar mensaje completo, Copiar
mensaje truncado, Exportar JSON y CSV, Anonimizar) toman el <em>mensaje
actual</em>: aquel en el que está el cursor, o el elegido en la lista. Una
barra en el margen del editor marca sus líneas, la barra de estado dice
<em>Mensaje 2 de 3</em>, su número destaca en la lista y los diálogos de
las herramientas lo nombran. Cuando el cursor entra en otro mensaje, lo
siguen tras una breve pausa; en una línea entre dos mensajes el mensaje
actual no cambia. Guardar, Guardar como, Buscar y reemplazar y Comparar
trabajan con todo el texto. Un archivo así se abre sin la nota de archivo
sin analizar; un mensaje cuya cabecera no se puede leer no tiene árbol, y
su fila dice por qué. Con más de 16 MB el auto-análisis espera al menos
dos segundos tras la última tecla, porque cada análisis vuelve a leer todo
el texto.</p>
<p>Dónde empieza y dónde termina un mensaje:</p>
<ul>
	<li>Una línea que empieza por <code>MSH</code>, tras los bytes de marco
		MLLP y los espacios, abre un mensaje; también lo abre
		<code>MSH|^~\\&amp;|…</code> tras una marca de tiempo de registro en
		la misma línea, como en <code>2026-03-02 10:15:04,010 INFO Received:
		MSH|^~\\&amp;|…</code>. El texto anterior es la línea de registro del
		mensaje, y también lo es la línea justo antes de un mensaje que no
		tiene ninguna. <code>MSH|</code> dentro de un campo no abre nada, ni
		tampoco un <code>msh|</code> en minúsculas.</li>
	<li>Un mensaje llega hasta su último segmento: las líneas intermedias
		que no son segmentos se quedan en él (la validación las señala), las
		posteriores son texto entre mensajes.</li>
	<li>Cada mensaje se lee con los delimitadores que declara su propio
		MSH. El archivo se lee con un solo juego de caracteres: un mensaje
		cuyo MSH-18 indica otro se señala, no se vuelve a leer.</li>
</ul>
<p class="note">No se reconocen: fines de segmento escritos como texto
(<code>&lt;CR&gt;</code>, <code>\\r</code>), mensajes dentro de
exportaciones JSON o XML, segmentos sangrados, líneas de registro
partidas por el registrador, archivos de captura binarios (guarda antes
el flujo TCP como datos sin procesar) y una longitud de mensaje escrita
justo antes de <code>MSH</code> (los diez dígitos de algunas
configuraciones de Cloverleaf). Si un archivo no se divide como debería,
pon cada mensaje en líneas propias que empiecen por <code>MSH</code>. Un texto con varios
mensajes que empieza con una cabecera y no pasa de 16 MB se sigue leyendo
como un solo mensaje en el árbol y la validación: cada MSH después del
primero se señala como STRUCT-004. Abre un mensaje de la lista en una
pestaña nueva para verlo analizado solo.</p>

<h3>Comparar dos mensajes</h3>
<p><strong>Herramientas → Comparar mensajes…</strong> abre un diff lado
a lado de dos pestañas abiertas cualesquiera con resaltado de sintaxis
HL7. Elige izquierda/derecha en los desplegables, usa el botón ⇆ para
intercambiar los lados y pulsa <kbd>Esc</kbd> para cerrar. Debe haber al
menos dos pestañas abiertas.</p>

<h3>Campos codificados: qué significa un código</h3>
<p>BridgeLab incluye las tablas de valores HL7 — 394 tablas, unos 5.000
códigos — y sabe de qué tabla toma sus valores cada campo y componente
codificado, por versión. Un valor codificado se explica allí donde lo
encuentres: el árbol muestra el significado junto al valor
(<code>M — Male</code>, <code>ADT — ADT message</code>,
<code>F — Final results</code>), el hover sobre el campo en el editor
lo repite, y el autocompletado en un campo codificado ofrece todos los
valores de su tabla. Los componentes también están cubiertos: MSH-9.2 se
explica con la tabla de eventos, PID-3.5 con la de tipos de
identificador.</p>
<p>El Inspector de Campo lista la tabla completa del campo o componente
seleccionado y resalta el valor actual. Que un valor fuera de la tabla
sea un problema depende del tipo de dato, y el inspector indica en qué
caso estás: un campo <code>ID</code> toma sus valores de una tabla
definida por HL7 (<em>Valores permitidos</em>) y un valor no listado es
no estándar — aparece una advertencia; un campo <code>IS</code> los toma
de una tabla definida por el usuario (<em>Valores sugeridos</em>), donde
cada centro añade sus propios códigos y la ausencia no significa nada.
Algunas tablas de usuario no tienen ningún valor estándar (IN1-2
Insurance Plan ID): esos campos no muestran lista.</p>
<p class="note">Qué tabla usa un campo sigue la versión HL7 declarada; el
contenido de las tablas es un único conjunto para todas las versiones,
tal como lo distribuye la fuente original. Un código añadido en una
versión posterior se acepta, por tanto, también en una anterior.</p>

<h3>Árbol consciente del esquema</h3>
<p><strong>Ver → Mostrar campos del estándar</strong> inserta filas
placeholder para cada campo definido por el estándar HL7 que está
<em>ausente</em> del mensaje. Los placeholders se muestran atenuados y
en cursiva - permiten ver fácilmente qué campos <em>podrías</em>
añadir, pero no se puede navegar hasta ellos en el editor (todavía no
tienen una posición física).</p>

<h3>Redimensionar los paneles</h3>
<p>Arrastra el separador vertical entre el árbol y el editor para
cambiar el ancho; arrastra el separador horizontal sobre el Inspector de
Campo para cambiar su altura. Ambas dimensiones se conservan entre
reinicios.</p>

<h3>Estructura estándar completa</h3>
<p>Con <strong>Ver → Mostrar campos del estándar</strong> activado, el árbol
muestra también los segmentos que el estándar define para el tipo de mensaje
pero ausentes del mensaje — filas en gris en su posición estándar, anotadas
con grupo, cardinalidad y estado de elección. Expándelas para recorrer la
lista completa de campos hasta los componentes de los tipos compuestos (p.
ej. OBX-16 → componentes XCN). <strong>Clic derecho en un segmento gris →
Insertar segmento</strong> para añadir su esqueleto al mensaje en la posición
estándar, con separadores hasta el último campo obligatorio. El esqueleto usa los separadores
del mensaje, y <kbd>Ctrl</kbd>+<kbd>Z</kbd> lo quita de nuevo.</p>
`,
};
