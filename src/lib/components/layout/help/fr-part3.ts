import type { ManualSection } from '../helpContent';

export const schemaExportSection: ManualSection = {
	id: 'schema-export',
	heading: 'Export de schéma (XSD)',
	body: `
<p>Besoin d'un XSD décrivant un message HL7 v2 pour un pipeline basé sur
XML, une intégration contract-first, ou simplement à charger dans un
outil tiers ? Ouvrez <strong>Outils → Exporter le schéma du message au
format XSD…</strong> — choisissez une version HL7 et un type de message,
prévisualisez le schéma généré et enregistrez-le en un clic.</p>

<h3>Ce que vous obtenez</h3>
<p>Un XSD autonome qui suit la structure des éléments de HL7 v2.xml
(segments, champs et composants nommés comme dans v2.xml), sous la forme
sans espace de noms qu'utilisent Astraia et les outils similaires : le
schéma ne déclare pas de <code>targetNamespace</code>, donc une instance
ne doit pas porter l'espace de noms v2.xml
(<code>urn:hl7-org:v2xml</code>) pour être valide.</p>
<ul>
	<li>Un élément racine par message (p. ex. <code>ADT_A01</code>) avec
		un type complexe inline listant les segments et groupes de
		segments dans l'ordre.</li>
	<li>Chaque segment déclaré comme <code>xsd:complexType</code> de
		premier niveau (<code>MSH</code>, <code>PID</code>, <code>OBX</code>, …)
		avec chaque champ typé selon la référence de type de données HL7
		(<code>XPN</code>, <code>CX</code>, <code>HD</code>, …).</li>
	<li>Les types de données composites développés en leurs composants,
		les types primitifs (<code>ST</code>, <code>ID</code>, <code>NM</code>, …)
		émis comme restrictions <code>xsd:simpleType</code> de
		<code>xsd:string</code>.</li>
	<li>Cardinalité préservée : <code>minOccurs="0"</code> pour les
		champs optionnels, <code>maxOccurs="unbounded"</code> pour les
		champs répétables.</li>
	<li>Les groupes comme <code>ORM_O01.ORDER_DETAIL</code> rendus selon
		la convention de nommage <code>MESSAGE.GROUP</code> ; les blocs de
		choix définis par HL7 (<code>OBR | RQD | RQ1 | RXO | ODS | ODT</code>)
		émis comme <code>xsd:choice</code>.</li>
	<li>Compilation garantie sous les processeurs de schéma stricts — les
		rares structures HL7 dont la définition viole la règle Unique
		Particle Attribution de XSD sont émises comme un choix assoupli et
		annoté.</li>
</ul>

<h3>Actions</h3>
<ul>
	<li><strong>Copier</strong> — copie le XSD dans le presse-papiers,
		pratique pour le coller dans un éditeur ou un chat.</li>
	<li><strong>Enregistrer sous…</strong> — ouvre la boîte de dialogue
		de fichiers du système avec <code>{MESSAGE}.xsd</code> comme nom
		par défaut.</li>
</ul>

<h3>Couverture et éditions</h3>
<p>Dix versions HL7 sont livrées complètes : <strong>2.1, 2.2, 2.3,
2.3.1, 2.4, 2.5, 2.5.1, 2.6, 2.7 et 2.7.1</strong> — 2&nbsp;320
structures de message sélectionnables dans la liste déroulante des
versions.</p>
<p>HL7 v2.7.1 est une version de correction technique de la 2.7 et
reprend les mêmes définitions de message : elle est donc marquée
<strong>(= v2.7)</strong> dans la liste et exporte depuis le catalogue
2.7.</p>
<p>L'édition gratuite exporte quatre types de message très utilisés en
HL7 v2.5, couvrant entièrement le workflow typique de débogage MLLP :</p>
<ul>
	<li><strong>ADT^A01</strong> — Admit / Visit Notification</li>
	<li><strong>ADT^A40</strong> — Merge Patient (Patient Identifier
		List)</li>
	<li><strong>ORM^O01</strong> — Order Message</li>
	<li><strong>ORU^R01</strong> — Unsolicited Observation Result</li>
</ul>
<p>Tout autre type de message, ou toute autre version HL7, est marqué
<strong>(PRO)</strong> dans la liste déroulante et nécessite une licence
Professional (ou un essai actif). Si vous tentez d'exporter une entrée
réservée, BridgeLab affiche une invite de mise à niveau pointant vers
<strong>Aide → Acheter une licence</strong> (la page des tarifs) ou
<strong>Aide → Activer la licence</strong>.</p>

<h3>Note sur les licences</h3>
<p>BridgeLab ne redistribue aucun fichier XSD couvert par le copyright
HL7. Les métadonnées de schéma sont reconstruites à partir des
spécifications publiques HL7 v2. HL7® est le standard source et le
résultat est une œuvre dérivée à des fins d'interopérabilité. Les
fichiers générés n'ont pas d'en-tête de commentaire ; ajoutez votre
propre mention si votre politique l'exige.</p>

<div class="info">Cible idéale : Astraia et les applications
d'intégration similaires qui acceptent des définitions XSD écrites à la
main pour les types de message que le moteur ne connaît pas nativement.
Exportez une fois, déposez dans le moteur, passez à la suite.</div>
`,
};

