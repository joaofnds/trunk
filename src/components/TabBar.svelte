<script lang="ts">
import FolderOpen from "@lucide/svelte/icons/folder-open";
import Monitor from "@lucide/svelte/icons/monitor";
import Plus from "@lucide/svelte/icons/plus";
import X from "@lucide/svelte/icons/x";
import { tick, untrack } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import type { TransitionConfig } from "svelte/transition";
import { keyChord } from "../lib/keyboard.js";
import {
	machineConnections,
	type Standing,
} from "../lib/machine-connections.svelte.js";
import type { MachineGroup } from "../lib/machine-groups.js";
import { motionDuration } from "../lib/motion-duration.js";
import {
	displayPath,
	folderName,
	machineOf,
	repositoryParts,
	repositorySeparator,
} from "../lib/path.js";
import {
	type ClosedGroup,
	canMoveTab,
	dropGroup,
	dropTab,
	groupForTabDrop,
	groupName,
	groupOf,
	moveTab,
	recolorGroup,
	renameGroup,
	stripItems,
	type TabGroup,
	type TabStep,
	type TabStrip,
	type TrailingTabDrop,
} from "../lib/tab-groups.js";
import type { TabInfo } from "../lib/tab-types.js";
import Button from "../lib/ui/Button.svelte";
import Chip from "../lib/ui/Chip.svelte";
import StatusDot from "../lib/ui/StatusDot.svelte";
import Tab from "../lib/ui/Tab.svelte";
import TabGroupEditor from "./TabGroupEditor.svelte";

interface Props {
	tabs: readonly TabInfo[];
	groups: readonly TabGroup[];
	closed: readonly ClosedGroup<TabInfo>[];
	/** The groups Trunk made for machines, whose chips stand for a machine. */
	machines: readonly MachineGroup[];
	activeTabId: string;
	onactivate: (tabId: string) => void;
	onclose: (tabId: string, force: boolean) => void;
	onnew: () => void;
	oncontextmenu: (tabId: string, event: MouseEvent) => void;
	onauxclose: (tabId: string) => void;
	/** Asks for the strip as a move of a tab or a group leaves it. */
	onarrange: (strip: TabStrip<TabInfo>) => void;
	/** Asks to ungroup a group, which leaves each of its tabs where it is. */
	onungroup: (groupId: string) => void;
	/** Asks to fold an open group to its chip, or to open a folded one. */
	onfold: (groupId: string) => void;
	/** Asks to close a group's tabs and keep the group to reopen. */
	onclosegroup: (groupId: string) => void;
	/** Asks to reopen a closed group, which a click on its chip does. */
	onreopen: (groupId: string) => void;
	/** Asks for a closed group's menu, which a right-click on its chip opens. */
	onclosedmenu: (groupId: string, event: MouseEvent) => void;
	/** The group whose editor is open, which a right-click on its chip opens. */
	editing?: string | null;
}

let {
	tabs,
	groups,
	closed,
	machines,
	activeTabId,
	onactivate,
	onclose,
	onnew,
	oncontextmenu,
	onauxclose,
	onarrange,
	onungroup,
	onfold,
	onclosegroup,
	onreopen,
	onclosedmenu,
	editing = $bindable(null),
}: Props = $props();

const connections = machineConnections();

const strip: TabStrip<TabInfo> = $derived({ tabs, groups, closed });

/** One place in the strip: a tab, the chip at the head of a group, or a closed
 *  group's chip. `endsRun` marks the place that ends its group's run, where the
 *  group's rail ends. */
type Slot = { id: string; key: string; endsRun: boolean } & (
	| { kind: "chip"; group: TabGroup }
	| {
			kind: "closed";
			closed: ClosedGroup<TabInfo>;
			group: undefined;
	  }
	| ({ kind: "tab" } & ReturnType<typeof describeTab>)
);

const characters = new Intl.Segmenter(undefined, { granularity: "grapheme" });
let measuredPrefix = $state(0);
let measuredName = $state(0);
let prefixes: HTMLSpanElement;
let names: HTMLSpanElement;

function describeTab(tab: TabInfo) {
	const group = groupOf(groups, tab.id);
	const label =
		tab.repoPath && machineOf(tab.repoPath)
			? folderName(tab.repoPath)
			: tab.repoName || "New Tab";
	const letters = Array.from(
		characters.segment(label),
		({ segment }) => segment,
	);
	const parent = tab.repoPath ? parentLabels.get(tab.repoPath) : undefined;
	const machine = labelMachine(tab, group);
	const sample = [label, machine, parent && parent.ancestor + parent.tail]
		.filter(Boolean)
		.join(" ");

	return { tab, group, label, letters, sample, parent, machine };
}

const tabsById = $derived(
	new Map(tabs.map((tab) => [tab.id, describeTab(tab)])),
);

$effect(() => {
	void tabsById;
	measuredName = names.offsetWidth;
	measuredPrefix = prefixes.offsetWidth;
});

const slots: Slot[] = $derived.by(() => {
	const groupsById = new Map(groups.map((group) => [group.id, group]));
	const closedById = new Map(closed.map((group) => [group.id, group]));
	const items = stripItems(strip, activeTabId);
	const slotOf = (item: (typeof items)[number]): Slot | null => {
		const base = {
			id: item.id,
			key: item.kind === "tab" ? item.id : chipKey(item.id),
			endsRun: false,
		};
		if (item.kind === "closed") {
			const group = closedById.get(item.id);
			if (group === undefined) return null;

			return {
				...base,
				kind: "closed",
				closed: group,
				group: undefined,
			};
		}
		if (item.kind === "chip") {
			const group = groupsById.get(item.id);
			if (group === undefined) return null;

			return { ...base, kind: "chip", group };
		}
		const member = tabsById.get(item.id);
		if (member === undefined) return null;

		return { ...base, kind: "tab", ...member };
	};
	const placed = items.map(slotOf).filter((slot) => slot !== null);
	return placed.map((slot, index) => {
		const next = placed[index + 1];
		const nextGroup = next?.kind === "tab" ? next.group : undefined;
		const endsRun = slot.group !== undefined && nextGroup?.id !== slot.group.id;

		return { ...slot, endsRun };
	});
});

/** The key the strip observes a chip by, beside its tabs' ids. */
function chipKey(groupId: string): string {
	return `chip:${groupId}`;
}

function chipOf(groupId: string): HTMLElement | null {
	return tabBarEl.querySelector(`[data-shown="${chipKey(groupId)}"]`);
}

let requestedFold: { id: string; duration: number } | null = null;
const foldingTabs = new Set<Element>();
let selectionWasVisible = true;
const foldObserver = new ResizeObserver(() => {
	if (selectionWasVisible && !dragging) revealActive();
});

async function toggleGroup(id: string) {
	const group = groups.find((candidate) => candidate.id === id);
	if (group === undefined) return;
	const selected = itemFor(activeTabId)?.getBoundingClientRect();
	const viewport = tabBarEl.getBoundingClientRect();
	selectionWasVisible =
		group.members.includes(activeTabId) ||
		(selected !== undefined &&
			selected.left < viewport.right &&
			selected.right > viewport.left);

	releaseTabWidth();
	const request = { id, duration: motionDuration(group.folded ? 190 : 175) };
	requestedFold = request;
	onfold(id);
	await tick();
	if (requestedFold === request) {
		requestedFold = null;
		revealFoldSelection();
	}
}

