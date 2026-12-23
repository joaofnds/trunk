<script lang="ts">
import type { Snippet } from "svelte";
import { laneColor } from "../../lib/graph/lanes.js";
import { plural } from "../../lib/plural.js";
import type {
	ReviewGroup,
	ReviewSection,
} from "../../lib/review/review-sections.js";
import type { ShownThreads } from "../../lib/review/shown-threads.svelte.js";
import BranchChip from "../BranchChip.svelte";
import ReviewMeta from "./ReviewMeta.svelte";

interface Props {
	section: ReviewSection;
	threads: ShownThreads;
	group: Snippet<[ReviewGroup]>;
}

const { section, threads, group: drawGroup }: Props = $props();

const shown = $derived(
	section.groups.filter((group) => !threads.hides(group.threads)),
);
const lane = $derived(
	section.colorIndex === null
		? "var(--color-text-subtle)"
		: laneColor(section.colorIndex),
);
const summary = $derived.by(() => {
	const commits = shown.filter(
		({ kind }) => kind === "commit" || kind === "gone",
	);
	const count = shown.reduce(
		(sum, group) => sum + threads.count(group.threads),
		0,
	);
	return [
		...(commits.length > 0 ? [plural(commits.length, "commit")] : []),
		plural(count, "thread"),
	].join(" · ");
});
</script>

<section
	aria-label={section.branch === null
		? "Not on any branch"
		: `Branch ${section.branch}`}
	style:--lane={lane}
	style:display={shown.length === 0 ? "none" : "block"}
>
	<header class="head flex items-center gap-2 h-bar px-4 bg-surface-raised">
		{#if section.branch === null}
			<span class="font-medium text-callout text-text-subtle"
				>Not on any branch</span
			>
		{:else}
			<span class="ref flex min-w-0">
				<BranchChip name={section.branch} tone="lane" />
			</span>
			{#if section.isHead}
				<ReviewMeta>checked out</ReviewMeta>
			{/if}
		{/if}
		<span class="flex-1"></span>
		<ReviewMeta>{summary}</ReviewMeta>
	</header>
	<ul class="list-none m-0 p-0">
		{#each section.groups as group (group.key)}
			{@render drawGroup(group)}
		{/each}
	</ul>
</section>

<style>
/* A branch's head stays in view while its commits scroll under it, and each
   commit's head stays under that. */
.head {
	position: sticky;
	top: 0;
	z-index: 4;
	box-shadow: var(--shadow-hairline);
}
.ref {
	max-width: 60%;
}
</style>
