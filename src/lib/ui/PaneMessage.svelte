<script lang="ts">
import type { Snippet } from "svelte";
import StatusDot, { type StatusDotTone } from "./StatusDot.svelte";

interface Props {
	tone?: StatusDotTone | undefined;
	children: Snippet;
	cause?: string | null | undefined;
	actions?: Snippet | undefined;
}

const { tone, children, cause, actions }: Props = $props();
let onlyBusySoFar = $state(true);

$effect.pre(() => {
	if (tone !== "busy") onlyBusySoFar = false;
});

const FRAME =
	"flex h-full min-h-0 flex-1 flex-col items-center justify-center-safe gap-3 overflow-y-auto p-4 text-center text-body text-text-muted";
const MESSAGE = "flex flex-col items-center gap-1";
const SENTENCE = "flex items-start gap-2";
const MARK = "flex h-lh shrink-0 items-center";
const WORDS = "min-w-0 text-pretty wrap-anywhere";
const AFTER_A_WAIT = "animate-appear-late";

const role = $derived.by(() => {
	if (!tone) return undefined;

	return tone === "fault" ? "alert" : "status";
});
</script>

<div class={[FRAME, onlyBusySoFar && AFTER_A_WAIT]}>
	<div {role} class={MESSAGE}>
		<div class={SENTENCE}>
			{#if tone}
				<span class={MARK}><StatusDot {tone} /></span>
			{/if}
			<span class={[WORDS, tone === "fault" && "text-text"]}
				>{@render children()}</span
			>
		</div>
		{#if cause}
			<span class={WORDS}>{cause}</span>
		{/if}
	</div>
	{#if actions}
		<div class="flex gap-2">{@render actions()}</div>
	{/if}
</div>
