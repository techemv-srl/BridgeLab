<script lang="ts">
	import { tick, untrack } from 'svelte';
	import type { TreeNode, ParseResult } from '#lib/types/hl7.ts';
	import { parseMessage } from '#lib/ipc/parser.ts';
	import { saveTarget, writeExportText } from '#lib/save-target.ts';
	import { baseName, exportBaseName } from '#lib/paths.ts';
	import { hasExtension } from '#lib/save-format.ts';
	import { reloadLosesWork, openExternal, setOpenFailedHandler } from '#lib/page-guard.ts';
	import { receiveLaunchFiles } from '#lib/launch-files.ts';
	import { delimiterHint, fhirUnparsedReport, headerTypoHint, parseFailureReason, xmlNotFhirHint } from '#lib/unparsed.ts';
	import { detectFhir } from '#lib/fhir-detect.ts';
	import { hl7ToolTarget } from '#lib/tool-target.ts';
	import { getPreference, setPreference, takeDatabaseFallback } from '#lib/ipc/database.ts';
	import { validateMessage, parseFhirMessage } from '#lib/ipc/validation.ts';
	import { getMessageTruncatedText, exportAsJson, exportAsCsv } from '#lib/ipc/anonymization.ts';
	import type { ValidationIssue, ValidationReport } from '#lib/ipc/validation.ts';
	import { t, setLocale, subscribeLocale, type Locale } from '#lib/i18n/index.ts';
	import { messageStore, type MessageTab } from '#lib/stores/messages.svelte.ts';
	import { editorOptionsStore } from '#lib/stores/editor-options.svelte.ts';
	import { sessionStore } from '#lib/stores/session.svelte.ts';
	import { fileOpsStore } from '#lib/stores/file-ops.svelte.ts';
	import { shortcutStore, shortcutCapture, dispatchShortcut, displayKeys, isBrowserKey } from '#lib/stores/shortcuts.svelte.ts';
	import { isModalOpen } from '#lib/modal.ts';
	import { dialogStore } from '#lib/stores/dialog.svelte.ts';
	import { mayLoadPastedText } from '#lib/large-content.ts';
	import { afterHandOver, pressOutsideEditor } from '#lib/edit-handoff.ts';
	import { listenerStore } from '#lib/stores/listener.svelte.ts';
	import { parseUpgradeError } from '#lib/ipc/licensing.ts';
	import { openPricing } from '#lib/licensing/pricing.ts';
	import AppDialog from '#lib/components/shared/AppDialog.svelte';
	import MonacoEditor from '#lib/components/editor/MonacoEditor.svelte';
	import MessageTree from '#lib/components/tree/MessageTree.svelte';
	import FieldInspector from '#lib/components/tree/FieldInspector.svelte';
	import WelcomeScreen from '#lib/components/layout/WelcomeScreen.svelte';
	import DialogHost from '#lib/components/layout/DialogHost.svelte';
	import EditorTabs from '#lib/components/editor/EditorTabs.svelte';
	import MenuBar from '#lib/components/layout/MenuBar.svelte';
	import StatusBar from '#lib/components/layout/StatusBar.svelte';
	import ValidationPanel from '#lib/components/validation/ValidationPanel.svelte';
	import CommunicationPanel from '#lib/components/communication/CommunicationPanel.svelte';
	import TrialBanner from '#lib/components/licensing/TrialBanner.svelte';
	import LicenseNoticeBanner from '#lib/components/licensing/LicenseNoticeBanner.svelte';
	import UpdateBanner from '#lib/components/layout/UpdateBanner.svelte';
	import InboxHeldNotice from '#lib/components/communication/InboxHeldNotice.svelte';
	import { isNewerVersion, fetchLatestRelease } from '#lib/updates.ts';
	import FhirPathPanel from '#lib/components/fhirpath/FhirPathPanel.svelte';
	import SegmentGridPanel from '#lib/components/tree/SegmentGridPanel.svelte';
	import InterpretationPanel from '#lib/components/tree/InterpretationPanel.svelte';
	import MessageListPanel from '#lib/components/tree/MessageListPanel.svelte';
	import ConversionPanel from '#lib/components/convert/ConversionPanel.svelte';
	import { convertV2ToFhir, type ReportLocation } from '#lib/ipc/convert.ts';
	import { convertToFhir } from '#lib/convert/run.ts';
	import { ownFieldRange, readsOtherwise, sourceState, sourceTarget, type ConversionMeta } from '#lib/convert/flow.ts';
	import { loadConvertSettings, DEFAULT_CONVERT_SETTINGS } from '#lib/convert/settings.ts';
	import { reportJson, reportText, mapLine } from '#lib/convert/report.ts';
	import { isTabFile, messageListStore, tabFileNote, tabFileRefusal } from '#lib/stores/message-list.svelte.ts';
	import { autoParseDelay, decodedAs, messageRange, messageTabParams, readsOneAtATime } from '#lib/hl7/message-list.ts';
	import { listLineMap, listMessageText, type ListMessageRow, type ListWritten } from '#lib/ipc/message-list.ts';
	import type { TestCase } from '#lib/ipc/testcases.ts';
	import { checkLicense, type LicenseStatus } from '#lib/ipc/licensing.ts';
	import type { MessageTemplate } from '#lib/ipc/templates.ts';
	import { sampleTabLabel, type Sample } from '#lib/ipc/samples.ts';
	import {
		splitLines, segmentSkeleton, wholeTextFrame, focusFrame, frameLineOfSegment, frameSegmentOfLine,
		frameSeparators, frameFieldAt, frameFieldRange, frameInsertionLine, lineAt,
		type FieldTarget, type MessageFrame,
	} from '#lib/hl7/segment-lines.ts';

	// UI state
	let treeWidth = $state(350);
	let draggingTarget = $state<'tree' | 'bottom' | 'inspector' | null>(null);
	let isDragging = $derived(draggingTarget !== null);
	let showTree = $state(true);
	let showInspector = $state(true);
	let showSchemaFields = $state(false);
	let showValidation = $state(false);
	let showCommunication = $state(false);
	let bottomPanelHeight = $state(220);
	/** The bottom panel height before the Communication panel grew it to
	 *  fit, put back when that panel closes (unless the user resized). */
	let heightBeforeCommFit: number | null = null;
	let bottomResizedByUser = false;

	/** The Communication panel needs `extraPx` more to show its tab without
	 *  a scrollbar: grow the bottom panel, up to the most a drag allows. */
	function fitCommunicationPanel(extraPx: number) {
		if (bottomResizedByUser) return;
		const max = Math.floor(window.innerHeight * 0.7);
		const target = Math.min(max, bottomPanelHeight + Math.ceil(extraPx));
		if (target <= bottomPanelHeight) return;
		heightBeforeCommFit ??= bottomPanelHeight;
		bottomPanelHeight = target;
	}
	let inspectorHeight = $state(260);
	let expandedFieldContent = $state<string | null>(null);
	let showAbout = $state(false);
	let showAnonymize = $state(false);
	let showSettings = $state(false);
	let settingsSection = $state('editor');
	let showSchemaExport = $state(false);
	let showFhirRules = $state(false);
	let showFhirPackages = $state(false);
	let showCompare = $state(false);
	let showBatch = $state(false);
	let showBatchAnon = $state(false);
	let showGenerate = $state(false);
	let showActivation = $state(false);
	let showTemplates = $state(false);
	let showSamples = $state(false);
	let showBundleVisualizer = $state(false);
	let showFhirPath = $state(false);
	let showSegmentGrid = $state(false);
	let showInterpretation = $state(false);
	/** The Conversion panel: shown while the active tab holds a Bundle
	 *  converted from an HL7 v2 message (Tools → Convert to FHIR R4). */
	let showConversion = $state(false);
	let segmentGridRequest = $state<{ segment: string; stamp: number } | null>(null);
	let showTestCases = $state(false);
	let showHelp = $state(false);
	let licenseStatus = $state<LicenseStatus | null>(null);
	let theme = $state('dark');
	let localeVersion = $state(0);

	// Subscribe to locale changes to force re-render
	if (typeof window !== 'undefined') {
		subscribeLocale(() => { localeVersion++; });
	}

	// Reactive translate function
	function tr(key: string, params?: Record<string, string | number>): string {
		// Reading localeVersion makes this reactive
		void localeVersion;
		return t(key, params);
	}

	// --- Bottom panel tabs ---
	// The open bottom panels share ONE resizable container and render as tabs.
	type BottomPanelId = 'validation' | 'communication' | 'fhirpath' | 'segments' | 'interpretation' | 'messages' | 'conversion';
	let activeBottomPanel = $state<BottomPanelId>('validation');
	let openBottomPanels = $derived.by<BottomPanelId[]>(() => {
		const out: BottomPanelId[] = [];
		if (showValidation && validationReport) out.push('validation');
		if (showCommunication) out.push('communication');
		// FHIRPath evaluates FHIR only: on an HL7 v2 tab it answered
		// "Message not found". The panel comes back on a FHIR tab.
		if (showFhirPath && activeTab?.parseResult?.format?.startsWith('FHIR')) out.push('fhirpath');
		if (showSegmentGrid && activeTab?.parseResult?.format === 'HL7v2') out.push('segments');
		if (showInterpretation && activeTab?.parseResult?.format === 'HL7v2') out.push('interpretation');
		// A text of several messages has a list, parsed or not.
		if (messageListStore.panelOpen && activeTab?.messageList) out.push('messages');
		if (showConversion && activeTab?.conversion) out.push('conversion');
		return out;
	});
	// Keep the active tab valid when its panel closes (fall back to the first
	// remaining one).
	$effect(() => {
		if (openBottomPanels.length > 0 && !openBottomPanels.includes(activeBottomPanel)) {
			activeBottomPanel = openBottomPanels[0];
		}
	});

	function closeActiveBottomPanel() {
		if (activeBottomPanel === 'validation') showValidation = false;
		else if (activeBottomPanel === 'communication') showCommunication = false;
		else if (activeBottomPanel === 'segments') showSegmentGrid = false;
		else if (activeBottomPanel === 'interpretation') showInterpretation = false;
		else if (activeBottomPanel === 'messages') messageListStore.panelOpen = false;
		else if (activeBottomPanel === 'conversion') showConversion = false;
		else showFhirPath = false;
	}

	/** Toggle a bottom panel; opening one also brings its tab to the front. */
	function toggleBottomPanel(id: BottomPanelId) {
		if (id === 'messages') {
			void toggleMessageList();
			return;
		}
		if (id === 'validation') showValidation = !showValidation;
		else if (id === 'communication') showCommunication = !showCommunication;
		else if (id === 'segments') showSegmentGrid = !showSegmentGrid;
		else if (id === 'interpretation') showInterpretation = !showInterpretation;
		else if (id === 'conversion') showConversion = !showConversion;
		else showFhirPath = !showFhirPath;
		const nowOpen =
			(id === 'validation' && showValidation) ||
			(id === 'communication' && showCommunication) ||
			(id === 'segments' && showSegmentGrid) ||
			(id === 'interpretation' && showInterpretation) ||
			(id === 'conversion' && showConversion) ||
			(id === 'fhirpath' && showFhirPath);
		if (nowOpen) activeBottomPanel = id;
	}

	/** View → Messages. Opening it on a tab of one message says why
	 *  nothing opens; closing it works anywhere. */
	async function toggleMessageList() {
		if (!messageListStore.panelOpen && !activeTab?.messageList) {
			await dialogStore.info(t('list.needsSeveral'));
			return;
		}
		messageListStore.panelOpen = !messageListStore.panelOpen;
		if (messageListStore.panelOpen) activeBottomPanel = 'messages';
	}

	/** View → Conversion. On a tab that holds no converted message it says
	 *  why nothing opens, and the panel stays as it is for the converted
	 *  tabs (it is not on screen here to be closed). */
	async function toggleConversionPanel() {
		if (!activeTab?.conversion) {
			await dialogStore.info(t('conv.panel.none'));
			return;
		}
		toggleBottomPanel('conversion');
	}

	// A file of several messages just opened: its list comes to the front.
	$effect(() => {
		if (messageListStore.frontStamp > 0) untrack(() => { activeBottomPanel = 'messages'; });
	});

	// The list shown is the active tab's; a closed tab's search is forgotten.
	$effect(() => {
		const tab = activeTab;
		void tab?.messageList;
		untrack(() => messageListStore.show(tab));
	});
	$effect(() => {
		const ids = messageStore.tabs.map((x) => x.id);
		untrack(() => messageListStore.forget(ids));
	});

	// Each time the Communication panel opens it may fit itself again; when
	// it closes, the other panels get back the height they had.
	let commWasOpen = false;
	$effect(() => {
		const open = showCommunication;
		if (open && !commWasOpen) bottomResizedByUser = false;
		if (!open && commWasOpen && heightBeforeCommFit !== null) {
			if (!bottomResizedByUser) bottomPanelHeight = heightBeforeCommFit;
			heightBeforeCommFit = null;
		}
		commWasOpen = open;
	});

	/** The listener's console, where received messages not opened in a
	 *  tab (see InboxHeldNotice) can be opened one by one. */
	function showListenerConsole() {
		showCommunication = true;
		activeBottomPanel = 'communication';
	}

	/** A key or a click: someone is at the window, so the listener may
	 *  open received messages in tabs again (AUTO_OPEN_BURST). */
	function noteUserActivity() {
		listenerStore.noteActivity();
	}

	/** A press anywhere outside the editor: a button, the menu, a tab, a
	 *  panel. Whatever it does may need the text, so the keys of a large
	 *  text the editor has not handed over yet go first, before the click
	 *  acts (the menu keeps the editor focused: no blur says so). */
	function handlePointerDown(e: PointerEvent) {
		noteUserActivity();
		if (pressOutsideEditor(e.target)) messageStore.flushEdits();
	}

	// Validation state. Raw: a report is only ever replaced, never edited,
	// and a deep proxy over thousands of issues made every read of them
	// (the panel's filter and sort) go through it.
	let validationReport = $state.raw<ValidationReport | null>(null);
	/** The text the report was made from: a later edit makes it stale. */
	let validatedContent = $state<string | null>(null);
	/** Read one message at a time: the message the report is of. Another
	 *  current message makes it stale too (its issues point at the
	 *  segments of the message it was made for). */
	let validatedFocus = $state<number | null>(null);
	let validationStale = $derived.by(() =>
		validationReport !== null && validatedContent !== null
			&& (!!messageStore.activeTab?.textPending || messageStore.activeTab?.content !== validatedContent
				|| (currentFocus?.index ?? null) !== validatedFocus),
	);

	// The report is global while tabs are per-message: switching tab would
	// otherwise show (and open) the previous tab's results as if they were
	// the current tab's. Reset on switch; F6 re-validates the new tab.
	let lastValidatedTabId = $state<string | null>(null);
	$effect(() => {
		const id = messageStore.activeTabId;
		if (lastValidatedTabId !== null && id !== lastValidatedTabId) {
			validationReport = null;
			showValidation = false;
		}
		lastValidatedTabId = id;
	});

	// Reactive references to the active tab
	let activeTab = $derived(messageStore.activeTab);
	/** The active tab's text is read one message at a time (a log, a text
	 *  over 16 MB): the tree, the panels, validation and the tools describe
	 *  its current message, which `currentFocus` places in the text. */
	let oneAtATime = $derived(readsOneAtATime(activeTab));
	let currentFocus = $derived(oneAtATime ? (activeTab?.messageFocus ?? null) : null);

	/**
	 * The message the tree describes, laid on the editor's lines: its frame
	 * (see MessageFrame) and a way to read a line of the editor (0-based).
	 * Read one message at a time, the lines come from the editor's model:
	 * a log of tens of MB is not split into lines at every click.
	 */
	function messageLines(tab = activeTab): { frame: MessageFrame; line: (i: number) => string; count: () => number } | null {
		if (!tab) return null;
		// The lines as they are now, the latest keys of a large text included.
		messageStore.flushEdits();
		const focus = readsOneAtATime(tab) ? tab.messageFocus : null;
		if (focus) {
			const content = tab.content;
			return {
				frame: focusFrame(focus),
				line: (i) => editorRef?.lineText(i + 1, tab.id) ?? lineAt(content, i),
				count: () => editorRef?.lineCount(tab.id) ?? splitLines(content).length,
			};
		}
		const lines = splitLines(tab.content);
		return { frame: wholeTextFrame(lines), line: (i) => lines[i] ?? '', count: () => lines.length };
	}

	// Initialize app (using $effect instead of onMount which is a server no-op)
	let appInitialized = false;
	$effect(() => {
		if (appInitialized || typeof window === 'undefined') return;
		appInitialized = true;

		// A link no program could open (Linux without xdg-open or gio):
		// the app's dialog says so and holds the address, selectable.
		setOpenFailedHandler((url) => {
			void dialogStore.show({ kind: 'warning', message: t('link.openFailed'), details: url });
		});

		// Load preferences and check license async. We intentionally do NOT
		// create the default "Untitled" tab synchronously here - if a previous
		// session exists we want to restore it instead.
		(async () => {
			let sessionRestored = false;
			try {
				const savedTheme = await getPreference('theme');
				if (savedTheme) {
					theme = savedTheme;
					applyTheme(savedTheme);
				}
				const savedLang = await getPreference('language');
				if (savedLang) setLocale(savedLang as Locale);
				// The database file could not be opened and this run keeps
				// everything in memory: say so once, before anything is
				// restored, and before the user works on in the belief that
				// it is all being kept.
				const dbFallback = await takeDatabaseFallback();
				if (dbFallback) {
					// A second window the single-instance check could not
					// stop (Linux without a D-Bus session bus): the file is
					// fine, but the first window is using it.
					await dialogStore.show({
						kind: 'warning',
						title: t(dbFallback.second_instance ? 'dialog.secondInstanceTitle' : 'dialog.databaseFallbackTitle'),
						message: dbFallback.second_instance
							? t('dialog.secondInstance')
							: t('dialog.databaseFallback', { path: dbFallback.path || '—' }),
						details: dbFallback.reason,
					});
				}
				const savedTreeWidth = await getPreference('tree_width');
				if (savedTreeWidth) treeWidth = parseInt(savedTreeWidth) || 350;
				const savedInspectorHeight = await getPreference('inspector_height');
				if (savedInspectorHeight) inspectorHeight = parseInt(savedInspectorHeight) || 260;
				const savedRestore = await getPreference('restore_session');
				// Off: also clears tabs a version that did not delete them left.
				if (savedRestore === 'false') await sessionStore.setRestoreEnabled(false);
				await fileOpsStore.refreshRecent();
				await editorOptionsStore.loadFromPrefs();
				await messageListStore.loadLayout();

				// On/off choices saved before 1.9.0 as plugin_enabled:<id> preferences;
				// the backend copies them into the plugins folder's state file.
				try {
					const { getAllPreferences } = await import('#lib/ipc/database.ts');
					const { applyPluginOverrides } = await import('#lib/ipc/plugins.ts');
					const prefs = await getAllPreferences();
					const overrides: Record<string, boolean> = {};
					for (const p of prefs) {
						if (p.key.startsWith('plugin_enabled:')) {
							const id = p.key.slice('plugin_enabled:'.length);
							overrides[id] = p.value !== 'false';
						}
					}
					if (Object.keys(overrides).length > 0) {
						await applyPluginOverrides(overrides);
					}
				} catch { /* web mode */ }

				// Notepad++-style tab restore (skip conditions live in the store).
				// An unedited file tab shows its file as it is now; the others
				// parse their stored text. Files gone since are reported once.
				const missing: string[] = [];
				const adopted: Promise<void>[] = [];
				// Only the active tab is loaded now; the others when first shown
				// (see the effect on activeTabId). Reading and parsing ten large
				// files at launch made the start slow and the memory peak high.
				sessionRestored = await sessionStore.restoreFromDisk((tabId, content) => {
					if (tabId === messageStore.activeTabId) {
						adopted.push(loadRestoredTab(tabId, content, missing));
					} else {
						deferredRestore.set(tabId, content);
						adopted.push(fileOpsStore.checkRestoredFile(tabId, missing));
					}
				});
				void Promise.all(adopted).then(async () => {
					if (missing.length > 0) {
						await dialogStore.warning(t('file.missingAtRestore', { paths: missing.join('\n') }), t('file.notFoundTitle'));
					}
				});

				// Unsaved tabs of a run the system ended (log out, shut down)
				// without the window's close request, kept although restore
				// was off: offered once, and the copy deleted either way, as
				// it holds message text; when restored, only once the tabs
				// are kept elsewhere (see finishRecovery).
				const recovered = await sessionStore.loadRecovery();
				if (recovered.length > 0) {
					const restore = await dialogStore.show({
						kind: 'confirm',
						title: t('dialog.recoveryTitle'),
						message: t('dialog.recovery', { names: recovered.map((r) => r.label || t('tab.untitled')).join(', ') }),
						okLabel: t('dialog.recoveryRestore'),
						cancelLabel: t('dialog.recoveryDiscard'),
						showCancel: true,
					});
					if (restore) {
						for (const id of messageStore.appendRecoveredTabs(recovered)) {
							const content = messageStore.tabs.find((x) => x.id === id)?.content ?? '';
							if (id === messageStore.activeTabId) void loadRestoredTab(id, content);
							else deferredRestore.set(id, content);
						}
					}
					await sessionStore.finishRecovery(restore);
				}
			} catch {
				// Running in web-only mode without Tauri backend
			}

			// No session restored → leave zero tabs so the welcome screen
			// renders (first-run onboarding). Any welcome action, paste, or
			// the + button creates the first tab.
			void sessionRestored;
			sessionStore.startupComplete = true;

			// The MLLP listener's received messages are handled for the app's
			// lifetime, not only while the Communication panel is open. Only
			// from here: after a reload of the window the backend listener may
			// still be running, and a message opened in a tab before the
			// session was restored made the restore skip (tabs already open)
			// and the next autosave replace the saved session with that tab.
			void listenerStore.init(openReceivedMessage);

			// Files the app was launched with (double-clicked .hl7), plus
			// files forwarded by later launches (single-instance): both open
			// as tabs in this window. Startup goes on without waiting for
			// them (see launch-files.ts): the close request, the licence and
			// the shortcuts below are set up whatever an open does.
			try {
				const { getLaunchFiles } = await import('#lib/ipc/parser.ts');
				const { listen } = await import('@tauri-apps/api/event');
				await receiveLaunchFiles(
					{
						listen: (handler) => listen<string[]>('app://open-files', (e) => handler(e.payload)),
						drain: getLaunchFiles,
					},
					(p) => fileOpsStore.openPath(p, suppressAutoParse),
				);
			} catch { /* web mode */ }

			// Back in the app after working elsewhere: say which open files
			// another program changed or deleted meanwhile.
			try {
				const { getCurrentWindow } = await import('@tauri-apps/api/window');
				await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
					if (focused) void fileOpsStore.checkAllTabs();
					// Leaving the window (the Start menu or the Dock to shut
					// down, log out...): hand the backend the latest tabs
					// now, as on Windows and macOS the end of the app cannot
					// wait for the window.
					else void sessionStore.flushExitSnapshot();
				});
			} catch { /* web mode */ }
			document.addEventListener('visibilitychange', () => {
				if (document.hidden) void sessionStore.flushExitSnapshot();
			});

			// Closing the window: write the session now (the autosave is
			// debounced, and the last keystrokes were lost), and when no
			// session will bring the tabs back (restore off, or a database
			// in memory: a file that could not be opened, a second window)
			// ask before unsaved work is dropped for good.
			try {
				const { getCurrentWindow } = await import('@tauri-apps/api/window');
				await getCurrentWindow().onCloseRequested(async (event) => {
					const saved = await sessionStore.flush();
					const kept = await sessionStore.tabsKeptOnClose();
					if (kept && !saved && dirtyTabs(messageStore.tabs).length > 0) {
						// The session could not be written (disk full...): the
						// unsaved tabs would not come back. Ask.
						if (!(await dialogStore.confirm(t('dialog.sessionSaveFailed'), t('dialog.unsavedTitle')))) {
							event.preventDefault();
							return;
						}
					} else if (!kept && !(await confirmDiscard(messageStore.tabs))) {
						event.preventDefault();
						return;
					}
					// Asked already, so nothing is to be kept for recovery;
					// and the page goes with the window, and its unload must
					// not ask a second time.
					await sessionStore.closeNormally();
					windowClosing = true;
				});
			} catch { /* web mode */ }

			// The system is ending the app (log out, shut down, SIGTERM or
			// SIGHUP on Linux and macOS): no question can be asked any more.
			// Write the session now, or with restore off hand the backend
			// the unsaved tabs, which it keeps as a recovery copy.
			try {
				const { listen } = await import('@tauri-apps/api/event');
				const { osEndingReady } = await import('#lib/ipc/database.ts');
				await listen('app://os-ending', () => {
					void (async () => {
						try { await sessionStore.flush(); } finally { await osEndingReady().catch(() => {}); }
					})();
				});
			} catch { /* web mode */ }

			try {
				licenseStatus = await checkLicense();
			await shortcutStore.loadFromPrefs();
			} catch {
				// License check failed - treat as trial
			}

			// The backend silently refreshes online-activated licenses near
			// expiry; reload the status so banner and dialog show the new
			// expiry without a restart.
			try {
				const { listen } = await import('@tauri-apps/api/event');
				await listen('license://refreshed', () => {
					void (async () => {
						try { licenseStatus = await checkLicense(); } catch { /* keep old */ }
					})();
				});
			} catch { /* web mode */ }
		})();
	});

	// Session autosave: persist open tabs whenever they change, debounced.
	// Not before startup (restore included) has finished. The store also
	// hands the latest tabs to the backend's memory, sooner, for the moment
	// the system ends the app (the session with restore on, a recovery copy
	// of the unsaved tabs with it off).
	$effect(() => {
		if (!appInitialized || typeof window === 'undefined') return;
		void sessionStore.restoreEnabled;
		if (!sessionStore.startupComplete) return;
		// Track tabs + active id as dependencies
		void messageStore.tabs;
		void messageStore.activeTabId;
		for (const t of messageStore.tabs) {
			void t.content;
			void t.label;
			void t.filePath;
			void t.isModified;
			void t.cursorLine;
			void t.cursorColumn;
		}
		sessionStore.scheduleAutosave();
	});

	function handleTestCaseLoaded(tc: TestCase) {
		showTestCases = false;
		messageStore.newTab();
		const newTab = messageStore.activeTab;
		if (newTab) {
			suppressAutoParse();
			messageStore.updateContent(newTab.id, tc.content);
			// setLabel: the case's own name, kept whatever the language.
			messageStore.setLabel(newTab.id, tc.name);
			autoParse(tc.content);
		}
	}

	function handleSampleSelected(sample: Sample) {
		showSamples = false;
		handleOpenGenerated(sample.content, sampleTabLabel(sample));
	}

	function handleTemplateSelected(template: MessageTemplate) {
		showTemplates = false;
		// Open in new tab
		messageStore.newTab();
		const newTab = messageStore.activeTab;
		if (newTab) {
			suppressAutoParse();
			messageStore.updateContent(newTab.id, template.content);
			messageStore.setLabel(newTab.id, template.name.split(' - ')[0] || template.name);
			// Trigger parse
			autoParse(template.content);
		}
	}

	/**
	 * Help → Check for updates: the same GitHub releases API request as the
	 * daily check (compare versions, then open the release page to
	 * download). The app does not download or install updates itself, and
	 * the privacy page promises the one request to api.github.com.
	 */
	async function handleCheckUpdates() {
		let current = '';
		try {
			const { getVersion } = await import('@tauri-apps/api/app');
			current = await getVersion();
		} catch { /* web mode */ }

		try {
			const { version: latest, url } = await fetchLatestRelease();
			if (current && isNewerVersion(latest, current)) {
				const go = await dialogStore.confirm(
					t('update.available', { version: latest, current }),
					t('update.title'),
				);
				if (go) await openExternal(url);
			} else {
				await dialogStore.info(t('update.upToDate', { current: current || latest }), t('update.title'));
			}
		} catch (e) {
			await dialogStore.error(t('update.checkFailed'), t('update.title'), String(e));
		}
	}

	function applyTheme(t: string) {
		document.documentElement.setAttribute('data-theme', t);
	}

	// --- File operations (logic in fileOpsStore) ---

	// Monaco's programmatic content sync deliberately does not fire
	// onContentChange, so a bare one-shot flag would never be consumed and
	// would swallow the FIRST real user edit instead. Self-expire it after
	// the sync settles.
	let suppressExpiry: ReturnType<typeof setTimeout> | null = null;
	const suppressAutoParse = () => {
		// Keys of a large text still waiting in the editor are handed over
		// first, and parsed: the flag is for the text about to be loaded,
		// not for them.
		messageStore.flushEdits();
		skipNextAutoParse = true;
		if (suppressExpiry) clearTimeout(suppressExpiry);
		suppressExpiry = setTimeout(() => { skipNextAutoParse = false; }, 150);
	};

	async function handleOpenFile() {
		await fileOpsStore.openFromDialog(suppressAutoParse);
	}

	async function handleOpenRecentFile(path: string) {
		await fileOpsStore.openPath(path, suppressAutoParse);
	}

	async function handleSave() {
		await fileOpsStore.saveActive();
	}

	async function handleSaveAs() {
		await fileOpsStore.saveActiveAs();
	}

	async function handleClearRecent() {
		await fileOpsStore.clearRecent();
	}

	// --- Tab operations ---

	function handleNewTab() {
		messageStore.newTab();
	}

	/** Unsaved work in these tabs. Only an untitled tab left empty has
	 *  nothing to lose; a file emptied by the user is an unsaved change. */
	function dirtyTabs(tabs: typeof messageStore.tabs) {
		// An untitled tab typed into is unsaved work only if its text,
		// the latest keys included, is not empty.
		messageStore.flushEdits();
		return tabs.filter((tab) => tab.isModified && (tab.filePath !== null || tab.content.trim() !== ''));
	}

	/** Ask before discarding unsaved changes. True when it is fine to close. */
	async function confirmDiscard(tabs: typeof messageStore.tabs): Promise<boolean> {
		const dirty = dirtyTabs(tabs);
		if (dirty.length === 0) return true;
		const names = dirty.map((tab) => tab.label).join(', ');
		return dialogStore.confirm(t('dialog.discardTabs', { names }), t('dialog.unsavedTitle'));
	}

	/** Set once the window's close request has let it close. */
	let windowClosing = false;

	/**
	 * A reload of the page drops every tab when session restore is off
	 * (and, with it on, the edits the autosave has not written yet). The
	 * app offers no reload: F5 and Ctrl+R are blocked, and so is the
	 * webview's own menu. Anything else that would reload asks first, the
	 * webview's own question standing in for ours, since the page cannot
	 * wait for a dialog of its own while it unloads.
	 */
	function confirmUnload(e: BeforeUnloadEvent) {
		if (windowClosing) return;
		// Keys of a large text the editor had not handed over yet are in
		// no saved session: as good as an autosave still waiting.
		const handedOver = messageStore.flushEdits();
		const dirty = dirtyTabs(messageStore.tabs);
		if (!reloadLosesWork(dirty.length, sessionStore.restoreEnabled, sessionStore.autosavePending || handedOver)) return;
		e.preventDefault();
		// Engines that predate preventDefault() here ask only when this is
		// a non-empty string; current ones show their own text instead.
		e.returnValue = t('dialog.discardTabs', { names: dirty.map((tab) => tab.label).join(', ') });
	}

	async function handleCloseTab(tabId?: string) {
		const id = tabId ?? messageStore.activeTabId;
		const tab = messageStore.tabs.find((x) => x.id === id);
		if (!id || !tab) return;
		if (!(await confirmDiscard([tab]))) return;
		messageStore.closeTab(id);
	}

	async function handleCloseOthers(keepId: string) {
		const others = messageStore.tabs.filter((tab) => tab.id !== keepId);
		if (!(await confirmDiscard(others))) return;
		messageStore.closeOtherTabs(keepId);
	}

	/** Close All leaves no tab, like closing the last one: the welcome
	 *  screen shows. It used to open an empty "Untitled" tab, even when
	 *  chosen from the welcome screen with no tab open. */
	async function handleCloseAllTabs() {
		if (!(await confirmDiscard(messageStore.tabs))) return;
		messageStore.closeAllTabs();
	}

	/** Parse `content` into tab `tabId` — not into whichever tab is active
	 *  when the IPC returns (session restore parses every tab at once). */
	/** Restored tabs not loaded yet, with their stored text. */
	const deferredRestore = new Map<string, string>();

	function loadRestoredTab(tabId: string, content: string, missing: string[] = []): Promise<void> {
		// Tracked so that a save pressed during the read waits for it.
		return messageStore.trackLoad(tabId, fileOpsStore.adoptRestoredTab(tabId, missing).then((reloaded) => {
			if (!reloaded) return parseIntoTab(tabId, content);
		}));
	}

	$effect(() => {
		const id = messageStore.activeTabId;
		if (!id || !deferredRestore.has(id)) return;
		const content = deferredRestore.get(id)!;
		deferredRestore.delete(id);
		void loadRestoredTab(id, content);
	});

	async function parseIntoTab(tabId: string, content: string) {
		const trimmed = content.trim();
		// Typed into while it was parsed: the automatic parse takes over.
		const current = () => messageStore.holds(tabId, content);
		const kind = parseKind(trimmed);
		let parsed = false;
		try {
			if (kind === 'hl7' || kind === 'messages') {
				const tab = messageStore.tabs.find((x) => x.id === tabId);
				const result = await parseMessage(content, undefined, decodedAs(tab), tab && messageListStore.focusLineFor(tab));
				parsed = true;
				if (current()) messageStore.updateParseResult(tabId, result);
			} else if (kind === 'fhir') {
				const result = await parseFhirMessage(content);
				parsed = true;
				if (current()) messageStore.updateParseResult(tabId, result);
			}
		} catch { /* not parseable yet: the tab shows it unparsed */ }
		// Unparsed, it still lists the messages in it, if it holds several.
		if (!parsed) await messageListStore.textParsedWithoutList(tabId, content, kind === 'fhir');
	}

	// --- Editor operations ---

	let skipNextAutoParse = false;
	/** One debounce timer per tab: an edit in one tab followed by a switch
	 *  (or a paste into a new tab) must still get its own tab parsed. */
	const autoParseTimers = new Map<string, ReturnType<typeof setTimeout>>();

	function cancelAutoParse(tabId: string) {
		const timer = autoParseTimers.get(tabId);
		if (timer) clearTimeout(timer);
		autoParseTimers.delete(tabId);
	}

	/** Text the HL7 parser takes: a header (any field separator) after
	 *  what it skips (BOM, blank lines, an MLLP start byte). */
	function looksLikeHl7(trimmed: string): boolean {
		return /^(MSH|FHS|BHS)/.test(trimmed);
	}

	/** Text the FHIR parser takes, as the backend routes it when it opens
	 *  a file: JSON (not an engine log whose lines start with "[" or "{")
	 *  and FHIR XML. */
	function looksLikeFhir(trimmed: string): boolean {
		return detectFhir(trimmed) !== null;
	}

	/** Which parser a text goes to: HL7 v2 (it starts with a header), FHIR,
	 *  or HL7 v2 for a text that may hold several messages after text of
	 *  its own (`messages`: a log, which the backend reads one message at a
	 *  time when it holds two or more, and refuses otherwise). */
	function parseKind(trimmed: string): 'hl7' | 'fhir' | 'messages' | null {
		if (looksLikeHl7(trimmed)) return 'hl7';
		if (looksLikeFhir(trimmed)) return 'fhir';
		return trimmed.includes('MSH') ? 'messages' : null;
	}

	/** The editor's text of tab `tabId`: at every change for a small text,
	 *  `waited` ms after the last key for a large one (see the editor's
	 *  handoff.ts), or when asked for (flushEdits). */
	async function handleContentChange(value: string, tabId: string, waited = 0) {
		if (!messageStore.tabs.some((x) => x.id === tabId)) return;

		// Always save the current editor text to the tab - even if autoparse should be skipped.
		// Previously this return was above updateContent, causing user edits to be lost.
		messageStore.updateContent(tabId, value);

		// Skip auto-parse if content was just set by file open / parse action
		if (skipNextAutoParse) {
			skipNextAutoParse = false;
			return;
		}

		// Debounced auto-parse, after the delay set in Settings → Parser;
		// off there, the message is parsed by Validate / Re-parse only.
		cancelAutoParse(tabId);
		if (!editorOptionsStore.autoParse) return;
		// A text over 16 MB waits longer: each parse sends it all again.
		// Counted from the last key: a large text comes `waited` ms after.
		const parsedBytes = messageStore.tabs.find((x) => x.id === tabId)?.parseResult?.file_size_bytes;
		const delay = autoParseDelay(value.length, parsedBytes, editorOptionsStore.autoParseDelay);
		autoParseTimers.set(tabId, setTimeout(() => {
			autoParseTimers.delete(tabId);
			// Closed meanwhile (its last keys were handed over as it closed):
			// no text of tens of MB sent to be parsed for nothing.
			if (!messageStore.tabs.some((x) => x.id === tabId)) return;
			void autoParse(value, tabId);
		}, Math.max(0, delay - waited)));
	}

	/** A key in a large text, which the editor hands over after a pause:
	 *  the tab is modified at once, and a parse of the text before waits. */
	function handleEdit(tabId: string, changed: boolean) {
		messageStore.markEdited(tabId, changed);
		cancelAutoParse(tabId);
	}

	/** Parse `value` into `tabId` (default: the active tab), if it is still
	 *  that tab's text when the parse returns. */
	async function autoParse(value: string, tabId = messageStore.activeTabId) {
		if (!tabId) return;
		// The parse answers for this tab and this text only: a slower,
		// older parse (a debounced edit overtaken by a paste) or a tab
		// switch in the meantime must not overwrite a newer result. Nor
		// edits of a large text the editor has not handed over yet.
		const current = () => messageStore.holds(tabId, value);
		if (!value || value.length < 10) {
			messageStore.markParseStale(tabId, t('status.parseStaleEmpty'));
			await messageListStore.textParsedWithoutList(tabId, value);
			return;
		}
		const trimmed = value.trim();
		const kind = parseKind(trimmed);
		let parsed = false;
		try {
			if (kind === 'hl7' || kind === 'messages') {
				// Read one message at a time, the parse describes the message
				// at the caret, and brings the list with it.
				const tab = messageStore.tabs.find((x) => x.id === tabId);
				const result = await parseMessage(value, undefined, decodedAs(tab), tab && messageListStore.focusLineFor(tab));
				parsed = true;
				// Background parse while user is typing: update parseResult only,
				// do NOT replace editor content (would reset cursor to 1:1).
				if (current()) {
					messageStore.updateParseResult(tabId, result);
					await revalidateAfterParse(tabId, value, result);
				}
			} else if (kind === 'fhir') {
				const result = await parseFhirMessage(value);
				parsed = true;
				if (current()) {
					messageStore.updateParseResult(tabId, result);
					await revalidateAfterParse(tabId, value);
				}
			} else if (current()) {
				messageStore.markParseStale(tabId, t('status.parseStaleUnknown'));
			}
		} catch (e) {
			// Not valid yet: keep the last parse, but say it is out of date
			// (the tree, status bar and FHIRPath would describe old text).
			// Text that is no message at all says so, not the parser's words.
			if (current()) messageStore.markParseStale(tabId, kind === 'messages' ? t('status.parseStaleUnknown') : parseFailureReason(e));
		}
		// A text the whole-text parse refuses can still hold several
		// messages, or none any more: its list follows the text all the same.
		if (!parsed) await messageListStore.textParsedWithoutList(tabId, value, kind === 'fhir');
	}

	/** A validation report on screen follows the text: re-run it when the
	 *  tab it belongs to is parsed again (the counts and the issue list
	 *  used to keep describing segments that had been deleted). */
	async function revalidateAfterParse(tabId: string, value: string, hl7?: ParseResult) {
		// Read one message at a time, the report follows the current
		// message too: another one, the same text, is validated again.
		const focus = hl7?.focus?.index ?? null;
		if (!validationReport || messageStore.activeTabId !== tabId || (validatedContent === value && validatedFocus === focus)) return;
		const tab = messageStore.activeTab;
		if (!tab || !messageStore.holds(tab.id, value)) return;
		if (!hl7) {
			await runValidation(tab);
			return;
		}
		const still = () => messageStore.activeTabId === tabId && messageStore.holds(tabId, value) && (tab.messageFocus?.index ?? null) === focus;
		// The current message's header cannot be read: say why.
		if (hl7.parse_error) {
			validationReport = unreadableReport(hl7.parse_error);
			validatedContent = value;
			validatedFocus = focus;
			return;
		}
		// The message was just parsed: validate that parse, not a second one.
		try {
			const report = await validateMessage(hl7.message_id);
			if (still()) {
				validationReport = report;
				validatedContent = value;
				validatedFocus = focus;
			}
		} catch { /* keep the old report, marked stale */ }
	}

	// The current message changed without a parse of the text (the caret
	// moved to another, a row was chosen): a report on screen follows it.
	messageListStore.onCurrentMessage = (tabId, result) => {
		const tab = messageStore.tabs.find((x) => x.id === tabId);
		if (tab) void revalidateAfterParse(tabId, tab.content, result);
	};

	/**
	 * Parse Message (F5): alias for Validate. We open the validation panel which
	 * always parses fresh and shows all issues (including parse errors). This
	 * avoids duplication between "parse" and "validate".
	 */
	async function handleParse() {
		await handleValidate();
	}

	/**
	 * Validate the current message. Always parses fresh from the editor content
	 * rather than relying on cached parseResult (which could be stale if the
	 * user edited the text but the parse failed).
	 */
	async function handleValidate() {
		messageStore.flushEdits();
		if (!activeTab?.content?.trim()) {
			if (activeTab) await messageListStore.textParsedWithoutList(activeTab.id, activeTab.content);
			await dialogStore.warning(t('dialog.noMessageToValidate'));
			return;
		}
		// Read one message at a time: the message at the caret.
		const tab = await settleCurrentMessage();
		if (!tab) return;
		showValidation = true;
		activeBottomPanel = 'validation';
		await runValidation(tab);
	}

	/** Parse `tab`'s text afresh, validate it and show the report: read one
	 *  message at a time, of the message at the caret (`focus`). */
	async function runValidation(tab: MessageTab) {
		messageStore.flushEdits();
		const content = tab.content;
		const trimmed = content.trim();
		const done = (report: ValidationReport, focus: number | null = null) => {
			// Another tab since: this report is not for the one on screen.
			if (messageStore.activeTabId !== tab.id) return;
			validationReport = report;
			validatedContent = content;
			validatedFocus = focus;
		};

		// FHIR branch (JSON or XML — the backend routes each to its parser
		// and runs the same rule set on both)
		if (looksLikeFhir(trimmed)) {
			try {
				const result = await parseFhirMessage(trimmed);
				if (messageStore.holds(tab.id, content)) messageStore.updateParseResult(tab.id, result);
				// Real FHIR validation (resourceType, id, per-resource field
				// rules) — mapped into the panel's HL7-shaped report, using
				// the JSON path where a segment reference would go.
				const { validateFhir } = await import('#lib/ipc/validation.ts');
				const fhirReport = await validateFhir(trimmed);
				// Say when conformance was actually checked: a clean report
				// with no profile applied is not the same reassurance.
				const profileNote = fhirReport.profiles_applied
					? [{
						severity: 'info' as const,
						rule_id: 'FHIR',
						segment_idx: null,
						segment_type: null,
						field_position: null,
						message: t('fhir.profilesApplied'),
					}]
					: [];
				done({
					issues: [...profileNote, ...fhirReport.issues.map((i) => ({
						severity: (['error', 'warning', 'info'].includes(i.severity)
							? i.severity
							: 'info') as 'error' | 'warning' | 'info',
						rule_id: i.rule_id || 'FHIR',
						segment_idx: null,
						segment_type: i.path || null,
						field_position: null,
						message: i.message,
					}))],
					error_count: fhirReport.error_count,
					warning_count: fhirReport.warning_count,
					info_count: fhirReport.info_count + profileNote.length,
				});
			} catch (e) {
				done(fhirUnparsedReport(e));
				await messageListStore.textParsedWithoutList(tab.id, content, true);
			}
			return;
		}

		// HL7 v2 branch: try to parse fresh
		try {
			const result = await parseMessage(content, undefined, decodedAs(tab), actionFocusLine(tab));
			if (messageStore.holds(tab.id, content)) messageStore.updateParseResult(tab.id, result);
			const focus = result.focus?.index ?? null;
			// The current message of several, whose header cannot be read.
			if (result.parse_error) {
				done(unreadableReport(result.parse_error), focus);
				return;
			}
			try {
				done(await validateMessage(result.message_id), focus);
			} catch (ve) {
				console.error('Validation IPC error:', ve);
				done(buildSyntheticReport(content, parseFailureReason(ve)));
			}
		} catch (e) {
			// Parse failed - produce a detailed synthetic report explaining why
			console.error('Parse error:', e);
			done(buildSyntheticReport(content, parseFailureReason(e)));
			// The messages in it are listed all the same (see autoParse).
			await messageListStore.textParsedWithoutList(tab.id, content);
		}
	}

	/** The report for the current message of a text read one message at a
	 *  time, whose header cannot be read: why, and what a usable header
	 *  declares. */
	function unreadableReport(parseError: string): ValidationReport {
		const m = messageLines();
		const focus = activeTab?.messageFocus;
		const header = m && focus ? m.line(focus.line).slice(focus.col) : '';
		const issues: ValidationIssue[] = [{
			severity: 'error', rule_id: 'PARSE-001',
			segment_idx: null, segment_type: null, field_position: null,
			message: t('val.genericParseError', { error: parseError }),
		}];
		const hint = delimiterHint(header, parseError);
		if (hint) {
			issues.push({
				severity: 'info', rule_id: 'HINT-001',
				segment_idx: null, segment_type: null, field_position: null,
				message: hint,
			});
		}
		return { issues, error_count: 1, warning_count: 0, info_count: issues.length - 1 };
	}

	/** Build a synthetic validation report when parsing fails. */
	function buildSyntheticReport(content: string, parseError: string): ValidationReport {
		const issues: ValidationIssue[] = [];
		// The first line with something on it, as the parser sees it: blank
		// lines before MSH are skipped there too.
		const firstLine = content.replace(/^[\ufeff\s\x1c]+/, '').split(/[\r\n]/)[0] ?? '';
		const firstSegType = firstLine.substring(0, 3);
		// XML that is no FHIR resource (a CDA document): what the dialog
		// says on opening it, not the checks of an HL7 header.
		const xml = xmlNotFhirHint(content);

		if (xml) {
			issues.push({
				severity: 'error', rule_id: 'PARSE-001',
				segment_idx: null, segment_type: null, field_position: null,
				message: xml,
			});
		} else if (firstLine.length < 8) {
			issues.push({
				severity: 'error', rule_id: 'STRUCT-001',
				segment_idx: null, segment_type: null, field_position: null,
				message: t('val.tooShort'),
			});
		} else if (!/^(MSH|FHS|BHS)/.test(firstLine)) {
			issues.push({
				severity: 'error', rule_id: 'STRUCT-002',
				segment_idx: 0, segment_type: firstSegType || null, field_position: null,
				message: t('val.notMshStart', { found: firstSegType }),
			});
			issues.push({
				severity: 'info', rule_id: 'HINT-001',
				segment_idx: null, segment_type: null, field_position: null,
				message: headerTypoHint(firstLine) ?? t('val.parseFailedHint', { prefix: firstSegType }),
			});
		} else {
			issues.push({
				severity: 'error', rule_id: 'PARSE-001',
				segment_idx: null, segment_type: null, field_position: null,
				message: t('val.genericParseError', { error: parseError }),
			});
			// Delimiters that cannot be used: what a usable declaration is.
			const hint = delimiterHint(firstLine, parseError);
			if (hint) {
				issues.push({
					severity: 'info', rule_id: 'HINT-001',
					segment_idx: null, segment_type: null, field_position: null,
					message: hint,
				});
			}
		}

		return {
			issues,
			error_count: issues.filter(i => i.severity === 'error').length,
			warning_count: issues.filter(i => i.severity === 'warning').length,
			info_count: issues.filter(i => i.severity === 'info').length,
		};
	}

	/** An issue row: select its segment (and field) in the editor and the tree. */
	/** Select a field in the editor and in the tree, from a panel that
	 *  points at it (a validation issue, a value in the interpretation). */
	function selectField(segmentIdx: number, target: FieldTarget) {
		handleTreeNavigateToEditor(segmentIdx, target);
		if (activeTab?.parseResult) {
			treeNavigation = { tabId: activeTab.id, segmentIdx, target, stamp: Date.now() };
		}
	}

	function handleValidationIssueClick(issue: ValidationIssue) {
		if (issue.segment_idx === null || issue.segment_idx === undefined) return;
		// A report of another message than the current one (it follows
		// shortly): its segment numbers are not this message's.
		if ((currentFocus?.index ?? null) !== validatedFocus) return;
		selectField(issue.segment_idx, { field: issue.field_position ?? 0, repetition: null, component: null });
	}

	function handleCursorChange(line: number, column: number) {
		if (messageStore.activeTabId) {
			messageStore.updateCursor(messageStore.activeTabId, line, column);
			messageListStore.cursorAt(line);
		}
	}

	// --- Message list ---

	/** A list row: its message in the editor (the MSH line, centred and
	 *  selected) and in the tree, where the whole text parsed as one
	 *  message has its MSH as a segment. Read one message at a time, the
	 *  row's message becomes the current one, and the tree shows its MSH. */
	function goToMessage(row: ListMessageRow, focus: boolean) {
		const tab = activeTab;
		// A row of another list (another tab's, or before an edit) points
		// at other lines.
		if (!tab || !messageListStore.owns(row)) return;
		const stamp = Date.now();
		editorNavigation = { line: row.line + 1, column: row.col + 1, selectionLength: row.width, stamp, focus };
		if (readsOneAtATime(tab)) {
			void messageListStore.focusMessage(row.index).then((current) => {
				if (current && messageStore.activeTabId === tab.id && tab.messageFocus?.index === row.index) {
					treeNavigation = { tabId: tab.id, segmentIdx: 0, target: null, stamp: Date.now() };
				}
			});
			return;
		}
		if (tab.parseResult?.format === 'HL7v2' && !tab.parseStale) {
			treeNavigation = { tabId: tab.id, segmentIdx: row.seg_ordinal, target: null, stamp };
		}
	}

	/**
	 * View → Next / Previous message: the message after or before the
	 * caret's, its MSH segment selected in the editor and the tree; read
	 * one message at a time, it becomes the current one first. The list
	 * says where the messages are: after an edit the text is parsed first.
	 */
	async function goToAdjacentMessage(step: 1 | -1) {
		const tab = activeTab;
		if (!tab?.messageList) {
			await dialogStore.info(t('list.needsSeveral'));
			return;
		}
		// After an edit, the text parsed and the new list's lines in first.
		const target = await messageListStore.step(tab.id, step, () => refreshList());
		const now = messageStore.activeTab;
		if (!target || !now || now.id !== tab.id || !now.messageList) return;
		const msh = { field: 0, repetition: null, component: null };
		if (readsOneAtATime(now)) {
			if (await messageListStore.focusMessage(target.index)) {
				if (messageStore.activeTabId === now.id) selectField(0, msh);
			} else if (messageStore.activeTabId === now.id) {
				// Not made current (yet): the caret goes there, the tree follows.
				editorNavigation = { line: target.line + 1, column: target.col + 1, selectionLength: 0, stamp: Date.now() };
			}
			return;
		}
		const m = messageLines(now);
		const segIdx = m ? frameSegmentOfLine(m.frame, target.line) : null;
		if (segIdx !== null) selectField(segIdx, msh);
		else editorNavigation = { line: target.line + 1, column: target.col + 1, selectionLength: 0, stamp: Date.now() };
	}

	/** A row of text between messages: its first line in the editor. */
	function goToListLine(line: number, focus: boolean) {
		editorNavigation = { line: line + 1, column: 1, selectionLength: 0, stamp: Date.now(), focus };
	}

	/** A list row's message alone in a new tab ("file.hl7 · #12 ORU^R01"),
	 *  in its file's charset, so that Save As writes it back in it. */
	async function openListMessageInTab(row: ListMessageRow) {
		const tab = activeTab;
		if (!tab) return;
		let text: string | null;
		try {
			text = await messageListStore.messageText(row);
		} catch (e) {
			await dialogStore.error(t('list.readFailed'), undefined, String(e));
			return;
		}
		// Not of the list shown any more: nothing to open.
		if (text === null || messageStore.activeTabId !== tab.id) return;
		const type = messageListStore.cellOf(row, 'type')?.value ?? '';
		handleOpenGenerated(text, t('list.tabLabel', messageTabParams(tab.label, row.index, type)), tab.charset);
	}

	async function copyListMessage(row: ListMessageRow) {
		try {
			const text = await messageListStore.messageText(row);
			if (text !== null) await copyText(text);
		} catch (e) {
			await dialogStore.error(t('list.readFailed'), undefined, String(e));
		}
	}

	/**
	 * The panel's Export → Save the messages shown to a new file: each as
	 * written, without log text or batch envelopes, in the tab's charset;
	 * then an offer to open the file, the way any file is opened. The text
	 * is parsed first when it changed since the list was made, before the
	 * question where and again after it (see the store's writeOut). Over
	 * the file the tab shows, the messages it does not show would be gone
	 * from it, while the tab still holds them all: a note says so, at once
	 * for its own path, from the backend for any other name of it (a link).
	 */
	async function saveListMessages() {
		const tab = activeTab;
		if (!tab?.messageList) return;
		const base = exportBaseName(tab.label, tab.filePath);
		let written: ListWritten | null;
		try {
			written = await messageListStore.saveShown(tab.id, async () => {
				const { save } = await import('@tauri-apps/plugin-dialog');
				const picked = await save({
					title: t('list.saveShown'),
					defaultPath: `${base}-messages.hl7`,
					filters: [{ name: t('filter.hl7'), extensions: ['hl7'] }, { name: t('filter.all'), extensions: ['*'] }],
				});
				if (!picked) return null;
				// The Linux dialog adds no extension to a name typed without one.
				const path = hasExtension(picked) ? picked : await saveTarget(picked, 'hl7', { backendWrites: true });
				if (path && isTabFile(tab, path)) {
					await dialogStore.warning(tabFileNote('messages'));
					return null;
				}
				return path;
			}, () => refreshList());
		} catch (e) {
			const refused = tabFileRefusal('messages', e);
			if (refused) await dialogStore.warning(refused);
			else await dialogStore.error(t('list.saveFailed'), undefined, String(e));
			return;
		}
		if (!written) return;
		if (written.rows === 0) {
			await dialogStore.info(t('list.nothingToSave'));
			return;
		}
		const open = await dialogStore.show({
			kind: 'success',
			message: t(written.rows === 1 ? 'list.saved.one' : 'list.saved', { count: written.rows, file: baseName(written.path) }),
			okLabel: t('list.openSaved'),
			cancelLabel: t('modal.close'),
			showCancel: true,
		});
		if (open) await fileOpsStore.openPath(written.path, suppressAutoParse);
	}

	/** The panel's Export → Export the list as CSV: the rows shown, with the
	 *  columns shown, written by the backend (see saveListMessages). Never
	 *  over the file the tab shows (a log named .csv, a link to it): its
	 *  messages would be replaced by the CSV while the tab still shows them. */
	async function exportListCsv() {
		const tab = activeTab;
		if (!tab?.messageList) return;
		const base = exportBaseName(tab.label, tab.filePath);
		try {
			await messageListStore.exportCsv(tab.id, async () => {
				const { save } = await import('@tauri-apps/plugin-dialog');
				const picked = await save({
					title: t('list.exportCsv'),
					defaultPath: `${base}-list.csv`,
					filters: [{ name: 'CSV', extensions: ['csv'] }],
				});
				const path = picked ? await saveTarget(picked, 'csv', { backendWrites: true }) : null;
				if (path && isTabFile(tab, path)) {
					await dialogStore.warning(tabFileNote('csv'));
					return null;
				}
				return path;
			}, () => refreshList());
		} catch (e) {
			const refused = tabFileRefusal('csv', e);
			if (refused) await dialogStore.warning(refused);
			else await dialogStore.error(t('dialog.exportFailed'), undefined, String(e));
		}
	}

	/** The list describes an earlier text: parse the text now (what the
	 *  automatic parse does, also when it is off). */
	async function refreshList() {
		messageStore.flushEdits();
		const tab = activeTab;
		if (!tab) return;
		cancelAutoParse(tab.id);
		await autoParse(tab.content, tab.id);
	}

	/**
	 * Before an action on "the current message" (Copy, Send, the tools, F6,
	 * Show in Tree, inserting a segment): for a text read one message at a
	 * time, the message at the caret is made the current one, and waited
	 * for (see the store's settle). The caret may have just moved into it
	 * while the current message is still the one it left, which follows
	 * only after a pause: the action must not run on that one. The active
	 * tab to act on, as it is then; null, with a note while the tab is
	 * still the active one, when the caret's message cannot be told.
	 */
	async function settleCurrentMessage(): Promise<MessageTab | null> {
		// The caret's message of the text as it is now: a large text's
		// waiting keys mark its list out of date, and it is parsed again.
		messageStore.flushEdits();
		const tab = activeTab;
		if (!tab) return null;
		if (!readsOneAtATime(tab)) return tab;
		const at = await messageListStore.settle(tab.id, () => refreshList());
		const now = messageStore.activeTab;
		if (at && now?.id === tab.id) return now;
		if (now?.id === tab.id) await dialogStore.warning(t('list.caretUnsettled'));
		return null;
	}

	/** The line (0-based) an action's parse of `tab`'s text is asked to
	 *  describe: once settled, the current message's (see
	 *  settleCurrentMessage). */
	function actionFocusLine(tab: MessageTab): number {
		return readsOneAtATime(tab) && tab.messageFocus ? tab.messageFocus.line : messageListStore.focusLineFor(tab);
	}

	// --- Tree operations ---

	/** Currently selected tree node (for Field Inspector) */
	let selectedTreeNode = $state<TreeNode | null>(null);

	function handleNodeSelect(node: TreeNode | null) {
		selectedTreeNode = node;
	}

	// A tree node belongs to the tab it was clicked in: drop the selection
	// whenever the active tab changes, otherwise the Field Inspector keeps
	// showing e.g. "MSH (0)" from an HL7 tab on top of a FHIR document.
	$effect(() => {
		void messageStore.activeTabId;
		selectedTreeNode = null;
		// The tree is rebuilt for the other tab: a jump asked of the
		// previous one must not replay there.
		treeNavigation = null;
	});

	/** Derive the segment type code (e.g. "PID") for the currently selected tree node. */
	let selectedSegmentType = $derived.by<string | null>(() => {
		if (!selectedTreeNode || !activeTab?.parseResult) return null;
		// A greyed segment of the standard structure: "ghost.OBX[.f5]".
		const ghost = selectedTreeNode.id.match(/^ghost\.([A-Z][A-Z0-9]{2})(?:\.|$)/);
		if (ghost) return ghost[1];
		const parts = selectedTreeNode.id.split('.');
		const segPart = parts.find((p) => p.startsWith('seg'));
		if (!segPart) return null;
		const segIdx = parseInt(segPart.slice(3));
		const segNode = activeTab.parseResult.tree_roots[segIdx];
		if (!segNode) return null;
		// Segment label is "MSH (0)" / "PID (1)" — take the 3-char code
		// ("PIDX (2)" has none: it is no PID).
		const m = segNode.label.match(/^([A-Z][A-Z0-9]{2}) /);
		return m ? m[1] : null;
	});

	function handleFieldExpand(content: string) {
		expandedFieldContent = content;
	}

	/** The editor component: folds long runs visually, expands on request. */
	let editorRef = $state<ReturnType<typeof MonacoEditor> | undefined>(undefined);
	// The edits of a large text the editor hands over after a pause are
	// handed over at once whenever the app needs the text (see flushEdits).
	messageStore.setFlusher(() => editorRef?.flushContent() ?? false);
	/** Folded runs the editor currently shows (status-bar badge). */
	let foldCount = $state(0);

	function handleExpandAll() {
		editorRef?.expandAllFolds();
	}

	/** Show Segment in Tree: select what is under the caret (segment,
	 *  field, repetition, component) in the tree. */
	async function handleEditorNavigateSegment(lineNumber: number, column: number) {
		showTree = true;
		messageStore.flushEdits();
		if (!activeTab?.content) return;
		// Read one message at a time, the caret may be in another message
		// than the tree's (the tree follows after a pause): make it the
		// current one first.
		const tab = await settleCurrentMessage();
		if (!tab) return;
		const m = messageLines(tab);
		if (!m || !tab.parseResult) return;
		// Segment N is not line N + 1 when there are blank lines.
		const segIdx = frameSegmentOfLine(m.frame, lineNumber - 1);
		if (segIdx === null) return;
		const first = frameLineOfSegment(m.frame, 0) ?? 0;
		const target = frameFieldAt(m.frame, segIdx, m.line(lineNumber - 1), column, frameSeparators(m.frame, m.line(first)));
		treeNavigation = {
			tabId: tab.id,
			segmentIdx: segIdx,
			target: target && target.field > 0 ? target : null,
			stamp: Date.now(),  // stamp to force re-trigger even on same target
		};
	}

	/** Tree navigation request from editor: segment index and optional field target */
	let treeNavigation = $state<{ tabId: string; segmentIdx: number; target: FieldTarget | null; stamp: number } | null>(null);

	/** Editor navigation request from tree: scrolls Monaco to a specific position */
	let editorNavigation = $state<{ line: number; column: number; selectionLength: number; stamp: number; focus?: boolean } | null>(null);

	/** Handle a tree node requesting to show its position in the editor */
	/** Open the segment grid on one segment type (tree context menu). */
	function showSegmentInGrid(segmentType: string) {
		segmentGridRequest = { segment: segmentType, stamp: Date.now() };
		showSegmentGrid = true;
		activeBottomPanel = 'segments';
	}

	/** Select a segment, field, repetition or component in the editor: of
	 *  the message the tree describes, wherever it is in the text. */
	function handleTreeNavigateToEditor(segmentIdx: number, target: FieldTarget) {
		const m = messageLines();
		if (!m) return;
		// Blank lines are no segments: count segments, not lines.
		const lineIdx = frameLineOfSegment(m.frame, segmentIdx);
		if (lineIdx === null) return;
		// The separators the message declares in MSH-1/MSH-2, not the usual
		// '|' and '^': the parser honours them, so navigation must too.
		const seps = frameSeparators(m.frame, m.line(frameLineOfSegment(m.frame, 0) ?? 0));
		const { column, length } = frameFieldRange(m.frame, segmentIdx, m.line(lineIdx), target, seps);
		editorNavigation = { line: lineIdx + 1, column, selectionLength: length, stamp: Date.now() };
	}

	/** Insert a skeleton for a standard segment (from a ghost row in the
	 *  structure tree) into the editor at its standard position. */
	async function handleInsertSegment(code: string, afterSegmentIdx: number | null) {
		const clicked = messageStore.activeTab;
		if (!clicked) return;
		// Read one message at a time, the ghost row is of the message the
		// tree shows: if the caret's message is another (or the text was
		// edited into another), the row is of a message no longer shown,
		// and the segment would go into the wrong one.
		const shown = readsOneAtATime(clicked) ? (clicked.messageFocus?.index ?? null) : null;
		const tab = await settleCurrentMessage();
		if (!tab) return;
		if (readsOneAtATime(tab) && tab.messageFocus?.index !== shown) {
			await dialogStore.warning(t('list.messageChanged'));
			return;
		}
		let pipes = 1;
		try {
			const { getSegmentSchema } = await import('#lib/ipc/tables.ts');
			const schema = await getSegmentSchema(code, tab.parseResult?.version ?? '2.5');
			if (schema) {
				// Enough separators to reach the last required field, so the
				// mandatory slots are visible; at least one.
				const lastRequired = schema.fields.filter((f) => f.required).map((f) => f.position);
				pipes = Math.max(1, ...lastRequired);
			}
		} catch { /* skeleton with a single separator */ }
		messageStore.flushEdits();
		const content = tab.content;
		const m = messageLines(tab);
		if (!m) return;
		const lastLine = m.count() - 1;
		// With the message's own separators: a '#'-delimited message got '|'.
		const skeleton = segmentSkeleton(code, pipes, frameSeparators(m.frame, m.line(frameLineOfSegment(m.frame, 0) ?? 0)));
		// Among the segments of the message the tree describes: read one
		// message at a time, that is the current one, not the text's first.
		const at = frameInsertionLine(m.frame, afterSegmentIdx, code, lastLine + 1, m.line(lastLine) === '');
		// Through the editor, as one undoable step: replacing the text
		// wholesale cleared the undo history, edits before it included.
		const viaEditor = messageStore.activeTabId === tab.id && (editorRef?.insertLine(at, skeleton) ?? false);
		if (!viaEditor) {
			const eol = content.includes('\r\n') ? '\r\n' : content.includes('\r') ? '\r' : '\n';
			const lines = splitLines(content);
			lines.splice(at, 0, skeleton);
			messageStore.updateContent(tab.id, lines.join(eol));
		}
		const updated = tab.content;
		// Parse bound to THIS tab id — autoParse resolves the active tab when
		// the IPC returns, and the user may have switched tabs meanwhile.
		cancelAutoParse(tab.id);
		try {
			// The new line is in the current message (a text read one at a time).
			const result = await parseMessage(updated, undefined, decodedAs(tab), readsOneAtATime(tab) ? at : undefined);
			if (messageStore.holds(tab.id, updated)) messageStore.updateParseResult(tab.id, result);
		} catch {
			// Left unparsed; its list follows the text.
			await messageListStore.textParsedWithoutList(tab.id, updated);
		}
	}

	// --- View operations ---

	function handleToggleTree() {
		showTree = !showTree;
	}

	// --- Upgrade prompt helper ---

	async function handleUpgradeError(err: unknown): Promise<boolean> {
		const upgrade = parseUpgradeError(err);
		if (upgrade) {
			// Offer the way to buy right where the need shows up.
			const buy = await dialogStore.show({
				kind: 'info',
				message: t('upgrade.required', { tier: upgrade.tier }),
				okLabel: t('upgrade.seePrices'),
				cancelLabel: t('modal.close'),
				showCancel: true,
			});
			if (buy) await openPricing('upgrade_prompt');
			return true;
		}
		return false;
	}

	// --- Anonymization / Copy / Export ---

	/** The HL7 v2 message a Tools command works on: the editor text of the
	 *  tab the command started on, parsed now (see hl7ToolTarget); read one
	 *  message at a time, its message at the caret. Says why not when there
	 *  is none, and returns null. */
	async function requireHl7(): Promise<{ tabId: string; result: ParseResult } | null> {
		// The text as it is now, the latest keys of a large one included.
		messageStore.flushEdits();
		// Read one message at a time: the message at the caret, made the
		// current one first.
		if (activeTab && readsOneAtATime(activeTab) && !(await settleCurrentMessage())) return null;
		const tab = activeTab;
		if (tab) cancelAutoParse(tab.id);
		const target = await hl7ToolTarget(tab ? { id: tab.id, content: tab.content, listed: readsOneAtATime(tab) } : null, {
			parse: (content) => parseMessage(content, undefined, decodedAs(tab), tab && actionFocusLine(tab)),
			current: () => {
				const now = messageStore.activeTab;
				// Keys typed meanwhile, still waiting in the editor, are a
				// change too.
				return now ? { id: now.id, content: now.textPending ? null : now.content } : null;
			},
			looksLikeHl7,
		});
		if (target.ok) {
			messageStore.updateParseResult(target.tabId, target.result);
			return { tabId: target.tabId, result: target.result };
		}
		switch (target.reason) {
			case 'empty': await dialogStore.warning(t('dialog.parseFirst')); break;
			case 'fhir': await dialogStore.warning(t('dialog.hl7Only')); break;
			case 'notHl7': await dialogStore.warning(t('dialog.notHl7Tool')); break;
			case 'parseFailed': await dialogStore.warning(t('dialog.parseFailedTool', { error: target.error })); break;
			case 'changed': break; // the user moved on: run the command again
		}
		return null;
	}

	async function handleShowAnonymize() {
		const target = await requireHl7();
		// The dialog works on the active tab: it is the one just parsed.
		if (target && messageStore.activeTabId === target.tabId) showAnonymize = true;
	}

	/** Opening FHIRPath on a tab that is not FHIR says why nothing opens;
	 *  closing it works anywhere. */
	async function handleToggleFhirPath() {
		if (!showFhirPath && !activeTab?.parseResult?.format?.startsWith('FHIR')) {
			await dialogStore.warning(t(activeTab?.parseResult ? 'dialog.fhirPathFhirOnly' : 'dialog.parseFirst'));
			return;
		}
		toggleBottomPanel('fhirpath');
	}

	async function handleShowBundleVisualizer() {
		if (!activeTab?.parseResult?.format?.startsWith('FHIR')) {
			await dialogStore.warning(t('dialog.fhirOnly'));
			return;
		}
		showBundleVisualizer = true;
	}

	// --- HL7 v2 → FHIR R4 (Pro) ---

	/** Tools → Convert to FHIR R4: the message at the caret, as the message
	 *  list numbers it, converted into a new FHIR tab, validated, with the
	 *  Conversion panel (see convertToFhir). Community gets the upgrade
	 *  dialog. */
	async function handleConvertToFhir() {
		await convertToFhir({
			flush: () => messageStore.flushEdits(),
			target: requireHl7,
			tab: (id) => {
				const x = messageStore.tabs.find((y) => y.id === id);
				return x && { id: x.id, content: x.content, cursorLine: x.cursorLine, textPending: x.textPending, charset: decodedAs(x) };
			},
			lineMap: listLineMap,
			settings: () => loadConvertSettings(getPreference).catch(() => ({ ...DEFAULT_CONVERT_SETTINGS })),
			convert: convertV2ToFhir,
			upgrade: handleUpgradeError,
			warn: async (message, details) => { await dialogStore.show({ kind: 'warning', message, details }); },
			open: openConversion,
			tr: t,
		});
	}

	/** A converted Bundle in a new tab, validated (Validation panel) and
	 *  described (Conversion panel, in front). */
	async function openConversion(bundle: string, label: string, meta: ConversionMeta) {
		messageStore.newTab();
		const tab = messageStore.activeTab;
		if (!tab) return;
		const tabId = tab.id;
		messageStore.updateContent(tabId, bundle);
		messageStore.setLabel(tabId, label);
		messageStore.setConversion(tabId, meta);
		suppressAutoParse();
		// The switch to the new tab clears the previous tab's report first.
		await tick();
		if (messageStore.activeTabId !== tabId) return;
		showConversion = true;
		showValidation = true;
		activeBottomPanel = 'conversion';
		// Parsed as FHIR and validated: the built-in R4 core, the installed
		// packages and the FHIR rules, as F6 does.
		const now = messageStore.tabs.find((x) => x.id === tabId);
		if (now) await runValidation(now);
		if (messageStore.activeTabId === tabId) activeBottomPanel = 'conversion';
	}

	/** Whether the active tab's conversion can still be shown in its source. */
	let conversionSource = $derived(activeTab?.conversion ? sourceState(activeTab.conversion, messageStore.tabs) : 'closed');

	/** The validation of the converted Bundle as the tab holds it now: errors
	 *  and warnings. Info findings are left out: every Bundle has one (no
	 *  `meta`), and they are in the Validation panel. */
	let conversionValidation = $derived(
		activeTab?.conversion && validationReport && validatedContent === activeTab.content && !activeTab.textPending
			? { errors: validationReport.error_count, warnings: validationReport.warning_count }
			: null,
	);

	/**
	 * A Conversion panel row: its field in the message it came from,
	 * selected in the editor and the tree as a click in the tree does. Only
	 * while the source tab holds the text the message was converted from;
	 * read one message at a time, that message is made the current one.
	 */
	async function showConversionSource(meta: ConversionMeta, loc: ReportLocation) {
		messageStore.flushEdits();
		if (sourceState(meta, messageStore.tabs) !== 'ok') return;
		messageStore.setActiveTab(meta.sourceTabId);
		await tick();
		let tab = messageStore.activeTab;
		if (!tab || tab.id !== meta.sourceTabId) return;
		if (meta.oneAtATime && readsOneAtATime(tab) && tab.messageFocus?.index !== meta.messageIndex) {
			let current = await messageListStore.focusMessage(meta.messageIndex);
			// Its list made before an edit that changed nothing: made again.
			if (!current && messageStore.activeTabId === tab.id && tab.listStale) {
				await refreshList();
				current = await messageListStore.focusMessage(meta.messageIndex);
			}
			tab = messageStore.activeTab;
			if (!current || !tab || tab.id !== meta.sourceTabId || tab.messageFocus?.index !== meta.messageIndex) return;
		}
		const { segmentIdx, target } = sourceTarget(meta, loc);
		if (readsOtherwise(meta, loc)) {
			// The text read whole reads this segment otherwise than the
			// message alone (a log prefix on its MSH line, delimiters of its
			// own): the editor selects the field as the message reads alone,
			// the tree the segment, whose fields it numbers otherwise.
			const m = messageLines(tab);
			const range = m ? ownFieldRange(meta, loc, m.frame, m.line) : null;
			const stamp = Date.now();
			if (range) editorNavigation = { line: range.line + 1, column: range.column, selectionLength: range.length, stamp };
			if (tab.parseResult) treeNavigation = { tabId: tab.id, segmentIdx, target: null, stamp };
			return;
		}
		selectField(segmentIdx, target);
	}

	/** The header lines of a copied report: map, message, resources. */
	function conversionHeader(meta: ConversionMeta): string[] {
		const report = meta.report.value;
		const lines = [mapLine(report, t), `${report.message_type} · v${report.version}`];
		if (meta.messageCount > 1) lines.push(t('conv.panel.messageOf', { number: meta.messageIndex + 1, count: meta.messageCount }));
		lines.push(Object.entries(report.stats.resources).map(([type, n]) => `${type} ${n}`).join(' · '));
		return lines;
	}

	/** Copy report: the report as text, every row, in the user's language. */
	async function copyConversionReport() {
		const meta = activeTab?.conversion;
		if (meta) await copyText(reportText(meta.report.value, t, conversionHeader(meta)));
	}

	/** Export report JSON: the report as the converter made it (codes,
	 *  parameters, positions and values: patient data, in a file the user
	 *  chooses), with the options and the validation. */
	async function exportConversionReport() {
		const tab = activeTab;
		const meta = tab?.conversion;
		if (!tab || !meta) return;
		const source = messageStore.tabs.find((x) => x.id === meta.sourceTabId);
		const text = reportJson(meta.report.value, {
			source: source ? (source.filePath ? baseName(source.filePath) : source.label) : '',
			options: meta.options,
			validation: conversionValidation ?? undefined,
		});
		try {
			const { save } = await import('@tauri-apps/plugin-dialog');
			const path = await save({
				title: t('conv.panel.exportReport'),
				defaultPath: `${exportBaseName(source?.label, source?.filePath)}.conversion.json`,
				filters: [{ name: 'JSON', extensions: ['json'] }],
			});
			const target = path ? await saveTarget(path, 'json') : null;
			if (!target) return;
			await writeExportText(target, text);
		} catch (e) {
			await dialogStore.error(t('dialog.exportFailed'), undefined, String(e));
		}
	}

	function handleAnonymized(text: string) {
		showAnonymize = false;
		// Open anonymized text in a new tab
		messageStore.newTab();
		const newTab = messageStore.activeTab;
		if (newTab) {
			messageStore.updateContent(newTab.id, text);
			// The app's own name: it follows the language.
			messageStore.setLabel(newTab.id, t('tab.anonymized'), 'tab.anonymized');
		}
	}

	/** A message the MLLP listener received (or a console row clicked):
	 *  opened in a fresh tab, so the message in the editor is not lost. */
	function openReceivedMessage(content: string) {
		messageStore.newTab();
		const tab = messageStore.activeTab;
		if (tab) {
			messageStore.updateContent(tab.id, content);
			messageStore.setLabel(tab.id, tr('tab.inbox', { time: new Date().toLocaleTimeString() }));
		}
	}

	/** Open a generated message in a new tab, parse bound to THAT tab id —
	 *  autoParse resolves the active tab after the IPC returns, and when
	 *  opening many messages in a loop that would misattribute results to
	 *  whichever tab ended up active. */
	function handleOpenGenerated(content: string, label: string, charset?: string | null) {
		messageStore.newTab();
		const tab = messageStore.activeTab;
		if (tab) {
			const tabId = tab.id;
			messageStore.updateContent(tabId, content);
			messageStore.setLabel(tabId, label);
			// A message taken from a file keeps the file's charset.
			if (charset !== undefined) messageStore.setCharset(tabId, charset);
			void (async () => {
				try {
					const result = await parseMessage(content, undefined, decodedAs({ charset }));
					suppressAutoParse();
					messageStore.updateParseResult(tabId, result);
				} catch { /* leave unparsed */ }
			})();
		}
	}

	async function handleCompareMessages() {
		messageStore.flushEdits();
		if (messageStore.tabs.length < 2) {
			await dialogStore.warning(t('diff.needTwoTabs'));
			return;
		}
		// Restored tabs not shown yet hold no text (a large file is read
		// back when first shown): load them, or one side of the diff would
		// be empty without a hint.
		const pending = [...deferredRestore];
		deferredRestore.clear();
		await Promise.all(pending.map(([id, content]) => loadRestoredTab(id, content)));
		showCompare = true;
	}

	/** A dialog's title for a command that works on the message of a text
	 *  read one message at a time: which message it is ("Export JSON —
	 *  Message 3 of 120"). `result` is the parse the command works on. */
	function titleFor(title: string, result: ParseResult): string {
		const focus = result.focus;
		const count = result.list?.count;
		if (!focus || !count) return title;
		return t('list.inTitle', { title, current: t('list.current', { index: focus.index + 1, count }) });
	}

	async function handleCopyFull() {
		// The tab content is the full text, edits included (the latest keys
		// of a large text are handed over first).
		messageStore.flushEdits();
		if (!activeTab?.content) {
			await dialogStore.warning(t('dialog.noMessage'));
			return;
		}
		// Read one message at a time, "the message" is the current one, as
		// for Copy Truncated: never tens of MB of log.
		if (readsOneAtATime(activeTab)) {
			const text = await currentMessageText();
			if (text !== null) await copyText(text);
			return;
		}
		await copyText(activeTab.content);
	}

	/**
	 * The current message of the active tab, read one message at a time, as
	 * written in the text (from its MSH to its last segment). After an edit
	 * the text is parsed first: never an earlier version of a message just
	 * changed. Null when there is none (the tab changed meanwhile).
	 */
	async function currentMessageText(): Promise<string | null> {
		messageStore.flushEdits();
		const tab = activeTab;
		if (!tab || !readsOneAtATime(tab)) return null;
		let text: string | null;
		try {
			// The message at the caret, made the current one first.
			text = await messageListStore.currentText(tab.id, () => refreshList());
		} catch (e) {
			await dialogStore.error(t('list.readFailed'), undefined, String(e));
			return null;
		}
		if (text !== null) return text;
		const now = messageStore.activeTab;
		if (now?.id !== tab.id) return null;
		// Parsed again, the text is read whole now: it is the message.
		if (!readsOneAtATime(now)) return now.content;
		await dialogStore.warning(t('list.caretUnsettled'));
		return null;
	}

	/** Put `text` on the clipboard, and say so when the system refuses:
	 *  the clipboard keeps what it had, and the next paste would show it as
	 *  if it were the message. */
	async function copyText(text: string) {
		try {
			await navigator.clipboard.writeText(text);
		} catch {
			await dialogStore.warning(t('dialog.copyFailed'));
		}
	}

	// The Communication panel sends "the message": read one message at a
	// time, the current one, fetched from the list (the text may be tens of
	// MB), and named after it ("log.hl7 · #3 ADT^A01").
	let commFetched = $state.raw<{ key: string; text: string } | null>(null);
	let commKey = $derived(oneAtATime && currentFocus && activeTab?.messageList ? `${activeTab.messageList.id}#${currentFocus.index}` : null);
	$effect(() => {
		const key = commKey;
		const list = activeTab?.messageList?.id;
		const index = currentFocus?.index;
		if (!key || !showCommunication || !list || index === undefined) return;
		untrack(() => {
			if (commFetched?.key === key) return;
			listMessageText(list, index)
				.then((text) => { if (commKey === key) commFetched = { key, text }; })
				.catch(() => { /* the panel shows no message; sending reads it again */ });
		});
	});
	let commMessage = $derived(commKey ? (commFetched?.key === commKey ? commFetched.text : '') : (activeTab?.content ?? ''));
	let commLabel = $derived(
		commKey && activeTab && currentFocus
			? tr('list.tabLabel', messageTabParams(activeTab.label, currentFocus.index, activeTab.parseResult?.message_type ?? ''))
			: (activeTab?.label ?? ''),
	);

	async function handleCopyTruncated() {
		const target = await requireHl7();
		if (!target) return;
		let text: string;
		try {
			// Long fields are cut where the editor folds them (Settings →
			// Parser); "never fold" (0) copies them whole.
			text = await getMessageTruncatedText(target.result.message_id, editorOptionsStore.foldThreshold);
		} catch (e) {
			await dialogStore.error(t('dialog.copyPrepareFailed'), undefined, String(e));
			return;
		}
		await copyText(text);
	}

	async function handleExportJson() {
		await exportStructured('json');
	}

	async function handleExportCsv() {
		await exportStructured('csv');
	}

	/** Tools → Export JSON / CSV: ask where, then write. A blob download
	 *  wrote the file wherever the webview chose (or nowhere), silently. */
	async function exportStructured(kind: 'json' | 'csv') {
		const target = await requireHl7();
		if (!target) return;
		const messageId = target.result.message_id;
		const parsed = target.result;
		const tab = messageStore.tabs.find((x) => x.id === target.tabId);
		const base = exportBaseName(tab?.label, tab?.filePath);
		try {
			const text = kind === 'json' ? await exportAsJson(messageId) : await exportAsCsv(messageId);
			const { save } = await import('@tauri-apps/plugin-dialog');
			const path = await save({
				title: titleFor(t(kind === 'json' ? 'menu.tools.exportJson' : 'menu.tools.exportCsv'), parsed),
				defaultPath: `${base}.${kind}`,
				filters: [{ name: kind.toUpperCase(), extensions: [kind] }],
			});
			const target = path ? await saveTarget(path, kind) : null;
			if (!target) return;
			await writeExportText(target, text);
		} catch (e) {
			if (!(await handleUpgradeError(e))) {
				await dialogStore.error(t('dialog.exportFailed'), undefined, String(e));
			}
		}
	}

	async function handleSetTheme(newTheme: string) {
		theme = newTheme;
		applyTheme(newTheme);
		try { await setPreference('theme', newTheme); } catch { /* web mode */ }
	}

	async function handleSetLanguage(lang: string) {
		setLocale(lang as Locale);
		try { await setPreference('language', lang); } catch { /* web mode */ }
		// Force re-render by updating a reactive state
		theme = theme;
	}

	// --- Drag & Drop ---
	//
	// In Tauri v2 the webview never receives HTML5 drops with files: the OS
	// drop is consumed by Tauri (dragDropEnabled defaults to true) and
	// surfaced as a native drag-drop event carrying real file PATHS. The
	// HTML handlers below only ever fire in web mode, where they remain as
	// a paste-like fallback.
	let dragDropHooked = false;
	$effect(() => {
		if (dragDropHooked || typeof window === 'undefined') return;
		dragDropHooked = true;
		(async () => {
			try {
				const { getCurrentWebview } = await import('@tauri-apps/api/webview');
				await getCurrentWebview().onDragDropEvent((event) => {
					const payload = event.payload;
					if (payload.type !== 'drop') return;
					const paths = payload.paths;
					void (async () => {
						// Sequential: keeps tab order = drop order and avoids
						// interleaved recent-list refreshes.
						for (const p of paths) {
							await fileOpsStore.openPath(p, suppressAutoParse);
						}
					})();
				});
				// AppShell lives for the whole app lifetime — no unlisten needed.
			} catch {
				// Web mode: the HTML5 handlers below do the work.
			}
		})();
	});

	async function handleDragOver(e: DragEvent) {
		e.preventDefault();
		if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
	}

	async function handleDrop(e: DragEvent) {
		e.preventDefault();
		const files = e.dataTransfer?.files;
		if (!files || files.length === 0) return;

		for (const file of Array.from(files)) {
			// Web mode only: the File API has no OS path, so read as text
			try {
				const text = await file.text();
				if (text.startsWith('MSH|')) {
					const result = await parseMessage(text, file.name);
					const id = messageStore.openMessage(result, null, text);
					messageStore.setLabel(id, file.name);
				}
			} catch {
				console.error('Failed to read dropped file:', file.name);
			}
		}
	}

	// --- Splitter ---

	function startDrag(e: MouseEvent) {
		draggingTarget = 'tree';
		e.preventDefault();
	}

	function startBottomDrag(e: MouseEvent) {
		draggingTarget = 'bottom';
		bottomResizedByUser = true;
		e.preventDefault();
	}

	function startInspectorDrag(e: MouseEvent) {
		draggingTarget = 'inspector';
		e.preventDefault();
	}

	function handleMouseMove(e: MouseEvent) {
		if (draggingTarget === 'tree') {
			treeWidth = Math.max(200, Math.min(600, e.clientX));
		} else if (draggingTarget === 'bottom') {
			const windowHeight = window.innerHeight;
			const newHeight = windowHeight - e.clientY - 24; // 24 = status bar height
			bottomPanelHeight = Math.max(100, Math.min(windowHeight * 0.7, newHeight));
		} else if (draggingTarget === 'inspector') {
			const windowHeight = window.innerHeight;
			// Inspector is anchored to the bottom of the tree panel (above status bar)
			const newHeight = windowHeight - e.clientY - 24;
			inspectorHeight = Math.max(100, Math.min(windowHeight * 0.8, newHeight));
		}
	}

	async function stopDrag() {
		if (draggingTarget === 'tree') {
			try { await setPreference('tree_width', String(treeWidth)); } catch { /* web mode */ }
		} else if (draggingTarget === 'inspector') {
			try { await setPreference('inspector_height', String(inspectorHeight)); } catch { /* web mode */ }
		}
		draggingTarget = null;
	}

	// --- Paste handler (fallback for when Monaco doesn't have focus) ---

	async function handlePaste(e: ClipboardEvent) {
		// A paste that lands in any text control (the editor, a search box,
		// the MLLP host, the licence key, FHIRPath...) belongs to that
		// control: this window-level fallback used to replace the whole
		// message with it.
		const inTextControl = (el: EventTarget | null) => el instanceof Element && !!el.closest(
			'input, textarea, select, [contenteditable=""], [contenteditable="true"], .editor-container, .monaco-editor, [role="dialog"], .modal, .modal-overlay',
		);
		if (inTextControl(e.target) || inTextControl(document.activeElement)) return;

		const text = e.clipboardData?.getData('text/plain');
		if (!text) return;
		e.preventDefault();
		// Tens of MB take the window seconds and GB of memory: asked first,
		// as for a large file.
		if (!(await mayLoadPastedText(text))) return;
		// Paste-to-start: into the empty active tab, otherwise into a NEW
		// tab. Never over an existing message, which has no undo here.
		messageStore.flushEdits();
		const active = messageStore.activeTab;
		if (!active || active.content.trim() !== '') messageStore.newTab();
		if (!messageStore.activeTabId) return;
		const pastedInto = messageStore.activeTabId;
		cancelAutoParse(pastedInto);
		messageStore.updateContent(pastedInto, text);

		// Trigger auto-parse
		await autoParse(text, pastedInto);
	}

	// --- Keyboard shortcuts ---

	/** Action handlers mapped by shortcut id. Each runs on the text as it
	 *  is: the keys of a large text the editor has not handed over yet go
	 *  first (Ctrl+S right after typing saves what was typed). */
	const shortcutActions: Record<string, () => void> = afterHandOver({
		'file.open': () => handleOpenFile(),
		'file.save': () => handleSave(),
		'file.saveAs': () => handleSaveAs(),
		'file.closeTab': () => handleCloseTab(),
		'file.newFromTemplate': () => { showTemplates = true; },
		'file.testCases': () => { showTestCases = true; },
		'edit.settings': () => { showSettings = true; },
		'view.toggleTree': () => handleToggleTree(),
		'view.toggleValidation': () => toggleBottomPanel('validation'),
		'view.toggleCommunication': () => toggleBottomPanel('communication'),
		'view.toggleFhirPath': () => { void handleToggleFhirPath(); },
		'view.toggleSegmentGrid': () => toggleBottomPanel('segments'),
		'view.toggleInterpretation': () => toggleBottomPanel('interpretation'),
		'view.toggleMessageList': () => toggleBottomPanel('messages'),
		'view.nextMessage': () => { void goToAdjacentMessage(1); },
		'view.previousMessage': () => { void goToAdjacentMessage(-1); },
		'tools.reparse': () => handleParse(),
		'tools.validate': () => handleValidate(),
		'tools.convertToFhir': () => { void handleConvertToFhir(); },
	}, () => messageStore.flushEdits());

	/**
	 * Edit menu. The menu does not take the focus, so the command goes to
	 * what the user was working in: the editor through its own API, a text
	 * field through execCommand (paste through the clipboard API, since
	 * script-issued 'paste' is blocked).
	 */
	async function handleEditCommand(cmd: 'undo' | 'redo' | 'cut' | 'copy' | 'paste') {
		const el = document.activeElement;
		const field = el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement ? el : null;
		let ok = true;
		if (field && !editorRef?.hasTextFocus()) {
			if (cmd !== 'paste') {
				ok = document.execCommand(cmd);
			} else {
				try {
					const text = await navigator.clipboard.readText();
					field.focus();
					ok = document.execCommand('insertText', false, text);
				} catch {
					ok = false;
				}
			}
		} else if (editorRef && activeTab) {
			ok = await editorRef.runEditCommand(cmd);
		}
		if (!ok && (cmd === 'cut' || cmd === 'copy' || cmd === 'paste')) {
			const key = { cut: 'Ctrl+X', copy: 'Ctrl+C', paste: 'Ctrl+V' }[cmd];
			await dialogStore.info(t('dialog.clipboardBlocked', { keys: displayKeys(key) }));
		}
	}

	/**
	 * App shortcuts, in the capture phase: they must reach the app before
	 * the editor, which otherwise keeps keys it also binds (Ctrl+L, Ctrl+K)
	 * for itself. A binding the user gives an editor key wins over the
	 * editor; the shortcut editor says so when the binding is made.
	 */
	/** F1 shows the manual: it brings an open manual window to the front,
	 *  and opens one otherwise. It used to toggle, so with the manual open F1
	 *  did nothing visible, and after the manual window was closed in a way
	 *  its "destroyed" event did not report, the next F1 only reset the flag
	 *  and a second F1 was needed. */
	async function openHelp() {
		try {
			const { WebviewWindow } = await import('@tauri-apps/api/webviewWindow');
			const open = await WebviewWindow.getByLabel('bridgelab-help');
			if (open) {
				await open.setFocus();
				showHelp = true;
				return;
			}
		} catch { /* not in Tauri: the in-window manual follows the flag */ }
		if (showHelp) {
			// The flag says open but no window is: start over.
			showHelp = false;
			await tick();
		}
		showHelp = true;
	}

	function handleKeydown(e: KeyboardEvent) {
		// Stand down while the ShortcutsEditor is capturing a combo — pressing
		// Ctrl+O to *assign* it must not also open the file picker.
		if (shortcutCapture.active) return;
		if (e.key === 'F1') {
			e.preventDefault();
			e.stopPropagation();
			void openHelp();
			return;
		}
		// Always block F5 in Tauri WebView - it would reload the entire app and lose state
		if (e.key === 'F5') {
			e.preventDefault();
			// If user has F5 assigned to an action, run it; otherwise silently block
			const shortcut = Object.entries(shortcutActions).find(
				([id]) => shortcutStore.get(id) === 'F5'
			);
			if (shortcut && !isModalOpen()) shortcut[1]();
			return;
		}
		// The user's bindings. While a dialog is open their actions wait
		// (Ctrl+N opened a second dialog over Settings, Ctrl+W closed a tab
		// under it), but the keys are still taken, so that ⌘W does not close
		// the window on macOS. F1 above still opens the manual.
		dispatchShortcut(e, shortcutActions, isModalOpen());
	}

	/**
	 * Browser keys that would act on the page itself (see isBrowserKey:
	 * WebView2's reload, print, find...). Runs in the bubble phase, so a
	 * key the editor or a field used (Ctrl+F in the editor opens its Find)
	 * is left alone; the rest are cancelled.
	 */
	function blockBrowserKeys(e: KeyboardEvent) {
		if (e.defaultPrevented) return;
		if (isBrowserKey(e)) e.preventDefault();
	}
