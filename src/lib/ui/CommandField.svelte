<script lang="ts">
import Copy from "@lucide/svelte/icons/copy";
import Button from "./Button.svelte";

interface Props {
	/** A command the user runs in a terminal. */
	command: string;
	/** Asks for the command to be copied, which the caller confirms. */
	oncopy(command: string): void;
}

let { command, oncopy }: Props = $props();

const WELL =
	"flex min-w-0 items-center gap-2 rounded bg-bg pl-3 pr-1 shadow-field h-control";
const TEXT = "min-w-0 flex-1 truncate font-mono text-callout text-text-strong";
</script>

<!-- A command the user runs elsewhere, on the input well, with its copy. -->
<div class={WELL}>
	<code class={TEXT}>{command}</code>
	<Button
		variant="ghost"
		size="sm"
		icon
		aria-label="Copy command"
		tooltip="Copy"
		onclick={() => oncopy(command)}
		><Copy size={13} /></Button
	>
</div>
