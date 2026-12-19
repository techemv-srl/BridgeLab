import type { ManualSection } from '../helpContent';

export const schemaExportSection: ManualSection = {
	id: 'schema-export',
	heading: 'Schema-Export (XSD)',
	body: `
<p>Sie brauchen ein XSD, das eine HL7-v2-Nachricht für eine
XML-basierte Pipeline oder eine Contract-First-Integration beschreibt,
oder das Sie einfach in ein Drittanbieter-Werkzeug laden möchten?
Öffnen Sie <strong>Werkzeuge → Nachrichtenschema als XSD
exportieren…</strong> — wählen Sie eine HL7-Version und einen
Nachrichtentyp, prüfen Sie das erzeugte Schema in der Vorschau und
speichern Sie es mit einem Klick.</p>

<h3>Was Sie erhalten</h3>
<p>Ein eigenständiges XSD, das dem Elementaufbau von HL7 v2.xml folgt
(Segmente, Felder und Komponenten mit den Namen aus v2.xml), in der Form
ohne Namespace, die Astraia und ähnliche Werkzeuge verwenden: Das Schema
deklariert keinen <code>targetNamespace</code>, eine Instanz darf also
den v2.xml-Namespace (<code>urn:hl7-org:v2xml</code>) nicht tragen, um
gültig zu sein.</p>
<ul>
	<li>Ein Wurzelelement pro Nachricht (z. B. <code>ADT_A01</code>) mit
		einem Inline-Complex-Type, der die Segmente und Segmentgruppen
		in ihrer Reihenfolge auflistet.</li>
	<li>Jedes Segment als Top-Level-<code>xsd:complexType</code>
		deklariert (<code>MSH</code>, <code>PID</code>,
		<code>OBX</code>, …), jedes Feld typisiert über die
		HL7-Datentypreferenz (<code>XPN</code>, <code>CX</code>,
		<code>HD</code>, …).</li>
	<li>Zusammengesetzte Datentypen in ihre Komponenten aufgelöst,
		primitive Datentypen (<code>ST</code>, <code>ID</code>,
		<code>NM</code>, …) als <code>xsd:simpleType</code>-Restriktionen
		auf <code>xsd:string</code>.</li>
	<li>Kardinalität bleibt erhalten: <code>minOccurs="0"</code> für
		optionale Felder, <code>maxOccurs="unbounded"</code> für
		wiederholbare.</li>
	<li>Gruppen wie <code>ORM_O01.ORDER_DETAIL</code> folgen der
		Namenskonvention <code>MESSAGE.GROUP</code>; von HL7 definierte
		Choice-Blöcke (<code>OBR | RQD | RQ1 | RXO | ODS | ODT</code>)
		werden als <code>xsd:choice</code> ausgegeben.</li>
	<li>Garantiert kompilierbar unter strikten Schema-Prozessoren — die
		wenigen HL7-Strukturen, deren Definition die XSD-Regel der
		Unique Particle Attribution verletzt, werden als annotierte,
		gelockerte Choice ausgegeben.</li>
</ul>

<h3>Aktionen</h3>
<ul>
	<li><strong>Kopieren</strong> — kopiert das XSD in die
		Zwischenablage, praktisch zum Einfügen in einen Editor oder
		Chat.</li>
	<li><strong>Speichern unter…</strong> — öffnet den Dateidialog des
		Betriebssystems mit <code>{MESSAGE}.xsd</code> als
		vorgeschlagenem Namen.</li>
</ul>

<h3>Abdeckung und Stufen</h3>
<p>Zehn HL7-Versionen sind vollständig enthalten: <strong>2.1, 2.2,
2.3, 2.3.1, 2.4, 2.5, 2.5.1, 2.6, 2.7 und 2.7.1</strong> — 2.320 im
Versions-Dropdown wählbare Nachrichtenstrukturen.</p>
<p>HL7 v2.7.1 ist eine technische Korrekturversion von v2.7 und
enthält dieselben Nachrichtendefinitionen; sie ist im Dropdown daher
mit <strong>(= v2.7)</strong> gekennzeichnet und exportiert aus dem
v2.7-Katalog.</p>
<p>Die kostenlose Stufe exportiert vier häufig genutzte
Nachrichtentypen in HL7 v2.5, womit der typische
MLLP-Debugging-Workflow vollständig abgedeckt ist:</p>
<ul>
	<li><strong>ADT^A01</strong> — Admit / Visit Notification</li>
	<li><strong>ADT^A40</strong> — Merge Patient (Patient Identifier
		List)</li>
	<li><strong>ORM^O01</strong> — Order Message</li>
	<li><strong>ORU^R01</strong> — Unsolicited Observation Result</li>
</ul>
<p>Jeder andere Nachrichtentyp und jede andere HL7-Version ist im
Dropdown mit <strong>(PRO)</strong> markiert und erfordert eine
Professional-Lizenz (oder eine aktive Testversion). Beim Versuch,
einen gesperrten Eintrag zu exportieren, zeigt BridgeLab eine
Upgrade-Aufforderung mit Verweis auf
<strong>Hilfe → Lizenz kaufen</strong> (die Preisseite) oder
<strong>Hilfe → Lizenz aktivieren</strong>.</p>

<h3>Lizenzhinweis</h3>
<p>BridgeLab verteilt keine urheberrechtlich geschützten XSD-Dateien
von HL7 weiter. Die Schema-Metadaten werden aus öffentlichen
HL7-v2-Spezifikationen neu aufgebaut. HL7® ist der Quellstandard, und
die Ausgabe ist ein abgeleitetes Werk zu Interoperabilitätszwecken. Die
erzeugten Dateien haben keinen Kommentar-Header; ergänzen Sie selbst
einen Hinweis, falls Ihre Richtlinien das verlangen.</p>

<div class="info">Ideales Einsatzziel: Astraia und ähnliche
Integrationsanwendungen, die handgeschriebene XSD-Definitionen für
Nachrichtentypen akzeptieren, die die Engine nicht nativ kennt. Einmal
exportieren, in die Engine einspielen, weiterarbeiten.</div>
`,
};

