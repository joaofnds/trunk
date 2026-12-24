<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import ChevronsUpDown from "@lucide/svelte/icons/chevrons-up-down";
import type { FontFamily } from "../../lib/command-replies.js";
import {
	createFontFinder,
	fontChoice,
} from "../../lib/settings/font-finder.js";
import { chooseFont } from "../../lib/settings/font-settings.js";
import { listFonts } from "../../lib/settings/installed-fonts.js";
import {
	type FontRole,
	fontStack,
	pageFonts,
} from "../../lib/settings/page-fonts.svelte.js";
import { showToast } from "../../lib/toast.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import SettingRow from "../../lib/ui/SettingRow.svelte";
import SettingsGroup from "../../lib/ui/SettingsGroup.svelte";
import FindPalette from "../FindPalette.svelte";

/** What a font is for, and the letters that tell two of its candidates apart. */
interface Font {
	readonly role: FontRole;
	readonly name: string;
	readonly draws: string;
	readonly sample: string;
}

const FONTS: readonly Font[] = [
	{
		role: "interface",
		name: "Interface",
		draws: "Menus, tabs, the sidebar and the commit graph.",
		sample: "Aa Gg Rr 123",
	},
	{
		role: "text",
		name: "Text",
		draws: "Comments, reviews, commit messages and rendered Markdown.",
		sample: "Aa Gg Rr 123",
	},
	{
		role: "monospace",
		name: "Monospace",
		draws: "Diffs, blame, commit hashes and other code.",
		sample: "0O 1lI {} =>",
	},
];

let choosing: Font | null = $state.raw(null);

const installed = listFonts().catch((): readonly FontFamily[] => {
	showToast("Could not list the installed fonts", "error");
	return [];
});
</script>

<SettingsGroup>
	{#each FONTS as font (font.role)}
		{@const label = fontChoice(font.role, pageFonts()[font.role]).label}
		<SettingRow label={font.name}>
			{#snippet detail()}
				{font.draws}
			{/snippet}
			{#snippet control()}
				<Button
					aria-haspopup="dialog"
					aria-label="{font.name} font: {label}"
					onclick={() => (choosing = font)}
					><span class="family truncate">{label}</span>
					<ChevronsUpDown
						size={14}
						class="shrink-0 text-text-muted"
						aria-hidden="true"
					/></Button
				>
			{/snippet}
		</SettingRow>
	{/each}
</SettingsGroup>

{#if choosing}
	{@const { role, name, sample } = choosing}
	{@const current = pageFonts()[role]}
	{#await installed then families}
		<FindPalette
			title="{name} font"
			label="Find a font"
			placeholder={families.length > 0
				? "Find a font…"
				: "Type the name of a font…"}
			listLabel="Fonts"
			find={createFontFinder(role, current, families)}
			keyOf={({ family }) => family ?? ""}
			empty="No installed font matches"
			rowLabel={({ label, family }) =>
				family === current ? `${label}, in use` : label}
			onchoose={({ family }) => {
				chooseFont(role, family);
				choosing = null;
			}}
			oncancel={() => (choosing = null)}
		>
			{#snippet row({ label, family })}
				<span class="min-w-0 truncate">{label}</span>
				<span
					aria-hidden="true"
					class="ml-auto shrink-0 text-text-muted"
					style:font-family={fontStack(role, family)}
					>{sample}</span
				>
				<span class="flex w-4 shrink-0" aria-hidden="true">
					{#if family === current}
						<Check size={14} />
					{/if}
				</span>
			{/snippet}
		</FindPalette>
	{/await}
{/if}

<style>
.family {
	max-width: calc(50 * var(--u));
}
</style>