export const fhirSection: ManualSection = {
	id: 'fhir',
	heading: 'Prise en charge FHIR',
	body: `
<p>BridgeLab détecte automatiquement les ressources FHIR lorsque vous
collez ou ouvrez un fichier dont le premier caractère non blanc est
<code>{</code> et qui contient <code>"resourceType"</code>. L'arbre
bascule vers une vue spécifique FHIR montrant la hiérarchie de la
ressource sous forme de chemins JSON.</p>

<p>Un autre JSON (un tableau, ou un objet sans <code>"resourceType"</code>)
est signalé comme n'étant pas une ressource FHIR ; un JSON illisible est
signalé avec la ligne et la colonne où il s'interrompt. Un texte qui commence par
<code>{</code> ou <code>[</code> n'est lu comme du HL7 v2 que s'il contient
un en-tête de message hors des chaînes entre guillemets : le journal d'un
moteur d'intégration dont les lignes commencent par un horodatage entre
crochets ou entre accolades (<code>[2026/03/02 08:00:07] …</code>) est lu
comme le journal de tout autre moteur, tandis qu'une ressource qui contient
un message collé dans une chaîne reste du JSON, même quand la barre oblique
inverse ou les sauts de ligne du message ne sont pas échappés.</p>

<h3>Formats pris en charge</h3>
<ul>
	<li><strong>JSON</strong> - Patient, Observation, Bundle, DiagnosticReport,
		MedicationRequest et toute autre ressource FHIR R4/R5. La validation
		suit FHIR R4 : une ressource R5 s'ouvre, se parcourt et s'interroge en
		FHIRPath, mais les éléments modifiés en R5 sont signalés selon R4.</li>
	<li><strong>XML</strong> - les mêmes ressources en encodage XML
		(<code>&lt;Patient xmlns="http://hl7.org/fhir"&gt;</code>).</li>
</ul>

<h3>Visualiseur de Bundle (Pro)</h3>
<p><strong>Outils → Visualiseur de Bundle FHIR</strong> ouvre une vue à
deux panneaux lorsque le message actif est un Bundle :</p>
<ul>
	<li><strong>Panneau gauche :</strong> liste des entrées avec type de
		ressource, nom d'affichage (p. ex. nom du Patient, code de
		l'Observation), méthode de la requête et nombre de références que
		fait l'entrée.</li>
	<li><strong>Panneau droit :</strong> l'entrée sélectionnée — ses
		détails, les références qu'elle fait (chacune un lien qui mène à
		l'entrée cible), les entrées qui la référencent et son JSON
		brut.</li>
</ul>
<p>Les <strong>références pendantes</strong> (pointant vers des entrées
absentes du Bundle) portent un badge <em>orpheline</em> et sont comptées
dans l'en-tête. Une référence <code>#id</code> à une ressource contenue
dans l'entrée n'en est pas une.</p>
<p>Le bouton <strong>Liste / Graphe</strong> bascule vers un graphe de
références : chaque entrée est un nœud (coloré selon le type de
ressource), chaque <code>reference</code> une flèche orientée. Cliquez
sur un nœud pour le sélectionner — le panneau de détail suit. Disponible
jusqu'à 150 entrées ; les bundles plus grands utilisent la liste.</p>

<h3>Évaluateur FHIRPath (Pro)</h3>
<p><kbd>Ctrl</kbd>+<kbd>P</kbd> ou <strong>Outils → Évaluateur FHIRPath</strong>
ouvre une console interactive où vous saisissez des expressions FHIRPath
sur la ressource courante.</p>
<p>L'évaluateur implémente le langage FHIRPath 2.0 : l'ensemble complet
des opérateurs avec la précédence et la logique ternaire de la
spécification, et environ soixante-dix fonctions.</p>
<ul>
	<li><strong>Navigation :</strong> <code>Patient.name.family</code>,
		<code>Bundle.entry.resource</code> ; les éléments de choix
		s'atteignent par leur nom de base —
		<code>Observation.value</code> trouve
		<code>valueQuantity</code>. <code>ofType()</code>, <code>is</code> et
		<code>as</code> sur un élément à choix suivent le type écrit dans son
		nom : <code>Observation.effective.ofType(dateTime)</code> trouve
		<code>effectiveDateTime</code> même s'il ne contient qu'un jour.
		Ailleurs, le type est déduit de la valeur JSON</li>
	<li><strong>Indexation :</strong> <code>Patient.name[0].given</code></li>
	<li><strong>Filtres et projection :</strong> <code>where()</code>,
		<code>select()</code>, <code>repeat()</code>,
		<code>ofType()</code>, avec <code>$this</code> et
		<code>$index</code> disponibles à l'intérieur</li>
	<li><strong>Collections :</strong> <code>count()</code>,
		<code>first()</code>, <code>last()</code>, <code>tail()</code>,
		<code>skip()</code>, <code>take()</code>, <code>distinct()</code>,
		<code>sort()</code>, <code>union()</code>, <code>combine()</code>,
		<code>intersect()</code>, <code>exclude()</code>,
		<code>aggregate()</code></li>
	<li><strong>Logique :</strong> <code>and</code>, <code>or</code>,
		<code>xor</code>, <code>implies</code>, <code>not()</code>,
		<code>exists()</code>, <code>all()</code>, <code>iif()</code> —
		la collection vide jouant le rôle de valeur « inconnue »</li>
	<li><strong>Chaînes :</strong> <code>substring()</code>,
		<code>matches()</code>, <code>replace()</code>,
		<code>split()</code>, <code>join()</code>, <code>encode()</code>,
		<code>escape()</code> et apparentées</li>
	<li><strong>Dates et quantités :</strong> littéraux à précision
		partielle (<code>@2015</code>,
		<code>@2015-02-04T14:34:28+10:00</code>), arithmétique de durées
		(<code>Patient.birthDate + 18 years</code>) et conversion d'unités
		au sein d'une même dimension
		(<code>4 'g' = 4000 'mg'</code>) ; <code>lowBoundary()</code>,
		<code>highBoundary()</code> et <code>precision()</code> donnent
		l'intervalle que couvre une date ou un nombre décimal, et la
		précision avec laquelle la valeur est écrite. Les décimaux gardent
		les chiffres avec lesquels ils sont écrits, aussi dans les calculs,
		avec <code>round()</code> et avec <code>toDecimal()</code> (<code>6.30 + 1.00</code> donne
		<code>7.30</code>), et les résultats les affichent ainsi. Un
		quotient garde tous ses chiffres quand il se termine
		(<code>0.3 / 0.1</code> donne <code>3.0</code>, <code>6.30 / 2</code>
		donne <code>3.15</code>), de même qu'une quantité convertie dans une
		autre unité (<code>500 'g'</code> font <code>0.500 'kg'</code>). Un
		quotient qui ne se termine jamais, comme <code>1 / 3</code> ou des
		minutes en heures, est arrondi comme le fait la virgule flottante, à
		environ 16 chiffres, et il est vide quand une valeur a plus de
		chiffres que cela. Pour un
		décimal qu'une ressource écrit avec un exposant, un cas que la
		spécification laisse ouvert, <code>toString()</code> écrit la
		valeur sans exposant et <code>precision()</code> compte les
		décimales de cette forme : <code>9.5e2</code> donne
		<code>950</code> et 0, <code>1.5E-3</code> donne
		<code>0.0015</code> et 4. Ses bornes suivent en revanche les
		chiffres écrits : celles de <code>9.5e2</code> sont 945 et
		955</li>
	<li><strong>Extensions FHIR :</strong> <code>extension(url)</code>,
		<code>hasValue()</code> et <code>resolve()</code>, qui suit une
		Reference vers une ressource contained ou du Bundle</li>
	<li><strong>Débogage :</strong> <code>trace('libellé')</code> laisse
		passer son entrée et affiche les valeurs sous le résultat, pour
		voir ce qu'un chemin long produit à mi-parcours</li>
</ul>
<p>Comparer des valeurs de précision différente renvoie la collection
vide plutôt qu'une supposition :
<code>@2015-02-04 = @2015-02</code> n'est ni vrai ni faux, car la
seconde valeur pourrait être ce jour-là ou un autre du même mois.</p>
<p>Les dernières expressions évaluées apparaissent comme boutons
<em>Récentes</em> à côté des exemples (quatre au plus, jusqu'à la fermeture
de l'application). Quand le texte de l'éditeur ne s'analyse plus, le panneau
et la barre d'état l'indiquent : les résultats viennent alors de la dernière
version valide de la ressource.</p>
<p><strong>Limites.</strong> Pour qu'une expression mal saisie ne puisse
ni bloquer BridgeLab ni épuiser sa mémoire, chaque évaluation a des
limites : l'expression s'imbrique sur 64 niveaux au plus, une chaîne
qu'elle construit tient en 16 Mo au plus, tout ce qu'elle construit
atteint au plus environ 512 Mo, et elle fait au plus 50 millions d'étapes
de travail en 60 secondes au plus. Au-delà d'une limite, le panneau
affiche une erreur qui la nomme. Les expressions réelles restent bien en
dessous ; on les atteint surtout avec des critères imbriqués dans des
critères, comme <code>where(… .where(…).exists())</code>, où chaque niveau
multiplie le travail par la longueur de la liste.</p>

<h3>Validation FHIR</h3>
<p>F6 fonctionne aussi pour les ressources FHIR. Les erreurs signalent
les éléments obligatoires manquants (p. ex. <code>Observation.status</code>),
les types de données invalides (genre autre que male, female, other,
unknown) et les problèmes structurels. Les profils déclarés dans
<code>meta.profile</code> sont appliqués quand leurs définitions sont
disponibles (voir <em>Validation de profils</em> plus bas) ; les entrées
malformées sont signalées comme avertissements.</p>

<h3>Validation de profils (Pro)</h3>
<p>Par défaut, une ressource FHIR est contrôlée structurellement : le
<code>resourceType</code> est-il là, les règles propres à la ressource
tiennent-elles. La confronter à une <strong>StructureDefinition</strong> —
la définition réelle de ce qu'un Patient peut contenir — demande ces
définitions, distribuées sous forme de packages FHIR NPM.</p>
<p>Le noyau FHIR R4 (<code>hl7.fhir.r4.core</code> 4.0.1) est
<strong>intégré</strong> : les définitions de base sont toujours là — hors
ligne, dans toutes les éditions, rien à télécharger. <strong>Outils →
Packages de profils FHIR…</strong> installe par-dessus, depuis un
<code>.tgz</code>, les guides d'implémentation nationaux ou propres à votre
site ; un package installé portant les mêmes définitions remplace celles
intégrées, une version plus récente les supplante.</p>
<p>Un fichier de package peut peser au plus 256 Mo et se décompresser en
1 Go au plus, sans aucun fichier interne de plus de 64 Mo. Un dossier, un
tube ou un périphérique choisi comme package est refusé aussitôt, de même
qu'une archive au-delà de ces limites, avec un message qui dit laquelle.</p>
<p>Ce que BridgeLab garde d'un package, son index distillé, est lu à
chaque démarrage et reste en mémoire ; il a donc ses propres limites : au
plus 32 Mo, 50 000 définitions et 500 000 entrées (éléments, leurs types
et cibles de référence, les parties des valeurs fixes et des patterns),
aucune URL, aucun nom, chemin ou code de plus de 4 Ko et aucune valeur
fixe ni aucun pattern de plus de 64 Ko. Une description courte ou un titre
de package de plus de 4 Ko est coupé à la place, à l'installation comme au
chargement d'un fichier distillé. Les packages publiés restent loin en
dessous : les plus gros, comme le noyau R5 et les extensions
inter-versions, gardent moins de 6 Mo et 75 000 entrées. Un package
au-delà d'une limite n'est pas installé, avec un message qui dit laquelle.
Un fichier distillé du dossier des packages au-delà d'une limite (déposé
là à la main, ou installé par une version antérieure) n'est pas chargé, ni
lu au-delà de la limite qu'il dépasse, et la fenêtre le signale.</p>
<p>Chaque validation FHIR contrôle, contre le noyau intégré et ce qui est
installé par-dessus :</p>
<ul>
	<li><strong>Cardinalité</strong> — un élément requis absent, ou un
		élément <code>0..1</code> qui se répète. En JSON, la forme compte
		aussi : un élément qui peut se répéter est un tableau même avec une
		seule valeur (<code>"name": [{…}]</code>), un élément qui ne le peut
		pas n'en est jamais un (<code>"gender": "male"</code>). Les serveurs
		refusent l'autre forme.</li>
	<li><strong>Types d'éléments</strong> — un booléen écrit comme une
		chaîne, un nombre là où un objet est attendu.</li>
	<li><strong>Éléments de choix</strong> — <code>value[x]</code> doit
		apparaître sous exactement une des formes
		<code>valueQuantity</code>, <code>valueString</code>, etc. Un
		<code>value</code> nu, ou deux formes à la fois, sont signalés.</li>
	<li><strong>Valeurs fixes et motifs</strong> — ce que le profil
		impose.</li>
	<li><strong>Éléments inconnus</strong> — un nom que le profil ne définit
		pas. C'est le contrôle qui attrape une faute comme
		<code>genderr</code> ou un élément appartenant à un autre type de
		ressource.</li>
</ul>
<p>Les profils déclarés dans <code>meta.profile</code> sont appliqués
automatiquement si le package qui les définit est installé. Sinon, le
validateur le dit plutôt que de rapporter discrètement un résultat propre —
et lorsque des profils ont bien tourné, il le dit aussi, car « aucun
constat » n'a pas du tout le même sens dans les deux cas.</p>
<p><strong>La terminologie est hors périmètre.</strong> Une liaison
<code>required</code> ne se vérifie qu'en développant le ValueSet, ce qui
suppose les packages de terminologie ou un serveur. BridgeLab laisse les
liaisons non vérifiées plutôt que de les vérifier à moitié.</p>
<p>Installer un package nécessite une licence Professional. Les packages
déjà installés continuent de valider dans toutes les éditions : un essai
expiré ne fait jamais rougir des ressources auparavant propres.</p>

<h3>Règles FHIR personnalisées (Pro)</h3>
<p><strong>Outils → Règles de validation FHIR…</strong> ouvre un éditeur
pour vos propres contrôles. Ils s'exécutent avec les contrôles intégrés à
chaque validation et sont enregistrés comme un plugin pack ordinaire
(<code>plugins/fhir/user-rules.json</code>) que vous pouvez copier d'une
machine à l'autre ou versionner.</p>
<p>Une règle prend l'une de deux formes :</p>
<ul>
	<li><strong>L'expression doit être vraie</strong> — un invariant
		FHIRPath, comme FHIR écrit ses propres contraintes :
		<code>identifier.exists()</code>, ou
		<code>value.exists() xor dataAbsentReason.exists()</code>.</li>
	<li><strong>Chemin + contrôle</strong> — un sélecteur FHIRPath et une
		assertion sur les valeurs obtenues : doit être présent, combien,
		correspond à un motif, parmi une liste, contient un texte, ou une
		borne de longueur.</li>
</ul>
<p>Renseignez <strong>Type de ressource</strong> pour limiter la règle à
Patient, Observation, etc., ou laissez vide pour l'appliquer partout. Une
règle limitée à un type se déclenche aussi pour les ressources
correspondantes d'un Bundle, le constat étant rapporté sur
<code>entry[n].resource.…</code>.</p>
<p>Chaque règle a les limites de l'Évaluateur FHIRPath, et toutes les
règles d'une validation partagent le double : 100 millions d'étapes et
120 secondes pour la ressource et, dans un Bundle, pour chaque entrée. Une
fois ce budget épuisé, les règles restantes ne sont pas exécutées et une
erreur indique combien de contrôles ont été laissés de côté, pour qu'un
résultat ne semble jamais complet quand il ne l'est pas.</p>
<p><strong>Tester sur la ressource ouverte</strong> exécute la règle en
cours d'édition sur la ressource de l'onglet actif avant enregistrement, et
montre les valeurs réellement sélectionnées — le moyen le plus rapide de
distinguer une règle qui passe d'une règle qui ne s'est jamais exécutée. Si
la ressource ouverte est d'un autre type, l'éditeur le signale au lieu
d'annoncer un succès. Si le budget s'épuise avant que toutes les valeurs sélectionnées
soient listées, le test le signale et n'est pas réussi.</p>
<p>Les règles déjà écrites fonctionnent dans toutes les éditions ;
l'éditeur nécessite une licence Professional. Les packs écrits à la main
sont documentés dans <code>docs/PLUGINS.md</code>.</p>
<p>Enregistrer ne réécrit que les règles : tout ce que vous avez écrit
d'autre dans le fichier (un <code>$schema</code>, un responsable, un
commentaire sur une règle) est conservé. Si le fichier a changé sur le
disque pendant que l'éditeur était ouvert — la règle d'un collègue, un
<code>git pull</code> — l'enregistrement est refusé au lieu de l'écraser ;
fermez et rouvrez l'éditeur pour voir les règles actuelles. Deux règles de
même id, ou un motif qui ne compile pas, sont aussi refusés. Quand le pack
est désactivé dans <strong>Paramètres → Plugins</strong>, ou écarté par la
limite Community de packs actifs, l'éditeur le signale : <em>Tester</em>
montre toujours ce que ferait une règle, mais F6 ne l'exécute pas.</p>

<h3>Modèles FHIR</h3>
<p><strong>Fichier → Nouveau Message à partir d'un Modèle...</strong> inclut une
catégorie FHIR : un Patient minimal, une Observation de pression
artérielle avec composants, et un Bundle transaction dont les entrées se
référencent mutuellement via <code>urn:uuid</code> — ouvrez-le et
essayez la vue graphe du visualiseur de Bundle.</p>
`,
};

