<script lang="ts">
import Pilcrow from "@lucide/svelte/icons/pilcrow";
import TextWrap from "@lucide/svelte/icons/text-wrap";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	showInvisibles: boolean;
	wordWrap: boolean;
	fixedPitch: boolean;
	onshowinvisibleschange: (show: boolean) => void;
	onwordwrapchange: (wrap: boolean) => void;
}

let {
	showInvisibles,
	wordWrap,
	fixedPitch,
	onshowinvisibleschange,
	onwordwrapchange,
}: Props = $props();
</script>

<Button
	icon
	size="sm"
	variant="ghost"
	aria-label="Show invisible characters"
	aria-pressed={showInvisibles}
	tooltip="Show invisible characters"
	onclick={() => onshowinvisibleschange(!showInvisibles)}
	><Pilcrow size={14} /></Button
>
<Button
	icon
	size="sm"
	variant="ghost"
	aria-label="Toggle word wrap"
	aria-pressed={wordWrap && fixedPitch}
	disabled={!fixedPitch}
	tooltip={fixedPitch
		? "Toggle word wrap"
		: "Word wrap needs a fixed-pitch diff font"}
	onclick={() => onwordwrapchange(!wordWrap)}
	><TextWrap size={14} /></Button
>
