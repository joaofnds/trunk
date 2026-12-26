<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	label: string;
	detail?: Snippet | undefined;
	leading?: Snippet;
	control: Snippet;
	status?: Snippet;
}

const { label, detail, leading, control, status }: Props = $props();

const ROW = "flex flex-col gap-2 py-3";
const LINE = "flex items-start gap-3";
const LEAD = "flex shrink-0 items-center h-control-sm text-text-muted";
const LABEL = "text-body font-medium text-text-strong wrap-anywhere";
const DETAIL = "text-callout text-text-muted wrap-anywhere";
const CONTROL = "flex shrink-0 items-center gap-2";
</script>

<div class={ROW}>
	<div class={LINE}>
		{#if leading}
			<div class={LEAD}>{@render leading()}</div>
		{/if}
		<div class="flex min-w-0 flex-1 flex-col gap-1">
			<span class={LABEL}>{label}</span>
			{#if detail}
				<span class={DETAIL}>{@render detail()}</span>
			{/if}
		</div>
		{#if control}
			<div class={CONTROL}>{@render control()}</div>
		{/if}
	</div>
	{#if status}
		{@render status()}
	{/if}
</div>
