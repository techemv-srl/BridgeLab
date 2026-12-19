import type { ManualSection } from '../helpContent';
import { mockupAppShellDe as mockupAppShell, mockupContextMenuDe as mockupContextMenu } from './mockups';

export const getStarted: ManualSection = {
	id: 'getting-started',
	heading: 'Erste Schritte',
	body: `
<p>BridgeLab ist ein moderner Nachrichteneditor für HL7 v2.x und FHIR,
entwickelt für Fachleute der Gesundheitsintegration. Er basiert auf
einem Rust-Backend für schnelles Parsing (eine 10-MB-Nachricht mit Base64-Anhang
öffnet sich in etwa 2 Sekunden) und einem Svelte-5-Frontend mit dem Monaco-Editor.</p>

<p>Das Hauptfenster ist in vier Bereiche unterteilt:</p>
${mockupAppShell}

<ol>
	<li><strong>Menüleiste und Testversions-Banner</strong> oben - die
		Menüs Datei, Bearbeiten, Ansicht, Werkzeuge und Hilfe sowie ein
		gelbes/rotes Banner, das an den Status der Pro-Testversion
		erinnert.</li>
	<li><strong>Baum-Panel</strong> links - die analysierte
		Nachrichtenstruktur mit Pfeilen zum Auf- und Zuklappen sowie
		unten ein Feld-Inspektor mit den HL7-Schemainformationen zum
		ausgewählten Knoten.</li>
	<li><strong>Editor und Tabs</strong> in der Mitte - Monaco-Editor
		mit HL7-Syntaxhervorhebung; Multi-Tab-Leiste, um mehrere
		Nachrichten gleichzeitig geöffnet zu halten.</li>
	<li><strong>Statusleiste</strong> unten - Nachrichtentyp, Version,
		Segmentanzahl, Cursorposition.</li>
</ol>

<h3>Eine Nachricht öffnen</h3>
<ul>
	<li><strong>Datei → Datei öffnen</strong> (<kbd>Ctrl</kbd>+<kbd>O</kbd>) -
		nativer Dateidialog für <code>.hl7</code>, <code>.txt</code>,
		<code>.msg</code>, <code>.json</code>, <code>.xml</code>.</li>
	<li><strong>Drag &amp; Drop</strong> - ziehen Sie eine Datei auf den
		Editorbereich.</li>
	<li><strong>Einfügen</strong> - klicken Sie in den Editor und fügen
		Sie die Nachricht ein (<kbd>Ctrl</kbd>+<kbd>V</kbd>). Die
		automatische Analyse startet 500 ms nach dem letzten
		Tastenanschlag (Verzögerung, oder abschalten, unter
		<strong>Einstellungen → Analysator</strong>).</li>
	<li><strong>Was sich öffnen lässt:</strong> Leerzeilen, Leerzeichen,
		ein BOM oder MLLP-Rahmen vor <code>MSH</code>, UTF-16-Dateien (das
		„Unicode“ des Windows-Editors) und FHS/BHS-Batchdateien werden so
		gelesen, wie sie sind. Eine Datei, die BridgeLab nicht analysieren
		kann, öffnet sich trotzdem als Text zum Korrigieren, mit einem
		Hinweis auf den Grund. Eine Datei mit zwei oder mehr Nachrichten
		öffnet sich mit der Nachrichtenliste (siehe <em>Die
		Nachrichtenliste</em>). Das Log einer Schnittstellen-Engine, dessen erste Zeile kein Header ist, öffnet sich auf seiner ersten Nachricht.</li>
	<li><strong>Größe:</strong> Eine Datei bis 16 MB öffnet sich sofort.
		Zwischen 16 und 64 MB fragt BridgeLab vorher: Die App belegt weit
		mehr Arbeitsspeicher als die Datei (eine Datei mit vielen kurzen
		Nachrichten kann sie auf mehrere GB bringen). Eine Datei
		über 64 MB, ein Gerät oder eine benannte Pipe öffnet sich nicht, und
		eine Meldung nennt den Grund. Ein Tab der letzten Sitzung, dessen
		Datei inzwischen eine Grenze überschritten hat, kommt leer zurück,
		mit dem Grund, statt bei jedem Start gelesen zu werden.
		Eingefügter Text folgt denselben Grenzen: Über 16 MB fragt
		BridgeLab zuerst, über 64 MB fügt es ihn nicht ein. Ein Text mit mehreren Nachrichten über 16 MB wird Nachricht für Nachricht gelesen (siehe <em>Die Nachrichtenliste</em>).</li>
	<li><strong>Datei → Neue Nachricht aus Vorlage...</strong>
		(<kbd>Ctrl</kbd>+<kbd>N</kbd>) - vorbefüllte Vorlagen für ADT,
		ORM, ORU, SIU und mehr. Felder wie MSH-7 und MSH-10 werden mit
		dem aktuellen Zeitstempel und einer eindeutigen Nachrichten-ID
		befüllt.</li>
	<li><strong>Datei → Beispielnachrichten</strong> (auch auf dem
		Startbildschirm) - vollständige, realistische Nachrichten statt
		Gerüste: ADT für Aufnahme, Registrierung, Aktualisierung, Entlassung
		und Zusammenführung, ORU mit Befunden (ein Blutbild mit zwölf Werten,
		ein Stoffwechselprofil), ORM, SIU, MDM, DFT, VXU und ein ACK, in den
		Versionen 2.3, 2.5 und 2.5.1. Nach Version filtern, Vorschau ansehen
		und in einem neuen Tab öffnen. Jedes Beispiel besteht die
		Validierung; Patienten und Daten sind fiktiv.</li>
</ul>
<p><strong>Speichern.</strong> <strong>Datei → Speichern unter</strong>
und das erste Speichern eines neuen Tabs bieten den Dateityp an, der zum
Tab passt — HL7 Messages (<code>*.hl7</code>), FHIR JSON
(<code>*.json</code>) oder FHIR XML (<code>*.xml</code>) — sowie All
Files, und ein ohne Dateiendung eingegebener Name erhält die Endung
dieses Typs (gibt es schon eine Datei mit diesem Namen, fragt BridgeLab
vorher nach). Gespeichert wird über eine temporäre Kopie, die nur Sie
lesen können; Berechtigungen, ACL und erweiterte Attribute der Datei
bleiben erhalten. Ein Gerät, eine benannte Pipe oder ein Ordner wird beim
Speichern oder Exportieren nie überschrieben: Eine Meldung nennt den
Grund.</p>

<div class="note">Beim ersten Start erhalten Sie eine <strong>14-tägige
Pro-Testversion</strong> mit allen freigeschalteten Pro-Funktionen (SOAP
und Prioritäts-Support gehören zu Enterprise). Nach
Ablauf arbeitet BridgeLab mit dem Community-Funktionsumfang weiter -
Ihre Nachrichten gehen nie verloren.</div>

<p>Die Karten <strong>BridgeLab entdecken</strong> auf dem Startbildschirm
öffnen direkt die Funktionen, die BridgeLab auszeichnen — Testnachrichten-
Generator, PHI-Anonymisierung, MLLP-Listener und XSD-Export — mit
PRO-Badges für die lizenzpflichtigen.</p>
`,
};

