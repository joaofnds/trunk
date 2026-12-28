<script lang="ts">
import { untrack } from "svelte";
import InputDialog from "../../../components/InputDialog.svelte";
import MessageEditor from "../../../components/repo/MessageEditor.svelte";
import { provideUpdatePreparation } from "../../../lib/updates/updates-context.js";
import type { UpdatePreparation } from "../../../lib/updates/updates-lifecycle.js";

const {
	preparation,
	kind,
}: { preparation: UpdatePreparation; kind: "input" | "message" } = $props();
provideUpdatePreparation(untrack(() => preparation));
let message: MessageEditor | undefined = $state();
export function openMessage(): Promise<string | null> {
	if (!message) throw new Error("message editor is not mounted");

	return message.open({
		title: "Commit message",
		message: "unfinished message",
	});
}
</script>

{#if kind === "input"}
	<InputDialog
		title="Rename Branch"
		confirmLabel="Rename"
		fields={[{ key: "name", label: "Name" }]}
		onsubmit={() => Promise.resolve(null)}
		onclose={() => {}}
	/>
{:else}
	<MessageEditor bind:this={message} />
{/if}
