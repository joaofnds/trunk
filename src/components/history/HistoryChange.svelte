<script lang="ts">
import {
	changeEvent,
	type FileChange,
} from "../../lib/history/file-history.js";
import { plural } from "../../lib/plural.js";

interface Props {
	change: FileChange;
}

let { change }: Props = $props();

const WHAT = "flex min-w-0 flex-col";
const LEAD = "lead flex min-w-0 items-baseline gap-x-2";
const SUBJECT = "min-w-0 truncate text-callout text-text";
const EVENT = "min-w-0 truncate text-small text-text-muted";
const CODE_LEAD = "flex min-w-0 items-baseline gap-2";
const LINE_NUMBER = "shrink-0 text-small tabular-nums text-text-muted";
const EXCERPT = "min-w-0 truncate font-mono text-callout";
const MORE_WRITTEN = "shrink-0 text-small tabular-nums text-text-muted";
const REMOVED = "text-callout text-text-muted";
const SECONDARY = "truncate text-small text-text-muted";

const event = $derived(changeEvent(change.change));
const followed = $derived(change.lines ?? []);
const written = $derived(followed.filter((line) => line.written));
</script>

<!-- What a version changed: a file's subject or the first of the lines it
     wrote, with the subject under that, after the event that changed the file
     there, such as Added or Renamed. -->
<span class={WHAT}>
	{#if followed.length > 0}
		{#if written.length > 0}
			<span class={CODE_LEAD}
				><span class="sr-only">{"Line "}</span
				><span class={LINE_NUMBER}>{written[0].number}</span
				><span class="sr-only">{": "}</span
				><span class={EXCERPT}>{written[0].text}</span>
				{#if written.length > 1}
					<span class={MORE_WRITTEN} aria-hidden="true"
						>+{written.length - 1}</span
					><span class="sr-only"
						>and {plural(written.length - 1, "more line")}</span
					>
				{/if}</span
			>
		{:else}
			<span class={REMOVED}>Removed lines</span>
		{/if}
		<span class={SECONDARY}
			>{#if event !== null}
				<span data-testid="file-change-event">{event}</span
				><span aria-hidden="true">{" · "}</span>
			{/if}<span data-testid="file-change-summary">{change.summary}</span></span
		>
	{:else}
		<span class={LEAD}
			><span data-testid="file-change-summary" class={SUBJECT}
				>{change.summary}</span
			>
			{#if event !== null}
				<span data-testid="file-change-event" class={EVENT}>{event}</span>
			{/if}</span
		>
	{/if}
</span>

<style>
/* An event as short as Added sits beside the subject. A rename names the
   whole path it left, so it takes a line of its own where the subject would
   keep less than most of the width beside it. */
@container file-history (max-width: 480px) {
	.lead {
		flex-wrap: wrap;
	}
	.lead > :first-child {
		flex: 1 1 60%;
	}
}
</style>