export const v2FhirSection: ManualSection = {
	id: 'v2-fhir',
	heading: 'Conversion HL7 v2 → FHIR R4',
	body: `
<p><strong>Outils → Convertir en FHIR R4…</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd>) transforme le message HL7 v2
de l'éditeur en un <code>Bundle</code> FHIR R4, dans un nouvel onglet qui
porte le nom du message (<em>ORU^R01 → FHIR</em>). Le message lui-même reste
tel quel. Le nouvel onglet est un onglet FHIR ordinaire : il est validé
aussitôt, comme le fait F6 (le cœur R4 intégré, les paquets installés, vos
règles FHIR), et le panneau <strong>Conversion</strong> s'ouvre à côté du
panneau Validation.</p>

<h3>D'où viennent les correspondances</h3>
<p>BridgeLab suit les correspondances du guide d'implémentation HL7
<em>Version 2 to FHIR</em>, version 1.0.0 (paquet
<code>hl7.fhir.uv.v2mappings</code>, HL7 International). Ses tables sont
intégrées à BridgeLab, compilées à l'avance et corrigées là où elles ne
peuvent pas être utilisées telles que publiées.
<code>THIRD-PARTY-NOTICES.md</code> indique la source, ses licences (CC0-1.0
pour le contenu, Apache-2.0 pour le dépôt) et ce qui a été modifié. Le
résultat est du FHIR R4 (4.0.1) de base.</p>

<h3>Messages pris en charge</h3>
<ul>
	<li><strong>ADT</strong> : les structures ADT_A01, ADT_A02, ADT_A05,
		ADT_A06, ADT_A09, ADT_A11 et ADT_A17, et les événements qui les
		utilisent (A04, A08, A13, A14, A28, A31, A07, A10…). Le guide n'a pas
		de correspondance pour ADT^A03 : il est converti avec celle d'A01, et
		le rapport le signale.</li>
	<li><strong>ORU^R01</strong> : résultats de laboratoire (pas la variante
		de microbiologie).</li>
</ul>
<p>Tout autre message est refusé, avec la liste des messages qui peuvent
être convertis. Les champs sont lus selon leur position : le guide fait
correspondre la v2.9 et garde les champs plus anciens, donc les messages à
partir de la v2.3 se convertissent ; une version plus ancienne ou plus
récente se convertit aussi, avec une remarque.</p>

<h3>Quel message</h3>
<p>Dans un texte de plusieurs messages, celui où se trouve le curseur :
celui qu'indique la barre d'état (<em>Message 3 sur 12</em>). Avec le curseur
avant le premier message (sur les lignes d'en-tête d'un lot), c'est le
premier ; après le dernier (sur la ligne vide que laisse un collage), le
dernier. Avec le curseur
sur une ligne entre deux messages, rien n'est converti, et BridgeLab le dit.
Dans un texte lu un message à la fois (un journal, un fichier de plus de 16
Mo), c'est le message courant. Les enveloppes de lot, les lignes de journal
et les octets MLLP n'en font jamais partie. Le panneau Conversion indique
alors <em>message 3 sur 12 converti</em>.</p>

<h3>Le panneau Conversion</h3>
<p>L'en-tête montre la correspondance et la version du guide (<em>ORU_R01
· IG v2-to-FHIR 1.0.0</em>), un repli comme A03 avec la correspondance d'A01,
les ressources créées, ainsi que les erreurs et avertissements de la
validation ; un clic ouvre le panneau Validation. Les remarques
d'information n'y sont pas comptées : chaque Bundle converti en a une, pour
son <code>meta</code> absent. Les boutons ouvrent le visualiseur de Bundle,
copient le rapport en texte et l'exportent en JSON.</p>
<p>La liste dit ce que le Bundle ne contient pas, et pourquoi : <em>PID-18
· Patient Account Number · le guide ne le fait correspondre à rien</em>, avec
la valeur telle qu'elle est dans le message, et les remarques de la
conversion. On la regroupe par segment ou par motif, et on affiche ou masque
les valeurs non converties, les avertissements et les remarques. Les valeurs
techniques que personne n'attend en FHIR (Set ID, MSH-1, MSH-2) restent
masquées tant que vous ne cochez pas <em>Afficher les valeurs
techniques</em>. Un long rapport s'affiche une page à la fois.</p>
<p>Un clic sur une ligne sélectionne son champ dans le message, dans
l'éditeur et dans l'arbre, comme un clic dans l'arbre. Dans un texte lu en
entier, l'arbre lit avec les règles du premier message la ligne d'en-tête
d'un message qui commence par du texte de journal, et chaque ligne d'un
message qui déclare ses propres délimiteurs : le champ est alors sélectionné dans l'éditeur, et son segment
dans l'arbre. Si l'onglet du message
a été fermé, ou si son texte a changé depuis la conversion, les lignes le
disent : convertissez à nouveau le message pour les suivre.
<strong>Affichage → Conversion</strong> rouvre le panneau après sa
fermeture.</p>
<p>Le panneau appartient à l'onglet converti tant que l'application est
ouverte : après un redémarrage, l'onglet est un onglet FHIR ordinaire, sans
rapport.</p>

<h3>Options</h3>
<p><strong>Paramètres → Conversion FHIR</strong> :</p>
<ul>
	<li><strong>Type de Bundle</strong> : <em>message</em> (comme le guide
		fait correspondre MSH ; MessageHeader en premier), <em>collection</em>
		ou <em>transaction</em> (chaque entrée un POST).</li>
	<li><strong>Heures sans fuseau</strong> : une heure v2 sans fuseau prend
		celui de MSH-7 ; si MSH-7 n'en indique pas non plus, le fuseau horaire
		de cet ordinateur (affiché avec son décalage actuel) ou un décalage fixe
		de votre choix. Le rapport signale quand il a servi.</li>
	<li><strong>Les mêmes id pour le même message</strong> (activé) : des id
		dérivés du message, de sorte qu'une nouvelle conversion donne les mêmes
		id (avec la Provenance, l'heure à laquelle la conversion est consignée
		change tout de même) ; désactivé, de nouveaux id aléatoires à chaque
		fois.</li>
	<li><strong>Inclure les ressources Provenance</strong> (activé) que le
		guide crée à partir de MSH et EVN, et celle qui consigne la
		conversion.</li>
	<li><strong>Créer une ServiceRequest pour les résultats</strong>
		(désactivé) : le guide n'en crée une pour un ORU que "if a
		ServiceRequest needs to be created for the receiver". Elle porte le
		prescripteur (ORC-12, OBR-16), qui ne va nulle part ailleurs.</li>
	<li><strong>Diagnostics (DG1)</strong> : problèmes du patient (Condition,
		par défaut), diagnostics de la rencontre (Encounter) ou d'un épisode de
		soins (EpisodeOfCare).</li>
	<li><strong>Inclure le message original dans la Provenance</strong>
		(désactivé), encodé en base64, comme un document auquel la Provenance
		renvoie : seulement avec les ressources Provenance. Voir
		<em>Confidentialité</em>.</li>
</ul>

<h3>Ce que BridgeLab décide</h3>
<p>Là où le guide laisse un choix à l'implémenteur, ou ses données ne
peuvent pas être suivies à la lettre, BridgeLab décide, et le rapport le
dit :</p>
<ul>
	<li>Les id sont dérivés du message (voir <em>Options</em>). Chaque
		référence à une entrée est sa full URL <code>urn:uuid:</code>, et
		aucune ne pointe vers une entrée absente ; les ressources Provenance
		désignent le Bundle lui-même par son identifiant (MSH-10).</li>
	<li>Les lignes que le guide n'applique que dans un cas décrit en mots,
		c'est BridgeLab qui les décide : certaines suivent les options
		ci-dessus (où va un DG1, la ServiceRequest d'un ORU…), certaines
		s'appliquent toujours (AL1-4 comme gravité de la
		réaction, PID-19 comme numéro de sécurité sociale américain…),
		certaines quand une condition est remplie (OBR-2 et OBR-3
		identifient le compte rendu quand ORC-2 et ORC-3 sont vides ; une
		autorité d'attribution désignée par un OID, un UUID ou une URI est
		un système, sinon une organisation), et les autres sont laissées de
		côté. Les valeurs qu'une ligne laissée de côté aurait prises sont
		listées avec le motif.</li>
	<li>Un élément que R4 exige et que le message ne donne pas reçoit une
		valeur, avec un avertissement, quand il en existe une qui convient : un
		statut que le message n'indique pas vaut <code>unknown</code>, ou
		<code>active</code> pour une Coverage ou un EpisodeOfCare (un
		enregistrement envoyé dans un message est en vigueur), et un Encounter
		sans classe reçoit la classe "unknown". Les codes OBX-11 pour lesquels
		le guide ne donne pas de statut reçoivent le plus proche : R et S sont
		<code>preliminary</code>, I est <code>registered</code>. Une ressource
		qui ne peut pas être complétée n'est pas créée, et le rapport nomme
		l'élément qui lui manquait.</li>
	<li>ADT^A03 est converti avec la correspondance d'A01.</li>
	<li>Les lignes de texte d'un OBX (ST, TX, FT répétés) forment une seule
		valeur, jointe par des retours à la ligne.</li>
	<li>Les entités identiques (une Organization, un Practitioner, une
		Location nommés deux fois) deviennent une seule entrée.</li>
</ul>

<h3>Limites</h3>
<ul>
	<li>Le résultat est du FHIR R4 de base tel que le guide le fait
		correspondre : aucun profil national ou local (US Core, les profils
		français…) n'est appliqué.</li>
	<li>La validation vérifie la structure par rapport à R4 ; les codes ne
		sont pas vérifiés par rapport à leurs value sets. Passez aussi les
		Bundles importants au validateur officiel HL7.</li>
	<li>Un message à la fois, de HL7 v2 vers FHIR seulement.</li>
</ul>

<h3>Confidentialité</h3>
<p>Tout se passe sur cet ordinateur. Le rapport montre les valeurs du
message, données du patient comprises : Copier le rapport et Exporter le
rapport JSON les mettent dans le presse-papiers et dans le fichier que vous
choisissez. Avec les ressources Provenance activées, <em>Inclure le
message original</em> met le message entier dans
le Bundle, avec toutes les données du patient qu'il contient, y compris
celles que le Bundle laisse sinon de côté. Avec les statistiques d'usage
activées, BridgeLab compte les conversions et n'envoie rien du message.</p>

<h3>Édition</h3>
<p>La conversion dans l'application fait partie de BridgeLab Pro, et de
l'essai ; Community indique comment passer à Pro.
<code>bridgelab-cli convert</code> en ligne de commande est gratuit.</p>
`,
};