function transitionDuration(slot: Slot): number {
	if (slot.kind !== "tab" || dragging || heldWidth !== undefined) return 0;
	if (requestedFold && slot.group?.id === requestedFold.id)
		return requestedFold.duration;

	if (slot.tab.fallback || tabs.length < 2) return 0;
	if (slot.id === activeTabId && slot.tab.repoPath === null)
		return motionDuration(150);

	return 0;
}

function widthProgressAt(t: number): number {
	return t * t * (3 - 2 * t);
}

function resizeTab(
	node: Element,
	slot: Slot,
): TransitionConfig | (() => TransitionConfig) {
	const duration = transitionDuration(slot);
	// A synchronous outro in a batch with a running outro can strand its slot.
	if (duration === 0) return () => ({ duration: 0 });

	const { paddingInlineEnd, marginInlineEnd } = getComputedStyle(node);
	const endPadding = Number.parseFloat(paddingInlineEnd);
	foldingTabs.add(node);
	foldObserver.observe(node);
	return {
		duration,
		css: (t) => {
			const widthProgress = widthProgressAt(t);
			return `overflow:hidden;padding-inline-end:${endPadding * widthProgress}px;margin-inline-end:${marginInlineEnd};--tab-fold-width-progress:${widthProgress};--tab-fold-text-overflow:clip`;
		},
	};
}

const edited = $derived(groups.find(({ id }) => id === editing));

function editGroup(event: MouseEvent, groupId: string) {
	event.preventDefault();
	editing = groupId;
}

/** Hangs the editor under its group's chip, inside the window. */
function underChip(groupId: string) {
	return (node: HTMLElement) => {
		void stripLayout;
		const position = () => {
			const rect = chipOf(groupId)?.getBoundingClientRect();
			if (rect === undefined) return;

			const widest = window.innerWidth - node.offsetWidth;
			node.style.left = `${Math.max(0, Math.min(rect.left, widest))}px`;
			node.style.top = `${rect.bottom}px`;
		};

		position();
		const watching = new AbortController();
		tabBarEl.addEventListener("scroll", position, { signal: watching.signal });
		window.addEventListener("resize", position, { signal: watching.signal });
		return () => watching.abort();
	};
}

function closeEditor(groupId: string) {
	const returning = editorEl?.contains(document.activeElement) ?? false;
	editing = null;

	if (!returning) return;
	const chip = chipOf(groupId);
	const strip = tabBarEl.getBoundingClientRect();
	const rect = chip?.getBoundingClientRect();
	const destination =
		rect && rect.left < strip.right && rect.right > strip.left
			? chip
			: selectedTab();
	destination?.focus({ preventScroll: true });
}

/** Ungroup takes away the chip the focus would go back to, so it goes to the
 *  selected tab, the strip's own keyboard stop. */
function ungroupEdited(groupId: string) {
	const returning = editorEl?.contains(document.activeElement) ?? false;
	onungroup(groupId);
	editing = null;

	if (returning) selectedTab()?.focus();
}

/** Close Group takes away the group's tabs, the selected one among them, so
 *  the focus goes to the tab selected once they are gone. */
async function closeEdited(groupId: string) {
	const returning = editorEl?.contains(document.activeElement) ?? false;
	editing = null;
	onclosegroup(groupId);

	await tick();
	if (returning) selectedTab()?.focus();
}

function selectedTab(): HTMLElement | null | undefined {
	return itemFor(activeTabId)?.querySelector<HTMLElement>('[role="tab"]');
}

let editorEl: HTMLDivElement | undefined = $state();

function chipName(group: TabGroup): string {
	return groupLabel(group, group.members.length);
}

function closedName(group: ClosedGroup<TabInfo>): string {
	return `${groupLabel(group, group.tabs.length)}, closed`;
}

function groupLabel(group: { readonly name: string }, count: number): string {
	const name = groupName(group) || "Unnamed group";

	return `${name}, ${count} ${count === 1 ? "tab" : "tabs"}`;
}

/** The glyph's color while its machine cannot be reached. A connected
 *  machine's glyph keeps the qualifier's muted color, so only a tab that needs
 *  a look carries color, and a try asked for turns the status spinner in its
 *  place. */
const GLYPH_TONES: Record<Exclude<Standing["tone"], "busy">, string> = {
	attention: "text-warning",
	fault: "text-danger",
};

/** The machine each of the machines' groups stands for. */
const machineOfGroup = $derived(
	new Map(machines.map(({ group, machine }) => [group, machine])),
);

/** Worst first: a try under way turns the spinner over any tone. */
const SEVERITY: Record<Standing["tone"], number> = {
	busy: 0,
	fault: 1,
	attention: 2,
};

/** A machine's group shows its status. A folded group also summarizes its
 *  hidden tabs. Reserve the space in either state to anchor the label. */
function chipStatus(group: TabGroup) {
	const names = new Set<string>();
	const own = machineOfGroup.get(group.id);
	if (own !== undefined) names.add(own);
	for (const id of group.members) {
		const path = tabsById.get(id)?.tab.repoPath;
		const machine = path ? machineOf(path) : null;
		if (machine !== null) names.add(machine);
	}

	const byMachine = new Map<string, Standing>();
	for (const name of names) {
		const standing = connections?.standingOf(name);
		if (standing) byMachine.set(name, standing);
	}
	const ownStanding = own === undefined ? undefined : byMachine.get(own);
	const standings = group.folded
		? [...byMachine.values()].sort(
				(a, b) => SEVERITY[a.tone] - SEVERITY[b.tone],
			)
		: ownStanding
			? [ownStanding]
			: [];
	return {
		standings,
		hasStatusSlot: own !== undefined || byMachine.size > 0,
		machineGroup: own !== undefined,
	};
}

/** The machine a tab's label names: its own, except inside that machine's
 *  group, whose chip names it already. */
function labelMachine(
	tab: TabInfo,
	group: TabGroup | undefined,
): string | null {
	const machine = tab.repoPath ? machineOf(tab.repoPath) : null;
	if (machine === null) return null;

	return group !== undefined && machineOfGroup.get(group.id) === machine
		? null
		: machine;
}

let tabBarEl: HTMLDivElement;
let stripEnd: HTMLSpanElement;
let resolvedPaths: Record<string, string> = $state({});

$effect(() => {
	for (const tab of tabs) {
		const path = tab.repoPath;
		if (path && !(path in resolvedPaths)) {
			displayPath(path).then((p) => {
				resolvedPaths[path] = p;
			});
		}
	}
});

// Prefer a complete trailing word when long checkout directories differ there.
// With no distinct word, show the part where similar directory names diverge.
function compactAncestor(name: string, peers: string[]): string {
	if (name.length <= 18) return name;
	for (const separator of name.matchAll(/[-_. ]+/g)) {
		const tail = name.slice(separator.index + separator[0].length);
		if (
			tail &&
			tail.length <= 18 &&
			!peers.some((peer) => peer.endsWith(tail))
		) {
			return `…${tail}`;
		}
	}
	let shared = 0;
	for (const peer of peers) {
		let i = 0;
		while (i < name.length && name[i] === peer?.[i]) i++;
		shared = Math.max(shared, i);
	}
	const start = Math.min(Math.max(0, shared - 5), name.length - 16);
	const end = start + 16;
	const excerpt = name.slice(start, end);
	if (!peers.some((peer) => peer?.includes(excerpt))) {
		return (start ? "…" : "") + excerpt + (end < name.length ? "…" : "");
	}
	const ends = (value: string) => `${value.slice(0, 7)}…${value.slice(-8)}`;
	const label = ends(name);
	const similar = peers.filter((peer) => peer && ends(peer) === label);
	if (!similar.length) return label;
	const position = [...new Set([...similar, name])].sort().indexOf(name) + 1;
	return `${label}·${position}`;
}

