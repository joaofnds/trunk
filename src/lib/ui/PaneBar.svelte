<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLAttributes } from "svelte/elements";

type Lead = "words" | "mark";

interface Props
	extends Omit<HTMLAttributes<HTMLDivElement>, "class" | "style" | "title"> {
	lead?: Lead;
	raised?: boolean;
	wraps?: boolean;
	children: Snippet;
	actions?: Snippet | undefined;
}

const {
	lead = "words",
	raised = false,
	wraps = false,
	children,
	actions,
	...rest
}: Props = $props();

const FRAME =
	"flex min-h-bar shrink-0 items-center gap-x-2 gap-y-1 py-1 pr-2 shadow-hairline";
const ACTIONS = "ml-auto flex items-center justify-end gap-1";

const LEADS: Record<Lead, string> = {
	words: "pl-3",
	mark: "pl-2",
};
</script>

<div
	class={[
		FRAME,
		LEADS[lead],
		raised ? "bg-surface-raised" : "bg-surface",
		wraps && "flex-wrap",
	]}
	{...rest}
>
	{@render children()}
	{#if actions}
		<div class={[ACTIONS, wraps ? "flex-wrap" : "shrink-0"]}
			>{@render actions()}</div
		>
	{/if}
</div>
