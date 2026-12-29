<script lang="ts">
import Plus from "@lucide/svelte/icons/plus";
import type { TransitionConfig } from "svelte/transition";
import { keyChord } from "../../lib/keyboard.js";
import { laneColor } from "../../lib/lane-color.js";
import { motionDuration } from "../../lib/motion-duration.js";
import { getScheduler } from "../../lib/scheduler.js";
import { StripClosing } from "../../lib/tabs/strip-closing.svelte.js";
import { StripDrag } from "../../lib/tabs/strip-drag.svelte.js";
import { StripElements } from "../../lib/tabs/strip-elements.js";
import { StripFocus } from "../../lib/tabs/strip-focus.svelte.js";
import { StripFolds } from "../../lib/tabs/strip-folds.js";
import { labelTabs } from "../../lib/tabs/strip-labels.js";
import { StripSelection } from "../../lib/tabs/strip-selection.svelte.js";
import {
	chipKey,
	type Slot,
	slotLayout,
	stripSlots,
} from "../../lib/tabs/strip-slots.js";
import { StripVisibility } from "../../lib/tabs/strip-visibility.svelte.js";
import { recolorGroup, renameGroup } from "../../lib/tabs/tab-groups.js";
import {
	canMoveGroup,
	canMoveTab,
	moveGroup,
	moveTab,
	type TabStep,
} from "../../lib/tabs/tab-moves.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import type { ShownTabs } from "../../lib/tabs/window-tabs.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import ClosedGroupChip from "./ClosedGroupChip.svelte";
import GroupChip from "./GroupChip.svelte";
import GroupEditorPopover from "./GroupEditorPopover.svelte";
import LabelSamples from "./LabelSamples.svelte";
import RepositoryTab from "./RepositoryTab.svelte";

interface Props {
	tabs: ShownTabs;
	oncontextmenu: (tabId: string, event: MouseEvent) => void;
	onclosedmenu: (groupId: string, event: MouseEvent) => void;
}

const { tabs, oncontextmenu, onclosedmenu }: Props = $props();

const OPEN_BLANK_MS = 150;

const MOVE_CHORDS = new Map<string, TabStep>([
	["Meta+Shift+ArrowLeft", -1],
	["Meta+Shift+ArrowRight", 1],
	["Ctrl+Shift+ArrowLeft", -1],
	["Ctrl+Shift+ArrowRight", 1],
]);
const MODIFIERS = ["Shift", "Control", "Meta", "Alt"];

let tabBarElement: HTMLDivElement;
let stripEnd: HTMLSpanElement;
let labelWidth = $state(0);
let prefixWidth = $state(0);

const strip = $derived(tabs.strip);
const activeTabId = $derived(tabs.activeId);
const machineOfGroup = $derived(
	new Map(tabs.machines.map(({ group, machine }) => [group, machine])),
);
const labels = $derived(labelTabs(strip, machineOfGroup));
const anyQualified = $derived(
	Array.from(labels.values()).some(({ parent, machine }) => parent || machine),
);
const slots = $derived(stripSlots(strip, activeTabId, labels));
const layout = $derived(slotLayout(slots));
const edited = $derived(
	strip.groups.find(({ id }) => id === tabs.editingGroup),
);

const scheduler = getScheduler();
const elements = new StripElements({
	bar: () => tabBarElement,
	end: () => stripEnd,
	activeTabId: () => activeTabId,
});
const folds = new StripFolds(scheduler, {
	onresize: () => selection.duringFold(),
	onsettled: () => selection.afterFold(),
});
const closing = new StripClosing({ elements, folds, strip: () => strip });
const drag = new StripDrag(scheduler, {
	elements,
	folds,
	slots: () => slots,
	strip: () => strip,
	onarrange: (arranged) => tabs.arrange(arranged),
});
const selection = new StripSelection({
	elements,
	folds,
	activeTabId: () => activeTabId,
	layout: () => layout,
	closing: () => closing.space > 0,
	dragging: () => drag.dragging,
});
const visibility = new StripVisibility(elements, () => slots);
const focus = new StripFocus({
	elements,
	slots: () => slots,
	activeTabId: () => activeTabId,
	isCut: (key) => visibility.isCut(key),
	onactivate: (tabId) => tabs.activate(tabId),
});

