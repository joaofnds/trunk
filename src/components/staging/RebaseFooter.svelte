<script lang="ts" module>
export const DEFAULT_REBASE_FOOTER_HEIGHT = 220;
const MIN_HEIGHT = 168;
const MAX_HEIGHT = 500;
</script>

<script lang="ts">
import type { Operation } from "../../lib/command-replies.js";
import { forDisplay } from "../../lib/display-text.js";
import { joinMessage, splitMessage } from "../../lib/message-parts.js";
import { followDrag } from "../../lib/pointer-drag.js";
import type { StoppedOperation } from "../../lib/repo/stopped-operation.svelte.js";
import type { WorkingTree } from "../../lib/staging/working-tree.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Splitter from "../../lib/ui/Splitter.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";

interface Props {
	rebase: Extract<Operation, { readonly kind: "rebase" }>;
	stopped: StoppedOperation;
	tree: WorkingTree;
	height: number;
}

let { rebase, stopped, tree, height = $bindable() }: Props = $props();

// The message as text, so a read that finds the rebase at the same commit
// leaves what the user typed.
const stoppedMessage = $derived(rebase.message ?? "");
const given = $derived(splitMessage(stoppedMessage));
let summary = $derived(given.summary);
let body = $derived(given.body);

const skipping = $derived(
	rebase.commit === null
		? "Go on with the rest"
		: `Drop "${forDisplay(rebase.commit.summary)}" and go on with the rest`,
);

registerUpdateBlocker(() =>
	summary !== given.summary || body !== given.body
		? "Save or discard the paused rebase message before restarting."
		: null,
);

function skip() {
	const commit = rebase.commit;
	const discardsStaged = commit === null && tree.files("staged").length > 0;

	return stopped.skip({
		commit,
		discardsEdits: discardsStaged || tree.hasUnstagedEdits,
	});
}

function resize(to: number) {
	height = Math.max(MIN_HEIGHT, Math.min(MAX_HEIGHT, to));
}

function startResize(press: MouseEvent) {
	const from = height;
	followDrag(press, ({ clientY }) => resize(from + press.clientY - clientY));
}
</script>

<Splitter
	variant="bar"
	aria-label="Resize rebase form"
	value={height}
	min={MIN_HEIGHT}
	max={MAX_HEIGHT}
	onstep={(delta) => resize(height - delta)}
	onmousedown={startResize}
/>
<div
	class="p-2 flex flex-col gap-2 shrink-0 overflow-hidden"
	style:height="{height}px"
	data-testid="rebase-footer"
>
	<div class="text-small leading-normal text-text-muted mb-1">
		Rebasing commit {rebase.progress?.step ?? "?"} of
		{rebase.progress?.of ?? "?"}
	</div>
	<TextField
		prose
		aria-label="Summary"
		bind:value={summary}
		placeholder="Summary"
	/>
	<div class="flex-1 min-h-0">
		<TextArea
			fill
			aria-label="Description"
			bind:value={body}
			placeholder="Description (optional)"
		/>
	</div>
	<div class="grid">
		<Button
			size="lg"
			variant="success"
			onclick={() => stopped.continueRebase(joinMessage({ summary, body }))}
			busy={stopped.isRunning("continue")}
			disabled={!tree.resolved || stopped.isHeld("continue")}
		>
			Continue Rebase
		</Button>
	</div>
	<div class="grid grid-cols-2 gap-2">
		<div class="grid">
			<Button
				size="lg"
				variant="warning"
				tooltip={skipping}
				onclick={skip}
				busy={stopped.isRunning("skip")}
				disabled={stopped.isHeld("skip")}
			>
				Skip
			</Button>
		</div>
		<div class="grid">
			<Button
				size="lg"
				variant="danger"
				onclick={() => stopped.abort("rebase")}
				busy={stopped.isRunning("abort")}
				disabled={stopped.isHeld("abort")}
			>
				Abort
			</Button>
		</div>
	</div>
</div>
