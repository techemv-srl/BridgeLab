import type { ManualSection } from '../helpContent';
import { mockupAppShellIt as mockupAppShell, mockupContextMenuIt as mockupContextMenu } from './mockups';

export const itPart1: ManualSection[] = [
{
	id: 'getting-started',
	heading: 'Primi passi',
	body: `
<p>BridgeLab è un editor moderno di messaggi HL7 v2.x e FHIR, pensato
per chi lavora nell'integrazione sanitaria. Il backend è scritto in Rust
per un parsing veloce (un messaggio di 10 MB con un allegato base64 si apre in circa 2 secondi); il frontend usa
Svelte 5 e l'editor Monaco.</p>

<p>La finestra principale è divisa in quattro aree:</p>
${mockupAppShell}

<ol>
	<li><strong>Barra dei menu e banner Trial</strong> in alto -
		File, Modifica, Visualizza, Strumenti, Aiuto, più un banner
		giallo/rosso che ricorda lo stato del trial Pro.</li>
	<li><strong>Pannello tree</strong> a sinistra - la struttura del
		messaggio con frecce espandi/comprimi e l'Ispettore Campo in
		basso con le info dello schema HL7 del nodo selezionato.</li>
	<li><strong>Editor e tab</strong> al centro - Monaco con
		evidenziazione HL7 e multi-tab.</li>
	<li><strong>Status bar</strong> in basso - tipo messaggio,
		versione, numero segmenti, posizione del cursore.</li>
</ol>

<h3>Aprire un messaggio</h3>
<ul>
	<li><strong>File → Apri File</strong> (<kbd>Ctrl</kbd>+<kbd>O</kbd>) -
		selettore nativo per <code>.hl7</code>, <code>.txt</code>,
		<code>.msg</code>, <code>.json</code>, <code>.xml</code>.</li>
	<li><strong>Trascina e rilascia</strong> - trascina un file nell'area
		dell'editor.</li>
	<li><strong>Incolla</strong> - clicca nell'editor e incolla
		(<kbd>Ctrl</kbd>+<kbd>V</kbd>). L'analisi automatica parte 500 ms
		dopo l'ultima digitazione (ritardo, o disattivazione, in
		<strong>Impostazioni → Parser</strong>).</li>
	<li><strong>Cosa si apre:</strong> righe vuote, spazi, un BOM o la
		cornice MLLP prima di <code>MSH</code>, i file UTF-16 (il "Unicode"
		di Blocco note) e i file batch FHS/BHS vengono letti così come sono.
		Un file che BridgeLab non riesce ad analizzare si apre comunque,
		come testo da correggere, con una nota che spiega perché. Un file con
		due o più messaggi si apre con l'elenco dei messaggi (vedi
		<em>L'elenco dei messaggi</em>). Il log di un motore di integrazione la cui prima riga non è un'intestazione si apre sul primo messaggio.</li>
	<li><strong>Dimensioni:</strong> un file fino a 16 MB si apre
		subito. Tra 16 e 64 MB BridgeLab chiede prima: l'app occupa molta
		più memoria del file (un file di molti messaggi brevi può portarla a
		diversi GB). Un file oltre 64 MB, o un dispositivo
		o una named pipe, non si apre, e un messaggio spiega perché. Una
		scheda dell'ultima sessione il cui file nel frattempo ha superato un
		limite torna vuota, con il motivo, invece di essere letta a ogni
		avvio. Il testo incollato segue gli stessi limiti: oltre 16 MB
		BridgeLab chiede prima, oltre 64 MB non lo incolla. Un testo con più messaggi oltre i 16 MB si legge un messaggio alla volta (vedi <em>L'elenco dei messaggi</em>).</li>
	<li><strong>File → Nuovo Messaggio da Template...</strong>
		(<kbd>Ctrl</kbd>+<kbd>N</kbd>) - ADT, ORM, ORU, SIU e altri
		preconfigurati. MSH-7 e MSH-10 vengono compilati con il timestamp
		corrente e un identificativo univoco del messaggio.</li>
	<li><strong>File → Messaggi di esempio</strong> (anche dalla schermata
		iniziale) - messaggi completi e realistici invece di scheletri: ADT
		di ricovero, registrazione, aggiornamento, dimissione e unione, ORU
		con risultati (un emocromo con dodici valori, un pannello
		metabolico), ORM, SIU, MDM, DFT, VXU e un ACK, nelle versioni 2.3,
		2.5 e 2.5.1. Filtra per versione, guarda l'anteprima e aprine uno in
		una nuova scheda. Ogni esempio supera la validazione; pazienti e dati
		sono fittizi.</li>
</ul>
<p><strong>Salvataggio.</strong> <strong>File → Salva con nome</strong>, e il
primo salvataggio di una nuova scheda, propongono il tipo adatto alla
scheda — HL7 Messages (<code>*.hl7</code>), FHIR JSON (<code>*.json</code>)
o FHIR XML (<code>*.xml</code>) — più All Files, e a un nome scritto senza
estensione viene aggiunta quella del tipo (BridgeLab chiede prima se esiste
già un file con quel nome). Il salvataggio passa per una copia temporanea
leggibile solo da te e mantiene permessi, ACL e attributi estesi del
file. Un dispositivo, una named pipe o una cartella non vengono mai
sovrascritti, né salvando né esportando: un messaggio spiega perché.</p>

<div class="note">Al primo avvio ricevi un <strong>trial Pro di 14
giorni</strong> con tutte le funzionalità Pro sbloccate (SOAP e supporto
prioritario sono funzioni Enterprise). Alla scadenza,
BridgeLab continua a funzionare con il livello Community - non perdi
mai i tuoi messaggi.</div>

<p>Le card <strong>Scopri BridgeLab</strong> nella schermata di benvenuto
aprono direttamente le funzioni che distinguono BridgeLab — generatore di
messaggi di test, anonimizzazione PHI, listener MLLP ed export XSD — con i
badge PRO a indicare quelle su licenza.</p>
`,
},
{
	id: 'editor',
	heading: 'Editor',
	body: `
<p>L'area dell'editor è un'istanza <strong>Monaco</strong> con una
grammatica specifica per HL7. I codici di segmento sono colorati viola,
i separatori di campo grigi, e i payload ED/base64 e gli altri valori lunghi
sono mostrati compattati, così l'editor resta reattivo sui messaggi grandi
(vedi sotto).</p>

<h3>Auto-completamento e hover</h3>
<p>Digita <code>P</code> a inizio riga - Monaco suggerisce
<code>PID</code>, <code>PV1</code>, <code>PV2</code>, ecc. Dopo aver
inserito un segmento, l'autocomplete propone valori di campo
(codici gender, codici ACK, classe paziente...). Passando con il mouse
su un campo appaiono nome, tipo di dato e flag di obbligatorietà tratti
dallo standard HL7.</p>

<h3>Campi lunghi compattati</h3>
<p>I campi più lunghi della soglia di compattazione (100 caratteri per
impostazione predefinita, in <strong>Impostazioni → Parser</strong>) sono
mostrati <em>compattati</em>: un allegato base64 in OBX-5, una nota lunga o
una stringa JSON <code>data</code> appaiono come un chip compatto, per
esempio <code>⟨Base64 · 5.1 KB⟩</code>, mentre separatori e altri
componenti restano visibili. La compattazione è solo una vista: il
messaggio è sempre completo, e salvataggio, sessione, validazione, albero
e copia usano il testo intero.</p>
<ul>
	<li><strong>Espandere:</strong> clic sul chip, oppure cursore accanto
		e <kbd>Alt</kbd>+<kbd>Invio</kbd>. Passandoci sopra si vedono i
		primi caratteri.</li>
	<li><strong>Ricompattare:</strong> tasto destro → <em>Compatta questo
		campo</em> su qualsiasi valore lungo, oppure <em>Compatta tutti i
		campi lunghi</em>.</li>
	<li><strong>Tutto insieme:</strong> il badge <em>N compattati</em>
		nella barra di stato espande tutto; il menu contestuale ha
		entrambi i comandi.</li>
	<li>Il chip si muove come un'unità: le frecce lo saltano e
		Backspace/Canc prima lo selezionano, così non si cancella mai a
		metà. Copiare una selezione copia il contenuto completo.</li>
	<li><strong>Trova e Sostituisci</strong> (<kbd>Ctrl</kbd>+<kbd>F</kbd>,
		<kbd>Ctrl</kbd>+<kbd>H</kbd>) cercano nel testo completo: un campo
		compattato che contiene una corrispondenza si espande, così viene
		contata, mostrata e sostituita come le altre.</li>
</ul>

<h3>Impostazioni dell'editor</h3>
<p><strong>Modifica → Impostazioni → Editor</strong> (Ctrl+,) cambia aspetto e
comportamento dell'editor: carattere e dimensione, larghezza del tab, a capo
automatico, spazi visibili, minimappa, numeri di riga, scorrimento fluido,
colori delle parentesi, evidenziazione delle altre occorrenze della parola
sotto il cursore, link cliccabili, intestazione fissa durante lo scorrimento
(sticky scroll) e origine dei suggerimenti di parole (questo messaggio, tutti
i messaggi aperti o nessuno; i suggerimenti di campi e valori HL7 funzionano
in ogni modalità). Le modifiche si applicano subito. Ogni scheda conserva la
propria cronologia di annulla e ripeti (Ctrl+Z, Ctrl+Y) quando passi da una
scheda all'altra.
Con i link cliccabili attivi, <kbd>Ctrl</kbd>+clic su un indirizzo http,
https o mailto, o <em>Follow link</em> nel suo hover, lo apre nel browser o
nel client di posta; ogni altro tipo di link non fa nulla, e così un link
mailto che chiede più di destinatari, oggetto e testo (un file da allegare,
per esempio). I link nel resto
dell'app, in Informazioni su BridgeLab o in questo manuale, si aprono allo
stesso modo, con un clic o un clic con il tasto centrale.</p>

<h3>Menu contestuale (tasto destro)</h3>
${mockupContextMenu}
<p>Il menu raggruppa le azioni in tre sezioni:</p>
<ul>
	<li><strong>Navigazione:</strong> Mostra Segmento nella Struttura
		(<kbd>Alt</kbd>+<kbd>T</kbd>; su macOS <kbd>⌘⌥T</kbd>) - apre il tree e evidenzia il
		campo esatto sotto il cursore; Espandi / Compatta per valori
		lunghi.</li>
	<li><strong>Appunti:</strong> Copia Segmento
		(<kbd>Alt</kbd>+<kbd>C</kbd>; su macOS <kbd>⌘⌥C</kbd>), Copia Messaggio Completo (con
		campi espansi), Copia Messaggio Troncato (campi lunghi accorciati, per stare in una email; i dati del paziente sono copiati così come sono: anonimizza prima).</li>
</ul>
<p>L'editor, la barra delle schede e il tree hanno un menu proprio. Altrove
il tasto destro non fa nulla: il menu del browser non si apre mai, nemmeno
nei campi di testo, dove Taglia, Copia e Incolla sono
<kbd>Ctrl</kbd>+<kbd>X</kbd>, <kbd>Ctrl</kbd>+<kbd>C</kbd> e
<kbd>Ctrl</kbd>+<kbd>V</kbd>.</p>

<div class="note">Le scorciatoie native di Monaco
(<kbd>Ctrl</kbd>+<kbd>F</kbd> trova, <kbd>Ctrl</kbd>+<kbd>H</kbd>
sostituisci, <kbd>Ctrl</kbd>+<kbd>Z</kbd> annulla,
<kbd>Ctrl</kbd>+<kbd>D</kbd> multi-cursore) funzionano tutte quando
l'editor ha il focus.</div>
`,
},
{
	id: 'tree-view',
	heading: 'Vista ad albero e Ispettore Campo',
	body: `
<p>Il tree a sinistra rispecchia la gerarchia del messaggio HL7:
<strong>segmenti</strong> → <strong>campi</strong> →
<strong>componenti</strong>; un campo ripetuto elenca ogni ripetizione
(<code>PID-3(1)</code>, <code>PID-3(2)</code>) con i suoi componenti. Mostralo/nascondilo con
<kbd>Ctrl</kbd>+<kbd>B</kbd> o <strong>Visualizza → Struttura
Messaggio</strong>.</p>

<h3>Navigare tra tree ed editor</h3>
<ul>
	<li><strong>Editor → Tree:</strong> tasto destro su un campo in
		Monaco, scegli <em>Mostra Segmento nella Struttura</em>. Il tree espande il
		segmento, seleziona il campo esatto (fino al componente) e
		scrolla fino a renderlo visibile.</li>
	<li><strong>Tree → Editor:</strong> tasto destro su un nodo del
		tree, scegli <em>Mostra nell'Editor</em>. Monaco salta alla
		riga, posiziona il cursore nella colonna corretta e seleziona
		l'intervallo del campo.</li>
</ul>

<p>Le righe vuote tra i segmenti non spostano i salti. Nel tree,
<kbd>↑</kbd>/<kbd>↓</kbd> spostano la selezione, <kbd>→</kbd> espande un
nodo e <kbd>←</kbd> lo chiude o risale al padre;
<kbd>Home</kbd>/<kbd>Fine</kbd> e <kbd>PgSu</kbd>/<kbd>PgGiù</kbd>
saltano. Mentre modifichi, il tree mantiene ciò che hai espanso e
selezionato, e l'Ispettore Campo mostra il valore attuale.</p>

<h3>Pannello Ispettore Campo</h3>
<p>Clicca l'icona <strong>ⓘ</strong> nell'intestazione del pannello
tree (o <strong>Visualizza → Ispettore Campo</strong>) per mostrare i
metadati dello schema per il nodo selezionato:</p>
<ul>
	<li>Posizione HL7 (es. <code>PID-5</code>) e nome canonico (Patient
		Name)</li>
	<li>Tipo di dato (XPN, CX, ST, ...), lunghezza max, flag
		obbligatorio/ripetibile, descrizione</li>
	<li>Valore corrente e lunghezza; pulsante <em>Mostra valore
		completo</em> per i campi lunghi che l'editor mostra compattati
		(il pulsante rosso <code>{...}</code> sulla riga del campo nel tree
		fa lo stesso) e per un segmento lungo, la cui riga mostra solo i
		primi 80 caratteri; la lunghezza indicata è quella del valore
		intero</li>
</ul>
<p>Il valore completo si apre in una finestra a sé. Un valore molto grande
(per esempio un PDF incorporato) mostra i primi 65.536 caratteri e la sua
lunghezza totale; <em>Copia negli Appunti</em> copia comunque il valore
intero.</p>
<p>I segmenti sconosciuti (Z-segment o codici custom non nello standard)
mostrano <em>Non nello standard HL7</em> ma restano perfettamente
modificabili.</p>

<h3>Ricerca nell'albero</h3>
<p>La casella di ricerca in cima all'albero cerca per <strong>tipo di
segmento</strong> (<code>PID</code>), <strong>nome campo dello
schema</strong> (<code>Patient Name</code>) e <strong>valore del
campo</strong> — inclusi i campi nei segmenti non ancora espansi. Premi
<kbd>Invio</kbd>/<kbd>Shift</kbd>+<kbd>Invio</kbd> per scorrere i
risultati, <kbd>Esc</kbd> per cancellare, <kbd>Ctrl</kbd>+<kbd>F</kbd>
con il focus sull'albero per saltare alla casella. Cliccando un
risultato il segmento si espande, il campo viene selezionato e portato
in vista.</p>
<p class="note">La ricerca nell'albero funziona sui messaggi HL7 v2. Per
le risorse FHIR usa il filtro del visualizzatore Bundle o il
<kbd>Ctrl</kbd>+<kbd>F</kbd> dell'editor.</p>

<h3>Griglia dei segmenti</h3>
<p>Un messaggio di risultati può contenere decine di OBX, e l'albero li
mostra uno per nodo. <strong>Visualizza → Griglia segmenti</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd>), oppure <em>Mostra tutti
gli OBX in tabella</em> dal menu del tasto destro di un segmento, apre un
pannello in basso con tutte le occorrenze di un tipo di segmento in forma
di tabella: una riga per occorrenza, una colonna per ogni campo che ha un
valore in almeno una di esse, con la posizione e il nome del campo nella
versione HL7 del messaggio. I valori codificati mostrano il loro
significato sotto il codice, come nell'albero; i valori lunghi sono
accorciati con i puntini. Scegli un altro segmento dall'elenco (ognuno
indica quante volte compare), scrivi in <em>Filtra righe</em> per tenere
solo le righe che contengono un testo e fai clic su una cella per
selezionare quel campo nell'editor. La griglia è in sola lettura e segue
il messaggio mentre lo modifichi e lo rianalizzi.</p>

<h3>Leggere un messaggio a parole</h3>
<p><strong>Visualizza → Interpretazione</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>) apre un pannello in basso
che legge il messaggio HL7 v2 come frasi, un blocco per segmento:
<em>Paziente DOE, JOHN Q, Male, data di nascita 1980-01-01, identificativi
123456 (Medical record number).</em> — <em>Glucose (GLU): 98 mg/dL, Above
high normal, stato Final results.</em> Nomi, date, luoghi, identificativi
e valori codificati sono scritti in forma leggibile, i codici con il loro
significato dalle tabelle dei valori. MSH, EVN, PID, NK1, PV1, ORC, OBR,
OBX, AL1, DG1 e NTE hanno una formulazione propria; ogni altro segmento,
Z-segment compresi, è letto campo per campo con i nomi dei campi della
versione HL7 del messaggio. Ogni valore è un collegamento: un clic
seleziona quel campo (o quella ripetizione) nell'editor, un clic
sull'etichetta del segmento porta al segmento. Le frasi seguono la lingua
dell'interfaccia e il messaggio mentre lo modifichi; i significati vengono
dalle tabelle HL7 e restano in inglese. I valori lunghi (un PDF
incorporato in OBX-5) sono accorciati; l'editor li conserva interi.</p>

<h3>L'elenco dei messaggi</h3>
<p>I log dei motori di integrazione, i file batch FHS/BHS, le esportazioni
e le catture MLLP contengono molti messaggi in un solo testo.
<strong>Visualizza → Messaggi</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>) apre un pannello in basso
con una riga per messaggio: numero, riga, data e ora (MSH-7 in forma
leggibile, com'è scritto nel suggerimento), tipo (MSH-9), ID di controllo
(MSH-10), mittente (MSH-3 / MSH-4), ID paziente (PID-3) e paziente (PID-5,
<em>COGNOME, Nome</em>), la riga di log che accompagna il messaggio quando
il file ne ha, e un ⚠ per un'intestazione che non si può leggere o per un
messaggio il cui MSH-18 indica un set di caratteri diverso da quello con
cui è stato letto il file. Le buste dei batch (FHS, BHS, BTS, FTS, con la
data, l'ID del batch o il numero di messaggi dichiarato) e il testo tra i
messaggi (<em>⋯ 3 righe di testo</em>) hanno righe proprie, al loro posto
nel file. Si disegnano solo le righe visibili: un elenco di decine di
migliaia di messaggi scorre come uno breve.</p>
<p>Il pannello si apre da solo quando apri un file con almeno due
messaggi; si può disattivare in <strong>Impostazioni → Parser</strong>.
Incollare, modificare e ripristinare la sessione non lo aprono mai: la
barra di stato mostra allora <em>3 messaggi</em>, o <em>Messaggio 2 di
3</em> quando il cursore è dentro un messaggio, e un clic apre o chiude il
pannello.</p>
<ul>
	<li><strong>Andare a un messaggio:</strong> un clic seleziona la sua
		riga MSH nell'editor, al centro della vista, e il suo MSH
		nell'albero. <kbd>↑</kbd>/<kbd>↓</kbd>, <kbd>Home</kbd>/<kbd>Fine</kbd>
		e <kbd>PgSu</kbd>/<kbd>PgGiù</kbd> spostano la riga attiva e
		l'editor la segue appena ti fermi; <kbd>Invio</kbd> porta al
		messaggio e passa la tastiera all'editor. Spostando il cursore
		nell'editor si seleziona il suo messaggio nell'elenco. <strong>Visualizza → Messaggio
		successivo</strong> (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>PgGiù</kbd>)
		e <strong>Messaggio precedente</strong>
		(<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>PgSu</kbd>) portano al messaggio
		dopo o prima di quello del cursore, con il pannello aperto o no.</li>
	<li><strong>Un messaggio da solo:</strong> doppio clic,
		<kbd>Alt</kbd>+<kbd>Invio</kbd> o <em>Apri in una nuova scheda</em>
		nel menu del tasto destro aprono il messaggio in una scheda propria,
		con il nome del file e del messaggio (<code>log.hl7 · #12
		ORU^R01</code>), dove ogni strumento lo tratta come qualsiasi
		messaggio. La scheda mantiene il set di caratteri del file, così
		Salva con nome lo scrive in quello; le sue modifiche non tornano nel
		file. <em>Copia messaggio</em> lo mette negli appunti.</li>
	<li><strong>Cercare:</strong> scrivi in <em>Cerca nei messaggi</em> per
		tenere i messaggi che contengono un testo, nel messaggio o nella sua
		riga di log, senza distinguere le maiuscole. Durante la ricerca le
		buste e le righe di testo sono nascoste.
		<kbd>Ctrl</kbd>+<kbd>F</kbd> nel pannello porta alla casella;
		<kbd>Esc</kbd> la svuota e, se è già vuota, torna all'editor.</li>
	<li><strong>Filtrare per campo:</strong> <em>+ Condizione</em> aggiunge
		una condizione: un campo, un confronto e un valore, come
		<code>PID-8 = F</code> (vedi <em>Condizioni</em> più sotto). Scegli se
		un messaggio deve soddisfare <em>Tutte le condizioni</em> o
		<em>Almeno una condizione</em>; <em>Aa</em> fa contare le maiuscole in
		quella condizione. Una condizione ancora senza valore aspetta; un
		campo scritto male viene segnalato. Con il tasto destro su una cella,
		<em>Filtra per questo valore</em> aggiunge una condizione sul suo
		campo: su un ID paziente, tutti i messaggi di quel paziente. Il
		filtro è scritto sotto le condizioni, come <code>PID-8 = F and MSH-9
		^= ORU</code>; <em>Copia filtro</em> lo copia.</li>
	<li><strong>Colonne:</strong> il menu <em>Colonne</em> nasconde e mostra
		le colonne (anche destinatario, versione e numero di segmenti), le
		sposta e aggiunge una colonna per qualsiasi campo (<code>OBR-4</code>,
		<code>PV1-19</code>), con nell'intestazione il nome del campo nella
		versione HL7 del primo messaggio. <em>+2</em> dopo un valore dice che
		il messaggio ha altri due valori di quel campo (altre ripetizioni o
		segmenti). Trascina il bordo di un'intestazione per allargare o
		stringere una colonna. Le colonne, il loro ordine e le larghezze si
		ricordano per ogni file e dopo un riavvio; la ricerca, le condizioni e
		l'ordine delle righe sono di ciascuna scheda.</li>
	<li><strong>Ordinare:</strong> fai clic su un'intestazione per ordinare
		le righe per quella colonna, di nuovo per invertire; fai clic su
		<em>#</em> per tornare all'ordine del file. Le righe con lo stesso
		valore restano nell'ordine del file e i valori vuoti vanno in fondo.
		MSH-7 e i campi data si ordinano come date, i numeri come numeri. Con
		un filtro o un ordine diverso da quello del file, le buste e le righe
		di testo sono nascoste.</li>
	<li><strong>Salvare ed esportare:</strong> il menu <em>Esporta</em> sopra
		le righe, e il menu del tasto destro di una riga, offrono due cose.
		<em>Salva i messaggi mostrati in un nuovo file</em> scrive i messaggi
		che l'elenco mostra, nell'ordine mostrato, ciascuno com'è nel testo,
		dal suo MSH all'ultimo segmento, chiuso dal fine riga che usano i
		messaggi (CR, CR LF o LF). Righe e prefissi di log, il testo tra i
		messaggi e le buste batch restano fuori: un BTS conterebbe messaggi
		che il nuovo file non ha. Senza ricerca né condizioni si salvano tutti
		i messaggi: un log diventa un file di soli messaggi. Un messaggio con
		l'intestazione illeggibile si salva com'è scritto, perché l'elenco lo
		conta tra i messaggi; una condizione su un campo legge i suoi campi
		come vuoti, quindi <code>MSH-10 != ""</code> lo esclude. Il file si
		scrive nel charset in cui si salverebbe la scheda, e alla fine puoi
		aprirlo. <em>Esporta l'elenco in CSV</em> scrive le righe mostrate con
		le colonne mostrate, nel loro ordine, con le intestazioni del pannello
		(una colonna di campo con percorso e nome). Ogni cella ha il valore
		intero, non tagliato come nel pannello: una colonna di campo il primo
		valore, MSH-7 com'è scritto, ⚠ il motivo del segnale. Nell'ordine del
		file ci sono anche le righe di busta e di testo, come sono scritte.
		Dopo le righe, oltre una riga vuota, la ricerca e il filtro
		(<code>Filtro, PID-8 = F and MSH-9 ^= ORU</code>). Il file è UTF-8 con
		il segno che serve ai fogli di calcolo per leggere le lettere
		accentate, e un valore che un foglio di calcolo prenderebbe per una
		formula (che inizia con <code>=</code>, <code>+</code>, <code>-</code>
		o <code>@</code>) riceve un apostrofo davanti. Se il testo è cambiato
		dopo la creazione dell'elenco, prima lo si analizza: si scrive il testo
		com'è ora. Le due voci non sono disponibili quando non è mostrata
		nessuna riga.</li>
	<li><strong>Dopo una modifica</strong> l'elenco avverte che <em>il
		testo è cambiato dopo la creazione dell'elenco</em> finché il testo
		non viene analizzato di nuovo, cosa che l'analisi automatica fa da
		sola. Se è spenta, premi <em>Aggiorna</em> o <kbd>F6</kbd>.</li>
</ul>
<p><strong>Condizioni.</strong> Un campo si scrive come nell'albero:
<code>PID-8</code>, <code>PID-3(2)</code> per la seconda ripetizione,
<code>MSH-9.1</code> per un componente, <code>PID-5.1.1</code> per un
sottocomponente (maiuscole o minuscole). Come ogni confronto legge un
valore:</p>
<ul>
	<li><em>è uguale a</em> (<code>=</code>) confronta il valore intero:
		<code>MSH-9 = ORU^R01</code> non trova un messaggio il cui MSH-9 è
		<code>ORU^R01^ORU_R01</code>. Usa <code>MSH-9 ^= ORU^R01</code>
		(<em>inizia con</em>) o <code>MSH-9.1 = ORU</code>.</li>
	<li><em>contiene</em> (<code>~</code>), <em>inizia con</em>
		(<code>^=</code>), <em>è uno di</em> (<code>in</code>, valori separati
		da virgole: <code>MSH-9.1 in ADT,ORU</code>), <em>è vuoto</em>
		(<code>= ""</code>).</li>
	<li><em>è diverso da</em>, <em>non contiene</em> e <em>non è vuoto</em>
		sono il contrario dei positivi: <code>PID-8 != F</code> tiene ogni
		messaggio in cui nessun PID-8 è <code>F</code>, compresi i messaggi
		senza PID.</li>
	<li>Una condizione vale se un qualsiasi segmento di quel tipo, e una
		qualsiasi ripetizione, corrisponde (salvo una ripetizione indicata); un
		campo assente è vuoto. I valori si confrontano come si leggono, con gli
		escape risolti (<code>O\\T\\BRIEN</code> contiene <code>&amp;</code>),
		senza distinguere le maiuscole se <em>Aa</em> è spento. Scrivi
		<code>^</code>, <code>~</code> e <code>&amp;</code> tra componenti,
		ripetizioni e sottocomponenti: in un messaggio che dichiara altri
		separatori valgono per i suoi.</li>
	<li><code>&gt;</code>, <code>&gt;=</code>, <code>&lt;</code> e
		<code>&lt;=</code> (<em>dopo</em>, <em>da</em>, <em>prima</em>,
		<em>fino a</em>) confrontano secondo il tipo del campo nella versione
		del messaggio. Una data o un'ora si taglia alla lunghezza del valore
		cercato, così <code>MSH-7 &lt;= 20260302</code> comprende tutto il 2
		marzo; <code>2026-03-02</code> e <code>2026-03-02T10:15</code> si
		leggono come date HL7 e il fuso orario si ignora. Un numero si
		confronta come numero, senza tagliarlo: <code>OBX-5 &lt; 20</code> non
		comprende <code>100</code>. Ogni altro valore si confronta come numero
		se entrambi lo sono, altrimenti come testo. Un valore vuoto o assente
		non è in nessun intervallo.</li>
</ul>
<p>Nel filtro scritto, <code>[Aa]</code> dopo il campo dice che le
maiuscole contano (<code>PID-5.1 [Aa] = ROSSI</code>), e un valore con
spazi all'inizio o alla fine sta tra virgolette.</p>
<p><strong>Un messaggio alla volta.</strong> Il log di un motore di
integrazione la cui prima riga non è un'intestazione (MSH, FHS o BHS), e
qualsiasi testo con più messaggi oltre i 16 MB, non si analizza tutto
insieme: l'analisi si fermerebbe alla prima riga, o porterebbe l'app a GB
di memoria. L'albero, l'Ispettore Campo, la Griglia segmenti,
l'Interpretazione, la validazione (<kbd>F6</kbd>), la barra di stato, il
pannello Comunicazione e gli strumenti che lavorano sul messaggio (Copia
Messaggio Completo, Copia Messaggio Troncato, Esporta JSON e CSV,
Anonimizza) prendono il <em>messaggio corrente</em>: quello in cui si trova
il cursore, o quello scelto nell'elenco. Una barra nel margine dell'editor
segna le sue righe, la barra di stato dice <em>Messaggio 2 di 3</em>, il
suo numero spicca nell'elenco e i dialoghi degli strumenti lo nominano.
Quando il cursore entra in un altro messaggio, lo seguono dopo una breve
pausa; su una riga tra due messaggi il messaggio corrente resta lo stesso.
Salva, Salva con nome, Trova e sostituisci e Confronta lavorano sull'intero
testo. Un file così si apre senza l'avviso di file non analizzato; un
messaggio la cui intestazione non si può leggere non ha albero, e la sua
riga dice perché. Oltre i 16 MB l'analisi automatica aspetta almeno due
secondi dopo l'ultimo tasto, perché ogni analisi rilegge tutto il
testo.</p>
<p>Dove comincia e dove finisce un messaggio:</p>
<ul>
	<li>Una riga che comincia con <code>MSH</code>, dopo i byte di cornice
		MLLP e gli spazi, apre un messaggio; lo apre anche
		<code>MSH|^~\\&amp;|…</code> dopo un timestamp di log sulla stessa
		riga, come in <code>2026-03-02 10:15:04,010 INFO Received:
		MSH|^~\\&amp;|…</code>. Il testo prima è la riga di log del
		messaggio, e lo è anche la riga subito prima di un messaggio che non
		ne ha. <code>MSH|</code> dentro un campo non apre nulla, e nemmeno un
		<code>msh|</code> minuscolo.</li>
	<li>Un messaggio arriva fino al suo ultimo segmento: le righe che non
		sono segmenti in mezzo restano nel messaggio (la validazione le
		segnala), quelle dopo sono testo tra i messaggi.</li>
	<li>Ogni messaggio si legge con i delimitatori dichiarati dal proprio
		MSH. Il file si legge con un solo set di caratteri: un messaggio il
		cui MSH-18 ne indica un altro viene segnalato, non riletto.</li>
</ul>
<p class="note">Non riconosciuti: fine segmento scritti come testo
(<code>&lt;CR&gt;</code>, <code>\\r</code>), messaggi dentro esportazioni
JSON o XML, segmenti rientrati, righe di log spezzate dal logger, file di
cattura binari (salva prima il flusso TCP come dati grezzi) e una
lunghezza del messaggio scritta subito prima di <code>MSH</code> (le
dieci cifre che scrivono alcune configurazioni di Cloverleaf). Se un file
non viene diviso come dovrebbe, metti ogni messaggio su righe proprie che
cominciano con <code>MSH</code>. Un testo con più messaggi che
comincia con un'intestazione e non supera i 16 MB si legge ancora come un
solo messaggio nell'albero e nella validazione: ogni MSH dopo il primo è
segnalato come STRUCT-004. Apri un messaggio dall'elenco in una nuova
scheda per vederlo analizzato da solo.</p>

<h3>Confrontare due messaggi</h3>
<p><strong>Strumenti → Confronta messaggi…</strong> apre un diff
affiancato di due tab aperti con evidenziazione HL7. Scegli
sinistra/destra dai menu, usa il pulsante ⇆ per scambiare i lati,
<kbd>Esc</kbd> per chiudere. Servono almeno due tab aperti.</p>

<h3>Campi codificati: cosa significa un codice</h3>
<p>BridgeLab include le tabelle valori HL7 — 394 tabelle, circa 5.000
codici — e sa da quale tabella attinge ogni campo e componente
codificato, per versione. Un valore codificato viene spiegato ovunque
lo incontri: l'albero mostra il significato accanto al valore
(<code>M — Male</code>, <code>ADT — ADT message</code>,
<code>F — Final results</code>), l'hover sul campo nell'editor lo
riporta, e l'auto-completamento in un campo codificato propone tutti i
valori della sua tabella. Anche i componenti sono coperti: MSH-9.2 è
spiegato dalla tabella degli eventi, PID-3.5 da quella dei tipi di
identificativo.</p>
<p>L'Ispettore Campo elenca l'intera tabella del campo o componente
selezionato ed evidenzia il valore corrente. Se un valore fuori tabella
sia un problema dipende dal tipo di dato, e l'ispettore dice in quale
caso sei: un campo <code>ID</code> attinge da una tabella definita da
HL7 (<em>Valori ammessi</em>) e un valore non elencato è non standard —
compare un avviso; un campo <code>IS</code> attinge da una tabella
definita dall'utente (<em>Valori suggeriti</em>), dove ogni sito
aggiunge i propri codici e l'assenza non significa nulla. Alcune tabelle
utente non hanno alcun valore standard (IN1-2 Insurance Plan ID): quei
campi non mostrano nessun elenco.</p>
<p class="note">Quale tabella usa un campo segue la versione HL7
dichiarata; il contenuto delle tabelle è un unico insieme per tutte le
versioni, così come lo distribuisce la fonte a monte. Un codice
aggiunto in una release successiva è quindi accettato anche per una
precedente.</p>

<h3>Tree consapevole dello schema</h3>
<p><strong>Visualizza → Mostra campi dello standard</strong> inserisce
righe placeholder per ogni campo definito dallo standard HL7 ma
<em>assente</em> nel messaggio. I placeholder appaiono opachi e in
corsivo - servono a capire quali campi <em>potresti</em> aggiungere, ma
non sono navigabili nell'editor (non hanno ancora una posizione
fisica).</p>

<h3>Ridimensionare i pannelli</h3>
<p>Trascina lo splitter verticale tra tree ed editor per cambiarne la
larghezza; trascina lo splitter orizzontale sopra l'Ispettore per
cambiarne l'altezza. Entrambe le dimensioni sono persistite tra un
avvio e l'altro.</p>

<h3>Struttura standard completa</h3>
<p>Con <strong>Visualizza → Mostra campi dello standard</strong> attivo, l'albero
mostra anche i segmenti che lo standard prevede per il tipo di messaggio ma
assenti dal messaggio — righe in grigio nella posizione standard, annotate
con gruppo, cardinalità e stato di scelta. Espandili per sfogliare l'elenco
campi completo fino ai componenti dei tipi composti (es. OBX-16 → componenti
XCN). <strong>Click destro su un segmento grigio → Inserisci segmento</strong>
per aggiungerne lo scheletro al messaggio nella posizione standard, con i
separatori fino all'ultimo campo obbligatorio. Lo scheletro usa i separatori del
messaggio, e <kbd>Ctrl</kbd>+<kbd>Z</kbd> lo toglie di nuovo.</p>
`,
},
];
