<script lang="ts">
import X from "@lucide/svelte/icons/x";
import { splitFilePath } from "../../lib/files/file-path.js";
import type { HistoryNames } from "../../lib/history/history-naming.js";
import { shortOid } from "../../lib/short-oid.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	names: HistoryNames;
	start: string | null;
	onclose: () => void;
}

const { names, start, onclose }: Props = $props();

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

<div class={BAR}>
	<span class={TITLE}>{names.title}</span>
	<span class={SUBJECT}>
		<span class={NAME} data-tooltip={names.path}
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
@container file-history (max-width: 480px) {
	.title,
	.start {
		display: none;
	}
}
</style>
