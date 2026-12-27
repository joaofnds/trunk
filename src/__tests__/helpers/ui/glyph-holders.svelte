<script lang="ts">
import X from "@lucide/svelte/icons/x";
import Button from "../../../lib/ui/Button.svelte";
import Chip from "../../../lib/ui/Chip.svelte";
import GutterGrip from "../../../lib/ui/GutterGrip.svelte";
import RowAction from "../../../lib/ui/RowAction.svelte";
import StatusPill from "../../../lib/ui/StatusPill.svelte";
</script>

<div data-testid="Button"
	><Button icon aria-label="Close"><X /></Button></div
>
<div data-testid="RowAction"
	><RowAction aria-label="Close"><X /></RowAction></div
>
<div data-testid="GutterGrip"
	><GutterGrip aria-label="Line 1"><X /></GutterGrip></div
>
<div data-testid="Chip"
	><Chip aria-label="Close"><X /></Chip></div
>
<div data-testid="StatusPill"
	><StatusPill><X /></StatusPill></div
>
