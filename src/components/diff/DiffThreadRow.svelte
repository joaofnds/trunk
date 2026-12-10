<script lang="ts">
import ArrowLeftRight from "@lucide/svelte/icons/arrow-left-right";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import { LogicalPosition } from "@tauri-apps/api/dpi";
import type { DiffRow, ThreadRange } from "../../lib/diff-rows.js";
import { forDisplay } from "../../lib/display-text.js";
import { reportErrorToast } from "../../lib/error-report.js";
import { nativeMenu } from "../../lib/native-menu.js";
import type { ThreadEditorSession } from "../../lib/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import type { Thread } from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import InlineThread from "./InlineThread.svelte";

interface Props {
	item: Extract<DiffRow, { kind: "comment" | "thread-header" }>;
	repoPath: string;
	folds: ThreadFolds;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	onjumpstart: (id: string) => void;
	onactivaterange?: (thread: Thread) => void;
	split?: boolean;
}

let {
	item,
	repoPath,
	folds,
	editorSessionForThread,
	onjumpstart,
	onactivaterange,
	split = false,
}: Props = $props();

type RangeHeader = Extract<DiffRow, { kind: "thread-header" }>;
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
	header: RangeHeader,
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

		if (
			item.kind === "thread-header" &&
			item.range.thread.id === header.range.thread.id
		)
			return item;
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

{#if item.kind === "thread-header"}
	{@const header = item}
	<InlineThread
		virtualized
		part="header"
		thread={header.range.thread}
		rangeLabel={rangeLabel(header.range)}
		{repoPath}
		{folds}
	>
		{#snippet rangeSwitcher()}
			{@const select = onactivaterange}
			{#if select && header.alternatives.length === 1}
				{@const other = header.alternatives[0]}
				{@const label = rangeLabel(other)}
				{@const sameRange = label === rangeLabel(header.range)}
				<span class="pointer-events-auto">
					<Button
						size="base"
						variant="ghost"
						tabindex={0}
						aria-label={sameRange ? `Show other thread · ${label}` : undefined}
						tooltip={menuLabel(other)}
						onclick={() => select(other.thread)}
					>
						<ArrowLeftRight size={14} aria-hidden="true" />
						{sameRange ? "Show other thread" : `Show ${label.toLowerCase()}`}
					</Button>
				</span>
			{:else if select && header.alternatives.length > 1}
				<span class="pointer-events-auto">
					<Button
						size="base"
						variant="ghost"
						tabindex={0}
						aria-haspopup="menu"
						aria-label="{header.alternatives.length + 1} threads · Switch range"
						onclick={(event) =>
							void openRangeMenu(header, event.currentTarget, select)}
					>
						{header.alternatives.length + 1} threads
						<ChevronDown size={14} aria-hidden="true" />
					</Button>
				</span>
			{/if}
		{/snippet}
	</InlineThread>
{:else}
	{@const range = item.threads.find(
		(thread) => thread.id === item.rangeThreadId,
	)}
	{@const others = item.threads.filter(
		(thread) => thread.id !== item.rangeThreadId,
	)}
	{#if range}
		{#key range.id}
			<InlineThread
				virtualized
				thread={range}
				{repoPath}
				{folds}
				{editorSessionForThread}
				part="body"
				onjumpstart={() => onjumpstart(range.id)}
			/>
		{/key}
	{/if}
	{#if others.length > 0}
		<div class="thread-row" class:after-range={range !== undefined}>
			{#each others as thread (thread.id)}
				<InlineThread
					virtualized
					{thread}
					{repoPath}
					{folds}
					{editorSessionForThread}
				/>
			{/each}
		</div>
	{/if}
{/if}

<style>
.thread-row {
	display: flex;
	flex-direction: column;
	gap: var(--space-2);
}
.after-range {
	padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
}
</style>
