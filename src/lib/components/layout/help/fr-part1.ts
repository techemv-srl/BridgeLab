import type { ManualSection } from '../helpContent';
import { mockupAppShellFr as mockupAppShell, mockupContextMenuFr as mockupContextMenu } from './mockups';

export const getStarted: ManualSection = {
	id: 'getting-started',
	heading: 'Premiers pas',
	body: `
<p>BridgeLab est un éditeur de messages moderne pour HL7 v2.x et FHIR,
conçu pour les ingénieurs d'intégration en santé. Il repose sur un
backend Rust pour une analyse rapide (un message de 10 Mo avec une pièce
jointe base64 s'ouvre en 2 secondes environ) et un frontend Svelte 5 avec l'éditeur Monaco.</p>

<p>La fenêtre principale est divisée en quatre zones :</p>
${mockupAppShell}

<ol>
	<li><strong>Barre de menus et bandeau d'essai</strong> en haut - les
		menus Fichier, Édition, Affichage, Outils et Aide, plus un bandeau
		jaune/rouge qui rappelle l'état de l'essai Pro.</li>
	<li><strong>Panneau de l'arbre</strong> à gauche - la structure du
		message analysé avec des flèches développer/réduire, et un
		Inspecteur de champ en bas affichant les informations du schéma
		HL7 pour le nœud sélectionné.</li>
	<li><strong>Éditeur et onglets</strong> au centre - éditeur Monaco
		avec coloration syntaxique HL7 ; barre multi-onglets pour garder
		plusieurs messages ouverts à la fois.</li>
	<li><strong>Barre d'état</strong> en bas - type de message, version,
		nombre de segments, position du curseur.</li>
</ol>

<h3>Ouvrir un message</h3>
<ul>
	<li><strong>Fichier → Ouvrir un fichier</strong> (<kbd>Ctrl</kbd>+<kbd>O</kbd>) -
		sélecteur de fichiers natif pour <code>.hl7</code>, <code>.txt</code>,
		<code>.msg</code>, <code>.json</code>, <code>.xml</code>.</li>
	<li><strong>Glisser-déposer</strong> - déposez un fichier sur la zone
		de l'éditeur.</li>
	<li><strong>Coller</strong> - cliquez dans l'éditeur et collez
		(<kbd>Ctrl</kbd>+<kbd>V</kbd>). L'analyse automatique se déclenche
		500 ms après la dernière frappe (délai, ou désactivation, dans
		<strong>Paramètres → Analyseur</strong>).</li>
	<li><strong>Ce qui s'ouvre :</strong> lignes vides, espaces, BOM ou
		encadrement MLLP avant <code>MSH</code>, fichiers UTF-16 (le
		« Unicode » du Bloc-notes) et fichiers de lot FHS/BHS sont lus tels
		quels. Un fichier que BridgeLab ne sait pas analyser s'ouvre quand
		même, en texte à corriger, avec une note qui explique pourquoi. Un
		fichier de deux messages ou plus s'ouvre avec la liste des messages
		(voir <em>La liste des messages</em>). Le journal d'un moteur d'intégration dont la première ligne n'est pas un en-tête s'ouvre sur son premier message.</li>
	<li><strong>Taille :</strong> un fichier jusqu'à 16 Mo s'ouvre
		aussitôt. Entre 16 et 64 Mo, BridgeLab demande d'abord : l'application
		occupe bien plus de mémoire que le fichier (un fichier de nombreux
		messages courts peut la porter à plusieurs Go). Un fichier de
		plus de 64 Mo, ou un périphérique ou un tube nommé, ne s'ouvre pas,
		et un message explique pourquoi. Un onglet de la dernière session
		dont le fichier a dépassé une limite entre-temps revient vide, avec
		la raison, au lieu d'être lu à chaque démarrage. Le texte collé
		suit les mêmes limites : au-delà de 16 Mo BridgeLab demande
		d'abord, au-delà de 64 Mo il ne le colle pas. Un texte de plusieurs messages de plus de 16 Mo se lit un message à la fois (voir <em>La liste des messages</em>).</li>
	<li><strong>Fichier → Nouveau Message à partir d'un Modèle...</strong> (<kbd>Ctrl</kbd>+<kbd>N</kbd>) -
		modèles préremplis ADT, ORM, ORU, SIU et plus encore. Les champs
		comme MSH-7 et MSH-10 sont renseignés avec l'horodatage courant et
		un identifiant de message unique.</li>
	<li><strong>Fichier → Messages d'exemple</strong> (aussi depuis l'écran
		d'accueil) - des messages complets et réalistes plutôt que des
		squelettes : ADT d'admission, d'enregistrement, de mise à jour, de
		sortie et de fusion, ORU avec résultats (une numération de douze
		valeurs, un bilan métabolique), ORM, SIU, MDM, DFT, VXU et un ACK, en
		versions 2.3, 2.5 et 2.5.1. Filtrez par version, prévisualisez et
		ouvrez-en un dans un nouvel onglet. Chaque exemple passe la
		validation ; patients et données sont fictifs.</li>
</ul>
<p><strong>Enregistrement.</strong> <strong>Fichier → Enregistrer
sous</strong>, ainsi que le premier enregistrement d'un nouvel onglet,
proposent le type qui correspond à l'onglet — HL7 Messages
(<code>*.hl7</code>), FHIR JSON (<code>*.json</code>) ou FHIR XML
(<code>*.xml</code>) — en plus de All Files, et un nom saisi sans
extension reçoit l'extension de ce type (si un fichier de ce nom existe
déjà, BridgeLab demande d'abord confirmation). Un enregistrement passe
par une copie temporaire que vous seul pouvez lire, et conserve les
droits, les ACL et les attributs étendus du fichier. Un périphérique, un
tube nommé ou un dossier n'est jamais écrasé, ni par un enregistrement
ni par un export : un message indique pourquoi.</p>

<div class="note">Au premier lancement vous bénéficiez d'un <strong>essai
Pro de 14 jours</strong> avec toutes les fonctionnalités Pro activées (SOAP
et le support prioritaire relèvent d'Enterprise). À
l'expiration, BridgeLab continue de fonctionner avec les fonctionnalités
Community - vous ne perdez jamais vos messages.</div>

<p>Les cartes <strong>Découvrir BridgeLab</strong> de l'écran d'accueil
ouvrent directement les fonctions qui distinguent BridgeLab — générateur de
messages de test, anonymisation PHI, écouteur MLLP et export XSD — avec des
badges PRO pour celles sous licence.</p>
`,
};

