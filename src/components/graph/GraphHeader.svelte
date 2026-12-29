<script lang="ts">
import Clock from "@lucide/svelte/icons/clock";
import FileDiff from "@lucide/svelte/icons/file-diff";
import GitBranch from "@lucide/svelte/icons/git-branch";
import Hash from "@lucide/svelte/icons/hash";
import MessageSquare from "@lucide/svelte/icons/message-square";
import Network from "@lucide/svelte/icons/network";
import User from "@lucide/svelte/icons/user";
import type { Component } from "svelte";
import type { Attachment } from "svelte/attachments";
import {
	HEADER_ICON_WIDTH,
	HEADER_LABELS,
} from "../../lib/graph/column-content.js";
import {
	MESSAGE_FLOOR,
	type SizedColumn,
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
import Splitter from "../../lib/ui/Splitter.svelte";

interface Props {
	columns: GraphColumns;
	syncScroll: Attachment<HTMLElement>;
	onrefit: (column: SizedColumn) => void;
}

const { columns, syncScroll, onrefit }: Props = $props();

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
let messageCell = $state<HTMLElement | null>(null);

export function messageWidth(): number {
	return messageCell?.getBoundingClientRect().width ?? 0;
}

export async function openMenu(event: MouseEvent) {
	if (!(event.target instanceof Node) || !header?.contains(event.target)) {
		return;
	}

	event.preventDefault();
	await popupMenu(
		[
			HEADERS.map(({ key, label }) => ({
				text: label,
				checked: columns.visible[key],
				enabled: key !== "message",
				action: () => {
					if (key !== "message") columns.toggle(key);
				},
			})),
		],
		event,
	);
}

function refit(column: SizedColumn) {
	columns.refit(column);
	onrefit(column);
}
</script>

<div
	class="flex-shrink-0 h-bar bg-surface shadow-hairline text-callout font-semibold text-text"
	style:padding="0 {TABLE_INSET_X}px"
	bind:this={header}
>
	<div
		data-testid="column-header"
		class="flex items-center h-full overflow-hidden"
		{@attach syncScroll}
	>
		{#each HEADERS as col (col.key)}
			{#if columns.visibilitySettled && columns.visible[col.key]}
				{#if col.sized}
					{@const width = columns.widths[col.key]}
					{@const named = width >= columns.headerMins[col.key]}
					<div
						class="relative flex h-full flex-shrink-0 items-center whitespace-nowrap"
						data-column={col.key}
						style:padding="0 {COLUMN_PADDING_X}px"
						data-tooltip={named ? undefined : col.label}
					>
						<span class="flex min-w-0 overflow-hidden">
							{#if named}
								{col.label}
							{:else}
								<col.icon size={HEADER_ICON_WIDTH} aria-hidden="true" />
								<span class="sr-only">{col.label}</span>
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
						bind:this={messageCell}
						class="relative flex-1 overflow-hidden whitespace-nowrap"
						data-column={col.key}
						style:padding="0 {COLUMN_PADDING_X}px"
						style:min-width="{MESSAGE_FLOOR}px"
					>
						{col.label}
					</div>
				{/if}
			{/if}
		{/each}
	</div>
</div>
