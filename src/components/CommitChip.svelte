<script lang="ts">
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import { copySha } from "../lib/clipboard.js";
import { shortOid } from "../lib/short-oid.js";
import Chip from "../lib/ui/Chip.svelte";

interface Props {
	oid: string;
}

const { oid }: Props = $props();
</script>

<Chip tooltip="Copy SHA" onclick={() => copySha(oid)}
	><GitCommitHorizontal size={12} />{shortOid(oid)}</Chip
>