export const pluginsSection: ManualSection = {
	id: 'plugins',
	heading: 'Packs de plugins',
	body: `
<p>Les packs de plugins vous permettent d'étendre le validateur et
l'anonymiseur de BridgeLab <strong>sans écrire de code</strong> et sans
autoriser la moindre exécution de code. Chaque pack est un fichier JSON
déposé dans un dossier utilisateur.</p>

<h3>Où vivent les plugins</h3>
<p>Cliquez sur <strong>Paramètres → Plugins → Ouvrir le dossier plugins</strong>
pour révéler le répertoire dans votre gestionnaire de fichiers.
L'organisation est la suivante :</p>
<pre><code>&lt;config&gt;/BridgeLab/plugins/
├── validation/
│   ├── hospital-adt-rules.json
│   └── z-segment-checks.json
├── fhir/
│   └── user-rules.json
└── anonymization/
    └── eu-national-id.json</code></pre>

<p>Sous Windows la racine est <code>%APPDATA%\\BridgeLab\\plugins</code>,
sous macOS <code>~/Library/Application Support/BridgeLab/plugins</code>,
sous Linux <code>~/.config/BridgeLab/plugins</code>.</p>

<p>Trois sortes de packs y vivent : les règles de validation HL7 v2
(<code>validation/</code>, ci-dessous), les règles de validation FHIR
(<code>fhir/</code> — un invariant FHIRPath, ou un sélecteur plus une
vérification ; voir <em>Support FHIR → Règles FHIR
personnalisées</em>) et les champs PHI supplémentaires de l'anonymiseur
(<code>anonymization/</code>, ci-dessous).</p>

<p><strong>Chaque édition dispose de tout le mécanisme</strong> — les trois
sortes, chaque type de vérification, le rechargement et l'activation pack
par pack. La seule différence est le nombre de packs actifs en même temps :
jusqu'à <strong>3</strong> en Community, illimité en Pro et Enterprise.
L'éditeur intégré qui écrit les packs FHIR est Pro ; un pack FHIR écrit à
la main s'exécute en Community comme n'importe quel autre.</p>

<h3>Pack de règles de validation</h3>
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

<h3>Types de contrôle pris en charge</h3>
<table>
	<tr><th>Contrôle</th><th>Paramètres</th><th>Exemple d'usage</th></tr>
	<tr><td><code>not_empty</code></td><td>—</td>
		<td>Le champ doit être renseigné.</td></tr>
	<tr><td><code>regex</code></td><td><code>pattern</code></td>
		<td>Le nom de famille doit commencer par une majuscule.</td></tr>
	<tr><td><code>one_of</code></td><td><code>values[]</code></td>
		<td>La classe patient doit être I, O, E.</td></tr>
	<tr><td><code>max_length</code></td><td><code>max</code></td>
		<td>MRN ≤ 16 caractères.</td></tr>
	<tr><td><code>min_length</code></td><td><code>min</code></td>
		<td>SSN ≥ 9 chiffres.</td></tr>
	<tr><td><code>contains</code></td><td><code>value</code></td>
		<td>Le numéro de visite doit contenir un tiret.</td></tr>
</table>
<p>Ajoutez <code>"component": 1</code> pour restreindre une règle à un
composant précis (p. ex. le nom de famille dans PID-5.1).</p>

<h3>Pack de règles d'anonymisation</h3>
<pre><code>{
  "id": "eu-extra-phi",
  "name": "EU extra PHI fields",
  "enabled": true,
  "phi_rules": [
    { "segment": "ZPI", "field": 2,  "sensitivity": "high",
      "name": "National ID" }
  ]
}</code></pre>

<h3>Gérer les packs</h3>
<p><strong>Paramètres → Plugins</strong> liste chaque pack avec son
auteur, sa version, son nombre de règles et son chemin. Activez ou
désactivez les packs individuellement (le choix est persisté), cliquez
sur <em>Recharger</em> après avoir modifié un fichier, ou sur <em>Ouvrir
le dossier plugins</em> pour éditer dans votre IDE favori.</p>

<div class="note">Les fichiers dont l'analyse échoue apparaissent avec un
bandeau d'erreur rouge mais ne cassent pas le registre - le reste de vos
packs continue de fonctionner.</div>

<p class="note">Dans l'édition Community, jusqu'à <strong>3 packs</strong>
sont actifs à la fois : les packs activés au-delà affichent un badge
« inactif » et n'apportent aucune règle tant qu'un emplacement ne se
libère pas (désactivez un autre pack, ou passez à l'édition
supérieure).</p>
`,
};