// The first different ancestor identifies the checkout. A leading slash
// distinguishes /services/api from /work/services/api at the root.
const parentLabels = $derived.by(() => {
	const byName = new Map<string, Map<string, string[]>>();
	for (const { repoName, repoPath } of tabs) {
		if (!repoPath) continue;
		let paths = byName.get(repoName);
		if (!paths) {
			paths = new Map();
			byName.set(repoName, paths);
		}
		paths.set(repoPath, repositoryParts(repoPath).slice(0, -1));
	}
	const labels = new Map<string, { ancestor: string; tail: string }>();
	for (const paths of byName.values()) {
		if (paths.size < 2) continue;
		for (const [path, parents] of paths) {
			const separator = repositorySeparator(path);
			const others = [...paths].filter(([other]) => other !== path);
			let depth = 1;
			let suffix = parents.slice(-depth).join("/");
			while (
				depth < parents.length &&
				others.some(([, parts]) => parts.slice(-depth).join("/") === suffix)
			) {
				depth++;
				suffix = parents.slice(-depth).join("/");
			}
			const [name, ...tail] = parents.slice(-depth);
			const peers = others.map(([, parts]) => parts.slice(-depth)[0]);
			labels.set(path, {
				ancestor: compactAncestor(name || separator, peers),
				tail: tail.length ? (name ? separator : "") + tail.join(separator) : "",
			});
		}
	}
	return labels;
});

function reveal(item: Element) {
	item.scrollIntoView({ block: "nearest", inline: "nearest" });
}

/** Re-selecting the same repository after scrolling away is still navigation. */
export function revealActive() {
	const active = itemFor(activeTabId);
	if (active) reveal(active);
}

function itemFor(tabId: string): Element | null {
	return tabBarEl.querySelector(`[data-tab-id="${tabId}"]`);
}

function revealFoldSelection() {
	if (dragging || foldingTabs.size > 0) return;

	const active = itemFor(activeTabId);
	if (selectionWasVisible && active) reveal(active);
	selectionWasVisible = true;
}

let foldRevealFrame: number | null = null;

function finishFoldMotion(event: Event) {
	const node = event.currentTarget;
	if (!(node instanceof Element)) return;
	if (!foldingTabs.delete(node)) return;
	foldObserver.unobserve(node);
	if (foldRevealFrame !== null) return;

	foldRevealFrame = requestAnimationFrame(() => {
		foldRevealFrame = null;
		revealFoldSelection();
	});
}

$effect(() => () => {
	foldObserver.disconnect();
	if (foldRevealFrame !== null) cancelAnimationFrame(foldRevealFrame);
});

// A window resize or a change to the toolbar can push the selection out of view.
$effect(() => {
	const active = itemFor(activeTabId);
	if (!active) return;

	if (foldingTabs.size === 0 && !untrack(() => closingSpace)) reveal(active);

	const observer = new ResizeObserver(() => {
		if (foldingTabs.size === 0 && selectionWasVisible && !closingSpace)
			reveal(active);
	});
	observer.observe(tabBarEl);
	observer.observe(active);

	return () => observer.disconnect();
});

let shown: Record<string, number> = $state.raw({});

function clipped(slot: Slot | undefined) {
	return slot !== undefined && shown[slot.key] !== 1;
}

$effect(() => {
	const ids = new Map<Element, string>();
	const seen: Record<string, number> = {};
	const observer = new IntersectionObserver(
		(entries) => {
			for (const entry of entries) {
				const id = ids.get(entry.target);
				if (!id) continue;
				if (entry.isIntersecting) seen[id] = entry.intersectionRatio;
				else delete seen[id];
			}
			shown = { ...seen };
		},
		// The margin keeps a tab whose edge rounds past the strip's by a
		// fraction of a pixel whole.
		{ root: tabBarEl, rootMargin: "0px 1px", threshold: [0, 1] },
	);
	for (const slot of slots) {
		const item = tabBarEl.querySelector(`[data-shown="${slot.key}"]`);
		if (!item) continue;

		ids.set(item, slot.key);
		observer.observe(item);
	}

	return () => observer.disconnect();
});

// Follow the selection when it has focus or the focused item disappears.
// A slot can stay connected through its outro even after leaving the strip.
let focusedInStrip: HTMLElement | null = null;
let focusSelection = false;

$effect.pre(() => {
	const next = slots;
	const focused = document.activeElement;
	focusedInStrip =
		focused instanceof HTMLElement && tabBarEl?.contains(focused)
			? focused
			: null;
	if (!focusedInStrip) return;
	const key =
		focusedInStrip.closest<HTMLElement>(".strip-slot")?.dataset.slotKey;
	focusSelection =
		focusedInStrip.getAttribute("aria-selected") === "true" ||
		!next.some((slot) => slot.key === key);
});

// A tab the keys move can pass the edge of a strip that overflows.
let movedByKey: string | null = null;

// A group can shift the selected tab without resizing it. Keep keyboard
// reordering's reveal focused on the tab the user moved.
const stripLayout = $derived(
	JSON.stringify(
		slots.map((slot) => {
			if (slot.kind === "closed")
				return [slot.key, slot.closed.name, slot.closed.tabs.length];
			if (slot.kind === "chip")
				return [
					slot.key,
					slot.group.name,
					slot.group.folded,
					slot.group.members.length,
				];
			return [slot.key, slot.tab.repoName, slot.tab.repoPath];
		}),
	),
);

$effect(() => {
	void stripLayout;
	if (untrack(() => closingSpace > 0)) return;
	if (requestedFold !== null || foldingTabs.size > 0) return;
	if (movedByKey !== null) return;

	const active = untrack(() => itemFor(activeTabId));
	if (active) reveal(active);
});

$effect(() => {
	void slots;
	const focused = document.activeElement;
	if (
		focusedInStrip &&
		(focused === document.body || focused === focusedInStrip)
	) {
		const target =
			focusSelection || !focusedInStrip.isConnected
				? selectedTab()
				: focusedInStrip;
		if (target !== focused) target?.focus({ preventScroll: true });
	}

	const moved = movedByKey && itemFor(movedByKey);
	movedByKey = null;
	if (moved) reveal(moved);
});

type Point = { x: number; y: number };
type Drag = {
	width: number | undefined;
	pointerId: number;
	key: string;
	start: Point;
	grabOffset: number;
	at: Point | null;
};
type SlotBounds = { left: number; right: number; paintedLeft: number };
type DragRun = { start: number; end: number; width: number };
type Landing = {
	index: number;
	previous: Slot | null;
	next: Slot | null;
	moved: boolean;
};
type GroupRail = { left: number; width: number; moving: boolean };
type DragPreview = {
	landing: Landing | null;
	offsets: ReadonlyMap<string, number>;
	group: TabGroup | undefined;
	rail: GroupRail | undefined;
	trailing: TrailingTabDrop;
};

const DRAG_DISTANCE = 5;
const SCROLL_EDGE = 36;
let drag = $state.raw<Drag | null>(null);
let dragPreview = $state.raw<DragPreview | null>(null);
let previewFrame: number | null = null;
let lastScrollFrame: number | null = null;

