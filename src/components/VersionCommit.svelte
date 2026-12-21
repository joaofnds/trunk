<script lang="ts">
import GitGraph from "@lucide/svelte/icons/git-graph";
import { copySha } from "../lib/clipboard.js";
import { exactDate } from "../lib/exact-date.js";
import { dateTimeLabel } from "../lib/relative-time.js";
import type { CommitDetail } from "../lib/types.js";
import Badge from "../lib/ui/Badge.svelte";
import Button from "../lib/ui/Button.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import FoldChevron from "../lib/ui/FoldChevron.svelte";
import LinkButton from "../lib/ui/LinkButton.svelte";
import RowAction from "../lib/ui/RowAction.svelte";
import Avatar from "./Avatar.svelte";

interface Props {
	detail: CommitDetail;
	/** Whether the message shows under the subject, kept by the caller so it
	 *  holds from one version to the next. */
	open?: boolean;
	/** Shows the commit in the graph, where a graph can show it. */
	onshowcommit?: () => void;
}

let { detail, open = $bindable(true), onshowcommit }: Props = $props();

let reading = $state(false);

const short = $derived(detail.oid.slice(0, 7));
const preview = $derived(
	detail.body
		?.split("\n")
		.map((line) => line.trim())
		.find((line) => line !== "") ?? null,
);

const HEADER = "shrink-0 flex items-start gap-2 px-3 py-2 shadow-hairline";
const TEXT = "flex min-w-0 flex-1 flex-col gap-1";
const LINE = "flex min-w-0 items-center gap-2";
const SUBJECT =
	"flex min-w-0 flex-1 items-center gap-1 text-body font-medium text-text-strong";
const UNDER = "flex min-w-0 items-center gap-1 text-small text-text-muted";
const MESSAGE = "flex flex-col gap-2 text-callout text-text select-text";
const BODY = "font-prose whitespace-pre-wrap wrap-anywhere";
</script>

<!--
	The commit a version of the file comes from, above its code: its subject,
	which leads to the commit in the graph where a graph can show it, who wrote it
	and when, its SHA, which copies itself, and the first line of its message,
	which opens whole.
-->
<section aria-label="Commit {short}" class={HEADER}>
	<Avatar name={detail.author_name} size={20} />
	<div class={TEXT}>
		<div class={LINE}>
			<h2 class={SUBJECT}>
				{#if onshowcommit === undefined}
					<span class="min-w-0 truncate">{detail.summary}</span>
				{:else}
					<span class="min-w-0"
						><LinkButton truncate title="Show in graph" onclick={onshowcommit}
							>{detail.summary}</LinkButton
						></span
					>
					<RowAction
						tone="muted"
						size="compact"
						tabindex={-1}
						aria-label="Show in graph"
						title="Show in graph"
						onclick={onshowcommit}
						><GitGraph size={12} aria-hidden="true" /></RowAction
					>
				{/if}
			</h2>
			<Badge
				title="Copy SHA"
				aria-label="Copy SHA {short}"
				onclick={() => void copySha(detail.oid)}
				>{short}</Badge
			>
			<Button
				icon
				size="xs"
				variant="ghost"
				aria-expanded={open}
				aria-label={open ? "Collapse commit message" : "Expand commit message"}
				tooltip={open ? "Collapse commit message" : "Expand commit message"}
				onclick={() => (open = !open)}
				><FoldChevron {open} /></Button
			>
		</div>
		{#if open}
			<div class={UNDER}>
				<span class="truncate">{detail.author_name}</span>
				<span aria-hidden="true">·</span>
				<time class="shrink-0" use:exactDate={detail.author_timestamp}
					>{dateTimeLabel(detail.author_timestamp)}</time
				>
			</div>
			{#if preview !== null}
				<div class={UNDER}>
					<span class="min-w-0 flex-1 truncate text-text">{preview}</span>
					<span class="shrink-0"
						><LinkButton tone="muted" onclick={() => (reading = true)}
							>Full message</LinkButton
						></span
					>
				</div>
			{/if}
		{/if}
	</div>
</section>

{#if reading}
	<Dialog title="Commit message" size="md" oncancel={() => (reading = false)}>
		<div class={MESSAGE}>
			<p class="text-small text-text-muted">
				{detail.author_name} · {dateTimeLabel(detail.author_timestamp)} ·
				<span class="font-mono">{short}</span>
			</p>
			<p class="font-prose font-medium text-text-strong wrap-anywhere"
				>{detail.summary}</p
			>
			{#if detail.body !== null}
				<p class={BODY}>{detail.body}</p>
			{/if}
		</div>
		<div class="mt-4 flex justify-end">
			<Button onclick={() => (reading = false)}>Close</Button>
		</div>
	</Dialog>
{/if}
