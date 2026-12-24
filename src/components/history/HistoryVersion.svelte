<script lang="ts">
import { copySha } from "../../lib/clipboard.js";
import { displayPath } from "../../lib/files/file-status.js";
import type { FileChange } from "../../lib/history/file-history.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { popupMenu } from "../../lib/native-menu.js";
import { exactLabel, relativeLabel } from "../../lib/relative-time.js";
import { shortOid } from "../../lib/short-oid.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import Row from "../../lib/ui/Row.svelte";
import Avatar from "../Avatar.svelte";
import HistoryChange from "./HistoryChange.svelte";

interface Props {
	change: FileChange;
	selected: boolean;
	onfocus: () => void;
	onshow: () => void;
	/** Shows the version's commit in the graph. */
	onshowcommit: () => void;
}

let { change, selected, onfocus, onshow, onshowcommit }: Props = $props();

const clock = getMinuteClock();

const ENTRY = "entry grid min-w-0 flex-1 items-center gap-x-4 gap-y-1";
const WHO = "flex min-w-0 items-center gap-2";
const AUTHOR = "truncate text-callout text-text-muted";
const WHEN = "whitespace-nowrap text-small tabular-nums text-text-muted";
const SHA = "text-small";

const short = $derived(shortOid(change.commit));
/** What the row hides past its line. The path is the one the file had in that
 *  change, which the row names only where a rename or a copy changed it. */
const hover = $derived(
	`${change.summary}\n${change.authorName} · ${exactLabel(change.authorTime)}\n${displayPath(change.path)}`,
);

async function showMenu(event: MouseEvent) {
	event.preventDefault();
	await popupMenu([
		[
			{ text: "Show in graph", action: onshowcommit },
			{ text: "Copy SHA", action: () => copySha(change.commit) },
		],
	]);
}
</script>

<!-- A version across one row, on the line the graph lays a commit on: what it
     changed, who changed it and when, and its SHA, which copies itself, so
     copying it leaves the version alone. -->
<Row
	variant="entry"
	role="option"
	tabindex={-1}
	reveal="always"
	{selected}
	title={hover}
	{onfocus}
	onclick={onshow}
	ondblclick={onshowcommit}
	oncontextmenu={(event: MouseEvent) => void showMenu(event)}
	><span class={ENTRY}
		><HistoryChange {change} /><span class="sr-only">{", "}</span
		><span class={WHO}
			><Avatar name={change.authorName} size={16} />
			<span data-testid="file-change-author" class={AUTHOR}
				>{change.authorName}</span
			></span
		><span class="sr-only">{", "}</span>
		<time
			class={WHEN}
			datetime={new Date(change.authorTime * 1000).toISOString()}
			>{relativeLabel(change.authorTime, { nowMinute: clock.minute })}</time
		></span
	>
	{#snippet actions()}
		<span class={SHA}
			><LinkButton
				mono
				tone="muted"
				tabindex={-1}
				title="Copy SHA"
				aria-label="Copy SHA {short}"
				onclick={() => void copySha(change.commit)}
				>{short}</LinkButton
			></span
		>
	{/snippet}
</Row>

<style>
/* What each version changed takes the width, and who and when keep columns
   of their own at its end, so they line up down the list as the graph's do. */
.entry {
	grid-template-columns: minmax(0, 1fr) minmax(0, 16ch) 11ch;
}

/* A narrow dock has no room for three columns, so what a version changed
   takes the whole first line and who and when sit under it, as a narrow
   commit list lays them. */
@container file-history (max-width: 480px) {
	.entry {
		grid-template-columns: minmax(0, 1fr) auto;
	}
	.entry > :global(:first-child) {
		grid-column: 1 / -1;
	}
}
</style>