const dragging = $derived(drag !== null && drag.at !== null);
const dragged = $derived.by(() => {
	if (!dragging) return undefined;

	const slot = slots.find(({ key }) => key === drag?.key);
	return slot?.kind === "closed" ? undefined : slot;
});

function pointerPoint(event: PointerEvent): Point {
	return { x: event.clientX, y: event.clientY };
}

function beginPress(event: PointerEvent) {
	if (drag !== null || event.button !== 0 || !event.isPrimary) return;
	if (slots.length < 2 || !(event.target instanceof Element)) return;
	if (event.target.closest(".tab-close")) return;

	const slot = event.target.closest<HTMLElement>("[data-slot-key]");
	if (slot?.parentElement !== tabBarEl || slot.dataset.kind === "closed")
		return;
	const key = slot.dataset.slotKey;
	if (key === undefined) return;

	drag = {
		width: foldingTabs.size === 0 ? tabWidth() : undefined,
		pointerId: event.pointerId,
		key,
		start: pointerPoint(event),
		grabOffset: event.clientX - slot.getBoundingClientRect().left,
		at: null,
	};
}

function clearDrag() {
	drag = null;
	dragPreview = null;
	if (previewFrame !== null) cancelAnimationFrame(previewFrame);
	previewFrame = null;
	lastScrollFrame = null;
}

$effect(() => clearDrag);

function cancelPointer(event: PointerEvent) {
	if (drag?.pointerId === event.pointerId) clearDrag();
}

function lostCapture(event: PointerEvent) {
	if (event.target === tabBarEl) cancelPointer(event);
}

function cancelOnEscape(event: KeyboardEvent) {
	if (event.key === "Escape" && drag !== null) clearDrag();
}

function movedFarEnough(start: Point, at: Point): boolean {
	return (
		Math.max(Math.abs(at.x - start.x), Math.abs(at.y - start.y)) >=
		DRAG_DISTANCE
	);
}

function moveDrag(event: PointerEvent) {
	if (drag === null || drag.pointerId !== event.pointerId) return;

	// The native webview can report a zero mask throughout a mouse drag.
	if (event.buttons !== 0 && (event.buttons & 1) === 0) {
		clearDrag();
		return;
	}

	const at = pointerPoint(event);
	if (drag.at === null) {
		if (!movedFarEnough(drag.start, at)) return;
		for (const tab of tabBarEl.querySelectorAll<HTMLElement>(
			':scope > [data-kind="tab"][inert]',
		)) {
			tab.hidden = true;
		}
		tabBarEl.setPointerCapture(event.pointerId);
	}

	drag = { ...drag, at };
	scheduleDragPreview();
}

function finishDrag(event: PointerEvent) {
	if (drag === null || drag.pointerId !== event.pointerId) return;

	const source = dragged;
	if (source === undefined || event.button !== 0) {
		clearDrag();
		return;
	}

	const bounds = tabBarEl.getBoundingClientRect();
	const { landing, group, trailing } = projectDrag(
		source,
		pointerPoint(event),
		drag.grabOffset,
		{
			bounds,
			places: slotBounds(bounds),
			trailingMargin: trailingSlotMargin(),
		},
	);
	clearDrag();
	if (landing === null || (!landing.moved && group?.id === source.group?.id))
		return;

	const { previous, next } = landing;
	onarrange(
		source.kind === "chip"
			? dropGroup(strip, source.id, previous, next)
			: dropTab(strip, source.id, previous, next, trailing),
	);
}

function scheduleDragPreview() {
	if (dragging && previewFrame === null)
		previewFrame = requestAnimationFrame(updateDragPreview);
}

$effect(() => {
	if (!dragging) return;
	void slots;
	const observer = new ResizeObserver(scheduleDragPreview);
	observer.observe(tabBarEl);
	for (const slot of slotElements()) observer.observe(slot);
	scheduleDragPreview();
	return () => observer.disconnect();
});

function updateDragPreview(now: number) {
	previewFrame = null;
	if (!drag?.at) return;
	if (dragged === undefined) {
		clearDrag();
		return;
	}
	const bounds = tabBarEl.getBoundingClientRect();
	const scroll = scrollAt(drag.at, bounds);
	const before = tabBarEl.scrollLeft;
	const places = slotBounds(bounds);
	const trailingMargin = trailingSlotMargin();
	const padding = Number.parseFloat(getComputedStyle(tabBarEl).paddingRight);
	// A translated tab can inflate scrollWidth. Measure the untransformed end
	// directly so fractional slot widths are rounded only once, by the browser.
	const scrollLimit = Math.max(
		0,
		stripEnd.offsetLeft + padding - tabBarEl.clientWidth,
	);

	if (scroll !== 0) {
		const elapsed =
			lastScrollFrame === null
				? 1000 / 60
				: Math.min(now - lastScrollFrame, 32);
		tabBarEl.scrollLeft = Math.min(
			before + scroll * (elapsed / 1000),
			scrollLimit,
		);
	} else if (before > scrollLimit) {
		tabBarEl.scrollLeft = scrollLimit;
	}

	const scrolled = tabBarEl.scrollLeft - before;
	const visiblePlaces =
		scrolled === 0
			? places
			: places.map((place) => ({
					left: place.left - scrolled,
					right: place.right - scrolled,
					paintedLeft: place.paintedLeft - scrolled,
				}));
	dragPreview = projectDrag(dragged, drag.at, drag.grabOffset, {
		bounds,
		places: visiblePlaces,
		trailingMargin,
	});

	if (scrolled !== 0) {
		lastScrollFrame = now;
		scheduleDragPreview();
	} else {
		lastScrollFrame = null;
		if (dragPreview.rail?.moving) scheduleDragPreview();
	}
}

function inStrip(
	{ x, y }: Point,
	{ left, right, top, bottom }: DOMRect,
): boolean {
	return x >= left && x <= right && y >= top && y <= bottom;
}

function scrollAt(at: Point, bounds: DOMRect): number {
	if (!inStrip(at, bounds)) return 0;

	const { left, right } = bounds;
	const { x } = at;
	const edge =
		x < (left + right) / 2
			? Math.min(0, x - left - SCROLL_EDGE)
			: Math.max(0, x - right + SCROLL_EDGE);
	return Math.sign(edge) * Math.min(Math.abs(edge) * 20, 960);
}

function partOfDrag(slot: Slot, source: Slot): boolean {
	return (
		slot.key === source.key ||
		(source.kind === "chip" && slot.group?.id === source.group.id)
	);
}

function slotElements() {
	return tabBarEl.querySelectorAll<HTMLElement>(
		":scope > [data-slot-key]:not([inert])",
	);
}

function slotBounds(bounds: DOMRect): SlotBounds[] {
	const origin = bounds.left + tabBarEl.clientLeft - tabBarEl.scrollLeft;

	return Array.from(slotElements(), (slot) => {
		const { width, left: paintedLeft } = slot.getBoundingClientRect();
		// offsetLeft tracks the flex position even while the slot slides.
		const left = origin + slot.offsetLeft;

		return { left, right: left + width, paintedLeft };
	});
}

function trailingSlotMargin(): number {
	return Number.parseFloat(
		getComputedStyle(slotElements().item(slots.length - 1)).marginRight,
	);
}

function dragRun(
	source: Slot,
	places: readonly SlotBounds[],
	trailingMargin: number,
): DragRun {
	const start = slots.indexOf(source);
	let end = start;
	while (end + 1 < slots.length && partOfDrag(slots[end + 1], source)) end++;

	const right = places[end + 1]?.left ?? places[end].right + trailingMargin;

	return { start, end, width: right - places[start].left };
}

