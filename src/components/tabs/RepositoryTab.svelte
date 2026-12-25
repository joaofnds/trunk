<script lang="ts">
import X from "@lucide/svelte/icons/x";
import { machineConnections } from "../../lib/machines/machine-connections.svelte.js";
import { machineOf, pathFromHome } from "../../lib/path.js";
import type { TabLabel } from "../../lib/tabs/strip-labels.js";
import type { TabInfo } from "../../lib/tabs/tab-types.js";
import Button from "../../lib/ui/Button.svelte";
import Tab from "../../lib/ui/Tab.svelte";
import MachineGlyph from "./MachineGlyph.svelte";

interface Props {
	tab: TabInfo;
	dirty: boolean;
	label: TabLabel;
	active: boolean;
	grouped: boolean;
	dragged: boolean;
	/** Whether the strip shows the tab in part, which leaves no room for its
	 *  close. */
	cut: boolean;
	tabindex: number;
	onpress: (event: MouseEvent) => void;
	onkeydown: (event: KeyboardEvent) => void;
	onmenu: (event: MouseEvent) => void;
	onauxclick: (event: MouseEvent) => void;
	onclose: (event: MouseEvent) => void;
}

let {
	tab,
	dirty,
	label,
	active,
	grouped,
	dragged,
	cut,
	tabindex,
	onpress,
	onkeydown,
	onmenu,
	onauxclick,
	onclose,
}: Props = $props();

/** A name longer than this keeps its last letters in view when it is cut. */
const LONGEST_WHOLE = 15;
const KEPT_ENDING = 7;
const SHORTEST_CUT = 5;

const connections = machineConnections();

const machine = $derived(tab.repoPath && machineOf(tab.repoPath));
const standing = $derived(
	machine ? (connections?.standingOf(machine) ?? null) : null,
);
const long = $derived(label.letters.length > LONGEST_WHOLE);
const parent = $derived(label.parent);

/** The path as the user writes it, with the home folder short. */
let displayed = $state<{ of: string; path: string }>();
const path = $derived(
	displayed?.of === tab.repoPath
		? displayed.path
		: (tab.repoPath ?? (tab.repoName || "New Tab")),
);
const title = $derived(
	standing ? `${path}\n${standing.says} ${standing.next}` : path,
);
/** What the tab is called where its label leaves part of that out. */
const named = $derived.by(() => {
	if (parent) return `${tab.repoName}, ${tab.repoPath}`;
	return machine || long ? tab.repoName : undefined;
});

$effect(() => {
	const of = tab.repoPath;
	if (of) {
		void pathFromHome(of).then((shown) => {
			displayed = { of, path: shown };
		});
	}
});

function showMenu(event: MouseEvent) {
	event.preventDefault();
	onmenu(event);
}
</script>

<div
	class="tab-item"
	class:qualified={parent !== undefined || label.machine !== null}
	class:active
	class:grouped
	class:dragged
	role="presentation"
	data-tab-id={tab.id}
	data-shown={tab.id}
	{title}
>
	<Tab
		variant="framed"
		{tabindex}
		aria-label={named && standing ? `${named}, ${standing.says}` : named}
		selected={active}
		{title}
		onmousedown={onpress}
		{onkeydown}
		oncontextmenu={showMenu}
		{onauxclick}
	>
		<span class="tab-label flex-1 min-w-0 items-baseline gap-1">
			<span
				class="tab-text cut"
				class:short={label.letters.length <= SHORTEST_CUT}
				>{#if long}
					<span class="prefix"
						>{label.letters.slice(0, -KEPT_ENDING).join("")}</span
					><span class="suffix"
						>{label.letters.slice(-KEPT_ENDING).join("")}</span
					>
				{:else}
					{label.name}
				{/if}</span
			>{#if label.machine || parent}
				<span
					class="qualifiers inline-flex items-center gap-1 self-center text-small font-regular text-text-muted"
					>{#if label.machine}
						{" "}<span
							class="inline-flex min-w-0 items-center gap-1 overflow-clip text-text-muted"
						>
							<MachineGlyph {standing} />{label.machine}</span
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
				{#if dirty}
					<span class="dirty-dot"></span>
				{/if}
				{#if !cut}
					<span class="tab-close inline-flex">
						<Button
							icon
							size="xs"
							variant="ghost"
							aria-label="Close tab"
							tabindex={-1}
							onmousedown={(event) => event.preventDefault()}
							oncontextmenu={showMenu}
							{onauxclick}
							onclick={(event) => {
								event.stopPropagation();
								onclose(event);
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

<style>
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

.tab-item:hover {
	color: var(--color-text);
	background: color-mix(in oklch, var(--color-hover) 35%, transparent);
}

.tab-item.dragged {
	background-color: var(--color-surface-chip);
}

/* A tab on its way out of the strip no longer looks selected. */
:global(:not([inert])) > .tab-item.active {
	color: var(--color-text-strong);
	font-weight: var(--weight-medium);
	background: var(--color-surface-chip);
	box-shadow: inset 0 0 0 1px var(--color-border-strong);
}

.tab-label {
	display: flex;
	container-type: inline-size;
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

.tab-label > .short {
	flex: none;
}

.qualifiers {
	min-width: 0;
	overflow: clip;
}

.tab-label > :not(.short) + .qualifiers {
	flex: none;
	max-width: calc(100% - var(--tab-name-width) - var(--space-1));
}

/* Ellipsize from the start without reordering the directory name inside. */
.tab-parent > :first-child {
	flex: none;
	max-width: 100%;
	overflow: clip;
	text-overflow: ellipsis;
	direction: rtl;
}

.tab-parent > :last-child {
	max-width: 12ch;
}

.tab-item.grouped .qualifiers,
.tab-slot {
	opacity: clamp(0, calc((var(--tab-fold-width-progress) - 0.6) * 2.5), 1);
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

.dirty-dot {
	width: calc(3 * var(--u) / 2);
	height: calc(3 * var(--u) / 2);
	border-radius: 50%;
	background: var(--color-accent);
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
</style>