export const fhirSection: ManualSection = {
	id: 'fhir',
	heading: 'FHIR-Unterstützung',
	body: `
<p>BridgeLab erkennt FHIR-Ressourcen automatisch, wenn Sie eine Datei
einfügen oder öffnen, deren erstes Nicht-Leerraumzeichen
<code>{</code> ist und die <code>"resourceType"</code> enthält. Der
Baum wechselt in eine FHIR-spezifische Ansicht, die die
Ressourcenhierarchie als JSON-Pfade zeigt.</p>

<p>Anderes JSON (ein Array oder ein Objekt ohne <code>"resourceType"</code>)
wird als keine FHIR-Ressource gemeldet; JSON, das sich nicht lesen lässt,
wird mit der Zeile und Spalte gemeldet, an der es abbricht. Ein Text, der mit
<code>{</code> oder <code>[</code> beginnt, wird nur dann als HL7 v2 gelesen,
wenn er einen Nachrichten-Header außerhalb von Zeichenketten in
Anführungszeichen enthält: Das Log einer Schnittstellen-Engine, dessen
Zeilen mit einem Zeitstempel in eckigen oder geschweiften Klammern beginnen
(<code>[2026/03/02 08:00:07] …</code>), wird wie das Log jeder anderen
Engine gelesen; eine Ressource, die eine in eine Zeichenkette eingefügte
Nachricht enthält, bleibt JSON, auch wenn deren Backslash oder
Zeilenumbrüche nicht maskiert sind.</p>

<h3>Unterstützte Formate</h3>
<ul>
	<li><strong>JSON</strong> - Patient, Observation, Bundle,
		DiagnosticReport, MedicationRequest und jede andere
		FHIR-R4/R5-Ressource. Geprüft wird gegen FHIR R4: Eine R5-Ressource
		lässt sich öffnen, durchsuchen und mit FHIRPath abfragen, in R5
		geänderte Elemente werden aber nach R4 gemeldet.</li>
	<li><strong>XML</strong> - dieselben Ressourcen in XML-Kodierung
		(<code>&lt;Patient xmlns="http://hl7.org/fhir"&gt;</code>).</li>
</ul>

<h3>Bundle-Visualisierer (Pro)</h3>
<p><strong>Werkzeuge → FHIR Bundle-Visualisierer</strong> öffnet eine
zweigeteilte Ansicht, wenn die aktive Nachricht ein Bundle ist:</p>
<ul>
	<li><strong>Linkes Panel:</strong> Liste der Einträge mit
		Ressourcentyp, Anzeigename (z. B. Patientenname,
		Observation-Code), Methode der Anfrage und der Anzahl der
		Referenzen, die der Eintrag enthält.</li>
	<li><strong>Rechtes Panel:</strong> der ausgewählte Eintrag — seine
		Details, seine Referenzen (jede ein Link, der zum Zieleintrag
		navigiert), die Einträge, die auf ihn verweisen, und sein rohes
		JSON.</li>
</ul>
<p><strong>Hängende Referenzen</strong> (die auf nicht im Bundle
vorhandene Einträge zeigen) tragen ein Badge <em>verwaist</em> und werden
in der Kopfzeile gezählt. Eine <code>#id</code>-Referenz auf eine im
Eintrag enthaltene Ressource ist keine.</p>
<p>Der Umschalter <strong>Liste / Graph</strong> wechselt zu einem
Referenzgraphen: Jeder Eintrag ist ein Knoten (nach Ressourcentyp
eingefärbt), jede <code>reference</code> ein gerichteter Pfeil. Ein
Klick auf einen Knoten wählt ihn aus — das Detailpanel folgt.
Verfügbar bis 150 Einträge; größere Bundles verwenden die Liste.</p>

<h3>FHIRPath-Evaluator (Pro)</h3>
<p><kbd>Ctrl</kbd>+<kbd>P</kbd> oder
<strong>Werkzeuge → FHIRPath-Evaluator</strong> öffnet eine
interaktive Konsole, in der Sie FHIRPath-Ausdrücke gegen die aktuelle
Ressource eingeben.</p>
<p>Der Evaluator implementiert die Sprache FHIRPath 2.0: den vollen
Operatorsatz mit der Präzedenz und der dreiwertigen Logik der
Spezifikation sowie rund siebzig Funktionen.</p>
<ul>
	<li><strong>Navigation:</strong> <code>Patient.name.family</code>,
		<code>Bundle.entry.resource</code>; Choice-Elemente werden über
		ihren Basisnamen erreicht — <code>Observation.value</code> findet
		<code>valueQuantity</code>. <code>ofType()</code>, <code>is</code> und
		<code>as</code> richten sich bei einem Auswahlelement nach dem Typ in
		seinem Namen: <code>Observation.effective.ofType(dateTime)</code>
		findet <code>effectiveDateTime</code> auch dann, wenn es nur einen Tag
		enthält. Sonst wird der Typ aus dem JSON-Wert abgeleitet</li>
	<li><strong>Indizierung:</strong> <code>Patient.name[0].given</code></li>
	<li><strong>Filter und Projektion:</strong> <code>where()</code>,
		<code>select()</code>, <code>repeat()</code>,
		<code>ofType()</code>, mit <code>$this</code> und
		<code>$index</code> darin verfügbar</li>
	<li><strong>Sammlungen:</strong> <code>count()</code>,
		<code>first()</code>, <code>last()</code>, <code>tail()</code>,
		<code>skip()</code>, <code>take()</code>, <code>distinct()</code>,
		<code>sort()</code>, <code>union()</code>, <code>combine()</code>,
		<code>intersect()</code>, <code>exclude()</code>,
		<code>aggregate()</code></li>
	<li><strong>Logik:</strong> <code>and</code>, <code>or</code>,
		<code>xor</code>, <code>implies</code>, <code>not()</code>,
		<code>exists()</code>, <code>all()</code>, <code>iif()</code> —
		die leere Sammlung steht dabei für „unbekannt“</li>
	<li><strong>Zeichenketten:</strong> <code>substring()</code>,
		<code>matches()</code>, <code>replace()</code>,
		<code>split()</code>, <code>join()</code>, <code>encode()</code>,
		<code>escape()</code> und Verwandte</li>
	<li><strong>Daten und Mengen:</strong> Literale mit Teilpräzision
		(<code>@2015</code>, <code>@2015-02-04T14:34:28+10:00</code>),
		Dauer-Arithmetik (<code>Patient.birthDate + 18 years</code>) und
		Einheitenumrechnung innerhalb einer Dimension
		(<code>4 'g' = 4000 'mg'</code>); <code>lowBoundary()</code>,
		<code>highBoundary()</code> und <code>precision()</code> liefern
		den Bereich, für den ein Datum oder eine Dezimalzahl steht, und die
		Präzision, mit der der Wert geschrieben ist. Dezimalzahlen behalten
		die geschriebenen Stellen, auch beim Rechnen, mit
		<code>round()</code> und mit <code>toDecimal()</code> (<code>6.30 + 1.00</code> ergibt
		<code>7.30</code>), und die Ergebnisse zeigen sie so. Ein Quotient
		behält alle Stellen, wenn er endet (<code>0.3 / 0.1</code> ergibt
		<code>3.0</code>, <code>6.30 / 2</code> ergibt <code>3.15</code>),
		ebenso eine in eine andere Einheit umgerechnete Menge
		(<code>500 'g'</code> sind <code>0.500 'kg'</code>). Einer, der nie
		endet, etwa <code>1 / 3</code> oder Minuten in Stunden, wird so
		gerundet, wie Gleitkommazahlen runden, auf etwa 16 Stellen, und ist
		leer, wenn ein Wert mehr Stellen hat. Schreibt eine
		Ressource eine Dezimalzahl mit Exponent (ein Fall, den die
		Spezifikation offenlässt), gibt <code>toString()</code> den Wert
		ohne Exponent aus, und <code>precision()</code> zählt die
		Nachkommastellen dieser Schreibweise: <code>9.5e2</code> ergibt
		<code>950</code> und 0, <code>1.5E-3</code> ergibt
		<code>0.0015</code> und 4. Die Grenzen folgen dagegen den
		geschriebenen Stellen: Die von <code>9.5e2</code> sind 945 und
		955</li>
	<li><strong>FHIR-Ergänzungen:</strong> <code>extension(url)</code>,
		<code>hasValue()</code> und <code>resolve()</code>, das einer
		Reference zu einer contained- oder Bundle-Ressource folgt</li>
	<li><strong>Fehlersuche:</strong> <code>trace('Label')</code> reicht
		die Eingabe unverändert weiter und zeigt die Werte unter dem
		Ergebnis — so sieht man, was ein langer Pfad auf halbem Weg
		liefert</li>
</ul>
<p>Der Vergleich unterschiedlich präziser Werte liefert die leere
Sammlung statt einer Vermutung: <code>@2015-02-04 = @2015-02</code> ist
weder wahr noch falsch, denn der zweite Wert könnte dieser Tag oder ein
anderer desselben Monats sein.</p>
<p>Die zuletzt ausgewerteten Ausdrücke erscheinen als Schaltflächen
<em>Zuletzt</em> neben den Beispielen (bis zu vier, solange die App offen
ist). Lässt sich der Text im Editor nicht mehr parsen, sagen das Panel und
die Statusleiste es: Die Ergebnisse stammen dann aus der letzten gültigen
Fassung der Ressource.</p>
<p><strong>Grenzen.</strong> Damit ein vertippter Ausdruck BridgeLab
weder einfrieren noch seinen Speicher aufbrauchen kann, hat jede Auswertung
Grenzen: Der Ausdruck ist höchstens 64 Ebenen tief verschachtelt, eine
Zeichenkette, die er erzeugt, fasst höchstens 16 MB, alles, was er
erzeugt, kommt auf höchstens etwa 512 MB, und er leistet höchstens
50 Millionen Arbeitsschritte in höchstens 60 Sekunden. Wird eine Grenze
überschritten, zeigt das Panel einen Fehler, der sie nennt. Reale
Ausdrücke bleiben weit darunter; erreicht werden die Grenzen meist durch
Kriterien in Kriterien, etwa <code>where(… .where(…).exists())</code>, wo
jede Ebene die Arbeit mit der Länge der Liste vervielfacht.</p>

<h3>FHIR-Validierung</h3>
<p>F6 funktioniert auch für FHIR-Ressourcen. Fehler markieren fehlende
Pflichtelemente (z. B. <code>Observation.status</code>), ungültige
Datentypen (gender nicht male, female, other oder unknown) und
strukturelle Probleme. In <code>meta.profile</code> deklarierte Profile
werden angewendet, wenn ihre Definitionen vorliegen (siehe
<em>Profilvalidierung</em> weiter unten); fehlerhaft aufgebaute Einträge
werden als Warnungen markiert.</p>

<h3>Profilvalidierung (Pro)</h3>
<p>Standardmäßig wird eine FHIR-Ressource strukturell geprüft: Gibt es einen
<code>resourceType</code>, gelten die ressourcenspezifischen Regeln. Der
Abgleich mit einer <strong>StructureDefinition</strong> — der eigentlichen
Definition dessen, was ein Patient enthalten darf — braucht diese
Definitionen, und die werden als FHIR-NPM-Pakete verteilt.</p>
<p>Der FHIR-R4-Kern (<code>hl7.fhir.r4.core</code> 4.0.1) ist
<strong>integriert</strong>: die Basisdefinitionen sind immer da — offline,
in jeder Edition, nichts herunterzuladen. <strong>Werkzeuge →
FHIR-Profilpakete…</strong> installiert darüber aus einer
<code>.tgz</code>-Datei nationale oder hauseigene
Implementierungsleitfäden; ein installiertes Paket mit denselben
Definitionen ersetzt die integrierten, eine neuere Version überstimmt sie.</p>
<p>Eine Paketdatei darf höchstens 256 MB groß sein und sich auf höchstens
1 GB entpacken, ohne eine einzelne Datei über 64 MB. Ein Ordner, eine Pipe
oder ein Gerät, als Paket gewählt, wird sofort abgelehnt, ebenso ein Archiv
jenseits dieser Grenzen, mit einer Meldung, welche es ist.</p>
<p>Was BridgeLab aus einem Paket behält, sein aufbereiteter Index, wird
bei jedem Start gelesen und bleibt im Speicher, deshalb hat es eigene
Grenzen: höchstens 32 MB, 50.000 Definitionen und 500.000 Einträge
(Elemente, ihre Typen und Referenzziele, die Teile fester Werte und
Muster), keine URL, kein Name, kein Pfad und kein Code über 4 KB und kein
fester Wert oder Muster über 64 KB. Eine Kurzbeschreibung oder ein
Pakettitel über 4 KB wird stattdessen gekürzt, bei der Installation wie
beim Laden einer aufbereiteten Datei. Veröffentlichte Pakete bleiben weit
darunter: die größten, etwa der R5-Kern und die versionsübergreifenden
Erweiterungen, behalten unter 6 MB und 75.000 Einträge. Ein Paket jenseits
einer Grenze wird nicht installiert, mit einer Meldung, welche es ist.
Eine aufbereitete Datei im Paketordner jenseits einer Grenze (von Hand
dort abgelegt oder von einer früheren Version installiert) wird nicht
geladen und nicht über die Grenze hinaus gelesen, die sie überschreitet,
und der Dialog nennt sie.</p>
<p>Jede FHIR-Validierung prüft, gegen den integrierten Kern und alles, was
darüber installiert ist:</p>
<ul>
	<li><strong>Kardinalität</strong> — ein fehlendes Pflichtelement oder ein
		<code>0..1</code>-Element, das sich wiederholt. In JSON zählt auch die
		Form: Ein Element, das sich wiederholen kann, ist auch mit nur einem
		Wert ein Array (<code>"name": [{…}]</code>), eines, das das nicht kann,
		ist nie eines (<code>"gender": "male"</code>). Server lehnen die andere
		Form ab.</li>
	<li><strong>Elementtypen</strong> — ein Boolean als Zeichenkette, eine
		Zahl, wo ein Objekt hingehört.</li>
	<li><strong>Choice-Elemente</strong> — <code>value[x]</code> muss als
		genau eine Form erscheinen: <code>valueQuantity</code>,
		<code>valueString</code> und so weiter. Ein nacktes
		<code>value</code> oder zwei Formen gleichzeitig werden gemeldet.</li>
	<li><strong>Feste Werte und Muster</strong> — was das Profil
		festlegt.</li>
	<li><strong>Unbekannte Elemente</strong> — ein Name, den das Profil nicht
		definiert. Diese Prüfung fängt Tippfehler wie <code>genderr</code>
		oder Elemente eines anderen Ressourcentyps ab.</li>
</ul>
<p>In <code>meta.profile</code> deklarierte Profile werden automatisch
angewandt, sofern das definierende Paket installiert ist. Ist es das nicht,
sagt der Validator das, statt stillschweigend ein sauberes Ergebnis zu
melden — und wenn Profile gelaufen sind, sagt er auch das, denn „keine
Befunde“ bedeutet in beiden Fällen sehr Unterschiedliches.</p>
<p><strong>Terminologie bleibt außen vor.</strong> Eine
<code>required</code>-Bindung lässt sich nur durch Expansion des ValueSets
prüfen, was die Terminologiepakete oder einen Server voraussetzt. BridgeLab
lässt Bindungen ungeprüft, statt sie halb zu prüfen.</p>
<p>Das Installieren eines Pakets erfordert eine Professional-Lizenz. Bereits
installierte Pakete validieren in jeder Stufe weiter — eine abgelaufene
Testphase färbt zuvor saubere Ressourcen nie rot.</p>

<h3>Eigene FHIR-Regeln (Pro)</h3>
<p><strong>Werkzeuge → FHIR-Validierungsregeln…</strong> öffnet einen Editor
für eigene Prüfungen. Sie laufen bei jeder Validierung zusammen mit den
eingebauten und werden als gewöhnliches Plugin-Pack gespeichert
(<code>plugins/fhir/user-rules.json</code>), das Sie zwischen Rechnern
kopieren oder versionieren können.</p>
<p>Eine Regel hat eine von zwei Formen:</p>
<ul>
	<li><strong>Ausdruck muss wahr sein</strong> — eine FHIRPath-Invariante,
		so wie FHIR seine eigenen Constraints schreibt:
		<code>identifier.exists()</code> oder
		<code>value.exists() xor dataAbsentReason.exists()</code>.</li>
	<li><strong>Pfad + Prüfung</strong> — ein FHIRPath-Selektor und eine
		Aussage über die gelieferten Werte: muss vorhanden sein, wie viele,
		entspricht einem Muster, eines aus einer Liste, enthält einen Text
		oder eine Längengrenze.</li>
</ul>
<p>Setzen Sie <strong>Ressourcentyp</strong>, um die Regel auf Patient,
Observation usw. zu begrenzen, oder lassen Sie das Feld leer, damit sie für
alles gilt. Eine auf einen Typ begrenzte Regel greift auch für die
passenden Ressourcen in einem Bundle; der Befund wird dann unter
<code>entry[n].resource.…</code> gemeldet.</p>
<p>Jede Regel hat die Grenzen des FHIRPath-Evaluators, und alle Regeln
einer Validierung teilen sich das Doppelte: 100 Millionen Schritte und
120 Sekunden für die Ressource und, in einem Bundle, für jeden Eintrag. Ist
das aufgebraucht, laufen die übrigen Regeln nicht mehr, und ein Fehler
sagt, wie viele Prüfungen ausgelassen wurden, damit ein Ergebnis nie
vollständig aussieht, wenn es das nicht ist.</p>
<p><strong>An offener Ressource testen</strong> führt die bearbeitete Regel
vor dem Speichern auf der Ressource des aktiven Tabs aus und zeigt, welche
Werte der Selektor tatsächlich erfasst hat — der schnellste Weg, eine Regel
die zutrifft von einer zu unterscheiden, die nie lief. Hat die offene
Ressource einen anderen Typ, sagt der Editor das, statt einen Erfolg zu
melden. Reicht das Budget nicht, um alle erfassten Werte aufzulisten, sagt
der Test das und gilt nicht als bestanden.</p>
<p>Bereits geschriebene Regeln funktionieren in jeder Stufe; der Editor
erfordert eine Professional-Lizenz. Von Hand geschriebene Packs sind in
<code>docs/PLUGINS.md</code> dokumentiert.</p>
<p>Speichern schreibt nur die Regeln neu: Alles andere, was Sie in die
Datei geschrieben haben (ein <code>$schema</code>, ein Verantwortlicher, ein
Kommentar an einer Regel), bleibt erhalten. Hat sich die Datei auf der
Festplatte geändert, während der Editor offen war — die Regel eines
Kollegen, ein <code>git pull</code> —, verweigert Speichern das
Überschreiben; schließen und öffnen Sie den Editor erneut, um die aktuellen
Regeln zu sehen. Zwei Regeln mit derselben ID oder ein Muster, das sich
nicht kompilieren lässt, werden ebenfalls abgelehnt. Ist das Paket unter
<strong>Einstellungen → Plugins</strong> ausgeschaltet oder durch das
Community-Limit aktiver Pakete ausgeschlossen, sagt der Editor das:
<em>Testen</em> zeigt weiterhin, was eine Regel tun würde, aber F6 führt
sie nicht aus.</p>

<h3>FHIR-Vorlagen</h3>
<p><strong>Datei → Neue Nachricht aus Vorlage...</strong> enthält eine
FHIR-Kategorie: einen minimalen Patient, eine Blutdruck-Observation
mit Komponenten und ein Transaktions-Bundle, dessen Einträge einander
über <code>urn:uuid</code> referenzieren — öffnen Sie es und probieren
Sie die Graphansicht des Bundle-Visualisierers aus.</p>
`,
};

