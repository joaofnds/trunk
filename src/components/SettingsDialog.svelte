<script lang="ts">
import Share2 from "@lucide/svelte/icons/share-2";
import { onMount } from "svelte";
import { copyText } from "../lib/clipboard.js";
import { errorMessage } from "../lib/error-report.js";
import {
	type SharingState,
	sharing,
	type Trouble,
	type TurnedOff,
} from "../lib/sharing.js";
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
		line: "Open this Mac's repositories from your other Macs.",
		icon: Share2,
	},
] as const;

let shown: (typeof SECTIONS)[number] = $state(SECTIONS[0]);

let sharingState: SharingState | null = $state(null);
let busy = $state(false);
let turningOn = $state(false);
let trouble: Trouble | null = $state.raw(null);
/** How many steps have started, so a read the window's return began yields to
 *  a step started after it. */
let started = 0;
/** Whether the window lost the focus since the dialog last read sharing. */
let away = false;

/** How sharing stands, as a step that left nothing behind reports it. */
async function standingAfter(read: Promise<SharingState>): Promise<TurnedOff> {
	return { state: await read, left: [] };
}

/** What a failure says when it carries no message of its own. */
const NO_CAUSE = "No reason was given.";

/** Run `doing` as `step`, holding every control until it answers, and show what
 *  it says, or what failed in it. */
async function run(step: Trouble["step"], doing: () => Promise<TurnedOff>) {
	started += 1;
	busy = true;
	trouble = null;
	try {
		const done = await doing();
		sharingState = done.state;
		trouble = done.left.length > 0 ? { step, causes: done.left } : null;
	} catch (error) {
		trouble = { step, causes: [errorMessage(error, NO_CAUSE)] };
		sharingState = await sharing.state().catch(() => sharingState);
	} finally {
		busy = false;
		turningOn = false;
	}
}

function turnOn() {
	turningOn = true;
	void run("turn-on", () => standingAfter(sharing.turnOn()));
}

function read() {
	void run("read", () => standingAfter(sharing.state()));
}

/** Read how sharing stands again, unless a step runs or starts meanwhile, whose
 *  own answer is the newer. A failed read keeps what the section shows and says
 *  why it may be out of date. */
async function reread() {
	if (busy) return;
	const before = started;
	try {
		const latest = await sharing.state();
		if (before !== started) return;
		sharingState = latest;
		if (trouble?.step === "read") trouble = null;
	} catch (error) {
		if (before === started)
			trouble = { step: "read", causes: [errorMessage(error, NO_CAUSE)] };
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

onMount(read);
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
			{trouble}
			onread={read}
			onturnon={turnOn}
			onturnoff={() => run("turn-off", sharing.turnOff)}
			onopenloginitems={() =>
				run("open-login-items", async () => {
					await sharing.openLoginItems();
					return standingAfter(sharing.state());
				})}
			oncopy={(command) => void copyText(command)}
		/>
	</section>
</Dialog>