function landingAt(
	source: Slot,
	at: Point,
	bounds: DOMRect,
	places: readonly SlotBounds[],
	{ left, run }: { left: number; run: DragRun },
): Landing | null {
	if (!inStrip(at, bounds)) return null;

	let index = slots.length;
	let previous: Slot | undefined;
	let next: Slot | undefined;
	const lastGroupMember =
		source.kind === "tab"
			? slots.findLastIndex(
					(slot) =>
						slot.kind === "tab" &&
						slot.group !== undefined &&
						slot.group.id !== source.group?.id,
				)
			: -1;
	for (let first = 0; first < slots.length; first++) {
		const slot = slots[first];
		if (partOfDrag(slot, source)) continue;

		let last = first;
		if (source.kind === "chip" && slot.kind === "chip") {
			while (!slots[last].endsRun && last + 1 < slots.length) last++;
		}
		const movesLeft = run.end < first && first <= lastGroupMember;
		const x = movesLeft ? left + run.width : at.x;
		if (x < (places[first].left + places[last].right) / 2) {
			next = slot;
			index = first;
			break;
		}
		previous = slots[last];
		first = last;
	}

	const { start, end } = run;
	const moved = previous !== slots[start - 1] || next !== slots[end + 1];

	return { index, previous: previous ?? null, next: next ?? null, moved };
}

function projectDrag(
	source: Slot,
	at: Point,
	grabOffset: number,
	{
		bounds,
		places,
		trailingMargin,
	}: {
		bounds: DOMRect;
		places: readonly SlotBounds[];
		trailingMargin: number;
	},
): DragPreview {
	const pointerX = Math.max(bounds.left, Math.min(at.x, bounds.right));
	const left = pointerX - grabOffset;
	const run = dragRun(source, places, trailingMargin);
	const landing = landingAt(source, at, bounds, places, { left, run });
	const offsets = previewOffsets(left, landing, places, run);
	if (source.kind !== "tab" || landing === null) {
		return {
			landing,
			offsets,
			group: source.group,
			rail: undefined,
			trailing: "outside",
		};
	}

	const previous = landing.previous;
	const held = places[slots.indexOf(source)];
	const width = held.right - held.left;
	let trailing: TrailingTabDrop = "outside";
	if (previous?.kind === "tab" && previous.group !== undefined) {
		const layoutEdge = places[slots.indexOf(previous)].right;
		const sameGroup = source.group?.id === previous.group.id;
		const offset = offsets.get(previous.key) ?? 0;
		const probe = sameGroup || offset < 0 ? left : at.x;
		const memberBuffer = sameGroup ? width / 4 : 0;
		if (probe <= layoutEdge + offset + memberBuffer) trailing = "join-group";
	}

	const group = groupForTabDrop(groups, source.id, landing, trailing);
	const rail =
		group &&
		projectedRail(
			group,
			{ left, right: left + width },
			places,
			offsets,
			bounds,
			source.key,
		);

	return { landing, offsets, group, rail, trailing };
}

function projectedRail(
	group: TabGroup,
	held: { left: number; right: number },
	places: readonly SlotBounds[],
	offsets: ReadonlyMap<string, number>,
	bounds: DOMRect,
	heldKey: string,
): GroupRail {
	let { left, right } = held;
	let moving = false;
	for (const [index, slot] of slots.entries()) {
		if (slot.key === heldKey || slot.group?.id !== group.id) continue;

		const place = places[index];
		const destination = place.left + (offsets.get(slot.key) ?? 0);
		moving ||= Math.abs(place.paintedLeft - destination) > 1;
		left = Math.min(left, place.paintedLeft);
		right = Math.max(right, place.paintedLeft + place.right - place.left);
	}

	const start = Math.max(bounds.left, left);
	return {
		left: start - bounds.left + tabBarEl.scrollLeft,
		width: Math.min(bounds.right, right) - start,
		moving,
	};
}

function previewOffsets(
	left: number,
	landing: Landing | null,
	places: readonly SlotBounds[],
	{ start, end, width }: DragRun,
): ReadonlyMap<string, number> {
	const from = places[start].left;
	const offsets = new Map<string, number>();
	for (let index = start; index <= end; index++)
		offsets.set(slots[index].key, left - from);

	if (!landing?.moved) return offsets;

	if (landing.index < start) {
		for (let index = landing.index; index < start; index++)
			offsets.set(slots[index].key, width);
	} else {
		for (let index = end + 1; index < landing.index; index++)
			offsets.set(slots[index].key, -width);
	}

	return offsets;
}

const MOVE_CHORDS = new Map<string, TabStep>([
	["Meta+Shift+ArrowLeft", -1],
	["Meta+Shift+ArrowRight", 1],
	["Ctrl+Shift+ArrowLeft", -1],
	["Ctrl+Shift+ArrowRight", 1],
]);

// Arrowing onto a chip leaves the repository selected. Lend the chip the
// strip's one Tab stop until focus leaves it, so Tab exits in either direction.
let focusedChip = $state<string>();

function revealFocusedSlot(event: FocusEvent) {
	const target = event.target;
	if (!(target instanceof HTMLElement)) return;
	const slot = target.closest<HTMLElement>(".strip-slot");
	const key = slot?.dataset.slotKey;
	focusedChip = slot?.dataset.kind === "tab" ? undefined : key;
	if (slot && key && target.matches(":focus-visible") && shown[key] !== 1)
		reveal(slot);
}

function navigateStrip(e: KeyboardEvent) {
	const key = keyChord(e);
	if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(key)) return;
	const target = e.target;
	if (!(target instanceof HTMLElement) || target.closest(".tab-close")) return;

	const items = [...slotElements()];
	const index = items.findIndex((slot) => slot.contains(target));
	if (index < 0) return;

	e.preventDefault();
	const next =
		key === "Home"
			? items[0]
			: key === "End"
				? items.at(-1)
				: items[index + (key === "ArrowLeft" ? -1 : 1)];
	if (!next) return;
	const tabId = next.dataset.id;
	if (next.dataset.kind === "tab" && tabId) onactivate(tabId);
	next.querySelector<HTMLElement>("button")?.focus();
}

function activateOrMoveOnKey(e: KeyboardEvent, tabId: string) {
	if (e.key === "Enter" || e.key === " ") {
		onactivate(tabId);
		return;
	}

	const step = MOVE_CHORDS.get(keyChord(e));
	if (step === undefined) return;

	e.preventDefault();
	if (!canMoveTab(strip, tabId, step)) return;

	movedByKey = tabId;
	onarrange(moveTab(strip, tabId, step));
}

function activateOnPrimary(e: MouseEvent, tabId: string) {
	if (e.button !== 0) return;

	releaseTabWidth();
	onactivate(tabId);
}

function openMenu(e: MouseEvent, tabId: string) {
	e.preventDefault();
	oncontextmenu(tabId, e);
}

let heldWidth = $state<number>();
let closingSpace = $state(0);
const chipGaps = new SvelteMap<string, number>();
const fixedWidth = $derived(heldWidth ?? drag?.width);

function tabWidth() {
	return tabBarEl.querySelector(".tab-item.active")?.getBoundingClientRect()
		.width;
}