export const v2FhirSection: ManualSection = {
	id: 'v2-fhir',
	heading: 'Umwandlung HL7 v2 → FHIR R4',
	body: `
<p><strong>Werkzeuge → In FHIR R4 umwandeln…</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd>) macht aus der HL7-v2-Nachricht
im Editor ein FHIR-R4-<code>Bundle</code>, in einem neuen Tab, der nach der
Nachricht benannt ist (<em>ORU^R01 → FHIR</em>). Die Nachricht selbst bleibt,
wie sie ist. Der neue Tab ist ein gewöhnlicher FHIR-Tab: Er wird sofort
validiert wie mit F6 (der eingebaute R4-Kern, die installierten Pakete, Ihre
FHIR-Regeln), und neben dem Validierungsbereich öffnet sich der Bereich
<strong>Umwandlung</strong>.</p>

<h3>Woher die Zuordnungen stammen</h3>
<p>BridgeLab folgt den Zuordnungen des HL7-Implementierungsleitfadens
<em>Version 2 to FHIR</em>, Version 1.0.0 (Paket
<code>hl7.fhir.uv.v2mappings</code>, HL7 International). Seine Tabellen sind
in BridgeLab eingebaut, im Voraus kompiliert und dort korrigiert, wo sie sich
so, wie sie veröffentlicht sind, nicht verwenden lassen.
<code>THIRD-PARTY-NOTICES.md</code> nennt die Quelle, ihre Lizenzen (CC0-1.0
für den Inhalt, Apache-2.0 für das Repository) und was geändert wurde. Das
Ergebnis ist Basis-FHIR R4 (4.0.1).</p>

<h3>Unterstützte Nachrichten</h3>
<ul>
	<li><strong>ADT</strong>: die Strukturen ADT_A01, ADT_A02, ADT_A05,
		ADT_A06, ADT_A09, ADT_A11 und ADT_A17 und die Ereignisse, die sie
		verwenden (A04, A08, A13, A14, A28, A31, A07, A10…). Für ADT^A03 hat
		der Leitfaden keine Zuordnung: Die Nachricht wird mit der Zuordnung von
		A01 umgewandelt, und der Bericht sagt es.</li>
	<li><strong>ORU^R01</strong>: Laborbefunde (nicht die
		Mikrobiologie-Variante).</li>
</ul>
<p>Jede andere Nachricht wird abgelehnt, mit der Liste der Nachrichten, die
sich umwandeln lassen. Felder werden nach Position gelesen: Der Leitfaden
bildet v2.9 ab und behält die älteren Felder, also lassen sich Nachrichten ab
v2.3 umwandeln; eine ältere oder neuere Version wird ebenfalls umgewandelt,
mit einem Hinweis.</p>

<h3>Welche Nachricht</h3>
<p>In einem Text mit mehreren Nachrichten diejenige, in der der Cursor
steht: die, die die Statusleiste nennt (<em>Nachricht 3 von 12</em>). Steht
der Cursor vor der ersten Nachricht (auf den Kopfzeilen eines Batches), ist
es die erste, hinter der letzten (auf der leeren Zeile, die ein Einfügen
hinterlässt) die letzte. Steht
der Cursor auf einer Zeile zwischen zwei Nachrichten, wird nichts
umgewandelt, und BridgeLab sagt es. In einem Text, der Nachricht für
Nachricht gelesen wird (ein Log, eine Datei über 16 MB), ist es die aktuelle
Nachricht. Batch-Umschläge, Log-Zeilen und MLLP-Bytes gehören nie dazu. Der
Bereich Umwandlung sagt dann <em>umgewandelt: Nachricht 3 von 12</em>.</p>

<h3>Der Bereich Umwandlung</h3>
<p>Der Kopf zeigt die Zuordnung und die Version des Leitfadens
(<em>ORU_R01 · IG v2-to-FHIR 1.0.0</em>), einen Ausweichweg wie A03 mit der
Zuordnung von A01, die erstellten Ressourcen sowie die Fehler und Warnungen
der Validierung; ein Klick öffnet den Validierungsbereich. Hinweise werden
dort nicht gezählt: Jedes umgewandelte Bundle hat einen, für das fehlende
<code>meta</code>. Die Schaltflächen öffnen den Bundle-Visualisierer,
kopieren den Bericht als Text und exportieren ihn als JSON.</p>
<p>Die Liste sagt, was das Bundle nicht enthält, und warum: <em>PID-18 ·
Patient Account Number · der Leitfaden ordnet es nicht zu</em>, mit dem Wert,
wie er in der Nachricht steht, und die Hinweise der Umwandlung. Sie lässt
sich nach Segment oder nach Grund gruppieren, und nicht umgewandelte Werte,
Warnungen und Hinweise lassen sich ein- und ausblenden. Technische Werte, die
niemand in FHIR erwartet (Set IDs, MSH-1, MSH-2), bleiben verborgen, bis Sie
<em>Technische Werte anzeigen</em> ankreuzen. Ein langer Bericht wird
seitenweise gezeichnet.</p>
<p>Ein Klick auf eine Zeile markiert ihr Feld in der Nachricht, im Editor
und im Baum, wie ein Klick im Baum. In einem als Ganzes gelesenen Text
liest der Baum die Kopfzeile einer Nachricht, die mit Log-Text beginnt, und
jede Zeile einer Nachricht, die eigene Trennzeichen angibt, nach den Regeln
der ersten Nachricht: Das Feld
wird dann im Editor markiert, und im Baum sein Segment. Ist der Tab der Nachricht geschlossen
oder hat sich ihr Text seit der Umwandlung geändert, sagen die Zeilen das
stattdessen: Wandeln Sie die Nachricht erneut um, um ihnen zu folgen.
<strong>Ansicht → Umwandlung</strong> holt den Bereich zurück, nachdem Sie
ihn geschlossen haben.</p>
<p>Der Bereich gehört zum umgewandelten Tab, solange die App geöffnet ist:
Nach einem Neustart ist der Tab ein gewöhnlicher FHIR-Tab, ohne Bericht.</p>

<h3>Optionen</h3>
<p><strong>Einstellungen → FHIR-Umwandlung</strong>:</p>
<ul>
	<li><strong>Bundle-Typ</strong>: <em>message</em> (wie der Leitfaden MSH
		abbildet; MessageHeader zuerst), <em>collection</em> oder
		<em>transaction</em> (jeder Eintrag ein POST).</li>
	<li><strong>Uhrzeiten ohne Zeitzone</strong>: Eine v2-Uhrzeit ohne
		Zeitzone übernimmt die von MSH-7; nennt auch MSH-7 keine, gilt die
		Zeitzone dieses Computers (mit ihrem aktuellen Versatz angezeigt) oder
		ein fester Versatz Ihrer Wahl. Der Bericht sagt, wann sie verwendet
		wurde.</li>
	<li><strong>Dieselben IDs für dieselbe Nachricht</strong> (an): IDs, die
		aus der Nachricht abgeleitet sind, sodass eine erneute Umwandlung
		dieselben IDs ergibt (mit Provenance unterscheidet sich weiterhin die
		Zeit, zu der die Umwandlung festgehalten wird); aus: jedes Mal neue
		zufällige IDs.</li>
	<li><strong>Provenance-Ressourcen einschließen</strong> (an), die der
		Leitfaden aus MSH und EVN erstellt, und die, die die Umwandlung
		festhält.</li>
	<li><strong>Für Befunde (ORU) einen ServiceRequest erstellen</strong>
		(aus): Der Leitfaden erstellt ihn für eine ORU nur "if a ServiceRequest
		needs to be created for the receiver". Er trägt den anfordernden Arzt
		(ORC-12, OBR-16), der sonst nirgends hingeht.</li>
	<li><strong>Diagnosen (DG1)</strong>: Erkrankungen des Patienten
		(Condition, die Voreinstellung), Diagnosen des Kontakts (Encounter)
		oder einer Behandlungsepisode (EpisodeOfCare).</li>
	<li><strong>Originalnachricht in die Provenance aufnehmen</strong> (aus),
		base64-kodiert, als Dokument, auf das die Provenance verweist: nur mit
		den Provenance-Ressourcen. Siehe <em>Datenschutz</em>.</li>
</ul>

<h3>Was BridgeLab entscheidet</h3>
<p>Wo der Leitfaden die Wahl dem Implementierer überlässt oder seine Daten
sich nicht wörtlich befolgen lassen, entscheidet BridgeLab, und der Bericht
sagt es:</p>
<ul>
	<li>IDs werden aus der Nachricht abgeleitet (siehe <em>Optionen</em>).
		Jeder Verweis auf einen Eintrag ist dessen
		<code>urn:uuid:</code>-Full-URL, und keiner zeigt auf einen Eintrag,
		der fehlt; die Provenance-Ressourcen nennen das Bundle selbst über
		seinen Identifier (MSH-10).</li>
	<li>Zeilen, die der Leitfaden nur in einem in Worten beschriebenen Fall
		anwendet, entscheidet BridgeLab: Manche folgen den Optionen oben
		(wohin ein DG1 gehört, der ServiceRequest einer ORU…), manche gelten
		immer (AL1-4 als Schweregrad der Reaktion, PID-19 als
		US-Sozialversicherungsnummer…), manche, wenn eine Bedingung zutrifft
		(OBR-2 und OBR-3 kennzeichnen den Befund, wenn ORC-2 und ORC-3 leer
		sind; eine zuweisende Stelle, die durch eine OID, eine UUID oder eine
		URI benannt ist, ist ein System, sonst eine Organisation), und die
		übrigen bleiben aus. Die Werte, die eine ausgelassene Zeile
		übernommen hätte, werden mit dem Grund aufgeführt.</li>
	<li>Ein Element, das R4 verlangt und die Nachricht nicht liefert, erhält
		mit einer Warnung einen Wert, wenn einer passt: Ein Status, den die
		Nachricht nicht nennt, ist <code>unknown</code>, oder
		<code>active</code> für eine Coverage oder eine EpisodeOfCare (ein in
		einer Nachricht gesendeter Datensatz gilt), und ein Encounter ohne
		Klasse erhält die Klasse "unknown". OBX-11-Codes, für die der
		Leitfaden keinen Status angibt, erhalten den nächstliegenden: R und S
		sind <code>preliminary</code>, I ist <code>registered</code>. Eine
		Ressource, die sich nicht vervollständigen lässt, wird nicht erstellt,
		und der Bericht nennt das fehlende Element.</li>
	<li>ADT^A03 wird mit der Zuordnung von A01 umgewandelt.</li>
	<li>Die Textzeilen eines OBX (wiederholtes ST, TX, FT) ergeben einen
		Wert, durch Zeilenumbrüche verbunden.</li>
	<li>Identische Entitäten (eine Organization, ein Practitioner, eine
		Location, zweimal genannt) werden zu einem Eintrag.</li>
</ul>

<h3>Grenzen</h3>
<ul>
	<li>Das Ergebnis ist Basis-FHIR R4, wie der Leitfaden es abbildet: Kein
		nationales oder lokales Profil (US Core, die deutschen Profile…) wird
		angewendet.</li>
	<li>Die Validierung prüft die Struktur gegen R4; Codes werden nicht gegen
		ihre Value Sets geprüft. Prüfen Sie wichtige Bundles zusätzlich mit dem
		offiziellen HL7-Validator.</li>
	<li>Eine Nachricht nach der anderen, nur von HL7 v2 nach FHIR.</li>
</ul>

<h3>Datenschutz</h3>
<p>Alles geschieht auf diesem Computer. Der Bericht zeigt die Werte der
Nachricht, Patientendaten eingeschlossen: Bericht kopieren und Bericht als
JSON exportieren legen sie in die Zwischenablage und in die Datei, die Sie
wählen. Mit eingeschalteten Provenance-Ressourcen legt
<em>Originalnachricht aufnehmen</em> die ganze Nachricht ins
Bundle, mit allen Patientendaten darin, auch denen, die das Bundle sonst
auslässt. Mit eingeschalteter Nutzungsstatistik zählt BridgeLab die
Umwandlungen und sendet nichts von der Nachricht.</p>

<h3>Edition</h3>
<p>Die Umwandlung in der App gehört zu BridgeLab Pro und zur Testversion;
Community zeigt, wie Sie upgraden. <code>bridgelab-cli convert</code> auf
der Kommandozeile ist kostenlos.</p>
`,
};

