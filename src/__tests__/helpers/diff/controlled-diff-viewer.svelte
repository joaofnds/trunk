<script lang="ts">
import type { ComponentProps } from "svelte";
import DiffViewer from "../../../components/diff/DiffViewer.svelte";
import type { PanelDiff } from "../../../lib/diff/panel-diff.js";
import { ShownDiff } from "../../../lib/diff/shown-diff.svelte.js";
import { GivenDiff } from "./given-diff.js";

type Props = Omit<
	ComponentProps<typeof DiffViewer>,
	"diff" | "file" | "shown"
> &
	Partial<PanelDiff>;

const props: Props = $props();

const diff = new GivenDiff({
	given: () => props,
	contentMode: () => props.contentMode,
});
const shown = new ShownDiff({
	repoPath: () => props.repoPath,
	diff: () => diff,
	contentMode: () => props.contentMode,
});
</script>

<DiffViewer {...props} {diff} file={diff.file} {shown} />
