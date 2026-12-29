<script lang="ts">
import BarSamples from "./catalog/BarSamples.svelte";
import ButtonSamples from "./catalog/ButtonSamples.svelte";
import FieldSamples from "./catalog/FieldSamples.svelte";
import MarkSamples from "./catalog/MarkSamples.svelte";
import RowSamples from "./catalog/RowSamples.svelte";
import SettingSamples from "./catalog/SettingSamples.svelte";
import SurfaceSamples from "./catalog/SurfaceSamples.svelte";
import TokenSamples from "./catalog/TokenSamples.svelte";
</script>

<!--
	Every token and primitive on one screen, for a human in a browser and for
	the visual suite's catalog baseline (docs/visual-regression.md). Nothing in
	the app mounts it. Text carries data-catalog-text so the capture can mask it.
-->
<div data-testid="catalog" class="flex flex-col gap-6 bg-bg p-6 text-text">
	<TokenSamples />
	<ButtonSamples />
	<RowSamples />
	<MarkSamples />
	<SurfaceSamples />
	<FieldSamples />
	<SettingSamples />
	<BarSamples />
</div>
