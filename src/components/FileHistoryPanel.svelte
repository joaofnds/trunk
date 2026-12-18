<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import ArrowRight from "@lucide/svelte/icons/arrow-right";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import X from "@lucide/svelte/icons/x";
import { onMount } from "svelte";
import { changeEvent, type FileChange } from "../lib/file-history.js";
import type { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import { displayPath } from "../lib/file-status.js";
import { currentMinute } from "../lib/now.svelte.js";
import { exactLabel, relativeLabel } from "../lib/relative-time.js";
import Button from "../lib/ui/Button.svelte";
import Row from "../lib/ui/Row.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";

interface Props {
	visit: FileHistoryVisit;
}

let { visit }: Props = $props();

let list: HTMLDivElement | undefined = $state();

const path = $derived(visit.file ? displayPath(visit.file.path) : "");
const loading = $derived(visit.status.status === "loading");
const failure = $derived(
	visit.status.status === "failed" ? visit.status.message : null,
);
/** Says the file has no history only once its history is read. */
const empty = $derived(
	visit.status.status === "ready" && visit.changes.length === 0
		? nothing
		: undefined,
);

onMount(() => list?.focus());

const PANEL = "flex size-full min-h-0 flex-col bg-surface";
const BAR =
	"min-h-bar shadow-hairline py-1 px-1 flex items-center gap-1 shrink-0";
const TITLE = "flex-1 min-w-0 px-2 truncate text-callout font-medium";
const PATH = "shrink-0 px-3 pt-2 pb-1 font-mono text-callout break-all";
const SCROLL = "min-h-0 flex-1 overflow-y-auto px-2 pb-2 flex flex-col gap-2";
const LIST = "keyed-list flex flex-col gap-1 focus-visible:outline-hidden";
const DETAIL = "flex min-w-0 flex-col gap-1 text-small text-text-muted";

/** What the change did to the file beyond its text, and the path it had there
 *  when that is not the listed one. */
function eventOf(change: FileChange): string | null {
	const event = changeEvent(change.change);
	const listed = visit.file?.path;
	const elsewhere = change.path !== listed ? displayPath(change.path) : null;
	if (event !== null && elsewhere !== null) return `${event}, at ${elsewhere}`;
	return event ?? elsewhere;
}

/** Steps through the versions with the arrows, and leaves with Escape: to the
 *  diff from a version, and out of the history from the diff. */
function keyed(event: KeyboardEvent) {
	if (event.key === "ArrowDown") {
		event.preventDefault();
		const newest = visit.changes[0];
		if (visit.chosen < 0 && newest !== undefined) visit.show(newest);
		else void visit.older();
	} else if (event.key === "ArrowUp") {
		event.preventDefault();
		visit.newer();
	} else if (event.key === "Escape") {
		event.preventDefault();
		if (visit.version !== null) void visit.backToDiff();
		else visit.close();
	}
}
</script>

<!--
	A file's history, newest first, through its renames. A press on a change
	shows the file as that change left it; the arrows step to the next version
	either way, and Back and Forward retrace the versions read.
-->
<section aria-label="File history" class={PANEL}>
	<div class={BAR}>
		<span class={TITLE}>File history</span>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Back"
			tooltip="Back"
			disabled={!visit.canGoBack}
			onclick={() => void visit.back()}
			><ArrowLeft size={14} aria-hidden="true" /></Button
		>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Forward"
			tooltip="Forward"
			disabled={!visit.canGoForward}
			onclick={() => void visit.forward()}
			><ArrowRight size={14} aria-hidden="true" /></Button
		>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Newer version"
			tooltip="Newer version"
			disabled={!visit.canStepNewer}
			onclick={() => visit.newer()}
			><ChevronUp size={14} aria-hidden="true" /></Button
		>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Older version"
			tooltip="Older version"
			disabled={!visit.canStepOlder}
			onclick={() => void visit.older()}
			><ChevronDown size={14} aria-hidden="true" /></Button
		>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Close file history"
			tooltip="Close file history"
			onclick={() => visit.close()}
			><X size={14} aria-hidden="true" /></Button
		>
	</div>
	<p class={PATH}>{path}</p>
	<div class={SCROLL}>
		<div
			bind:this={list}
			role="listbox"
			tabindex="0"
			aria-label="Changes to {path}"
			class={LIST}
			onkeydown={keyed}
		>
			{#each visit.changes as change, at (change.commit)}
				{@const event = eventOf(change)}
				<Row
					variant="entry"
					role="option"
					tabindex={-1}
					selected={at === visit.chosen}
					onfocus={() => list?.focus()}
					onclick={() => visit.show(change)}
					><span
						data-testid="file-change-summary"
						class="text-callout wrap-anywhere"
						>{change.summary}</span
					>
					{#snippet detail()}
						<span class={DETAIL}>
							{#if event !== null}
								<span
									data-testid="file-change-event"
									class="text-text wrap-anywhere"
									>{event}</span
								>
							{/if}
							<span class="truncate"
								>{change.authorName} ·
								<time title={exactLabel(change.authorTime)}
									>{relativeLabel(change.authorTime, currentMinute())}</time
								>
								·
								<span class="font-mono">{change.commit.slice(0, 7)}</span></span
							>
						</span>
					{/snippet}
				</Row>
			{/each}
		</div>
		{#if visit.more}
			<span class="flex justify-center">
				<Button size="sm" busy={loading} onclick={() => void visit.loadOlder()}
					>Show older changes</Button
				>
			</span>
		{/if}
		<StatusLine
			tone={failure !== null ? "fault" : loading ? "busy" : undefined}
			children={failure !== null ? failed : loading ? reading : empty}
			action={failure !== null ? retry : undefined}
		/>
	</div>
</section>

{#snippet failed()}
	{failure}
{/snippet}

{#snippet reading()}
	Reading the file's history…
{/snippet}

{#snippet nothing()}
	No commit changed this file.
{/snippet}

{#snippet retry()}
	<Button size="sm" onclick={() => void visit.retry()}>Retry</Button>
{/snippet}