</script>

<svelte:window
	onpointerdowncapture={handlePointerDown}
	onkeyupcapture={noteUserActivity}
	onkeydowncapture={handleKeydown}
	onkeydown={blockBrowserKeys}
	onbeforeunload={confirmUnload}
	onmousemove={handleMouseMove}
	onmouseup={stopDrag}
	onpaste={handlePaste}
/>

<div
	class="app-shell"
	ondragover={handleDragOver}
	ondrop={handleDrop}
	role="application"
>
	<!-- Trial/License Banner -->
	{#if licenseStatus}
		<TrialBanner status={licenseStatus} onActivate={() => { showActivation = true; }} />
	{/if}
	<!-- Non-blocking notice pushed by the license server (dismiss clears it) -->
	<LicenseNoticeBanner />
	<UpdateBanner />
	<InboxHeldNotice onShowConsole={showListenerConsole} />

	<!-- Menu Bar -->
	<MenuBar
		recentFiles={fileOpsStore.recentFiles}
		{theme}
		{showTree}
		{showInspector}
		{showSchemaFields}
		onOpenFile={handleOpenFile}
		onSave={handleSave}
		onSaveAs={handleSaveAs}
		onCloseTab={() => handleCloseTab()}
		onCloseAllTabs={handleCloseAllTabs}
		onClearRecent={handleClearRecent}
		onOpenRecentFile={handleOpenRecentFile}
		onNewFromTemplate={() => { showTemplates = true; }}
		onShowSamples={() => { showSamples = true; }}
		onShowTestCases={() => { showTestCases = true; }}
		onParse={handleParse}
		onValidate={handleValidate}
		onToggleValidation={() => toggleBottomPanel('validation')}
		onToggleCommunication={() => toggleBottomPanel('communication')}
		onAnonymize={handleShowAnonymize}
		onShowBundleVisualizer={handleShowBundleVisualizer}
		onConvertToFhir={() => { void handleConvertToFhir(); }}
		onToggleFhirPath={() => { void handleToggleFhirPath(); }}
		onToggleSegmentGrid={() => toggleBottomPanel('segments')}
		onToggleInterpretation={() => toggleBottomPanel('interpretation')}
		onToggleMessageList={() => toggleBottomPanel('messages')}
		onToggleConversion={() => { void toggleConversionPanel(); }}
		onNextMessage={() => { void goToAdjacentMessage(1); }}
		onPreviousMessage={() => { void goToAdjacentMessage(-1); }}
		onCopyFull={handleCopyFull}
		onCopyTruncated={handleCopyTruncated}
		onExportJson={handleExportJson}
		onExportXsd={() => { showSchemaExport = true; }}
		onShowFhirRules={() => { showFhirRules = true; }}
		onShowFhirPackages={() => { showFhirPackages = true; }}
		onExportCsv={handleExportCsv}
		onCompareMessages={handleCompareMessages}
		onBatchValidate={() => { showBatch = true; }}
		onBatchAnonymize={() => { showBatchAnon = true; }}
		onGenerateMessages={() => { showGenerate = true; }}
		onToggleTree={handleToggleTree}
		onToggleInspector={() => { showInspector = !showInspector; }}
		onToggleSchemaFields={() => { showSchemaFields = !showSchemaFields; }}
		onSetTheme={handleSetTheme}
		onSetLanguage={handleSetLanguage}
		onEditCommand={handleEditCommand}
		onShowSettings={() => { settingsSection = 'editor'; showSettings = true; }}
		onShowShortcuts={() => { settingsSection = 'shortcuts'; showSettings = true; }}
		onCheckUpdates={handleCheckUpdates}
		onShowHelp={() => { showHelp = true; }}
		onShowActivation={() => { showActivation = true; }}
		onShowAbout={() => { showAbout = true; }}
	/>

	<!-- Main content area -->
	<div class="main-content">
		<!-- Tree panel -->
		{#if showTree}
			<div class="tree-panel" style="width: {treeWidth}px">
				{#if activeTab?.parseResult}
					<div class="panel-header">
						<span>{tr('tree.header')}</span>
						<span class="panel-badge">{activeTab.parseResult.segment_count}</span>
						<button
							class="inspector-toggle"
							class:active={showInspector}
							title={tr('inspector.title')}
							aria-label={tr('inspector.title')}
							onclick={() => { showInspector = !showInspector; }}
						>
							<svg width="14" height="14" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
								<rect x="1.5" y="2.5" width="13" height="11" rx="1.5" stroke="currentColor" stroke-width="1.2"/>
								<line x1="1.5" y1="7" x2="14.5" y2="7" stroke="currentColor" stroke-width="1.2"/>
								<line x1="4" y1="9.5" x2="12" y2="9.5" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>
								<line x1="4" y1="11.5" x2="10" y2="11.5" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>
							</svg>
						</button>
					</div>
					<div class="tree-scroll">
						<!-- One tree per tab: re-parses of the same tab keep what is
						     expanded and selected, another tab starts fresh. -->
						{#key activeTab.id}
						<MessageTree
							messageId={activeTab.parseResult.message_id}
							roots={activeTab.parseResult.tree_roots}
							version={activeTab.parseResult.version}
							messageType={activeTab.parseResult.message_type}
							format={activeTab.parseResult.format}
							showSchemaFields={showSchemaFields}
							onNodeSelect={handleNodeSelect}
							onFieldExpand={handleFieldExpand}
							navigateTo={treeNavigation?.tabId === activeTab.id ? treeNavigation : null}
							onNavigateToEditor={handleTreeNavigateToEditor}
							onInsertSegment={handleInsertSegment}
							onShowInGrid={showSegmentInGrid}
						/>
						{/key}
					</div>
					{#if showInspector}
						<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
						<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
						<div
							class="inspector-splitter"
							class:active={draggingTarget === 'inspector'}
							role="separator"
							tabindex={0}
							aria-orientation="horizontal"
							onmousedown={startInspectorDrag}
							title={tr('common.dragResize')}
						></div>
						<div class="inspector-wrapper" style="height: {inspectorHeight}px">
							<FieldInspector
								messageId={activeTab.parseResult.message_id}
								version={activeTab.parseResult.version}
								format={activeTab.parseResult.format}
								selectedNode={selectedTreeNode}
								segmentType={selectedSegmentType}
								onViewFullValue={(text) => { expandedFieldContent = text; }}
							/>
						</div>
					{/if}
				{:else}
					<div class="panel-header">
						<span>{tr('tree.header')}</span>
					</div>
					<div class="panel-empty">
						<p>{tr('tree.empty')}</p>
						{#if shortcutStore.get('file.open')}
							<p class="shortcut-hint">{tr('tree.shortcutHint', { keys: displayKeys(shortcutStore.get('file.open')) })}</p>
						{/if}
					</div>
				{/if}
			</div>

			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
			<div
				class="splitter"
				class:active={isDragging}
				role="separator"
				tabindex={0}
				onmousedown={startDrag}
			></div>
		{/if}

		<!-- Editor panel -->
		<div class="editor-panel">
			<!-- Tabs -->
			<EditorTabs
				tabs={messageStore.tabs}
				activeTabId={messageStore.activeTabId}
				onSelectTab={(id) => messageStore.setActiveTab(id)}
				onCloseTab={(id) => handleCloseTab(id)}
				onCloseOthers={(id) => handleCloseOthers(id)}
				onNewTab={handleNewTab}
			/>

			<!-- Editor -->
			<div class="editor-area">
				{#if activeTab}
					<MonacoEditor
						bind:this={editorRef}
						content={activeTab.content}
						readonly={!!activeTab.contentPending}
						docKey={activeTab.id}
						openDocs={messageStore.tabs.map((t) => t.id)}
						cursorLine={activeTab.cursorLine}
						cursorColumn={activeTab.cursorColumn}
						theme={theme === 'light' ? 'bridgelab-light' : 'bridgelab-dark'}
						language={activeTab.parseResult?.format?.startsWith('FHIR JSON') ? 'json'
							: activeTab.parseResult?.format?.startsWith('FHIR XML') ? 'xml'
							: 'hl7v2'}
						options={editorOptionsStore.options}
						onContentChange={handleContentChange}
						onEdit={handleEdit}
						onCursorChange={handleCursorChange}
						onNavigateToSegment={handleEditorNavigateSegment}
						foldThreshold={editorOptionsStore.foldThreshold}
						onFoldCountChange={(n) => { foldCount = n; }}
						onCopyFullMessage={handleCopyFull}
						onCopyTruncatedMessage={handleCopyTruncated}
						navigation={editorNavigation}
						messageRange={messageRange(currentFocus)}
					/>
					{#if messageStore.isLoading(activeTab.id)}
						<!-- A large restored tab takes seconds to read and parse:
						     say so over the (still empty or unparsed) editor. -->
						<div class="editor-loading" role="status">{tr('editor.loadingTab', { name: activeTab.label })}</div>
					{/if}
				{:else if sessionStore.startupComplete}
					<WelcomeScreen
						onOpenFile={handleOpenFile}
						onNewFromTemplate={() => { showTemplates = true; }}
						onShowSamples={() => { showSamples = true; }}
						onShowTestCases={() => { showTestCases = true; }}
						onShowHelp={() => { showHelp = true; }}
						onNewTab={handleNewTab}
						onOpenRecentFile={handleOpenRecentFile}
						onShowGenerate={() => { showGenerate = true; }}
						onShowBatchAnonymize={() => { showBatchAnon = true; }}
						onShowCommunication={() => toggleBottomPanel('communication')}
						onShowSchemaExport={() => { showSchemaExport = true; }}
					/>
				{/if}
			</div>

			<!-- Bottom panel: one shared, resizable container. Open panels are
			     TABS inside it (stacking them at full height pushed the lower
			     ones off-screen). Inactive panels stay mounted but hidden so
			     the Communication panel never loses its listener console. -->
			{#if openBottomPanels.length > 0}
				<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
				<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
				<div
					class="bottom-splitter"
					onmousedown={startBottomDrag}
					role="separator"
					tabindex={0}
				></div>
				<div class="bottom-panel" style="height: {bottomPanelHeight}px">
					<div class="panel-header panel-tab-bar">
						{#each openBottomPanels as p (p)}
							<button
								class="panel-tab"
								class:active={activeBottomPanel === p}
								onclick={() => { activeBottomPanel = p; }}
							>
								{tr(`panel.${p}`)}
							</button>
						{/each}
						<button class="panel-close" onclick={closeActiveBottomPanel}>&times;</button>
					</div>
					{#if showValidation && validationReport}
						<div class="panel-body" class:hidden-panel={activeBottomPanel !== 'validation'}>
							<ValidationPanel
								issues={validationReport.issues}
								errorCount={validationReport.error_count}
								warningCount={validationReport.warning_count}
								infoCount={validationReport.info_count}
								stale={validationStale}
								onIssueClick={handleValidationIssueClick}
							/>
						</div>
					{/if}
					{#if showCommunication}
						<div class="panel-body" class:hidden-panel={activeBottomPanel !== 'communication'}>
							<CommunicationPanel
								currentMessage={commMessage}
								activeTabLabel={commLabel}
								activeTabCharset={activeTab?.charset ?? null}
								onOpenGenerated={handleOpenGenerated}
								onWantsHeight={fitCommunicationPanel}
								freshMessage={oneAtATime ? currentMessageText : undefined}
							/>
						</div>
					{/if}
					{#if showFhirPath && activeTab?.parseResult?.format?.startsWith('FHIR')}
						<div class="panel-body" class:hidden-panel={activeBottomPanel !== 'fhirpath'}>
							<FhirPathPanel messageId={activeTab.parseResult.message_id} stale={activeTab.parseStale ?? null} />
						</div>
					{/if}
					{#if showSegmentGrid && activeTab?.parseResult?.format === 'HL7v2'}
						<div class="panel-body" class:hidden-panel={activeBottomPanel !== 'segments'}>
							<SegmentGridPanel
								messageId={activeTab.parseResult.message_id}
								active={activeBottomPanel === 'segments'}
								request={segmentGridRequest}
								onNavigate={(segIdx, pos) => handleTreeNavigateToEditor(segIdx, { field: pos, repetition: null, component: null })}
							/>
						</div>
					{/if}
					{#if showInterpretation && activeTab?.parseResult?.format === 'HL7v2'}
						<div class="panel-body" class:hidden-panel={activeBottomPanel !== 'interpretation'}>
							<InterpretationPanel
								messageId={activeTab.parseResult.message_id}
								onNavigate={selectField}
							/>
						</div>
					{/if}
					{#if messageListStore.panelOpen && activeTab?.messageList}
						<div class="panel-body" class:hidden-panel={activeBottomPanel !== 'messages'}>
							<MessageListPanel
								info={activeTab.messageList}
								stale={!!activeTab.listStale}
								currentIndex={currentFocus?.index ?? null}
								onGoTo={goToMessage}
								onGoToLine={goToListLine}
								onOpenInTab={(row) => { void openListMessageInTab(row); }}
								onCopy={(row) => { void copyListMessage(row); }}
								onCopyText={(text) => { void copyText(text); }}
								onRefresh={() => { void refreshList(); }}
								onFocusEditor={() => editorRef?.focus()}
								onSaveShown={() => { void saveListMessages(); }}
								onExportCsv={() => { void exportListCsv(); }}
							/>
						</div>
					{/if}
					{#if showConversion && activeTab?.conversion}
						{@const meta = activeTab.conversion}
						<div class="panel-body" class:hidden-panel={activeBottomPanel !== 'conversion'}>
							<ConversionPanel
								{meta}
								source={conversionSource}
								validation={conversionValidation}
								onNavigate={(loc) => { void showConversionSource(meta, loc); }}
								onShowValidation={() => { showValidation = true; activeBottomPanel = 'validation'; }}
								onValidate={() => { void handleValidate(); }}
								onShowBundleVisualizer={() => { void handleShowBundleVisualizer(); }}
								onCopyReport={() => { void copyConversionReport(); }}
								onExportReport={() => { void exportConversionReport(); }}
							/>
						</div>
					{/if}
				</div>
			{/if}
		</div>
	</div>

	<DialogHost
		bind:expandedFieldContent
		bind:showAnonymize
		bind:showAbout
		bind:showBundleVisualizer
		bind:showTestCases
		bind:showTemplates
		bind:showSamples
		bind:showActivation
		bind:showSettings
		bind:showSchemaExport
		bind:showFhirRules
		bind:showFhirPackages
		bind:showBatch
		bind:showBatchAnon
		bind:showGenerate
		bind:showCompare
		bind:showHelp
		bind:licenseStatus
		{settingsSection}
		{theme}
		onTestCaseLoaded={handleTestCaseLoaded}
		onTemplateSelected={handleTemplateSelected}
		onSampleSelected={handleSampleSelected}
		onAnonymized={handleAnonymized}
		onSetTheme={handleSetTheme}
		onOpenRecentFile={(path) => { void handleOpenRecentFile(path); }}
		onOpenGenerated={handleOpenGenerated}
	/>

	<AppDialog />

	<!-- Status bar -->
	<StatusBar
		messageType={activeTab?.parseResult?.message_type}
		version={activeTab?.parseResult?.version}
		format={activeTab?.parseResult?.format}
		segmentCount={activeTab?.parseResult?.segment_count}
		fileSize={activeTab?.parseResult?.file_size_bytes}
		truncationCount={foldCount}
		cursorLine={activeTab?.cursorLine}
		cursorColumn={activeTab?.cursorColumn}
		isModified={activeTab?.isModified ?? false}
		loading={messageStore.isLoading(activeTab?.id)}
		hasTab={!!activeTab}
		parseStale={activeTab?.parseResult ? (activeTab?.parseStale ?? null) : null}
		errorCount={validationReport ? validationReport.error_count : null}
		warningCount={validationReport ? validationReport.warning_count : null}
		onShowValidation={() => { showValidation = true; activeBottomPanel = 'validation'; }}
		onExpandAll={handleExpandAll}
		messageCount={activeTab?.messageList?.count ?? null}
		messageIndex={currentFocus ? currentFocus.index : activeTab?.listStale ? null : messageListStore.cursorMessage}
		onToggleMessages={() => toggleBottomPanel('messages')}
		{oneAtATime}
	/>
</div>

<style>
	.app-shell {
		display: flex;
		flex-direction: column;
		height: 100vh;
		overflow: hidden;
	}

	/* Main content */
	.main-content {
		display: flex;
		flex: 1;
		overflow: hidden;
	}

	.tree-panel {
		display: flex;
		flex-direction: column;
		flex-shrink: 0;
		overflow: hidden;
	}

	.tree-scroll {
		flex: 1 1 auto;
		min-height: 0;
		overflow: hidden;
		display: flex;
		flex-direction: column;
	}

	.tree-scroll :global(.tree-container) {
		flex: 1;
	}

	.inspector-wrapper {
		flex: 0 0 auto;
		min-height: 100px;
		display: flex;
		flex-direction: column;
		overflow: hidden;
	}

	.inspector-splitter {
		flex: 0 0 auto;
		height: 4px;
		background-color: var(--color-border);
		cursor: row-resize;
		transition: background-color 0.15s;
	}

	.inspector-splitter:hover,
	.inspector-splitter.active {
		background-color: var(--color-accent);
	}

	.inspector-toggle {
		margin-left: auto;
		background: none;
		border: 1px solid transparent;
		color: var(--color-text-secondary);
		cursor: pointer;
		padding: 3px 5px;
		border-radius: 3px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		line-height: 1;
	}

	.inspector-toggle:hover {
		background-color: var(--color-bg-tertiary);
		color: var(--color-text-primary);
	}

	.inspector-toggle.active {
		color: var(--color-accent);
		border-color: var(--color-accent);
	}

	.editor-panel {
		display: flex;
		flex-direction: column;
		flex: 1;
		overflow: hidden;
	}

	.editor-area {
		flex: 1;
		overflow: hidden;
		position: relative;
	}

	.editor-loading {
		position: absolute;
		top: 12px;
		left: 50%;
		transform: translateX(-50%);
		z-index: 5;
		padding: 6px 14px;
		border: 1px solid var(--color-border);
		border-radius: 4px;
		background: var(--color-bg-secondary);
		color: var(--color-text-primary);
		font-size: 12px;
		box-shadow: 0 2px 8px rgba(0, 0, 0, 0.25);
		pointer-events: none;
	}

	.bottom-splitter {
		height: 4px;
		cursor: ns-resize;
		background-color: var(--color-border);
		flex-shrink: 0;
	}

	.bottom-splitter:hover {
		background-color: var(--color-accent);
	}

	.bottom-panel {
		display: flex;
		flex-direction: column;
		flex-shrink: 0;
		border-top: 1px solid var(--color-border);
		overflow: hidden;
	}

	.panel-tab-bar { gap: 2px; justify-content: flex-start; }
	.panel-tab {
		padding: 3px 12px;
		border: none;
		border-bottom: 2px solid transparent;
		background: none;
		color: var(--color-text-secondary);
		font-size: 11px;
		font-weight: 600;
		font-family: inherit;
		text-transform: uppercase;
		letter-spacing: 0.5px;
		cursor: pointer;
	}
	.panel-tab:hover { color: var(--color-text-primary); }
	.panel-tab.active {
		color: var(--color-accent);
		border-bottom-color: var(--color-accent);
	}
	.panel-tab-bar .panel-close { margin-left: auto; }

	.panel-body {
		display: flex;
		flex-direction: column;
		flex: 1;
		min-height: 0;
		overflow: hidden;
	}
	.panel-body.hidden-panel { display: none; }

	.panel-close {
		background: none;
		border: none;
		color: var(--color-text-secondary);
		cursor: pointer;
		font-size: 14px;
		line-height: 1;
		padding: 0 4px;
	}

	.panel-close:hover {
		color: var(--color-error);
	}

	.panel-header {
		display: flex;
		justify-content: space-between;
		align-items: center;
		height: 28px;
		padding: 0 12px;
		background-color: var(--color-bg-tertiary);
		font-size: 11px;
		font-weight: 600;
		color: var(--color-text-secondary);
		text-transform: uppercase;
		letter-spacing: 0.5px;
		flex-shrink: 0;
	}

	.panel-badge {
		background-color: var(--color-accent);
		color: var(--color-bg-primary);
		font-size: 10px;
		padding: 1px 6px;
		border-radius: 8px;
	}

	.panel-empty {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		flex: 1;
		color: var(--color-text-secondary);
		font-size: 13px;
		gap: 4px;
	}

	.shortcut-hint {
		font-size: 11px;
		opacity: var(--text-dim, 0.6);
	}

	/* Splitter */
	.splitter {
		width: 4px;
		cursor: col-resize;
		background-color: var(--color-border);
		flex-shrink: 0;
		transition: background-color 0.15s;
	}

	.splitter:hover,
	.splitter.active {
		background-color: var(--color-accent);
	}

</style>