export const editorSection: ManualSection = {
	id: 'editor',
	heading: 'Éditeur',
	body: `
<p>La zone d'édition est une instance <strong>Monaco</strong> dotée d'une
grammaire spécifique à HL7. Les codes de segment sont colorés en violet,
les séparateurs de champ en gris, et les payloads ED/base64 et les autres valeurs
longues sont affichés repliés, pour garder l'éditeur réactif sur les gros
messages (voir plus bas).</p>

<h3>Auto-complétion et survol</h3>
<p>Commencez à taper <code>P</code> sur une nouvelle ligne - Monaco
suggère <code>PID</code>, <code>PV1</code>, <code>PV2</code>, etc. Une
fois le segment saisi, l'auto-complétion au pipe propose des valeurs de
champ (codes de sexe, codes ACK, classe patient...). Survoler un champ
affiche son nom, son type de données et son caractère obligatoire, tirés
du standard HL7.</p>

<h3>Champs longs repliés</h3>
<p>Les champs plus longs que le seuil de repli (100 caractères par défaut,
dans <strong>Paramètres → Analyseur</strong>) sont affichés
<em>repliés</em> : une pièce jointe base64 en OBX-5, une longue note ou une
chaîne JSON <code>data</code> apparaît comme une puce compacte, par
exemple <code>⟨Base64 · 5.1 KB⟩</code>, tandis que les séparateurs et les
autres composants restent visibles. Le repli n'est qu'un affichage : le
message reste toujours complet, et l'enregistrement, la session, la
validation, l'arbre et la copie utilisent le texte entier.</p>
<ul>
	<li><strong>Développer :</strong> cliquer sur la puce, ou placer le
		curseur à côté et appuyer sur <kbd>Alt</kbd>+<kbd>Entrée</kbd>. Le
		survol montre les premiers caractères.</li>
	<li><strong>Replier à nouveau :</strong> clic droit → <em>Replier ce
		champ</em> sur une valeur longue, ou <em>Replier tous les champs
		longs</em>.</li>
	<li><strong>Tout à la fois :</strong> le badge <em>N repliés</em> de
		la barre d'état développe tout ; le menu contextuel propose les
		deux commandes.</li>
	<li>Une puce se déplace d'un bloc : les flèches la sautent et
		Retour arrière/Suppr la sélectionnent d'abord, elle n'est donc
		jamais supprimée à moitié. Copier une sélection copie le contenu
		complet.</li>
	<li><strong>Rechercher et Remplacer</strong> (<kbd>Ctrl</kbd>+<kbd>F</kbd>,
		<kbd>Ctrl</kbd>+<kbd>H</kbd>) portent sur le texte complet : un champ
		replié qui contient une occurrence se déplie, et l'occurrence est
		comptée, affichée et remplacée comme les autres.</li>
</ul>

<h3>Paramètres de l'éditeur</h3>
<p><strong>Édition → Paramètres → Éditeur</strong> (Ctrl+,) change l'apparence
et le comportement de l'éditeur : police et taille, largeur de tabulation,
retour à la ligne, espaces visibles, minimap, numéros de ligne, défilement
fluide, couleurs des crochets, surlignage des autres occurrences du mot sous
le curseur, liens cliquables, en-tête fixe au défilement (sticky scroll) et
source des suggestions de mots (ce message, tous les messages ouverts ou
aucune ; les suggestions de champs et de valeurs HL7 fonctionnent dans tous
les modes). Les changements s'appliquent immédiatement. Chaque onglet garde
son propre historique d'annulation et de rétablissement (Ctrl+Z, Ctrl+Y)
quand vous passez d'un onglet à l'autre.
Avec les liens cliquables activés, <kbd>Ctrl</kbd>+clic sur une adresse
http, https ou mailto, ou <em>Follow link</em> dans son survol, l'ouvre
dans votre navigateur ou votre client de messagerie ; tout autre type de
lien ne fait rien, pas plus qu'un lien mailto qui demande davantage que des
destinataires, un objet et un texte (un fichier à joindre, par exemple). Ailleurs dans l'application, dans À propos ou dans ce
manuel, les liens s'ouvrent de la même façon, d'un clic ou d'un clic du
milieu.</p>

<h3>Menu contextuel (clic droit)</h3>
${mockupContextMenu}
<p>Le menu regroupe les actions en trois sections :</p>
<ul>
	<li><strong>Navigation :</strong> Afficher le segment dans l'arbre
		(<kbd>Alt</kbd>+<kbd>T</kbd>; macOS <kbd>⌘⌥T</kbd>) - ouvre l'arbre et met en évidence
		le champ exact sous le curseur ; Développer / Replier pour les
		valeurs longues.</li>
	<li><strong>Presse-papiers :</strong> Copier le segment
		(<kbd>Alt</kbd>+<kbd>C</kbd>; macOS <kbd>⌘⌥C</kbd>), Copier le message complet (avec les
		champs développés), Copier le message tronqué (champs longs
		raccourcis, pour tenir dans un email ; les données du patient sont
		copiées telles quelles : anonymisez d'abord).</li>
</ul>
<p>L'éditeur, la barre d'onglets et l'arbre ont leurs propres menus.
Ailleurs, un clic droit ne fait rien : le menu du navigateur ne s'ouvre
jamais, pas même dans les champs de saisie, où Couper, Copier et Coller
se font avec <kbd>Ctrl</kbd>+<kbd>X</kbd>, <kbd>Ctrl</kbd>+<kbd>C</kbd> et
<kbd>Ctrl</kbd>+<kbd>V</kbd>.</p>

<div class="note">Les raccourcis natifs de Monaco (<kbd>Ctrl</kbd>+<kbd>F</kbd>
rechercher, <kbd>Ctrl</kbd>+<kbd>H</kbd> remplacer, <kbd>Ctrl</kbd>+<kbd>Z</kbd>
annuler, <kbd>Ctrl</kbd>+<kbd>D</kbd> multi-curseur) fonctionnent tous
comme prévu dans l'éditeur.</div>
`,
};

