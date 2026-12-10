<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import CheckCheck from "@lucide/svelte/icons/check-check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import CircleX from "@lucide/svelte/icons/circle-x";
import FoldVertical from "@lucide/svelte/icons/fold-vertical";
import Plus from "@lucide/svelte/icons/plus";
import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
import UnfoldVertical from "@lucide/svelte/icons/unfold-vertical";
import X from "@lucide/svelte/icons/x";
import { onDestroy, tick, untrack } from "svelte";
import { copyText } from "../lib/clipboard.js";
import { type CodeText, codeText } from "../lib/code-copy.js";
import { ask } from "../lib/dialog.js";
import { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import { trailingWhitespaceStart } from "../lib/diff-utils.js";
import { displayColumns } from "../lib/display-columns.js";
import { flattened } from "../lib/display-text.js";
import { errorMessage, reportErrorToast } from "../lib/error-report.js";
import { showFilePathMenu } from "../lib/file-menu.js";
import { isTrunkError, safeInvoke } from "../lib/invoke.js";
import {
	focusInEditable,
	keyInDialog,
	onMac,
	shortcutModifier,
} from "../lib/keyboard.js";
import { lineEndTabStop } from "../lib/line-end.js";
import {
	countUnresolved,
	createMergeEditHistory,
	getConflictIndices,
	isUnresolved,
	lineEndingOf,
	outputLayout,
	outputRegions,
	pickKey,
	sideProgress,
	takeAllCurrent,
	takeAllIncoming,
	takeBoth,
	toggleHunk,
	toggleLine,
} from "../lib/merge-parser.js";
import {
	createMergePicks,
	type MergePicksStore,
	type MergePosition,
} from "../lib/merge-picks.js";
import { conflictNearest } from "../lib/merge-scroll.js";
import {
	buildMergeSideRows,
	CONFLICT_HEADER_HEIGHT,
	type MergeSideRow as FlatRow,
	MERGE_LINE_HEIGHT as LINE_HEIGHT,
	type MergeSide,
	mergeLineHeight,
	mergeScrollLayouts,
	reflowedSideTop,
	type SideLine,
} from "../lib/merge-side-rows.js";
import { measureRowMetrics, type RowMetrics } from "../lib/row-metrics.js";
import { createHorizontalScrollSync } from "../lib/scroll-sync.js";
import type { MergedSpan, MergeSides } from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import ButtonGroup from "../lib/ui/ButtonGroup.svelte";
import Chip from "../lib/ui/Chip.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import GutterGrip from "../lib/ui/GutterGrip.svelte";
import Keycap from "../lib/ui/Keycap.svelte";
import LinkButton from "../lib/ui/LinkButton.svelte";
import Popover from "../lib/ui/Popover.svelte";
import Row from "../lib/ui/Row.svelte";
import StatusPill from "../lib/ui/StatusPill.svelte";
import TextArea from "../lib/ui/TextArea.svelte";
import { registerUpdateBlocker } from "../lib/updates-context.js";
import { windowFor } from "../lib/virtual-window.js";
import DiffTextControls from "./diff/DiffTextControls.svelte";
import FilePathLabel from "./FilePathLabel.svelte";
import MergeOutput from "./MergeOutput.svelte";
import MergeText from "./MergeText.svelte";
import StateGlyph from "./review/StateGlyph.svelte";

interface Props {
	diffPreferences?: DiffPreferences;
	keysActive?: boolean;
	repoPath: string;
	filePath: string;
	unlistedDraft?: boolean;
	onclose: () => void;
	onresolved: () => void;
	picks?: MergePicksStore;
}

let {
	diffPreferences = DiffPreferences.defaults(),
	keysActive = true,
	repoPath,
	filePath,
	unlistedDraft = false,
	onclose,
	onresolved,
	picks = createMergePicks(),
}: Props = $props();

let fullFile = $state(true);
const contextToggleLabel = $derived(
	fullFile ? "Show conflicts with context" : "Show full file",
);

function handleMergeKeydown(event: KeyboardEvent) {
	if (
		!keysActive ||
		event.defaultPrevented ||
		event.isComposing ||
		loading ||
		!displayed ||
		saving
	)
		return;
	const key = event.key;
	if (key === "Enter" && shortcutModifier(event)) {
		// A field outside the editor, or a dialog over it, keeps its own Return.
		const active = document.activeElement;
		if (
			keyInDialog(event) ||
			(focusInEditable(active) && !editorRoot?.contains(active))
		)
			return;
		event.preventDefault();
		if (!event.repeat) handleSaveAndResolve();
		return;
	}
	if (key !== "[" && key !== "]") return;
	if (
		event.metaKey ||
		(event.ctrlKey && !event.getModifierState("AltGraph")) ||
		focusInEditable(document.activeElement) ||
		keyInDialog(event)
	)
		return;

	if (key === "[" ? !hasPrev : !hasNext) return;
	event.preventDefault();
	const pane = panelRefs[1]?.contains(document.activeElement) ? 1 : 0;
	const fromLine = document.activeElement?.closest("[data-gutter-grip]");
	if (key === "[") handlePrevConflict();
	else handleNextConflict();
	const region = conflictIndices[focusedConflictIdx];
	tick().then(() => {
		const source = panelRefs[pane];
		const firstLine =
			fromLine &&
			source?.querySelector<HTMLElement>(
				`[data-conflict="${region}"] [data-gutter-grip]`,
			);
		const control =
			firstLine ||
			source?.querySelector<HTMLElement>(`[data-conflict-header="${region}"]`);
		control?.focus({ preventScroll: true });
	});
}

function openPathMenu(event: MouseEvent) {
	event.preventDefault();
	if (!displayed || loading) return;
	const anchor =
		event.type === "click" &&
		event.detail === 0 &&
		event.currentTarget instanceof HTMLElement
			? event.currentTarget.getBoundingClientRect()
			: undefined;
	void showFilePathMenu({
		repoPath: displayed.repo,
		path: displayed.path,
		anchor,
	}).catch((e) => reportErrorToast(e, "Could not open path menu"));
}

// ---------- Constants ----------
const SIDE_LABEL = {
	ours: "Current (Ours)",
	theirs: "Incoming (Theirs)",
} as const;

// ---------- State ----------
// The displayed path, sides and drafts change together when the selected file is ready.
type FileView = { repo: string; path: string } & (
	| { kind: "ready"; sides: MergeSides; revision: string }
	| { kind: "error"; message: string; retryable: boolean }
	| { kind: "recover"; text: string; reason: string; retryable?: boolean }
);
let view = $state.raw<FileView | null>(null);
let displayed = $derived(view?.kind === "ready" ? view : null);
let sources = $derived(displayed?.sides);
let regions = $derived(sources?.regions ?? []);
let loadVersion = 0;
onDestroy(() => {
	rememberPosition();
	loadVersion++;
	cancelAnimationFrame(scrollRaf);
});
let takenLines = $state<Set<string>>(new Set());
let manualEdit = $state(false);
let manualText = $state("");
let loading = $state(true);
// A binary, deleted or linked side is a fact about the file, so loading it again
// gets the same refusal, and a Retry button there would only promise otherwise.
const UNRESOLVABLE_HERE: ReadonlySet<string> = new Set([
	"binary_conflict",
	"delete_conflict",
	"link_conflict",
]);
let focusedConflictIdx = $state(0);
let saving = $derived(
	!!displayed && picks.isSaving(displayed.repo, displayed.path),
);
type BaseView =
	| { scope: "conflict" | "file"; text: string }
	| { scope: "empty"; text?: undefined };
let baseView = $state.raw<{
	number: number;
	opener: HTMLElement;
	content?: BaseView;
	error?: string;
} | null>(null);

async function showBase(row: FlatRow, opener: HTMLElement) {
	const region = regions[row.regionIdx];
	const baseOid = sources?.base_oid;
	if (loading || !displayed || !baseOid || region?.type !== "conflict") return;
	const request = { number: row.conflictNum, opener };
	baseView = request;
	try {
		const content = await safeInvoke<BaseView>("get_merge_base", {
			path: displayed.repo,
			filePath: displayed.path,
			baseOid,
			selection: {
				ordinal: row.conflictNum - 1,
				ours: region.oursLines,
				theirs: region.theirsLines,
			},
		});
		if (baseView === request) baseView = { ...request, content };
	} catch (e) {
		if (baseView === request)
			baseView = {
				...request,
				error: errorMessage(e, "Could not read the merge base"),
			};
	}
}

function closeBase() {
	const opener = baseView?.opener;
	baseView = null;
	tick().then(() => {
		if (opener?.isConnected) opener.focus({ preventScroll: true });
	});
}

let panelRefs = $state<HTMLElement[]>([]);
let panelScrollTop = $state(0);
let panelViewportHeight = $state(400);

let probe = $state<HTMLElement>();
let oursWidth = $state(0);
let theirsWidth = $state(0);
let metrics = $state.raw<RowMetrics>();
$effect(() => {
	if (probe) metrics = measureRowMetrics(probe);
});
let sideWrapAvailable = $derived(metrics?.monospace ?? true);
let sideWrap = $derived(diffPreferences.wordWrap && sideWrapAvailable);
let sideColumns = $derived(
	sideWrap && metrics?.charWidthPx && oursWidth > 0 && theirsWidth > 0
		? Math.max(
				1,
				Math.floor(Math.min(oursWidth, theirsWidth) / metrics.charWidthPx),
			)
		: 0,
);
// Only visible lines are measured. Keep offscreen estimates until a font's
// glyph widths or inline syntax boundaries give a different browser height.
let measured = $derived.by(() => {
	void regions;
	void oursWidth;
	void theirsWidth;
	void sideColumns;
	void diffPreferences.showInvisibles;
	return new Map<string, number>();
});
let measurementVersion = $state(0);
const watched = new WeakMap<
	Element,
	{ key: string; estimate: number; cache: Map<string, number> }
>();
let heightObserver: ResizeObserver | undefined;
/** Measures the wrapped height of the cell that shows `line`, against the
 *  estimate the rows model makes from the same text. */
function watchWrap(node: HTMLElement, initial: { key: string; text: string }) {
	let line = $state(initial);
	$effect(() => {
		if (!sideColumns) return;
		watched.set(node, {
			key: line.key,
			estimate: mergeLineHeight(line.text, sideColumns),
			cache: measured,
		});
		heightObserver ??= new ResizeObserver((entries) => {
			let changed = false;
			for (const entry of entries) {
				const line = watched.get(entry.target);
				if (!line || !entry.target.isConnected) continue;
				const height = Math.max(LINE_HEIGHT, entry.contentRect.height);
				if ((line.cache.get(line.key) ?? line.estimate) === height) continue;
				if (height === line.estimate) line.cache.delete(line.key);
				else line.cache.set(line.key, height);
				changed = true;
			}
			if (changed) measurementVersion++;
		});
		heightObserver.observe(node);
		return () => {
			heightObserver?.unobserve(node);
			watched.delete(node);
		};
	});
	return {
		update(next: { key: string; text: string }) {
			line = next;
		},
	};
}
onDestroy(() => heightObserver?.disconnect());

let outputColumns = $state(0);
let expandedGaps = $derived.by(() => {
	void fullFile;
	void regions;
	return new Set<number>();
});

// ---------- Derived ----------
let conflictIndices = $derived(getConflictIndices(regions));
let outputLines = $derived(outputRegions(regions, takenLines));
let defaultEnding = $derived(lineEndingOf(regions));
let outputText = $derived(
	manualEdit ? manualText : outputLines.flat().join("\n"),
);
let hasPrev = $derived(focusedConflictIdx > 0);
let hasNext = $derived(focusedConflictIdx < conflictIndices.length - 1);
let hasConflicts = $derived(conflictIndices.length > 0);
let unresolved = $derived(countUnresolved(regions, takenLines));
let needsReview = $derived(manualEdit && unresolved > 0);
// Typed output no longer follows the picks, so nothing in it is marked.
let layout = $derived(manualEdit ? null : outputLayout(regions, takenLines));
// The choices ride the seam of the conflict in view, or the first one left.
let chooserRegion = $derived.by(() => {
	const seams = layout?.seams ?? [];
	const focused = conflictIndices[focusedConflictIdx];
	return (seams.find((seam) => seam.region === focused) ?? seams[0])?.region;
});
let resolvedOutput = $derived(manualEdit || unresolved === 0);
let canSave = $derived(!saving && resolvedOutput);
let editorRoot = $state<HTMLElement>();

function sideCode(side: MergeSide): CodeText {
	return (row) => {
		const line = aligned.rows[row]?.[side];
		return line?.text.replace(/\r$/, "");
	};
}

let aligned = $derived.by(() => {
	void measurementVersion;
	return buildMergeSideRows(
		regions,
		fullFile ? null : diffPreferences.contextLines,
		expandedGaps,
		sideColumns,
		measured,
		sources?.conflict_partners,
	);
});
let visible = $derived(
	windowFor(
		aligned.offsets,
		panelScrollTop,
		panelViewportHeight,
		20 * LINE_HEIGHT,
	),
);
let scrollForPicks = $derived(
	mergeScrollLayouts(aligned, regions, outputColumns),
);
let scrollLayouts = $derived(manualEdit ? null : scrollForPicks(takenLines));
let headerCentres = $derived(
	conflictIndices.map(
		(r) => aligned.regionTops[r] + CONFLICT_HEADER_HEIGHT / 2,
	),
);

// ---------- Data loading ----------
const sourcePath = $derived(filePath);
const sourceRepo = $derived(repoPath);
const sourceUnlisted = $derived(unlistedDraft);
$effect(() => {
	const path = sourcePath;
	const repo = sourceRepo;
	const missing = sourceUnlisted;
	untrack(() => {
		const text = missing ? picks.draftText(repo, path) : undefined;
		if (text === undefined) {
			loadSides({ repo, path });
			return;
		}

		loadVersion++;
		baseView = null;
		view = {
			kind: "recover",
			repo,
			path,
			text,
			reason: "This file is no longer conflicted.",
		};
		loading = false;
	});
});

$effect(() => {
	if (!displayed || loading) return;
	const picked = {
		taken: takenLines,
		typed: manualEdit ? manualText : null,
		selectedOutput: !manualEdit && takenLines.size ? outputText : undefined,
	};
	picks.set(displayed.repo, displayed.path, displayed.revision, picked);
});

// A reply for a file the editor has since moved off is dropped. A file that is
// no longer conflicted (a reset, or a resolve from elsewhere) closes the editor;
// any other failure, a binary side among them, stays on screen with its reason.
function loadSides({ repo, path }: { repo: string; path: string }) {
	if (!loading) rememberPosition();
	const version = ++loadVersion;
	baseView = null;
	loading = true;
	if (view?.repo !== repo) view = null;

	safeInvoke<MergeSides>("get_merge_sides", { path: repo, filePath: path })
		.then((result) => {
			if (version !== loadVersion || path !== filePath || repo !== repoPath)
				return;

			applyOutputEdit = createMergeEditHistory();
			const revision = result.revision;
			const draft = picks.get(repo, path);
			const previous = picks.draftText(repo, path);
			if (
				draft &&
				previous !== undefined &&
				(draft.refusalReason !== undefined || draft.revision !== revision)
			) {
				view = {
					kind: "recover",
					repo,
					path,
					text: previous,
					reason:
						draft.refusalReason ??
						"This conflict changed after you edited Output.",
				};
				loading = false;
				return;
			}
			const kept = draft?.revision === revision ? draft.picks : undefined;
			view = { kind: "ready", repo, path, sides: result, revision };
			takenLines = new Set(kept?.taken);
			lastClickedKey = null;
			manualEdit = kept?.typed != null;
			manualText = kept?.typed ?? "";
			const position = kept?.position;
			if (position) {
				fullFile = position.fullFile;
				expandedGaps = new Set(position.expanded);
			}
			focusedConflictIdx = position?.conflict ?? 0;
			panelScrollTop = position?.sourceTop ?? 0;

			loading = false;
			tick().then(() => {
				if (version === loadVersion) restorePosition(position);
			});
		})
		.catch((e) => {
			if (version !== loadVersion || path !== filePath || repo !== repoPath)
				return;

			const previous = picks.draftText(repo, path);
			if (previous !== undefined) {
				view = {
					kind: "recover",
					repo,
					path,
					text: previous,
					reason: errorMessage(e, "The conflict can no longer be opened."),
					retryable:
						!isTrunkError(e) ||
						(e.code !== "not_conflicted" && !UNRESOLVABLE_HERE.has(e.code)),
				};
				loading = false;
				return;
			}
			if (isTrunkError(e) && e.code === "not_conflicted") {
				onclose();
				return;
			}

			view = {
				kind: "error",
				path,
				repo,
				message: errorMessage(e, "Could not load this conflict"),
				retryable: !(isTrunkError(e) && UNRESOLVABLE_HERE.has(e.code)),
			};
			loading = false;
		});
}

// ---------- Synchronized scroll ----------
const OUTPUT_PANEL = 2;
const syncSourcePan = createHorizontalScrollSync();
const sourceColumns = $derived.by(() => {
	if (sideWrap) return 0;
	let width = 0;
	for (const region of regions) {
		for (const lines of [region.oursLines, region.theirsLines]) {
			for (const line of lines) {
				const columns = /[\t\u0080-\uFFFF]/.test(line)
					? displayColumns(line, 4, false)
					: line.length;
				width = Math.max(width, columns);
			}
		}
	}
	return width;
});

function rememberPosition() {
	if (!displayed) return;
	const output = panelRefs[OUTPUT_PANEL];
	if (!(output instanceof HTMLTextAreaElement)) return;

	picks.rememberPosition(displayed.repo, displayed.path, displayed.revision, {
		conflict: focusedConflictIdx,
		fullFile,
		expanded: [...expandedGaps],
		sourceTop: panelRefs[0]?.scrollTop ?? 0,
		sourceLeft: panelRefs[0]?.scrollLeft ?? 0,
		outputTop: output.scrollTop,
		outputLeft: output.scrollLeft,
		start: output.selectionStart,
		end: output.selectionEnd,
		direction: output.selectionDirection,
	});
}

function restorePosition(position: MergePosition | undefined) {
	for (const pane of panelRefs.slice(0, OUTPUT_PANEL)) {
		if (pane) pane.scrollLeft = position?.sourceLeft ?? 0;
	}
	if (!position) {
		scrollToConflict(0);
		return;
	}

	cancelAnimationFrame(scrollRaf);
	holdScrollEvents();
	scrollPanels(position.sourceTop);
	const output = panelRefs[OUTPUT_PANEL];
	if (output instanceof HTMLTextAreaElement) {
		output.setSelectionRange(position.start, position.end, position.direction);
		output.scrollTop = position.outputTop;
		output.scrollLeft = position.outputLeft;
	}
}

let scrolling = false;
let readingSide: MergeSide = "ours";
let scrollRaf = 0;

function handleScroll(sourceIdx: number) {
	if (scrolling) return;
	const source = panelRefs[sourceIdx];
	if (
		!source ||
		(sourceIdx !== OUTPUT_PANEL && source.scrollTop === panelScrollTop)
	)
		return;
	let sideTop = source.scrollTop;
	if (sourceIdx !== OUTPUT_PANEL)
		readingSide = sourceIdx === 0 ? "ours" : "theirs";
	if (sourceIdx === OUTPUT_PANEL) {
		if (!scrollLayouts) return;
		sideTop = scrollLayouts.toSide(source.scrollTop);
	}
	scrolling = true;
	// Sync other panels immediately (no DOM mutation, so no jitter)
	scrollPanels(sideTop, sourceIdx);
	// Defer virtualization state update to next frame so DOM mutations
	// don't happen mid-scroll (which causes jitter on the source panel)
	cancelAnimationFrame(scrollRaf);
	scrollRaf = requestAnimationFrame(() => {
		panelScrollTop = panelRefs[0]?.scrollTop ?? sideTop;
		if (hasConflicts) {
			focusedConflictIdx = conflictNearest(
				headerCentres,
				panelScrollTop + panelViewportHeight / 2,
			);
		}
		scrolling = false;
	});
}

/** Scroll every panel but `except` to show what the sides show at `sideTop`. */
function scrollPanels(sideTop: number, except = -1) {
	panelRefs.forEach((el, i) => {
		if (!el || i === except) return;
		if (i !== OUTPUT_PANEL) el.scrollTop = sideTop;
		else if (scrollLayouts)
			el.scrollTop = scrollLayouts.toOutput(readingSide, sideTop);
	});
}

function expandGap(row: FlatRow, side: MergeSide, opener: HTMLElement) {
	const moveFocus = document.activeElement === opener;
	readingSide = side;
	expandedGaps = new Set([...expandedGaps, row.regionIdx]);
	if (moveFocus)
		tick().then(() => {
			const pane = panelRefs[side === "ours" ? 0 : 1];
			const first = pane?.querySelector<HTMLElement>(
				`[data-context="${row.regionIdx}-${row.slot}"]`,
			);
			(first ?? pane)?.focus({ preventScroll: true });
		});
}

// Read the old scroll position before the browser clamps it to the new layout.
let previous:
	| {
			model: typeof aligned;
			file: typeof sources;
			full: boolean;
			columns: number;
			measurement: number;
	  }
	| undefined;
$effect.pre(() => {
	const next = {
		model: aligned,
		file: sources,
		full: fullFile,
		columns: sideColumns,
		measurement: measurementVersion,
	};
	const old = previous;
	previous = next;
	if (!old || old.file !== next.file || !old.model.rows.length) return;

	untrack(() => {
		const side = panelRefs[0];
		if (!side) return;
		const anchor =
			old.full !== next.full ||
			old.columns !== next.columns ||
			old.measurement !== next.measurement
				? conflictIndices[focusedConflictIdx]
				: undefined;
		const top = reflowedSideTop({
			before: old.model,
			after: next.model,
			top: side.scrollTop,
			viewport: panelViewportHeight,
			focusedRegion: anchor,
			readingSide,
		});
		cancelAnimationFrame(scrollRaf);
		holdScrollEvents();
		panelScrollTop = top;
		tick().then(() => {
			if (previous !== next) return;
			side.scrollTop = top;
			scrollPanels(side.scrollTop);
			panelScrollTop = side.scrollTop;
		});
	});
});

// A take grows or shrinks the output above the place on screen, so the output
// is lined up again with what the sides show.
$effect(() => {
	if (!scrollLayouts) return;
	const output = panelRefs[OUTPUT_PANEL];
	const side = panelRefs[0];
	if (!output || !side) return;
	holdScrollEvents();
	output.scrollTop = scrollLayouts.toOutput(readingSide, side.scrollTop);
});

/** Ignore the scroll events a programmatic scroll raises until the next frame. */
function holdScrollEvents() {
	scrolling = true;
	requestAnimationFrame(() => {
		scrolling = false;
	});
}

// ---------- Event handlers ----------
function afterDiscardingTypedOutput(action: () => void) {
	if (loading || saving) return;
	if (!manualEdit) {
		action();
		return;
	}

	const version = loadVersion;
	const typed = manualText;
	void ask("Discard the text you typed into the output?", {
		title: "Discard Typed Output",
		kind: "warning",
		okLabel: "Discard",
	}).then((discard) => {
		if (saving || !discard || version !== loadVersion || typed !== manualText)
			return;

		manualEdit = false;
		manualText = "";
		action();
	});
}

function handleTakeAllCurrent() {
	afterDiscardingTypedOutput(() => {
		takenLines = takeAllCurrent(regions);
	});
}

function handleTakeAllIncoming() {
	afterDiscardingTypedOutput(() => {
		takenLines = takeAllIncoming(regions);
	});
}

function handleTakeBoth(regionIdx: number) {
	afterDiscardingTypedOutput(() => {
		takenLines = takeBoth(regionIdx, regions, takenLines);
	});
}

function handleToggleHunk(side: "ours" | "theirs", regionIdx: number) {
	afterDiscardingTypedOutput(() => {
		takenLines = toggleHunk(side, regionIdx, regions, takenLines);
	});
}

let lastClickedKey = $state<string | null>(null);

function isPointerClick(event: MouseEvent) {
	return event.detail > 0;
}

function handleToggleLine(key: string, event: MouseEvent) {
	const extending = isPointerClick(event) && event.shiftKey;
	afterDiscardingTypedOutput(() => toggleLineFrom(key, extending));
}

function toggleLineFrom(key: string, extending: boolean) {
	if (extending && lastClickedKey) {
		// Parse keys: "side-regionIdx-lineIdx"
		const [side, regStr, lineStr] = key.split("-");
		const [lastSide, lastRegStr, lastLineStr] = lastClickedKey.split("-");
		if (side === lastSide && regStr === lastRegStr) {
			const from = Math.min(+lineStr, +lastLineStr);
			const to = Math.max(+lineStr, +lastLineStr);
			// Determine action: if target line is not taken, select the range; otherwise deselect
			const selecting = !takenLines.has(key);
			const result = new Set(takenLines);
			for (let j = from; j <= to; j++) {
				const k = pickKey(side, Number(regStr), j);
				if (selecting) result.add(k);
				else result.delete(k);
			}
			takenLines = result;
			lastClickedKey = key;
			return;
		}
	}
	takenLines = toggleLine(key, takenLines);
	lastClickedKey = key;
}

let applyOutputEdit = createMergeEditHistory();

function handleOutputEdit(e: Event, previousStart?: number) {
	if (loading || saving) return;
	const editor = e.target as HTMLTextAreaElement;
	manualText = applyOutputEdit(
		outputText,
		editor.value,
		defaultEnding,
		previousStart === undefined
			? undefined
			: { start: previousStart, end: editor.selectionEnd },
		(e as InputEvent).inputType,
	);
	manualEdit = true;
}

function handleReset() {
	afterDiscardingTypedOutput(() => {
		takenLines = new Set();
		lastClickedKey = null;
	});
}

function handlePrevConflict() {
	if (!hasPrev) return;
	focusedConflictIdx--;
	scrollToConflict(focusedConflictIdx);
}

function handleNextConflict() {
	if (!hasNext) return;
	focusedConflictIdx++;
	scrollToConflict(focusedConflictIdx);
}

function scrollToConflict(idx: number) {
	const centre = headerCentres[idx];
	const scrollTo = Math.max(0, (centre ?? 0) - panelViewportHeight / 2);
	cancelAnimationFrame(scrollRaf);
	holdScrollEvents();
	scrollPanels(scrollTo);
	panelScrollTop = panelRefs[0]?.scrollTop ?? scrollTo;
}

async function handleSaveAndResolve() {
	if (!displayed || loading || !canSave) return;
	const version = loadVersion;
	const { path, repo } = displayed;
	const edited = manualText;
	const expectedRevision = displayed.revision;
	const submitted = outputText;
	const finish = picks.startSave(repo, path);
	if (!finish) return;

	try {
		if (needsReview) {
			const blocks =
				unresolved === 1 ? "1 conflict had" : `${unresolved} conflicts had`;
			const confirmed = await ask(
				`${blocks} no lines selected before you edited Output. Stage ${flattened(path)} exactly as shown and mark it resolved?`,
				{
					title: "Review Manual Resolution",
					kind: "warning",
					okLabel: "Stage This Output",
				},
			);
			if (
				!confirmed ||
				version !== loadVersion ||
				edited !== manualText ||
				!manualEdit
			)
				return;
		}
		await safeInvoke("save_merge_result", {
			path: repo,
			filePath: path,
			expectedRevision,
			content: submitted,
		});
		picks.forget(repo, path);
		if (version === loadVersion) onresolved();
	} catch (e) {
		if (isTrunkError(e) && typeof e.working_revision === "string") {
			const revision = e.working_revision;
			picks.set(repo, path, revision, { taken: new Set(), typed: submitted });
			if (
				displayed?.repo === repo &&
				displayed.path === path &&
				displayed.revision === expectedRevision
			) {
				view = {
					...displayed,
					revision,
				};
				manualEdit = true;
				manualText = submitted;
			}
		} else if (
			isTrunkError(e) &&
			(e.code === "conflict_changed" || e.code === "merge_recovery_volume")
		) {
			picks.refused(repo, path, expectedRevision, submitted, e.message);
			if (
				!loading &&
				displayed?.repo === repo &&
				displayed.path === path &&
				displayed.revision === expectedRevision
			) {
				view = {
					kind: "recover",
					repo,
					path,
					text: submitted,
					reason: e.message,
				};
			}
		}
		reportErrorToast(e, "Save failed");
	} finally {
		finish();
	}
}

// ---------- Helpers ----------
/** Whether all, some or none of one side's lines in a conflict are taken, in
 *  the values `aria-pressed` takes. */
function sideTaken(
	side: "ours" | "theirs",
	regionIdx: number,
): boolean | "mixed" {
	if (regions[regionIdx]?.type !== "conflict") return false;
	const { taken, total } = sideProgress(side, regionIdx, regions, takenLines);
	if (taken === 0) return false;
	return taken === total ? true : "mixed";
}
registerUpdateBlocker(
	() => "Finish or close the merge editor before restarting.",
);
</script>

<svelte:window onkeydown={handleMergeKeydown} />

{#snippet conflictHeader(side: "ours" | "theirs", row: FlatRow)}
	{@const taken = sideTaken(side, row.regionIdx)}
	{@const progress = sideProgress(side, row.regionIdx, regions, takenLines)}
	{@const name = side === "ours" ? "Current" : "Incoming"}
	<div class="source-divider conflict-header shrink-0 font-sans">
		<Row
			variant="divider"
			reveal="always"
			tone="muted"
			data-conflict-header={row.regionIdx}
			aria-label="Take conflict {row.conflictNum} from {SIDE_LABEL[side]}"
			aria-pressed={taken}
			disabled={saving}
			onclick={() => handleToggleHunk(side, row.regionIdx)}
		>
			{#snippet actions()}
				{#if side === "ours" && sources?.base_oid}
					<Button
						size="sm"
						variant="ghost"
						aria-label="Show merge base for conflict {row.conflictNum}"
						tooltip="Show merge base"
						onclick={(e) => showBase(row, e.currentTarget)}
						>Base</Button
					>
				{/if}
				{#if taken === true}
					<Button
						size="sm"
						variant="ghost"
						disabled={saving}
						aria-label="Remove {name} from conflict {row.conflictNum}"
						onclick={() => handleToggleHunk(side, row.regionIdx)}
						>Remove</Button
					>
				{:else}
					<Button
						size="sm"
						variant={side === "ours" ? "accent" : "incoming"}
						disabled={saving}
						aria-label="{taken
							? `Take Rest of ${name}`
							: `Take ${name}`} for conflict {row.conflictNum}"
						onclick={() => handleToggleHunk(side, row.regionIdx)}
						>{taken ? "Take Rest" : `Take ${name}`}</Button
					>
				{/if}
			{/snippet}
			<span class="text-callout font-semibold text-text"
				>Conflict {row.conflictNum}</span
			>
			{#if taken === true}
				<StatusPill tone="done"
					><StateGlyph state="done" size={12} />Taken</StatusPill
				>
			{:else if taken === "mixed"}
				<StatusPill tone="lane"
					><StateGlyph state="addressed" size={12} />{progress.taken} of
					{progress.total}
					lines</StatusPill
				>
			{:else if isUnresolved(row.regionIdx, regions, takenLines)}
				<StatusPill><StateGlyph state="open" size={12} />Unresolved</StatusPill>
			{:else}
				<StatusPill><StateGlyph state="open" size={12} />Not taken</StatusPill>
			{/if}
		</Row>
	</div>
{/snippet}

{#snippet outputChooser(region: number)}
	{@const number = conflictIndices.indexOf(region) + 1}
	<Popover variant="bar">
		<fieldset
			aria-label="Resolve conflict {number}"
			class="flex items-center gap-2 p-1"
		>
			<StatusPill
				><StateGlyph state="open" size={12} />Conflict {number}</StatusPill
			>
			<ButtonGroup size="sm">
				<Button
					joined
					size="sm"
					variant="accent"
					disabled={saving}
					onclick={() => handleToggleHunk("ours", region)}
					>Take Current</Button
				>
				<Button
					joined
					size="sm"
					disabled={saving}
					onclick={() => handleTakeBoth(region)}
					>Take Both</Button
				>
				<Button
					joined
					size="sm"
					variant="incoming"
					disabled={saving}
					onclick={() => handleToggleHunk("theirs", region)}
					>Take Incoming</Button
				>
			</ButtonGroup>
		</fieldset>
	</Popover>
{/snippet}

{#snippet sourceText(
	line: SideLine,
	spans: readonly MergedSpan[] | undefined,
	index: number,
)}
	{@const text = line.text.endsWith("\r") ? line.text.slice(0, -1) : line.text}
	{@const trailing = diffPreferences.showInvisibles
		? trailingWhitespaceStart(text)
		: text.length}
	<span
		class="select-text cursor-text pl-1 flex-1 min-w-0 overflow-x-clip text-diff-text"
		data-code-line
		data-row={index}
		class:whitespace-pre={!sideWrap}
		class:whitespace-break-spaces={sideWrap}
		class:self-start={sideWrap}
		use:watchWrap={{ key: line.key, text: line.text }}
		class:break-all={sideWrap}
		>{#if spans?.length}
			{#each spans as span}
				{@const token = text.slice(span.start, span.end)}
				{#if span.emphasized}
					<mark class="merge-word"
						><MergeText
							text={token}
							showInvisibles={diffPreferences.showInvisibles}
							trailingStart={trailing - span.start}
						/></mark
					>
				{:else}
					<span class={span.syntax_class}
						><MergeText
							text={token}
							showInvisibles={diffPreferences.showInvisibles}
							trailingStart={trailing - span.start}
						/></span
					>
				{/if}
			{/each}
		{:else}
			<MergeText
				{text}
				showInvisibles={diffPreferences.showInvisibles}
				trailingStart={trailing}
			/>
		{/if}<span class="line-end" aria-hidden="true">{"\t"}</span></span
	>
{/snippet}

{#snippet conflictLine(
	row: FlatRow,
	line: SideLine,
	spans: readonly MergedSpan[] | undefined,
	index: number,
)}
	{@const taken = takenLines.has(line.key)}
	<div
		class="merge-line shrink-0 flex min-w-0"
		class:taken
		data-conflict={row.regionIdx}
		style:height="{row.height}px"
	>
		<div class="source-gutter">
			<GutterGrip
				aria-pressed={taken}
				aria-label={`${line.lineNum} ${line.text}`}
				title={taken
					? "Remove this line from Output"
					: "Take this line into Output"}
				disabled={saving}
				onclick={(e: MouseEvent) => handleToggleLine(line.key, e)}
			>
				<span
					class="line-no shrink-0 text-right pr-2 text-text-muted select-none"
					>{line.lineNum}</span
				>
				<span class="w-5 shrink-0 flex justify-center">
					{#if taken}
						<span class="icon-taken"
							><Check size={14} class="text-success" /></span
						>
						<span class="icon-remove"
							><CircleX size={14} class="text-danger" /></span
						>
					{:else}
						<span class="icon-add"
							><Plus size={14} class="text-text-muted" /></span
						>
					{/if}
				</span>
			</GutterGrip>
		</div>
		{@render sourceText(line, spans, index)}
	</div>
{/snippet}

{#snippet sourceHeader(
	side: "ours" | "theirs",
	revision: string | null | undefined,
	take: () => void,
)}
	{@const label = side === "ours" ? "Current" : "Incoming"}
	<div
		class="h-bar bg-surface border-b border-border flex items-center px-2 gap-2 shrink-0"
	>
		<span
			class="flex flex-1 min-w-0 items-center gap-2"
			title={revision ? `${label} · ${flattened(revision)}` : SIDE_LABEL[side]}
		>
			<span class="shrink-0 text-callout font-semibold text-text">{label}</span>
			{#if revision}
				<Chip variant="label" tone="lane" truncate
					><span>{flattened(revision)}</span></Chip
				>
			{/if}
		</span>
		<Button
			size="sm"
			variant={side === "ours" ? "accent" : "incoming"}
			disabled={saving || !hasConflicts}
			onclick={take}
			aria-label="Take All {label}"
			tooltip="Take All {label}"
		>
			<span class="take-all-text"
				>Take All<span class="take-side-name">{` ${label}`}</span></span
			>
			<span class="take-all-icon"><CheckCheck size={14} /></span>
		</Button>
	</div>
{/snippet}

{#snippet sideRows(side: MergeSide, highlights: MergeSides["ours_spans"])}
	<div aria-hidden="true" class="flex h-0 overflow-hidden">
		<span class="line-no shrink-0"></span
		><span class="w-5 shrink-0 mr-1"></span>
		{#if side === "ours"}
			<span
				class="flex-1 min-w-0"
				bind:this={probe}
				bind:clientWidth={oursWidth}
			></span>
		{:else}
			<span class="flex-1 min-w-0" bind:clientWidth={theirsWidth}></span>
		{/if}
	</div>
	<div
		data-code-selection
		{@attach codeText(sideCode(side))}
		style:--code-tab-stop={lineEndTabStop(sourceColumns)}
		class:min-w-full={!sideWrap}
		style:width={!sideWrap
			? `calc(${sourceColumns}ch + 18 * var(--u))`
			: undefined}
	>
		<div class="shrink-0" style:height="{visible.offsetTop}px"></div>
		{#each aligned.rows.slice(
			visible.start,
			visible.end,
		) as row, i (`${row.regionIdx}:${row.slot}`)}
			{@const line = row[side]}
			{#if row.type === "conflict-header"}
				{@render conflictHeader(side, row)}
			{:else if row.type === "gap"}
				{@const count = row.hiddenBySide[side]}
				{@const label = count
					? `${count} hidden ${count === 1 ? "line" : "lines"}`
					: "hidden context on other side"}
				<div class="source-divider" style:height="{row.height}px">
					<Row
						variant="divider"
						tone="muted"
						aria-label="Expand {label}"
						onclick={(e) => expandGap(row, side, e.currentTarget)}
					>
						<ChevronDown size={14} />
						{label}
					</Row>
				</div>
			{:else if !line}
				<div class="shrink-0" style:height="{row.height}px"></div>
			{:else if row.type === "conflict-line"}
				{@render conflictLine(
					row,
					line,
					highlights?.[line.lineNum],
					visible.start + i,
				)}
			{:else}
				<div
					tabindex="-1"
					data-context={`${row.regionIdx}-${row.slot}`}
					class="flex shrink-0 bg-transparent"
					style:height="{row.height}px"
				>
					<span class="source-gutter flex bg-bg">
						<span
							class="line-no shrink-0 text-right pr-2 text-text-muted select-none"
							>{line.lineNum}</span
						>
						<span class="w-5 shrink-0"></span>
					</span>
					{@render sourceText(
						line,
						highlights?.[line.lineNum],
						visible.start + i,
					)}
				</div>
			{/if}
		{/each}
		<div
			class="shrink-0"
			style:height="{visible.totalHeight - aligned.offsets[visible.end]}px"
		></div>
	</div>
{/snippet}

<section
	bind:this={editorRoot}
	aria-label="Merge editor"
	class="h-full flex flex-col bg-bg"
	aria-busy={loading}
	inert={loading && !!view}
>
	{#if !view}
		<!-- Loading state -->
		<div
			class="flex-1 flex items-center justify-center text-text-muted text-body"
		>
			Loading merge editor...
		</div>
	{:else if view.kind === "recover"}
		{@const draft = view}
		<section
			class="flex flex-1 min-h-0 flex-col gap-2 p-2"
			aria-label="Recover merge draft"
		>
			<div class="flex items-center justify-between gap-2">
				<span class="text-callout text-text"
					><FilePathLabel path={draft.path} /></span
				>
				<Button size="sm" aria-label="Close merge editor" onclick={onclose}
					>Close</Button
				>
			</div>
			<p class="text-body text-text"
				>{draft.reason} Your previous Output is available to copy.</p
			>
			<div class="flex-1 min-h-0 bg-bg font-mono text-callout leading-code">
				<TextArea
					variant="code"
					fill
					readonly
					aria-label="Previous merge draft"
					value={draft.text}
				/>
			</div>
			<div class="flex flex-wrap justify-end gap-2">
				{#if draft.retryable}
					<Button
						size="sm"
						onclick={() => loadSides({ repo: draft.repo, path: draft.path })}
						>Retry</Button
					>
				{/if}
				<Button size="sm" onclick={() => copyText(draft.text, "merge draft")}
					>Copy draft</Button
				>
				<Button
					size="sm"
					onclick={() => {
						const close = unlistedDraft;
						picks.forget(draft.repo, draft.path);
						if (close) onclose();
						else loadSides({ repo: draft.repo, path: draft.path });
					}}
					>{unlistedDraft
						? "Discard draft"
						: "Discard draft and reopen"}</Button
				>
			</div>
		</section>
	{:else if view.kind === "error"}
		<!-- Error state -->
		<div
			class="flex-1 flex flex-col items-center justify-center gap-2 text-text-muted text-body"
		>
			<span class="text-diff-delete">{view.message}</span>
			<Button size="sm" aria-label="Close merge editor" onclick={onclose}
				>Close</Button
			>
			{#if view.retryable}
				<Button
					size="sm"
					onclick={() => loadSides({ repo: repoPath, path: filePath })}
					>Retry</Button
				>
			{/if}
		</div>
	{:else if displayed}
		<section
			aria-label="Merge file controls"
			class="h-bar bg-surface shadow-hairline flex items-center gap-1 px-2 shrink-0"
		>
			<span class="flex-1 min-w-0">
				<LinkButton
					truncate
					aria-label={`Path actions for ${displayed.path}`}
					aria-haspopup="menu"
					onclick={openPathMenu}
					oncontextmenu={openPathMenu}
				>
					<FilePathLabel path={displayed.path} />
				</LinkButton>
			</span>
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label={contextToggleLabel}
				title={contextToggleLabel}
				onclick={() => (fullFile = !fullFile)}
			>
				{#if fullFile}
					<FoldVertical size={14} />
				{:else}
					<UnfoldVertical size={14} />
				{/if}
			</Button>
			<DiffTextControls
				showInvisibles={diffPreferences.showInvisibles}
				wordWrap={diffPreferences.wordWrap}
				fixedPitch={sideWrapAvailable}
				onshowinvisibleschange={(show) =>
					diffPreferences.changeShowInvisibles(show)}
				onwordwrapchange={(wrap) => diffPreferences.changeWordWrap(wrap)}
			/>
		</section>
		<!-- Top row: Current + Incoming side by side (50% height) -->
		<div class="merge-sources flex flex-1 min-h-0">
			<!-- Current (Ours) Panel -->
			<section
				class="current-side flex-1 flex flex-col min-w-0 min-h-0 border-r border-border"
				aria-label={SIDE_LABEL.ours}
			>
				{@render sourceHeader(
					"ours",
					sources?.current_label,
					handleTakeAllCurrent,
				)}

				<!-- Virtualized scrollable content -->
				<div
					tabindex="-1"
					bind:this={panelRefs[0]}
					bind:clientHeight={panelViewportHeight}
					onscroll={() => handleScroll(0)}
					class="flex-1 min-w-0 overflow-auto overscroll-x-none font-mono text-callout"
					use:syncSourcePan
					style:line-height="{LINE_HEIGHT}px"
				>
					{#key displayed.path}
						{@render sideRows("ours", sources?.ours_spans)}
					{/key}
				</div>
			</section>

			<!-- Incoming (Theirs) Panel -->
			<section
				class="incoming-side flex-1 flex flex-col min-w-0 min-h-0"
				aria-label={SIDE_LABEL.theirs}
			>
				{@render sourceHeader(
					"theirs",
					sources?.incoming_label,
					handleTakeAllIncoming,
				)}

				<!-- Virtualized scrollable content -->
				<div
					tabindex="-1"
					bind:this={panelRefs[1]}
					onscroll={() => handleScroll(1)}
					class="flex-1 min-w-0 overflow-auto overscroll-x-none font-mono text-callout"
					use:syncSourcePan
					style:line-height="{LINE_HEIGHT}px"
				>
					{#key displayed.path}
						{@render sideRows("theirs", sources?.theirs_spans)}
					{/key}
				</div>
			</section>
		</div>

		<!-- Bottom panel: Output (50% height) -->
		<div class="flex-1 flex flex-col min-h-0 border-t border-border">
			<div
				class="bg-surface shadow-hairline flex flex-wrap output-bar items-center px-2 gap-x-2 shrink-0"
			>
				<span class="flex flex-1 items-center text-callout text-text-muted"
					>Output</span
				>
				<div class="flex items-center gap-1">
					{#if needsReview}
						<span class="text-caption text-text-muted whitespace-nowrap"
							>{unresolved} {unresolved === 1 ? "block" : "blocks"} to
							review</span
						>
					{:else if unresolved > 0}
						<span class="text-caption text-warning whitespace-nowrap"
							>{unresolved}
							{unresolved === 1 ? "conflict" : "conflicts"} left</span
						>
					{:else if hasConflicts && !manualEdit}
						<span
							class="flex items-center gap-1 text-caption text-success whitespace-nowrap"
							><StateGlyph state="done" size={12} />All resolved</span
						>
					{:else if manualEdit}
						<span class="text-caption text-text-muted whitespace-nowrap"
							>Manual edit</span
						>
					{/if}
					<Button
						icon
						size="sm"
						variant="ghost"
						disabled={saving}
						onclick={handleReset}
						aria-label="Reset merge selections"
						title="Clear every conflict's selection"
						><RotateCcw size={14} /></Button
					>
					{#if hasConflicts}
						<Button
							icon
							size="sm"
							variant="ghost"
							onclick={handlePrevConflict}
							disabled={!hasPrev}
							aria-label="Previous conflict"
							aria-keyshortcuts="["
							tooltip="Previous conflict ([)"
							><ChevronUp size={16} /></Button
						>
						<span class="text-small text-text-muted whitespace-nowrap"
							>{focusedConflictIdx + 1}/{conflictIndices.length}</span
						>
						<Button
							icon
							size="sm"
							variant="ghost"
							onclick={handleNextConflict}
							disabled={!hasNext}
							aria-label="Next conflict"
							aria-keyshortcuts="]"
							tooltip="Next conflict (])"
							><ChevronDown size={16} /></Button
						>
					{/if}
				</div>

				<!-- Right: actions -->
				<div class="ml-auto flex items-center gap-2 justify-end">
					<Button
						size="sm"
						variant="success"
						onclick={handleSaveAndResolve}
						busy={saving}
						disabled={!resolvedOutput}
						aria-keyshortcuts={onMac() ? "Meta+Enter" : "Control+Enter"}
						>{needsReview
							? "Review and Save…"
							: "Save and Mark Resolved"}</Button
					>
					<Button
						icon
						size="sm"
						variant="ghost"
						onclick={onclose}
						aria-label="Close merge editor"
						><X size={16} /></Button
					>
				</div>
			</div>

			{#key displayed.path}
				<MergeOutput
					filePath={displayed.path}
					text={outputText}
					readonly={saving || loading}
					lineHeight={LINE_HEIGHT}
					wordWrap={sideWrap}
					showInvisibles={diffPreferences.showInvisibles}
					bind:element={panelRefs[OUTPUT_PANEL]}
					bind:wrapColumns={outputColumns}
					sources={layout?.sources}
					seams={layout?.seams}
					chooser={chooserRegion === undefined
						? null
						: { region: chooserRegion, content: outputChooser }}
					oninput={handleOutputEdit}
					onscroll={() => handleScroll(OUTPUT_PANEL)}
				/>
			{/key}
		</div>
		<footer
			class="h-bar bg-surface border-t border-border flex items-center gap-4 px-2 shrink-0 text-small text-text-muted"
		>
			{#if hasConflicts}
				<span class="flex items-center gap-1"
					><Keycap>[</Keycap><Keycap>]</Keycap
					><span>previous / next conflict</span></span
				>
			{/if}
			<span class="flex items-center gap-1"
				><Keycap>{onMac() ? "⌘" : "Ctrl"}</Keycap><Keycap>↵</Keycap
				><span>save and mark resolved</span></span
			>
		</footer>
	{/if}
</section>

{#if baseView}
	<Dialog
		size="md"
		title={baseView.content?.scope === "file"
			? "Merge base · full file"
			: `Merge base · conflict ${baseView.number}`}
		oncancel={closeBase}
	>
		<div class="flex flex-col min-w-0 gap-2">
			<div class="flex items-center text-callout text-text-muted"
				><FilePathLabel path={filePath} /></div
			>
			{#if baseView.error}
				<p role="alert" class="text-callout text-text-muted"
					>{baseView.error}</p
				>
			{:else if baseView.content}
				{#if baseView.content.scope === "conflict" || baseView.content.text}
					<div
						class="merge-base-code bg-bg font-mono text-callout leading-code"
					>
						<TextArea
							variant="code"
							readonly
							wrap={diffPreferences.wordWrap ? "soft" : "off"}
							rows={Math.min(
								24,
								Math.max(2, baseView.content.text.split("\n", 24).length),
							)}
							aria-label="Merge base text"
							value={baseView.content.text}
						/>
					</div>
				{:else}
					<p class="text-callout text-text-muted"
						>{baseView.content.scope === "file"
							? "Empty file"
							: "No lines in the base"}</p
					>
				{/if}
			{:else}
				<p role="status" class="text-callout text-text-muted"
					>Reading merge base…</p
				>
			{/if}
			<div class="flex justify-end"
				><Button size="sm" onclick={closeBase}>Close</Button></div
			>
		</div>
	</Dialog>
{/if}

<style>
/* The line's break, drawn as a tab wider than any side. A selection that runs
   on past a line paints it to the cell's clipped right edge, a blank line all
   the way across. When the side wraps, the mark takes pre-wrap, where white
   space that ends a line hangs past its edge, since break-spaces lets a tab
   wrap onto a line box of its own, which would grow every row. */
.line-end {
	tab-size: var(--code-tab-stop);
}
.whitespace-break-spaces > .line-end {
	white-space: pre-wrap;
}

.merge-base-code > :global(textarea) {
	max-height: 60vh;
}

.source-divider,
.source-gutter {
	position: sticky;
	left: 0;
	z-index: 1;
}
.source-divider {
	width: 100cqi;
}
/* A line waits in a faint tint and rail until it is taken, which paints both
   at full strength, so the lines the output holds stand out from the rest. */
.merge-line .source-gutter {
	display: flex;
	background-color: var(--color-bg);
	background-image: linear-gradient(
		var(--merge-line-faint),
		var(--merge-line-faint)
	);
	box-shadow: inset 4px 0 var(--merge-rail-faint);
}
.merge-line.taken .source-gutter {
	background-image: linear-gradient(var(--merge-line-bg), var(--merge-line-bg));
	box-shadow: inset 4px 0 var(--merge-source);
}
.merge-sources {
	container: merge-sources / inline-size;
}

.current-side,
.incoming-side {
	container-type: inline-size;
}
@container (max-width: 13rem) {
	.take-side-name {
		display: none;
	}
}
.take-all-icon {
	display: none;
}
@container merge-sources (max-width: 20rem) {
	.take-all-text {
		display: none;
	}
	.take-all-icon {
		display: inline-flex;
	}
}
/* A plus previews taking a line. The check belongs to a line already taken. */
.merge-line .icon-add {
	display: none;
}
.merge-line .source-gutter:is(:hover, :focus-within) .icon-add {
	display: inline-flex;
}

/* Taken lines: show green check by default, swap to red X on row hover */
.merge-line .icon-remove {
	display: none;
}
.merge-line .source-gutter:is(:hover, :focus-within) .icon-taken {
	display: none;
}
.merge-line .source-gutter:is(:hover, :focus-within) .icon-remove {
	display: inline-flex;
}

/* One bar tall plus the rule it paints along its top, so the conflict's lines start below both */
.conflict-header {
	height: calc(var(--bar-h) + 1px);
}

.line-no {
	width: calc(12 * var(--u));
}

.current-side {
	--lane: var(--color-merge-current);
	--merge-source: var(--color-merge-current);
	--merge-line-bg: var(--color-merge-current-line);
	--merge-line-faint: var(--color-merge-current-line-faint);
	--merge-rail-faint: var(--color-merge-current-rail-faint);
	--merge-word-bg: var(--color-merge-current-word);
}

.incoming-side {
	--lane: var(--color-merge-incoming);
	--merge-source: var(--color-merge-incoming);
	--merge-line-bg: var(--color-merge-incoming-line);
	--merge-line-faint: var(--color-merge-incoming-line-faint);
	--merge-rail-faint: var(--color-merge-incoming-rail-faint);
	--merge-word-bg: var(--color-merge-incoming-word);
}

.merge-line {
	background: var(--merge-line-faint);
}
.merge-line.taken {
	background: var(--merge-line-bg);
}

.merge-word {
	--color-invisible: var(--color-diff-text);
	--color-trailing-ws-fg: var(--color-diff-text);
	--color-trailing-ws-bg: transparent;
	color: var(--color-diff-text);
	background: var(--merge-word-bg);
}

.output-bar > * {
	min-height: var(--bar-h);
}
</style>