export const editorSection: ManualSection = {
	id: 'editor',
	heading: 'Editor',
	body: `
<p>Der Editorbereich ist eine <strong>Monaco</strong>-Instanz mit einer
HL7-spezifischen Grammatik. Segmentcodes werden violett eingefärbt,
Feldtrenner grau, und ED-/Base64-Payloads und andere lange Werte
werden gefaltet angezeigt, damit der Editor auch bei großen Nachrichten
schnell bleibt (siehe unten).</p>

<h3>Autovervollständigung und Hover</h3>
<p>Tippen Sie <code>P</code> am Anfang einer neuen Zeile - Monaco
schlägt <code>PID</code>, <code>PV1</code>, <code>PV2</code> usw. vor.
Sobald ein Segment eingegeben ist, schlägt die
Pipe-Autovervollständigung Feldwerte vor (Geschlechtscodes, ACK-Codes,
Patientenklasse...). Beim Überfahren eines Feldes mit der Maus
erscheinen sein Name, sein Datentyp und das Pflichtkennzeichen aus dem
HL7-Standard.</p>

<h3>Gefaltete lange Felder</h3>
<p>Felder, die länger als die Faltschwelle sind (Standard 100 Zeichen,
unter <strong>Einstellungen → Analysator</strong>), werden <em>gefaltet</em>
angezeigt: ein Base64-Anhang in OBX-5, eine lange Notiz oder ein
JSON-<code>data</code>-String erscheint als kompakter Chip wie
<code>⟨Base64 · 5.1 KB⟩</code>, während Trennzeichen und die übrigen
Komponenten sichtbar bleiben. Falten ist nur eine Ansicht: Die Nachricht
ist immer vollständig, und Speichern, Sitzung, Validierung, Baum und
Kopieren verwenden den ganzen Text.</p>
<ul>
	<li><strong>Aufklappen:</strong> auf den Chip klicken, oder den Cursor
		daneben setzen und <kbd>Alt</kbd>+<kbd>Eingabe</kbd> drücken. Beim
		Überfahren erscheinen die ersten Zeichen.</li>
	<li><strong>Wieder falten:</strong> Rechtsklick → <em>Dieses Feld
		falten</em> auf einem langen Wert, oder <em>Alle langen Felder
		falten</em>.</li>
	<li><strong>Alles auf einmal:</strong> das Abzeichen <em>N gefaltet</em>
		in der Statusleiste klappt alles auf; das Kontextmenü hat beide
		Befehle.</li>
	<li>Ein Chip bewegt sich als Einheit: Pfeiltasten überspringen ihn,
		Rücktaste/Entf markieren ihn zuerst, er wird also nie halb
		gelöscht. Beim Kopieren einer Auswahl wird der volle Inhalt
		kopiert.</li>
	<li><strong>Suchen und Ersetzen</strong> (<kbd>Ctrl</kbd>+<kbd>F</kbd>,
		<kbd>Ctrl</kbd>+<kbd>H</kbd>) arbeiten auf dem vollständigen Text:
		Ein gefaltetes Feld mit einem Treffer wird aufgeklappt, sodass der
		Treffer wie jeder andere gezählt, angezeigt und ersetzt wird.</li>
</ul>

<h3>Editor-Einstellungen</h3>
<p><strong>Bearbeiten → Einstellungen → Editor</strong> (Ctrl+,) ändert
Aussehen und Verhalten des Editors: Schrift und Größe, Tabulatorbreite,
Zeilenumbruch, sichtbare Leerzeichen, Minimap, Zeilennummern, weiches
Scrollen, Klammerfarben, Hervorhebung weiterer Vorkommen des Wortes unter dem
Cursor, anklickbare Links, fixierte Kopfzeile beim Scrollen (Sticky Scroll)
und die Quelle der Wortvorschläge (diese Nachricht, alle offenen Nachrichten
oder keine; Vorschläge für HL7-Felder und -Werte funktionieren in jedem
Modus). Änderungen gelten sofort. Jeder Tab behält beim Wechseln seinen
eigenen Rückgängig- und Wiederholen-Verlauf (Ctrl+Z, Ctrl+Y).
Sind anklickbare Links eingeschaltet, öffnet <kbd>Ctrl</kbd>+Klick auf eine
http-, https- oder mailto-Adresse, oder <em>Follow link</em> in ihrem
Hover, die Adresse im Browser oder E-Mail-Programm; jede andere Art von
Link bewirkt nichts, ebenso ein mailto-Link, der mehr als Empfänger, Betreff
und Text verlangt (etwa eine Datei als Anhang). Links an anderen Stellen der App, im Dialog Über
BridgeLab oder in diesem Handbuch, öffnen sich genauso, mit einem Klick
oder einem Mittelklick.</p>

<h3>Kontextmenü (rechte Maustaste)</h3>
${mockupContextMenu}
<p>Das Menü gruppiert die Aktionen in drei Abschnitte:</p>
<ul>
	<li><strong>Navigation:</strong> Segment im Baum anzeigen
		(<kbd>Alt</kbd>+<kbd>T</kbd>; macOS <kbd>⌘⌥T</kbd>) - öffnet den Baum und hebt exakt
		das Feld unter dem Cursor hervor; Aufklappen / Falten für
		lange Werte.</li>
	<li><strong>Zwischenablage:</strong> Segment kopieren
		(<kbd>Alt</kbd>+<kbd>C</kbd>; macOS <kbd>⌘⌥C</kbd>), Vollständige Nachricht kopieren
		(mit erweiterten Feldern), Gekürzte Nachricht kopieren
		(lange Felder gekürzt, damit sie in eine E-Mail passt; Patientendaten
		werden unverändert kopiert: vorher anonymisieren).</li>
</ul>
<p>Der Editor, die Tab-Leiste und der Baum haben eigene Menüs. Anderswo
bewirkt ein Rechtsklick nichts: Das Menü des Browsers öffnet sich nie,
auch nicht in Textfeldern; dort sind Ausschneiden, Kopieren und Einfügen
<kbd>Ctrl</kbd>+<kbd>X</kbd>, <kbd>Ctrl</kbd>+<kbd>C</kbd> und
<kbd>Ctrl</kbd>+<kbd>V</kbd>.</p>

<div class="note">Die nativen Monaco-Tastenkombinationen
(<kbd>Ctrl</kbd>+<kbd>F</kbd> Suchen, <kbd>Ctrl</kbd>+<kbd>H</kbd>
Ersetzen, <kbd>Ctrl</kbd>+<kbd>Z</kbd> Rückgängig,
<kbd>Ctrl</kbd>+<kbd>D</kbd> Multi-Cursor) funktionieren im Editor
alle wie gewohnt.</div>
`,
};