export const licensingSection: ManualSection = {
	id: 'licensing',
	heading: 'Licences',
	body: `
<p>BridgeLab est proposé en trois éditions. La répartition des
fonctionnalités est conçue pour que les utilisateurs Community puissent
faire du vrai travail HL7 au quotidien, indéfiniment, tandis que Pro et
Enterprise débloquent les fonctions dont ont besoin les équipes
d'intégration et les hôpitaux.</p>

<table>
	<tr><th>Fonctionnalité</th><th>Community</th><th>Pro</th><th>Enterprise</th></tr>
	<tr><td>Éditeur HL7 v2.x, analyseur, validation</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Analyse FHIR + arborescence</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Envoi MLLP, HTTP GET sans en-tête d'authentification</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Conformité au noyau FHIR R4 (intégré)</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Export XSD</td>
		<td>4 messages v2.5</td><td>Catalogue complet</td><td>Catalogue complet</td></tr>
	<tr><td>Détection PHI (visualisation seule)</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Packs de plugins (toutes sortes, toutes vérifications)</td>
		<td>3 actifs à la fois</td><td>Illimités</td><td>Illimités</td></tr>
	<tr><td>Listener MLLP</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>HTTP POST/PUT/DELETE/PATCH, et authentification sur toute méthode</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Masquage d'anonymisation</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Export JSON/CSV</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Validation par lots</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Packages de profils FHIR et éditeur de règles</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Évaluateur FHIRPath + Visualiseur de Bundle</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Conversion HL7 v2 → FHIR R4</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Cas de test enregistrés</td>
		<td>10</td><td>Illimités</td><td>Illimités</td></tr>
	<tr><td>SOAP + support prioritaire</td>
		<td>—</td><td>—</td><td>✓</td></tr>
</table>

<p class="note">Ce tableau concerne l'application de bureau. La
<code>bridgelab-cli</code> gratuite ne lit aucune licence : ses commandes
<code>anonymize</code>, <code>batch</code>, <code>convert</code>, <code>to-json</code>,
<code>fhirpath</code> et les contrôles avec les packages FHIR
fonctionnent dans toutes les éditions ; seul son export XSD est limité à
l'ensemble Community, et elle applique la limite de 3 packs de
plugins.</p>

<p class="note">Community conserve jusqu'à <strong>3 packs de plugins
actifs</strong> et <strong>10 cas de test enregistrés</strong>. Rien
n'est jamais verrouillé ni supprimé : les cas de test enregistrés
au-delà du plafond (p. ex. pendant un essai) restent visibles,
modifiables et exécutables ; les packs de plugins au-delà du plafond de
3 restent installés et visibles mais apparaissent inactifs et
n'appliquent aucune règle tant qu'un emplacement ne se libère pas ou
que la licence n'est pas mise à niveau. Seuls les nouveaux
enregistrements et les nouvelles activations au-delà de la limite
demandent une mise à niveau.</p>

<h3>Essai</h3>
<p>Le premier lancement démarre un <strong>essai Pro de 14 jours</strong>
avec toutes les fonctionnalités Pro activées. Le bandeau d'essai (jaune)
peut être masqué ; quand il ne reste que 3 jours, il devient rouge et
reste affiché en guise de rappel.</p>

<p>À l'expiration de l'essai, BridgeLab <strong>ne cesse pas de
fonctionner</strong> - il revient à l'édition Community et le bandeau
vous invite à passer à l'édition supérieure. Vos messages, paramètres,
plugins et cas de test restent intacts.</p>

<h3>Mises à jour</h3>
<p>Rien n'est demandé tant que vous n'avez pas choisi. Au premier
démarrage, BridgeLab demande, dans un bandeau en haut de la fenêtre, s'il
peut rechercher les nouvelles versions (le programme d'installation Windows, le <code>.exe</code>, pose la
question pendant l'installation, et l'application ne la repose pas).
<em>Oui, vérifier</em> et <em>Non</em> sont enregistrés dans Paramètres →
Confidentialité ; fermer le bandeau sans répondre repose la question au
démarrage suivant.</p>
<p>Une fois par jour, quelques secondes après le démarrage, BridgeLab
demande à GitHub (<code>api.github.com</code>) la dernière version. Si une
version plus récente existe, un bandeau l'indique avec
<em>Télécharger</em> (ouvre la page de la version), <em>Ignorer cette
version</em> et un bouton de fermeture ; rien n'est installé
automatiquement. La requête ne contient rien sur vous, l'ordinateur ou vos
fichiers, et sans accès à Internet elle est ignorée silencieusement.
Désactivez-la dans <strong>Paramètres → Confidentialité → Rechercher les
nouvelles versions au démarrage</strong> ; <strong>Aide → Vérifier les
mises à jour</strong> fonctionne toujours à la demande.</p>
<p>L'installateur Windows pose la même question à la première
installation (<em>Oui</em> par défaut ; une installation silencieuse ne
demande rien, le paquet <code>.msi</code> non plus : l'application pose
alors la question dans son bandeau). Sur les postes gérés, l'administrateur peut désactiver la
vérification pour tous les utilisateurs, et la case des Paramètres apparaît
verrouillée : un fichier
<code>policy.json</code> contenant <code>{"disable_update_check": true}</code>
dans <code>%ProgramData%\\BridgeLab\\</code> (Windows),
<code>/Library/Application Support/BridgeLab/</code> (macOS) ou
<code>/etc/bridgelab/</code> (Linux). Sous Windows, le fichier et son
dossier doivent appartenir à Administrators ou à SYSTEM, comme c'est le
cas quand un administrateur ou un outil de déploiement les crée, et seuls
Administrators, SYSTEM et TrustedInstaller doivent pouvoir modifier le
fichier (l'écrire, ou le supprimer ou le remplacer dans le dossier ; le
droit par défaut des utilisateurs de créer des fichiers dans le dossier ne
pose pas de problème). Sinon, il est ignoré, et
<strong>Paramètres → Confidentialité</strong> indique pourquoi. Un
fichier qui n'est
pas un JSON valide est ignoré lui aussi, et
<strong>Paramètres → Confidentialité</strong> le signale, avec le fichier
et la raison.</p>
<p>La variable d'environnement <code>BRIDGELAB_DISABLE_UPDATE_CHECK=1</code>
fait de même, mais seulement pour un BridgeLab lancé avec elle dans son
environnement, donc pour toute la machine seulement là où elle est
définie au niveau du système : sous Windows comme variable système (elle
atteint chaque utilisateur à sa prochaine ouverture de session) ; sous
Linux dans <code>/etc/environment</code>, lu à l'ouverture de session
(un profil du shell comme <code>~/.bashrc</code> n'atteint pas une
application lancée depuis le menu). Sous macOS, une application ouverte
depuis le Finder, le Dock ou Spotlight ne voit pas les variables
définies dans les profils du shell : utilisez-y
<code>policy.json</code>.</p>
<p><strong>Aide → À propos</strong> affiche la version et son code de
build (par exemple <em>Build 20261120.1ea84f3</em>, soit la date et la
révision du code source). Indiquez les deux quand vous contactez le
support, pour que nous sachions exactement quel build vous utilisez ;
<code>bridgelab-cli --version</code> affiche le même code.</p>

<h3>Acheter une licence</h3>
<p><strong>Aide → Acheter une licence…</strong> ouvre dans votre
navigateur la section tarifs du site BridgeLab, où Professional et
Enterprise s'achètent en ligne par carte ; le code d'activation arrive
par e-mail. La même page est à un clic des boutons <em>Tarifs et
achat</em> de la boîte d'activation, du bouton <em>Comparer les
offres</em> du bandeau d'essai. Besoin d'une
facture, d'un bon de commande ou d'un devis ? Écrivez à
<a href="mailto:info@techemv.it">info@techemv.it</a>.</p>

<h3>Activation</h3>
<p>Ouvrez la boîte de dialogue d'activation depuis :</p>
<ul>
	<li><strong>Paramètres → Activation de Licence</strong></li>
	<li><strong>Aide → Activer la licence</strong></li>
	<li>Le bouton <em>Activer</em> du bandeau d'essai</li>
</ul>

<p><strong>Activation en ligne (par défaut) :</strong> après l'achat,
vous recevez par e-mail un code d'activation du type
<code>BL-PRO-XXXX-XXXX-XXXX</code>. Collez-le dans le champ de clé :
l'application l'échange en un seul appel HTTPS contre une licence
signée liée à cette machine. Utilisez <em>Désactiver</em> pour libérer
le poste avant de passer à un autre ordinateur.</p>

<p>Abonnement renouvel&eacute; ? Cliquez sur <em>Mettre &agrave; jour la
licence</em> dans la bo&icirc;te de dialogue pour r&eacute;cup&eacute;rer
imm&eacute;diatement la nouvelle &eacute;ch&eacute;ance — ou ne faites
rien : dans les 14 jours pr&eacute;c&eacute;dant l'expiration,
l'application la r&eacute;cup&egrave;re seule au d&eacute;marrage, en
silence (jamais d'erreurs sur les machines hors ligne).</p>

<p><strong>Clé hors ligne (sites isolés / air-gapped) :</strong>
écrivez à <a href="mailto:info@techemv.it">info@techemv.it</a> en
indiquant votre <strong>ID Matériel</strong> (affiché sous « Besoin
d'une clé hors ligne ? » dans la boîte de dialogue d'activation,
également visible sous Paramètres → Activation de Licence). TECHEMV SRL vous renvoie
une licence signée liée à votre machine — aucun accès internet n'est
jamais nécessaire. La boîte de dialogue prévisualise le nom du
titulaire et les droits associés avant l'activation.</p>

<h3>Vérification hors ligne</h3>
<p>Quel que soit le flux utilisé, la vérification ordinaire de la
licence est purement locale - l'application n'a jamais besoin de
contacter le serveur de licences pour continuer à fonctionner. Le
serveur n'est contacté que pour : l'activation par code ; la
vérification automatique au démarrage pour les licences activées en
ligne - une fois par semaine, et une fois par jour dans les 14 jours
précédant l'expiration et après celle-ci - qui récupère un
renouvellement et, si le code a été révoqué (par exemple après un
remboursement), ramène l'application en Community ; la libération du
poste via <em>Désactiver</em> ; et les statistiques d'utilisation
opt-in. Si le serveur est injoignable, la vérification ne change
rien. La clé
porte une signature Ed25519 que l'application vérifie contre une clé
publique embarquée.</p>

<h3>Confidentialité et statistiques d'utilisation</h3>
<p>BridgeLab peut envoyer des <strong>statistiques
d'utilisation</strong> à TECHEMV — désactivées par défaut, activables
sous <strong>Paramètres → Confidentialité</strong>. Une fois activées,
l'envoi automatique a lieu au plus une fois par jour ; le bouton
<em>Envoyer maintenant</em> transmet immédiatement. Chaque rapport
contient le nom du produit, la version de l'application, le système
d'exploitation et l'architecture du processeur, la langue de
l'interface, le niveau de licence, le nombre de jours depuis
l'installation, le nombre de packs de plugins actifs, des compteurs
d'utilisation, l'horodatage de l'envoi, un <strong>ID d'installation
aléatoire</strong> et — uniquement pour les licences
activées en ligne — le <strong>code d'activation</strong> (utilisé
pour signaler une licence révoquée). Les données sont donc
<strong>pseudonymes</strong> et non totalement anonymes : aucun
contenu de message, nom de fichier, nom d'hôte, nom d'utilisateur ni
donnée patient n'est jamais envoyé, et le JSON exact peut être
inspecté via <em>Voir ce qui est envoyé</em>. Interrupteur désactivé
(le défaut), rien n'est transmis, et les problèmes réseau ne
produisent jamais d'erreurs : une installation totalement hors ligne
est un scénario normal et pris en charge.</p>
<p>Sur les postes gérés, l'administrateur peut forcer la désactivation
des statistiques d'utilisation pour tous les utilisateurs : ajoutez
<code>"disable_telemetry": true</code> au même <code>policy.json</code>
que pour la vérification des versions, ou définissez
<code>BRIDGELAB_DISABLE_TELEMETRY=1</code> là où BridgeLab la voit (avec
les mêmes règles que pour la variable de la vérification des versions,
ci-dessus). Rien n'est alors envoyé, quel que
soit le choix de l'utilisateur, et la case des Paramètres apparaît
verrouillée.</p>
`,
};

