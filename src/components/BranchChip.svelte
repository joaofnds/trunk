<script lang="ts">
import GitBranch from "@lucide/svelte/icons/git-branch";
import Laptop from "@lucide/svelte/icons/laptop";
import { copyText } from "../lib/clipboard.js";
import Chip, { CHIP_FONTS, type ChipTone } from "../lib/ui/Chip.svelte";
import RefName from "./RefName.svelte";

interface Props {
	name: string;
	tone?: ChipTone;
}

const { name, tone = "accent" }: Props = $props();

const Glyph = $derived(tone === "lane" ? Laptop : GitBranch);
</script>

<Chip {tone} truncate tooltip="Copy {name}" onclick={() => copyText(name)}
	><Glyph />
	<RefName {name} font={CHIP_FONTS[tone]} /></Chip
>
