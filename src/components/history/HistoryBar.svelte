<script lang="ts">
import X from "@lucide/svelte/icons/x";
import { splitFilePath } from "../../lib/files/file-path.js";
import type { HistoryNames } from "../../lib/history/history-naming.js";
import { shortOid } from "../../lib/short-oid.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	names: HistoryNames;
	/** The commit the listed history starts from, or null while none is listed. */
	start: string | null;
	onclose: () => void;
}

let { names, start, onclose }: Props = $props();

const BAR =
	"flex min-h-bar shrink-0 items-center gap-2 py-1 pl-3 pr-1 shadow-hairline";
const TITLE = "title shrink-0 text-callout text-text-muted";
const SUBJECT = "flex min-w-0 flex-1 items-center gap-2";
const NAME = "min-w-0 truncate text-callout font-medium text-text-strong";
const SCOPE = "shrink-0 text-small tabular-nums text-text-muted";
const START = "start flex shrink-0 items-center gap-2";
const FROM = "shrink-0 text-small text-text-muted";
const SHA = "font-mono text-small text-text-muted";
const TOOLS = "flex shrink-0 items-center gap-1";

const closing = $derived(`Close ${names.title.toLowerCase()}`);
</script>

<!-- The one line that says what the history is of and where it starts. -->
<div class={BAR}>
	<span class={TITLE}>{names.title}</span>
	<span class={SUBJECT}>
		<span class={NAME} title={names.path}
			>{splitFilePath(names.path).name}</span
		>
		{#if names.scope !== null}
			<span class={SCOPE}>{names.scope}</span>
		{/if}
		{#if start !== null}
			<span class={START}
				><span class={FROM}>From</span>
				<span class={SHA}>{shortOid(start)}</span></span
			>
		{/if}
	</span>
	<span class={TOOLS}>
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label={closing}
			tooltip={closing}
			onclick={onclose}
			><X size={14} aria-hidden="true" /></Button
		>
	</span>
</div>

<style>
/* A narrow dock keeps the file's name and gives up what else the bar says. */
@container file-history (max-width: 480px) {
	.title,
	.start {
		display: none;
	}
}
</style>