function reserveClosingTab(id: string) {
	// A draft can veto the close. Read the updated model while the old slots still exist.
	if (tabsById.has(id) || (tabs.length === 1 && tabs[0].fallback)) return;

	const slot = itemFor(id)?.parentElement;
	if (!slot || foldingTabs.size > 0) return;

	if (heldWidth === undefined) {
		heldWidth = tabWidth();
		resumeClosing();
	}
	closingSpace += slot.getBoundingClientRect().width;

	// The last member takes its chip with it. Keep that gap before the next
	// tab so its close lands where the member's was.
	const chip = slot.previousElementSibling;
	const next = slot.nextElementSibling;
	if (!(next instanceof HTMLElement) || !next.dataset.slotKey) return;

	let gap = chipGaps.get(id) ?? 0;
	if (chip?.classList.contains("head") && slot.classList.contains("ends-run")) {
		const inset = Number.parseFloat(getComputedStyle(next).paddingLeft);
		gap += chip.getBoundingClientRect().width - inset;
		closingSpace +=
			inset + Number.parseFloat(getComputedStyle(slot).marginRight);
	}
	if (gap) chipGaps.set(next.dataset.slotKey, gap);
}

function resumeClosing() {
	const animations = tabBarEl
		.getAnimations({ subtree: true })
		.filter((animation) => animation.id === "release-tabs");
	if (!animations.length) return;

	closingSpace = stripEnd.getBoundingClientRect().width;
	for (const slot of slotElements()) {
		const gap = Number.parseFloat(getComputedStyle(slot).marginInlineStart);
		if (gap && slot.dataset.slotKey) chipGaps.set(slot.dataset.slotKey, gap);
	}
	for (const animation of animations) animation.cancel();
}

function releaseTabWidth() {
	heldWidth = undefined;
	closingSpace = 0;
	chipGaps.clear();
}

function finishClosing() {
	if (heldWidth === undefined) return;

	const duration = motionDuration(150);
	if (duration) {
		const timing = { id: "release-tabs", duration, easing: "ease-out" };
		for (const slot of slotElements()) {
			const gap = chipGaps.get(slot.dataset.slotKey ?? "");
			if (gap)
				slot.animate([{ marginInlineStart: `${gap}px`, offset: 0 }], timing);
			if (slot.dataset.kind === "tab")
				slot.animate([{ width: `${heldWidth}px`, offset: 0 }], timing);
		}
		stripEnd.animate([{ width: `${closingSpace}px`, offset: 0 }], timing);
	}

	releaseTabWidth();
}

function closeOnMiddle(e: MouseEvent, tabId: string) {
	if (e.button !== 1) return;

	e.preventDefault();
	onauxclose(tabId);
	reserveClosingTab(tabId);
}
</script>

<svelte:window
	onpointermove={moveDrag}
	onpointerup={finishDrag}
	onpointercancel={cancelPointer}
	onkeydown={(event) => {
		cancelOnEscape(event);
		if (!["Shift", "Control", "Meta", "Alt"].includes(event.key))
			releaseTabWidth();
	}}
	onblur={() => {
		clearDrag();
		releaseTabWidth();
	}}
/>

