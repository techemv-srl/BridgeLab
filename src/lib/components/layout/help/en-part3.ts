import type { ManualSection } from '../helpContent';

export const schemaExportSection: ManualSection = {
	id: 'schema-export',
	heading: 'Schema Export (XSD)',
	body: `
<p>Need an XSD to describe an HL7 v2 message for an XML-based pipeline,
contract-first integration, or just to load into a third-party tool?
Open <strong>Tools → Export message schema as XSD…</strong> — pick an
HL7 version and a message type, preview the generated schema and save
it with one click.</p>

<h3>What you get</h3>
<p>A self-contained XSD that follows the HL7 v2.xml element layout
(segments, fields and components named as v2.xml names them), in the
namespace-less form Astraia and similar tools use: the schema declares
no <code>targetNamespace</code>, so an instance must not carry the
v2.xml namespace (<code>urn:hl7-org:v2xml</code>) to validate against
it.</p>
<ul>
	<li>One root element per message (e.g. <code>ADT_A01</code>) with an
		inline complex type listing the segments and segment groups in
		order.</li>
	<li>Each segment declared as a top-level <code>xsd:complexType</code>
		(<code>MSH</code>, <code>PID</code>, <code>OBX</code>, …) with
		every field typed by the HL7 data-type reference
		(<code>XPN</code>, <code>CX</code>, <code>HD</code>, …).</li>
	<li>Composite data types expanded into their components, primitive
		data types (<code>ST</code>, <code>ID</code>, <code>NM</code>, …)
		as <code>xsd:simpleType</code> restrictions on
		<code>xsd:string</code>.</li>
	<li>Cardinality preserved: <code>minOccurs="0"</code> for optional
		fields, <code>maxOccurs="unbounded"</code> for repeating ones.</li>
	<li>Groups like <code>ORM_O01.ORDER_DETAIL</code> rendered with the
		<code>MESSAGE.GROUP</code> naming convention; HL7-defined choice
		blocks (<code>OBR | RQD | RQ1 | RXO | ODS | ODT</code>) emitted
		as <code>xsd:choice</code>.</li>
	<li>Guaranteed to compile under strict schema processors — the few
		HL7 structures whose definition violates XSD's Unique Particle
		Attribution rule are emitted as an annotated relaxed choice.</li>
</ul>

<h3>Actions</h3>
<ul>
	<li><strong>Copy</strong> — copies the XSD to the clipboard,
		handy when you want to paste it into an editor or chat.</li>
	<li><strong>Save as…</strong> — opens the OS file dialog with
		<code>{MESSAGE}.xsd</code> as the default name.</li>
</ul>

<h3>Coverage and tiers</h3>
<p>Ten HL7 versions ship complete: <strong>2.1, 2.2, 2.3, 2.3.1, 2.4,
2.5, 2.5.1, 2.6, 2.7 and 2.7.1</strong> — 2,320 selectable message
structures in the version dropdown.</p>
<p>HL7 v2.7.1 is a technical-correction release of v2.7 and carries the
same message definitions, so it is marked <strong>(= v2.7)</strong> in
the dropdown and exports from the v2.7 catalogue.</p>
<p>The free tier exports four high-use message types in HL7 v2.5 so the
typical MLLP-debugging workflow is fully covered:</p>
<ul>
	<li><strong>ADT^A01</strong> — Admit / Visit Notification</li>
	<li><strong>ADT^A40</strong> — Merge Patient (Patient Identifier
		List)</li>
	<li><strong>ORM^O01</strong> — Order Message</li>
	<li><strong>ORU^R01</strong> — Unsolicited Observation Result</li>
</ul>
<p>Any other message type, or any other HL7 version, is tagged
<strong>(PRO)</strong> in the dropdown and requires a Professional
license (or an active trial). If you try to export a gated entry
BridgeLab shows an upgrade prompt pointing to
<strong>Help → Buy a License</strong> (the pricing page) or
<strong>Help → Activate License</strong>.</p>

<h3>Licensing note</h3>
<p>BridgeLab does not redistribute any HL7-copyrighted XSD file.
Schema metadata is rebuilt from public HL7 v2 specifications. HL7® is the
source standard and the output is a derivative work for
interoperability purposes. The generated files carry no comment
header; add your own notice if your policy asks for one.</p>

<div class="info">Ideal target: Astraia and similar integration
applications that accept hand-authored XSD definitions for message
types the engine doesn't natively know. Export once, drop into the
engine, move on.</div>
`,
};

