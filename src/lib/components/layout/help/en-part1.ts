import type { ManualSection } from '../helpContent';
import { mockupAppShell, mockupContextMenu } from './mockups';

export const getStarted: ManualSection = {
	id: 'getting-started',
	heading: 'Getting Started',
	body: `
<p>BridgeLab is a modern message editor for HL7 v2.x and FHIR, designed
for healthcare integration engineers. It is built on a Rust backend for
fast parsing (a 10 MB message with a base64 attachment opens in about 2 seconds) and a Svelte 5
frontend with the Monaco editor.</p>

<p>The main window is divided into four regions:</p>
${mockupAppShell}

<ol>
	<li><strong>Menu bar and trial banner</strong> at the top - File, Edit,
		View, Tools, Help menus plus a yellow/red banner reminding you of
		the Pro trial status.</li>
	<li><strong>Tree panel</strong> on the left - the parsed message
		structure with expand/collapse arrows, and a Field Inspector at
		the bottom showing HL7 schema info for the selected node.</li>
	<li><strong>Editor and tabs</strong> in the center - Monaco editor with
		HL7 syntax highlighting; multi-tab toolbar to keep several
		messages open at once.</li>
	<li><strong>Status bar</strong> at the bottom - message type, version,
		segment count, cursor position.</li>
</ol>

<h3>Opening a message</h3>
<ul>
	<li><strong>File → Open File</strong> (<kbd>Ctrl</kbd>+<kbd>O</kbd>) - native
		file picker for <code>.hl7</code>, <code>.txt</code>, <code>.msg</code>,
		<code>.json</code>, <code>.xml</code>.</li>
	<li><strong>Drag &amp; drop</strong> - drop a file onto the editor area.</li>
	<li><strong>Paste</strong> - click in the editor and paste
		(<kbd>Ctrl</kbd>+<kbd>V</kbd>). Auto-parse runs 500 ms after the
		last keystroke (delay, or off, under <strong>Settings →
		Parser</strong>).</li>
	<li><strong>What opens:</strong> blank lines, spaces, a byte-order mark
		or MLLP framing before <code>MSH</code>, UTF-16 files (Notepad's
		"Unicode") and FHS/BHS batch files are read as they are. A file
		BridgeLab cannot parse still opens, as text you can fix, and a note
		says why. A file of two messages or more opens with the message list
		(see <em>The message list</em>). An interface engine's log whose first line is no header opens on its first message.</li>
	<li><strong>How large:</strong> a file up to 16 MB opens at once.
		Between 16 and 64 MB BridgeLab asks first: the app takes far more
		memory than the file (a file of many short messages can take it to
		several GB). A file over 64 MB, or a device or named pipe,
		does not open, and a message says why. A tab of the last session
		whose file has since grown past a limit comes back empty, with the
		reason, instead of being read at every start. Pasted text follows
		the same limits: over 16 MB BridgeLab asks first, over 64 MB it
		does not paste it. A text of several messages over 16 MB is read one message at a time (see <em>The message list</em>).</li>
	<li><strong>File → New Message from Template...</strong> (<kbd>Ctrl</kbd>+<kbd>N</kbd>) -
		pre-filled ADT, ORM, ORU, SIU and more. Fields like MSH-7 and
		MSH-10 are filled with the current timestamp and a unique message
		id.</li>
	<li><strong>File → Sample Messages</strong> (also on the welcome
		screen) - complete, realistic messages rather than skeletons: ADT
		admission, registration, update, discharge and merge, ORU results
		(a twelve-result blood count, a metabolic panel), ORM orders, SIU,
		MDM, DFT, VXU and an ACK, in v2.3, v2.5 and v2.5.1. Filter by
		version, preview, and open one in a new tab. Every sample validates
		clean; patients and data are fictional.</li>
</ul>
<p><strong>Saving.</strong> <strong>File → Save As</strong>, and the first
save of a new tab, offer the type that matches the tab — HL7 Messages
(<code>*.hl7</code>), FHIR JSON (<code>*.json</code>) or FHIR XML
(<code>*.xml</code>) — plus All Files, and a name typed without an
extension gets that type's extension (BridgeLab asks first if a file of
that name already exists). A save goes through a temporary copy only you
can read, and keeps the file's permissions, ACL and extended
attributes. A device, a named pipe or a folder is never saved or
exported over: a message says why.</p>

<div class="note">On first launch you get a <strong>14-day Pro trial</strong>
with every Pro feature enabled (SOAP and priority support are
Enterprise features). After expiry, BridgeLab continues to work
with the Community feature set - you never lose your messages.</div>

<p>The <strong>Discover BridgeLab</strong> cards on the welcome screen open
the features that set BridgeLab apart — the test-message generator, PHI
anonymization, the MLLP listener and the XSD export — directly, with PRO
badges marking the licensed ones.</p>
`,
};

