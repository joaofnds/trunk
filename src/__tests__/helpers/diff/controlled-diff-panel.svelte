<script lang="ts">
import type { ComponentProps } from "svelte";
import DiffPanel from "../../../components/diff/DiffPanel.svelte";
import type { Side, Thread } from "../../../lib/command-replies.js";
import { DiffPreferences } from "../../../lib/diff/diff-preferences.svelte.js";
import type { DiffReview } from "../../../lib/diff/diff-review.js";
import type { PanelDiff } from "../../../lib/diff/panel-diff.js";
import type { ContentMode } from "../../../lib/files/diff-modes.js";
import { displayPath } from "../../../lib/files/file-status.js";
import { diffComposerTarget } from "../../../lib/review/review-composer.svelte.js";
import { aThreadId } from "../review-ids.js";
import { ThreadBuilder } from "../thread-builder.js";
import { FakeWorkingTree } from "./fake-working-tree.svelte.js";
import { GivenDiff } from "./given-diff.js";
import { PanelReview } from "./panel-review.js";

type DiffPanelProps = ComponentProps<typeof DiffPanel>;
type AppOwned =
	| "backLabel"
	| "contentMode"
	| "oncontentmodechange"
	| "diffPreferences"
	| "history"
	| "openAt"
	| "workingTree";
type Props = Omit<DiffPanelProps, AppOwned | "diff" | "review"> &
	Partial<Pick<DiffPanelProps, AppOwned>> &
	Partial<PanelDiff> & {
		readonly review?: Partial<DiffReview>;
	};

const {
	contentMode: suppliedContentMode = "hunk",
	oncontentmodechange,
	diffPreferences: suppliedPreferences,
	review: givenReview = {},
	history = null,
	openAt = null,
	backLabel = null,
	workingTree = new FakeWorkingTree(),
	...props
}: Props = $props();
let diffPreferences = $state.raw<DiffPreferences | null>(null);
let contentMode = $state<ContentMode>("hunk");
const diff = new GivenDiff({
	given: () => props,
	contentMode: () => contentMode,
});
const review = new PanelReview({
	given: () => givenReview,
	shownTarget: () =>
		diffComposerTarget({
			kind: diff.kind,
			commitOid: diff.commitDetail?.oid ?? null,
			filePath: diff.path && displayPath(diff.path),
		}),
});
let diffPanel = $state<{
	jumpToThread(thread: Thread, line: number, side: Side): void;
}>();

$effect(() => {
	contentMode = suppliedContentMode;
});

$effect(() => {
	if (suppliedPreferences) {
		diffPreferences = suppliedPreferences;
		return;
	}

	void DiffPreferences.load().then((preferences) => {
		diffPreferences = preferences;
	});
});

function handleContentModeChange(mode: ContentMode) {
	contentMode = mode;
	oncontentmodechange?.(mode);
}

export function scrollToLine(line: number, side: Side) {
	jumpToThread(
		new ThreadBuilder({ id: aThreadId("undrawn") }).build(),
		line,
		side,
	);
}

export function jumpToThread(thread: Thread, line: number, side: Side) {
	if (!diffPanel) throw new Error("the panel mounts once its settings load");

	diffPanel.jumpToThread(thread, line, side);
}
</script>

{#if diffPreferences}
	<DiffPanel
		bind:this={diffPanel}
		{...props}
		{contentMode}
		{diffPreferences}
		{diff}
		{review}
		{history}
		{openAt}
		{backLabel}
		{workingTree}
		oncontentmodechange={handleContentModeChange}
	/>
{/if}