export const fhirSection: ManualSection = {
	id: 'fhir',
	heading: 'FHIR Support',
	body: `
<p>BridgeLab auto-detects FHIR resources when you paste or open a file
whose first non-whitespace character is <code>{</code> and that contains
<code>"resourceType"</code>. The tree switches to a FHIR-specific view
showing the resource hierarchy as JSON paths.</p>

<p>Other JSON (an array, or an object without <code>"resourceType"</code>)
is reported as not a FHIR resource; JSON that does not parse is reported
with the line and column where it breaks. A text that starts with <code>{</code> or
<code>[</code> is read as HL7 v2 only when it holds a message header outside
quoted strings: an interface engine's log whose lines start with a time
stamp in brackets or braces (<code>[2026/03/02 08:00:07] …</code>) is read
like any other engine log, while a resource that holds a message pasted
into a string stays JSON, even when its backslash or its line breaks are
not escaped.</p>

<h3>Supported formats</h3>
<ul>
	<li><strong>JSON</strong> - Patient, Observation, Bundle, DiagnosticReport,
		MedicationRequest and any other FHIR R4/R5 resource. Validation
		checks against FHIR R4: an R5 resource opens, navigates and runs
		FHIRPath, but elements that changed in R5 are reported as R4
		findings.</li>
	<li><strong>XML</strong> - the same resources in XML encoding
		(<code>&lt;Patient xmlns="http://hl7.org/fhir"&gt;</code>).</li>
</ul>

<h3>Bundle Visualizer (Pro)</h3>
<p><strong>Tools → FHIR Bundle Visualizer</strong> opens a two-pane
view when the active message is a Bundle:</p>
<ul>
	<li><strong>Left pane:</strong> list of entries with resource type,
		display name (e.g. Patient name, Observation code), request method
		and the number of references the entry makes.</li>
	<li><strong>Right pane:</strong> the selected entry — its details, the
		references it makes (each a link that navigates to the target
		entry), the entries that refer to it, and its raw JSON.</li>
</ul>
<p><strong>Dangling references</strong> (pointing to entries not present
in the Bundle) carry a <em>dangling</em> badge and are counted in the
header. A <code>#id</code> reference to a resource the entry contains is
not one.</p>
<p>The <strong>List / Graph</strong> toggle switches to a reference
graph: every entry is a node (colored by resource type), every
<code>reference</code> a directed arrow. Click a node to select it — the
detail pane follows. Available up to 150 entries; larger bundles use the
list.</p>

<h3>FHIRPath Evaluator (Pro)</h3>
<p><kbd>Ctrl</kbd>+<kbd>P</kbd> or <strong>Tools → FHIRPath Evaluator</strong>
opens an interactive console where you type FHIRPath expressions
against the current resource.</p>
<p>The evaluator implements the FHIRPath 2.0 language: the full operator
set with the specification's precedence and three-valued logic, and
around seventy functions.</p>
<ul>
	<li><strong>Navigation:</strong> <code>Patient.name.family</code>,
		<code>Bundle.entry.resource</code>, with choice elements reached by
		their base name — <code>Observation.value</code> finds
		<code>valueQuantity</code>. <code>ofType()</code>, <code>is</code> and
		<code>as</code> on a choice element go by the type in its name:
		<code>Observation.effective.ofType(dateTime)</code> finds
		<code>effectiveDateTime</code> even when it holds only a day.
		Elsewhere the type is inferred from the JSON value</li>
	<li><strong>Indexing:</strong> <code>Patient.name[0].given</code></li>
	<li><strong>Filters and projection:</strong>
		<code>where()</code>, <code>select()</code>, <code>repeat()</code>,
		<code>ofType()</code>, with <code>$this</code> and
		<code>$index</code> bound inside them</li>
	<li><strong>Collections:</strong> <code>count()</code>,
		<code>first()</code>, <code>last()</code>, <code>tail()</code>,
		<code>skip()</code>, <code>take()</code>, <code>distinct()</code>,
		<code>sort()</code>, <code>union()</code>, <code>combine()</code>,
		<code>intersect()</code>, <code>exclude()</code>,
		<code>aggregate()</code></li>
	<li><strong>Logic:</strong> <code>and</code>, <code>or</code>,
		<code>xor</code>, <code>implies</code>, <code>not()</code>,
		<code>exists()</code>, <code>all()</code>, <code>iif()</code> —
		all with the empty collection as the "unknown" value</li>
	<li><strong>Strings:</strong> <code>substring()</code>,
		<code>matches()</code>, <code>replace()</code>,
		<code>split()</code>, <code>join()</code>, <code>encode()</code>,
		<code>escape()</code> and friends</li>
	<li><strong>Dates and quantities:</strong> partial-precision literals
		(<code>@2015</code>, <code>@2015-02-04T14:34:28+10:00</code>),
		duration arithmetic (<code>Patient.birthDate + 18 years</code>) and
		unit conversion within a dimension
		(<code>4 'g' = 4000 'mg'</code>); <code>lowBoundary()</code>,
		<code>highBoundary()</code> and <code>precision()</code> give the
		range a date or decimal stands for and the precision it is written
		with. Decimals keep the digits they are written with, through
		arithmetic, <code>round()</code> and <code>toDecimal()</code> too
		(<code>6.30 + 1.00</code> is <code>7.30</code>), and the results
		show them that way. A quotient keeps every digit when it ends
		(<code>0.3 / 0.1</code> is <code>3.0</code>, <code>6.30 / 2</code>
		is <code>3.15</code>), and so does a quantity converted to another
		unit (<code>500 'g'</code> is <code>0.500 'kg'</code>). One that
		never ends, such as <code>1 / 3</code> or minutes in hours, is
		rounded as floating point rounds it, to about 16 digits, and is
		empty when a value has more digits than that. For a decimal that a resource writes with an
		exponent, a case the specification leaves open,
		<code>toString()</code> writes the value without the exponent and
		<code>precision()</code> counts the digits after the point of that
		form: <code>9.5e2</code> gives <code>950</code> and 0,
		<code>1.5E-3</code> gives <code>0.0015</code> and 4. Its boundaries
		still follow the digits written: those of <code>9.5e2</code> are 945
		and 955</li>
	<li><strong>FHIR extras:</strong> <code>extension(url)</code>,
		<code>hasValue()</code>, and <code>resolve()</code>, which follows
		a Reference to a contained or bundled resource</li>
	<li><strong>Debugging:</strong> <code>trace('label')</code> passes its
		input through unchanged and shows it under the result, so you can
		see what a long path produced halfway along</li>
</ul>
<p>Comparing values of different precision returns the empty collection
rather than a guess: <code>@2015-02-04 = @2015-02</code> is neither true
nor false, because the second value could be that day or another one in
the same month.</p>
<p>The expressions you evaluated last appear as <em>Recent</em> chips next to
the examples (up to four, until the app is closed). When the text in the
editor no longer parses, the panel and the status bar say so: the results
then come from the last version of the resource that did.</p>
<p><strong>Limits.</strong> So that a mistyped expression cannot freeze
BridgeLab or use up its memory, one evaluation has limits: the expression
nests at most 64 levels deep, a string it builds holds at most 16 MB,
everything it builds comes to at most about 512 MB, and it does at most
50 million steps of work in at most 60 seconds. Past a limit the panel
shows an error that names it. Real expressions stay far below these; the
usual way to reach them is criteria nested in criteria, such as
<code>where(… .where(…).exists())</code>, where each level multiplies the
work by the length of the list.</p>

<h3>FHIR validation</h3>
<p>F6 also works for FHIR resources. Errors highlight missing required
elements (e.g. <code>Observation.status</code>), invalid data types
(gender not one of male, female, other, unknown), and structural issues.
Profiles declared in <code>meta.profile</code> are applied when their
definitions are available (see <em>Profile validation</em> below);
malformed entries are flagged as warnings.</p>

<h3>Profile validation (Pro)</h3>
<p>By default a FHIR resource is checked structurally: is there a
<code>resourceType</code>, do the resource-specific rules hold. Checking it
against a <strong>StructureDefinition</strong> — the real definition of what
a Patient may contain — needs those definitions, and they ship as FHIR NPM
packages.</p>
<p>The FHIR R4 core (<code>hl7.fhir.r4.core</code> 4.0.1) is <strong>built
in</strong>, so the base definitions are always there — offline, in every
tier, nothing to download. <strong>Tools → FHIR profile packages…</strong>
installs national or site-specific implementation guides on top from a
<code>.tgz</code>; a package you install that carries the same definitions
replaces the built-in ones, a newer version outranks them.</p>
<p>A package file may be at most 256 MB and unpack to at most 1 GB, with
no single file in it over 64 MB. A folder, a pipe or a device chosen as a
package is refused at once, and so is an archive past these limits, with
a message that says which.</p>
<p>What BridgeLab keeps from a package, its distilled index, is read at
every start and stays in memory, so it has limits of its own: at most
32 MB, 50,000 definitions and 500,000 items (elements, their types and
reference targets, and the parts of fixed values and patterns), no URL,
name, path or code over 4 KB, and no fixed value or pattern over 64 KB. A
short description or a package title over 4 KB is cut instead, at install
and when a distilled file is loaded. Published packages stay far below:
the largest, such as the R5 core and the cross-version extensions, keep
under 6 MB and 75,000 items. A package past a limit is not installed, with
a message that says which. A distilled file in the packages folder past
one (put there by hand, or installed by an earlier version) is not loaded,
nor read further than the limit it passes, and the dialog names it.</p>
<p>Every FHIR validation checks, against the built-in core and whatever
is installed on top:</p>
<ul>
	<li><strong>Cardinality</strong> — a required element that is missing, or
		a <code>0..1</code> element that repeats. In JSON the shape goes with
		it: an element that can repeat is an array even with one item
		(<code>"name": [{…}]</code>), and one that cannot is never an array
		(<code>"gender": "male"</code>). Servers refuse the other shape.</li>
	<li><strong>Element types</strong> — a boolean written as a string, a
		number where an object belongs.</li>
	<li><strong>Choice elements</strong> — <code>value[x]</code> must appear
		as exactly one of <code>valueQuantity</code>,
		<code>valueString</code> and so on. Writing a plain <code>value</code>,
		or two forms at once, is reported.</li>
	<li><strong>Fixed values and patterns</strong> — what a profile pins
		down.</li>
	<li><strong>Unknown elements</strong> — a name the profile does not
		define. This is the check that catches a typo like
		<code>genderr</code> or an element belonging to a different resource
		type.</li>
</ul>
<p>Profiles a resource declares in <code>meta.profile</code> are applied
automatically when the package defining them is installed. When it is not,
the validator says so rather than quietly reporting a clean result — and
when profiles did run, the report says that too, because "no findings" means
very different things in the two cases.</p>
<p><strong>Terminology is out of scope.</strong> A <code>required</code>
binding can only be checked by expanding the ValueSet, which means shipping
the terminology packages or calling a server. BridgeLab leaves bindings
unchecked rather than half-checking them.</p>
<p>Installing a package requires a Professional license. Packages already
installed keep validating in every tier, so a lapsed trial never turns
previously clean resources red.</p>

<h3>Custom FHIR rules (Pro)</h3>
<p><strong>Tools → FHIR validation rules…</strong> opens an editor for your
own checks. They run alongside the built-in ones every time you validate a
resource, and they are stored as an ordinary plugin pack
(<code>plugins/fhir/user-rules.json</code>) you can copy between
machines or commit to a repository.</p>
<p>A rule takes one of two shapes:</p>
<ul>
	<li><strong>Expression must be true</strong> — a FHIRPath invariant, the
		way FHIR writes its own constraints:
		<code>identifier.exists()</code>, or
		<code>value.exists() xor dataAbsentReason.exists()</code>.</li>
	<li><strong>Path + check</strong> — a FHIRPath selector plus something to
		assert about the values it picks up: must be present, how many,
		matches a pattern, one of a list, contains text, or a length
		bound.</li>
</ul>
<p>Set <strong>Resource type</strong> to scope a rule to Patient,
Observation and so on, or leave it empty to apply it to everything. A rule
scoped to a type also fires for the matching resources inside a Bundle,
with the finding reported against <code>entry[n].resource.…</code>.</p>
<p>Each rule has the limits of the FHIRPath Evaluator, and all the rules of
one validation share twice that: 100 million steps and 120 seconds for the
resource and, in a Bundle, every entry. Once that is spent the remaining
rules are not run, and one error says how many checks were left out, so a
result never looks complete when it is not.</p>
<p><strong>Test on open resource</strong> runs the rule you are editing
against the resource in the active tab before you save it, and shows which
values the selector actually picked up — the fastest way to tell a rule that
passes from one that never ran. If the open resource is of a different type,
the editor says so rather than reporting a pass. If the budget runs out before
every selected value is listed, the Test says so and does not pass.</p>
<p>Rules you already have keep working in every tier; the editor itself
requires a Professional license. Hand-written packs are documented in
<code>docs/PLUGINS.md</code>.</p>
<p>Save rewrites only the rules: anything else you wrote in the file (a
<code>$schema</code>, an owner, a comment on a rule) is kept. If the file
changed on disk while the editor was open — a colleague's rule, a
<code>git pull</code> — Save refuses instead of overwriting it; close and
reopen the editor to see the current rules. Two rules with the same id, or a
pattern that does not compile, are refused too. When the pack is switched
off in <strong>Settings → Plugins</strong>, or left out by the Community
limit on active packs, the editor says so: <em>Test</em> still shows what a
rule would do, but F6 does not run it.</p>

<h3>FHIR templates</h3>
<p><strong>File → New Message from Template...</strong> includes a FHIR category: a
minimal Patient, a blood-pressure Observation with components, and a
transaction Bundle whose entries reference each other via
<code>urn:uuid</code> — open it and try the Bundle visualizer's graph
view.</p>
`,
};