export const pluginsSection: ManualSection = {
	id: 'plugins',
	heading: 'Plugin-Packs',
	body: `
<p>Mit Plugin-Packs erweitern Sie Validator und Anonymisierer von
BridgeLab, <strong>ohne Code zu schreiben</strong> und ohne jegliche
Codeausführung zuzulassen. Jedes Pack ist eine JSON-Datei in einem
Benutzerordner.</p>

<h3>Wo Plugins liegen</h3>
<p>Klicken Sie auf <strong>Einstellungen → Plugins → Plugin-Ordner
öffnen</strong>, um das Verzeichnis im Dateimanager anzuzeigen. Der
Aufbau:</p>
<pre><code>&lt;config&gt;/BridgeLab/plugins/
├── validation/
│   ├── hospital-adt-rules.json
│   └── z-segment-checks.json
├── fhir/
│   └── user-rules.json
└── anonymization/
    └── eu-national-id.json</code></pre>

<p>Unter Windows liegt die Wurzel in
<code>%APPDATA%\\BridgeLab\\plugins</code>, unter macOS in
<code>~/Library/Application Support/BridgeLab/plugins</code>, unter
Linux in <code>~/.config/BridgeLab/plugins</code>.</p>

<p>Dort liegen drei Arten von Packs: HL7-v2-Validierungsregeln
(<code>validation/</code>, unten), FHIR-Validierungsregeln
(<code>fhir/</code> — eine FHIRPath-Invariante oder ein Selektor plus
Prüfung; siehe <em>FHIR-Unterstützung → Eigene FHIR-Regeln</em>)
und zusätzliche PHI-Felder für den Anonymisierer
(<code>anonymization/</code>, unten).</p>

<p><strong>Jede Edition hat den gesamten Mechanismus</strong> — alle drei
Arten, jeden Prüftyp, Neuladen und das Schalten einzelner Packs. Der
einzige Unterschied ist, wie viele Packs gleichzeitig aktiv sein können:
bis zu <strong>3</strong> in Community, unbegrenzt in Pro und Enterprise.
Der integrierte Editor, der FHIR-Packs schreibt, ist Pro; ein von Hand
geschriebenes FHIR-Pack läuft in Community wie jedes andere.</p>

<h3>Validierungsregel-Pack</h3>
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

<h3>Unterstützte Prüftypen</h3>
<table>
	<tr><th>Check</th><th>Parameter</th><th>Anwendungsbeispiel</th></tr>
	<tr><td><code>not_empty</code></td><td>—</td>
		<td>Feld muss befüllt sein.</td></tr>
	<tr><td><code>regex</code></td><td><code>pattern</code></td>
		<td>Nachname muss mit einem Großbuchstaben beginnen.</td></tr>
	<tr><td><code>one_of</code></td><td><code>values[]</code></td>
		<td>Patientenklasse muss I, O oder E sein.</td></tr>
	<tr><td><code>max_length</code></td><td><code>max</code></td>
		<td>MRN ≤ 16 Zeichen.</td></tr>
	<tr><td><code>min_length</code></td><td><code>min</code></td>
		<td>SSN ≥ 9 Ziffern.</td></tr>
	<tr><td><code>contains</code></td><td><code>value</code></td>
		<td>Visit Number muss einen Bindestrich enthalten.</td></tr>
</table>
<p>Ergänzen Sie <code>"component": 1</code>, um eine Regel auf eine
bestimmte Komponente einzugrenzen (z. B. den Nachnamen in PID-5.1).</p>

<h3>Anonymisierungsregel-Pack</h3>
<pre><code>{
  "id": "eu-extra-phi",
  "name": "EU extra PHI fields",
  "enabled": true,
  "phi_rules": [
    { "segment": "ZPI", "field": 2,  "sensitivity": "high",
      "name": "National ID" }
  ]
}</code></pre>

<h3>Packs verwalten</h3>
<p><strong>Einstellungen → Plugins</strong> listet jedes Pack mit
Autor, Version, Regelanzahl und Pfad auf. Schalten Sie einzelne Packs
ein oder aus (die Wahl wird gespeichert), klicken Sie nach dem
Bearbeiten einer Datei auf <em>Neu laden</em>, oder öffnen Sie über
<em>Plugin-Ordner öffnen</em> den Ordner zum Bearbeiten in Ihrer
bevorzugten IDE.</p>

<div class="note">Dateien, die sich nicht parsen lassen, erscheinen
mit einem roten Fehlerbanner, brechen aber die Registry nicht - Ihre
übrigen Packs funktionieren weiter.</div>

<p class="note">In der Community-Stufe sind bis zu <strong>3
Packs</strong> gleichzeitig aktiv: Darüber hinaus aktivierte Packs
tragen ein „Inaktiv“-Badge und steuern keine Regeln bei, bis ein Platz
frei wird (ein anderes Pack deaktivieren oder upgraden).</p>
`,
};

