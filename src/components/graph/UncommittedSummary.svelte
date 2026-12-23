<script lang="ts">
import Pencil from "@lucide/svelte/icons/pencil";
import {
	STATUS_BADGES,
	WIP_BADGE_ORDER,
} from "../../lib/files/status-badges.js";
import type { WipStats } from "../../lib/types.js";
import HitArea from "../../lib/ui/HitArea.svelte";
import ConventionalSummary from "./ConventionalSummary.svelte";

interface Props {
	/** The commit draft's subject, empty while it has none. */
	summary: string;
	/** How many files hold each kind of change. */
	stats?: WipStats;
	/** Whether the draft's Summary field has the focus. */
	draftFocused: boolean;
	/** Asks for the draft's Summary field. */
	onedit?: () => void;
	onfocus?: () => void;
}

let { summary, stats, draftFocused, onedit, onfocus }: Props = $props();

const PLACEHOLDER = "// WIP";
// The name starts with the text the label shows, so a user who reads it out to
// voice control reaches the label.
const label = $derived(`${summary || PLACEHOLDER}, edit commit summary`);
const badges = $derived(
	WIP_BADGE_ORDER.flatMap(({ key, status }) => {
		const count = stats?.[key] ?? 0;
		return count > 0 ? [{ ...STATUS_BADGES[status], count }] : [];
	}),
);
</script>

<div
	data-testid="commit-row-summary"
	class="flex-1 flex items-center gap-2 min-w-0 self-stretch overflow-hidden whitespace-nowrap"
>
	<span class="flex min-w-0 self-stretch">
		<HitArea
			aria-label={label}
			cursor="pointer"
			onfocus={() => onfocus?.()}
			onclick={(e) => {
				e.stopPropagation();
				onedit?.();
			}}
			><span class="flex items-center gap-2 min-w-0 overflow-hidden"
				><span
					class="overflow-hidden text-ellipsis"
					class:italic={!summary}
					class:text-text-muted={!summary}
					>{#if summary}
						<ConventionalSummary {summary} />
					{:else}
						{PLACEHOLDER}
					{/if}</span
				><span
					data-testid="wip-edit-mark"
					class={[
						"flex-shrink-0",
						draftFocused
							? "text-accent"
							: "invisible group-hover:visible text-text-subtle",
					]}
					><Pencil size={12} aria-hidden="true" /></span
				></span
			></HitArea
		>
	</span>
	{#if badges.length}
		<span class="flex items-center gap-2 flex-shrink-0 font-mono text-small">
			{#each badges as b}
				<span title={b.title} style:color={b.color}>{b.letter} {b.count}</span>
			{/each}
		</span>
	{/if}
</div>