export const v2FhirSection: ManualSection = {
	id: 'v2-fhir',
	heading: 'HL7 v2 to FHIR R4 Conversion',
	body: `
<p><strong>Tools → Convert to FHIR R4…</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd>) turns the HL7 v2 message in
the editor into a FHIR R4 <code>Bundle</code>, in a new tab named after the
message (<em>ORU^R01 → FHIR</em>). The message itself is left as it is. The
new tab is an ordinary FHIR tab: it is validated at once, as F6 does (the
built-in R4 core, the packages you installed, your FHIR rules), and the
<strong>Conversion</strong> panel opens beside the Validation panel.</p>

<h3>Where the mappings come from</h3>
<p>BridgeLab follows the mappings of the HL7 <em>Version 2 to FHIR</em>
implementation guide, version 1.0.0 (package
<code>hl7.fhir.uv.v2mappings</code>, HL7 International). Its tables are built
into BridgeLab, compiled ahead of time and corrected where they cannot be
used as published. <code>THIRD-PARTY-NOTICES.md</code> names the source, its
licences (CC0-1.0 for the content, Apache-2.0 for the repository) and what
was changed. The output is base FHIR R4 (4.0.1).</p>

<h3>Supported messages</h3>
<ul>
	<li><strong>ADT</strong>: the structures ADT_A01, ADT_A02, ADT_A05,
		ADT_A06, ADT_A09, ADT_A11 and ADT_A17, and the events that use them
		(A04, A08, A13, A14, A28, A31, A07, A10…). The guide has no map for
		ADT^A03: it is converted with the A01 map, and the report says
		so.</li>
	<li><strong>ORU^R01</strong>: laboratory results (not the microbiology
		variant).</li>
</ul>
<p>Any other message is refused, with the list of the messages that can
be converted. Fields are read by position: the guide maps v2.9 and keeps
the older fields, so messages from v2.3 on convert; an older or newer
version converts too, with a note.</p>

<h3>Which message</h3>
<p>In a text of several messages, the one the cursor is in: the one the
status bar names (<em>Message 3 of 12</em>). With the cursor before the
first message (on the header lines of a batch) it is the first, after the
last (on the empty line a paste leaves) the last. With the cursor on a line
between two messages nothing is converted, and BridgeLab says so. In a text
read one message at a time (a log, a file over 16 MB) it is the current
message. Batch envelopes, log lines and MLLP bytes are never part of it.
The Conversion panel then says <em>converted message 3 of 12</em>.</p>

<h3>The Conversion panel</h3>
<p>The header shows the map and the guide's version (<em>ORU_R01 · IG
v2-to-FHIR 1.0.0</em>), a fallback such as A03 with the A01 map, the
resources made, and the validation's errors and warnings; a click opens the
Validation panel. Info findings are not counted there: every converted
Bundle has one, for its missing <code>meta</code>. The buttons open the
Bundle visualizer, copy the report as text and export it as JSON.</p>
<p>The list says what the Bundle does not hold, and why: <em>PID-18 ·
Patient Account Number · the guide does not map it</em>, with the value as
the message has it, and the notes of the conversion. Group it by segment or
by reason, and show or hide the values not converted, the warnings and the
notes. The technical values nobody expects in FHIR (Set IDs, MSH-1, MSH-2)
are hidden until you tick <em>Show technical values</em>. A long report is
drawn a page at a time.</p>
<p>A click on a row selects its field in the message, in the editor and
in the tree, as a click in the tree does. In a text read whole, the tree
reads the header line of a message that starts with log text, and every
line of one that declares delimiters of its own, with the first message's
rules: the field is then
selected in the editor, and its segment in the tree. Once the message's tab is closed,
or its text has changed since the conversion, the rows say so instead:
convert the message again to follow them. <strong>View →
Conversion</strong> brings the panel back after you close it.</p>
<p>The panel belongs to the converted tab while the app is open: after a
restart the tab is an ordinary FHIR tab, without the report.</p>

<h3>Options</h3>
<p><strong>Settings → FHIR conversion</strong>:</p>
<ul>
	<li><strong>Bundle type</strong>: <em>message</em> (as the guide maps
		MSH; MessageHeader first), <em>collection</em>, or
		<em>transaction</em> (every entry a POST).</li>
	<li><strong>Times without an offset</strong>: a v2 time without a time
		zone takes MSH-7's; when MSH-7 has none either, this computer's time
		zone (shown with its offset now) or a fixed offset you choose. The
		report says when it was used.</li>
	<li><strong>The same ids for the same message</strong> (on): ids derived
		from the message, so converting it again gives the same ids (with the
		Provenance on, the time the conversion is recorded still differs);
		off, new random ids every time.</li>
	<li><strong>Include the Provenance resources</strong> (on) the guide makes
		from MSH and EVN, and the one that records the conversion.</li>
	<li><strong>Create a ServiceRequest for results</strong> (off): the guide
		creates one for an ORU only "if a ServiceRequest needs to be created
		for the receiver". It carries the ordering provider (ORC-12, OBR-16),
		which goes nowhere else.</li>
	<li><strong>Diagnoses (DG1)</strong>: Conditions of the patient (the
		default), diagnoses of the Encounter, or of an EpisodeOfCare.</li>
	<li><strong>Include the original message in the Provenance</strong>
		(off), base64-encoded, as a document the Provenance points at: only
		with the Provenance resources. See <em>Privacy</em>.</li>
</ul>

<h3>What BridgeLab decides</h3>
<p>Where the guide leaves a choice to the implementer, or its data cannot
be followed as written, BridgeLab decides, and the report says so:</p>
<ul>
	<li>Ids are derived from the message (see <em>Options</em>). Every
		reference to an entry is its <code>urn:uuid:</code> full URL, and
		none points at an entry that is not there; the Provenance resources
		name the Bundle itself by its identifier (MSH-10).</li>
	<li>Rows the guide applies only in a case described in words are
		decided by BridgeLab: some follow the options above (where a DG1
		goes, the ServiceRequest of an ORU…), some always apply (AL1-4 as
		the severity of the reaction, PID-19 as a US Social Security
		number…), some when a condition holds (OBR-2 and OBR-3 identify the
		report when ORC-2 and ORC-3 are empty; an assigning authority named
		by an OID, a UUID or a URI is a system, otherwise an organization),
		and the rest are left off. The values a row left off would have
		taken are listed with the reason.</li>
	<li>An element R4 requires and the message does not give gets a value
		with a warning when one fits: a status the message does not give is
		<code>unknown</code>, or <code>active</code> for a Coverage or an
		EpisodeOfCare (a record sent in a message is in force), and an
		Encounter without a class gets the "unknown" class. OBX-11 codes the
		guide gives no status for get the closest one: R and S are
		<code>preliminary</code>, I is <code>registered</code>. A resource
		that cannot be completed is not created, and the report names the
		element it lacked.</li>
	<li>ADT^A03 is converted with the A01 map.</li>
	<li>The text lines of one OBX (ST, TX, FT repeated) make one value,
		joined by line breaks.</li>
	<li>Identical entities (an Organization, a Practitioner, a Location named
		twice) become one entry.</li>
</ul>

<h3>Limits</h3>
<ul>
	<li>The output is base FHIR R4 as the guide maps it: no national or
		local profile (US Core, the Italian profiles…) is applied.</li>
	<li>Validation checks the structure against R4; codes are not checked
		against their value sets. Pass Bundles that matter through the
		official HL7 validator as well.</li>
	<li>One message at a time, from HL7 v2 to FHIR only.</li>
</ul>

<h3>Privacy</h3>
<p>Everything happens on this computer. The report shows the message's
values, patient data included: Copy report and Export report JSON put them
on the clipboard and in the file you choose. With the Provenance
resources on, <em>Include the original message</em> puts the whole message
into the Bundle, every piece of patient data in it, also what the Bundle
otherwise leaves out. With usage
statistics on, BridgeLab counts conversions, and sends nothing of the
message.</p>

<h3>Edition</h3>
<p>The conversion in the app is part of BridgeLab Pro, and of the trial;
Community shows how to upgrade. <code>bridgelab-cli convert</code> on the
command line is free.</p>
`,
};