export const licensingSection: ManualSection = {
	id: 'licensing',
	heading: 'Lizenzierung',
	body: `
<p>BridgeLab gibt es in drei Stufen. Die Aufteilung der Funktionen ist
so gestaltet, dass Community-Anwender dauerhaft echte tägliche
HL7-Arbeit erledigen können, während Pro und Enterprise Funktionen
freischalten, die Integrationsteams und Krankenhäuser benötigen.</p>

<table>
	<tr><th>Funktion</th><th>Community</th><th>Pro</th><th>Enterprise</th></tr>
	<tr><td>HL7-v2.x-Editor, Parser, Validierung</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>FHIR-Parsing + Baumansicht</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>MLLP-Versand, HTTP GET ohne Auth-Header</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Konformität mit dem FHIR-R4-Kern (integriert)</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>XSD-Export</td>
		<td>4 v2.5-Nachrichten</td><td>Vollständiger Katalog</td><td>Vollständiger Katalog</td></tr>
	<tr><td>PHI-Erkennung (nur Anzeige)</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Plugin-Packs (alle Arten, jeder Prüftyp)</td>
		<td>3 gleichzeitig aktiv</td><td>Unbegrenzt</td><td>Unbegrenzt</td></tr>
	<tr><td>MLLP-Listener</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>HTTP POST/PUT/DELETE/PATCH, und Authentifizierung bei jeder Methode</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Anonymisierungsmaskierung</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>JSON-/CSV-Export</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Batch-Validierung</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>FHIR-Profilpakete und Regeleditor</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>FHIRPath-Evaluator + Bundle-Visualisierer</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Umwandlung HL7 v2 → FHIR R4</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Gespeicherte Testfälle</td>
		<td>10</td><td>Unbegrenzt</td><td>Unbegrenzt</td></tr>
	<tr><td>SOAP + Prioritätsunterstützung</td>
		<td>—</td><td>—</td><td>✓</td></tr>
</table>

<p class="note">Die Tabelle gilt für die Desktop-App. Die kostenlose
<code>bridgelab-cli</code> liest keine Lizenz: ihre Befehle
<code>anonymize</code>, <code>batch</code>, <code>convert</code>, <code>to-json</code>,
<code>fhirpath</code> und die Prüfungen mit FHIR-Paketen funktionieren in
jeder Edition; nur ihr XSD-Export ist auf den Community-Umfang
beschränkt, und sie wendet die Grenze von 3 Plugin-Paketen an.</p>

<p class="note">Community erlaubt bis zu <strong>3 aktive
Plugin-Packs</strong> und <strong>10 gespeicherte Testfälle</strong>.
Nichts wird jemals gesperrt oder gelöscht: Über dem Limit gespeicherte
Testfälle (z. B. aus der Testphase) bleiben sichtbar, bearbeitbar und
ausführbar; Plugin-Packs über dem Limit von 3 bleiben installiert und
sichtbar, werden aber als inaktiv angezeigt und tragen keine Regeln
bei, bis ein Platz frei wird oder die Lizenz aufgewertet wird. Nur neue
Speicherungen und Aktivierungen über dem Limit fragen nach einem
Upgrade.</p>

<h3>Testversion</h3>
<p>Beim ersten Start beginnt eine <strong>14-tägige
Pro-Testversion</strong> mit allen aktivierten Pro-Funktionen. Das
(gelbe) Testversions-Banner lässt sich schließen; bei 3 verbleibenden
Tagen wird es rot und bleibt als Erinnerung sichtbar.</p>

<p>Läuft die Testversion ab, <strong>stellt BridgeLab die Arbeit nicht
ein</strong> - es fällt auf die Community-Stufe zurück, und das Banner
fordert Sie zum Upgrade auf. Ihre Nachrichten, Einstellungen, Plugins
und Testfälle bleiben unangetastet.</p>

<h3>Updates</h3>
<p>Es wird nichts abgefragt, bevor Sie entschieden haben. Beim ersten
Start fragt BridgeLab in einem Banner oben im Fenster, ob nach neuen
Versionen gesucht werden darf (das Windows-Setup, die <code>.exe</code>, fragt bereits bei der
Installation, dann fragt die App nicht erneut). <em>Ja, prüfen</em> und
<em>Nein</em> werden unter Einstellungen → Datenschutz gespeichert; wird
das Banner ohne Antwort geschlossen, kommt die Frage beim nächsten Start
wieder.</p>
<p>Einmal täglich, einige Sekunden nach dem Start, fragt BridgeLab GitHub
(<code>api.github.com</code>) nach der neuesten Version. Gibt es eine
neuere, erscheint ein Banner mit <em>Herunterladen</em> (öffnet die
Release-Seite), <em>Diese Version überspringen</em> und einer
Schließen-Schaltfläche; installiert wird nichts automatisch. Die Anfrage
enthält nichts über Sie, den Computer oder Ihre Dateien und wird ohne
Internetzugang stillschweigend übersprungen. Abschalten unter
<strong>Einstellungen → Datenschutz → Beim Start nach neuen Versionen
suchen</strong>; <strong>Hilfe → Nach Updates suchen</strong> funktioniert
jederzeit auf Anfrage.</p>
<p>Der Windows-Installer stellt dieselbe Frage bei der ersten Installation
(<em>Ja</em> ist voreingestellt; eine stille Installation fragt nicht,
ebenso wenig das <code>.msi</code>-Paket: Dann fragt die App im Banner).
Auf verwalteten Rechnern kann der Administrator die Prüfung für alle
Benutzer abschalten, das Kontrollkästchen in den Einstellungen erscheint
dann gesperrt: eine Datei
<code>policy.json</code> mit <code>{"disable_update_check": true}</code> in
<code>%ProgramData%\\BridgeLab\\</code> (Windows),
<code>/Library/Application Support/BridgeLab/</code> (macOS) bzw.
<code>/etc/bridgelab/</code> (Linux). Unter Windows müssen die Datei und
ihr Ordner Administrators oder SYSTEM gehören, wie es der Fall ist, wenn
ein Administrator oder ein Verteilungswerkzeug sie anlegt, und nur
Administrators, SYSTEM und TrustedInstaller dürfen die Datei ändern können
(sie schreiben oder sie im Ordner löschen oder ersetzen; das
voreingestellte Recht der Benutzer, im Ordner Dateien anzulegen, ist
unschädlich). Andernfalls wird sie ignoriert, und
<strong>Einstellungen → Datenschutz</strong> nennt den Grund. Eine Datei,
die kein
gültiges JSON ist, wird ebenfalls ignoriert, und
<strong>Einstellungen → Datenschutz</strong> weist darauf hin, mit der
Datei und dem Grund.</p>
<p>Die Umgebungsvariable <code>BRIDGELAB_DISABLE_UPDATE_CHECK=1</code>
bewirkt dasselbe, aber nur für ein BridgeLab, das mit ihr in seiner
Umgebung gestartet wird, für den ganzen Rechner also nur dort, wo sie
systemweit gesetzt ist: unter Windows als Systemvariable (sie erreicht
jeden Benutzer bei seiner nächsten Anmeldung); unter Linux in
<code>/etc/environment</code>, das bei der Anmeldung gelesen wird (ein
Shell-Profil wie <code>~/.bashrc</code> erreicht keine aus dem Menü
gestartete App). Unter macOS sieht eine aus dem Finder, dem Dock oder
Spotlight geöffnete App keine Variablen aus Shell-Profilen: Verwenden Sie
dort <code>policy.json</code>.</p>
<p><strong>Hilfe → Über BridgeLab</strong> zeigt die Version und ihren
Build-Code (z. B. <em>Build 20261120.1ea84f3</em>: das Datum und die
Revision des Quellcodes). Nennen Sie beides, wenn Sie sich an den Support
wenden, damit wir genau wissen, welchen Build Sie verwenden;
<code>bridgelab-cli --version</code> gibt denselben Code aus.</p>

<h3>Eine Lizenz kaufen</h3>
<p><strong>Hilfe → Lizenz kaufen…</strong> öffnet im Browser den
Preisbereich der BridgeLab-Website, wo Professional und Enterprise
online per Karte gekauft werden; der Aktivierungscode kommt per E-Mail.
Dieselbe Seite ist einen Klick entfernt über die Schaltflächen
<em>Preise &amp; Kauf</em> im Aktivierungsdialog und <em>Tarife
vergleichen</em> im Testversions-Banner. Rechnung,
Bestellung oder Angebot nötig? Schreiben Sie an
<a href="mailto:info@techemv.it">info@techemv.it</a>.</p>

<h3>Aktivierung</h3>
<p>Öffnen Sie den Aktivierungsdialog über:</p>
<ul>
	<li><strong>Einstellungen → Lizenzaktivierung → Lizenz
		aktivieren</strong></li>
	<li><strong>Hilfe → Lizenz aktivieren</strong></li>
	<li>Die Schaltfläche <em>Aktivieren</em> im Testversions-Banner</li>
</ul>

<p><strong>Online-Aktivierung (Standard):</strong> Nach dem Kauf
erhalten Sie per E-Mail einen Aktivierungscode der Form
<code>BL-PRO-XXXX-XXXX-XXXX</code>. Fügen Sie ihn in das Schlüsselfeld
ein: Die App tauscht ihn mit einem einzigen HTTPS-Aufruf gegen eine
signierte, an diesen Rechner gebundene Lizenz. Verwenden Sie
<em>Deaktivieren</em>, um den Arbeitsplatz freizugeben, bevor Sie auf
einen anderen Computer wechseln.</p>

<p>Abonnement verl&auml;ngert? Klicken Sie im Dialog auf <em>Lizenz
aktualisieren</em>, um das neue Ablaufdatum sofort zu &uuml;bernehmen —
oder tun Sie nichts: Innerhalb von 14 Tagen vor Ablauf holt die App es
beim Start selbst&auml;ndig und lautlos nach (niemals Fehlermeldungen
auf Offline-Rechnern).</p>

<p><strong>Offline-Schlüssel (isolierte / Air-Gapped-Umgebungen):</strong>
Senden Sie eine E-Mail an
<a href="mailto:info@techemv.it">info@techemv.it</a> mit Ihrer
<strong>Hardware-ID</strong> (angezeigt unter „Offline-Schlüssel
benötigt?" im Aktivierungsdialog, ebenso sichtbar unter
Einstellungen → Lizenzaktivierung). TECHEMV SRL sendet eine signierte,
an Ihren Rechner gebundene Lizenz zurück — ein Internetzugang ist zu
keinem Zeitpunkt erforderlich. Der Dialog zeigt vor der Aktivierung
den Namen des Lizenznehmers und die enthaltenen Berechtigungen an.</p>

<h3>Offline-Verifizierung</h3>
<p>Unabhängig vom gewählten Weg erfolgt die routinemäßige Lizenzprüfung
rein lokal - die App muss den Lizenzserver nie kontaktieren, um weiter
zu funktionieren. Der Server wird nur kontaktiert für: die
Aktivierung per Code; die automatische Prüfung beim Start bei online
aktivierten Lizenzen - einmal pro Woche, und einmal täglich innerhalb
von 14 Tagen vor Ablauf und danach -, die eine Verlängerung übernimmt
und, falls der Code widerrufen wurde (etwa nach einer Erstattung), die
App auf Community zurücksetzt; die Freigabe des Arbeitsplatzes über
<em>Deaktivieren</em>; und Opt-in-Nutzungsstatistiken. Ist der Server
nicht erreichbar, ändert die Prüfung nichts. Der Schlüssel trägt eine Ed25519-Signatur, die
die App gegen einen eingebetteten öffentlichen Schlüssel
verifiziert.</p>

<h3>Datenschutz und Nutzungsstatistiken</h3>
<p>BridgeLab kann <strong>Nutzungsstatistiken</strong> an TECHEMV
senden — standardmäßig deaktiviert, aktivierbar unter
<strong>Einstellungen → Datenschutz</strong>. Wenn aktiviert, erfolgt
der automatische Versand höchstens einmal täglich; die Schaltfläche
<em>Jetzt senden</em> überträgt sofort. Jeder Bericht enthält
Produktname, App-Version, Betriebssystem und Prozessorarchitektur,
Sprache der Oberfläche, Lizenzstufe, Tage seit der Installation, Anzahl
aktiver Plugin-Packs, Nutzungszähler, einen Zeitstempel, eine
<strong>zufällige Installations-ID</strong> und — nur bei online
aktivierten Lizenzen — den <strong>Aktivierungscode</strong> (zur
Kennzeichnung widerrufener Lizenzen). Die Daten sind daher
<strong>pseudonym</strong>, nicht vollständig anonym:
Nachrichteninhalte, Dateinamen, Hostnamen, Benutzernamen oder
Patientendaten werden niemals gesendet, und das exakte JSON lässt sich
über <em>Zeigen, was gesendet wird</em> einsehen. Bei ausgeschaltetem
Schalter (Standard) wird nichts übertragen, und Netzwerkprobleme
erzeugen niemals Fehlermeldungen: Eine vollständig offline betriebene
Installation ist ein normales, unterstütztes Szenario.</p>
<p>Auf verwalteten Rechnern kann der Administrator die
Nutzungsstatistik für alle Benutzer abschalten: Ergänzen Sie
<code>"disable_telemetry": true</code> in derselben
<code>policy.json</code> wie für die Versionsprüfung, oder setzen Sie
<code>BRIDGELAB_DISABLE_TELEMETRY=1</code> dort, wo BridgeLab sie sieht
(es gelten dieselben Regeln wie für die Variable der Versionsprüfung,
oben). Dann wird nichts
gesendet, unabhängig von der Wahl des Benutzers, und das Kontrollkästchen
in den Einstellungen ist gesperrt.</p>
`,
};