const heldWidth = $derived(closing.width ?? drag.heldWidth);

/** Re-selecting the same repository after scrolling away is still navigation. */
export function revealActive() {
	selection.reveal();
}

function toggleGroup({ id, folded, members }: TabGroup) {
	selection.beforeFold(members);
	closing.release();
	void folds.run(folded, () => tabs.fold(id));
}

function transitionDuration(slot: Slot): number {
	if (slot.kind !== "tab" || drag.dragging || closing.width !== undefined) {
		return 0;
	}

	// Opening a group can also retire the selected member of another folded group.
	if (folds.requestedDuration !== null) return folds.requestedDuration;

	if (slot.tab.fallback || strip.tabs.length < 2) return 0;

	const isBlank = slot.id === activeTabId && slot.tab.repoPath === null;

	return isBlank ? motionDuration(OPEN_BLANK_MS) : 0;
}

function resizeTab(
	node: Element,
	slot: Slot,
): TransitionConfig | (() => TransitionConfig) {
	const duration = transitionDuration(slot);
	// A synchronous outro in a batch with a running outro can strand its slot.
	if (duration === 0) return () => ({ duration: 0 });

	return folds.resize(node, duration);
}

function finishResize({ currentTarget }: Event) {
	if (currentTarget instanceof Element) folds.finish(currentTarget);
}

function isCut(slot: Slot | undefined): boolean {
	return slot !== undefined && visibility.isCut(slot.key);
}

function laneOf(slot: Slot): string | undefined {
	const group = slot.kind === "closed" ? slot.closed : slot.group;
	return group && laneColor(group.color);
}

function pressTab(event: MouseEvent, tabId: string) {
	if (event.button !== 0) return;

	closing.release();
	tabs.activate(tabId);
}

function activateOrMove(event: KeyboardEvent, tabId: string) {
	if (event.key === "Enter" || event.key === " ") {
		tabs.activate(tabId);
		return;
	}

	const step = takeStep(event);
	if (step === undefined || !canMoveTab(strip, tabId, step)) return;

	selection.revealMoved(tabId);
	tabs.arrange(moveTab(strip, tabId, step));
}

function moveOnChord(event: KeyboardEvent, groupId: string) {
	const step = takeStep(event);
	if (step !== undefined) stepGroup(groupId, step);
}

function stepGroup(groupId: string, step: TabStep) {
	if (!canMoveGroup(strip, groupId, step)) return;

	selection.revealMoved(chipKey(groupId));
	tabs.arrange(moveGroup(strip, groupId, step));
}

function takeStep(event: KeyboardEvent): TabStep | undefined {
	const step = MOVE_CHORDS.get(keyChord(event));
	if (step !== undefined) event.preventDefault();

	return step;
}

function closeTab(event: MouseEvent, tabId: string) {
	if (event.shiftKey) tabs.forceClose(tabId);
	else tabs.close(tabId);
	// A click the keyboard makes counts no presses, and has no pointer to keep
	// the next close under.
	if (event.detail > 0) closing.reserve(tabId);
}

function closeOnMiddle(event: MouseEvent, tabId: string) {
	if (event.button !== 1) return;

	event.preventDefault();
	tabs.close(tabId);
	closing.reserve(tabId);
}

function isRestingTab(slot: Slot | undefined): boolean {
	return slot?.kind === "tab" && slot.id !== activeTabId;
}
</script>

