<script lang="ts">
import { onMount } from "svelte";
import { errorMessage } from "../lib/error-report.js";
import { type SharingState, sharing } from "../lib/sharing.js";
import Button from "../lib/ui/Button.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import SharingSection from "./SharingSection.svelte";

interface Props {
	onclose(): void;
}

let { onclose }: Props = $props();

let standing: SharingState | null = $state(null);
let busy = $state(false);
let problems: string[] = $state([]);

/** Run `step`, holding every button until it answers, and show what it says. */
async function run(
	step: () => Promise<{ state: SharingState; left: string[] }>,
	failure: string,
) {
	busy = true;
	problems = [];
	try {
		const done = await step();
		standing = done.state;
		problems = done.left;
	} catch (error) {
		problems = [errorMessage(error, failure)];
		standing = await sharing.state().catch(() => standing);
	} finally {
		busy = false;
	}
}

onMount(() => {
	void run(
		async () => ({ state: await sharing.state(), left: [] }),
		"How sharing stands could not be read",
	);
});
</script>

<Dialog title="Settings" size="md" oncancel={onclose}>
	<div class="flex flex-col gap-4 text-body text-text">
		<SharingSection
			state={standing}
			{busy}
			{problems}
			onturnon={() =>
				run(
					async () => ({ state: await sharing.turnOn(), left: [] }),
					"Sharing could not be turned on",
				)}
			onturnoff={() => run(sharing.turnOff, "Sharing could not be turned off")}
			onopenloginitems={() =>
				run(async () => {
					await sharing.openLoginItems();
					return { state: await sharing.state(), left: [] };
				}, "System Settings could not be opened")}
		/>
		<div class="flex justify-end">
			<Button onclick={onclose}>Close</Button>
		</div>
	</div>
</Dialog>