export const pluginsSection: ManualSection = {
	id: 'plugins',
	heading: 'Plugin Packs',
	body: `
<p>Plugin packs let you extend BridgeLab's validator and anonymizer
<strong>without writing code</strong> and without allowing any code
execution. Each pack is a JSON file dropped in a user folder.</p>

<h3>Where plugins live</h3>
<p>Click <strong>Settings → Plugins → Open plugins folder</strong> to
reveal the directory in your file manager. The layout is:</p>
<pre><code>&lt;config&gt;/BridgeLab/plugins/
├── validation/
│   ├── hospital-adt-rules.json
│   └── z-segment-checks.json
├── fhir/
│   └── user-rules.json
└── anonymization/
    └── eu-national-id.json</code></pre>

<p>On Windows the root is <code>%APPDATA%\\BridgeLab\\plugins</code>, on
macOS <code>~/Library/Application Support/BridgeLab/plugins</code>, on
Linux <code>~/.config/BridgeLab/plugins</code>.</p>

<p>Three kinds of pack live there: HL7 v2 validation rules
(<code>validation/</code>, below), FHIR validation rules
(<code>fhir/</code> — a FHIRPath invariant, or a selector plus a check;
see <em>FHIR Support → Custom FHIR rules</em>) and extra PHI fields
for the anonymizer (<code>anonymization/</code>, below).</p>

<p><strong>Every tier has the whole mechanism</strong> — all three kinds,
every check type, reload and per-pack toggles. The only difference is how
many packs can be active at the same time: up to <strong>3</strong> in
Community, unlimited in Pro and Enterprise. The in-app editor that writes
FHIR packs is Pro; a FHIR pack written by hand runs in Community like any
other.</p>

<h3>Validation rule pack</h3>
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

<h3>Supported check types</h3>
<table>
	<tr><th>Check</th><th>Parameters</th><th>Example use</th></tr>
	<tr><td><code>not_empty</code></td><td>—</td>
		<td>Field must be populated.</td></tr>
	<tr><td><code>regex</code></td><td><code>pattern</code></td>
		<td>Family name must start with uppercase.</td></tr>
	<tr><td><code>one_of</code></td><td><code>values[]</code></td>
		<td>Patient class must be I, O, E.</td></tr>
	<tr><td><code>max_length</code></td><td><code>max</code></td>
		<td>MRN ≤ 16 characters.</td></tr>
	<tr><td><code>min_length</code></td><td><code>min</code></td>
		<td>SSN ≥ 9 digits.</td></tr>
	<tr><td><code>contains</code></td><td><code>value</code></td>
		<td>Visit number must contain a dash.</td></tr>
</table>
<p>Add <code>"component": 1</code> to narrow a rule to a specific
component (e.g. family name inside PID-5.1).</p>

<h3>Anonymization rule pack</h3>
<pre><code>{
  "id": "eu-extra-phi",
  "name": "EU extra PHI fields",
  "enabled": true,
  "phi_rules": [
    { "segment": "ZPI", "field": 2,  "sensitivity": "high",
      "name": "National ID" }
  ]
}</code></pre>

<h3>Managing packs</h3>
<p><strong>Settings → Plugins</strong> lists every pack with its author,
version, rule count, and path. Toggle individual packs on/off (the
choice is persisted), click <em>Reload</em> after editing a file, or
<em>Open plugins folder</em> to edit in your favourite IDE.</p>

<div class="note">Files that fail to parse appear with a red error
banner but do not break the registry - the rest of your packs keep
working.</div>

<p class="note">On the Community tier up to <strong>3 packs</strong> are
active at once: extra enabled packs show an "inactive" badge and don't
contribute rules until a slot frees up (disable another pack, or
upgrade).</p>
`,
};

