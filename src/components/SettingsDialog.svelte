<script lang="ts">
import { onMount } from "svelte";
import { errorMessage } from "../lib/error-report.js";
import { type SharingState, sharing, type TurnedOff } from "../lib/sharing.js";
import Button from "../lib/ui/Button.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import SharingSection from "./SharingSection.svelte";

interface Props {
	/** Whether the window has the focus, so coming back to it reads sharing again,
	 *  as after turning the listener on in Login Items. */
	focused: boolean;
	onclose(): void;
}

let { focused, onclose }: Props = $props();

let standing: SharingState | null = $state(null);
let busy = $state(false);
let problems: readonly string[] = $state([]);
/** How many steps have started, so a read the window's return began yields to
 *  a step started after it. */
let started = 0;
/** Whether the window lost the focus since the dialog last read sharing. */
let away = false;

/** How sharing stands, as a step that left nothing behind reports it. */
async function standingAfter(read: Promise<SharingState>): Promise<TurnedOff> {
	return { state: await read, left: [] };
}

/** Run `step`, holding every button until it answers, and show what it says. */
async function run(step: () => Promise<TurnedOff>, failure: string) {
	started += 1;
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

/** Read how sharing stands again, unless a step runs or starts meanwhile, whose
 *  own answer is the newer. A failed read keeps what the section shows and says
 *  why it may be out of date. */
async function reread() {
	if (busy) return;
	const before = started;
	try {
		const read = await sharing.state();
		if (before === started) standing = read;
	} catch (error) {
		if (before === started)
			problems = [errorMessage(error, "How sharing stands could not be read")];
	}
}

$effect(() => {
	if (!focused) {
		away = true;
	} else if (away) {
		away = false;
		void reread();
	}
});

onMount(() => {
	void run(
		() => standingAfter(sharing.state()),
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
					() => standingAfter(sharing.turnOn()),
					"Sharing could not be turned on",
				)}
			onturnoff={() => run(sharing.turnOff, "Sharing could not be turned off")}
			onopenloginitems={() =>
				run(async () => {
					await sharing.openLoginItems();
					return standingAfter(sharing.state());
				}, "System Settings could not be opened")}
		/>
		<div class="flex justify-end">
			<Button onclick={onclose}>Close</Button>
		</div>
	</div>
</Dialog>
