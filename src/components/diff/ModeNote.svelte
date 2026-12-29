<script lang="ts">
import FileSymlink from "@lucide/svelte/icons/file-symlink";
import FileTerminal from "@lucide/svelte/icons/file-terminal";
import type { ModeNote } from "../../lib/diff/file-notice.js";
import Banner from "../../lib/ui/Banner.svelte";

interface Props {
	note: ModeNote;
}

const { note }: Props = $props();

const ICONS = { link: FileSymlink, executable: FileTerminal } as const;

const Icon = $derived(ICONS[note.about]);
</script>

<Banner tone="neutral" data-testid="mode-note">
	{#snippet icon()}
		<Icon aria-hidden="true" />
	{/snippet}
	<span class="min-w-0 flex-1 text-callout text-text">{note.words}</span>
</Banner>
