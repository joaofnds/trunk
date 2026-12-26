<script lang="ts">
import GitBranch from "@lucide/svelte/icons/git-branch";
import Laptop from "@lucide/svelte/icons/laptop";
import { copyText } from "../lib/clipboard.js";
import Chip, { type ChipTone } from "../lib/ui/Chip.svelte";

interface Props {
	name: string;
	tone?: ChipTone;
}

const { name, tone = "accent" }: Props = $props();

const Glyph = $derived(tone === "lane" ? Laptop : GitBranch);
</script>

<Chip {tone} truncate tooltip="Copy {name}" onclick={() => copyText(name)}
	><Glyph size={12} />
	<span>{name}</span></Chip
>