export const treeSection: ManualSection = {
	id: 'tree-view',
	heading: 'Baumansicht &amp; Feld-Inspektor',
	body: `
<p>Der Baum links spiegelt die Hierarchie der HL7-Nachricht wider:
<strong>Segmente</strong> → <strong>Felder</strong> →
<strong>Komponenten</strong>; ein wiederholtes Feld listet jede
Wiederholung (<code>PID-3(1)</code>, <code>PID-3(2)</code>) mit ihren
Komponenten. Ein- und ausblenden mit
<kbd>Ctrl</kbd>+<kbd>B</kbd> oder über
<strong>Ansicht → Nachrichtenstruktur</strong>.</p>

<h3>Zwischen Baum und Editor navigieren</h3>
<ul>
	<li><strong>Editor → Baum:</strong> Klicken Sie mit der rechten
		Maustaste auf ein Feld in Monaco und wählen Sie <em>Segment im
		Baum anzeigen</em>. Der Baum klappt das Segment auf, wählt exakt
		das Feld aus (bis auf Komponentenebene) und scrollt es in den
		sichtbaren Bereich.</li>
	<li><strong>Baum → Editor:</strong> Klicken Sie mit der rechten
		Maustaste auf einen Baumknoten und wählen Sie <em>Im Editor
		anzeigen</em>. Monaco springt zur Zeile, setzt den Cursor in die
		richtige Spalte und markiert den Feldbereich.</li>
</ul>

<p>Leerzeilen zwischen Segmenten verfälschen die Sprünge nicht. Im Baum
bewegen <kbd>↑</kbd>/<kbd>↓</kbd> die Auswahl, <kbd>→</kbd> klappt einen
Knoten auf und <kbd>←</kbd> klappt ihn zu oder springt zum
übergeordneten Knoten; <kbd>Pos1</kbd>/<kbd>Ende</kbd> und
<kbd>Bild↑</kbd>/<kbd>Bild↓</kbd> springen. Beim Bearbeiten behält der
Baum, was Sie aufgeklappt und ausgewählt haben, und der Feld-Inspektor
zeigt den aktuellen Wert.</p>

<h3>Feld-Inspektor-Panel</h3>
<p>Klicken Sie auf das <strong>ⓘ</strong>-Symbol in der Kopfzeile des
Baum-Panels (oder <strong>Ansicht → Feld-Inspektor</strong>), um die
aus dem Schema abgeleiteten Metadaten des aktuell ausgewählten Knotens
anzuzeigen:</p>
<ul>
	<li>HL7-Position (z. B. <code>PID-5</code>) und kanonischer Name
		(Patient Name)</li>
	<li>Datentyp (XPN, CX, ST, ...), maximale Länge,
		Pflicht-/Wiederholungskennzeichen, Beschreibung</li>
	<li>Aktueller Wert und Länge; für lange Felder, die der Editor
		gefaltet zeigt, eine Schaltfläche <em>Vollständigen Wert
		anzeigen</em> (die rote Schaltfläche <code>{...}</code> in der
		Zeile des Felds im Baum tut dasselbe), ebenso für ein langes
		Segment, dessen Zeile nur die ersten 80 Zeichen zeigt; die
		angezeigte Länge ist die des ganzen Werts</li>
</ul>
<p>Der vollständige Wert öffnet sich in einem eigenen Fenster. Ein sehr
großer Wert (etwa ein eingebettetes PDF) zeigt seine ersten 65.536 Zeichen
und seine Gesamtlänge; <em>In Zwischenablage kopieren</em> kopiert
trotzdem den ganzen Wert.</p>
<p>Unbekannte Segmente (Z-Segmente oder benutzerdefinierte Codes
außerhalb des Standards) zeigen <em>Nicht im HL7-Standard</em>, bleiben
aber uneingeschränkt bearbeitbar.</p>

<h3>Im Baum suchen</h3>
<p>Das Suchfeld oben im Baum findet Treffer nach
<strong>Segmenttyp</strong> (<code>PID</code>),
<strong>Schema-Feldname</strong> (<code>Patient Name</code>) und
<strong>Feldwert</strong> — einschließlich Feldern in Segmenten, die
Sie noch nicht aufgeklappt haben. Mit
<kbd>Enter</kbd>/<kbd>Shift</kbd>+<kbd>Enter</kbd> springen Sie durch
die Treffer, <kbd>Esc</kbd> leert die Suche, und
<kbd>Ctrl</kbd>+<kbd>F</kbd> springt zum Suchfeld, solange der Baum den
Fokus hat. Ein Klick auf einen Treffer klappt das Segment auf, wählt
das Feld aus und scrollt es in den sichtbaren Bereich.</p>
<p class="note">Die Baumsuche arbeitet auf HL7-v2-Nachrichten. Für
FHIR-Ressourcen verwenden Sie den eigenen Filter des
Bundle-Visualisierers oder das <kbd>Ctrl</kbd>+<kbd>F</kbd> des
Editors.</p>

<h3>Segmentraster</h3>
<p>Eine Befundnachricht kann Dutzende OBX enthalten; der Baum zeigt sie
einzeln. <strong>Ansicht → Segmentraster</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd>) oder <em>Alle OBX als
Tabelle anzeigen</em> im Kontextmenü eines Segments öffnet unten ein
Panel, das alle Vorkommen eines Segmenttyps als Tabelle zeigt: eine
Zeile pro Vorkommen, eine Spalte für jedes Feld, das in mindestens einem
Vorkommen einen Wert hat, mit Position und Feldname in der HL7-Version
der Nachricht. Kodierte Werte zeigen ihre Bedeutung unter dem Code, wie
im Baum; lange Werte werden mit Auslassungspunkten gekürzt. Wählen Sie
ein anderes Segment aus der Liste (jedes mit seiner Anzahl), tippen Sie
in <em>Zeilen filtern</em>, um nur Zeilen mit einem Text zu behalten, und
klicken Sie auf eine Zelle, um das Feld im Editor zu markieren. Das
Raster ist schreibgeschützt und folgt der Nachricht beim Bearbeiten.</p>

<h3>Eine Nachricht in Worten lesen</h3>
<p><strong>Ansicht → Interpretation</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>) öffnet unten ein Panel,
das die HL7-v2-Nachricht als Sätze liest, ein Block pro Segment:
<em>Patient DOE, JOHN Q, Male, geboren am 1980-01-01, Kennungen 123456
(Medical record number).</em> — <em>Glucose (GLU): 98 mg/dL, Above high
normal, Status Final results.</em> Namen, Daten, Orte, Kennungen und
kodierte Werte werden lesbar geschrieben, Codes mit ihrer Bedeutung aus
den Wertetabellen. MSH, EVN, PID, NK1, PV1, ORC, OBR, OBX, AL1, DG1 und
NTE haben eine eigene Formulierung; jedes andere Segment, auch
Z-Segmente, wird Feld für Feld mit den Feldnamen der HL7-Version der
Nachricht gelesen. Jeder Wert ist ein Link: Ein Klick markiert das Feld
(oder die Wiederholung) im Editor, ein Klick auf das Segmentkürzel führt
zum Segment. Die Sätze folgen der Sprache der Oberfläche und der
Nachricht beim Bearbeiten; die Bedeutungen stammen aus den HL7-Tabellen
und bleiben englisch. Lange Werte (ein eingebettetes PDF in OBX-5) werden
gekürzt; der Editor behält sie vollständig.</p>

<h3>Die Nachrichtenliste</h3>
<p>Logs von Kommunikationsservern, FHS/BHS-Batch-Dateien, Exporte und
MLLP-Mitschnitte enthalten viele Nachrichten in einem Text.
<strong>Ansicht → Nachrichten</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>) öffnet unten ein Panel
mit einer Zeile pro Nachricht: Nummer, Zeile, Datum und Uhrzeit (MSH-7
lesbar, im Tooltip wie geschrieben), Typ (MSH-9), Kontroll-ID (MSH-10),
Absender (MSH-3 / MSH-4), Patienten-ID (PID-3) und Patient (PID-5,
<em>NACHNAME, Vorname</em>), die Logzeile der Nachricht, wenn die Datei
solche hat, und ein ⚠ für einen Header, der nicht gelesen werden kann,
oder für eine Nachricht, deren MSH-18 einen anderen Zeichensatz angibt
als den, mit dem die Datei gelesen wurde. Batch-Hüllen (FHS, BHS, BTS,
FTS, mit Datum, Batch-ID oder angegebener Nachrichtenzahl) und der Text
zwischen den Nachrichten (<em>⋯ 3 Textzeilen</em>) haben eigene Zeilen an
ihrer Stelle in der Datei. Gezeichnet werden nur die sichtbaren Zeilen:
Eine Liste von Zehntausenden Nachrichten scrollt wie eine kurze.</p>
<p>Das Panel öffnet sich von selbst, wenn Sie eine Datei mit mindestens
zwei Nachrichten öffnen; unter <strong>Einstellungen →
Analysator</strong> lässt sich das abschalten. Einfügen, Bearbeiten und
das Wiederherstellen der Sitzung öffnen es nie: Die Statusleiste zeigt
dann <em>3 Nachrichten</em> oder, wenn der Cursor in einer Nachricht
steht, <em>Nachricht 2 von 3</em>; ein Klick darauf öffnet oder schließt
das Panel.</p>
<ul>
	<li><strong>Zu einer Nachricht springen:</strong> Ein Klick markiert
		ihre MSH-Zeile im Editor, in der Mitte der Ansicht, und ihr MSH im
		Baum. <kbd>↑</kbd>/<kbd>↓</kbd>, <kbd>Pos1</kbd>/<kbd>Ende</kbd> und
		<kbd>Bild↑</kbd>/<kbd>Bild↓</kbd> bewegen die Auswahl, der Editor
		folgt, sobald Sie innehalten; <kbd>Enter</kbd> springt zur
		Nachricht und gibt die Tastatur an den Editor. Bewegen Sie den
		Cursor im Editor, wird seine Nachricht in der Liste markiert. <strong>Ansicht → Nächste
		Nachricht</strong> (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Bild↓</kbd>)
		und <strong>Vorherige Nachricht</strong>
		(<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Bild↑</kbd>) springen zur
		Nachricht nach oder vor der am Cursor, ob das Panel offen ist oder
		nicht.</li>
	<li><strong>Eine Nachricht für sich:</strong> Doppelklick,
		<kbd>Alt</kbd>+<kbd>Enter</kbd> oder <em>In neuem Tab öffnen</em> im
		Kontextmenü der Zeile öffnet die Nachricht in einem eigenen Tab,
		benannt nach Datei und Nachricht (<code>log.hl7 · #12
		ORU^R01</code>), in dem jedes Werkzeug mit ihr arbeitet wie mit jeder
		Nachricht. Der Tab behält den Zeichensatz der Datei, sodass
		Speichern unter in diesem Zeichensatz schreibt; Änderungen dort
		gehen nicht in die Datei zurück. <em>Nachricht kopieren</em> legt
		die Nachricht in die Zwischenablage.</li>
	<li><strong>Suchen:</strong> Tippen Sie in <em>Nachrichten
		durchsuchen</em>, um nur die Nachrichten zu behalten, die einen Text
		enthalten, in der Nachricht oder ihrer Logzeile, ohne Rücksicht auf
		Groß- und Kleinschreibung. Während der Suche sind Hüllen und
		Textzeilen ausgeblendet. <kbd>Ctrl</kbd>+<kbd>F</kbd> im Panel führt
		in das Suchfeld; <kbd>Esc</kbd> leert es und führt bei leerem Feld
		zurück in den Editor.</li>
	<li><strong>Nach Feldern filtern:</strong> <em>+ Bedingung</em> fügt
		eine Bedingung hinzu: ein Feld, einen Vergleich und einen Wert, etwa
		<code>PID-8 = F</code> (siehe <em>Bedingungen</em> unten). Wählen Sie,
		ob eine Nachricht <em>Alle Bedingungen</em> oder <em>Mindestens eine
		Bedingung</em> erfüllen muss; <em>Aa</em> lässt in dieser Bedingung die
		Groß- und Kleinschreibung zählen. Eine Bedingung ohne Wert wartet; ein
		falsch geschriebenes Feld wird angezeigt. Ein Rechtsklick auf eine
		Zelle und <em>Nach diesem Wert filtern</em> fügen eine Bedingung auf
		ihr Feld hinzu: auf einer Patienten-ID alle Nachrichten dieses
		Patienten. Der Filter steht ausgeschrieben unter den Bedingungen, etwa
		<code>PID-8 = F and MSH-9 ^= ORU</code>; <em>Filter kopieren</em>
		kopiert ihn.</li>
	<li><strong>Spalten:</strong> Das Menü <em>Spalten</em> blendet Spalten
		aus und ein (auch Empfänger, Version und Segmentzahl), verschiebt sie
		und fügt eine Spalte für ein beliebiges Feld hinzu (<code>OBR-4</code>,
		<code>PV1-19</code>); ihr Kopf nennt das Feld so, wie die HL7-Version
		der ersten Nachricht es benennt. <em>+2</em> nach einem Wert heißt,
		dass die Nachricht zwei weitere Werte dieses Felds enthält (weitere
		Wiederholungen oder Segmente). Ziehen Sie den Rand eines Spaltenkopfs,
		um eine Spalte breiter oder schmaler zu machen. Spalten, Reihenfolge
		und Breiten bleiben für jede Datei und nach einem Neustart erhalten;
		Suche, Bedingungen und Sortierung gehören zum jeweiligen Tab.</li>
	<li><strong>Sortieren:</strong> Klicken Sie auf einen Spaltenkopf, um
		nach dieser Spalte zu sortieren, erneut, um die Reihenfolge
		umzukehren; ein Klick auf <em>#</em> stellt die Reihenfolge der Datei
		wieder her. Zeilen mit gleichem Wert behalten ihre Reihenfolge in der
		Datei, leere Werte stehen am Ende. MSH-7 und Datumsfelder werden als
		Datum sortiert, Zahlen als Zahlen. Solange die Zeilen gefiltert oder
		anders als in der Datei geordnet sind, sind Hüllen und Textzeilen
		ausgeblendet.</li>
	<li><strong>Speichern und exportieren:</strong> Das Menü
		<em>Exportieren</em> über den Zeilen und das Kontextmenü einer Zeile
		bieten zwei Dinge. <em>Angezeigte Nachrichten in neuer Datei
		speichern</em> schreibt die Nachrichten, die die Liste zeigt, in der
		angezeigten Reihenfolge, jede so, wie sie im Text steht, von ihrem MSH
		bis zum letzten Segment, abgeschlossen mit dem Zeilenende der
		Nachrichten (CR, CR LF oder LF). Log-Zeilen und -Präfixe, der Text
		zwischen den Nachrichten und Batch-Hüllen bleiben draußen: Ein BTS
		würde Nachrichten zählen, die die neue Datei nicht enthält. Ohne Suche
		und Bedingung werden alle Nachrichten gespeichert: Aus einem Log wird
		eine Datei nur mit Nachrichten. Eine Nachricht mit unlesbarem Header
		wird so gespeichert, wie sie geschrieben ist, denn die Liste zählt sie
		zu den Nachrichten; eine Bedingung auf ein Feld liest ihre Felder als
		leer, <code>MSH-10 != ""</code> lässt sie also weg. Die Datei wird in
		dem Zeichensatz geschrieben, in dem der Tab gespeichert würde, und Sie
		können sie danach öffnen. <em>Liste als CSV exportieren</em> schreibt
		die angezeigten Zeilen mit den angezeigten Spalten in deren
		Reihenfolge, mit den Spaltenköpfen des Panels (eine Feldspalte mit
		Pfad und Namen). Jede Zelle enthält den ganzen Wert, nicht gekürzt wie
		im Panel: eine Feldspalte den ersten Wert, MSH-7 wie geschrieben, ⚠ den
		Grund der Markierung. In der Reihenfolge der Datei stehen auch Hüllen-
		und Textzeilen darin, wie geschrieben. Nach den Zeilen folgen, nach
		einer leeren, die Suche und der Filter (<code>Filter, PID-8 = F and
		MSH-9 ^= ORU</code>). Die Datei ist UTF-8 mit der Markierung, die
		Tabellenkalkulationen für Umlaute brauchen, und ein Wert, den eine
		Tabellenkalkulation für eine Formel halten würde (beginnend mit
		<code>=</code>, <code>+</code>, <code>-</code> oder <code>@</code>),
		erhält einen Apostroph davor. Hat sich der Text geändert, seit die
		Liste erstellt wurde, wird er zuerst analysiert: Geschrieben wird der
		Text, wie er jetzt ist. Solange keine Zeile angezeigt wird, sind beide
		nicht verfügbar.</li>
	<li><strong>Nach einer Änderung</strong> meldet die Liste, dass <em>der
		Text geändert wurde, nachdem die Liste erstellt wurde</em>, bis der
		Text neu analysiert ist; die Auto-Analyse erledigt das von selbst.
		Ist sie ausgeschaltet, drücken Sie <em>Aktualisieren</em> oder
		<kbd>F6</kbd>.</li>
</ul>
<p><strong>Bedingungen.</strong> Ein Feld wird wie im Baum geschrieben:
<code>PID-8</code>, <code>PID-3(2)</code> für die zweite Wiederholung,
<code>MSH-9.1</code> für eine Komponente, <code>PID-5.1.1</code> für eine
Subkomponente (groß oder klein). So liest jeder Vergleich einen Wert:</p>
<ul>
	<li><em>ist gleich</em> (<code>=</code>) vergleicht den ganzen Wert:
		<code>MSH-9 = ORU^R01</code> findet keine Nachricht, deren MSH-9
		<code>ORU^R01^ORU_R01</code> ist. Verwenden Sie <code>MSH-9 ^=
		ORU^R01</code> (<em>beginnt mit</em>) oder <code>MSH-9.1 =
		ORU</code>.</li>
	<li><em>enthält</em> (<code>~</code>), <em>beginnt mit</em>
		(<code>^=</code>), <em>ist einer von</em> (<code>in</code>, Werte durch
		Kommas getrennt: <code>MSH-9.1 in ADT,ORU</code>), <em>ist leer</em>
		(<code>= ""</code>).</li>
	<li><em>ist ungleich</em>, <em>enthält nicht</em> und <em>ist nicht
		leer</em> sind das Gegenteil der positiven Vergleiche:
		<code>PID-8 != F</code> behält jede Nachricht, in der kein PID-8
		<code>F</code> ist, auch Nachrichten ohne PID.</li>
	<li>Eine Bedingung gilt, wenn irgendein Segment dieses Typs und
		irgendeine Wiederholung passt (außer eine Wiederholung ist angegeben);
		ein fehlendes Feld ist leer. Werte werden so verglichen, wie sie sich
		lesen, mit aufgelösten Escapes (<code>O\\T\\BRIEN</code> enthält
		<code>&amp;</code>), ohne Rücksicht auf Groß- und Kleinschreibung,
		solange <em>Aa</em> aus ist. Schreiben Sie <code>^</code>,
		<code>~</code> und <code>&amp;</code> zwischen Komponenten,
		Wiederholungen und Subkomponenten: In einer Nachricht, die andere
		Trennzeichen deklariert, stehen sie für deren eigene.</li>
	<li><code>&gt;</code>, <code>&gt;=</code>, <code>&lt;</code> und
		<code>&lt;=</code> (<em>nach</em>, <em>ab</em>, <em>vor</em>,
		<em>bis</em>) vergleichen nach dem Datentyp des Felds in der Version
		der Nachricht. Ein Datum oder eine Uhrzeit wird auf die Länge des
		gesuchten Werts gekürzt, sodass <code>MSH-7 &lt;= 20260302</code> den
		ganzen 2. März umfasst; <code>2026-03-02</code> und
		<code>2026-03-02T10:15</code> werden als HL7-Datum gelesen,
		Zeitzonen ignoriert. Eine Zahl wird als Zahl verglichen, ungekürzt:
		<code>OBX-5 &lt; 20</code> umfasst <code>100</code> nicht. Jeder
		andere Wert wird als Zahl verglichen, wenn beide Zahlen sind, sonst
		als Text. Ein leerer oder fehlender Wert liegt in keinem Bereich.</li>
</ul>
<p>Im ausgeschriebenen Filter sagt <code>[Aa]</code> nach dem Feld, dass die
Groß- und Kleinschreibung zählt (<code>PID-5.1 [Aa] = ROSSI</code>); ein
Wert mit Leerzeichen am Anfang oder Ende steht in Anführungszeichen.</p>
<p><strong>Eine Nachricht nach der anderen.</strong> Das Log einer
Schnittstellen-Engine, dessen erste Zeile kein Header ist (MSH, FHS oder
BHS), und jeder Text mit mehreren Nachrichten über 16 MB wird nicht als
Ganzes analysiert: Die Analyse bliebe an der ersten Zeile hängen oder
brächte die App auf mehrere GB Arbeitsspeicher. Baum, Feld-Inspektor,
Segmentraster, Interpretation, Validierung (<kbd>F6</kbd>), Statusleiste,
das Kommunikations-Panel und die Werkzeuge, die mit der Nachricht arbeiten
(Vollständige Nachricht kopieren, Gekürzte Nachricht kopieren, Als JSON und
CSV exportieren, Anonymisieren), nehmen die <em>aktuelle Nachricht</em>:
die, in der der Cursor steht, oder die in der Liste gewählte. Ein Balken am
Rand des Editors markiert ihre Zeilen, die Statusleiste zeigt
<em>Nachricht 2 von 3</em>, ihre Nummer ist in der Liste hervorgehoben, und
die Dialoge der Werkzeuge nennen sie. Wechselt der Cursor in eine andere
Nachricht, folgen sie nach einer kurzen Pause; auf einer Zeile zwischen
zwei Nachrichten bleibt die aktuelle Nachricht. Speichern, Speichern unter,
Suchen und Ersetzen sowie Vergleichen arbeiten mit dem ganzen Text. Eine
solche Datei öffnet sich ohne den Hinweis, dass sie nicht analysiert ist;
eine Nachricht, deren Header nicht lesbar ist, hat keinen Baum, und ihre
Zeile nennt den Grund. Über 16 MB wartet die automatische Analyse
mindestens zwei Sekunden nach dem letzten Tastendruck, da jede Analyse den
ganzen Text neu liest.</p>
<p>Wo eine Nachricht beginnt und endet:</p>
<ul>
	<li>Eine Zeile, die nach MLLP-Rahmenbytes und Leerzeichen mit
		<code>MSH</code> beginnt, beginnt eine Nachricht; ebenso
		<code>MSH|^~\\&amp;|…</code> nach einem Log-Zeitstempel in derselben
		Zeile, wie in <code>2026-03-02 10:15:04,010 INFO Received:
		MSH|^~\\&amp;|…</code>. Der Text davor ist die Logzeile der
		Nachricht, ebenso die Zeile direkt vor einer Nachricht, die keine
		hat. <code>MSH|</code> in einem Feld beginnt nichts, ein
		kleingeschriebenes <code>msh|</code> ebenso wenig.</li>
	<li>Eine Nachricht reicht bis zu ihrem letzten Segment: Zeilen
		dazwischen, die keine Segmente sind, bleiben in ihr (die Validierung
		meldet sie), Zeilen danach sind Text zwischen den Nachrichten.</li>
	<li>Jede Nachricht wird mit den Trennzeichen gelesen, die ihr eigenes
		MSH deklariert. Die Datei wird mit einem einzigen Zeichensatz
		gelesen: Eine Nachricht, deren MSH-18 einen anderen angibt, wird
		markiert, nicht neu gelesen.</li>
</ul>
<p class="note">Nicht erkannt werden: als Text geschriebene Segmentenden
(<code>&lt;CR&gt;</code>, <code>\\r</code>), Nachrichten in JSON- oder
XML-Exporten, eingerückte Segmente, vom Logger umbrochene Logzeilen,
binäre Mitschnittdateien (speichern Sie den TCP-Stream zuerst als
Rohdaten) und eine direkt vor <code>MSH</code> geschriebene
Nachrichtenlänge (die zehn Ziffern mancher Cloverleaf-Konfigurationen).
Wird eine Datei nicht richtig aufgeteilt, schreiben Sie jede Nachricht
auf eigene Zeilen, die mit <code>MSH</code> beginnen. Ein Text mit mehreren
Nachrichten, der mit einem Header beginnt und nicht größer als 16 MB ist,
wird von Baum und Validierung weiterhin als eine Nachricht gelesen: Jedes
MSH nach dem ersten wird als STRUCT-004 gemeldet. Öffnen Sie eine Nachricht
aus der Liste in einem neuen Tab, um sie einzeln analysiert zu sehen.</p>

<h3>Zwei Nachrichten vergleichen</h3>
<p><strong>Werkzeuge → Nachrichten vergleichen…</strong> öffnet einen
Seite-an-Seite-Diff zweier beliebiger geöffneter Tabs mit
HL7-Syntaxhervorhebung. Wählen Sie links/rechts über die Dropdowns,
tauschen Sie die Seiten mit der ⇆-Schaltfläche und schließen Sie mit
<kbd>Esc</kbd>. Es müssen mindestens zwei Tabs geöffnet sein.</p>

<h3>Codierte Felder: was ein Code bedeutet</h3>
<p>BridgeLab bringt die HL7-Wertetabellen mit — 394 Tabellen, rund
5.000 Codes — und weiß je Version, aus welcher Tabelle jedes codierte
Feld und jede codierte Komponente ihre Werte bezieht. Ein codierter
Wert wird überall erklärt, wo Sie ihm begegnen: der Baum zeigt die
Bedeutung neben dem Wert (<code>M — Male</code>,
<code>ADT — ADT message</code>, <code>F — Final results</code>), der
Hover über dem Feld im Editor nennt sie ebenfalls, und die
Autovervollständigung in einem codierten Feld bietet alle Werte seiner
Tabelle an. Komponenten sind eingeschlossen: MSH-9.2 wird aus der
Ereignistabelle erklärt, PID-3.5 aus der Tabelle der
Identifikatortypen.</p>
<p>Der Feld-Inspektor listet die ganze Tabelle des ausgewählten Feldes
oder der Komponente auf und hebt den aktuellen Wert hervor. Ob ein Wert
außerhalb der Tabelle ein Problem ist, hängt vom Datentyp ab, und der
Inspektor sagt, welcher Fall vorliegt: ein <code>ID</code>-Feld bezieht
seine Werte aus einer von HL7 definierten Tabelle (<em>Zulässige
Werte</em>), ein nicht gelisteter Wert ist nicht standardkonform — eine
Warnung erscheint; ein <code>IS</code>-Feld aus einer benutzerdefinierten
Tabelle (<em>Vorgeschlagene Werte</em>), in der jede Einrichtung eigene
Codes ergänzt und das Fehlen nichts bedeutet. Manche benutzerdefinierten
Tabellen haben gar keine Standardwerte (IN1-2 Insurance Plan ID); diese
Felder zeigen keine Liste.</p>
<p class="note">Welche Tabelle ein Feld verwendet, folgt der deklarierten
HL7-Version; der Tabelleninhalt ist ein einziger Satz für alle
Versionen, so wie die Quelle ihn liefert. Ein in einer späteren Version
ergänzter Code wird daher auch für eine frühere akzeptiert.</p>

<h3>Schemabewusster Baum</h3>
<p><strong>Ansicht → Standardfelder anzeigen</strong> fügt
Platzhalterzeilen für jedes vom HL7-Standard definierte Feld ein, das
in der Nachricht <em>fehlt</em>. Platzhalter erscheinen abgedunkelt und
kursiv - so sehen Sie leicht, welche Felder Sie hinzufügen
<em>könnten</em>; im Editor lassen sie sich jedoch nicht ansteuern (sie
haben noch keine physische Position).</p>

<h3>Panels in der Größe anpassen</h3>
<p>Ziehen Sie den vertikalen Teiler zwischen Baum und Editor, um die
Breite zu ändern; ziehen Sie den horizontalen Teiler über dem
Feld-Inspektor, um dessen Höhe anzupassen. Beide Größen bleiben über
Neustarts hinweg erhalten.</p>

<h3>Vollständige Standardstruktur</h3>
<p>Mit aktiviertem <strong>Ansicht → Standardfelder anzeigen</strong> zeigt
der Baum auch die Segmente, die der Standard für den Nachrichtentyp
definiert, die aber in der Nachricht fehlen — ausgegraute Zeilen an ihrer
Standardposition, annotiert mit Gruppe, Kardinalität und Auswahlstatus. Beim
Aufklappen erscheint die vollständige Feldliste bis hinunter zu den
Komponenten zusammengesetzter Typen (z. B. OBX-16 → XCN-Komponenten).
<strong>Rechtsklick auf ein ausgegrautes Segment → Segment einfügen</strong>
fügt dessen Grundgerüst an der Standardposition in die Nachricht ein, mit
Trennzeichen bis zum letzten Pflichtfeld. Das Grundgerüst verwendet die
Trennzeichen der Nachricht, und <kbd>Ctrl</kbd>+<kbd>Z</kbd> entfernt es
wieder.</p>
`,
};
