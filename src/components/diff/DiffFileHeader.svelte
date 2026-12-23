<script lang="ts">
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import FoldChevron from "../../lib/ui/FoldChevron.svelte";
import Row from "../../lib/ui/Row.svelte";
import FilePathLabel from "../files/FilePathLabel.svelte";

interface Props {
	item: Extract<DiffRow, { kind: "file-header" }>;
	ontoggle: (path: string) => void;
}

let { item, ontoggle }: Props = $props();
</script>

<div class="file-header">
	<Row
		variant="title"
		aria-label={item.oldPath ? `${item.oldPath} → ${item.path}` : item.path}
		aria-expanded={!item.collapsed}
		onclick={() => ontoggle(item.path)}
	>
		<span
			class="inline-flex w-3 shrink-0 items-center text-text-muted"
			aria-hidden="true"
		>
			<FoldChevron open={!item.collapsed} />
		</span>
		<FilePathLabel path={item.path} oldPath={item.oldPath} />
	</Row>
</div>

<style>
.file-header {
	height: var(--diff-file-header-height);
}
</style>
