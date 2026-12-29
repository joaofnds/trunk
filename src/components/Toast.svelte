<script lang="ts">
import type { Attachment } from "svelte/attachments";
import { fly } from "svelte/transition";
import { FAST_MS, motionDuration } from "../lib/motion-duration.js";
import { repositoryName } from "../lib/path.js";
import { plural } from "../lib/plural.js";
import { getScheduler } from "../lib/scheduler.js";
import {
	dismissToast,
	type Toast,
	type ToastKind,
	toasts,
} from "../lib/toast.svelte.js";
import Button from "../lib/ui/Button.svelte";
import ToastCard, { type ToastTone } from "../lib/ui/ToastCard.svelte";

interface Props {
	/** The path of the repository on screen. */
	repository: string | null;
}

const { repository }: Props = $props();

const TONE: Record<ToastKind, ToastTone> = {
	success: "success",
	error: "danger",
};

const SUCCESS_SHOWN_MS = 3000;

const scheduler = getScheduler();

let viewport = $state<HTMLDivElement>();
let list = $state<HTMLDivElement>();
let overflow = $state(false);
let earlier = $state(0);

function measure() {
	if (!viewport || !list) return;

	const top = viewport.getBoundingClientRect().top;
	overflow = list.offsetHeight > viewport.clientHeight;
	earlier = Array.from(list.children).filter(
		(card) => card.getBoundingClientRect().top < top - 1,
	).length;
}

$effect(() => {
	if (!viewport || !list) return;

	const observer = new ResizeObserver(measure);
	observer.observe(list);
	observer.observe(viewport);

	return () => observer.disconnect();
});

/** The user takes a failure to be about the repository in front of them. */
function elsewhere(toast: Toast): string | undefined {
	if (toast.repository === null || toast.repository === repository) {
		return undefined;
	}

	return repositoryName(toast.repository);
}

function closesItself({ id, kind }: Toast): Attachment | undefined {
	if (kind === "error") return undefined;

	return () => {
		const closing = scheduler.setTimeout(
			() => dismissToast(id),
			SUCCESS_SHOWN_MS,
			{ background: true },
		);
		return () => scheduler.clearTimeout(closing);
	};
}

function revealEnd() {
	const card = earlier ? list?.firstElementChild : list?.lastElementChild;
	const button = card?.querySelector("button");
	button?.focus({ preventScroll: true });
	card?.scrollIntoView({ block: earlier ? "start" : "end" });
}
</script>

<div
	class="fixed bottom-4 left-4 right-4 w-fit max-w-toast toast-stack flex flex-col gap-1 z-toast pointer-events-none"
>
	{#if overflow && toasts.items.length > 1}
		<div class="flex w-fit rounded bg-surface-raised pointer-events-auto">
			<Button size="sm" onclick={revealEnd}>
				{earlier
					? plural(earlier, "Earlier Notification")
					: "Latest Notifications"}
			</Button>
		</div>
	{/if}
	<div
		class="flex min-h-0 flex-col-reverse overflow-y-auto pointer-events-auto"
		data-scroll-thumb="none"
		bind:this={viewport}
		onscroll={measure}
	>
		<div
			role="log"
			aria-label="Notifications"
			class="flex shrink-0 flex-col gap-2"
			bind:this={list}
		>
			{#each toasts.items as toast (toast.id)}
				<div
					class="pointer-events-auto"
					{@attach closesItself(toast)}
					transition:fly={{ y: 8, duration: motionDuration(FAST_MS) }}
				>
					<ToastCard
						tone={TONE[toast.kind]}
						from={elsewhere(toast)}
						onclick={() => dismissToast(toast.id)}
					>
						{toast.message}
					</ToastCard>
				</div>
			{/each}
		</div>
	</div>
</div>

<style>
.toast-stack {
	max-height: calc(100% - 2 * var(--space-4));
}
</style>
