<script lang="ts">
import type { Snippet } from "svelte";
import StatusDot, { type StatusDotTone } from "./StatusDot.svelte";

interface Props {
	/** How the thing it reports on stands, drawn as the dot before the sentence. */
	tone: StatusDotTone | undefined;
	/** The one sentence saying how it stands. Without one it says nothing, and
	 *  keeps its status region mounted, empty and out of the layout, so the next
	 *  sentence it says is read out as a change. */
	children: Snippet | undefined;
	/** What it says beyond the sentence, under it: reasons, the raw cause. */
	more?: Snippet | undefined;
	/** The one step that brings it back, at the trailing edge. */
	action?: Snippet | undefined;
}

let { tone, children, more, action }: Props = $props();

const FRAME = "flex flex-col gap-1 text-callout text-text-muted";
const SILENT = "sr-only";
const LINE = "flex items-start gap-3";
const BODY = "flex min-w-0 flex-1 items-start gap-2";
const MARK = "line flex w-control-xs shrink-0 items-center justify-center";
const INDENT = "w-control-xs shrink-0";
const SENTENCE = "min-w-0 flex-1 text-text wrap-anywhere";
const MORE = "flex min-w-0 flex-1 flex-col gap-1";
const ACTION = "line flex shrink-0 items-center";
</script>

<!-- A status: the dot and the sentence, with the action beside the sentence's
     first line, and what it says more under it across the whole width, in line
     with the sentence's text. -->
<div class={[FRAME, !children && SILENT]}>
	<div class={LINE}>
		<div class={BODY}>
			{#if tone}
				<span class={MARK}><StatusDot {tone} /></span>
			{/if}
			<span role="status" class={SENTENCE}
				>{#if children}
					{@render children()}
				{/if}</span
			>
		</div>
		{#if action}
			<div class={ACTION}>{@render action()}</div>
		{/if}
	</div>
	{#if more}
		<div class={BODY}>
			<span class={INDENT}></span>
			<div class={MORE}>{@render more()}</div>
		</div>
	{/if}
</div>

<style>
/* The dot and the action are centred on the sentence's first line, however many
   lines it wraps to. A button taller than the line overhangs it evenly. */
.line {
	height: var(--text-callout--line-height);
}
</style>