export const treeSection: ManualSection = {
	id: 'tree-view',
	heading: 'Arborescence et Inspecteur de champ',
	body: `
<p>L'arbre à gauche reflète la hiérarchie du message HL7 :
<strong>segments</strong> → <strong>champs</strong> →
<strong>composants</strong> ; un champ répété liste chaque répétition
(<code>PID-3(1)</code>, <code>PID-3(2)</code>) avec ses composants. Affichez-le ou masquez-le avec
<kbd>Ctrl</kbd>+<kbd>B</kbd> ou <strong>Affichage → Structure du
message</strong>.</p>

<h3>Naviguer entre l'arbre et l'éditeur</h3>
<ul>
	<li><strong>Éditeur → Arbre :</strong> clic droit sur un champ dans
		Monaco, puis <em>Afficher le segment dans l'arbre</em>. L'arbre
		développe le segment, sélectionne le champ exact (jusqu'au niveau
		du composant) et le fait défiler jusqu'à le rendre visible.</li>
	<li><strong>Arbre → Éditeur :</strong> clic droit sur un nœud de
		l'arbre, puis <em>Afficher dans l'éditeur</em>. Monaco saute à la
		ligne, place le curseur dans la bonne colonne et sélectionne la
		plage du champ.</li>
</ul>

<p>Les lignes vides entre les segments ne faussent pas les sauts. Dans
l'arbre, <kbd>↑</kbd>/<kbd>↓</kbd> déplacent la sélection, <kbd>→</kbd>
développe un nœud et <kbd>←</kbd> le replie ou remonte au parent ;
<kbd>Début</kbd>/<kbd>Fin</kbd> et <kbd>Pg préc</kbd>/<kbd>Pg suiv</kbd>
sautent. Pendant l'édition, l'arbre garde ce que vous avez développé et
sélectionné, et l'Inspecteur de champ affiche la valeur actuelle.</p>

<h3>Panneau Inspecteur de champ</h3>
<p>Cliquez sur l'icône <strong>ⓘ</strong> dans l'en-tête du panneau de
l'arbre (ou <strong>Affichage → Inspecteur de champ</strong>) pour
afficher les métadonnées issues du schéma pour le nœud sélectionné :</p>
<ul>
	<li>Position HL7 (p. ex. <code>PID-5</code>) et nom canonique
		(Patient Name)</li>
	<li>Type de données (XPN, CX, ST, ...), longueur max., indicateurs
		obligatoire/répétable, description</li>
	<li>Valeur actuelle et longueur ; un bouton <em>Voir la valeur
		complète</em> pour les champs longs que l'éditeur affiche repliés
		(le bouton rouge <code>{...}</code> sur la ligne du champ dans
		l'arbre fait de même) et pour un segment long, dont la ligne ne
		montre que les 80 premiers caractères ; la longueur indiquée est
		celle de la valeur entière</li>
</ul>
<p>La valeur complète s'ouvre dans une fenêtre à part. Une très grande
valeur (un PDF intégré, par exemple) affiche ses 65 536 premiers
caractères et sa longueur totale ; <em>Copier dans le presse-papiers</em>
copie tout de même la valeur entière.</p>
<p>Les segments inconnus (Z-segments ou codes personnalisés hors
standard) affichent <em>Non standard HL7</em> mais restent entièrement
modifiables.</p>

<h3>Rechercher dans l'arbre</h3>
<p>La zone de recherche en haut de l'arbre porte sur le <strong>type de
segment</strong> (<code>PID</code>), le <strong>nom de champ du
schéma</strong> (<code>Patient Name</code>) et la <strong>valeur du
champ</strong> — y compris les champs des segments que vous n'avez pas
encore développés. Appuyez sur
<kbd>Enter</kbd>/<kbd>Shift</kbd>+<kbd>Enter</kbd> pour parcourir les
résultats, sur <kbd>Esc</kbd> pour effacer, et sur
<kbd>Ctrl</kbd>+<kbd>F</kbd> quand l'arbre a le focus pour atteindre la
zone de recherche. Cliquer sur un résultat développe le segment,
sélectionne le champ et le fait défiler jusqu'à le rendre visible.</p>
<p class="note">La recherche dans l'arbre fonctionne sur les messages
HL7 v2. Pour les ressources FHIR, utilisez le filtre propre au
visualiseur de Bundle ou le <kbd>Ctrl</kbd>+<kbd>F</kbd> de
l'éditeur.</p>

<h3>Grille des segments</h3>
<p>Un message de résultats peut contenir des dizaines d'OBX ; l'arbre les
montre un nœud à la fois. <strong>Affichage → Grille des segments</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd>), ou <em>Afficher tous les
OBX en tableau</em> dans le menu contextuel d'un segment, ouvre un panneau
en bas qui présente toutes les occurrences d'un type de segment sous forme
de tableau : une ligne par occurrence, une colonne par champ renseigné
dans au moins l'une d'elles, avec la position et le nom du champ dans la
version HL7 du message. Les valeurs codées affichent leur signification
sous le code, comme dans l'arbre ; les valeurs longues sont coupées par
des points de suspension. Choisissez un autre segment dans la liste
(chacun indique son nombre d'occurrences), tapez dans <em>Filtrer les
lignes</em> pour ne garder que les lignes contenant un texte, et cliquez
sur une cellule pour sélectionner ce champ dans l'éditeur. La grille est
en lecture seule et suit le message au fil des modifications.</p>

<h3>Lire un message en clair</h3>
<p><strong>Affichage → Interprétation</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>) ouvre un panneau en bas qui
lit le message HL7 v2 sous forme de phrases, un bloc par segment :
<em>Patient DOE, JOHN Q, Male, date de naissance 1980-01-01, identifiants
123456 (Medical record number).</em> — <em>Glucose (GLU) : 98 mg/dL, Above
high normal, statut Final results.</em> Noms, dates, lieux, identifiants
et valeurs codées sont écrits de façon lisible, les codes avec leur
signification tirée des tables de valeurs. MSH, EVN, PID, NK1, PV1, ORC,
OBR, OBX, AL1, DG1 et NTE ont leur propre formulation ; tout autre
segment, Z-segments compris, est lu champ par champ avec les noms de
champs de la version HL7 du message. Chaque valeur est un lien : un clic
sélectionne ce champ (ou cette répétition) dans l'éditeur, un clic sur
l'étiquette du segment mène au segment. Les phrases suivent la langue de
l'interface et le message au fil des modifications ; les significations
viennent des tables HL7 et restent en anglais. Les valeurs longues (un PDF
intégré dans OBX-5) sont coupées ; l'éditeur les garde entières.</p>

<h3>La liste des messages</h3>
<p>Les journaux des moteurs d'intégration, les fichiers de lot FHS/BHS,
les exports et les captures MLLP contiennent de nombreux messages dans un
seul texte. <strong>Affichage → Messages</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>) ouvre un panneau en bas
avec une ligne par message : numéro, ligne, date et heure (MSH-7 en clair,
tel qu'écrit dans l'infobulle), type (MSH-9), ID de contrôle (MSH-10),
émetteur (MSH-3 / MSH-4), ID patient (PID-3) et patient (PID-5,
<em>NOM, Prénom</em>), la ligne de journal qui accompagne le message quand
le fichier en a, et un ⚠ pour un en-tête illisible ou pour un message
dont le MSH-18 indique un autre jeu de caractères que celui dans lequel
le fichier a été lu. Les enveloppes de lot (FHS, BHS, BTS, FTS, avec
leur date, l'ID du lot ou le nombre de messages déclaré) et le texte
entre les messages (<em>⋯ 3 lignes de texte</em>) ont leurs propres
lignes, à leur place dans le fichier. Seules les lignes visibles sont
dessinées : une liste de dizaines de milliers de messages défile comme
une courte.</p>
<p>Le panneau s'ouvre de lui-même quand vous ouvrez un fichier d'au moins
deux messages ; <strong>Paramètres → Analyseur</strong> permet de le
désactiver. Coller, modifier et restaurer la session ne l'ouvrent jamais :
la barre d'état affiche alors <em>3 messages</em>, ou <em>Message 2 sur
3</em> quand le curseur est dans un message, et un clic ouvre ou ferme le
panneau.</p>
<ul>
	<li><strong>Aller à un message :</strong> un clic sélectionne sa ligne
		MSH dans l'éditeur, au milieu de la vue, et son MSH dans l'arbre.
		<kbd>↑</kbd>/<kbd>↓</kbd>, <kbd>Début</kbd>/<kbd>Fin</kbd> et
		<kbd>Pg préc</kbd>/<kbd>Pg suiv</kbd> déplacent la ligne active et
		l'éditeur suit dès que vous vous arrêtez ; <kbd>Entrée</kbd> va au
		message et donne le clavier à l'éditeur. Déplacer le curseur dans
		l'éditeur sélectionne son message dans la liste. <strong>Affichage → Message
		suivant</strong> (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Pg suiv</kbd>)
		et <strong>Message précédent</strong>
		(<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Pg préc</kbd>) vont au message
		après ou avant celui du curseur, que le panneau soit ouvert ou
		non.</li>
	<li><strong>Un message seul :</strong> un double clic,
		<kbd>Alt</kbd>+<kbd>Entrée</kbd> ou <em>Ouvrir dans un nouvel
		onglet</em> dans le menu contextuel de la ligne ouvre le message dans
		un onglet à lui, nommé d'après le fichier et le message
		(<code>log.hl7 · #12 ORU^R01</code>), où chaque outil le traite comme
		n'importe quel message. L'onglet garde le jeu de caractères du
		fichier, si bien qu'Enregistrer sous l'écrit dans ce jeu ; ses
		modifications ne reviennent pas dans le fichier. <em>Copier le
		message</em> le place dans le presse-papiers.</li>
	<li><strong>Rechercher :</strong> tapez dans <em>Rechercher dans les
		messages</em> pour ne garder que les messages qui contiennent un
		texte, dans le message ou dans sa ligne de journal, sans tenir
		compte des majuscules. Pendant une recherche, les enveloppes et les
		lignes de texte sont masquées. <kbd>Ctrl</kbd>+<kbd>F</kbd> dans le
		panneau mène à la zone de recherche ; <kbd>Esc</kbd> la vide et,
		si elle est déjà vide, ramène à l'éditeur.</li>
	<li><strong>Filtrer par champ :</strong> <em>+ Condition</em> ajoute une
		condition : un champ, une comparaison et une valeur, comme
		<code>PID-8 = F</code> (voir <em>Conditions</em> plus bas). Choisissez
		si un message doit remplir <em>Toutes les conditions</em> ou <em>Au
		moins une condition</em> ; <em>Aa</em> fait compter les majuscules
		dans cette condition. Une condition encore sans valeur attend ; un
		champ mal écrit est signalé. Un clic droit sur une cellule, puis
		<em>Filtrer sur cette valeur</em>, ajoute une condition sur son
		champ : sur un ID patient, tous les messages de ce patient. Le filtre
		est écrit sous les conditions, comme <code>PID-8 = F and MSH-9 ^=
		ORU</code> ; <em>Copier le filtre</em> le copie.</li>
	<li><strong>Colonnes :</strong> le menu <em>Colonnes</em> masque et
		affiche des colonnes (aussi destinataire, version et nombre de
		segments), les déplace et ajoute une colonne pour n'importe quel champ
		(<code>OBR-4</code>, <code>PV1-19</code>), dont l'en-tête donne le nom
		du champ dans la version HL7 du premier message. <em>+2</em> après une
		valeur indique que le message contient deux autres valeurs de ce champ
		(autres répétitions ou segments). Faites glisser le bord d'un en-tête
		pour élargir ou rétrécir une colonne. Les colonnes, leur ordre et
		leurs largeurs sont conservés pour tous les fichiers et après un
		redémarrage ; la recherche, les conditions et l'ordre des lignes
		appartiennent à chaque onglet.</li>
	<li><strong>Trier :</strong> cliquez sur un en-tête pour trier les lignes
		selon cette colonne, à nouveau pour inverser ; cliquez sur <em>#</em>
		pour revenir à l'ordre du fichier. Les lignes de même valeur gardent
		leur ordre dans le fichier et les valeurs vides viennent en dernier.
		MSH-7 et les champs de date se trient comme des dates, les nombres
		comme des nombres. Tant que les lignes sont filtrées ou dans un autre
		ordre que celui du fichier, les enveloppes et les lignes de texte sont
		masquées.</li>
	<li><strong>Enregistrer et exporter :</strong> le menu
		<em>Exporter</em> au-dessus des lignes, et le menu contextuel d'une
		ligne, proposent deux choses. <em>Enregistrer les messages affichés
		dans un nouveau fichier</em> écrit les messages que la liste affiche,
		dans l'ordre affiché, chacun tel qu'il est dans le texte, de son MSH à
		son dernier segment, terminé par la fin de ligne qu'utilisent les
		messages (CR, CR LF ou LF). Les lignes et préfixes de journal, le
		texte entre les messages et les enveloppes de lot restent dehors : un
		BTS compterait des messages que le nouveau fichier ne contient pas.
		Sans recherche ni condition, tous les messages sont enregistrés : un
		journal devient un fichier de messages seuls. Un message dont l'en-tête
		est illisible est enregistré tel qu'il est écrit, car la liste le
		compte parmi les messages ; une condition sur un champ lit ses champs
		comme vides, donc <code>MSH-10 != ""</code> l'écarte. Le fichier est
		écrit dans le jeu de caractères dans lequel l'onglet serait enregistré,
		et vous pouvez l'ouvrir ensuite. <em>Exporter la liste en CSV</em>
		écrit les lignes affichées avec les colonnes affichées, dans leur
		ordre, avec les en-têtes du panneau (une colonne de champ avec son
		chemin et son nom). Chaque cellule contient la valeur entière, non
		coupée comme dans le panneau : une colonne de champ sa première
		valeur, MSH-7 tel qu'il est écrit, ⚠ la raison du signalement. Dans
		l'ordre du fichier, les lignes d'enveloppe et de texte y sont aussi,
		telles qu'elles sont écrites. Après les lignes, au-delà d'une ligne
		vide, la recherche et le filtre (<code>Filtre, PID-8 = F and MSH-9 ^=
		ORU</code>). Le fichier est en UTF-8 avec la marque dont les tableurs
		ont besoin pour lire les lettres accentuées, et une valeur qu'un
		tableur prendrait pour une formule (commençant par <code>=</code>,
		<code>+</code>, <code>-</code> ou <code>@</code>) reçoit une
		apostrophe devant. Si le texte a changé depuis la création de la
		liste, il est d'abord analysé : c'est le texte tel qu'il est
		maintenant qui est écrit. Les deux sont indisponibles tant qu'aucune
		ligne n'est affichée.</li>
	<li><strong>Après une modification</strong>, la liste signale que
		<em>le texte a changé depuis la création de la liste</em> jusqu'à
		ce que le texte soit analysé de nouveau, ce que l'auto-analyse fait
		d'elle-même. Si elle est désactivée, appuyez sur
		<em>Actualiser</em> ou sur <kbd>F6</kbd>.</li>
</ul>
<p><strong>Conditions.</strong> Un champ s'écrit comme dans l'arbre :
<code>PID-8</code>, <code>PID-3(2)</code> pour sa deuxième répétition,
<code>MSH-9.1</code> pour un composant, <code>PID-5.1.1</code> pour un
sous-composant (majuscules ou non). Comment chaque comparaison lit une
valeur :</p>
<ul>
	<li><em>est égal à</em> (<code>=</code>) compare la valeur entière :
		<code>MSH-9 = ORU^R01</code> ne trouve pas un message dont MSH-9 vaut
		<code>ORU^R01^ORU_R01</code>. Utilisez <code>MSH-9 ^= ORU^R01</code>
		(<em>commence par</em>) ou <code>MSH-9.1 = ORU</code>.</li>
	<li><em>contient</em> (<code>~</code>), <em>commence par</em>
		(<code>^=</code>), <em>est l'un de</em> (<code>in</code>, valeurs
		séparées par des virgules : <code>MSH-9.1 in ADT,ORU</code>), <em>est
		vide</em> (<code>= ""</code>).</li>
	<li><em>est différent de</em>, <em>ne contient pas</em> et <em>n'est pas
		vide</em> sont le contraire des comparaisons positives :
		<code>PID-8 != F</code> garde tout message dont aucun PID-8 ne vaut
		<code>F</code>, y compris les messages sans PID.</li>
	<li>Une condition est remplie quand un segment de ce type et une
		répétition, quels qu'ils soient, correspondent (sauf si une répétition
		est indiquée) ; un champ absent est vide. Les valeurs se comparent
		telles qu'elles se lisent, échappements résolus
		(<code>O\\T\\BRIEN</code> contient <code>&amp;</code>), sans tenir
		compte des majuscules tant que <em>Aa</em> est éteint. Écrivez
		<code>^</code>, <code>~</code> et <code>&amp;</code> entre composants,
		répétitions et sous-composants : dans un message qui déclare d'autres
		séparateurs, ils valent pour les siens.</li>
	<li><code>&gt;</code>, <code>&gt;=</code>, <code>&lt;</code> et
		<code>&lt;=</code> (<em>après</em>, <em>à partir de</em>,
		<em>avant</em>, <em>jusqu'à</em>) comparent selon le type du champ dans
		la version du message. Une date ou une heure est coupée à la longueur
		de la valeur cherchée : <code>MSH-7 &lt;= 20260302</code> comprend
		tout le 2 mars ; <code>2026-03-02</code> et
		<code>2026-03-02T10:15</code> se lisent comme des dates HL7, et le
		fuseau horaire est ignoré. Un nombre se compare comme un nombre, sans
		le couper : <code>OBX-5 &lt; 20</code> ne comprend pas
		<code>100</code>. Toute autre valeur se compare comme un nombre si les
		deux en sont, sinon comme du texte. Une valeur vide ou absente n'est
		dans aucun intervalle.</li>
</ul>
<p>Dans le filtre écrit, <code>[Aa]</code> après le champ indique que les
majuscules comptent (<code>PID-5.1 [Aa] = ROSSI</code>), et une valeur
avec des espaces au début ou à la fin est entre guillemets.</p>
<p><strong>Un message à la fois.</strong> Le journal d'un moteur
d'intégration dont la première ligne n'est pas un en-tête (MSH, FHS ou
BHS), et tout texte de plusieurs messages de plus de 16 Mo, n'est pas
analysé d'un bloc : l'analyse s'arrêterait à la première ligne, ou
porterait l'application à plusieurs Go de mémoire. L'arbre, l'Inspecteur
de champ, la Grille des segments, l'Interprétation, la validation
(<kbd>F6</kbd>), la barre d'état, le panneau Communication et les outils
qui travaillent sur le message (Copier le message complet, Copier le
message tronqué, Exporter JSON et CSV, Anonymiser) prennent le <em>message
courant</em> : celui où se trouve le curseur, ou celui choisi dans la
liste. Une barre dans la marge de l'éditeur marque ses lignes, la barre
d'état indique <em>Message 2 sur 3</em>, son numéro ressort dans la liste
et les boîtes de dialogue des outils le nomment. Quand le curseur passe
dans un autre message, ils le suivent après une courte pause ; sur une
ligne entre deux messages, le message courant ne change pas. Enregistrer,
Enregistrer sous, Rechercher et remplacer et Comparer travaillent sur tout
le texte. Un tel fichier s'ouvre sans la note de fichier non analysé ; un
message dont l'en-tête est illisible n'a pas d'arbre, et sa ligne dit
pourquoi. Au-delà de 16 Mo, l'analyse automatique attend au moins deux
secondes après la dernière frappe, car chaque analyse relit tout le
texte.</p>
<p>Où un message commence et finit :</p>
<ul>
	<li>Une ligne qui commence par <code>MSH</code>, après les octets de
		trame MLLP et les blancs, ouvre un message ; c'est aussi le cas de
		<code>MSH|^~\\&amp;|…</code> après un horodatage de journal sur la
		même ligne, comme dans <code>2026-03-02 10:15:04,010 INFO Received:
		MSH|^~\\&amp;|…</code>. Le texte qui précède est la ligne de journal
		du message, de même que la ligne juste avant un message qui n'en a
		pas. <code>MSH|</code> dans un champ n'ouvre rien, pas plus qu'un
		<code>msh|</code> en minuscules.</li>
	<li>Un message va jusqu'à son dernier segment : les lignes
		intermédiaires qui ne sont pas des segments restent dans le message
		(la validation les signale), celles d'après sont du texte entre les
		messages.</li>
	<li>Chaque message est lu avec les délimiteurs que déclare son propre
		MSH. Le fichier est lu dans un seul jeu de caractères : un message
		dont le MSH-18 en indique un autre est signalé, pas relu.</li>
</ul>
<p class="note">Non reconnus : les fins de segment écrites en texte
(<code>&lt;CR&gt;</code>, <code>\\r</code>), les messages dans des exports
JSON ou XML, les segments indentés, les lignes de journal coupées par le
logger, les fichiers de capture binaires (enregistrez d'abord le flux TCP
en données brutes) et une longueur de message écrite juste avant
<code>MSH</code> (les dix chiffres de certaines configurations Cloverleaf).
Si un fichier n'est pas découpé comme il le devrait, mettez chaque
message sur ses propres lignes, commençant par <code>MSH</code>. Un texte de plusieurs
messages qui commence par un en-tête et ne dépasse pas 16 Mo est toujours
lu comme un seul message par l'arbre et la validation : chaque MSH après
le premier est signalé comme STRUCT-004. Ouvrez un message de la liste
dans un nouvel onglet pour le voir analysé seul.</p>

<h3>Comparer deux messages</h3>
<p><strong>Outils → Comparer les messages…</strong> ouvre un diff côte à
côte de deux onglets ouverts, avec coloration syntaxique HL7. Choisissez
gauche/droite dans les listes déroulantes, utilisez le bouton ⇆ pour
inverser les côtés, appuyez sur <kbd>Esc</kbd> pour fermer. Au moins deux
onglets doivent être ouverts.</p>

<h3>Champs codés : ce que signifie un code</h3>
<p>BridgeLab embarque les tables de valeurs HL7 — 394 tables, environ
5 000 codes — et sait de quelle table chaque champ et composant codé
tire ses valeurs, par version. Une valeur codée est expliquée partout où
vous la rencontrez : l'arbre affiche la signification à côté de la
valeur (<code>M — Male</code>, <code>ADT — ADT message</code>,
<code>F — Final results</code>), le survol du champ dans l'éditeur la
rappelle, et l'auto-complétion dans un champ codé propose toutes les
valeurs de sa table. Les composants sont couverts aussi : MSH-9.2 est
expliqué par la table des événements, PID-3.5 par celle des types
d'identifiant.</p>
<p>L'Inspecteur de champ liste la table entière du champ ou du composant
sélectionné et met en évidence la valeur actuelle. Qu'une valeur hors
table soit un problème dépend du type de donnée, et l'inspecteur indique
dans quel cas vous êtes : un champ <code>ID</code> tire ses valeurs
d'une table définie par HL7 (<em>Valeurs autorisées</em>) et une valeur
absente est non standard — un avertissement s'affiche ; un champ
<code>IS</code> tire les siennes d'une table définie par l'utilisateur
(<em>Valeurs suggérées</em>), où chaque site ajoute ses propres codes et
où l'absence ne signifie rien. Certaines tables utilisateur n'ont aucune
valeur standard (IN1-2 Insurance Plan ID) : ces champs n'affichent pas
de liste.</p>
<p class="note">La table utilisée par un champ suit la version HL7
déclarée ; le contenu des tables est un jeu unique pour toutes les
versions, tel que la source amont le fournit. Un code ajouté dans une
version ultérieure est donc accepté pour une version antérieure.</p>

<h3>Arbre guidé par le schéma</h3>
<p><strong>Affichage → Afficher les champs du standard</strong> insère
des lignes fictives (placeholders) pour chaque champ défini par le
standard HL7 mais <em>absent</em> du message. Ces lignes apparaissent
estompées et en italique - elles permettent de voir facilement quels
champs vous <em>pourriez</em> ajouter, mais on ne peut pas y naviguer
dans l'éditeur (elles n'ont pas encore de position physique).</p>

<h3>Redimensionner les panneaux</h3>
<p>Faites glisser le séparateur vertical entre l'arbre et l'éditeur pour
les redimensionner ; faites glisser le séparateur horizontal au-dessus de
l'Inspecteur de champ pour modifier sa hauteur. Les deux dimensions sont
conservées d'un redémarrage à l'autre.</p>

<h3>Structure standard complète</h3>
<p>Avec <strong>Affichage → Afficher les champs du standard</strong> activé,
l'arbre montre aussi les segments que le standard définit pour le type de
message mais absents du message — lignes grisées à leur position standard,
annotées avec le groupe, la cardinalité et le statut de choix. Développez-les
pour parcourir la liste complète des champs jusqu'aux composants des types
composés (ex. OBX-16 → composants XCN). <strong>Clic droit sur un segment
grisé → Insérer le segment</strong> pour ajouter son squelette au message à
la position standard, avec les séparateurs jusqu'au dernier champ
obligatoire. Le squelette utilise les séparateurs du message, et
<kbd>Ctrl</kbd>+<kbd>Z</kbd> le retire.</p>
`,
};
