<script lang="ts">
import { type ComponentProps, untrack } from "svelte";
import CommitGraph from "../../components/graph/CommitGraph.svelte";
import { GraphPages } from "../../lib/graph/graph-pages.svelte.js";

interface Props extends Omit<ComponentProps<typeof CommitGraph>, "pages"> {
	/** How many files the working tree changes, whose row leads when any does. */
	wipCount: number;
	hiddenRefsKnown: boolean;
	onrows: (pages: GraphPages) => void;
}

const { wipCount, hiddenRefsKnown, onrows, ...graph }: Props = $props();

/** The pages the graph draws, as the repository's view hands them to it. */
export const pages = new GraphPages({
	repository: () => graph.repoPath,
	changes: untrack(() => graph.changes),
	hiddenRefsKnown: () => hiddenRefsKnown,
	inFront: () => graph.tabActive,
	dirty: () => wipCount > 0,
});

let drawn: CommitGraph;

export function scrollToOid(
	oid: string,
	isStillRequested: () => boolean,
): Promise<void> {
	return drawn.scrollToOid(oid, isStillRequested);
}

export function openFind(): void {
	drawn.openFind();
}

$effect(() => onrows(pages));
</script>

<CommitGraph bind:this={drawn} {...graph} {pages} />
