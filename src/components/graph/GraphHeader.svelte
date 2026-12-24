<script lang="ts">
import Clock from "@lucide/svelte/icons/clock";
import FileDiff from "@lucide/svelte/icons/file-diff";
import GitBranch from "@lucide/svelte/icons/git-branch";
import Hash from "@lucide/svelte/icons/hash";
import MessageSquare from "@lucide/svelte/icons/message-square";
import Network from "@lucide/svelte/icons/network";
import User from "@lucide/svelte/icons/user";
import type { Component } from "svelte";
import type { Action } from "svelte/action";
import { columnVisibilityPreference } from "../../lib/graph/column-visibility.js";
import {
	HEADER_ICON_WIDTH,
	HEADER_LABELS,
	MESSAGE_FLOOR,
	type SizedColumn,
	showsHeaderLabel,
} from "../../lib/graph/column-widths.js";
import {
	COLUMN_EDGES,
	type ColumnEdge,
	type GraphColumns,
} from "../../lib/graph/graph-columns.svelte.js";
import {
	COLUMN_PADDING_X,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import { popupMenu } from "../../lib/native-menu.js";
import { showToast } from "../../lib/toast.svelte.js";
import Splitter from "../../lib/ui/Splitter.svelte";

interface Props {
	columns: GraphColumns;
	/** Scrolls the header sideways with the rows. */
	syncScroll: Action<HTMLElement>;
	/** Told that a column was handed back to its fit. */
	onrefit: (column: SizedColumn) => void;
}

const { columns, syncScroll, onrefit }: Props = $props();

/**
 * Message has no width of its own and no resize handle. The union keeps that
 * difference in the type rather than in a comparison against the key.
 */
type ColumnHeader =
	| {
			readonly key: SizedColumn;
			readonly label: string;
			readonly icon: Component;
			readonly sized: true;
			readonly edge: ColumnEdge;
	  }
	| {
			readonly key: "message";
			readonly label: string;
			readonly icon: Component;
			readonly sized: false;
	  };

const HEADERS: readonly ColumnHeader[] = [
	{
		key: "ref",
		label: HEADER_LABELS.ref,
		icon: GitBranch,
		sized: true,
		edge: "trailing",
	},
	{
		key: "graph",
		label: HEADER_LABELS.graph,
		icon: Network,
		sized: true,
		edge: "trailing",
	},
	{ key: "message", label: "Message", icon: MessageSquare, sized: false },
	{
		key: "diff",
		label: HEADER_LABELS.diff,
		icon: FileDiff,
		sized: true,
		edge: "leading",
	},
	{
		key: "author",
		label: HEADER_LABELS.author,
		icon: User,
		sized: true,
		edge: "leading",
	},
	{
		key: "date",
		label: HEADER_LABELS.date,
		icon: Clock,
		sized: true,
		edge: "leading",
	},
	{
		key: "sha",
		label: HEADER_LABELS.sha,
		icon: Hash,
		sized: true,
		edge: "leading",
	},
];

let header = $state<HTMLElement | null>(null);

/** Opens the menu of columns for a right-click on the header, and leaves any
 *  other to what it landed on. */
export async function openMenu(event: MouseEvent) {
	if (!(event.target instanceof Node) || !header?.contains(event.target)) {
		return;
	}

	event.preventDefault();
	// What the columns show can change while the menu is open.
	const visible = columns.visible;
	await popupMenu([
		HEADERS.map(({ key, label }) => ({
			text: label,
			checked: visible[key],
			enabled: key !== "message",
			action: () => showColumn(key, !visible[key]),
		})),
	]);
}

async function showColumn(key: ColumnHeader["key"], shown: boolean) {
	if (key === "message") return;

	try {
		await columnVisibilityPreference.update((saved) => ({
			...saved,
			[key]: shown,
		}));
	} catch {
		showToast("Could not save column visibility", "error");
	}
}

function refit(column: SizedColumn) {
	columns.refit(column);
	onrefit(column);
}
</script>

<!-- The header's inset surrounds its scroller. The rows carry their inset
     inside their scrollable surface so their fills reach the pane edges. -->
<div
	class="flex-shrink-0 h-bar bg-surface shadow-hairline text-callout font-semibold text-text"
	style:padding="0 {TABLE_INSET_X}px"
	bind:this={header}
>
	<div
		data-testid="column-header"
		class="flex items-center h-full overflow-hidden"
		use:syncScroll
	>
		{#each HEADERS as col (col.key)}
			{#if columns.visible[col.key]}
				{#if col.sized}
					{@const width = columns.widths[col.key]}
					<div
						class="relative flex h-full flex-shrink-0 items-center whitespace-nowrap"
						data-column={col.key}
						style:padding="0 {COLUMN_PADDING_X}px"
						title={col.label}
					>
						<span class="flex min-w-0 overflow-hidden">
							{#if showsHeaderLabel(width, {
								labelMin: columns.headerMins[col.key],
							})}
								{col.label}
							{:else}
								<col.icon size={HEADER_ICON_WIDTH} aria-hidden="true" />
							{/if}
						</span>
						<Splitter
							variant={COLUMN_EDGES[col.edge].handle}
							aria-label="Resize {col.label} column"
							value={width}
							min={columns.floors[col.key]}
							max={columns.ceiling(col.key, col.edge)}
							onstep={(delta) => columns.step(col.key, col.edge, delta)}
							onmousedown={(event) => columns.drag(col.key, col.edge, event)}
							ondblclick={() => refit(col.key)}
						/>
					</div>
				{:else}
					<div
						class="relative flex-1 overflow-hidden whitespace-nowrap"
						data-column={col.key}
						style:padding="0 {COLUMN_PADDING_X}px"
						style:min-width="{MESSAGE_FLOOR}px"
						title={col.label}
					>
						{col.label}
					</div>
				{/if}
			{/if}
		{/each}
	</div>
</div>