export const licensingSection: ManualSection = {
	id: 'licensing',
	heading: 'Licensing',
	body: `
<p>BridgeLab ships with three tiers. The feature split is designed so
that Community users can do real day-to-day HL7 work forever, while Pro
and Enterprise unlock features needed by integration teams and
hospitals.</p>

<table>
	<tr><th>Feature</th><th>Community</th><th>Pro</th><th>Enterprise</th></tr>
	<tr><td>HL7 v2.x editor, parser, validation</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>FHIR parsing + tree view</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>MLLP send, HTTP GET without an auth header</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>FHIR R4 core conformance (built in)</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>XSD export</td>
		<td>4 v2.5 messages</td><td>Full catalogue</td><td>Full catalogue</td></tr>
	<tr><td>PHI detection (view only)</td>
		<td>✓</td><td>✓</td><td>✓</td></tr>
	<tr><td>Plugin packs (all kinds, every check type)</td>
		<td>3 active at once</td><td>Unlimited</td><td>Unlimited</td></tr>
	<tr><td>MLLP listener</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>HTTP POST/PUT/DELETE/PATCH, and authentication on any method</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Anonymization masking</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Export JSON/CSV</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Batch validation</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>FHIR profile packages &amp; rules builder</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>FHIRPath Evaluator + Bundle Visualizer</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>HL7 v2 → FHIR R4 conversion</td>
		<td>—</td><td>✓</td><td>✓</td></tr>
	<tr><td>Saved test cases</td>
		<td>10</td><td>Unlimited</td><td>Unlimited</td></tr>
	<tr><td>SOAP + priority support</td>
		<td>—</td><td>—</td><td>✓</td></tr>
</table>

<p class="note">The table is about the desktop app. The free
<code>bridgelab-cli</code> reads no licence: its <code>anonymize</code>,
<code>batch</code>, <code>convert</code>, <code>to-json</code>, <code>fhirpath</code> and
FHIR package checks work in every edition; only its XSD export is limited
to the Community set, and it applies the 3-pack plugin cap.</p>

<p class="note">Community keeps up to <strong>3 active plugin packs</strong>
and <strong>10 saved test cases</strong>. Nothing is ever locked or
deleted: test cases saved beyond the cap (e.g. during a trial) stay
visible, editable and runnable; plugin packs beyond the 3-pack cap stay
installed and visible but show as inactive and contribute no rules
until a slot frees up or the license is upgraded. Only new saves and
activations beyond the limit ask for an upgrade.</p>

<h3>Trial</h3>
<p>First launch starts a <strong>14-day Pro trial</strong> with every Pro
feature enabled. The trial banner (yellow) is dismissible; when 3 days
remain it turns red and stays visible as a reminder.</p>

<p>When the trial expires BridgeLab <strong>does not stop working</strong>
- it falls back to the Community tier and the banner prompts you to
upgrade. Your messages, settings, plugins and test cases remain intact.</p>

<h3>Updates</h3>
<p>Nothing is requested until you decide. The first time BridgeLab
starts it asks, in a banner at the top of the window, whether it may
look for new versions (the Windows setup program, the <code>.exe</code>, asks during setup instead,
and then the app does not ask again). <em>Yes, check</em> and
<em>No</em> are remembered in Settings → Privacy; closing the banner
without answering asks again at the next start.</p>
<p>Once a day, a few seconds after start-up, BridgeLab asks GitHub
(<code>api.github.com</code>) for the latest release. When a newer one
exists a banner says so, with <em>Download</em> (opens the release page),
<em>Skip this version</em> and a close button; nothing is installed
automatically. The request carries nothing about you, the computer or
your files, and without internet access it is skipped silently. Turn it
off under <strong>Settings → Privacy → Check for new versions at
startup</strong>; <strong>Help → Check for Updates</strong> always works
on demand.</p>
<p>The Windows setup program (<code>.exe</code>) asks the same question the first time
(<em>Yes</em> is the default; a silent install does not ask, and neither
does the <code>.msi</code> package: the app then asks in its banner). For
managed machines an administrator can turn the check off for every user,
and the Settings checkbox then shows as locked: create
<code>policy.json</code> containing
<code>{"disable_update_check": true}</code> in
<code>%ProgramData%\\BridgeLab\\</code> (Windows),
<code>/Library/Application Support/BridgeLab/</code> (macOS) or
<code>/etc/bridgelab/</code> (Linux). On Windows the file and its folder
must belong to Administrators or SYSTEM, as they do when an administrator
or a deployment tool creates them, and only Administrators, SYSTEM and
TrustedInstaller may be able to change the file (write it, or delete or
replace it in the folder; the folder's default right for users to create
files is fine). Otherwise it is ignored, and
<strong>Settings → Privacy</strong> says why. A file that is not valid
JSON is ignored too, and
<strong>Settings → Privacy</strong> says so, with the file and the
reason.</p>
<p>The environment variable <code>BRIDGELAB_DISABLE_UPDATE_CHECK=1</code>
does the same, but only for a BridgeLab started with it in its
environment, so for the whole machine only where it is set system-wide:
on Windows as a system variable (it reaches each user at their next
sign-in); on Linux in <code>/etc/environment</code>, read at login (a
shell profile such as <code>~/.bashrc</code> does not reach an app
started from the menu). On macOS an app opened from the Finder, the Dock
or Spotlight does not see variables set in shell profiles: use
<code>policy.json</code> there.</p>
<p><strong>Help → About</strong> shows the version and its build code
(for example <em>Build 20261120.1ea84f3</em>, the date and the source
revision). Quote both when you contact support, so we know exactly which
build you run; <code>bridgelab-cli --version</code> prints the same
code.</p>

<h3>Buying a license</h3>
<p><strong>Help → Buy a License…</strong> opens the pricing section of
the BridgeLab website in your browser, where Professional and
Enterprise are bought online by card; the activation code arrives by
e-mail. The same page is one click away from the <em>See prices &amp;
buy</em> buttons in the activation dialog, the <em>Compare plans</em>
button on the trial banner. Need an invoice, a purchase
order or a quote instead? Write to
<a href="mailto:info@techemv.it">info@techemv.it</a>.</p>

<h3>Activation</h3>
<p>Open the activation dialog from:</p>
<ul>
	<li><strong>Settings → License Activation</strong></li>
	<li><strong>Help → Activate License</strong></li>
	<li>The <em>Activate</em> button on the trial banner</li>
</ul>

<p><strong>Online activation (default):</strong> after purchase you
receive an activation code like <code>BL-PRO-XXXX-XXXX-XXXX</code> by
e-mail. Paste it into the key field: the app exchanges it once over
HTTPS for a signed license bound to this machine. Use
<em>Deactivate</em> to free the seat before moving to another
computer.</p>

<p>Renewed your subscription? Press <em>Update license</em> in the
License dialog to pick the new expiry up instantly — or do nothing:
within 14 days of expiry the app fetches it silently at startup
(never producing errors on offline machines).</p>

<p><strong>Offline key (isolated / air-gapped sites):</strong> email
<a href="mailto:info@techemv.it">info@techemv.it</a> with your
<strong>Hardware ID</strong> (shown under "Need an offline key?" in
the activation dialog, also visible under Settings → License Activation).
TECHEMV SRL emails back a signed license bound to your machine — no
internet access is ever required. The dialog previews the licensee
name and entitlements before activation.</p>

<h3>Offline verification</h3>
<p>Whichever flow you used, routine license verification is purely
local - the app never needs to contact the license server to keep
working. The server is contacted only for: activating with a code;
the automatic check at startup for licenses activated online - once a
week, and once a day within 14 days of expiry and after it - which
picks up a renewal and, if the code has been revoked (for example after
a refund), returns the app to Community; freeing a seat with
<em>Deactivate</em>; and opt-in usage statistics. If the server cannot
be reached, the check changes nothing. The key carries an Ed25519 signature that the
app verifies against an embedded public key.</p>

<h3>Privacy &amp; usage statistics</h3>
<p>BridgeLab can send <strong>usage statistics</strong> to TECHEMV —
disabled by default, opt-in under <strong>Settings → Privacy</strong>.
When enabled, automatic sending happens at most once a day; the
<em>Send now</em> button transmits immediately. Each report contains
the product name, app version, operating system and processor
architecture, interface language, license tier, days since
installation, number of active plugin packs, usage counters, a
timestamp, a <strong>random installation ID</strong> and — only for
licenses activated online — the <strong>activation code</strong> (used
to flag a revoked license).
The data is therefore <strong>pseudonymous</strong>, not fully
anonymous: no message content, file names, host names, user names or
patient data are ever sent, and the exact JSON payload can be
inspected with <em>Show what is sent</em>. With the toggle off (the
default) nothing is transmitted at all, and network problems never
produce errors — a fully offline installation is a normal, supported
setup.</p>
<p>On managed machines an administrator can force the usage statistics
off for every user: add <code>"disable_telemetry": true</code> to the
same <code>policy.json</code> used for the update check, or set
<code>BRIDGELAB_DISABLE_TELEMETRY=1</code> where BridgeLab sees it (the
same rules as for the update check variable above). Nothing is sent
then, whatever the user ticked, and the Settings checkbox shows as
locked.</p>
`,
};

