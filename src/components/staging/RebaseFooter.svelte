<script lang="ts" module>
export const DEFAULT_REBASE_FOOTER_HEIGHT = 220;
const MIN_HEIGHT = 168;
const MAX_HEIGHT = 500;
</script>

<script lang="ts">
import type { OperationInfo } from "../../lib/command-replies.js";
import {
	joinMessage,
	splitMessage,
	withoutComments,
} from "../../lib/message-parts.js";
import { followDrag } from "../../lib/pointer-drag.js";
import type { StoppedOperation } from "../../lib/repo/stopped-operation.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Splitter from "../../lib/ui/Splitter.svelte";
import TextArea from "../../lib/ui/TextArea.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";

interface Props {
	operation: OperationInfo;
	stopped: StoppedOperation;
	/** Whether no file is left in conflict, which Continue waits for. */
	resolved: boolean;
	/** The height the user gave it, which outlives the rebase. */
	height: number;
}

let { operation, stopped, resolved, height = $bindable() }: Props = $props();

const step = $derived(operation.progress?.split("/") ?? []);
// The message as text, so a read that finds the rebase at the same commit
// leaves what the user typed.
const stoppedMessage = $derived(operation.rebase_message ?? "");
const given = $derived(splitMessage(withoutComments(stoppedMessage)));
let summary = $derived(given.summary);
let body = $derived(given.body);

registerUpdateBlocker(() =>
	summary !== given.summary || body !== given.body
		? "Save or discard the paused rebase message before restarting."
		: null,
);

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
		Rebasing commit {step[0] ?? "?"} out of {step[1] ?? "?"}
	</div>
	<TextField prose bind:value={summary} placeholder="Commit message summary" />
	<div class="flex-1 min-h-0">
		<TextArea fill bind:value={body} placeholder="Description (optional)" />
	</div>
	<div class="grid">
		<Button
			size="lg"
			variant="success"
			onclick={() => stopped.continueRebase(joinMessage({ summary, body }))}
			busy={stopped.isRunning("continue")}
			disabled={!resolved || stopped.isHeld("continue")}
		>
			Continue Rebase
		</Button>
	</div>
	<div class="grid grid-cols-2 gap-2">
		<div class="grid">
			<Button
				size="lg"
				variant="warning"
				onclick={() => stopped.skipRebase()}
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
				onclick={() => stopped.abort("Rebase")}
				busy={stopped.isRunning("abort")}
				disabled={stopped.isHeld("abort")}
			>
				Abort
			</Button>
		</div>
	</div>
</div>