export const editorSection: ManualSection = {
	id: 'editor',
	heading: 'Editor',
	body: `
<p>The editor area is a <strong>Monaco</strong> instance with an HL7-specific
grammar. Segment codes are coloured purple, field separators grey, and
ED/base64 payloads and other long values are shown folded, so the editor
stays fast on large messages (see below).</p>

<h3>Auto-complete and hover</h3>
<p>Start typing <code>P</code> on a new line - Monaco suggests
<code>PID</code>, <code>PV1</code>, <code>PV2</code>, etc. Once you enter
a segment, pipe autocomplete proposes field values (gender codes, ACK
codes, patient class...). Hovering over any field displays its name,
data type, and required flag drawn from the HL7 standard.</p>

<h3>Folded long fields</h3>
<p>Fields longer than the fold threshold (default 100 characters, set in
<strong>Settings → Parser</strong>) are shown <em>folded</em>: a base64
attachment in OBX-5, a long note or a JSON <code>data</code> string
appears as a compact chip such as <code>⟨Base64 · 5.1 KB⟩</code>, while
separators and the other components stay visible. Folding is only a
view: the message itself is always complete, and Save, the session,
validation, the tree and Copy all use the full text.</p>
<ul>
	<li><strong>Expand:</strong> click the chip, or put the caret next
		to it and press <kbd>Alt</kbd>+<kbd>Enter</kbd>. Hovering shows
		the first characters.</li>
	<li><strong>Fold again:</strong> right-click → <em>Fold This
		Field</em> on any long value, or <em>Fold All Long Fields</em>.</li>
	<li><strong>Everything at once:</strong> the <em>N folded</em> badge
		in the status bar expands all; the context menu has both
		commands.</li>
	<li>A chip moves as one unit: the arrow keys jump over it and
		Backspace/Delete select it first, so it is never half-deleted.
		Copying a selection copies the full content.</li>
	<li><strong>Find and Replace</strong> (<kbd>Ctrl</kbd>+<kbd>F</kbd>,
		<kbd>Ctrl</kbd>+<kbd>H</kbd>) search the full text: a folded field
		that contains a match opens, so the match is counted, shown and
		replaced like any other.</li>
</ul>

<h3>Editor settings</h3>
<p><strong>Edit → Settings → Editor</strong> (Ctrl+,) changes how the editor
looks and behaves: font and size, tab width, word wrap, visible whitespace,
minimap, line numbers, smooth scrolling, bracket colours, highlighting of the
other occurrences of the word under the cursor, clickable links, sticky
scroll, and where word suggestions come from (this message, every open
message, or none; HL7 field and value suggestions work in every mode).
Changes apply at once. Each tab keeps its own undo and redo history
(Ctrl+Z, Ctrl+Y) while you switch between tabs.
With clickable links on, <kbd>Ctrl</kbd>+click on an http, https or mailto
address, or <em>Follow link</em> in its hover, opens it in your browser or
mail client; any other kind of link does nothing, and so does a mailto
link that asks for more than recipients, a subject and a body (a file to
attach, for one). Links elsewhere in the
app, in About or in this manual, open the same way, with a click or a
middle click.</p>

<h3>Right-click context menu</h3>
${mockupContextMenu}
<p>The menu groups actions into three sections:</p>
<ul>
	<li><strong>Navigation:</strong> Show Segment in Tree
		(<kbd>Alt</kbd>+<kbd>T</kbd>; macOS <kbd>⌘⌥T</kbd>) - opens the tree and highlights the
		exact field under the cursor; Expand / Fold for long
		values.</li>
	<li><strong>Clipboard:</strong> Copy Segment
		(<kbd>Alt</kbd>+<kbd>C</kbd>; macOS <kbd>⌘⌥C</kbd>), Copy Full Message (with expanded
		fields), Copy Truncated Message (long fields cut short, to fit in an email; patient data is copied as it is: anonymize first).</li>
</ul>
<p>The editor, the tab strip and the tree have menus of their own.
Elsewhere a right-click does nothing: the browser's own menu never opens,
text fields included, where Cut, Copy and Paste are
<kbd>Ctrl</kbd>+<kbd>X</kbd>, <kbd>Ctrl</kbd>+<kbd>C</kbd> and
<kbd>Ctrl</kbd>+<kbd>V</kbd>.</p>

<div class="note">Monaco's native shortcuts (<kbd>Ctrl</kbd>+<kbd>F</kbd>
find, <kbd>Ctrl</kbd>+<kbd>H</kbd> replace, <kbd>Ctrl</kbd>+<kbd>Z</kbd>
undo, <kbd>Ctrl</kbd>+<kbd>D</kbd> multi-cursor) all work as expected
inside the editor.</div>
`,
};

