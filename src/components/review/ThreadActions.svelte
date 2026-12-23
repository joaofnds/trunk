<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import type { Thread, ThreadState } from "../../lib/command-replies.js";
import { setThreadState } from "../../lib/review/review-comment-actions.js";
import { isSettled } from "../../lib/review/review-filter.js";
import {
	type KeysActOn,
	REVIEW_KEYS,
	type ReviewKey,
	shortcutHint,
} from "../../lib/review/review-shortcuts.js";
import { singleClick } from "../../lib/single-click.js";
import Button, { type ButtonVariant } from "../../lib/ui/Button.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	keysActOn: KeysActOn;
}

let { thread, repoPath, keysActOn }: Props = $props();

interface StateAction {
	readonly next: ThreadState;
	readonly label: string;
	readonly variant: ButtonVariant;
	readonly key?: ReviewKey;
}

// Mark done comes last and in the success tone, since it is the step the
// thread is waiting for and it sits at the card's edge.
const STATE_ACTIONS: readonly StateAction[] = [
	{
		next: "dismissed",
		label: "Dismiss",
		variant: "secondary",
		key: REVIEW_KEYS.dismissed,
	},
	{ next: "addressed", label: "Mark addressed", variant: "secondary" },
	{
		next: "open",
		label: "Reopen",
		variant: "secondary",
		key: REVIEW_KEYS.open,
	},
	{
		next: "done",
		label: "Mark done",
		variant: "success",
		key: REVIEW_KEYS.done,
	},
];

// Reopen beside Mark done on an addressed thread reads as a contradiction, so
// rejecting the agent's claim is left to the panel's O key.
const offered = $derived(
	STATE_ACTIONS.filter(
		({ next }) =>
			thread.allowed_transitions.includes(next) &&
			(next !== "open" || isSettled(thread.state)),
	),
);
</script>

<fieldset
	class="ml-auto flex min-w-auto items-center gap-1 pointer-events-auto"
	aria-label="Thread actions"
>
	{#each offered as { next, label, variant, key } (next)}
		<Button
			size="sm"
			{variant}
			{...key ? shortcutHint(label, key, keysActOn) : undefined}
			onclick={(event) =>
				singleClick(event, () => setThreadState(repoPath, thread.id, next))}
		>
			{#if next === "done"}
				<Check size={12} aria-hidden="true" />
			{/if}
			{label}
		</Button>
	{/each}
</fieldset>