export const shortcutsSection: ManualSection = {
	id: 'shortcuts',
	heading: 'Tastenkombinationen',
	body: `
<p>Die Tastenkombinationen von BridgeLab sind unter
<strong>Einstellungen → Tastenkombinationen</strong> frei
konfigurierbar. Klicken Sie auf eine Belegung, drücken Sie eine neue
Tastenkombination und bestätigen Sie mit OK.</p>

<h3>Standardbelegung</h3>
<table>
	<tr><td><kbd>Ctrl</kbd>+<kbd>O</kbd></td><td>Datei öffnen</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>N</kbd></td><td>Neu aus Vorlage</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>L</kbd></td><td>Testfall-Bibliothek</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>S</kbd></td><td>Speichern</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></td><td>Speichern unter</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>W</kbd></td><td>Tab schließen</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>B</kbd></td><td>Baum ein-/ausblenden</td></tr>
	<tr><td><kbd>F6</kbd></td><td>Validieren</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>K</kbd></td><td>Kommunikationspanel</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>P</kbd></td><td>FHIRPath-Panel</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>J</kbd></td><td>Validierungspanel</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd></td><td>Segmentraster</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd></td><td>Interpretationspanel</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd></td><td>Nachrichtenliste</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Bild↓</kbd></td><td>Nächste Nachricht</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Bild↑</kbd></td><td>Vorherige Nachricht</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd></td><td>In FHIR R4 umwandeln</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>,</kbd></td><td>Einstellungen</td></tr>
	<tr><td><kbd>F1</kbd></td><td>Dieses Benutzerhandbuch, in einem eigenen Fenster: Ein erneutes F1 holt es in den Vordergrund, und es wird zusammen mit dem Hauptfenster geschlossen</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd></td><td>Befehlspalette des Editors (alle Monaco-Befehle: Gehe zu Zeile, Falten, Groß-/Kleinschreibung, Zeilen sortieren…; auch im Kontextmenü des Editors)</td></tr>
	<tr><td><kbd>Alt</kbd>+<kbd>T</kbd></td><td>Segment im Baum anzeigen (Kontextmenü des Editors)</td></tr>
	<tr><td><kbd>Alt</kbd>+<kbd>C</kbd></td><td>Segment kopieren (Kontextmenü des Editors)</td></tr>
</table>

<p>Unter macOS ist <kbd>Ctrl</kbd> in diesen Tastenkürzeln <kbd>⌘</kbd> (Befehl) und <kbd>Alt</kbd> ist <kbd>⌥</kbd> (Wahl); die Liste in den Einstellungen zeigt sie so. Dort verwendet der Editor <kbd>⌘⌥F</kbd> für Ersetzen, <kbd>⌘⇧Z</kbd> für Wiederholen und <kbd>⌃G</kbd> (Control) für Gehe zu Zeile, und Segment im Baum anzeigen und Segment kopieren sind <kbd>⌘⌥T</kbd> und <kbd>⌘⌥C</kbd>: <kbd>⌥T</kbd> und <kbd>⌥C</kbd> geben † und ç ein. Die Control-Taste ist nicht Befehl: <kbd>⌃K</kbd> bleibt eine Taste des Editors. Unter Windows und Linux zählt auch die Windows-Taste (Super) nicht als Ctrl.</p>

<h3>Konflikterkennung</h3>
<p>Wählen Sie eine Tastenkombination, die bereits einer anderen Aktion
zugewiesen ist, warnt Sie der Editor - bestätigen Sie, um die Belegung
zu übertragen, oder wählen Sie eine andere Taste. Die Tastenkürzel von
BridgeLab wirken auch im Editor: Geben Sie einem eine Taste, die auch
der Editor verwendet (etwa <kbd>Ctrl</kbd>+<kbd>G</kbd>), weist die
Warnung darauf hin, und im Editor gewinnt die Aktion von BridgeLab. Die
eigenen Tasten des Editors (<kbd>Ctrl</kbd>+<kbd>F</kbd>,
<kbd>Ctrl</kbd>+<kbd>D</kbd>, ...) werden zur Information angezeigt und
lassen sich nicht neu belegen. Ein Tastenkürzel braucht <kbd>Ctrl</kbd>
oder <kbd>Alt</kbd>, oder ist eine von <kbd>F2</kbd>-<kbd>F12</kbd>: ein
einzelner Buchstabe würde beim Tippen auslösen (unter macOS <kbd>⌘</kbd>
oder <kbd>⌃</kbd>, denn <kbd>⌥</kbd> mit einem Buchstaben gibt ein
Zeichen ein). Solange ein Dialog geöffnet ist, warten die Tastenkürzel,
bis er geschlossen ist; <kbd>F1</kbd> funktioniert trotzdem. Ein Dialog
übernimmt beim Öffnen die Tastatur, auch wenn er aus dem Editor heraus
geöffnet wird: Was Sie tippen, <kbd>Tab</kbd> und <kbd>Enter</kbd> gehen
an den Dialog, nie an die Nachricht dahinter, und <kbd>Esc</kbd>
schließt ihn; danach hat der Editor die Tastatur wieder, mit dem Cursor
an der alten Stelle.
<kbd>F1</kbd> öffnet
immer dieses Handbuch oder holt es in den Vordergrund. <em>Nachricht
erneut analysieren</em> hat keine Standardtaste; vergeben Sie bei Bedarf
eine.</p>

<h3>Zurücksetzen</h3>
<p>Klicken Sie auf <em>Alle zurücksetzen</em>, um jede
Tastenkombination auf ihren Standard zurückzusetzen, oder auf die
kleine ↺-Schaltfläche neben einem Eintrag, um nur diesen
zurückzusetzen. Hat inzwischen eine andere Aktion die Standardtaste dieses
Eintrags, erscheint dieselbe Warnung wie bei der Wahl einer Taste:
<em>Neu zuweisen</em> holt die Taste zurück, <em>Abbrechen</em> lässt
alles, wie es ist.</p>
`,
};
