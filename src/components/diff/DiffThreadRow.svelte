<script lang="ts">
import ArrowLeftRight from "@lucide/svelte/icons/arrow-left-right";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import { LogicalPosition } from "@tauri-apps/api/dpi";
import type {
	AttachedRange,
	DiffRow,
	ThreadRange,
} from "../../lib/diff-rows.js";
import { forDisplay } from "../../lib/display-text.js";
import { reportErrorToast } from "../../lib/error-report.js";
import { nativeMenu } from "../../lib/native-menu.js";
import type { ThreadEditorSession } from "../../lib/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import type { Thread } from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import InlineThread from "./InlineThread.svelte";

interface Props {
	item: Extract<DiffRow, { kind: "comment" }>;
	repoPath: string;
	folds: ThreadFolds;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	onjumpstart: (id: string) => void;
	onpreviewrange: (id: string | null) => void;
	onactivaterange?: (thread: Thread) => void;
	split?: boolean;
}

let {
	item,
	repoPath,
	folds,
	editorSessionForThread,
	onjumpstart,
	onpreviewrange,
	onactivaterange,
	split = false,
}: Props = $props();

const attached = $derived(item.attachedRange);
const others = $derived(
	item.threads.filter((thread) => thread.id !== attached?.range.thread.id),
);
let openingRangeMenu = false;

function rangeLabel({ side, startLine, endLine }: ThreadRange): string {
	const lines = `${startLine}–${endLine}`;
	if (!split) return `Lines ${lines}`;

	return `${side === "Old" ? "Before" : "After"} · lines ${lines}`;
}

function menuLabel(range: ThreadRange): string {
	const excerpt = forDisplay(range.thread.text.replace(/\s+/g, " ").trim(), 52);

	return excerpt ? `${rangeLabel(range)} · ${excerpt}` : rangeLabel(range);
}

async function openRangeMenu(
	header: AttachedRange,
	trigger: HTMLButtonElement,
	select: (thread: Thread) => void,
) {
	if (openingRangeMenu) return;

	const choices = [header.range, ...header.alternatives].sort((left, right) => {
		if (split && left.side !== right.side) return left.side === "Old" ? -1 : 1;

		return (
			left.startLine - right.startLine ||
			left.endLine - right.endLine ||
			left.thread.id.localeCompare(right.thread.id)
		);
	});
	const labels = choices.map(menuLabel);
	function currentHeader() {
		if (!trigger.isConnected || trigger.closest("[inert]")) return;

		if (item.attachedRange?.range.thread.id === header.range.thread.id)
			return item.attachedRange;
	}

	openingRangeMenu = true;
	try {
		const { Menu, CheckMenuItem } = await nativeMenu();
		const items: Awaited<ReturnType<typeof CheckMenuItem.new>>[] = [];
		try {
			for (const [index, range] of choices.entries()) {
				const current = range === header.range;
				const label = labels[index];
				const distinctLabel =
					labels.indexOf(label) === labels.lastIndexOf(label)
						? label
						: `${label} · Thread ${range.thread.id}`;
				items.push(
					await CheckMenuItem.new({
						text: distinctLabel.replaceAll("&", "&&"),
						checked: current,
						enabled: !current,
						action: () => {
							const target = currentHeader()?.alternatives.find(
								(other) => other.thread.id === range.thread.id,
							);
							if (target) select(target.thread);
						},
					}),
				);
			}

			if (!currentHeader()) return;

			const menu = await Menu.new({ items });
			try {
				if (currentHeader()) {
					const anchor = trigger.getBoundingClientRect();
					await menu.popup(new LogicalPosition(anchor.left, anchor.bottom));
				}
			} finally {
				await menu.close();
			}
		} finally {
			await Promise.all(items.map((item) => item.close()));
		}
	} catch (error) {
		if (currentHeader())
			reportErrorToast(error, "Could not open overlapping threads");
	} finally {
		openingRangeMenu = false;
	}
}
</script>

{#if attached}
	{#key attached.range.thread.id}
		<div
			class="range-card"
			data-range-side={split ? attached.range.side : undefined}
		>
			<InlineThread
				virtualized
				thread={attached.range.thread}
				rangeLabel={split
					? `Comment on ${attached.range.side === "Old" ? "before" : "after"} lines ${attached.range.startLine}–${attached.range.endLine}`
					: `Comment on lines ${attached.range.startLine}–${attached.range.endLine}`}
				{repoPath}
				{folds}
				{editorSessionForThread}
				onjumpstart={() => onjumpstart(attached.range.thread.id)}
				onpreviewrange={(preview) =>
					onpreviewrange(preview ? attached.range.thread.id : null)}
			>
				{#snippet rangeSwitcher()}
					{@const select = onactivaterange}
					{#if select && attached.alternatives.length === 1}
						{@const other = attached.alternatives[0]}
						{@const label = rangeLabel(other)}
						{@const sameRange = label === rangeLabel(attached.range)}
						<span class="pointer-events-auto">
							<Button
								size="base"
								variant="ghost"
								tabindex={0}
								aria-label={sameRange
									? `Show other thread · ${label}`
									: undefined}
								tooltip={menuLabel(other)}
								onclick={() => select(other.thread)}
							>
								<ArrowLeftRight size={14} aria-hidden="true" />
								{sameRange
									? "Show other thread"
									: `Show ${label.toLowerCase()}`}
							</Button>
						</span>
					{:else if select && attached.alternatives.length > 1}
						<span class="pointer-events-auto">
							<Button
								size="base"
								variant="ghost"
								tabindex={0}
								aria-haspopup="menu"
								aria-label="{attached.alternatives.length +
									1} threads · Switch range"
								onclick={(event) =>
									void openRangeMenu(attached, event.currentTarget, select)}
							>
								{attached.alternatives.length + 1} threads
								<ChevronDown size={14} aria-hidden="true" />
							</Button>
						</span>
					{/if}
				{/snippet}
			</InlineThread>
		</div>
	{/key}
{/if}
{#if others.length > 0}
	<div class="thread-row" class:after-range={attached !== undefined}>
		{#each others as thread (thread.id)}
			<InlineThread
				virtualized
				{thread}
				{split}
				{repoPath}
				{folds}
				{editorSessionForThread}
			/>
		{/each}
	</div>
{/if}

<style>
.range-card {
	padding: 0 var(--space-2) var(--space-2);
}
.thread-row {
	display: flex;
	flex-direction: column;
	gap: var(--space-2);
}
.after-range {
	padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
}
</style>