<div class="flex h-full min-w-0 items-center">
	<div
		class="tab-bar"
		style:--tab-label-width="{measuredName + 1}px"
		style:--tab-prefix-width="{measuredPrefix + 1}px"
		class:fade-start={clipped(slots[0])}
		class:fade-end={clipped(slots.at(-1))}
		class:dragging={dragged !== undefined}
		role="tablist"
		tabindex="-1"
		aria-label="Repository tabs"
		data-scroll-thumb="none"
		bind:this={tabBarEl}
		onpointerdowncapture={beginPress}
		onpointerleave={finishClosing}
		onlostpointercapture={lostCapture}
		onscroll={scheduleDragPreview}
		onfocusin={revealFocusedSlot}
		onfocusout={() => (focusedChip = undefined)}
		onkeydown={navigateStrip}
	>
		{#each slots as slot (slot.key)}
			{@const offset = dragPreview?.offsets.get(slot.key)}
			{@const tabIndex = (focusedChip ?? activeTabId) === slot.key ? 0 : -1}
			<div
				transition:resizeTab={slot}
				onintrostart={(event) => {
					event.currentTarget.hidden = false;
				}}
				onintroend={finishFoldMotion}
				onoutroend={finishFoldMotion}
				class="strip-slot"
				style:margin-inline-start={chipGaps.has(slot.key)
					? `${chipGaps.get(slot.key)}px`
					: undefined}
				class:held={slot.kind === "tab" && fixedWidth !== undefined}
				style:width={slot.kind === "tab" && fixedWidth !== undefined
					? `${fixedWidth}px`
					: undefined}
				class:grouped={slot.group !== undefined}
				class:group-rail={slot.group !== undefined &&
					!(dragPreview?.rail && dragPreview.group?.id === slot.group.id)}
				class:head={slot.kind === "chip"}
				class:closed={slot.kind === "closed"}
				class:ends-run={slot.endsRun}
				class:drag-source={dragged !== undefined && partOfDrag(slot, dragged)}
				class:dragged-tab={dragged?.kind === "tab" && slot.key === dragged.key}
				style:transform={offset === undefined
					? undefined
					: `translateX(${offset}px)`}
				style:--lane={slot.kind === "closed"
					? `var(--lane-${slot.closed.color})`
					: slot.group
						? `var(--lane-${slot.group.color})`
						: undefined}
				role="presentation"
				data-slot-key={slot.key}
				data-kind={slot.kind}
				data-id={slot.id}
			>
				{#if slot.kind === "closed"}
					{@const group = slot.closed}
					{@const name = groupName(group)}
					<Chip
						tone="lane-hollow"
						tabindex={tabIndex}
						aria-label={closedName(group)}
						title="Reopen {name || "group"}"
						data-shown={slot.key}
						onclick={() => onreopen(group.id)}
						oncontextmenu={(event) => {
							event.preventDefault();
							onclosedmenu(group.id, event);
						}}
						><FolderOpen size={12} aria-hidden="true" />
						{#if name}
							<span class="group-name truncate">{name}</span>
						{/if}<span class="font-regular">{group.tabs.length}</span></Chip
					>
				{:else if slot.kind === "chip"}
					{@const group = slot.group}
					{@const name = groupName(group)}
					{@const action = `${group.folded ? "Expand" : "Collapse"} ${chipName(group)}`}
					{@const { standings, hasStatusSlot, machineGroup } =
						chipStatus(group)}
					{@const worst = standings[0]}
					<Chip
						tone="lane"
						tabindex={tabIndex}
						aria-label={worst
							? `${chipName(group)}, ${standings.map(({ says }) => says).join(" ")}`
							: chipName(group)}
						aria-expanded={!group.folded}
						title={worst
							? [
									action,
									...standings.map(({ says, next }) => `${says} ${next}`),
								].join("\n")
							: action}
						data-shown={slot.key}
						onclick={() => toggleGroup(group.id)}
						onkeydown={(event) => {
							if (event.key === "Enter" && event.repeat) event.preventDefault();
						}}
						oncontextmenu={(event) => editGroup(event, group.id)}
					>
						<span class="inline-flex min-w-0 items-center">
							{#if hasStatusSlot}
								<span class="inline-flex w-4 shrink-0 pr-1">
									{#if worst?.tone === "busy"}
										<StatusDot tone="busy" />
									{:else if worst || machineGroup}
										<span
											class={[
												"inline-flex",
												worst ? GLYPH_TONES[worst.tone] : "text-text-muted",
											]}
											><Monitor size={12} aria-hidden="true" /></span
										>
									{/if}
								</span>
							{/if}
							<span class="group-name truncate">{name || "Unnamed group"}</span>
						</span>
					</Chip>
				{:else}
					{@const tab = slot.tab}
					{@const parent = slot.parent}
					{@const machine = tab.repoPath && machineOf(tab.repoPath)}
					{@const shownMachine = slot.machine}
					{@const stands = machine
						? (connections?.standingOf(machine) ?? null)
						: null}
					{@const path = tab.repoPath
						? (resolvedPaths[tab.repoPath] ?? tab.repoPath)
						: tab.repoName || "New Tab"}
					{@const title = stands
						? `${path}\n${stands.says} ${stands.next}`
						: path}
					{@const { label, letters } = slot}
					{@const named = parent
						? `${tab.repoName}, ${tab.repoPath}`
						: machine || letters.length > 15
							? tab.repoName
							: undefined}
					<div
						class="tab-item"
						class:qualified={!!parent || shownMachine !== null}
						class:active={tab.id === activeTabId}
						role="presentation"
						data-tab-id={tab.id}
						data-shown={tab.id}
						{title}
					>
						<Tab
							variant="framed"
							tabindex={tabIndex}
							aria-label={named && stands ? `${named}, ${stands.says}` : named}
							selected={tab.id === activeTabId}
							{title}
							onmousedown={(e) => activateOnPrimary(e, tab.id)}
							onkeydown={(e) => activateOrMoveOnKey(e, tab.id)}
							oncontextmenu={(e) => openMenu(e, tab.id)}
							onauxclick={(e) => closeOnMiddle(e, tab.id)}
						>
							<span class="tab-label flex-1 min-w-0 items-baseline gap-1">
								<span class="tab-text cut" class:short={letters.length <= 5}
									>{#if letters.length > 15}
										<span class="prefix">{letters.slice(0, -7).join("")}</span
										><span class="suffix">{letters.slice(-7).join("")}</span>
									{:else}
										{label}
									{/if}</span
								>{#if shownMachine || parent}
									<span
										class="qualifiers inline-flex items-center gap-1 self-center text-small font-regular text-text-muted"
										>{#if shownMachine}
											{" "}<span
												class="inline-flex min-w-0 items-center gap-1 overflow-clip text-text-muted"
											>
												{#if stands?.tone === "busy"}
													<StatusDot tone="busy" />
												{:else}
													<span
														class={[
															"inline-flex",
															stands && GLYPH_TONES[stands.tone],
														]}
														><Monitor size={12} aria-hidden="true" /></span
													>
												{/if}{shownMachine}</span
											>
										{/if}
										{#if parent}
											<span class="tab-parent min-w-0 inline-flex">
												<span><bdi>{parent.ancestor}</bdi></span
												><span class="tab-text cut">{parent.tail}</span>
											</span>
										{/if}
									</span>
								{/if}
							</span>
							{#snippet trailing()}
								<span class="tab-slot">
									{#if tab.dirty}
										<span class="dirty-dot"></span>
									{/if}
									{#if (shown[tab.id] ?? 1) === 1}
										<span class="tab-close inline-flex">
											<Button
												icon
												size="xs"
												variant="ghost"
												aria-label="Close tab"
												tabindex={-1}
												onmousedown={(e) => e.preventDefault()}
												oncontextmenu={(e) => openMenu(e, tab.id)}
												onauxclick={(e) => closeOnMiddle(e, tab.id)}
												onclick={(e) => {
													e.stopPropagation();
													onclose(tab.id, e.shiftKey);
													if (e.detail > 0) reserveClosingTab(tab.id);
												}}
											>
												<X size={12} />
											</Button>
										</span>
									{/if}
								</span>
							{/snippet}
						</Tab>
					</div>
				{/if}
			</div>
		{/each}
		<span
			aria-hidden="true"
			class="shrink-0 overflow-clip"
			style:width="{closingSpace}px"
			bind:this={stripEnd}
		>
			<span
				class="label-samples grid invisible text-callout font-medium whitespace-nowrap"
				bind:this={prefixes}
			>
				{#each tabsById as [id, member] (id)}
					<span
						class="col-start-1 row-start-1"
						data-sample={`${member.letters.slice(0, 5).join("")}…`}
					></span>
				{/each}
			</span>
			<span
				class="label-samples grid invisible text-callout font-medium whitespace-nowrap"
				bind:this={names}
			>
				{#each tabsById as [id, member] (id)}
					<span
						class="col-start-1 row-start-1"
						class:qualified={!!member.parent || !!member.machine}
						data-sample={member.sample}
					></span>
				{/each}
			</span>
		</span>
		{#if dragPreview?.group && dragPreview.rail}
			<span
				class="group-rail group-rail-preview"
				aria-hidden="true"
				style:--lane={`var(--lane-${dragPreview.group.color})`}
				style:left="{dragPreview.rail.left}px"
				style:width="{dragPreview.rail.width}px"
			></span>
		{/if}
	</div>
	<Button
		icon
		variant="ghost"
		aria-label="New tab"
		tabindex={0}
		tooltip="New tab"
		onclick={onnew}
	>
		<Plus size={14} />
	</Button>
	{#if edited}
		{@const groupId = edited.id}
		<div
			class="fixed z-1000 pt-1"
			bind:this={editorEl}
			{@attach underChip(groupId)}
		>
			<TabGroupEditor
				group={edited}
				onrename={(name) => onarrange(renameGroup(strip, groupId, name))}
				onrecolor={(color) => onarrange(recolorGroup(strip, groupId, color))}
				onungroup={() => ungroupEdited(groupId)}
				onclosegroup={() => closeEdited(groupId)}
				onclose={() => closeEditor(groupId)}
			/>
		</div>
	{/if}
</div>

<style>
/* The strip leaves the space between its places to each place's own padding,
   so a group's rail runs unbroken under its chip and its tabs. */
.tab-bar {
	--tab-name-width: var(--tab-prefix-width);
	--tab-qualifier: var(--space-0);
	--tab-chrome: calc(var(--control-xs-h) + var(--space-4));

	--tab-min-content-width: max(
		calc(25 * var(--u)),
		calc(var(--tab-name-width) + var(--tab-chrome) + var(--tab-qualifier))
	);
	--tab-rail-height: calc(var(--u) / 2);
	--tab-rail-gap: calc(var(--u) / 2);
	--tab-slot-padding-block: calc(var(--tab-rail-height) + var(--tab-rail-gap));
	display: flex;
	position: relative;
	align-items: center;
	height: 100%;
	padding: 0 calc(var(--space-1) / 2);
	overflow-x: auto;
	overflow-y: hidden;
	scrollbar-width: none;
	scroll-padding-inline: var(--space-4);
}

.tab-bar:has(.label-samples .qualified) {
	--tab-qualifier: calc(2 * var(--space-4));
}

.fade-start {
	--fade-start: var(--space-4);
}

.fade-end {
	--fade-end: var(--space-4);
}

.fade-start,
.fade-end {
	mask-image: linear-gradient(
		to right,
		transparent,
		black var(--fade-start, 0px),
		black calc(100% - var(--fade-end, 0px)),
		transparent
	);
}

.strip-slot {
	display: flex;
	align-items: center;
	flex: none;
	min-width: 0;
	max-width: 100%;
	block-size: calc(var(--control-h) + 2 * var(--tab-slot-padding-block));
	padding: var(--tab-slot-padding-block) calc(var(--space-1) / 2);
}

/* Only the tab faces share space. Group rails have different end padding. */
.strip-slot[data-kind="tab"] {
	box-sizing: content-box;
	flex: 0 1 auto;
	--preferred-width: clamp(
		calc(29 * var(--u)),
		calc(var(--tab-label-width) + var(--tab-chrome)),
		calc(40 * var(--u))
	);
	width: calc(var(--preferred-width) * var(--tab-fold-width-progress));
	min-width: calc(
		var(--tab-min-content-width) *
		var(--tab-fold-width-progress)
	);
	block-size: var(--control-h);
}

.strip-slot[data-kind="tab"].held {
	flex-shrink: 0;
}

.strip-slot:not(.closed) {
	touch-action: pan-y;
}

.group-rail {
	--color-group-rail: color-mix(in oklch, var(--lane) 71%, transparent);
	background-image: linear-gradient(
		var(--color-group-rail),
		var(--color-group-rail)
	);
	background-position: left bottom;
	background-repeat: no-repeat;
	background-size: 100% var(--tab-rail-height);
}

.group-rail.head.ends-run:not(
	:has(+ [data-kind="tab"].grouped:global([inert]:not([hidden])))
) {
	background-size: 0 var(--tab-rail-height);
}

.tab-bar.dragging .group-rail.head.ends-run {
	background-image: none;
}

.group-rail-preview {
	position: absolute;
	z-index: 2;
	top: 50%;
	transform: translateY(calc(var(--control-h) / 2 + var(--tab-rail-gap)));
	height: var(--tab-rail-height);
	pointer-events: none;
}

.strip-slot.grouped:not(.head) {
	padding-inline: 0;
}

.strip-slot.grouped.ends-run:not(.head) {
	padding-inline-end: calc(var(--space-1) / 2);
}

.strip-slot.head {
	padding-inline-start: var(--space-1);
	border-start-start-radius: var(--radius);
	border-end-start-radius: var(--radius);
}

/* A closed group's chip stands alone, as wide as what it shows. */
.strip-slot.closed {
	padding-inline-start: var(--space-1);
}

.group-name {
	max-inline-size: calc(28 * var(--u));
}

.strip-slot.ends-run {
	margin-inline-end: var(--space-1);
	border-start-end-radius: var(--radius);
	border-end-end-radius: var(--radius);
}

.tab-bar:not(.dragging)
	.head:has(+ [data-kind="tab"].grouped:global([inert]:not([hidden]))) {
	margin-inline-end: 0;
	border-start-end-radius: 0;
	border-end-end-radius: 0;
}

.tab-item {
	display: grid;
	flex: 1 1 auto;
	min-width: 0;
	height: var(--control-h);
	border-radius: var(--radius);
	font-size: var(--text-callout);
	font-weight: var(--weight-regular);
	color: var(--color-text-muted);
	grid-template-columns: minmax(0, auto);
	white-space: nowrap;
	background: none;
}

.tab-label {
	display: flex;
	container-type: inline-size;
}

.label-samples {
	width: max-content;
	height: 0;
}

.label-samples > span::before {
	content: attr(data-sample);
}

/* Reserve the prefix first and keep the end of the name against the right edge. */
@container (min-width: 9em) {
	.tab-item:not(.qualified) .tab-text:has(.suffix) {
		display: flex;
	}

	.tab-item:not(.qualified) .prefix {
		min-width: 0;
		overflow: clip;
		text-overflow: inherit;
	}

	.tab-item:not(.qualified) .suffix {
		display: flex;
		justify-content: flex-end;
		flex: none;
		max-width: calc(100% - var(--tab-name-width));
		overflow: clip;
	}
}

.tab-text.cut {
	min-width: 0;
	overflow: clip;
	text-overflow: ellipsis;
}

/* Move a soft viewport across the fixed text. Taper the feather as the slot
   reaches its normal width so a short title stays fully legible at rest. */
.tab-label > .tab-text.cut {
	--tab-label-feather: min(
		var(--space-4),
		calc(var(--space-4) * 6 * (1 - var(--tab-fold-width-progress)))
	);
	text-overflow: var(--tab-fold-text-overflow);
	mask-image: linear-gradient(
		to right,
		black calc(100% - var(--tab-label-feather)),
		transparent
	);
}

.qualifiers {
	min-width: 0;
	overflow: clip;
}

/* Ellipsize from the start without reordering the directory name inside. */
.tab-parent > :first-child {
	flex: none;
	max-width: 100%;
	overflow: clip;
	text-overflow: ellipsis;
	direction: rtl;
}

.grouped .qualifiers {
	opacity: clamp(0, calc((var(--tab-fold-width-progress) - 0.6) * 2.5), 1);
}

.tab-label > .short {
	flex: none;
}

.tab-label > :not(.short) + .qualifiers {
	flex: none;
	max-width: calc(100% - var(--tab-name-width) - var(--space-1));
}

.tab-parent > :last-child {
	max-width: 12ch;
}

.tab-item:hover {
	color: var(--color-text);
	background: color-mix(in oklch, var(--color-hover) 35%, transparent);
}

.strip-slot:not(:global([inert])) .tab-item.active {
	color: var(--color-text-strong);
	font-weight: var(--weight-medium);
	background: var(--color-surface-chip);
	box-shadow: inset 0 0 0 1px var(--color-border-strong);
}

.dirty-dot {
	width: calc(3 * var(--u) / 2);
	height: calc(3 * var(--u) / 2);
	border-radius: 50%;
	background: var(--color-accent);
	opacity: clamp(0, calc((var(--tab-fold-width-progress) - 0.45) * 2.5), 1);
}

/* A dirty tab shows its dot where the close sits, and the close takes that
   place under the pointer or the keyboard's focus. */
.tab-slot {
	display: grid;
	place-items: center;
	width: var(--control-xs-h);
	height: var(--control-xs-h);
}

.tab-slot > * {
	grid-area: 1 / 1;
}

/* Opacity hides a resting close so a screen reader still finds it. The focus test is
   global because the focusable buttons belong to the primitives, which this
   component's scoped class never reaches. */
.tab-close {
	opacity: 0;
}

.tab-item:is(.active, :hover, :has(:global(:focus-visible))) .tab-close {
	opacity: 1;
}

.tab-item:is(:hover, :has(:global(:focus-visible)))
	.dirty-dot:has(+ .tab-close) {
	visibility: hidden;
}

.tab-item.active:not(:hover, :has(:global(:focus-visible)))
	.dirty-dot
	~ .tab-close {
	opacity: 0;
}

.tab-bar.dragging,
.tab-bar.dragging :global(button) {
	cursor: grabbing;
}

.tab-bar.dragging .strip-slot:not(.drag-source) {
	transition: transform var(--duration-fast) var(--ease-standard);
}

.strip-slot:global([hidden]) {
	display: none;
}

@media (prefers-reduced-motion: reduce) {
	.tab-bar.dragging .strip-slot:not(.drag-source) {
		transition: none;
	}
}

.strip-slot.drag-source {
	z-index: 1;
}

.strip-slot.drag-source.grouped {
	background-color: color-mix(
		in oklch,
		var(--lane) 7%,
		var(--color-surface-chip)
	);
}

.strip-slot.drag-source.grouped.dragged-tab {
	background: none;
}

.strip-slot.dragged-tab .tab-item {
	background-color: var(--color-surface-chip);
}
</style>