export const shortcutsSection: ManualSection = {
	id: 'shortcuts',
	heading: 'Keyboard Shortcuts',
	body: `
<p>BridgeLab shortcuts are user-configurable under
<strong>Settings → Keyboard Shortcuts</strong>. Click any binding, press a new
key combination, confirm with OK.</p>

<h3>Defaults</h3>
<table>
	<tr><td><kbd>Ctrl</kbd>+<kbd>O</kbd></td><td>Open file</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>N</kbd></td><td>New from template</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>L</kbd></td><td>Test Case Library</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>S</kbd></td><td>Save</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd></td><td>Save As</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>W</kbd></td><td>Close tab</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>B</kbd></td><td>Toggle tree panel</td></tr>
	<tr><td><kbd>F6</kbd></td><td>Validate</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>K</kbd></td><td>Communication panel</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>P</kbd></td><td>FHIRPath panel</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>J</kbd></td><td>Validation panel</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd></td><td>Segment grid</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd></td><td>Interpretation panel</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd></td><td>Message list</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>PgDn</kbd></td><td>Next message</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>PgUp</kbd></td><td>Previous message</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd></td><td>Convert to FHIR R4</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>,</kbd></td><td>Settings</td></tr>
	<tr><td><kbd>F1</kbd></td><td>This user manual, in its own window: F1 again brings it to the front, and closing the main window closes it too</td></tr>
	<tr><td><kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd></td><td>Editor command palette (all of Monaco's commands: go to line, fold, change case, sort lines…; also in the editor's context menu)</td></tr>
	<tr><td><kbd>Alt</kbd>+<kbd>T</kbd></td><td>Show Segment in Tree (editor context menu)</td></tr>
	<tr><td><kbd>Alt</kbd>+<kbd>C</kbd></td><td>Copy Segment (editor context menu)</td></tr>
</table>

<p>On macOS, <kbd>Ctrl</kbd> in these shortcuts is <kbd>⌘</kbd> (Command) and <kbd>Alt</kbd> is <kbd>⌥</kbd> (Option), and the list in Settings shows them that way. There the editor's own Replace is <kbd>⌘⌥F</kbd>, Redo <kbd>⌘⇧Z</kbd> and Go to Line <kbd>⌃G</kbd> (Control), and Show Segment in Tree and Copy Segment are <kbd>⌘⌥T</kbd> and <kbd>⌘⌥C</kbd>: <kbd>⌥T</kbd> and <kbd>⌥C</kbd> type † and ç. The Control key is not Command: <kbd>⌃K</kbd> stays the editor's key. On Windows and Linux the Windows (Super) key is not Ctrl either.</p>

<h3>Conflict detection</h3>
<p>If you pick a key combination already assigned to another action, the
editor warns you - confirm to transfer the binding, or choose a
different key. BridgeLab's shortcuts work in the editor too: if you give
one a key the editor also uses (<kbd>Ctrl</kbd>+<kbd>G</kbd>, say), the
warning tells you, and inside the editor BridgeLab's action wins. The
editor's own keys (<kbd>Ctrl</kbd>+<kbd>F</kbd>,
<kbd>Ctrl</kbd>+<kbd>D</kbd>, ...) are listed for reference and cannot be
rebound. A shortcut needs <kbd>Ctrl</kbd> or <kbd>Alt</kbd>, or is one
of <kbd>F2</kbd>-<kbd>F12</kbd>: a plain letter would fire while you
type (on macOS <kbd>⌘</kbd> or <kbd>⌃</kbd>, since <kbd>⌥</kbd> with a
letter types a character). While a dialog is open, the shortcuts wait
until it is closed; <kbd>F1</kbd> still works. A dialog takes the
keyboard as it opens, also one opened from the editor: what you type,
<kbd>Tab</kbd> and <kbd>Enter</kbd> go to the dialog, never to the
message behind it, and <kbd>Esc</kbd> closes it; the editor then has the
keyboard back, with the caret where it was. <kbd>F1</kbd> always opens this manual, or brings it to the front. <em>Re-parse message</em>
has no default key; give it one if you want one.</p>

<h3>Reset</h3>
<p>Click <em>Reset All</em> to restore every shortcut to its default, or
the small ↺ button next to each entry to reset just that one. If another
action has that entry's default key by then, you get the same warning as
when you pick a key: <em>Reassign</em> moves the key back, <em>Cancel</em>
leaves both as they are.</p>
`,
};
