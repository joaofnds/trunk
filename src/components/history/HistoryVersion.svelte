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
	onshowcommit: () => void;
}

const { change, selected, onfocus, onshow, onshowcommit }: Props = $props();

const clock = getMinuteClock();

const WHO = "flex min-w-0 flex-1 items-center gap-2";
const AUTHOR = "truncate text-callout text-text-muted";
const WHEN =
	"ml-auto whitespace-nowrap pl-2 text-small tabular-nums text-text-muted";
const SHA = "text-small";

const short = $derived(shortOid(change.commit));
const hover = $derived(
	`${change.summary}\n${change.authorName} · ${exactLabel(change.authorTime)}\n${displayPath(change.path)}`,
);

async function showMenu(event: MouseEvent) {
	event.preventDefault();
	await popupMenu(
		[
			[
				{ text: "Show in Graph", action: onshowcommit },
				{ text: "Copy SHA", action: () => copySha(change.commit) },
			],
		],
		event,
	);
}
</script>

<Row
	variant="entry"
	role="option"
	actionsLine="detail"
	reveal="always"
	{selected}
	tooltip={hover}
	{onfocus}
	onclick={onshow}
	ondblclick={onshowcommit}
	oncontextmenu={(event: MouseEvent) => void showMenu(event)}
	><HistoryChange {change} /><span class="sr-only">{", "}</span>
	{#snippet detail()}
		<span class={WHO}
			><Avatar name={change.authorName} size={16} />
			<span data-testid="file-change-author" class={AUTHOR}
				>{change.authorName}</span
			><span class="sr-only">{", "}</span>
			<time
				class={WHEN}
				datetime={new Date(change.authorTime * 1000).toISOString()}
				>{relativeLabel(change.authorTime, { nowMinute: clock.minute })}</time
			></span
		>
	{/snippet}
	{#snippet actions()}
		<span class={SHA}
			><LinkButton
				mono
				tone="muted"
				tabindex={-1}
				tooltip="Copy SHA"
				aria-label="Copy SHA {short}"
				onclick={() => void copySha(change.commit)}
				>{short}</LinkButton
			></span
		>
	{/snippet}
</Row>
