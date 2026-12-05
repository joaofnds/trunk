<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	label: string;
	/** A line under the label saying more about it. */
	detail?: Snippet;
	/** A glyph before the label. */
	leading?: Snippet;
	/** The control or the value at the trailing edge, level with the label. */
	control?: Snippet;
	/** How the setting stands, under the label and the control, across the row. */
	status?: Snippet;
}

let { label, detail, leading, control, status }: Props = $props();

const ROW = "flex flex-col gap-2 mx-3 py-3";
const LINE = "flex items-start gap-3";
const LEAD = "flex shrink-0 items-center h-control-sm text-text-muted";
const LABEL = "text-body font-medium text-text-strong wrap-anywhere";
const DETAIL = "text-callout text-text-muted wrap-anywhere";
const CONTROL = "flex shrink-0 items-center gap-2";
</script>

<!-- One row of a SettingsGroup: the label and its detail wrap on the left, the
     control stands on the right at the label's line, and the status runs under
     both, a step clear of the control so an action of its own does not crowd it.
     It stands in from the group's edges by a margin rather than a padding, so the
     rule the group draws between rows stops where the text does. -->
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
