<script lang="ts">
import FileDiff from "@lucide/svelte/icons/file-diff";
import PanelTop from "@lucide/svelte/icons/panel-top";
import Share2 from "@lucide/svelte/icons/share-2";
import Type from "@lucide/svelte/icons/type";
import { onMount } from "svelte";
import { copyText } from "../../lib/clipboard.js";
import type { SharingState } from "../../lib/command-replies.js";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { errorMessage } from "../../lib/error-report.js";
import { keyChord } from "../../lib/keyboard.js";
import {
	type SharingStep,
	sharing,
	type Trouble,
} from "../../lib/machines/sharing.js";
import Dialog from "../../lib/ui/Dialog.svelte";
import SectionList from "../../lib/ui/SectionList.svelte";
import DiffSection from "./DiffSection.svelte";
import FontsSection from "./FontsSection.svelte";
import SharingSection from "./SharingSection.svelte";
import TabsSection from "./TabsSection.svelte";

interface Props {
	/** Whether the window has the focus, so coming back to it reads sharing again,
	 *  as after turning the listener on in Login Items. */
	focused: boolean;
	/** The diff settings every tab shares, once they are read. */
	diffPreferences: DiffPreferences | null;
	onclose(): void;
}

let { focused, diffPreferences, onclose }: Props = $props();

/** Each section of Settings, with the line its header carries. */
const SECTIONS = [
	{
		id: "sharing",
		name: "Sharing",
		line: "Open this Mac's repositories from your other Macs.",
		icon: Share2,
	},
	{
		id: "tabs",
		name: "Tabs",
		line: "How the tab strip arranges your repositories.",
		icon: PanelTop,
	},
	{
		id: "fonts",
		name: "Fonts",
		line: "What Trunk draws its interface, your text and your code in.",
		icon: Type,
	},
	{
		id: "diff",
		name: "Diff",
		line: "What a diff shows as you read it.",
		icon: FileDiff,
	},
] as const;

let shown: (typeof SECTIONS)[number] = $state(SECTIONS[0]);

let sharingState: SharingState | null = $state(null);
/** The step under way, or null. */
let underway: SharingStep | null = $state(null);
let trouble: Trouble | null = $state.raw(null);
/** How many steps have started, so a read the window's return began yields to
 *  a step started after it. */
let started = 0;
/** Whether the window lost the focus since the dialog last read sharing. */
let away = false;

/** How sharing stands after a step, and each piece of it the step could not
 *  change. */
interface StepOutcome {
	readonly state: SharingState;
	readonly left: readonly string[];
}

/** How sharing stands, as a step that left nothing behind reports it. */
async function standingAfter(
	read: Promise<SharingState>,
): Promise<StepOutcome> {
	return { state: await read, left: [] };
}

async function openLoginItems(): Promise<StepOutcome> {
	await sharing.openLoginItems();

	return standingAfter(sharing.state());
}

/** The backend's work for `step`. */
function work(step: SharingStep): Promise<StepOutcome> {
	switch (step) {
		case "read":
			return standingAfter(sharing.state());
		case "turn-on":
			return standingAfter(sharing.turnOn());
		case "turn-off":
			return sharing.turnOff();
		case "open-login-items":
			return openLoginItems();
		default:
			return unknown(step);
	}
}

/** A step `work` has no case for, which the compiler refuses before it runs. */
function unknown(step: never): never {
	throw new Error(`No work for the step ${String(step)}`);
}

/** What a failure says when it carries no message of its own. */
const NO_CAUSE = "No reason was given.";

/** Take `step`, holding every control until it answers, and show what it says,
 *  or what failed in it. */
async function take(step: SharingStep) {
	started += 1;
	underway = step;
	trouble = null;
	try {
		const done = await work(step);
		sharingState = done.state;
		trouble = done.left.length > 0 ? { step, causes: done.left } : null;
	} catch (error) {
		trouble = { step, causes: [errorMessage(error, NO_CAUSE)] };
		if (step !== "read") {
			sharingState = await sharing.state().catch(() => sharingState);
		}
	} finally {
		underway = null;
	}
}

/** Read how sharing stands again, unless a step runs or starts meanwhile, whose
 *  own answer is the newer. A read that succeeds says how sharing stands now, so
 *  it replaces any failure shown; one that fails says the read failed. */
async function reread() {
	if (underway !== null) return;
	const before = started;
	try {
		const latest = await sharing.state();
		if (before !== started) return;
		sharingState = latest;
		trouble = null;
	} catch (error) {
		if (before === started) {
			trouble = { step: "read", causes: [errorMessage(error, NO_CAUSE)] };
		}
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

onMount(() => void take("read"));
</script>

<Dialog
	variant="window"
	title="Settings"
	{onclose}
	onkeydown={(event) => {
		if (event.defaultPrevented || keyChord(event) !== "Meta+w") return;
		event.preventDefault();
		onclose();
	}}
>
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
			{#if shown.id !== "sharing" || sharingState?.kind !== "other-system"}
				<p class="text-callout text-text-muted">{shown.line}</p>
			{/if}
		</div>
		{#if shown.id === "sharing"}
			<SharingSection
				current={sharingState}
				{underway}
				{trouble}
				onstep={(step) => void take(step)}
				oncopy={(command) => void copyText(command)}
			/>
		{:else if shown.id === "tabs"}
			<TabsSection />
		{:else if shown.id === "fonts"}
			<FontsSection />
		{:else if diffPreferences}
			<DiffSection preferences={diffPreferences} />
		{/if}
	</section>
</Dialog>