export const shortcutsSection: ManualSection = {
	id: 'shortcuts',
	heading: 'Raccourcis clavier',
	body: `
<p>Les raccourcis de BridgeLab sont configurables sous
<strong>Paramètres → Raccourcis Clavier</strong>. Cliquez sur une
association, appuyez sur une nouvelle combinaison de touches, confirmez
avec OK.</p>

<h3>Valeurs par défaut</h3>
<table>
	<tr><td><kbd>Ctrl</kbd>+<kbd>O</kbd></td><td>Ouvrir un fichier</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>N</kbd></td><td>Nouveau depuis un modèle</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>L</kbd></td><td>Bibliothèque de cas de test</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>S</kbd></td><td>Enregistrer</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></td><td>Enregistrer sous</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>W</kbd></td><td>Fermer l'onglet</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>B</kbd></td><td>Afficher/masquer l'arbre</td></tr>
	<tr><td><kbd>F6</kbd></td><td>Valider</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>K</kbd></td><td>Panneau de communication</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>P</kbd></td><td>Panneau FHIRPath</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>J</kbd></td><td>Panneau de validation</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd></td><td>Grille des segments</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd></td><td>Panneau d'interprétation</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd></td><td>Liste des messages</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Pg suiv</kbd></td><td>Message suivant</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Pg préc</kbd></td><td>Message précédent</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd></td><td>Convertir en FHIR R4</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>,</kbd></td><td>Paramètres</td></tr>
	<tr><td><kbd>F1</kbd></td><td>Ce manuel utilisateur, dans sa propre fenêtre : un nouvel appui sur F1 le ramène au premier plan, et fermer la fenêtre principale le ferme aussi</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd></td><td>Palette de commandes de l'éditeur (toutes les commandes de Monaco : aller à la ligne, replier, casse, trier les lignes… ; aussi dans le menu contextuel de l'éditeur)</td></tr>
	<tr><td><kbd>Alt</kbd>+<kbd>T</kbd></td><td>Afficher le segment dans l'arbre (menu contextuel de l'éditeur)</td></tr>
	<tr><td><kbd>Alt</kbd>+<kbd>C</kbd></td><td>Copier le segment (menu contextuel de l'éditeur)</td></tr>
</table>

<p>Sur macOS, <kbd>Ctrl</kbd> dans ces raccourcis est <kbd>⌘</kbd> (Commande) et <kbd>Alt</kbd> est <kbd>⌥</kbd> (Option), et la liste des Paramètres les affiche ainsi. L'éditeur y utilise <kbd>⌘⌥F</kbd> pour Remplacer, <kbd>⌘⇧Z</kbd> pour Rétablir et <kbd>⌃G</kbd> (Contrôle) pour Aller à la ligne, et Afficher le segment dans l'arbre et Copier le segment sont <kbd>⌘⌥T</kbd> et <kbd>⌘⌥C</kbd> : <kbd>⌥T</kbd> et <kbd>⌥C</kbd> tapent † et ç. La touche Contrôle n'est pas Commande : <kbd>⌃K</kbd> reste une touche de l'éditeur. Sous Windows et Linux, la touche Windows (Super) ne compte pas non plus comme Ctrl.</p>

<h3>Détection des conflits</h3>
<p>Si vous choisissez une combinaison déjà assignée à une autre action,
l'éditeur vous avertit - confirmez pour transférer l'association, ou
choisissez une autre touche. Les raccourcis de BridgeLab fonctionnent
aussi dans l'éditeur : si vous en assignez un à une touche que l'éditeur
utilise aussi (<kbd>Ctrl</kbd>+<kbd>G</kbd> par exemple), l'avertissement
vous le signale et, dans l'éditeur, l'action de BridgeLab l'emporte. Les
touches propres à l'éditeur (<kbd>Ctrl</kbd>+<kbd>F</kbd>,
<kbd>Ctrl</kbd>+<kbd>D</kbd>, ...) sont listées pour référence et ne
peuvent pas être réassignées. Un raccourci demande <kbd>Ctrl</kbd> ou
<kbd>Alt</kbd>, ou est l'une des touches <kbd>F2</kbd>-<kbd>F12</kbd> :
une lettre seule se déclencherait pendant la saisie (sur macOS
<kbd>⌘</kbd> ou <kbd>⌃</kbd>, car <kbd>⌥</kbd> avec une lettre tape un
caractère). Tant qu'une boîte de dialogue est ouverte, les raccourcis
attendent qu'elle soit fermée ; <kbd>F1</kbd> fonctionne quand même.
Une boîte de dialogue prend le clavier dès son ouverture, même ouverte
depuis l'éditeur : ce que vous tapez, <kbd>Tab</kbd> et
<kbd>Entrée</kbd> vont à la boîte, jamais au message derrière, et
<kbd>Esc</kbd> la ferme ; l'éditeur retrouve ensuite le clavier, le
curseur là où il était.
<kbd>F1</kbd> ouvre
toujours ce manuel, ou le ramène au premier plan. <em>Ré-analyser le
message</em> n'a pas de touche par défaut ; attribuez-lui-en une si
besoin.</p>

<h3>Réinitialisation</h3>
<p>Cliquez sur <em>Tout réinitialiser</em> pour restaurer chaque
raccourci à sa valeur par défaut, ou sur le petit bouton ↺ à côté d'une
entrée pour ne réinitialiser que celle-là. Si la touche par défaut de cette
entrée est passée entre-temps à une autre action, le même avertissement
s'affiche que lorsque vous choisissez une touche : <em>Réassigner</em> la
ramène, <em>Annuler</em> laisse tout en l'état.</p>
`,
};