export const treeSection: ManualSection = {
	id: 'tree-view',
	heading: 'Tree View &amp; Field Inspector',
	body: `
<p>The tree on the left mirrors the HL7 message hierarchy:
<strong>segments</strong> → <strong>fields</strong> →
<strong>components</strong>; a repeating field lists each repetition
(<code>PID-3(1)</code>, <code>PID-3(2)</code>) with its components. Toggle visibility with
<kbd>Ctrl</kbd>+<kbd>B</kbd> or <strong>View → Message Tree</strong>.</p>

<h3>Navigating between tree and editor</h3>
<ul>
	<li><strong>Editor → Tree:</strong> Right-click a field in Monaco and
		choose <em>Show Segment in Tree</em>. The tree expands the segment,
		selects the exact field (down to the component level) and scrolls
		it into view.</li>
	<li><strong>Tree → Editor:</strong> Right-click a tree node and choose
		<em>Show in Editor</em>. Monaco jumps to the line, places the
		cursor at the right column and selects the field range.</li>
</ul>

<p>Blank lines between segments do not throw the jumps off. In the
tree, <kbd>↑</kbd>/<kbd>↓</kbd> move the selection, <kbd>→</kbd> opens a
node and <kbd>←</kbd> closes it or goes to its parent;
<kbd>Home</kbd>/<kbd>End</kbd> and <kbd>PgUp</kbd>/<kbd>PgDn</kbd> jump.
While you edit, the tree keeps what you expanded and selected, and the
Field Inspector shows the current value.</p>

<h3>Field Inspector panel</h3>
<p>Click the <strong>ⓘ</strong> icon in the tree panel header (or
<strong>View → Field Inspector</strong>) to show schema-derived metadata
for the currently selected node:</p>
<ul>
	<li>HL7 position (e.g. <code>PID-5</code>) and canonical name
		(Patient Name)</li>
	<li>Data type (XPN, CX, ST, ...), max length, required/repeating
		flags, description</li>
	<li>Current value and length; a <em>View full value</em> button for
		long fields the editor shows folded (the red <code>{...}</code>
		button on the field's row in the tree does the same), and for a
		long segment, whose row shows only its first 80 characters; the
		length shown is the whole value's</li>
</ul>
<p>The full value opens in a window of its own. A very large value (an
embedded PDF, say) shows its first 65,536 characters and its full
length; <em>Copy to Clipboard</em> still copies the whole value.</p>
<p>Unknown segments (Z-segments or custom codes not in the standard)
display <em>Not in HL7 standard</em> but remain fully editable.</p>

<h3>Searching the tree</h3>
<p>The search box at the top of the tree matches on <strong>segment
type</strong> (<code>PID</code>), <strong>schema field name</strong>
(<code>Patient Name</code>) and <strong>field value</strong> — including
fields inside segments you have not expanded yet. Press
<kbd>Enter</kbd>/<kbd>Shift</kbd>+<kbd>Enter</kbd> to cycle through
matches, <kbd>Esc</kbd> to clear, and <kbd>Ctrl</kbd>+<kbd>F</kbd> while
the tree has focus to jump to the box. Clicking a result expands the
segment, selects the field and scrolls it into view.</p>
<p class="note">Tree search works on HL7 v2 messages. For FHIR
resources use the Bundle visualizer's own filter or the editor's
<kbd>Ctrl</kbd>+<kbd>F</kbd>.</p>

<h3>Segment grid</h3>
<p>A result message can carry dozens of OBX; the tree shows them one node
at a time. <strong>View → Segment Grid</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd>), or <em>Show all OBX in a
table</em> from a segment's right-click menu, opens a bottom panel that
lays every occurrence of one segment type out as a table: one row per
occurrence, one column per field that holds a value in at least one of
them, headed with the field's position and its name in the message's HL7
version. Coded values show their meaning under the code, like in the tree;
long values are cut with an ellipsis. Pick another segment from the list
(each shows how many times it occurs), type in <em>Filter rows</em> to
keep only the rows that contain some text, and click a cell to select
that field in the editor. The grid is read-only and follows the message
as you edit and re-parse.</p>

<h3>Reading a message in plain words</h3>
<p><strong>View → Interpretation</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>) opens a bottom panel that
reads the HL7 v2 message as sentences, one block per segment:
<em>Patient DOE, JOHN Q, Male, born 1980-01-01, identifiers 123456
(Medical record number).</em> — <em>Glucose (GLU): 98 mg/dL, Above high
normal, status Final results.</em> Names, dates, places, identifiers and
coded values are written the readable way, codes with their meaning from
the value tables. MSH, EVN, PID, NK1, PV1, ORC, OBR, OBX, AL1, DG1 and NTE
have their own wording; any other segment, Z-segments included, is read
field by field with the field names of the message's HL7 version. Every
value is a link: click it to select that field (or that repetition) in
the editor, or click the segment badge to go to the segment. The
sentences follow the interface language and the message as you edit;
the meanings come from the HL7 tables and stay in English. Long values
(an embedded PDF in OBX-5) are cut; the editor keeps them whole.</p>

<h3>The message list</h3>
<p>Interface engine logs, FHS/BHS batch files, exports and MLLP captures
hold many messages in one text. <strong>View → Messages</strong>
(<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>) opens a bottom panel with
one row per message: number, line, date and time (MSH-7 written the
readable way, as written in its tooltip), type (MSH-9), control ID
(MSH-10), sender (MSH-3 / MSH-4), patient ID (PID-3) and patient (PID-5,
<em>FAMILY, Given</em>), the log line the message came with when the file
has them, and a ⚠ for a header that cannot be read or a message whose
MSH-18 names another charset than the one the file was read in. Batch
envelopes (FHS, BHS, BTS, FTS, with their date, batch ID or declared
message count) and the text between messages (<em>⋯ 3 lines of
text</em>) have rows of their own, where they are in the file. Only the
rows in view are drawn: a list of tens of thousands of messages scrolls
like a short one.</p>
<p>The panel opens by itself when you open a file of two messages or
more; <strong>Settings → Parser</strong> can turn that off. Pasting,
editing and restoring the session never open it: the status bar then
shows <em>3 messages</em>, or <em>Message 2 of 3</em> while the caret is
in one, and a click on it opens or closes the panel.</p>
<ul>
	<li><strong>Going to a message:</strong> a click selects its MSH line
		in the editor, in the middle of the view, and its MSH in the tree.
		<kbd>↑</kbd>/<kbd>↓</kbd>, <kbd>Home</kbd>/<kbd>End</kbd> and
		<kbd>PgUp</kbd>/<kbd>PgDn</kbd> move through the rows and the editor
		follows when you pause; <kbd>Enter</kbd> goes to the message and
		puts the keyboard in the editor. Moving the caret in the editor
		selects its message in the list. <strong>View → Next Message</strong>
		(<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>PgDn</kbd>) and <strong>Previous
		Message</strong> (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>PgUp</kbd>) go to
		the message after or before the caret's, with the panel open or
		not.</li>
	<li><strong>One message on its own:</strong> a double click,
		<kbd>Alt</kbd>+<kbd>Enter</kbd> or <em>Open in a new tab</em> in the
		row's right-click menu opens the message in a tab of its own, named
		after the file and the message (<code>log.hl7 · #12 ORU^R01</code>),
		where every tool works on it as on any message. The tab keeps the
		file's charset, so Save As writes it in that charset; its edits do
		not go back to the file. <em>Copy message</em> puts the message on
		the clipboard.</li>
	<li><strong>Searching:</strong> type in <em>Search messages</em> to keep
		the messages that hold a text, in the message or in its log line,
		capitals ignored. During a search envelopes and text rows are
		hidden. <kbd>Ctrl</kbd>+<kbd>F</kbd> in the panel goes to the box;
		<kbd>Esc</kbd> empties it, and on an empty box goes back to the
		editor.</li>
	<li><strong>Filtering by field:</strong> <em>+ Condition</em> adds a
		condition: a field, a comparison and a value, as in
		<code>PID-8 = F</code> (see <em>Conditions</em> below). Choose whether
		a message must meet <em>All conditions</em> or <em>Any condition</em>;
		<em>Aa</em> makes capitals count in that condition. A condition with
		no value yet waits; a field that is not one is pointed out. Right-click
		a cell and choose <em>Filter by this value</em> to add a condition on
		its field: on a patient ID, every message of that patient. The filter
		is written out under the conditions, as in <code>PID-8 = F and MSH-9
		^= ORU</code>; <em>Copy filter</em> copies it.</li>
	<li><strong>Columns:</strong> the <em>Columns</em> menu hides and shows
		columns (receiver, version and segment count too), moves them, and
		adds a column for any field (<code>OBR-4</code>, <code>PV1-19</code>),
		its header naming the field as the first message's HL7 version does.
		<em>+2</em> after a value says the message holds two more values of
		that field (other repetitions or segments). Drag the edge of a header
		to make a column wider or narrower. The columns, their order and
		widths are remembered for every file and after a restart; the search,
		the conditions and the order of the rows belong to each tab.</li>
	<li><strong>Sorting:</strong> click a header to sort the rows by that
		column, again to reverse; click <em>#</em> to go back to the order of
		the file. Rows with the same value keep their order in the file, and
		empty values come last. MSH-7 and date fields sort as dates, numbers
		as numbers. While the rows are filtered or in another order than the
		file's, envelopes and text rows are hidden.</li>
	<li><strong>Saving and exporting:</strong> the <em>Export</em> menu above
		the rows, and a row's right-click menu, offer two things. <em>Save the
		messages shown to a new file</em> writes the messages the list shows,
		in the order shown, each as it is in the text, from its MSH to its last
		segment, ended by the line ending the messages use (CR, CR LF or LF).
		Log lines and prefixes, the text between messages and batch envelopes
		are left out: a BTS would count messages the new file does not hold.
		With no search and no condition every message is saved: a log comes
		out as a file of messages alone. A message whose header cannot be
		read is saved as written, as the list counts it among the messages; a
		condition on a field reads its fields as empty, so <code>MSH-10 !=
		""</code> leaves it out. The file is written in the charset the tab
		would be saved in, and you are offered to open it. <em>Export the list
		as CSV</em> writes the rows shown with the columns shown, in their
		order, headed as in the panel (a field column with its path and
		name). Each cell holds the whole value, not cut as in the panel: a
		field column its first value, MSH-7 as written, ⚠ why the message is
		marked. In the order of the file envelope and text rows are there too,
		as written. After the rows, past an empty one, the search and the
		filter (<code>Filter, PID-8 = F and MSH-9 ^= ORU</code>). The file is
		UTF-8 with a mark that spreadsheets need to read accented letters, and
		a value that a spreadsheet would take for a formula (starting with
		<code>=</code>, <code>+</code>, <code>-</code> or <code>@</code>) gets
		an apostrophe before it. If the text changed since the list was made,
		it is parsed first: what is written is the text as it is now. Both are
		unavailable while no row is shown.</li>
	<li><strong>After an edit</strong> the list says <em>The text changed
		after the list was made</em> until the text is parsed again, which
		the automatic parse does on its own. With it off, press
		<em>Refresh</em> or <kbd>F6</kbd>.</li>
</ul>
<p><strong>Conditions.</strong> A field is written as in the tree:
<code>PID-8</code>, <code>PID-3(2)</code> for its second repetition,
<code>MSH-9.1</code> for a component, <code>PID-5.1.1</code> for a
subcomponent (capitals or not). How each comparison reads a value:</p>
<ul>
	<li><em>is</em> (<code>=</code>) compares the whole value:
		<code>MSH-9 = ORU^R01</code> does not find a message whose MSH-9 is
		<code>ORU^R01^ORU_R01</code>. Use <code>MSH-9 ^= ORU^R01</code>
		(<em>starts with</em>) or <code>MSH-9.1 = ORU</code>.</li>
	<li><em>contains</em> (<code>~</code>), <em>starts with</em>
		(<code>^=</code>), <em>is one of</em> (<code>in</code>, values
		separated by commas: <code>MSH-9.1 in ADT,ORU</code>), <em>is
		empty</em> (<code>= ""</code>).</li>
	<li><em>is not</em>, <em>does not contain</em> and <em>is not empty</em>
		are the opposite of the positive ones: <code>PID-8 != F</code> keeps
		every message in which no PID-8 is <code>F</code>, messages without a
		PID included.</li>
	<li>A condition holds when any segment of that type, and any repetition,
		matches (unless a repetition is named); a missing field is empty.
		Values are compared as they read, escapes resolved
		(<code>O\\T\\BRIEN</code> contains <code>&amp;</code>), capitals
		ignored unless <em>Aa</em> is on. Write <code>^</code>,
		<code>~</code> and <code>&amp;</code> between components, repetitions
		and subcomponents: in a message that declares other separators they
		stand for its own.</li>
	<li><code>&gt;</code>, <code>&gt;=</code>, <code>&lt;</code> and
		<code>&lt;=</code> (<em>after</em>, <em>from</em>, <em>before</em>,
		<em>up to</em>) compare by the field's data type in the message's
		version. A date or time is cut to the length of the value searched, so
		<code>MSH-7 &lt;= 20260302</code> takes in the whole of 2 March;
		<code>2026-03-02</code> and <code>2026-03-02T10:15</code> are read as
		HL7 dates, and time zones are ignored. A number compares as a number,
		never cut: <code>OBX-5 &lt; 20</code> does not take in
		<code>100</code>. Any other value compares as a number when both are
		numbers, else as text. An empty or missing value is in no range.</li>
</ul>
<p>In the written filter, <code>[Aa]</code> after the field says that
capitals count (<code>PID-5.1 [Aa] = ROSSI</code>), and a value with
spaces at either end is quoted.</p>
<p><strong>One message at a time.</strong> An interface engine's log
whose first line is not a header (MSH, FHS or BHS), and any text of several
messages over 16 MB, is not parsed as a whole: that would stop at the first
line, or take the app to GB of memory. The tree, the Field Inspector, the
Segment Grid, the Interpretation, validation (<kbd>F6</kbd>), the status
bar, the Communication panel and the tools that work on the message (Copy
Full Message, Copy Truncated Message, Export JSON and CSV, Anonymize) take
the <em>current message</em>: the one the caret is in, or the one chosen in
the list. A bar in the editor's margin marks its lines, the status bar says
<em>Message 2 of 3</em>, its number stands out in the list, and the tools'
dialogs name it. When the caret moves into another message, they follow it
after a short pause; on a line between two messages the current message
stays. Save, Save As, Find and Replace and Compare work on the whole text.
Such a file opens with no note that it is not parsed; a message whose
header cannot be read has no tree, and its row says why. Over 16 MB the
automatic parse waits at least two seconds after the last key, as each
parse reads the whole text again.</p>
<p>Where a message starts and ends:</p>
<ul>
	<li>A line that starts with <code>MSH</code>, past MLLP frame bytes
		and blanks, starts a message; so does <code>MSH|^~\\&amp;|…</code>
		after a log time stamp on the same line, as in <code>2026-03-02
		10:15:04,010 INFO Received: MSH|^~\\&amp;|…</code>. The text before
		it is the message's log line, and so is the line just before a
		message that has none. <code>MSH|</code> inside a field starts
		nothing, and neither does a lower-case <code>msh|</code>.</li>
	<li>A message runs to its last segment: lines that are not segments in
		between stay in it (validation reports them), lines after it are
		text between messages.</li>
	<li>Each message is read with the delimiters its own MSH declares. The
		file is read in one charset: a message whose MSH-18 names another is
		marked, not read again.</li>
</ul>
<p class="note">Not recognised: segment ends written as text
(<code>&lt;CR&gt;</code>, <code>\\r</code>), messages inside JSON or XML
exports, indented segments, log lines a logger wrapped, binary capture
files (save the TCP stream as raw data first), and a message length
written just before <code>MSH</code> (the ten digits some Cloverleaf
setups write). When a file is not split the way it should, put each
message on lines of its own, starting with <code>MSH</code>. A text of several messages
that starts with a header and is not over 16 MB is still read as one
message by the tree and validation: each MSH after the first is reported
as STRUCT-004. Open a message from the list in a new tab to see it parsed
on its own.</p>

<h3>Comparing two messages</h3>
<p><strong>Tools → Compare messages…</strong> opens a side-by-side diff
of any two open tabs with HL7 syntax highlighting. Pick left/right from
the dropdowns, use the ⇆ button to swap sides, press <kbd>Esc</kbd> to
close. At least two tabs must be open.</p>

<h3>Coded fields: what a code means</h3>
<p>BridgeLab ships the HL7 value tables — 394 tables, about 5,000
codes — and knows which table every coded field and component draws
from, per version. A coded value is explained wherever you meet it:
the tree shows the meaning next to the value (<code>M — Male</code>,
<code>ADT — ADT message</code>, <code>F — Final results</code>),
hovering the field in the editor says it too, and auto-completion in a
coded field offers every value of its table. Components are covered as
well: MSH-9.2 is explained from the event-type table, PID-3.5 from the
identifier-type table.</p>
<p>The Field Inspector lists the whole table for the selected field or
component and highlights the current value. Whether a value outside the
table is a problem depends on the field's data type, and the inspector
says which case you are in: an <code>ID</code> field draws from an
HL7-defined table (<em>Allowed values</em>) and a value not listed is
non-standard — a warning appears; an <code>IS</code> field draws from a
user-defined table (<em>Suggested values</em>), where sites add their own
codes and absence means nothing. Some user-defined tables have no
standard values at all (IN1-2 Insurance Plan ID); those fields show no
list.</p>
<p class="note">Which table a field uses follows the declared HL7
version; the table contents are one set for all versions, as the
upstream source ships them. A code added in a later release is
therefore accepted for an earlier one.</p>

<h3>Schema-aware tree</h3>
<p><strong>View → Show Schema Fields</strong> injects placeholder rows
for every field defined by the HL7 standard that is <em>absent</em> from
the message. Placeholders appear dim and italic - they make it easy to
see which fields you <em>could</em> add, but they cannot be navigated to
in the editor (they have no physical position yet).</p>

<h3>Resizing panels</h3>
<p>Drag the vertical splitter between tree and editor to resize; drag
the horizontal splitter above the Field Inspector to change its height.
Both widths are persisted across restarts.</p>

<h3>Full standard structure</h3>
<p>With <strong>View → Show Schema Fields</strong> enabled, the tree also
shows the segments the standard defines for the message type but that are
absent from the message — grayed rows at their standard position, annotated
with group, cardinality and choice status. Expand them to browse their full
field list down to composite components (e.g. OBX-16 → XCN components).
<strong>Right-click a grayed segment → Insert segment</strong> to add its
skeleton to the message at the standard position, with separators up to the
last required field. The skeleton uses the message's own separators,
and <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes it out again.</p>
`,
};
