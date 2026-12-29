<script lang="ts">
import FileDiff from "@lucide/svelte/icons/file-diff";
import PanelTop from "@lucide/svelte/icons/panel-top";
import Share2 from "@lucide/svelte/icons/share-2";
import Type from "@lucide/svelte/icons/type";
import { onMount } from "svelte";
import { copyText } from "../../lib/clipboard.js";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { keyChord } from "../../lib/keyboard.js";
import { SharingSteps } from "../../lib/machines/sharing-steps.svelte.js";
import type { LoadedPreference } from "../../lib/settings/loaded-preference.svelte.js";
import Dialog from "../../lib/ui/Dialog.svelte";
import SectionList from "../../lib/ui/SectionList.svelte";
import DiffSection from "./DiffSection.svelte";
import FontsSection from "./FontsSection.svelte";
import SharingSection from "./SharingSection.svelte";
import TabsSection from "./TabsSection.svelte";

interface Props {
	focused: boolean;
	diffPreferences: DiffPreferences | null;
	machineGrouping: LoadedPreference<boolean>;
	onclose(): void;
}

const { focused, diffPreferences, machineGrouping, onclose }: Props = $props();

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

const sharing = new SharingSteps();
let away = false;

$effect(() => {
	if (!focused) {
		away = true;
	} else if (away) {
		away = false;
		void sharing.reread();
	}
});

onMount(() => void sharing.take("read"));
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
			{#if shown.id !== "sharing" ||
				sharing.current?.sharing.kind !== "other-system"}
				<p class="text-callout text-text-muted">{shown.line}</p>
			{/if}
		</div>
		{#if shown.id === "sharing"}
			<SharingSection
				current={sharing.current}
				underway={sharing.underway}
				trouble={sharing.trouble}
				onstep={(step) => void sharing.take(step)}
				oncopy={(command) => void copyText(command)}
			/>
		{:else if shown.id === "tabs"}
			<TabsSection {machineGrouping} />
		{:else if shown.id === "fonts"}
			<FontsSection />
		{:else if diffPreferences}
			<DiffSection preferences={diffPreferences} />
		{/if}
	</section>
</Dialog>
