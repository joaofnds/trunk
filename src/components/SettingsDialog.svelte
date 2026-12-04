<script lang="ts">
import Share2 from "@lucide/svelte/icons/share-2";
import { onMount } from "svelte";
import { copyText } from "../lib/clipboard.js";
import { errorMessage } from "../lib/error-report.js";
import { type SharingState, sharing, type TurnedOff } from "../lib/sharing.js";
import Dialog from "../lib/ui/Dialog.svelte";
import SectionList from "../lib/ui/SectionList.svelte";
import SharingSection from "./SharingSection.svelte";

interface Props {
	/** Whether the window has the focus, so coming back to it reads sharing again,
	 *  as after turning the listener on in Login Items. */
	focused: boolean;
	onclose(): void;
}

let { focused, onclose }: Props = $props();

/** Each section of Settings, with the line its header carries. */
const SECTIONS = [
	{
		id: "sharing",
		name: "Sharing",
		line: "Open this Mac's repositories from your other machines.",
		icon: Share2,
	},
] as const;

let shown: (typeof SECTIONS)[number] = $state(SECTIONS[0]);

let sharingState: SharingState | null = $state(null);
let busy = $state(false);
let turningOn = $state(false);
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

/** Run `step`, holding every control until it answers, and show what it says. */
async function run(step: () => Promise<TurnedOff>, failure: string) {
	started += 1;
	busy = true;
	problems = [];
	try {
		const done = await step();
		sharingState = done.state;
		problems = done.left;
	} catch (error) {
		problems = [errorMessage(error, failure)];
		sharingState = await sharing.state().catch(() => sharingState);
	} finally {
		busy = false;
		turningOn = false;
	}
}

function turnOn() {
	turningOn = true;
	void run(
		() => standingAfter(sharing.turnOn()),
		"Sharing could not be turned on",
	);
}

/** Read how sharing stands again, unless a step runs or starts meanwhile, whose
 *  own answer is the newer. A failed read keeps what the section shows and says
 *  why it may be out of date. */
async function reread() {
	if (busy) return;
	const before = started;
	try {
		const read = await sharing.state();
		if (before === started) sharingState = read;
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

<Dialog variant="window" title="Settings" {onclose}>
	{#snippet sidebar()}
		<SectionList
			label="Settings sections"
			sections={SECTIONS}
			selected={shown}
			onselect={(section) => (shown = section)}
		/>
	{/snippet}
	<section
		aria-labelledby="settings-section-heading"
		class="flex flex-col gap-3"
	>
		<div class="flex flex-col gap-1">
			<h3
				id="settings-section-heading"
				class="text-title font-semibold text-text-strong"
			>
				{shown.name}
			</h3>
			{#if sharingState?.kind !== "other-system"}
				<p class="text-callout text-text-muted">{shown.line}</p>
			{/if}
		</div>
		<SharingSection
			current={sharingState}
			{turningOn}
			{busy}
			{problems}
			onturnon={turnOn}
			onturnoff={() => run(sharing.turnOff, "Sharing could not be turned off")}
			onopenloginitems={() =>
				run(async () => {
					await sharing.openLoginItems();
					return standingAfter(sharing.state());
				}, "System Settings could not be opened")}
			oncopy={(command) => void copyText(command)}
		/>
	</section>
</Dialog>