<svelte:window
	onpointermove={(event) => drag.move(event)}
	onpointerup={(event) => drag.release(event)}
	onpointercancel={(event) => drag.cancel(event)}
	onkeydown={({ key }) => {
		if (key === "Escape") drag.clear();
		if (!MODIFIERS.includes(key)) closing.release();
	}}
	onblur={() => {
		drag.clear();
		closing.release();
	}}
/>

<div class="flex h-full min-w-0 items-center">
	<div
		class="tab-bar"
		style:--tab-label-width="{labelWidth + 1}px"
		style:--tab-prefix-width="{prefixWidth + 1}px"
		class:qualified={anyQualified}
		class:fade-start={isCut(slots[0])}
		class:fade-end={isCut(slots.at(-1))}
		class:dragging={drag.source !== undefined}
		role="tablist"
		tabindex="-1"
		aria-label="Repository tabs"
		data-scroll-thumb="none"
		bind:this={tabBarElement}
		onpointerdowncapture={(event) => drag.press(event)}
		onpointerleave={() => closing.settle()}
		onlostpointercapture={(event) => drag.lostCapture(event)}
		onscroll={() => drag.schedule()}
		onfocusin={(event) => focus.enter(event)}
		onfocusout={() => focus.leave()}
		onkeydown={(event) => focus.navigate(event)}
	>
		{#each slots as slot, index (slot.key)}
			{@const { key, kind, group } = slot}
			{@const offset = drag.drop?.offsets.get(key)}
			{@const gap = closing.gapBefore(key)}
			{@const width = kind === "tab" ? heldWidth : undefined}
			{@const tabindex = focus.stop === key ? 0 : -1}
			{@const divided = isRestingTab(slots[index - 1]) && isRestingTab(slot)}
			{@const dragged = kind === "tab" && drag.source?.key === key}
			<div
				transition:resizeTab={slot}
				onintroend={finishResize}
				onoutroend={finishResize}
				class="strip-slot"
				class:held={width !== undefined}
				class:group-rail={group !== undefined &&
					!(drag.drop?.rail && drag.drop.group?.id === group.id)}
				class:dragged-tab={dragged}
				style:margin-inline-start={gap === undefined ? undefined : `${gap}px`}
				style:width={width === undefined ? undefined : `${width}px`}
				style:transform={offset === undefined
					? undefined
					: `translateX(${offset}px)`}
				style:--lane={laneOf(slot)}
				role="presentation"
				data-slot-key={key}
				data-kind={kind}
				data-id={slot.id}
				data-group={group?.id}
				data-carried={drag.carries(slot) || undefined}
				data-divided={divided || undefined}
			>
				{#if slot.kind === "closed"}
					<ClosedGroupChip
						group={slot.closed}
						slotKey={key}
						{tabindex}
						onreopen={() => tabs.reopenGroup(slot.id)}
						onmenu={(event) => onclosedmenu(slot.id, event)}
					/>
				{:else if slot.kind === "chip"}
					<GroupChip
						group={slot.group}
						tabs={strip.tabs}
						machine={machineOfGroup.get(slot.id)}
						slotKey={key}
						{tabindex}
						ontoggle={() => toggleGroup(slot.group)}
						onkeydown={(event) => moveOnChord(event, slot.id)}
						onedit={() => (tabs.editingGroup = slot.id)}
					/>
				{:else}
					<RepositoryTab
						tab={slot.tab}
						dirty={tabs.isDirty(slot.id)}
						label={slot.label}
						active={slot.id === activeTabId}
						grouped={group !== undefined}
						{dragged}
						cut={visibility.showsInPart(key)}
						{tabindex}
						onpress={(event) => pressTab(event, slot.id)}
						onkeydown={(event) => activateOrMove(event, slot.id)}
						onmenu={(event) => oncontextmenu(slot.id, event)}
						onauxclick={(event) => closeOnMiddle(event, slot.id)}
						onclose={(event) => closeTab(event, slot.id)}
					/>
				{/if}
			</div>
		{/each}
		<span
			aria-hidden="true"
			class="shrink-0 overflow-clip"
			style:width="{closing.space}px"
			bind:this={stripEnd}
		>
			<LabelSamples {labels} bind:labelWidth bind:prefixWidth />
		</span>
		{#if drag.drop?.group && drag.drop.rail}
			<span
				class="group-rail group-rail-preview"
				data-testid="group-rail-preview"
				aria-hidden="true"
				style:--lane={laneColor(drag.drop.group.color)}
				style:left="{drag.drop.rail.left}px"
				style:width="{drag.drop.rail.width}px"
			></span>
		{/if}
	</div>
	<Button
		icon
		variant="ghost"
		aria-label="New tab"
		tooltip="New tab"
		onclick={() => tabs.add()}
	>
		<Plus />
	</Button>
	{#if edited}
		{@const id = edited.id}
		<GroupEditorPopover
			group={edited}
			{elements}
			chipPlaceKey={layout}
			onrename={(name) =>
				tabs.arrange(renameGroup(strip, { groupId: id, name }))}
			onrecolor={(color) => tabs.arrange(recolorGroup(strip, id, color))}
			canMove={(step) => canMoveGroup(strip, id, step)}
			onmove={(step) => stepGroup(id, step)}
			onungroup={() => tabs.ungroup(id)}
			onclosegroup={() => tabs.closeGroup(id)}
			onclose={() => (tabs.editingGroup = null)}
		/>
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

.tab-bar.qualified {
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
	padding-inline: calc(var(--space-1) / 2 * var(--tab-fold-width-progress));
}

.strip-slot[data-divided] {
	position: relative;
}

.strip-slot[data-divided]::before {
	content: "";
	position: absolute;
	inset-block: 0;
	inset-inline-start: 0;
	margin-block: auto;
	height: calc(9 * var(--u) / 2);
	width: 1px;
	background: var(--color-border);
	opacity: var(--tab-fold-width-progress);
}

.tab-bar.dragging .strip-slot::before,
.strip-slot:hover::before,
.strip-slot:hover + .strip-slot::before {
	content: none;
}

.strip-slot[data-kind="tab"].held {
	flex-shrink: 0;
}

.strip-slot:not([data-kind="closed"]) {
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

.group-rail-preview {
	position: absolute;
	z-index: 2;
	top: 50%;
	transform: translateY(calc(var(--control-h) / 2 + var(--tab-rail-gap)));
	height: var(--tab-rail-height);
	pointer-events: none;
}

.strip-slot[data-group]:not([data-kind="chip"]) {
	padding-inline: 0;
}

.strip-slot[data-kind="chip"] {
	padding-inline-start: var(--space-1);
	border-start-start-radius: var(--radius);
	border-end-start-radius: var(--radius);
}

.strip-slot[data-kind="closed"] {
	padding-inline-start: var(--space-1);
}

/* Every group starts with a chip. A departing member still takes up space
   until it leaves layout, even when the selection stays behind. */
.strip-slot[data-group]:not(:has(+ [data-kind="tab"][data-group])) {
	margin-inline-end: var(--space-1);
	border-start-end-radius: var(--radius);
	border-end-end-radius: var(--radius);

	&[data-kind="chip"] {
		background-image: none;
	}
}

.tab-bar.dragging,
.tab-bar.dragging :global(button) {
	cursor: grabbing;
}

.tab-bar.dragging .strip-slot:not([data-carried]) {
	transition: transform var(--duration-fast) var(--ease-standard);
}

@media (prefers-reduced-motion: reduce) {
	.tab-bar.dragging .strip-slot:not([data-carried]) {
		transition: none;
	}
}

.strip-slot[data-carried] {
	z-index: 1;
}

.strip-slot[data-carried][data-group] {
	background-color: color-mix(
		in oklch,
		var(--lane) 7%,
		var(--color-surface-chip)
	);
}

.strip-slot[data-carried][data-group].dragged-tab {
	background: none;
}
</style>
